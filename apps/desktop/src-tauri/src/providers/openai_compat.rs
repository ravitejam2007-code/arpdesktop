use std::collections::BTreeMap;
use std::time::Duration;

use reqwest::Response;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::domain::ProviderId;
use crate::errors::{AppError, ErrorCode};
use crate::security::redact_sensitive;

use super::sse::{read_next_sse_batch, SseBatch, SseFrameParser};
use super::{ProviderRequest, ProviderStreamEvent, StopReason, ToolCallRequest, UsageStats};

#[derive(Default)]
struct AccumulatingToolCall {
    id: String,
    name: String,
    arguments_json: String,
}

/// Builds an OpenAI Chat Completions JSON request payload shared by OpenAI & OpenRouter adapters.
pub fn build_chat_completions_payload(
    request: &ProviderRequest,
    omit_temperature: bool,
) -> serde_json::Value {
    let mut messages = Vec::new();
    if let Some(sys) = request
        .system_prompt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        messages.push(serde_json::json!({
            "role": "system",
            "content": sys,
        }));
    }

    if request.messages.is_empty() {
        messages.push(serde_json::json!({
            "role": "user",
            "content": request.prompt,
        }));
    } else {
        for m in &request.messages {
            messages.push(serde_json::json!({
                "role": m.role,
                "content": m.content,
            }));
        }
    }

    let mut body = serde_json::json!({
        "model": request.model_id,
        "messages": messages,
        "stream": true,
        "stream_options": { "include_usage": true },
        "max_completion_tokens": request.max_output_tokens.unwrap_or(4096),
    });

    if !omit_temperature {
        if let Some(t) = request.temperature_tenths {
            if let Some(obj) = body.as_object_mut() {
                obj.insert(
                    "temperature".to_string(),
                    serde_json::json!(f64::from(t) / 10.0),
                );
            }
        }
    }

    if !request.tools.is_empty() {
        let tools: Vec<serde_json::Value> = request
            .tools
            .iter()
            .map(|t| {
                serde_json::json!({
                    "type": "function",
                    "function": {
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.input_schema,
                    }
                })
            })
            .collect();
        if let Some(obj) = body.as_object_mut() {
            obj.insert("tools".to_string(), serde_json::Value::Array(tools));
        }
    }

    body
}

