use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::domain::{PLANNED_EVENT_KINDS, PLANNED_IPC_COMMANDS};
use crate::errors::ErrorEnvelope;
#[cfg(debug_assertions)]
use crate::events::emit_foundation_event;
use crate::events::EventEnvelope;
use crate::providers::ChatProvider;
#[cfg(debug_assertions)]
use crate::security::validate_non_empty_trimmed;
use crate::storage::DbVerificationSummary;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct SecurityPostureSummary {
    pub least_privilege_capabilities: bool,
    pub csp_configured: bool,
    pub redacted_logging_enabled: bool,
    pub credential_architecture: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct FoundationHealthReport {
    pub app_name: String,
    pub app_version: String,
    pub target_os: String,
    pub backend_ready: bool,
    pub sqlite: DbVerificationSummary,
    pub fake_provider_ready: bool,
    pub fake_provider_message: String,
    pub implemented_commands: Vec<String>,
    pub planned_command_count: usize,
    pub planned_event_count: usize,
    pub security: SecurityPostureSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct FoundationRoundtripPayload {
    pub label: String,
    pub message: String,
    pub backend_component: String,
}

/// Real Stage 3 frontend-to-backend health check command verifying Rust state, SQLite, and FakeProvider.
#[tauri::command]
pub async fn foundation_health_check(
    state: State<'_, AppState>,
) -> Result<FoundationHealthReport, ErrorEnvelope> {
    let fake_status = state
        .fake_provider
        .test_connection(None, tokio_util::sync::CancellationToken::new())
        .await
        .map_err(ErrorEnvelope::from)?;

    let sqlite = state
        .storage
        .verify_integrity(state.db_summary.recovered_orphaned_turns)
        .map_err(ErrorEnvelope::from)?;

    tracing::info!(
        migration_version = sqlite.migration_version,
        tables = sqlite.table_count,
        "foundation_health_check completed"
    );

    Ok(FoundationHealthReport {
        app_name: "ARPCODE".to_string(),
        app_version: state.app_version.clone(),
        target_os: std::env::consts::OS.to_string(),
        backend_ready: true,
        sqlite,
        fake_provider_ready: fake_status.ok,
        fake_provider_message: fake_status.message,
        implemented_commands: vec![
            "foundation_health_check".to_string(),
            "foundation_trigger_roundtrip_event".to_string(),
            "project_open".to_string(),
            "project_get_active".to_string(),
            "project_close".to_string(),
            "project_get_git_status".to_string(),
            "provider_list".to_string(),
            "provider_save_credential".to_string(),
            "provider_delete_credential".to_string(),
            "provider_test_connection".to_string(),
            "provider_list_models".to_string(),
            "settings_get".to_string(),
            "settings_update".to_string(),
            "session_create".to_string(),
            "session_list".to_string(),
            "session_get".to_string(),
            "session_rename".to_string(),
            "session_delete".to_string(),
            "session_set_mode".to_string(),
            "session_set_model".to_string(),
            "session_send_message".to_string(),
            "session_cancel_turn".to_string(),
            "session_compact".to_string(),
            "session_compact_cancel".to_string(),
            "context_search".to_string(),
            "context_resolve".to_string(),
            "diff_get".to_string(),
            "workspace_list_dir".to_string(),
            "workspace_read_file".to_string(),
            "workspace_search_content".to_string(),
        ],
        planned_command_count: PLANNED_IPC_COMMANDS.len(),
        planned_event_count: PLANNED_EVENT_KINDS.len(),
        security: SecurityPostureSummary {
            least_privilege_capabilities: true,
            csp_configured: true,
            redacted_logging_enabled: true,
            credential_architecture:
                "Windows Credential Manager (ARPCODE/provider:<id>; zero SQLite secrets)"
                    .to_string(),
        },
    })
}

/// Real Stage 3 backend-to-frontend event round-trip trigger verifying validation, sequencing, and Tauri events.
#[tauri::command]
pub async fn foundation_trigger_roundtrip_event(
    app: AppHandle,
    state: State<'_, AppState>,
    label: String,
) -> Result<EventEnvelope<FoundationRoundtripPayload>, ErrorEnvelope> {
    #[cfg(not(debug_assertions))]
    {
        let _ = (app, state, label);
        return Err(ErrorEnvelope::from(crate::errors::AppError::new(
            crate::errors::ErrorCode::PermissionDenied,
            "Test round-trip diagnostic IPC is disabled in release builds.",
            false,
        )));
    }
    #[cfg(debug_assertions)]
    {
        let validated =
            validate_non_empty_trimmed("label", &label, 120).map_err(ErrorEnvelope::from)?;

        let payload = FoundationRoundtripPayload {
            label: validated.clone(),
            message: format!("Rust emitted sequenced round-trip event for '{validated}'"),
            backend_component: "arpcode_desktop_lib::commands::foundation".to_string(),
        };

        let envelope = emit_foundation_event(
            &app,
            &state.seq,
            "foundation-session",
            Some("foundation-turn".to_string()),
            "foundation.roundtrip",
            payload,
        )
        .map_err(ErrorEnvelope::from)?;

        tracing::info!(
            event_id = %envelope.event_id,
            sequence = envelope.sequence,
            "foundation_trigger_roundtrip_event emitted"
        );

        Ok(envelope)
    }
}
