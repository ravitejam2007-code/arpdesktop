pub mod app_state;
pub mod commands;
pub mod credentials;
pub mod domain;
pub mod errors;
pub mod events;
pub mod git;
pub mod providers;
pub mod security;
pub mod storage;
pub mod workspace;

use std::path::PathBuf;
use std::sync::Arc;

use tauri::{Manager, RunEvent};

use app_state::AppState;
use credentials::WindowsCredentialStore;
use providers::transport::ProviderHttpClient;
use providers::{
    AnthropicProvider, ChatProvider, FakeProvider, GeminiProvider, OpenAIProvider,
    OpenRouterProvider, ProviderManager,
};
use security::init_redacted_logging;
use storage::StorageService;
use workspace::ProjectService;

fn resolve_db_path(app: &tauri::App) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let app_data_dir = app.path().app_data_dir()?;
    Ok(app_data_dir.join("arpcode.db"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_redacted_logging();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let db_path = resolve_db_path(app)?;
            let (storage, db_summary) = StorageService::open_and_initialize(&db_path)
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            let projects = ProjectService::new(storage.clone())
                .map_err(|e| std::io::Error::other(e.to_string()))?;

            let http =
                ProviderHttpClient::new().map_err(|e| std::io::Error::other(e.to_string()))?;
            let fake_provider = FakeProvider::new();
            let cred_store: Arc<dyn credentials::CredentialStore> =
                Arc::new(WindowsCredentialStore::default());
            let adapters: Vec<Arc<dyn ChatProvider>> = vec![
                Arc::new(AnthropicProvider::new(http.clone())),
                Arc::new(OpenRouterProvider::new(http.clone())),
                Arc::new(OpenAIProvider::new(http.clone())),
                Arc::new(GeminiProvider::new(http)),
                Arc::new(fake_provider.clone()),
            ];
            let providers = ProviderManager::new(storage.clone(), cred_store, adapters)
                .map_err(|e| std::io::Error::other(e.to_string()))?;

            tracing::info!(
                migration_version = db_summary.migration_version,
                table_count = db_summary.table_count,
                index_count = db_summary.index_count,
                recovered_orphans = db_summary.recovered_orphaned_turns,
                "ARPCODE SQLite & AppState initialized"
            );

            let version = app.package_info().version.to_string();
            app.manage(AppState::new(
                version,
                storage,
                db_summary,
                projects,
                providers,
                fake_provider,
            ));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::foundation::foundation_health_check,
            commands::foundation::foundation_trigger_roundtrip_event,
            commands::project::project_open,
            commands::project::project_get_active,
            commands::project::project_close,
            commands::project::project_get_git_status,
            commands::provider::provider_list,
            commands::provider::provider_save_credential,
            commands::provider::provider_delete_credential,
            commands::provider::provider_test_connection,
            commands::provider::provider_list_models,
            commands::provider::settings_get,
            commands::provider::settings_update,
        ])
        .build(tauri::generate_context!())
        .expect("error while building ARPCODE Tauri application");

    app.run(|app_handle, event| {
        if matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit) {
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.shutdown();
            }
        }
    });
}
