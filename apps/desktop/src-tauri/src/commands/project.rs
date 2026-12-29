use tauri::State;

use crate::app_state::AppState;
use crate::errors::ErrorEnvelope;
use crate::git::GitStatusSummary;
use crate::security::redact_sensitive;
use crate::workspace::{ActiveProjectResponse, ProjectOpenResponse};

#[tauri::command]
pub async fn project_open(
    state: State<'_, AppState>,
    selected_path: String,
) -> Result<ProjectOpenResponse, ErrorEnvelope> {
    let svc = state.projects.clone();
    let res = tokio::task::spawn_blocking(move || svc.open_project(&selected_path))
        .await
        .map_err(|e| {
            ErrorEnvelope::from(crate::errors::AppError::new(
                crate::errors::ErrorCode::InternalError,
                format!("Workspace open task panicked: {e}"),
                false,
            ))
        })?
        .map_err(ErrorEnvelope::from)?;

    tracing::info!(
        project_id = %res.project.id,
        display_name = %redact_sensitive(&res.project.display_name),
        git_availability = ?res.git_status.availability,
        "project_open completed"
    );

    Ok(res)
}

#[tauri::command]
pub async fn project_get_active(
    state: State<'_, AppState>,
) -> Result<ActiveProjectResponse, ErrorEnvelope> {
    let svc = state.projects.clone();
    let res = tokio::task::spawn_blocking(move || svc.get_active_project())
        .await
        .map_err(|e| {
            ErrorEnvelope::from(crate::errors::AppError::new(
                crate::errors::ErrorCode::InternalError,
                format!("Active project task panicked: {e}"),
                false,
            ))
        })?
        .map_err(ErrorEnvelope::from)?;

    Ok(res)
}

#[tauri::command]
pub async fn project_close(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<ActiveProjectResponse, ErrorEnvelope> {
    let svc = state.projects.clone();
    let res = tokio::task::spawn_blocking(move || svc.close_project(&project_id))
        .await
        .map_err(|e| {
            ErrorEnvelope::from(crate::errors::AppError::new(
                crate::errors::ErrorCode::InternalError,
                format!("Project close task panicked: {e}"),
                false,
            ))
        })?
        .map_err(ErrorEnvelope::from)?;

    tracing::info!("project_close completed");
    Ok(res)
}

#[tauri::command]
pub async fn project_get_git_status(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<GitStatusSummary, ErrorEnvelope> {
    let svc = state.projects.clone();
    let res = tokio::task::spawn_blocking(move || svc.get_git_status(&project_id))
        .await
        .map_err(|e| {
            ErrorEnvelope::from(crate::errors::AppError::new(
                crate::errors::ErrorCode::InternalError,
                format!("Git status task panicked: {e}"),
                false,
            ))
        })?
        .map_err(ErrorEnvelope::from)?;

    Ok(res)
}
