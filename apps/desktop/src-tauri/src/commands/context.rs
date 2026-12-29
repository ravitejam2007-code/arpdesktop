use std::path::PathBuf;

use tauri::State;

use crate::app_state::AppState;
use crate::context::{
    ContentSearchResponse, ContentSearchService, ContextAttachmentInput, ContextEngine,
    ContextEntryKind, ContextPreviewResponse, ContextSearchResponse, DirectoryExplorer,
    DirectoryListingResponse, FileReadResponse, FileReader, FileSearchService, IgnorePolicy,
    WorkspacePathPolicy,
};
use crate::domain::AgentMode;
use crate::errors::{AppError, ErrorCode, ErrorEnvelope};
use crate::runtime::build_system_prompt;

fn resolve_authorized_root(
    state: &State<'_, AppState>,
    project_id: &str,
) -> Result<(String, PathBuf), AppError> {
    state.projects.resolve_project_root_by_id(project_id)
}

#[tauri::command]
pub async fn context_search(
    state: State<'_, AppState>,
    project_id: String,
    query: String,
    kind_filter: Option<ContextEntryKind>,
    limit: Option<usize>,
) -> Result<ContextSearchResponse, ErrorEnvelope> {
    let (pid, root) = resolve_authorized_root(&state, &project_id).map_err(ErrorEnvelope::from)?;
    let cancel = state.shutdown_token.child_token();
    tokio::task::spawn_blocking(move || {
        let policy = WorkspacePathPolicy::new(root)?;
        FileSearchService::search(&pid, &policy, &query, kind_filter, limit, &cancel)
    })
    .await
    .map_err(|e| {
        ErrorEnvelope::from(AppError::new(
            ErrorCode::InternalError,
            format!("context_search task panicked: {e}"),
            false,
        ))
    })?
    .map_err(ErrorEnvelope::from)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn context_resolve(
    state: State<'_, AppState>,
    project_id: String,
    refs: Vec<ContextAttachmentInput>,
    mode: Option<AgentMode>,
    provider_id: Option<crate::domain::ProviderId>,
    model_id: Option<String>,
    session_id: Option<String>,
    prompt_text: Option<String>,
) -> Result<ContextPreviewResponse, ErrorEnvelope> {
    let (pid, root) = resolve_authorized_root(&state, &project_id).map_err(ErrorEnvelope::from)?;
    let providers = state.providers.clone();
    let sessions = state.sessions.clone();

    tokio::task::spawn_blocking(move || {
        let model_window = match (provider_id, model_id.as_deref()) {
            (Some(p), Some(m)) if !m.trim().is_empty() => providers
                .lookup_model_metadata(p, m)
                .ok()
                .and_then(|info| info.context_window),
            _ => None,
        };
        let prior_messages = match session_id.as_deref() {
            Some(sid) if !sid.trim().is_empty() => sessions
                .get_session(sid)
                .map(|s| s.messages)
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let sys_chars = build_system_prompt(mode.unwrap_or(AgentMode::Build)).len();
        ContextEngine::resolve_context(
            &pid,
            &root,
            &refs,
            model_window,
            sys_chars,
            &prior_messages,
            prompt_text.as_deref().unwrap_or(""),
        )
    })
    .await
    .map_err(|e| {
        ErrorEnvelope::from(AppError::new(
            ErrorCode::InternalError,
            format!("context_resolve task panicked: {e}"),
            false,
        ))
    })?
    .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn workspace_list_dir(
    state: State<'_, AppState>,
    project_id: String,
    relative_path: Option<String>,
    limit: Option<usize>,
) -> Result<DirectoryListingResponse, ErrorEnvelope> {
    let (pid, root) = resolve_authorized_root(&state, &project_id).map_err(ErrorEnvelope::from)?;
    tokio::task::spawn_blocking(move || {
        let policy = WorkspacePathPolicy::new(root)?;
        let ignore = IgnorePolicy::load_for_workspace(policy.canonical_root());
        DirectoryExplorer::list_directory(
            &pid,
            &policy,
            &ignore,
            relative_path.as_deref().unwrap_or(""),
            limit,
        )
    })
    .await
    .map_err(|e| {
        ErrorEnvelope::from(AppError::new(
            ErrorCode::InternalError,
            format!("workspace_list_dir task panicked: {e}"),
            false,
        ))
    })?
    .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn workspace_read_file(
    state: State<'_, AppState>,
    project_id: String,
    relative_path: String,
    start_line: Option<u32>,
    end_line: Option<u32>,
) -> Result<FileReadResponse, ErrorEnvelope> {
    let (pid, root) = resolve_authorized_root(&state, &project_id).map_err(ErrorEnvelope::from)?;
    tokio::task::spawn_blocking(move || {
        let policy = WorkspacePathPolicy::new(root)?;
        FileReader::read_bounded(&pid, &policy, &relative_path, start_line, end_line, None)
    })
    .await
    .map_err(|e| {
        ErrorEnvelope::from(AppError::new(
            ErrorCode::InternalError,
            format!("workspace_read_file task panicked: {e}"),
            false,
        ))
    })?
    .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn workspace_search_content(
    state: State<'_, AppState>,
    project_id: String,
    query: String,
    case_sensitive: Option<bool>,
    is_regex: Option<bool>,
    limit: Option<usize>,
) -> Result<ContentSearchResponse, ErrorEnvelope> {
    let (pid, root) = resolve_authorized_root(&state, &project_id).map_err(ErrorEnvelope::from)?;
    let cancel = state.shutdown_token.child_token();
    tokio::task::spawn_blocking(move || {
        let policy = WorkspacePathPolicy::new(root)?;
        ContentSearchService::search(
            &pid,
            &policy,
            &query,
            case_sensitive.unwrap_or(false),
            is_regex.unwrap_or(false),
            limit,
            &cancel,
        )
    })
    .await
    .map_err(|e| {
        ErrorEnvelope::from(AppError::new(
            ErrorCode::InternalError,
            format!("workspace_search_content task panicked: {e}"),
            false,
        ))
    })?
    .map_err(ErrorEnvelope::from)
}
