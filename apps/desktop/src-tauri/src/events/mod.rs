use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::errors::AppError;

/// Tauri event channel carrying typed Stage 3 foundation envelopes.
pub const FOUNDATION_EVENT_CHANNEL: &str = "arpcode://foundation-event";

/// Schema version for all v1 IPC event envelopes (`docs/11-ipc-contracts.md` § 3).
pub const EVENT_SCHEMA_VERSION: u16 = 1;

/// Monotonically sequenced versioned event envelope emitted from Rust to React.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct EventEnvelope<T> {
    pub schema_version: u16,
    pub event_id: String,
    pub session_id: String,
    pub turn_id: Option<String>,
    pub sequence: u64,
    pub occurred_at: String,
    pub kind: String,
    pub payload: T,
}

/// Thread-safe monotonic sequence allocator for emitted backend events.
#[derive(Debug, Default)]
pub struct SequenceGenerator {
    counter: AtomicU64,
}

impl SequenceGenerator {
    pub fn next(&self) -> u64 {
        self.counter.fetch_add(1, Ordering::SeqCst) + 1
    }
}

/// Returns current UTC timestamp formatted per RFC 3339.
pub fn now_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

/// Builds a deterministic versioned envelope for a given session, optional turn, kind, and payload.
pub fn build_envelope<T>(
    seq: &SequenceGenerator,
    session_id: impl Into<String>,
    turn_id: Option<String>,
    kind: impl Into<String>,
    payload: T,
) -> EventEnvelope<T> {
    EventEnvelope {
        schema_version: EVENT_SCHEMA_VERSION,
        event_id: Uuid::new_v4().to_string(),
        session_id: session_id.into(),
        turn_id,
        sequence: seq.next(),
        occurred_at: now_rfc3339(),
        kind: kind.into(),
        payload,
    }
}

/// Emits a typed `EventEnvelope<T>` over the Tauri IPC event bus and returns the emitted envelope.
pub fn emit_foundation_event<T: Serialize + Clone>(
    app: &AppHandle,
    seq: &SequenceGenerator,
    session_id: impl Into<String>,
    turn_id: Option<String>,
    kind: impl Into<String>,
    payload: T,
) -> Result<EventEnvelope<T>, AppError> {
    let envelope = build_envelope(seq, session_id, turn_id, kind, payload);
    app.emit(FOUNDATION_EVENT_CHANNEL, envelope.clone())
        .map_err(|e| {
            AppError::new(
                crate::errors::ErrorCode::InternalError,
                e.to_string(),
                false,
            )
        })?;
    Ok(envelope)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_is_strictly_monotonic() {
        let seq = SequenceGenerator::default();
        let e1 = build_envelope(
            &seq,
            "session-1",
            Some("turn-1".into()),
            "turn.started",
            serde_json::json!({"ok": true}),
        );
        let e2 = build_envelope(
            &seq,
            "session-1",
            Some("turn-1".into()),
            "assistant.delta",
            serde_json::json!({"text": "hi"}),
        );
        assert_eq!(e1.schema_version, 1);
        assert_eq!(e1.sequence, 1);
        assert_eq!(e2.sequence, 2);
        assert_ne!(e1.event_id, e2.event_id);
    }

    #[test]
    fn event_envelope_matches_golden_fixture() {
        let golden = include_str!("../../../../../fixtures/contracts/event_envelope.json");
        let parsed: EventEnvelope<serde_json::Value> =
            serde_json::from_str(golden).expect("golden event fixture");
        assert_eq!(parsed.schema_version, 1);
        assert_eq!(parsed.kind, "assistant.delta");
        assert_eq!(parsed.sequence, 1);
    }
}
