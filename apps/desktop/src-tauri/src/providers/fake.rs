use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::credentials::SecretString;
use crate::domain::ProviderId;
use crate::errors::{AppError, ErrorCode};

use super::curated::curated_models_for_provider;
use super::{
    ChatProvider, ConnectionStatus, ModelInfo, ProviderCapabilities, ProviderConnectionState,
    ProviderRequest, ProviderStreamEvent, StopReason, ToolCallRequest, UsageStats,
};

/// Scriptable deterministic fixtures supported by `FakeProvider` without external network calls.
#[derive(Debug, Clone)]
pub enum FakeScenario {
    Normal {
        text: String,
        usage: UsageStats,
    },
    StreamingChunks {
        chunks: Vec<String>,
        chunk_delay_ms: u64,
        usage: UsageStats,
    },
    ToolCall {
        preface: String,
        tool_name: String,
        call_id: String,
        arguments: serde_json::Value,
        usage: UsageStats,
    },
    Error {
        code: ErrorCode,
        message: String,
        retryable: bool,
    },
    SimulatedTimeout {
        delay_ms: u64,
    },
}

/// Deterministic offline AI provider for Stage 3+ automated testing and UI verification.
#[derive(Clone)]
pub struct FakeProvider {
    scenarios: Arc<Mutex<VecDeque<FakeScenario>>>,
}

impl Default for FakeProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeProvider {
    pub fn new() -> Self {
        Self {
            scenarios: Arc::new(Mutex::new(VecDeque::new())),
        }
    }

    pub fn enqueue(&self, scenario: FakeScenario) {
        if let Ok(mut queue) = self.scenarios.lock() {
            queue.push_back(scenario);
        }
    }

    fn pop_or_default(&self, request: &ProviderRequest) -> FakeScenario {
        if let Ok(mut queue) = self.scenarios.lock() {
            if let Some(next) = queue.pop_front() {
                return next;
            }
        }
        if request
            .system_prompt
            .as_deref()
            .unwrap_or("")
            .contains("ARPCODE_COMPACTION_TASK")
        {
            let msg_count = request.messages.len();
            let chunks = vec![
                "### Offline Test Summary (`FakeProvider`)\n\n".to_string(),
                format!("- **Messages Covered:** {msg_count}\n"),
                "- **Objectives & Context:** Deterministic offline summary preserving conversation state.\n".to_string(),
                "- **Decisions & Constraints:** Original transcript retained in SQLite (`session_summaries`).\n".to_string(),
                "- **Next Steps:** Continue with follow-up prompts using compacted context.\n".to_string(),
            ];
            return FakeScenario::StreamingChunks {
                chunks,
                chunk_delay_ms: 40,
                usage: UsageStats {
                    input_tokens: 42,
                    output_tokens: 38,
                    is_estimated: false,
                },
            };
        }
        let preview: String = request.prompt.trim().chars().take(120).collect();
        let chunks = vec![
            "**Offline Test Output (`FakeProvider`)**\n\n".to_string(),
            format!("Received your prompt: _{preview}_\n\n"),
            "Here is a deterministic streaming response demonstrating Markdown rendering "
                .to_string(),
            "and syntax-highlighted code blocks without contacting any external AI API.\n\n"
                .to_string(),
            "### Sample Code\n\n".to_string(),
            "```rust\n".to_string(),
            "pub fn greet(name: &str) -> String {\n".to_string(),
            "    format!(\"Hello, {name} from ARPCODE!\")\n".to_string(),
            "}\n".to_string(),
            "```\n\n".to_string(),
            "> **Note:** Connect a BYOK provider in **Provider Settings** ".to_string(),
            "to send requests to a live cloud model.\n".to_string(),
        ];
        FakeScenario::StreamingChunks {
            chunks,
            chunk_delay_ms: 45,
            usage: UsageStats {
                input_tokens: 24,
                output_tokens: 68,
                is_estimated: false,
            },
        }
    }
}

#[async_trait]
impl ChatProvider for FakeProvider {
    fn provider_id(&self) -> ProviderId {
        ProviderId::Fake
    }

