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

const DEFAULT_GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com";
const MAX_GEMINI_PAGES: usize = 20;

/// Google Gemini REST API adapter (`v1beta`).
/// Passes credentials exclusively via the `x-goog-api-key` header (never URL query strings).
#[derive(Clone)]
pub struct GeminiProvider {
    http: ProviderHttpClient,
    base_url: String,
}

impl GeminiProvider {
    pub fn new(http: ProviderHttpClient) -> Self {
        Self {
            http,
            base_url: DEFAULT_GEMINI_BASE_URL.to_string(),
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
            AppError::invalid_input("Gemini API key contains invalid header characters")
        })?;
        headers.insert("x-goog-api-key", key_header);
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        Ok(headers)
    }

    pub fn serialize_generate_content_request(request: &ProviderRequest) -> serde_json::Value {
        let mut contents = Vec::new();
        let mut system_parts = Vec::new();
        if let Some(sys) = request
            .system_prompt
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            system_parts.push(serde_json::json!({ "text": sys }));
        }

        if request.messages.is_empty() {
            contents.push(serde_json::json!({
                "role": "user",
                "parts": [{ "text": request.prompt }],
            }));
        } else {
            for m in &request.messages {
                if m.role == "system" {
                    system_parts.push(serde_json::json!({ "text": m.content }));
                    continue;
                }
                let role = if m.role == "assistant" {
                    "model"
                } else {
                    "user"
                };
                contents.push(serde_json::json!({
                    "role": role,
                    "parts": [{ "text": m.content }],
                }));
            }
        }

        let mut body = serde_json::json!({
            "contents": contents,
        });

        if let Some(obj) = body.as_object_mut() {
            if !system_parts.is_empty() {
                obj.insert(
                    "systemInstruction".to_string(),
                    serde_json::json!({ "parts": system_parts }),
                );
            }
            if !request.tools.is_empty() {
                let decls: Vec<serde_json::Value> = request
                    .tools
                    .iter()
                    .map(|t| {
                        serde_json::json!({
                            "name": t.name,
                            "description": t.description,
                            "parameters": t.input_schema,
                        })
                    })
                    .collect();
                obj.insert(
                    "tools".to_string(),
                    serde_json::json!([{ "functionDeclarations": decls }]),
                );
            }

            let mut gen_cfg = serde_json::Map::new();
            if let Some(max_tok) = request.max_output_tokens {
                gen_cfg.insert("maxOutputTokens".to_string(), serde_json::json!(max_tok));
            }
            if let Some(temp) = request.temperature_tenths {
                gen_cfg.insert(
                    "temperature".to_string(),
                    serde_json::json!(f64::from(temp) / 10.0),
                );
            }
            if !gen_cfg.is_empty() {
                obj.insert(
                    "generationConfig".to_string(),
                    serde_json::Value::Object(gen_cfg),
                );
            }
        }

        body
    }
}

#[async_trait]
impl ChatProvider for GeminiProvider {
    fn provider_id(&self) -> ProviderId {
        ProviderId::Google
    }

