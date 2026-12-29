pub mod fake;

pub use fake::{FakeProvider, FakeScenario};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::domain::{AgentMode, ProviderId};
use crate::errors::AppError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ModelInfo {
    pub provider_id: ProviderId,
    pub model_id: String,
    pub display_name: String,
    pub context_window: Option<u32>,
    pub supports_tools: bool,
    pub supports_streaming: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ConnectionStatus {
    pub ok: bool,
    pub provider_id: ProviderId,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct UsageStats {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub is_estimated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    EndTurn,
    ToolUse,
    MaxTokens,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ToolCallRequest {
    pub call_id: String,
    pub tool_name: String,
    pub arguments: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum ProviderStreamEvent {
    TextDelta {
        text: String,
    },
    ToolCallDelta {
        call_id: String,
        tool_name: String,
        partial_json: String,
    },
    ToolCallComplete(ToolCallRequest),
    Usage(UsageStats),
    Finished(StopReason),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ProviderRequest {
    pub session_id: String,
    pub turn_id: String,
    pub model_id: String,
    pub mode: AgentMode,
    pub prompt: String,
    pub timeout_ms: u64,
}

/// Provider-neutral contract isolating vendor wire formats from the core agent runtime (`ADR-003`).
#[async_trait]
pub trait ChatProvider: Send + Sync {
    fn provider_id(&self) -> ProviderId;
    fn display_name(&self) -> &'static str;
    async fn list_models(&self) -> Result<Vec<ModelInfo>, AppError>;
    async fn test_connection(&self) -> Result<ConnectionStatus, AppError>;
    async fn stream(
        &self,
        request: ProviderRequest,
        cancel: CancellationToken,
    ) -> Result<mpsc::Receiver<Result<ProviderStreamEvent, AppError>>, AppError>;
}