/// Streams and normalizes OpenAI/OpenRouter Chat Completions SSE frames into `ProviderStreamEvent`s.
pub async fn drive_chat_completions_sse(
    provider: ProviderId,
    mut response: Response,
    timeout_ms: u64,
    cancel: CancellationToken,
    tx: mpsc::Sender<Result<ProviderStreamEvent, AppError>>,
) {
    let mut parser = SseFrameParser::new();
    let mut tool_calls: BTreeMap<usize, AccumulatingToolCall> = BTreeMap::new();
    let mut stop_reason = StopReason::EndTurn;
    let mut saw_done_marker = false;
    let mut finished_sent = false;
    let mut latest_usage: Option<UsageStats> = None;

    let deadline = tokio::time::sleep(Duration::from_millis(timeout_ms));
    tokio::pin!(deadline);

    loop {
        let (frames, is_eof) =
            match read_next_sse_batch(provider, &mut response, &mut parser, &mut deadline, &cancel)
                .await
            {
                Ok(SseBatch::Frames(f)) => (f, false),
                Ok(SseBatch::Eof(f)) => (f, true),
                Err(e) => {
                    let _ = tx.send(Err(e)).await;
                    return;
                }
            };

        for frame in frames {
            let trimmed = frame.data.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed == "[DONE]" {
                saw_done_marker = true;
                break;
            }

            let val: serde_json::Value = match serde_json::from_str(trimmed) {
                Ok(v) => v,
                Err(e) => {
                    let _ = tx
                        .send(Err(AppError::new(
                            ErrorCode::MalformedProviderResponse,
                            format!(
                                "{} emitted invalid SSE JSON: {}",
                                provider.as_str(),
                                redact_sensitive(&e.to_string())
                            ),
                            false,
                        )))
                        .await;
                    return;
                }
            };

            // OpenRouter & OpenAI can emit inline error objects mid-stream inside a 200 SSE frame
            if let Some(err_obj) = val.get("error") {
                let msg = err_obj
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Provider stream error");
                let _ = tx
                    .send(Err(AppError::new(
                        ErrorCode::ProviderUnavailable,
                        redact_sensitive(msg),
                        false,
                    )))
                    .await;
                return;
            }

            if let Some(u) = val.get("usage").and_then(|u| {
                let prompt = u.get("prompt_tokens").and_then(|n| n.as_u64())?;
                let completion = u.get("completion_tokens").and_then(|n| n.as_u64())?;
                Some(UsageStats {
                    input_tokens: prompt,
                    output_tokens: completion,
                    is_estimated: false,
                })
            }) {
                latest_usage = Some(u);
            }

            if let Some(choice) = val
                .get("choices")
                .and_then(|c| c.as_array())
                .and_then(|arr| arr.first())
            {
                if let Some(fr) = choice.get("finish_reason").and_then(|v| v.as_str()) {
                    stop_reason = match fr {
                        "tool_calls" => StopReason::ToolUse,
                        "length" => StopReason::MaxTokens,
                        _ => StopReason::EndTurn,
                    };
                }

                if let Some(delta) = choice.get("delta") {
                    if let Some(text) = delta
                        .get("content")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                    {
                        if tx
                            .send(Ok(ProviderStreamEvent::TextDelta {
                                text: text.to_string(),
                            }))
                            .await
                            .is_err()
                        {
                            return;
                        }
                    }

                    if let Some(tc_arr) = delta.get("tool_calls").and_then(|v| v.as_array()) {
                        for tc in tc_arr {
                            let index =
                                tc.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                            let entry = tool_calls.entry(index).or_default();
                            if let Some(id) = tc.get("id").and_then(|v| v.as_str()) {
                                entry.id.push_str(id);
                            }
                            if let Some(func) = tc.get("function") {
                                if let Some(name) = func.get("name").and_then(|v| v.as_str()) {
                                    entry.name.push_str(name);
                                }
                                if let Some(args_part) =
                                    func.get("arguments").and_then(|v| v.as_str())
                                {
                                    entry.arguments_json.push_str(args_part);
                                    if tx
                                        .send(Ok(ProviderStreamEvent::ToolCallDelta {
                                            call_id: if entry.id.is_empty() {
                                                format!("call_{index}")
                                            } else {
                                                entry.id.clone()
                                            },
                                            tool_name: entry.name.clone(),
                                            partial_json: args_part.to_string(),
                                        }))
                                        .await
                                        .is_err()
                                    {
                                        return;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if saw_done_marker || is_eof {
            break;
        }
    }

    if !saw_done_marker {
        let _ = tx
            .send(Err(AppError::new(
                ErrorCode::MalformedProviderResponse,
                format!(
                    "{} stream terminated unexpectedly before completion marker",
                    provider.as_str()
                ),
                true,
            )))
            .await;
        return;
    }

    for (idx, tc) in tool_calls {
        let raw_args = if tc.arguments_json.trim().is_empty() {
            "{}".to_string()
        } else {
            tc.arguments_json
        };
        let parsed_args: serde_json::Value = match serde_json::from_str(&raw_args) {
            Ok(v) => v,
            Err(e) => {
                let _ = tx
                    .send(Err(AppError::new(
                        ErrorCode::MalformedProviderResponse,
                        format!(
                            "{} returned malformed tool call JSON for '{}': {}",
                            provider.as_str(),
                            tc.name,
                            redact_sensitive(&e.to_string())
                        ),
                        false,
                    )))
                    .await;
                return;
            }
        };

        let call_id = if tc.id.is_empty() {
            format!("call_{idx}")
        } else {
            tc.id
        };
        if tx
            .send(Ok(ProviderStreamEvent::ToolCallComplete(ToolCallRequest {
                call_id,
                tool_name: tc.name,
                arguments: parsed_args,
            })))
            .await
            .is_err()
        {
            return;
        }
    }

    if let Some(usage) = latest_usage {
        let _ = tx.send(Ok(ProviderStreamEvent::Usage(usage))).await;
    }
    if !finished_sent {
        finished_sent = true;
        let _ = tx
            .send(Ok(ProviderStreamEvent::Finished(stop_reason)))
            .await;
    }
    let _ = finished_sent;
}
