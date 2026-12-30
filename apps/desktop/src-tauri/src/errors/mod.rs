use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::security::redact_sensitive;

/// 18 standardized error codes defined in `docs/11-ipc-contracts.md` § 6.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    InvalidInput,
    NotFound,
    PermissionDenied,
    MissingCredential,
    ProviderAuth,
    ProviderRateLimit,
    ProviderUnavailable,
    MalformedProviderResponse,
    ContextLimitExceeded,
    ToolFailure,
    Timeout,
    Cancelled,
    PatchConflict,
    StalePatch,
    StaleApproval,
    GitError,
    StorageError,
    InternalError,
}

/// Safe, sanitized error payload crossed over Tauri IPC boundaries.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ErrorEnvelope {
    pub code: ErrorCode,
    pub message: String,
    pub correlation_id: String,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

/// Internal Rust application error converted to a redacted `ErrorEnvelope` at IPC boundaries.
#[derive(Debug, Clone, Error)]
#[error("{code:?}: {message}")]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
    pub correlation_id: String,
    pub retryable: bool,
    pub details: Option<serde_json::Value>,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code,
            message: redact_sensitive(&message.into()),
            correlation_id: Uuid::new_v4().to_string(),
            retryable,
            details: None,
        }
    }

    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        let sanitized = redact_sensitive(&details.to_string());
        self.details = serde_json::from_str(&sanitized).ok();
        self
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidInput, message, false)
    }

    pub fn storage(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::StorageError, message, false)
    }

    pub fn permission_denied(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::PermissionDenied, message, false)
    }

    pub fn cancelled(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Cancelled, message, false)
    }

    pub fn timeout(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Timeout, message, true)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InternalError, message, false)
    }

    pub fn to_envelope(&self) -> ErrorEnvelope {
        ErrorEnvelope {
            code: self.code,
            message: redact_sensitive(&self.message),
            correlation_id: self.correlation_id.clone(),
            retryable: self.retryable,
            details: self.details.clone(),
        }
    }
}

impl From<AppError> for ErrorEnvelope {
    fn from(value: AppError) -> Self {
        value.to_envelope()
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(err: rusqlite::Error) -> Self {
        Self::storage(format!("SQLite error: {err}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_envelope_redacts_secrets_and_matches_schema() {
        let err = AppError::new(
            ErrorCode::ProviderAuth,
            "Request failed with Authorization: Bearer sk-ant-api03-secretvalue12345",
            false,
        )
        .with_details(serde_json::json!({ "header": "x-api-key: sk-proj-abc1234567890" }));

        let env = err.to_envelope();
        assert_eq!(env.code, ErrorCode::ProviderAuth);
        assert!(!env.message.contains("sk-ant-"));
        assert!(!env.message.contains("secretvalue"));
        let details_str = env.details.unwrap().to_string();
        assert!(!details_str.contains("sk-proj-"));
        assert!(details_str.contains("[REDACTED]"));
    }

    #[test]
    fn error_envelope_matches_golden_fixture_shape() {
        let golden = include_str!("../../../../../fixtures/contracts/error_envelope.json");
        let parsed: ErrorEnvelope = serde_json::from_str(golden).expect("golden error fixture");
        assert_eq!(parsed.code, ErrorCode::PermissionDenied);
        assert!(!parsed.retryable);
    }
}
