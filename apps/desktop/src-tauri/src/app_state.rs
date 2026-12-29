use tokio_util::sync::CancellationToken;

use crate::events::SequenceGenerator;
use crate::providers::{FakeProvider, ProviderManager};
use crate::storage::{DbVerificationSummary, StorageService};
use crate::workspace::ProjectService;

/// Shared application state managed by Tauri (`ADR-001`, `ADR-002`).
pub struct AppState {
    pub app_version: String,
    pub storage: StorageService,
    pub db_summary: DbVerificationSummary,
    pub projects: ProjectService,
    pub providers: ProviderManager,
    pub fake_provider: FakeProvider,
    pub seq: SequenceGenerator,
    pub shutdown_token: CancellationToken,
}

impl AppState {
    pub fn new(
        app_version: impl Into<String>,
        storage: StorageService,
        db_summary: DbVerificationSummary,
        projects: ProjectService,
        providers: ProviderManager,
        fake_provider: FakeProvider,
    ) -> Self {
        Self {
            app_version: app_version.into(),
            storage,
            db_summary,
            projects,
            providers,
            fake_provider,
            seq: SequenceGenerator::default(),
            shutdown_token: CancellationToken::new(),
        }
    }

    pub fn shutdown(&self) {
        if self.shutdown_token.is_cancelled() {
            return;
        }
        self.shutdown_token.cancel();
        if let Err(err) = self.storage.checkpoint_wal() {
            tracing::warn!(error_code = ?err.code, "WAL checkpoint on shutdown returned warning");
        } else {
            tracing::info!("ARPCODE shutdown cancellation & SQLite WAL checkpoint completed");
        }
    }
}
