use std::collections::BTreeMap;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::credentials::SecretString;
use crate::domain::ProviderId;
use crate::errors::{AppError, ErrorCode};
use crate::security::redact_sensitive;

use super::curated::{curated_models_for_provider, merge_curated_and_live};
use super::sse::{read_next_sse_batch, SseBatch, SseFrameParser};
use super::transport::{require_secret, ProviderHttpClient, DEFAULT_HTTP_TIMEOUT_MS};
use super::{
    ChatProvider, ConnectionStatus, ModelDiscoverySource, ModelInfo, ProviderCapabilities,
    ProviderConnectionState, ProviderRequest, ProviderStreamEvent, StopReason, ToolCallRequest,
    UsageStats,
};

const DEFAULT_ANTHROPIC_BASE_URL: &str = "https://api.anthropic.com";
const ANTHROPIC_API_VERSION: &str = "2023-06-01";
const MAX_MODEL_PAGES: usize = 20;

enum AnthropicBlockState {
    Text,
    ToolUse {
        id: String,
        name: String,
        partial_json: String,
    },
    /// Deliberately ignored per policy: never expose private reasoning tokens.
    Ignored,
}

/// Anthropic Messages & Models API adapter (`ADR-003`).
#[derive(Clone)]
pub struct AnthropicProvider {
    http: ProviderHttpClient,
    base_url: String,
}

impl AnthropicProvider {
    pub fn new(http: ProviderHttpClient) -> Self {
        Self {
            http,
            base_url: DEFAULT_ANTHROPIC_BASE_URL.to_string(),
        }
    }

    #[cfg(test)]
    pub fn with_base_url(http: ProviderHttpClient, base_url: impl Into<String>) -> Self {
        Self {
            http,
            base_url: base_url.into().trim_end_matches('/').to_string(),
        }
    }

    fn auth_headers(secret: &SecretString) -> Result<HeaderMap, AppError> {
        let mut headers = HeaderMap::new();
        let key_header = HeaderValue::from_str(secret.expose_secret()).map_err(|_| {
            AppError::invalid_input("Anthropic API key contains invalid header characters")
        })?;
        headers.insert("x-api-key", key_header);
        headers.insert(
            "anthropic-version",
            HeaderValue::from_static(ANTHROPIC_API_VERSION),
        );
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        Ok(headers)
    }

    pub fn serialize_messages_request(request: &ProviderRequest) -> serde_json::Value {
        let mut messages = Vec::new();
        if request.messages.is_empty() {
            messages.push(serde_json::json!({
                "role": "user",
                "content": request.prompt,
            }));
        } else {
            for m in &request.messages {
                if m.role == "system" {
                    continue;
                }
                messages.push(serde_json::json!({
                    "role": m.role,
                    "content": m.content,
                }));
            }
        }

        let mut body = serde_json::json!({
            "model": request.model_id,
            "max_tokens": request.max_output_tokens.unwrap_or(4096),
            "stream": true,
            "messages": messages,
        });

        if let Some(obj) = body.as_object_mut() {
            let sys_parts: Vec<&str> = request
                .system_prompt
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .into_iter()
                .chain(
                    request
                        .messages
                        .iter()
                        .filter(|m| m.role == "system")
                        .map(|m| m.content.as_str()),
                )
                .collect();
            if !sys_parts.is_empty() {
                obj.insert(
                    "system".to_string(),
                    serde_json::Value::String(sys_parts.join("\n\n")),
                );
            }
            if let Some(t) = request.temperature_tenths {
                obj.insert(
                    "temperature".to_string(),
                    serde_json::json!(f64::from(t) / 10.0),
                );
            }
            if !request.tools.is_empty() {
                let tools: Vec<serde_json::Value> = request
                    .tools
                    .iter()
                    .map(|t| {
                        serde_json::json!({
                            "name": t.name,
                            "description": t.description,
                            "input_schema": t.input_schema,
                        })
                    })
                    .collect();
                obj.insert("tools".to_string(), serde_json::Value::Array(tools));
            }
        }

        body
    }
}

#[async_trait]
impl ChatProvider for AnthropicProvider {
    fn provider_id(&self) -> ProviderId {
        ProviderId::Anthropic
    }

