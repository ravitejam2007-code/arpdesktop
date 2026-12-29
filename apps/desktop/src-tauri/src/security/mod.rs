use sha2::{Digest, Sha256};
use std::sync::Once;
use tracing_subscriber::EnvFilter;

use crate::errors::AppError;

static LOG_INIT: Once = Once::new();

/// Initializes structured JSON logging once per process.
/// Logs contain correlation IDs and component metadata and never record raw credentials or prompt text by default.
pub fn init_redacted_logging() {
    LOG_INIT.call_once(|| {
        let filter = EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| EnvFilter::new("arpcode_desktop_lib=info,warn"));
        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .json()
            .with_current_span(false)
            .with_target(true)
            .try_init();
    });
}

/// Redacts API keys, authorization bearer tokens, and provider credential headers before logging or IPC emission.
pub fn redact_sensitive(input: &str) -> String {
    let mut output = input.to_string();

    // Redact Bearer tokens (case-insensitive header match)
    output = redact_prefix_value(&output, "Bearer ");
    output = redact_prefix_value(&output, "bearer ");
    output = redact_header_value(&output, "Authorization:");
    output = redact_header_value(&output, "authorization:");
    output = redact_header_value(&output, "x-api-key:");
    output = redact_header_value(&output, "X-Api-Key:");
    output = redact_header_value(&output, "x-goog-api-key:");

    // Redact common key prefixes anywhere in text
    for prefix in ["sk-ant-", "sk-proj-", "sk-or-v1-", "sk-", "AIza"] {
        output = redact_token_prefix(&output, prefix);
    }

    output
}

fn redact_prefix_value(input: &str, marker: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = rest.find(marker) {
        result.push_str(&rest[..idx]);
        result.push_str(marker);
        result.push_str("[REDACTED]");
        let after = &rest[idx + marker.len()..];
        let end = after
            .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ',' || c == '}')
            .unwrap_or(after.len());
        rest = &after[end..];
    }
    result.push_str(rest);
    result
}

fn redact_header_value(input: &str, header: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = rest.find(header) {
        result.push_str(&rest[..idx]);
        result.push_str(header);
        result.push_str(" [REDACTED]");
        let after = &rest[idx + header.len()..];
        let trimmed_start = after.trim_start_matches(' ');
        let end = trimmed_start
            .find(['\n', '\r', '"', '\'', '}'])
            .unwrap_or(trimmed_start.len());
        rest = &trimmed_start[end..];
    }
    result.push_str(rest);
    result
}

fn redact_token_prefix(input: &str, prefix: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = rest.find(prefix) {
        result.push_str(&rest[..idx]);
        result.push_str("[REDACTED]");
        let after = &rest[idx + prefix.len()..];
        let end = after
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-')
            .unwrap_or(after.len());
        rest = &after[end..];
    }
    result.push_str(rest);
    result
}

/// Validates and trims non-empty bounded strings arriving over IPC.
pub fn validate_non_empty_trimmed(
    field_name: &str,
    value: &str,
    max_len: usize,
) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::invalid_input(format!(
            "{field_name} must not be empty"
        )));
    }
    if trimmed.chars().count() > max_len {
        return Err(AppError::invalid_input(format!(
            "{field_name} exceeds maximum length of {max_len} characters"
        )));
    }
    Ok(trimmed.to_string())
}

/// Computes lowercase hex SHA-256 digest.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_provider_keys_and_auth_headers() {
        let raw = "Authorization: Bearer sk-ant-api03-abcdef123456 x-api-key: sk-or-v1-deadbeef key=AIzaSyDummyToken12345";
        let safe = redact_sensitive(raw);
        assert!(!safe.contains("sk-ant-"));
        assert!(!safe.contains("sk-or-v1-"));
        assert!(!safe.contains("AIzaSy"));
        assert!(!safe.contains("abcdef"));
        assert!(safe.contains("[REDACTED]"));
    }

    #[test]
    fn validates_non_empty_and_bounded_inputs() {
        assert!(validate_non_empty_trimmed("label", "   ", 64).is_err());
        assert!(validate_non_empty_trimmed("label", &"a".repeat(65), 64).is_err());
        assert_eq!(
            validate_non_empty_trimmed("label", "  hello  ", 64).unwrap(),
            "hello"
        );
    }

    #[test]
    fn computes_deterministic_sha256_hex() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_ne!(sha256_hex(b"abc"), sha256_hex(b"abcd"));
    }
}
