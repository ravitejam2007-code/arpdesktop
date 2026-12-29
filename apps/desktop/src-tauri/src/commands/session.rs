use std::sync::Arc;

use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::context::ContextAttachmentInput;
use crate::domain::{AgentMode, ProviderId};
use crate::errors::{AppError, ErrorCode, ErrorEnvelope};
use crate::runtime::{
    CancelTurnResponse, SendMessageResponse, SessionCompactResponse, TauriSessionEventSink,
};
use crate::sessions::{
    SessionDeleteResponse, SessionListResponse, SessionSnapshot, SessionSummary,
};

#[tauri::command]
pub async fn session_create(
    state: State<'_, AppState>,
    project_id: String,
    mode: AgentMode,
    provider_id: ProviderId,
    model_id: String,
    title: Option<String>,
) -> Result<SessionSnapshot, ErrorEnvelope> {
    let sessions = state.sessions.clone();
    let providers = state.providers.clone();
    tokio::task::spawn_blocking(move || {
        // Validate model against catalogue before creating the session
        let _ = providers.lookup_model_metadata(provider_id, &model_id)?;
        sessions.create_session(&project_id, mode, provider_id, &model_id, title.as_deref())
    })
    .await
    .map_err(|e| {
        ErrorEnvelope::from(AppError::new(
            ErrorCode::InternalError,
            format!("session_create task panicked: {e}"),
            false,
        ))
    })?
    .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn session_list(
    state: State<'_, AppState>,
    project_id: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<SessionListResponse, ErrorEnvelope> {
    let sessions = state.sessions.clone();
    tokio::task::spawn_blocking(move || {
        let items = sessions.list_sessions(project_id.as_deref(), limit, offset)?;
        Ok::<SessionListResponse, AppError>(SessionListResponse { sessions: items })
    })
    .await
    .map_err(|e| {
        ErrorEnvelope::from(AppError::new(
            ErrorCode::InternalError,
            format!("session_list task panicked: {e}"),
            false,
        ))
    })?
    .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn session_get(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<SessionSnapshot, ErrorEnvelope> {
    let sessions = state.sessions.clone();
    tokio::task::spawn_blocking(move || sessions.get_session(&session_id))
        .await
        .map_err(|e| {
            ErrorEnvelope::from(AppError::new(
                ErrorCode::InternalError,
                format!("session_get task panicked: {e}"),
                false,
            ))
        })?
        .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn session_rename(
    state: State<'_, AppState>,
    session_id: String,
    title: String,
) -> Result<SessionSummary, ErrorEnvelope> {
    let sessions = state.sessions.clone();
    tokio::task::spawn_blocking(move || sessions.rename_session(&session_id, &title))
        .await
        .map_err(|e| {
            ErrorEnvelope::from(AppError::new(
                ErrorCode::InternalError,
                format!("session_rename task panicked: {e}"),
                false,
            ))
        })?
        .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn session_delete(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<SessionDeleteResponse, ErrorEnvelope> {
    let sessions = state.sessions.clone();
    let turns = state.turns.clone();
    tokio::task::spawn_blocking(move || {
        turns.on_session_deleted(&session_id);
        sessions.delete_session(&session_id)
    })
    .await
    .map_err(|e| {
        ErrorEnvelope::from(AppError::new(
            ErrorCode::InternalError,
            format!("session_delete task panicked: {e}"),
            false,
        ))
    })?
    .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn session_set_mode(
    state: State<'_, AppState>,
    session_id: String,
    mode: AgentMode,
) -> Result<SessionSummary, ErrorEnvelope> {
    let sessions = state.sessions.clone();
    let turns = state.turns.clone();
    tokio::task::spawn_blocking(move || {
        if turns.has_active_turn(&session_id) {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                "Cannot change session mode while a response is active.",
                false,
            ));
        }
        sessions.set_mode(&session_id, mode)
    })
    .await
    .map_err(|e| {
        ErrorEnvelope::from(AppError::new(
            ErrorCode::InternalError,
            format!("session_set_mode task panicked: {e}"),
            false,
        ))
    })?
    .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn session_set_model(
    state: State<'_, AppState>,
    session_id: String,
    provider_id: ProviderId,
    model_id: String,
) -> Result<SessionSummary, ErrorEnvelope> {
    let sessions = state.sessions.clone();
    let providers = state.providers.clone();
    tokio::task::spawn_blocking(move || {
        let _ = providers.lookup_model_metadata(provider_id, &model_id)?;
        sessions.set_model(&session_id, provider_id, &model_id)
    })
    .await
    .map_err(|e| {
        ErrorEnvelope::from(AppError::new(
            ErrorCode::InternalError,
            format!("session_set_model task panicked: {e}"),
            false,
        ))
    })?
    .map_err(ErrorEnvelope::from)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn session_send_message(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    text: String,
    context_refs: Option<Vec<ContextAttachmentInput>>,
    mode: Option<AgentMode>,
    provider_id: Option<ProviderId>,
    model_id: Option<String>,
    client_message_id: Option<String>,
) -> Result<SendMessageResponse, ErrorEnvelope> {
    let sink = Arc::new(TauriSessionEventSink::new(app));
    state
        .turns
        .start_turn(
            session_id,
            text,
            context_refs.unwrap_or_default(),
            mode,
            provider_id,
            model_id,
            client_message_id,
            sink,
        )
        .await
        .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn session_cancel_turn(
    state: State<'_, AppState>,
    session_id: String,
    turn_id: String,
) -> Result<CancelTurnResponse, ErrorEnvelope> {
    let turns = state.turns.clone();
    tokio::task::spawn_blocking(move || turns.cancel_turn(&session_id, &turn_id))
        .await
        .map_err(|e| {
            ErrorEnvelope::from(AppError::new(
                ErrorCode::InternalError,
                format!("session_cancel_turn task panicked: {e}"),
                false,
            ))
        })?
        .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn session_compact(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    provider_id: Option<ProviderId>,
    model_id: Option<String>,
) -> Result<SessionCompactResponse, ErrorEnvelope> {
    let sink = Arc::new(TauriSessionEventSink::new(app));
    state
        .turns
        .compact_session(session_id, provider_id, model_id, sink)
        .await
        .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn session_compact_cancel(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<bool, ErrorEnvelope> {
    Ok(state.turns.cancel_compaction(&session_id))
}
