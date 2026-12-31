pub mod anthropic;
pub mod curated;
pub mod fake;
pub mod gemini;
pub mod manager;
pub mod openai;
pub mod openai_compat;
pub mod openrouter;
pub mod sse;
pub mod transport;

pub use anthropic::AnthropicProvider;
pub use fake::{FakeProvider, FakeScenario};
pub use gemini::GeminiProvider;
pub use manager::{
    ProviderCatalogueResponse, ProviderConfigSummary, ProviderManager, ProviderSelectionResponse,
};
pub use openai::OpenAIProvider;
pub use openrouter::OpenRouterProvider;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::credentials::SecretString;
use crate::domain::{AgentMode, ProviderId};
use crate::errors::AppError;

/// Granular BYOK connection and credential lifecycle state (`PROV-003`..`PROV-008`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProviderConnectionState {
    NotConfigured,
    CredentialSaved,
    NotYetValidated,
    Validating,
    Validated,
    AuthenticationFailed,
    RateLimited,
    InsufficientCredits,
    NetworkUnavailable,
    ProviderUnavailable,
    UnknownError,
}

impl ProviderConnectionState {
    pub const fn as_db_str(self) -> &'static str {
        match self {
            Self::NotConfigured => "not_configured",
            Self::CredentialSaved => "credential_saved",
            Self::NotYetValidated => "not_yet_validated",
            Self::Validating => "validating",
            Self::Validated => "validated",
            Self::AuthenticationFailed => "authentication_failed",
            Self::RateLimited => "rate_limited",
            Self::InsufficientCredits => "insufficient_credits",
            Self::NetworkUnavailable => "network_unavailable",
            Self::ProviderUnavailable => "provider_unavailable",
            Self::UnknownError => "unknown_error",
        }
    }

    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "not_configured" => Self::NotConfigured,
            "credential_saved" => Self::CredentialSaved,
            "not_yet_validated" => Self::NotYetValidated,
            "validating" => Self::Validating,
            "validated" => Self::Validated,
            "authentication_failed" => Self::AuthenticationFailed,
            "rate_limited" => Self::RateLimited,
            "insufficient_credits" => Self::InsufficientCredits,
            "network_unavailable" => Self::NetworkUnavailable,
            "provider_unavailable" => Self::ProviderUnavailable,
            _ => Self::UnknownError,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModelDiscoverySource {
    Curated,
    Live,
    Hybrid,
}

impl ModelDiscoverySource {
    pub const fn as_db_str(self) -> &'static str {
        match self {
            Self::Curated => "curated",
            Self::Live => "live",
            Self::Hybrid => "hybrid",
        }
    }

    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "live" => Self::Live,
            "hybrid" => Self::Hybrid,
            _ => Self::Curated,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ModelInfo {
    pub provider_id: ProviderId,
    pub model_id: String,
    pub display_name: String,
    pub context_window: Option<u32>,
    pub supports_tools: bool,
    pub supports_streaming: bool,
    pub supports_vision: Option<bool>,
    pub supports_structured_outputs: Option<bool>,
    pub supports_reasoning: Option<bool>,
    pub discovery_source: ModelDiscoverySource,
    pub is_deprecated: bool,
    pub is_available: bool,
}

/// Returns `true` when a model is offered on a free tier (`:free`, zero-cost OpenRouter pricing,
/// or Google Gemini free-tier flash/gemma models).
pub fn is_free_model(model: &ModelInfo) -> bool {
    let id_lower = model.model_id.to_ascii_lowercase();
    let name_lower = model.display_name.to_ascii_lowercase();
    if id_lower.ends_with(":free") || name_lower.contains("(free)") {
        return true;
    }
    if model.provider_id == ProviderId::Google
        && (id_lower.starts_with("gemini-2.5-flash")
            || id_lower.starts_with("gemini-2.0-flash")
            || id_lower.starts_with("gemma-"))
    {
        return true;
    }
    false
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ProviderCapabilities {
    pub supports_live_model_discovery: bool,
    pub supports_tool_calling: bool,
    pub supports_streaming: bool,
    pub requires_credential: bool,
    pub is_test_only: bool,
    pub discovery_note: &'static str,
    pub privacy_disclosure: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ConnectionStatus {
    pub ok: bool,
    pub provider_id: ProviderId,
    pub state: ProviderConnectionState,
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
#[serde(rename_all = "snake_case")]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub input_schema: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ProviderMessage {
    pub role: String,
    pub content: String,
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
    #[serde(default)]
    pub system_prompt: Option<String>,
    #[serde(default)]
    pub messages: Vec<ProviderMessage>,
    #[serde(default)]
    pub tools: Vec<ToolDefinition>,
    #[serde(default)]
    pub max_output_tokens: Option<u32>,
    #[serde(default)]
    pub temperature_tenths: Option<u8>,
    pub timeout_ms: u64,
}

/// Provider-neutral contract isolating vendor wire formats from the core agent runtime (`ADR-003`).
#[async_trait]
pub trait ChatProvider: Send + Sync {
    fn provider_id(&self) -> ProviderId;
    fn display_name(&self) -> &'static str;
    fn capabilities(&self) -> ProviderCapabilities;
    async fn list_models(
        &self,
        secret: Option<&SecretString>,
        cancel: CancellationToken,
    ) -> Result<Vec<ModelInfo>, AppError>;
    async fn test_connection(
        &self,
        secret: Option<&SecretString>,
        cancel: CancellationToken,
    ) -> Result<ConnectionStatus, AppError>;
    async fn stream(
        &self,
        request: ProviderRequest,
        secret: Option<&SecretString>,
        cancel: CancellationToken,
    ) -> Result<mpsc::Receiver<Result<ProviderStreamEvent, AppError>>, AppError>;
}
