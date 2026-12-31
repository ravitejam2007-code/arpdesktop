use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::credentials::SecretString;
use crate::domain::ProviderId;
use crate::errors::{AppError, ErrorCode};
use crate::security::redact_sensitive;

use super::curated::{curated_models_for_provider, merge_curated_and_live};
use super::openai_compat::{build_chat_completions_payload, drive_chat_completions_sse};
use super::transport::{require_secret, ProviderHttpClient, DEFAULT_HTTP_TIMEOUT_MS};
use super::{
    ChatProvider, ConnectionStatus, ModelDiscoverySource, ModelInfo, ProviderCapabilities,
    ProviderConnectionState, ProviderRequest, ProviderStreamEvent,
};

const DEFAULT_OPENROUTER_BASE_URL: &str = "https://openrouter.ai/api/v1";
const MAX_OPENROUTER_PAGES: usize = 10;

/// OpenRouter unified gateway adapter (`GET /api/v1/key`, `GET /api/v1/models`, `POST /api/v1/chat/completions`).
#[derive(Clone)]
pub struct OpenRouterProvider {
    http: ProviderHttpClient,
    base_url: String,
}

impl OpenRouterProvider {
    pub fn new(http: ProviderHttpClient) -> Self {
        Self {
            http,
            base_url: DEFAULT_OPENROUTER_BASE_URL.to_string(),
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
                AppError::invalid_input("OpenRouter API key contains invalid header characters")
            })?;
        headers.insert(AUTHORIZATION, auth_val);
        headers.insert(
            "HTTP-Referer",
            HeaderValue::from_static("https://arpcode.local"),
        );
        headers.insert("X-Title", HeaderValue::from_static("ARPCODE Desktop"));
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        Ok(headers)
    }
}

#[async_trait]
impl ChatProvider for OpenRouterProvider {
    fn provider_id(&self) -> ProviderId {
        ProviderId::Openrouter
    }

