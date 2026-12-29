use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::credentials::SecretString;
use crate::domain::ProviderId;
use crate::errors::AppError;

use super::curated::{curated_models_for_provider, merge_curated_and_live};
use super::openai_compat::{build_chat_completions_payload, drive_chat_completions_sse};
use super::transport::{require_secret, ProviderHttpClient, DEFAULT_HTTP_TIMEOUT_MS};
use super::{
    ChatProvider, ConnectionStatus, ModelDiscoverySource, ModelInfo, ProviderCapabilities,
    ProviderConnectionState, ProviderRequest, ProviderStreamEvent,
};

const DEFAULT_OPENAI_BASE_URL: &str = "https://api.openai.com/v1";
const MAX_OPENAI_PAGES: usize = 10;

/// OpenAI Chat Completions & Models API adapter (`ADR-003`).
///
/// Uses `POST /v1/chat/completions` (`stream: true`, `stream_options: { include_usage: true }`,
/// `max_completion_tokens`) rather than server-stateful `previous_response_id` so ARPCODE keeps
/// full conversation history and compaction strictly local in SQLite (`ADR-002`, `ADR-007`).
#[derive(Clone)]
pub struct OpenAIProvider {
    http: ProviderHttpClient,
    base_url: String,
}

impl OpenAIProvider {
    pub fn new(http: ProviderHttpClient) -> Self {
        Self {
            http,
            base_url: DEFAULT_OPENAI_BASE_URL.to_string(),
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
        let auth_val = HeaderValue::from_str(&format!("Bearer {}", secret.expose_secret()))
            .map_err(|_| {
                AppError::invalid_input("OpenAI API key contains invalid header characters")
            })?;
        headers.insert(AUTHORIZATION, auth_val);
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        Ok(headers)
    }

    /// Reasoning models (`o1`, `o3`, `o4`) reject custom `temperature` in Chat Completions.
    pub fn is_reasoning_only_model(model_id: &str) -> bool {
        let m = model_id.trim().to_ascii_lowercase();
        m == "o1"
            || m == "o3"
            || m == "o4"
            || m.starts_with("o1-")
            || m.starts_with("o3-")
            || m.starts_with("o4-")
    }
}

#[async_trait]
impl ChatProvider for OpenAIProvider {
    fn provider_id(&self) -> ProviderId {
        ProviderId::Openai
    }

