use tauri::State;

use crate::app_state::AppState;
use crate::domain::ProviderId;
use crate::errors::{AppError, ErrorCode, ErrorEnvelope};
use crate::providers::manager::{
    AppSettings, ProviderCatalogueResponse, ProviderConfigSummary, ProviderSelectionResponse,
    ProviderTestResponse, SettingsUpdatePatch,
};

#[tauri::command]
pub async fn provider_list(
    state: State<'_, AppState>,
) -> Result<ProviderSelectionResponse, ErrorEnvelope> {
    let mgr = state.providers.clone();
    tokio::task::spawn_blocking(move || mgr.list_providers())
        .await
        .map_err(|e| {
            ErrorEnvelope::from(AppError::new(
                ErrorCode::InternalError,
                format!("provider_list task panicked: {e}"),
                false,
            ))
        })?
        .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn provider_save_credential(
    state: State<'_, AppState>,
    provider_id: ProviderId,
    api_key: String,
) -> Result<ProviderConfigSummary, ErrorEnvelope> {
    let mgr = state.providers.clone();
    tokio::task::spawn_blocking(move || mgr.save_credential(provider_id, &api_key))
        .await
        .map_err(|e| {
            ErrorEnvelope::from(AppError::new(
                ErrorCode::InternalError,
                format!("provider_save_credential task panicked: {e}"),
                false,
            ))
        })?
        .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn provider_delete_credential(
    state: State<'_, AppState>,
    provider_id: ProviderId,
) -> Result<ProviderConfigSummary, ErrorEnvelope> {
    let mgr = state.providers.clone();
    tokio::task::spawn_blocking(move || mgr.delete_credential(provider_id))
        .await
        .map_err(|e| {
            ErrorEnvelope::from(AppError::new(
                ErrorCode::InternalError,
                format!("provider_delete_credential task panicked: {e}"),
                false,
            ))
        })?
        .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn provider_test_connection(
    state: State<'_, AppState>,
    provider_id: ProviderId,
) -> Result<ProviderTestResponse, ErrorEnvelope> {
    let mgr = state.providers.clone();
    let cancel = state.shutdown_token.child_token();
    mgr.test_connection(provider_id, cancel)
        .await
        .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn provider_list_models(
    state: State<'_, AppState>,
    provider_id: ProviderId,
    refresh: Option<bool>,
) -> Result<ProviderCatalogueResponse, ErrorEnvelope> {
    let mgr = state.providers.clone();
    let cancel = state.shutdown_token.child_token();
    mgr.list_models(provider_id, refresh.unwrap_or(false), cancel)
        .await
        .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn provider_list_free_models(
    state: State<'_, AppState>,
    provider_id: ProviderId,
    refresh: Option<bool>,
) -> Result<ProviderCatalogueResponse, ErrorEnvelope> {
    let mgr = state.providers.clone();
    let cancel = state.shutdown_token.child_token();
    mgr.list_free_models(provider_id, refresh.unwrap_or(true), cancel)
        .await
        .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn settings_get(state: State<'_, AppState>) -> Result<AppSettings, ErrorEnvelope> {
    let mgr = state.providers.clone();
    tokio::task::spawn_blocking(move || mgr.get_settings())
        .await
        .map_err(|e| {
            ErrorEnvelope::from(AppError::new(
                ErrorCode::InternalError,
                format!("settings_get task panicked: {e}"),
                false,
            ))
        })?
        .map_err(ErrorEnvelope::from)
}

#[tauri::command]
pub async fn settings_update(
    state: State<'_, AppState>,
    patch: SettingsUpdatePatch,
) -> Result<AppSettings, ErrorEnvelope> {
    let mgr = state.providers.clone();
    tokio::task::spawn_blocking(move || mgr.update_settings(patch))
        .await
        .map_err(|e| {
            ErrorEnvelope::from(AppError::new(
                ErrorCode::InternalError,
                format!("settings_update task panicked: {e}"),
                false,
            ))
        })?
        .map_err(ErrorEnvelope::from)
}