    fn display_name(&self) -> &'static str {
        "FakeProvider (Offline Test)"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_live_model_discovery: false,
            supports_tool_calling: true,
            supports_streaming: true,
            requires_credential: false,
            is_test_only: true,
            discovery_note: "Offline deterministic test provider with curated mock models only.",
            privacy_disclosure:
                "No external network traffic; runs strictly offline for automated testing.",
        }
    }

    async fn list_models(
        &self,
        _secret: Option<&SecretString>,
        _cancel: CancellationToken,
    ) -> Result<Vec<ModelInfo>, AppError> {
        Ok(curated_models_for_provider(ProviderId::Fake))
    }

    async fn test_connection(
        &self,
        _secret: Option<&SecretString>,
        _cancel: CancellationToken,
    ) -> Result<ConnectionStatus, AppError> {
        Ok(ConnectionStatus {
            ok: true,
            provider_id: ProviderId::Fake,
            state: ProviderConnectionState::Validated,
            message: "FakeProvider ready offline (no network requests)".to_string(),
        })
    }

    async fn stream(
        &self,
        request: ProviderRequest,
        _secret: Option<&SecretString>,
        cancel: CancellationToken,
    ) -> Result<mpsc::Receiver<Result<ProviderStreamEvent, AppError>>, AppError> {
        let scenario = self.pop_or_default(&request);
        let (tx, rx) = mpsc::channel(32);

        tokio::spawn(async move {
            match scenario {
                FakeScenario::Normal { text, usage } => {
                    if cancel.is_cancelled() {
                        let _ = tx
                            .send(Err(AppError::cancelled("Cancelled before response")))
                            .await;
                        return;
                    }
                    let _ = tx.send(Ok(ProviderStreamEvent::TextDelta { text })).await;
                    let _ = tx.send(Ok(ProviderStreamEvent::Usage(usage))).await;
                    let _ = tx
                        .send(Ok(ProviderStreamEvent::Finished(StopReason::EndTurn)))
                        .await;
                }
                FakeScenario::StreamingChunks {
                    chunks,
                    chunk_delay_ms,
                    usage,
                } => {
                    for chunk in chunks {
                        if cancel.is_cancelled() {
                            let _ = tx
                                .send(Err(AppError::cancelled("Stream cancelled mid-response")))
                                .await;
                            return;
                        }
                        if chunk_delay_ms > 0 {
                            tokio::select! {
                                _ = cancel.cancelled() => {
                                    let _ = tx.send(Err(AppError::cancelled("Stream cancelled during delay"))).await;
                                    return;
                                }
                                _ = tokio::time::sleep(Duration::from_millis(chunk_delay_ms)) => {}
                            }
                        }
                        let _ = tx
                            .send(Ok(ProviderStreamEvent::TextDelta { text: chunk }))
                            .await;
                    }
                    let _ = tx.send(Ok(ProviderStreamEvent::Usage(usage))).await;
                    let _ = tx
                        .send(Ok(ProviderStreamEvent::Finished(StopReason::EndTurn)))
                        .await;
                }
                FakeScenario::ToolCall {
                    preface,
                    tool_name,
                    call_id,
                    arguments,
                    usage,
                } => {
                    if !preface.is_empty() {
                        let _ = tx
                            .send(Ok(ProviderStreamEvent::TextDelta { text: preface }))
                            .await;
                    }
                    let serialized = arguments.to_string();
                    let mid = serialized.len() / 2;
                    let _ = tx
                        .send(Ok(ProviderStreamEvent::ToolCallDelta {
                            call_id: call_id.clone(),
                            tool_name: tool_name.clone(),
                            partial_json: serialized[..mid].to_string(),
                        }))
                        .await;
                    let _ = tx
                        .send(Ok(ProviderStreamEvent::ToolCallDelta {
                            call_id: call_id.clone(),
                            tool_name: tool_name.clone(),
                            partial_json: serialized[mid..].to_string(),
                        }))
                        .await;
                    let _ = tx
                        .send(Ok(ProviderStreamEvent::ToolCallComplete(ToolCallRequest {
                            call_id,
                            tool_name,
                            arguments,
                        })))
                        .await;
                    let _ = tx.send(Ok(ProviderStreamEvent::Usage(usage))).await;
                    let _ = tx
                        .send(Ok(ProviderStreamEvent::Finished(StopReason::ToolUse)))
                        .await;
                }
                FakeScenario::Error {
                    code,
                    message,
                    retryable,
                } => {
                    let _ = tx.send(Err(AppError::new(code, message, retryable))).await;
                }
                FakeScenario::SimulatedTimeout { delay_ms } => {
                    let effective = delay_ms.min(request.timeout_ms);
                    tokio::select! {
                        _ = cancel.cancelled() => {
                            let _ = tx.send(Err(AppError::cancelled("Cancelled while waiting"))).await;
                        }
                        _ = tokio::time::sleep(Duration::from_millis(effective)) => {
                            let _ = tx.send(Err(AppError::timeout("FakeProvider request timed out"))).await;
                        }
                    }
                }
            }
        });

        Ok(rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::AgentMode;

    fn sample_request(timeout_ms: u64) -> ProviderRequest {
        ProviderRequest {
            session_id: "s1".into(),
            turn_id: "t1".into(),
            model_id: "fake-deterministic-v1".into(),
            mode: AgentMode::Plan,
            prompt: "hello".into(),
            system_prompt: None,
            messages: Vec::new(),
            tools: Vec::new(),
            max_output_tokens: None,
            temperature_tenths: None,
            timeout_ms,
        }
    }

    #[tokio::test]
    async fn fake_provider_normal_streaming_tool_usage_error_timeout_and_cancel() {
        let fp = FakeProvider::new();
        assert_eq!(fp.provider_id(), ProviderId::Fake);
        assert!(
            fp.test_connection(None, CancellationToken::new())
                .await
                .unwrap()
                .ok
        );
        assert_eq!(
            fp.list_models(None, CancellationToken::new())
                .await
                .unwrap()
                .len(),
            1
        );

        // 1. Normal + Usage
        fp.enqueue(FakeScenario::Normal {
            text: "ok".into(),
            usage: UsageStats {
                input_tokens: 10,
                output_tokens: 5,
                is_estimated: false,
            },
        });
        let mut rx = fp
            .stream(sample_request(1000), None, CancellationToken::new())
            .await
            .unwrap();
        let mut got_text = false;
        let mut got_usage = false;
        while let Some(ev) = rx.recv().await {
            match ev.unwrap() {
                ProviderStreamEvent::TextDelta { text } if text == "ok" => got_text = true,
                ProviderStreamEvent::Usage(u) if u.output_tokens == 5 => got_usage = true,
                _ => {}
            }
        }
        assert!(got_text && got_usage);

        // 2. Streaming chunks
        fp.enqueue(FakeScenario::StreamingChunks {
            chunks: vec!["a".into(), "b".into(), "c".into()],
            chunk_delay_ms: 0,
            usage: UsageStats {
                input_tokens: 5,
                output_tokens: 3,
                is_estimated: true,
            },
        });
        let mut rx = fp
            .stream(sample_request(1000), None, CancellationToken::new())
            .await
            .unwrap();
        let mut acc = String::new();
        while let Some(ev) = rx.recv().await {
            if let Ok(ProviderStreamEvent::TextDelta { text }) = ev {
                acc.push_str(&text);
            }
        }
        assert_eq!(acc, "abc");

        // 3. Tool call split across deltas + complete
        fp.enqueue(FakeScenario::ToolCall {
            preface: "Reading file...".into(),
            tool_name: "read_file".into(),
            call_id: "call_1".into(),
            arguments: serde_json::json!({"path": "src/main.rs"}),
            usage: UsageStats {
                input_tokens: 12,
                output_tokens: 8,
                is_estimated: false,
            },
        });
        let mut rx = fp
            .stream(sample_request(1000), None, CancellationToken::new())
            .await
            .unwrap();
        let mut saw_tool = false;
        while let Some(ev) = rx.recv().await {
            if let Ok(ProviderStreamEvent::ToolCallComplete(req)) = ev {
                assert_eq!(req.tool_name, "read_file");
                assert_eq!(req.arguments["path"], "src/main.rs");
                saw_tool = true;
            }
        }
        assert!(saw_tool);

        // 4. Error
        fp.enqueue(FakeScenario::Error {
            code: ErrorCode::ProviderRateLimit,
            message: "429 rate limited".into(),
            retryable: true,
        });
        let mut rx = fp
            .stream(sample_request(1000), None, CancellationToken::new())
            .await
            .unwrap();
        let err = rx.recv().await.unwrap().unwrap_err();
        assert_eq!(err.code, ErrorCode::ProviderRateLimit);

        // 5. Timeout
        fp.enqueue(FakeScenario::SimulatedTimeout { delay_ms: 5 });
        let mut rx = fp
            .stream(sample_request(5), None, CancellationToken::new())
            .await
            .unwrap();
        let timeout_err = rx.recv().await.unwrap().unwrap_err();
        assert_eq!(timeout_err.code, ErrorCode::Timeout);

        // 6. Cancellation
        fp.enqueue(FakeScenario::StreamingChunks {
            chunks: vec!["one".into(), "two".into()],
            chunk_delay_ms: 50,
            usage: UsageStats {
                input_tokens: 1,
                output_tokens: 1,
                is_estimated: false,
            },
        });
        let cancel = CancellationToken::new();
        let mut rx = fp
            .stream(sample_request(1000), None, cancel.clone())
            .await
            .unwrap();
        cancel.cancel();
        let cancel_err = rx.recv().await.unwrap().unwrap_err();
        assert_eq!(cancel_err.code, ErrorCode::Cancelled);
    }
}
