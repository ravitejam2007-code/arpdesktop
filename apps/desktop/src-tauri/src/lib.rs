pub mod app_state;
pub mod commands;
pub mod context;
pub mod credentials;
pub mod domain;
pub mod errors;
pub mod events;
pub mod git;
pub mod patches;
pub mod process;
pub mod providers;
pub mod runtime;
pub mod security;
pub mod sessions;
pub mod storage;
pub mod tools;
pub mod workspace;

use std::path::PathBuf;
use std::sync::Arc;

use tauri::{Manager, RunEvent};
use tokio_util::sync::CancellationToken;

use app_state::AppState;
#[cfg(debug_assertions)]
use credentials::InMemoryCredentialStore;
use credentials::WindowsCredentialStore;
use providers::transport::ProviderHttpClient;
use providers::{
    AnthropicProvider, ChatProvider, FakeProvider, GeminiProvider, OpenAIProvider,
    OpenRouterProvider, ProviderManager,
};
use runtime::TurnManager;
use security::init_redacted_logging;
use sessions::SessionService;
use storage::StorageService;
use workspace::ProjectService;

fn resolve_db_path(app: &tauri::App) -> Result<PathBuf, Box<dyn std::error::Error>> {
    #[cfg(debug_assertions)]
    if let Ok(custom) = std::env::var("ARPCODE_TEST_DB_PATH") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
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
            #[cfg(debug_assertions)]
            let cred_store: Arc<dyn credentials::CredentialStore> =
                if std::env::var("ARPCODE_TEST_IN_MEMORY_CREDS").as_deref() == Ok("1") {
                    Arc::new(InMemoryCredentialStore::default())
                } else {
                    Arc::new(WindowsCredentialStore::default())
                };
            #[cfg(not(debug_assertions))]
            let cred_store: Arc<dyn credentials::CredentialStore> =
                Arc::new(WindowsCredentialStore::default());
            #[cfg(debug_assertions)]
            let adapters: Vec<Arc<dyn ChatProvider>> = vec![
                Arc::new(AnthropicProvider::new(http.clone())),
                Arc::new(OpenRouterProvider::new(http.clone())),
                Arc::new(OpenAIProvider::new(http.clone())),
                Arc::new(GeminiProvider::new(http)),
                Arc::new(fake_provider.clone()),
            ];
            #[cfg(not(debug_assertions))]
            let adapters: Vec<Arc<dyn ChatProvider>> = vec![
                Arc::new(AnthropicProvider::new(http.clone())),
                Arc::new(OpenRouterProvider::new(http.clone())),
                Arc::new(OpenAIProvider::new(http.clone())),
                Arc::new(GeminiProvider::new(http)),
            ];
            let providers = ProviderManager::new(storage.clone(), cred_store, adapters)
                .map_err(|e| std::io::Error::other(e.to_string()))?;

            let shutdown_token = CancellationToken::new();
            let sessions = SessionService::new(storage.clone());
            let turns = TurnManager::new(
                sessions.clone(),
                providers.clone(),
                projects.clone(),
                shutdown_token.child_token(),
            );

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
                sessions,
                turns,
                fake_provider,
                shutdown_token,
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
            commands::provider::provider_list_free_models,
            commands::provider::settings_get,
            commands::provider::settings_update,
            commands::session::session_create,
            commands::session::session_list,
            commands::session::session_get,
            commands::session::session_rename,
            commands::session::session_delete,
            commands::session::session_set_mode,
            commands::session::session_set_model,
            commands::session::session_send_message,
            commands::session::session_cancel_turn,
            commands::session::session_compact,
            commands::session::session_compact_cancel,
            commands::context::context_search,
            commands::context::context_resolve,
            commands::context::workspace_list_dir,
            commands::context::workspace_read_file,
            commands::context::workspace_search_content,
            commands::diff::diff_get,
            commands::agent::approval_resolve,
            commands::agent::patch_apply,
            commands::agent::patch_reject,
            commands::agent::patch_revert,
            commands::agent::patch_list,
            commands::agent::tool_runs_list,
            commands::agent::command_resolve_approval,
            commands::agent::command_cancel,
            commands::agent::command_list,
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