    fn display_name(&self) -> &'static str {
        "Anthropic"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_live_model_discovery: true,
            supports_tool_calling: true,
            supports_streaming: true,
            requires_credential: true,
            is_test_only: false,
            discovery_note: "Supports live model discovery via GET /v1/models merged with curated capability metadata.",
            privacy_disclosure: "Prompts and attached context are sent over HTTPS directly to Anthropic Messages API when you submit a request.",
        }
    }

    async fn list_models(
        &self,
        secret: Option<&SecretString>,
        cancel: CancellationToken,
    ) -> Result<Vec<ModelInfo>, AppError> {
        let curated = curated_models_for_provider(ProviderId::Anthropic);
        let secret = require_secret(ProviderId::Anthropic, secret)?;
        let headers = Self::auth_headers(secret)?;

        let mut live = Vec::new();
        let mut after_id: Option<String> = None;

        for _ in 0..MAX_MODEL_PAGES {
            let url = match &after_id {
                Some(cursor) => format!("{}/v1/models?limit=100&after_id={cursor}", self.base_url),
                None => format!("{}/v1/models?limit=100", self.base_url),
            };
            let json = self
                .http
                .get_json(
                    ProviderId::Anthropic,
                    &url,
                    headers.clone(),
                    DEFAULT_HTTP_TIMEOUT_MS,
                    &cancel,
                )
                .await
                .map_err(|c| c.error)?;

            if let Some(items) = json.get("data").and_then(|v| v.as_array()) {
                for item in items {
                    let Some(id) = item.get("id").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    let display_name = item
                        .get("display_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or(id)
                        .to_string();
                    let context_window = item
                        .get("max_input_tokens")
                        .and_then(|v| v.as_u64())
                        .and_then(|n| u32::try_from(n).ok())
                        .filter(|&n| n > 0);
                    let lifecycle = item
                        .get("lifecycle")
                        .and_then(|v| v.as_str())
                        .unwrap_or("active");
                    let is_deprecated = lifecycle == "deprecated" || lifecycle == "retired";

                    let caps_tools = item
                        .pointer("/capabilities/tools")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);

                    live.push(ModelInfo {
                        provider_id: ProviderId::Anthropic,
                        model_id: id.to_string(),
                        display_name,
                        context_window,
                        supports_tools: caps_tools,
                        supports_streaming: true,
                        supports_vision: item
                            .pointer("/capabilities/vision")
                            .and_then(|v| v.as_bool()),
                        supports_structured_outputs: None,
                        supports_reasoning: None,
                        discovery_source: ModelDiscoverySource::Live,
                        is_deprecated,
                        is_available: lifecycle != "retired",
                    });
                }
            }

            let has_more = json
                .get("has_more")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let next_cursor = json
                .get("last_id")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            if has_more {
                if let Some(c) = next_cursor {
                    after_id = Some(c);
                    continue;
                }
            }
            break;
        }

        Ok(merge_curated_and_live(ProviderId::Anthropic, curated, live))
    }

    async fn test_connection(
        &self,
        secret: Option<&SecretString>,
        cancel: CancellationToken,
    ) -> Result<ConnectionStatus, AppError> {
        let secret = match secret {
            Some(s) => s,
            None => {
                return Ok(ConnectionStatus {
                    ok: false,
                    provider_id: ProviderId::Anthropic,
                    state: ProviderConnectionState::NotConfigured,
                    message: "No Anthropic API key configured.".to_string(),
                });
            }
        };

        let headers = Self::auth_headers(secret)?;
        let url = format!("{}/v1/models?limit=1", self.base_url);
        match self
            .http
            .get_json(
                ProviderId::Anthropic,
                &url,
                headers,
                DEFAULT_HTTP_TIMEOUT_MS,
                &cancel,
            )
            .await
        {
            Ok(_) => Ok(ConnectionStatus {
                ok: true,
                provider_id: ProviderId::Anthropic,
                state: ProviderConnectionState::Validated,
                message: "Validated Anthropic API key via GET /v1/models.".to_string(),
            }),
            Err(classified) => Ok(ConnectionStatus {
                ok: false,
                provider_id: ProviderId::Anthropic,
                state: classified.connection_state,
                message: classified.error.message,
            }),
        }
    }

    async fn stream(
        &self,
        request: ProviderRequest,
        secret: Option<&SecretString>,
        cancel: CancellationToken,
    ) -> Result<mpsc::Receiver<Result<ProviderStreamEvent, AppError>>, AppError> {
        let secret = require_secret(ProviderId::Anthropic, secret)?;
        let headers = Self::auth_headers(secret)?;
        let body = Self::serialize_messages_request(&request);
        let url = format!("{}/v1/messages", self.base_url);

        let mut response = self
            .http
            .post_json_stream(
                ProviderId::Anthropic,
                &url,
                headers,
                &body,
                request.timeout_ms,
                &cancel,
            )
            .await
            .map_err(|c| c.error)?;

        let (tx, rx) = mpsc::channel(64);
        let timeout_ms = request.timeout_ms;

        tokio::spawn(async move {
            let mut parser = SseFrameParser::new();
            let mut blocks: BTreeMap<usize, AnthropicBlockState> = BTreeMap::new();
            let mut input_tokens: u64 = 0;
            let mut output_tokens: u64 = 0;
            let mut stop_reason = StopReason::EndTurn;
            let mut saw_message_stop = false;

            let deadline = tokio::time::sleep(Duration::from_millis(timeout_ms));
            tokio::pin!(deadline);

            loop {
                let (frames, is_eof) = match read_next_sse_batch(
                    ProviderId::Anthropic,
                    &mut response,
                    &mut parser,
                    &mut deadline,
                    &cancel,
                )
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
                    let val: serde_json::Value = match serde_json::from_str(trimmed) {
                        Ok(v) => v,
                        Err(e) => {
                            let _ = tx
                                .send(Err(AppError::new(
                                    ErrorCode::MalformedProviderResponse,
                                    format!(
                                        "Anthropic emitted malformed SSE JSON: {}",
                                        redact_sensitive(&e.to_string())
                                    ),
                                    false,
                                )))
                                .await;
                            return;
                        }
                    };

                    let ev_type = val
                        .get("type")
                        .and_then(|v| v.as_str())
                        .or(frame.event.as_deref())
                        .unwrap_or("");

                    match ev_type {
                        "ping" => {}
                        "error" => {
                            let msg = val
                                .pointer("/error/message")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Anthropic stream error");
                            let _ = tx
                                .send(Err(AppError::new(
                                    ErrorCode::ProviderUnavailable,
                                    redact_sensitive(msg),
                                    false,
                                )))
                                .await;
                            return;
                        }
                        "message_start" => {
                            if let Some(in_tok) = val
                                .pointer("/message/usage/input_tokens")
                                .and_then(|v| v.as_u64())
                            {
                                input_tokens = in_tok;
                            }
                        }
                        "content_block_start" => {
                            let idx =
                                val.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                            let block = val.get("content_block");
                            let btype = block
                                .and_then(|b| b.get("type"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            let state = match btype {
                                "text" => AnthropicBlockState::Text,
                                "tool_use" => AnthropicBlockState::ToolUse {
                                    id: block
                                        .and_then(|b| b.get("id"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                    name: block
                                        .and_then(|b| b.get("name"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                    partial_json: String::new(),
                                },
                                _ => AnthropicBlockState::Ignored,
                            };
                            blocks.insert(idx, state);
                        }
                        "content_block_delta" => {
                            let idx =
                                val.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                            let delta = val.get("delta");
                            let dtype = delta
                                .and_then(|d| d.get("type"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            match dtype {
                                "text_delta" => {
                                    if let Some(text) = delta
                                        .and_then(|d| d.get("text"))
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
                                }
                                "input_json_delta" => {
                                    if let Some(part) = delta
                                        .and_then(|d| d.get("partial_json"))
                                        .and_then(|v| v.as_str())
                                    {
                                        if let Some(AnthropicBlockState::ToolUse {
                                            id,
                                            name,
                                            partial_json,
                                        }) = blocks.get_mut(&idx)
                                        {
                                            partial_json.push_str(part);
                                            if tx
                                                .send(Ok(ProviderStreamEvent::ToolCallDelta {
                                                    call_id: id.clone(),
                                                    tool_name: name.clone(),
                                                    partial_json: part.to_string(),
                                                }))
                                                .await
                                                .is_err()
                                            {
                                                return;
                                            }
                                        }
                                    }
                                }
                                _ => {
                                    // Never emit thinking_delta / signature_delta private chain-of-thought.
                                }
                            }
                        }
                        "content_block_stop" => {
                            let idx =
                                val.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                            if let Some(AnthropicBlockState::ToolUse {
                                id,
                                name,
                                partial_json,
                            }) = blocks.remove(&idx)
                            {
                                let raw = if partial_json.trim().is_empty() {
                                    "{}".to_string()
                                } else {
                                    partial_json
                                };
                                let args: serde_json::Value = match serde_json::from_str(&raw) {
                                    Ok(v) => v,
                                    Err(e) => {
                                        let _ = tx
                                            .send(Err(AppError::new(
                                                ErrorCode::MalformedProviderResponse,
                                                format!(
                                                    "Anthropic tool_use '{name}' produced invalid JSON arguments: {}",
                                                    redact_sensitive(&e.to_string())
                                                ),
                                                false,
                                            )))
                                            .await;
                                        return;
                                    }
                                };
                                if tx
                                    .send(Ok(ProviderStreamEvent::ToolCallComplete(
                                        ToolCallRequest {
                                            call_id: id,
                                            tool_name: name,
                                            arguments: args,
                                        },
                                    )))
                                    .await
                                    .is_err()
                                {
                                    return;
                                }
                            }
                        }
                        "message_delta" => {
                            if let Some(sr) =
                                val.pointer("/delta/stop_reason").and_then(|v| v.as_str())
                            {
                                stop_reason = match sr {
                                    "tool_use" => StopReason::ToolUse,
                                    "max_tokens" => StopReason::MaxTokens,
                                    _ => StopReason::EndTurn,
                                };
                            }
                            if let Some(out_tok) =
                                val.pointer("/usage/output_tokens").and_then(|v| v.as_u64())
                            {
                                output_tokens = out_tok;
                            }
                        }
                        "message_stop" => {
                            saw_message_stop = true;
                            break;
                        }
                        _ => {}
                    }
                }

                if saw_message_stop || is_eof {
                    break;
                }
            }

            if !saw_message_stop {
                let _ = tx
                    .send(Err(AppError::new(
                        ErrorCode::MalformedProviderResponse,
                        "Anthropic stream terminated unexpectedly before message_stop",
                        true,
                    )))
                    .await;
                return;
            }

            let _ = tx
                .send(Ok(ProviderStreamEvent::Usage(UsageStats {
                    input_tokens,
                    output_tokens,
                    is_estimated: false,
                })))
                .await;
            let _ = tx
                .send(Ok(ProviderStreamEvent::Finished(stop_reason)))
                .await;
        });

        Ok(rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::AgentMode;
    use crate::providers::transport::test_http::{spawn_mock_server, MockHttpResponse};
    use crate::providers::ToolDefinition;

    fn sample_req() -> ProviderRequest {
        ProviderRequest {
            session_id: "s1".into(),
            turn_id: "t1".into(),
            model_id: "claude-sonnet-4-5-20250929".into(),
            mode: AgentMode::Plan,
            prompt: "Inspect repo".into(),
            system_prompt: Some("Be concise.".into()),
            messages: Vec::new(),
            tools: vec![ToolDefinition {
                name: "read_file".into(),
                description: "Read file".into(),
                input_schema: serde_json::json!({"type": "object"}),
            }],
            max_output_tokens: Some(1024),
            temperature_tenths: Some(2),
            timeout_ms: 5000,
        }
    }

    #[tokio::test]
    async fn validates_credentials_discovers_paginated_models_and_streams_tools() {
        let page1 = serde_json::json!({
            "data": [{
                "id": "claude-sonnet-4-5-20250929",
                "display_name": "Claude Sonnet 4.5",
                "max_input_tokens": 200000,
                "lifecycle": "active"
            }],
            "has_more": true,
            "last_id": "claude-sonnet-4-5-20250929"
        })
        .to_string();
        let page2 = serde_json::json!({
            "data": [{
                "id": "claude-legacy-x",
                "display_name": "Claude Legacy",
                "max_input_tokens": 100000,
                "lifecycle": "deprecated"
            }],
            "has_more": false,
            "last_id": null
        })
        .to_string();

        let sse = concat!(
            "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":42}}}\n\n",
            "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"secret\"}}\n\n",
            "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"private cot\"}}\n\n",
            "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
            "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
            "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"Let me read.\"}}\n\n",
            "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":1}\n\n",
            "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":2,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_1\",\"name\":\"read_file\"}}\n\n",
            "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":2,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"path\\\":\"}}\n\n",
            "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":2,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"\\\"src/lib.rs\\\"}\"}}\n\n",
            "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":2}\n\n",
            "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\"},\"usage\":{\"output_tokens\":19}}\n\n",
            "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n"
        );
        let mid = sse.len() / 2;

        let (base_url, captured) = spawn_mock_server(vec![
            MockHttpResponse::json(
                200,
                "{\"data\":[{\"id\":\"claude-sonnet-4-5-20250929\"}],\"has_more\":false}",
            ),
            MockHttpResponse::json(200, &page1),
            MockHttpResponse::json(200, &page2),
            MockHttpResponse::sse_chunks(vec![
                (sse.as_bytes()[..mid].to_vec(), 0),
                (sse.as_bytes()[mid..].to_vec(), 5),
            ]),
        ])
        .await;

        let http = ProviderHttpClient::new_for_test_http().unwrap();
        let provider = AnthropicProvider::with_base_url(http, base_url);
        let secret = SecretString::new("sk-ant-test-key");

        let conn = provider
            .test_connection(Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        assert!(conn.ok);
        assert_eq!(conn.state, ProviderConnectionState::Validated);

        let models = provider
            .list_models(Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        assert!(models
            .iter()
            .any(|m| m.model_id == "claude-sonnet-4-5-20250929"
                && m.discovery_source == ModelDiscoverySource::Hybrid));
        assert!(models
            .iter()
            .any(|m| m.model_id == "claude-legacy-x" && m.is_deprecated));

        let mut rx = provider
            .stream(sample_req(), Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        let mut texts = Vec::new();
        let mut tools = Vec::new();
        let mut usage = None;
        let mut finished = None;
        while let Some(ev) = rx.recv().await {
            match ev.unwrap() {
                ProviderStreamEvent::TextDelta { text } => texts.push(text),
                ProviderStreamEvent::ToolCallComplete(t) => tools.push(t),
                ProviderStreamEvent::Usage(u) => usage = Some(u),
                ProviderStreamEvent::Finished(r) => finished = Some(r),
                _ => {}
            }
        }

        // Private thinking blocks must NEVER leak into TextDelta
        assert_eq!(texts.join(""), "Let me read.");
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].tool_name, "read_file");
        assert_eq!(tools[0].arguments["path"], "src/lib.rs");
        assert_eq!(usage.unwrap().input_tokens, 42);
        assert_eq!(finished, Some(StopReason::ToolUse));

        let reqs = captured.lock().unwrap();
        assert_eq!(reqs[0].method, "GET");
        assert_eq!(
            reqs[0].headers.get("x-api-key").map(String::as_str),
            Some("sk-ant-test-key")
        );
        assert_eq!(
            reqs[0].headers.get("anthropic-version").map(String::as_str),
            Some("2023-06-01")
        );
        assert_eq!(reqs[3].method, "POST");
        assert!(reqs[3].body.contains("\"system\":\"Be concise.\""));
    }

    #[tokio::test]
    async fn handles_auth_401_rate_limit_429_malformed_stream_and_redirect_rejection() {
        let (base_url, _) = spawn_mock_server(vec![
            MockHttpResponse::json(401, "{\"type\":\"error\",\"error\":{\"type\":\"authentication_error\",\"message\":\"invalid x-api-key sk-ant-secret123\"}}"),
            MockHttpResponse::json(429, "{\"type\":\"error\",\"error\":{\"type\":\"rate_limit_error\",\"message\":\"slow down\"}}"),
            MockHttpResponse::redirect("https://evil.example.com/steal"),
            MockHttpResponse::sse_chunks(vec![(b"event: message_start\ndata: {\"type\":\"message_start\"}\n\n".to_vec(), 0)]),
        ])
        .await;

        let http = ProviderHttpClient::new_for_test_http().unwrap();
        let provider = AnthropicProvider::with_base_url(http, base_url);
        let secret = SecretString::new("sk-ant-secret123");

        let auth = provider
            .test_connection(Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(auth.state, ProviderConnectionState::AuthenticationFailed);
        assert!(!auth.message.contains("sk-ant-secret123"));

        let rate = provider
            .test_connection(Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(rate.state, ProviderConnectionState::RateLimited);

        let redir = provider
            .test_connection(Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        assert!(!redir.ok);
        assert!(redir.message.contains("redirect"));

        let mut rx = provider
            .stream(sample_req(), Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        let truncated_err = rx.recv().await.unwrap().unwrap_err();
        assert_eq!(truncated_err.code, ErrorCode::MalformedProviderResponse);
    }
}
