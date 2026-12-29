use tokio_util::sync::CancellationToken;

use crate::events::SequenceGenerator;
use crate::providers::{FakeProvider, ProviderManager};
use crate::runtime::TurnManager;
use crate::sessions::SessionService;
use crate::storage::{DbVerificationSummary, StorageService};
use crate::workspace::ProjectService;

/// Shared application state managed by Tauri (`ADR-001`, `ADR-002`).
pub struct AppState {
    pub app_version: String,
    pub storage: StorageService,
    pub db_summary: DbVerificationSummary,
    pub projects: ProjectService,
    pub providers: ProviderManager,
    pub sessions: SessionService,
    pub turns: TurnManager,
    pub fake_provider: FakeProvider,
    pub seq: SequenceGenerator,
    pub shutdown_token: CancellationToken,
}

impl AppState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        app_version: impl Into<String>,
        storage: StorageService,
        db_summary: DbVerificationSummary,
        projects: ProjectService,
        providers: ProviderManager,
        sessions: SessionService,
        turns: TurnManager,
        fake_provider: FakeProvider,
        shutdown_token: CancellationToken,
    ) -> Self {
        Self {
            app_version: app_version.into(),
            storage,
            db_summary,
            projects,
            providers,
            sessions,
            turns,
            fake_provider,
            seq: SequenceGenerator::default(),
            shutdown_token,
        }
    }

    pub fn shutdown(&self) {
        if self.shutdown_token.is_cancelled() {
            return;
        }
        self.shutdown_token.cancel();
        self.turns.cancel_all_active_turns();
        if let Err(err) = self.storage.checkpoint_wal() {
            tracing::warn!(error_code = ?err.code, "WAL checkpoint on shutdown returned warning");
        } else {
            tracing::info!("ARPCODE shutdown cancellation & SQLite WAL checkpoint completed");
        }
    }
}