    fn display_name(&self) -> &'static str {
        "Google Gemini"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_live_model_discovery: true,
            supports_tool_calling: true,
            supports_streaming: true,
            requires_credential: true,
            is_test_only: false,
            discovery_note: "GET /v1beta/models reports supportedGenerationMethods and inputTokenLimit; tool support derives from curated verification.",
            privacy_disclosure: "Prompts and attached context are transmitted over HTTPS to Google Gemini API with header-based x-goog-api-key auth.",
        }
    }

    async fn list_models(
        &self,
        secret: Option<&SecretString>,
        cancel: CancellationToken,
    ) -> Result<Vec<ModelInfo>, AppError> {
        let curated = curated_models_for_provider(ProviderId::Google);
        let secret = require_secret(ProviderId::Google, secret)?;
        let headers = Self::auth_headers(secret)?;

        let mut live = Vec::new();
        let mut page_token: Option<String> = None;

        for _ in 0..MAX_GEMINI_PAGES {
            let url = match &page_token {
                Some(tok) => format!("{}/v1beta/models?pageToken={tok}", self.base_url),
                None => format!("{}/v1beta/models", self.base_url),
            };
            let json = self
                .http
                .get_json(
                    ProviderId::Google,
                    &url,
                    headers.clone(),
                    DEFAULT_HTTP_TIMEOUT_MS,
                    &cancel,
                )
                .await
                .map_err(|c| c.error)?;

            if let Some(items) = json.get("models").and_then(|v| v.as_array()) {
                for item in items {
                    let supports_generate = item
                        .get("supportedGenerationMethods")
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.iter().any(|m| m.as_str() == Some("generateContent")))
                        .unwrap_or(false);
                    if !supports_generate {
                        continue;
                    }

                    let raw_name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    let model_id = raw_name.strip_prefix("models/").unwrap_or(raw_name).trim();
                    if model_id.is_empty() {
                        continue;
                    }
                    let display_name = item
                        .get("displayName")
                        .and_then(|v| v.as_str())
                        .unwrap_or(model_id)
                        .to_string();
                    let context_window = item
                        .get("inputTokenLimit")
                        .and_then(|v| v.as_u64())
                        .and_then(|n| u32::try_from(n).ok())
                        .filter(|&n| n > 0);

                    live.push(ModelInfo {
                        provider_id: ProviderId::Google,
                        model_id: model_id.to_string(),
                        display_name,
                        context_window,
                        supports_tools: false,
                        supports_streaming: true,
                        supports_vision: None,
                        supports_structured_outputs: None,
                        supports_reasoning: None,
                        discovery_source: ModelDiscoverySource::Live,
                        is_deprecated: false,
                        is_available: true,
                    });
                }
            }

            if let Some(next) = json
                .get("nextPageToken")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
            {
                page_token = Some(next.to_string());
                continue;
            }
            break;
        }

        Ok(merge_curated_and_live(ProviderId::Google, curated, live))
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
                    provider_id: ProviderId::Google,
                    state: ProviderConnectionState::NotConfigured,
                    message: "No Google Gemini API key configured.".to_string(),
                });
            }
        };

        let headers = Self::auth_headers(secret)?;
        let url = format!("{}/v1beta/models?pageSize=1", self.base_url);
        match self
            .http
            .get_json(
                ProviderId::Google,
                &url,
                headers,
                DEFAULT_HTTP_TIMEOUT_MS,
                &cancel,
            )
            .await
        {
            Ok(_) => Ok(ConnectionStatus {
                ok: true,
                provider_id: ProviderId::Google,
                state: ProviderConnectionState::Validated,
                message: "Validated Google Gemini API key via GET /v1beta/models.".to_string(),
            }),
            Err(classified) => Ok(ConnectionStatus {
                ok: false,
                provider_id: ProviderId::Google,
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
        let secret = require_secret(ProviderId::Google, secret)?;
        let headers = Self::auth_headers(secret)?;
        let clean_model = request
            .model_id
            .strip_prefix("models/")
            .unwrap_or(&request.model_id);
        let url = format!(
            "{}/v1beta/models/{clean_model}:streamGenerateContent?alt=sse",
            self.base_url
        );
        let body = Self::serialize_generate_content_request(&request);

        let mut response = self
            .http
            .post_json_stream(
                ProviderId::Google,
                &url,
                headers,
                &body,
                request.timeout_ms,
                &cancel,
            )
            .await
            .map_err(|c| c.error)?;

        let timeout_ms = request.timeout_ms;
        let (tx, rx) = mpsc::channel(64);

        tokio::spawn(async move {
            let mut parser = SseFrameParser::new();
            let mut latest_usage: Option<UsageStats> = None;
            let mut stop_reason = StopReason::EndTurn;
            let mut emitted_tool_call = false;
            let mut saw_terminal_candidate = false;
            let mut call_seq: usize = 0;

            let deadline = tokio::time::sleep(Duration::from_millis(timeout_ms));
            tokio::pin!(deadline);

            loop {
                let (frames, is_eof) = match read_next_sse_batch(
                    ProviderId::Google,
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
                                        "Gemini emitted malformed SSE JSON: {}",
                                        redact_sensitive(&e.to_string())
                                    ),
                                    false,
                                )))
                                .await;
                            return;
                        }
                    };

                    if let Some(block_reason) = val
                        .pointer("/promptFeedback/blockReason")
                        .and_then(|v| v.as_str())
                    {
                        let _ = tx
                            .send(Err(AppError::new(
                                ErrorCode::PermissionDenied,
                                format!(
                                    "Gemini blocked prompt ({block_reason}); no output generated."
                                ),
                                false,
                            )))
                            .await;
                        return;
                    }

                    if let Some(u) = val.get("usageMetadata") {
                        let prompt = u
                            .get("promptTokenCount")
                            .and_then(|n| n.as_u64())
                            .unwrap_or(0);
                        let cand = u
                            .get("candidatesTokenCount")
                            .and_then(|n| n.as_u64())
                            .unwrap_or(0);
                        latest_usage = Some(UsageStats {
                            input_tokens: prompt,
                            output_tokens: cand,
                            is_estimated: false,
                        });
                    }

                    if let Some(cand) = val
                        .get("candidates")
                        .and_then(|c| c.as_array())
                        .and_then(|a| a.first())
                    {
                        if let Some(parts) =
                            cand.pointer("/content/parts").and_then(|p| p.as_array())
                        {
                            for part in parts {
                                if let Some(text) = part
                                    .get("text")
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

                                if let Some(fc) = part.get("functionCall") {
                                    let Some(name) = fc.get("name").and_then(|v| v.as_str()) else {
                                        let _ = tx
                                            .send(Err(AppError::new(
                                                ErrorCode::MalformedProviderResponse,
                                                "Gemini functionCall omitted required name",
                                                false,
                                            )))
                                            .await;
                                        return;
                                    };
                                    call_seq += 1;
                                    let call_id = format!("gemini_call_{call_seq}");
                                    let args = fc
                                        .get("args")
                                        .cloned()
                                        .unwrap_or_else(|| serde_json::json!({}));
                                    let partial_json = args.to_string();

                                    if tx
                                        .send(Ok(ProviderStreamEvent::ToolCallDelta {
                                            call_id: call_id.clone(),
                                            tool_name: name.to_string(),
                                            partial_json,
                                        }))
                                        .await
                                        .is_err()
                                    {
                                        return;
                                    }
                                    if tx
                                        .send(Ok(ProviderStreamEvent::ToolCallComplete(
                                            ToolCallRequest {
                                                call_id,
                                                tool_name: name.to_string(),
                                                arguments: args,
                                            },
                                        )))
                                        .await
                                        .is_err()
                                    {
                                        return;
                                    }
                                    emitted_tool_call = true;
                                }
                            }
                        }

                        if let Some(fr) = cand.get("finishReason").and_then(|v| v.as_str()) {
                            match fr {
                                "STOP" => {
                                    saw_terminal_candidate = true;
                                    stop_reason = if emitted_tool_call {
                                        StopReason::ToolUse
                                    } else {
                                        StopReason::EndTurn
                                    };
                                }
                                "MAX_TOKENS" => {
                                    saw_terminal_candidate = true;
                                    stop_reason = StopReason::MaxTokens;
                                }
                                "SAFETY" | "RECITATION" | "BLOCKLIST" | "PROHIBITED_CONTENT"
                                | "SPII" => {
                                    let _ = tx
                                        .send(Err(AppError::new(
                                            ErrorCode::PermissionDenied,
                                            format!(
                                                "Gemini halted output due to {fr} policy filter."
                                            ),
                                            false,
                                        )))
                                        .await;
                                    return;
                                }
                                "MALFORMED_FUNCTION_CALL" => {
                                    let _ = tx
                                        .send(Err(AppError::new(
                                            ErrorCode::MalformedProviderResponse,
                                            "Gemini reported MALFORMED_FUNCTION_CALL.",
                                            false,
                                        )))
                                        .await;
                                    return;
                                }
                                _ => {
                                    saw_terminal_candidate = true;
                                }
                            }
                        }
                    }
                }

                if is_eof {
                    break;
                }
            }

            if !saw_terminal_candidate && !emitted_tool_call {
                let _ = tx
                    .send(Err(AppError::new(
                        ErrorCode::MalformedProviderResponse,
                        "Gemini stream ended unexpectedly without finishReason",
                        true,
                    )))
                    .await;
                return;
            }

            if let Some(usage) = latest_usage {
                let _ = tx.send(Ok(ProviderStreamEvent::Usage(usage))).await;
            }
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

    #[tokio::test]
    async fn authenticates_via_header_streams_function_call_and_surfaces_safety_blocks() {
        let models_json = serde_json::json!({
            "models": [
                {
                    "name": "models/gemini-2.5-pro",
                    "displayName": "Gemini 2.5 Pro",
                    "inputTokenLimit": 1048576,
                    "supportedGenerationMethods": ["generateContent", "countTokens"]
                },
                {
                    "name": "models/embedding-001",
                    "displayName": "Embedding",
                    "supportedGenerationMethods": ["embedContent"]
                }
            ]
        })
        .to_string();

        let sse_fn = concat!(
            "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Checking repository.\"}]},\"role\":\"model\"}]}\n\n",
            "data: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"name\":\"git_status\",\"args\":{\"verbose\":true}}}]},\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"promptTokenCount\":25,\"candidatesTokenCount\":14}}\n\n"
        );
        let sse_safety =
            "data: {\"candidates\":[{\"content\":{\"parts\":[]},\"finishReason\":\"SAFETY\"}]}\n\n";

        let (base_url, captured) = spawn_mock_server(vec![
            MockHttpResponse::json(200, "{\"models\":[]}"),
            MockHttpResponse::json(200, &models_json),
            MockHttpResponse::sse_chunks(vec![(sse_fn.as_bytes().to_vec(), 0)]),
            MockHttpResponse::sse_chunks(vec![(sse_safety.as_bytes().to_vec(), 0)]),
        ])
        .await;

        let http = ProviderHttpClient::new_for_test_http().unwrap();
        let provider = GeminiProvider::with_base_url(http, base_url);
        let secret = SecretString::new("AIzaTestGeminiSecret");

        let conn = provider
            .test_connection(Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        assert!(conn.ok);

        let models = provider
            .list_models(Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        assert!(models.iter().any(|m| m.model_id == "gemini-2.5-pro"));
        // Must filter out non-generateContent embedding models cleanly
        assert!(!models.iter().any(|m| m.model_id == "embedding-001"));

        let req = ProviderRequest {
            session_id: "s1".into(),
            turn_id: "t1".into(),
            model_id: "gemini-2.5-pro".into(),
            mode: AgentMode::Plan,
            prompt: "Run git status".into(),
            system_prompt: Some("Safe rules".into()),
            messages: Vec::new(),
            tools: vec![ToolDefinition {
                name: "git_status".into(),
                description: "Inspect git".into(),
                input_schema: serde_json::json!({"type": "OBJECT"}),
            }],
            max_output_tokens: Some(1024),
            temperature_tenths: None,
            timeout_ms: 5000,
        };

        let mut rx = provider
            .stream(req.clone(), Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        let mut texts = String::new();
        let mut calls = Vec::new();
        let mut finish = None;
        let mut usage = None;
        while let Some(ev) = rx.recv().await {
            match ev.unwrap() {
                ProviderStreamEvent::TextDelta { text } => texts.push_str(&text),
                ProviderStreamEvent::ToolCallComplete(c) => calls.push(c),
                ProviderStreamEvent::Usage(u) => usage = Some(u),
                ProviderStreamEvent::Finished(r) => finish = Some(r),
                _ => {}
            }
        }
        assert_eq!(texts, "Checking repository.");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].tool_name, "git_status");
        assert_eq!(finish, Some(StopReason::ToolUse));
        assert_eq!(usage.unwrap().output_tokens, 14);

        // Safety-blocked response must emit an explicit PermissionDenied error rather than fake text
        let mut rx_block = provider
            .stream(req, Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        let block_err = rx_block.recv().await.unwrap().unwrap_err();
        assert_eq!(block_err.code, ErrorCode::PermissionDenied);
        assert!(block_err.message.contains("SAFETY"));

        // Confirm API key NEVER appeared in URL query parameters
        let reqs = captured.lock().unwrap();
        for r in reqs.iter() {
            assert!(!r.target.contains("AIza"));
            assert_eq!(
                r.headers.get("x-goog-api-key").map(String::as_str),
                Some("AIzaTestGeminiSecret")
            );
        }
    }
}
