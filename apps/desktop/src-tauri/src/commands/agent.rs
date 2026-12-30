use std::sync::Arc;

use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::domain::ApprovalDecision;
use crate::errors::ErrorEnvelope;
use crate::patches::PatchRecord;
use crate::process::CommandExecutionRecord;
use crate::runtime::{SessionEventSink, TauriSessionEventSink};
use crate::tools::ToolRunRecord;

#[tauri::command]
pub fn approval_resolve(
    app: AppHandle,
    state: State<'_, AppState>,
    approval_id: String,
    action_hash: String,
    decision: ApprovalDecision,
) -> Result<PatchRecord, ErrorEnvelope> {
    let sink: Arc<dyn SessionEventSink> = Arc::new(TauriSessionEventSink::new(app));
    state
        .turns
        .resolve_approval(&approval_id, &action_hash, decision, &sink)
        .map_err(|e| e.to_envelope())
}

#[tauri::command]
pub fn patch_apply(
    app: AppHandle,
    state: State<'_, AppState>,
    approval_id: String,
    action_hash: String,
) -> Result<PatchRecord, ErrorEnvelope> {
    let sink: Arc<dyn SessionEventSink> = Arc::new(TauriSessionEventSink::new(app));
    state
        .turns
        .resolve_approval(&approval_id, &action_hash, ApprovalDecision::Approve, &sink)
        .map_err(|e| e.to_envelope())
}

#[tauri::command]
pub fn patch_reject(
    app: AppHandle,
    state: State<'_, AppState>,
    patch_id: String,
) -> Result<PatchRecord, ErrorEnvelope> {
    let sink: Arc<dyn SessionEventSink> = Arc::new(TauriSessionEventSink::new(app));
    state
        .turns
        .reject_patch(&patch_id, &sink)
        .map_err(|e| e.to_envelope())
}

#[tauri::command]
pub fn patch_revert(
    app: AppHandle,
    state: State<'_, AppState>,
    patch_id: String,
    approval_id: Option<String>,
    action_hash: Option<String>,
) -> Result<PatchRecord, ErrorEnvelope> {
    let sink: Arc<dyn SessionEventSink> = Arc::new(TauriSessionEventSink::new(app));
    if let (Some(aid), Some(hash)) = (approval_id, action_hash) {
        state
            .turns
            .resolve_approval(&aid, &hash, ApprovalDecision::Approve, &sink)
            .map_err(|e| e.to_envelope())
    } else {
        state
            .turns
            .request_revert_approval(&patch_id, &sink)
            .map_err(|e| e.to_envelope())
    }
}

#[tauri::command]
pub fn patch_list(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<PatchRecord>, ErrorEnvelope> {
    state
        .turns
        .list_session_patches(&session_id)
        .map_err(|e| e.to_envelope())
}

#[tauri::command]
pub fn tool_runs_list(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<ToolRunRecord>, ErrorEnvelope> {
    state
        .turns
        .list_session_tool_runs(&session_id)
        .map_err(|e| e.to_envelope())
}

#[tauri::command]
pub async fn command_resolve_approval(
    app: AppHandle,
    state: State<'_, AppState>,
    approval_id: String,
    action_hash: String,
    decision: ApprovalDecision,
) -> Result<CommandExecutionRecord, ErrorEnvelope> {
    let sink: Arc<dyn SessionEventSink> = Arc::new(TauriSessionEventSink::new(app));
    state
        .turns
        .resolve_command_approval(&approval_id, &action_hash, decision, &sink)
        .await
        .map_err(|e| e.to_envelope())
}

#[tauri::command]
pub fn command_cancel(state: State<'_, AppState>, tool_run_id: String) -> bool {
    state.turns.cancel_command(&tool_run_id)
}

#[tauri::command]
pub fn command_list(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<CommandExecutionRecord>, ErrorEnvelope> {
    state
        .turns
        .list_session_commands(&session_id)
        .map_err(|e| e.to_envelope())
}