    fn display_name(&self) -> &'static str {
        "OpenRouter"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_live_model_discovery: true,
            supports_tool_calling: true,
            supports_streaming: true,
            requires_credential: true,
            is_test_only: false,
            discovery_note: "Live discovery reads supported_parameters and context_length per model; not all routed models support tool calling.",
            privacy_disclosure: "Requests sent via OpenRouter are routed to downstream model providers according to OpenRouter and upstream provider policies.",
        }
    }

    async fn list_models(
        &self,
        secret: Option<&SecretString>,
        cancel: CancellationToken,
    ) -> Result<Vec<ModelInfo>, AppError> {
        let curated = curated_models_for_provider(ProviderId::Openrouter);
        let headers = match secret {
            Some(s) => Self::auth_headers(s)?,
            None => {
                let mut h = HeaderMap::new();
                h.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
                h
            }
        };

        // Only perform live network discovery when called explicitly with a configured key
        if secret.is_none() {
            return Err(AppError::new(
                ErrorCode::MissingCredential,
                "Configure an OpenRouter API key to refresh live OpenRouter model metadata",
                false,
            ));
        }

        let mut live = Vec::new();
        let mut next_url = Some(format!("{}/models", self.base_url));

        for _ in 0..MAX_OPENROUTER_PAGES {
            let Some(url) = next_url.take() else {
                break;
            };
            let json = self
                .http
                .get_json(
                    ProviderId::Openrouter,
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
                    let base_name = item
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or(id)
                        .to_string();
                    let prompt_zero = item
                        .pointer("/pricing/prompt")
                        .and_then(|v| v.as_str())
                        .and_then(|s| s.parse::<f64>().ok())
                        .is_some_and(|p| p == 0.0);
                    let completion_zero = item
                        .pointer("/pricing/completion")
                        .and_then(|v| v.as_str())
                        .and_then(|s| s.parse::<f64>().ok())
                        .is_some_and(|p| p == 0.0);
                    let name = if prompt_zero
                        && completion_zero
                        && !id.ends_with(":free")
                        && !base_name.to_ascii_lowercase().contains("(free)")
                    {
                        format!("{base_name} (Free)")
                    } else {
                        base_name
                    };
                    let context_window = item
                        .get("context_length")
                        .and_then(|v| v.as_u64())
                        .or_else(|| {
                            item.pointer("/top_provider/context_length")
                                .and_then(|v| v.as_u64())
                        })
                        .and_then(|n| u32::try_from(n).ok())
                        .filter(|&n| n > 0);

                    let params_vec: Vec<&str> = item
                        .get("supported_parameters")
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.iter().filter_map(|p| p.as_str()).collect())
                        .unwrap_or_default();

                    let supports_tools = params_vec.contains(&"tools");
                    let supports_structured = if params_vec.is_empty() {
                        None
                    } else {
                        Some(params_vec.contains(&"structured_outputs"))
                    };
                    let supports_reasoning = if params_vec.is_empty() {
                        None
                    } else {
                        Some(
                            params_vec.contains(&"reasoning")
                                || params_vec.contains(&"include_reasoning"),
                        )
                    };
                    let supports_vision = item
                        .pointer("/architecture/input_modalities")
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.iter().any(|m| m.as_str() == Some("image")));

                    live.push(ModelInfo {
                        provider_id: ProviderId::Openrouter,
                        model_id: id.to_string(),
                        display_name: name,
                        context_window,
                        supports_tools,
                        supports_streaming: true,
                        supports_vision,
                        supports_structured_outputs: supports_structured,
                        supports_reasoning,
                        discovery_source: ModelDiscoverySource::Live,
                        is_deprecated: false,
                        is_available: true,
                    });
                }
            }

            if let Some(next_path) = json.pointer("/links/next").and_then(|v| v.as_str()) {
                if next_path.starts_with("http://127.0.0.1:") || next_path.starts_with("https://") {
                    next_url = Some(next_path.to_string());
                } else if next_path.starts_with("/api/v1/") {
                    if let Some(root) = self.base_url.strip_suffix("/api/v1") {
                        next_url = Some(format!("{root}{next_path}"));
                    }
                }
            }
        }

        Ok(merge_curated_and_live(
            ProviderId::Openrouter,
            curated,
            live,
        ))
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
                    provider_id: ProviderId::Openrouter,
                    state: ProviderConnectionState::NotConfigured,
                    message: "No OpenRouter API key configured.".to_string(),
                });
            }
        };

        let headers = Self::auth_headers(secret)?;
        // Authenticated key check (/api/v1/key) avoids false positives from public /models
        let url = format!("{}/key", self.base_url);
        match self
            .http
            .get_json(
                ProviderId::Openrouter,
                &url,
                headers,
                DEFAULT_HTTP_TIMEOUT_MS,
                &cancel,
            )
            .await
        {
            Ok(json) => {
                let limit = json.pointer("/data/limit").and_then(|v| v.as_f64());
                let remaining = json
                    .pointer("/data/limit_remaining")
                    .and_then(|v| v.as_f64());
                let is_free = json
                    .pointer("/data/is_free_tier")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);

                if !is_free && limit.is_some() && matches!(remaining, Some(r) if r <= 0.0) {
                    return Ok(ConnectionStatus {
                        ok: false,
                        provider_id: ProviderId::Openrouter,
                        state: ProviderConnectionState::InsufficientCredits,
                        message:
                            "OpenRouter API key authenticated, but credit limit remaining is 0."
                                .to_string(),
                    });
                }

                Ok(ConnectionStatus {
                    ok: true,
                    provider_id: ProviderId::Openrouter,
                    state: ProviderConnectionState::Validated,
                    message: redact_sensitive("Validated OpenRouter API key via GET /api/v1/key."),
                })
            }
            Err(classified) => Ok(ConnectionStatus {
                ok: false,
                provider_id: ProviderId::Openrouter,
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
        let secret = require_secret(ProviderId::Openrouter, secret)?;
        let headers = Self::auth_headers(secret)?;
        let body = build_chat_completions_payload(&request, false);
        let url = format!("{}/chat/completions", self.base_url);

        let response = self
            .http
            .post_json_stream(
                ProviderId::Openrouter,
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
            drive_chat_completions_sse(ProviderId::Openrouter, response, timeout_ms, cancel, tx)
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
    use crate::providers::{StopReason, ToolDefinition};

    #[tokio::test]
    async fn validates_openrouter_credits_discovers_capabilities_and_handles_midstream_errors() {
        let key_ok = "{\"data\":{\"label\":\"sk-or-v1-abc\",\"limit\":50.0,\"limit_remaining\":12.5,\"is_free_tier\":false}}";
        let key_empty = "{\"data\":{\"label\":\"sk-or-v1-abc\",\"limit\":10.0,\"limit_remaining\":0.0,\"is_free_tier\":false}}";
        let models_json = serde_json::json!({
            "data": [
                {
                    "id": "meta-llama/llama-3.3-70b-instruct",
                    "name": "Llama 3.3 70B",
                    "context_length": 131072,
                    "supported_parameters": ["temperature", "max_tokens"],
                    "architecture": { "input_modalities": ["text"] }
                },
                {
                    "id": "anthropic/claude-sonnet-4",
                    "name": "Claude Sonnet 4",
                    "context_length": 200000,
                    "supported_parameters": ["tools", "reasoning"],
                    "architecture": { "input_modalities": ["text", "image"] }
                }
            ]
        })
        .to_string();

        let sse_ok = concat!(
            "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Router OK\"},\"finish_reason\":null}]}\n\n",
            "data: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":9,\"completion_tokens\":4}}\n\n",
            "data: [DONE]\n\n"
        );
        let sse_mid_err =
            "data: {\"error\":{\"code\":402,\"message\":\"Out of credits mid-stream\"}}\n\n";

        let (base_url, _) = spawn_mock_server(vec![
            MockHttpResponse::json(200, key_ok),
            MockHttpResponse::json(200, key_empty),
            MockHttpResponse::json(200, &models_json),
            MockHttpResponse::sse_chunks(vec![(sse_ok.as_bytes().to_vec(), 0)]),
            MockHttpResponse::sse_chunks(vec![(sse_mid_err.as_bytes().to_vec(), 0)]),
        ])
        .await;

        let http = ProviderHttpClient::new_for_test_http().unwrap();
        let provider = OpenRouterProvider::with_base_url(http, base_url);
        let secret = SecretString::new("sk-or-v1-test");

        assert_eq!(
            provider
                .test_connection(Some(&secret), CancellationToken::new())
                .await
                .unwrap()
                .state,
            ProviderConnectionState::Validated
        );
        assert_eq!(
            provider
                .test_connection(Some(&secret), CancellationToken::new())
                .await
                .unwrap()
                .state,
            ProviderConnectionState::InsufficientCredits
        );

        let models = provider
            .list_models(Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        let llama = models
            .iter()
            .find(|m| m.model_id == "meta-llama/llama-3.3-70b-instruct")
            .unwrap();
        // Does NOT falsely claim tool support when supported_parameters omits "tools"
        assert!(!llama.supports_tools);
        let claude = models
            .iter()
            .find(|m| m.model_id == "anthropic/claude-sonnet-4")
            .unwrap();
        assert!(claude.supports_tools);
        assert_eq!(claude.supports_vision, Some(true));

        let req = ProviderRequest {
            session_id: "s1".into(),
            turn_id: "t1".into(),
            model_id: "anthropic/claude-sonnet-4".into(),
            mode: AgentMode::Build,
            prompt: "hi".into(),
            system_prompt: None,
            messages: Vec::new(),
            tools: vec![ToolDefinition {
                name: "list_files".into(),
                description: "List".into(),
                input_schema: serde_json::json!({"type": "object"}),
            }],
            max_output_tokens: None,
            temperature_tenths: None,
            timeout_ms: 5000,
        };

        let mut rx = provider
            .stream(req.clone(), Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        let mut saw_finish = false;
        while let Some(ev) = rx.recv().await {
            if let Ok(ProviderStreamEvent::Finished(StopReason::EndTurn)) = ev {
                saw_finish = true;
            }
        }
        assert!(saw_finish);

        let mut rx_err = provider
            .stream(req, Some(&secret), CancellationToken::new())
            .await
            .unwrap();
        let err = rx_err.recv().await.unwrap().unwrap_err();
        assert!(err.message.contains("Out of credits mid-stream"));
    }
}