    fn display_name(&self) -> &'static str {
        "OpenAI"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_live_model_discovery: true,
            supports_tool_calling: true,
            supports_streaming: true,
            requires_credential: true,
            is_test_only: false,
            discovery_note: "GET /v1/models lists model IDs without context or tool-call flags; capabilities come from curated metadata.",
            privacy_disclosure: "Prompts and attached context are transmitted over HTTPS to OpenAI Chat Completions API.",
        }
    }

    async fn list_models(
        &self,
        secret: Option<&SecretString>,
        cancel: CancellationToken,
    ) -> Result<Vec<ModelInfo>, AppError> {
        let curated = curated_models_for_provider(ProviderId::Openai);
        let secret = require_secret(ProviderId::Openai, secret)?;
        let headers = Self::auth_headers(secret)?;

        let mut live = Vec::new();
        let mut after: Option<String> = None;

        for _ in 0..MAX_OPENAI_PAGES {
            let url = match &after {
                Some(cursor) => format!("{}/models?after={cursor}", self.base_url),
                None => format!("{}/models", self.base_url),
            };
            let json = self
                .http
                .get_json(
                    ProviderId::Openai,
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
                    let is_deprecated =
                        item.get("shutdown_date").and_then(|v| v.as_str()).is_some();

                    live.push(ModelInfo {
                        provider_id: ProviderId::Openai,
                        model_id: id.to_string(),
                        display_name: id.to_string(),
                        context_window: None,
                        supports_tools: false,
                        supports_streaming: true,
                        supports_vision: None,
                        supports_structured_outputs: None,
                        supports_reasoning: if Self::is_reasoning_only_model(id) {
                            Some(true)
                        } else {
                            None
                        },
                        discovery_source: ModelDiscoverySource::Live,
                        is_deprecated,
                        is_available: true,
                    });
                }
            }

            let has_more = json
                .get("has_more")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let next_id = json
                .get("last_id")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            if has_more {
                if let Some(cursor) = next_id {
                    after = Some(cursor);
                    continue;
                }
            }
            break;
        }

        Ok(merge_curated_and_live(ProviderId::Openai, curated, live))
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
                    provider_id: ProviderId::Openai,
                    state: ProviderConnectionState::NotConfigured,
                    message: "No OpenAI API key configured.".to_string(),
                });
            }
        };

        let headers = Self::auth_headers(secret)?;
        let url = format!("{}/models", self.base_url);
        match self
            .http
            .get_json(
                ProviderId::Openai,
                &url,
                headers,
                DEFAULT_HTTP_TIMEOUT_MS,
                &cancel,
            )
            .await
        {
            Ok(_) => Ok(ConnectionStatus {
                ok: true,
                provider_id: ProviderId::Openai,
                state: ProviderConnectionState::Validated,
                message: "Validated OpenAI API key via GET /v1/models.".to_string(),
            }),
            Err(classified) => Ok(ConnectionStatus {
                ok: false,
                provider_id: ProviderId::Openai,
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
        let secret = require_secret(ProviderId::Openai, secret)?;
        let headers = Self::auth_headers(secret)?;
        let omit_temp = Self::is_reasoning_only_model(&request.model_id);
        let body = build_chat_completions_payload(&request, omit_temp);
        let url = format!("{}/chat/completions", self.base_url);

        let response = self
            .http
            .post_json_stream(
                ProviderId::Openai,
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
            drive_chat_completions_sse(ProviderId::Openai, response, timeout_ms, cancel, tx).await;
        });

        Ok(rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::AgentMode;
    use crate::providers::transport::test_http::{spawn_mock_server, MockHttpResponse};
    use crate::providers::{StopReason, ToolDefinition};

    #[tokio::test]
    async fn handles_openai_models_reasoning_temperature_omission_and_tool_deltas() {
        let models_json = serde_json::json!({
            "object": "list",
            "data": [
                { "id": "gpt-4.1", "object": "model", "shutdown_date": null },
                { "id": "o4-mini", "object": "model", "shutdown_date": null },
                { "id": "legacy-test", "object": "model", "shutdown_date": "2026-01-01" }
            ],
            "has_more": false
        })
        .to_string();

        let sse_tools = concat!(
            "data: {\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"Running \"},\"finish_reason\":null}]}\n\n",
            "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"tool...\"},\"finish_reason\":null}]}\n\n",
            "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_oai1\",\"type\":\"function\",\"function\":{\"name\":\"search_workspace\",\"arguments\":\"{\\\"q\\\":\"}}]},\"finish_reason\":null}]}\n\n",
            "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"\\\"main\\\"}\"}}]},\"finish_reason\":\"tool_calls\"}]}\n\n",
            "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":60,\"completion_tokens\":22}}\n\n",
            "data: [DONE]\n\n"
        );

        let (base_url, captured) = spawn_mock_server(vec![
            MockHttpResponse::json(200, &models_json),
            MockHttpResponse::json(200, &models_json),
            MockHttpResponse::sse_chunks(vec![(sse_tools.as_bytes().to_vec(), 0)]),
        ])
        .await;

        let http = ProviderHttpClient::new_for_test_http().unwrap();
        let provider = OpenAIProvider::with_base_url(http, base_url);
        let secret = SecretString::new("sk-proj-testkey");

        let conn = provider
            .test_connection(Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        assert!(conn.ok);

        let models = provider
            .list_models(Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        assert!(
            models
                .iter()
                .any(|m| m.model_id == "gpt-4.1"
                    && m.discovery_source == ModelDiscoverySource::Hybrid)
        );
        assert!(models
            .iter()
            .any(|m| m.model_id == "legacy-test" && m.is_deprecated));

        let req = ProviderRequest {
            session_id: "s1".into(),
            turn_id: "t1".into(),
            model_id: "o4-mini".into(),
            mode: AgentMode::Plan,
            prompt: "Find main".into(),
            system_prompt: None,
            messages: Vec::new(),
            tools: vec![ToolDefinition {
                name: "search_workspace".into(),
                description: "Search".into(),
                input_schema: serde_json::json!({"type": "object"}),
            }],
            max_output_tokens: Some(2048),
            temperature_tenths: Some(5),
            timeout_ms: 5000,
        };

        let mut rx = provider
            .stream(req, Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        let mut text_acc = String::new();
        let mut tools = Vec::new();
        let mut finish = None;
        let mut usage = None;
        while let Some(ev) = rx.recv().await {
            match ev.unwrap() {
                ProviderStreamEvent::TextDelta { text } => text_acc.push_str(&text),
                ProviderStreamEvent::ToolCallComplete(tc) => tools.push(tc),
                ProviderStreamEvent::Usage(u) => usage = Some(u),
                ProviderStreamEvent::Finished(r) => finish = Some(r),
                _ => {}
            }
        }
        assert_eq!(text_acc, "Running tool...");
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].arguments["q"], "main");
        assert_eq!(finish, Some(StopReason::ToolUse));
        assert_eq!(usage.unwrap().input_tokens, 60);

        let sent = &captured.lock().unwrap()[2].body;
        let sent_json: serde_json::Value = serde_json::from_str(sent).unwrap();
        assert!(sent_json.get("temperature").is_none());
        assert_eq!(sent_json["max_completion_tokens"], 2048);
    }
}
