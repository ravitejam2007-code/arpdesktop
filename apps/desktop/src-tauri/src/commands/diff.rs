use tauri::State;

use crate::app_state::AppState;
use crate::errors::{AppError, ErrorCode, ErrorEnvelope};
use crate::git::{GitDiffResponse, GitService};

#[tauri::command]
pub async fn diff_get(
    state: State<'_, AppState>,
    project_id: String,
    _session_id: Option<String>,
    _patch_id: Option<String>,
) -> Result<GitDiffResponse, ErrorEnvelope> {
    let (pid, root) = state
        .projects
        .resolve_project_root_by_id(&project_id)
        .map_err(ErrorEnvelope::from)?;

    tokio::task::spawn_blocking(move || {
        Ok::<GitDiffResponse, AppError>(GitService::inspect_diff(&pid, &root))
    })
    .await
    .map_err(|e| {
        ErrorEnvelope::from(AppError::new(
            ErrorCode::InternalError,
            format!("diff_get task panicked: {e}"),
            false,
        ))
    })?
    .map_err(ErrorEnvelope::from)
}
