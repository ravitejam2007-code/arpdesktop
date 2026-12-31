use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::credentials::{
    credential_account_key, credential_ref_label, CredentialStore, SecretString,
};
use crate::domain::ProviderId;
use crate::errors::{AppError, ErrorCode};
use crate::events::now_rfc3339;
use crate::security::{redact_sensitive, validate_non_empty_trimmed};
use crate::storage::StorageService;

use super::curated::{curated_models_for_provider, deduplicate_models};
use super::{
    ChatProvider, ConnectionStatus, ModelDiscoverySource, ModelInfo, ProviderCapabilities,
    ProviderConnectionState,
};

const SETTINGS_PROVIDER_KEY: &str = "selected_provider_id";
const SETTINGS_MODELS_MAP_KEY: &str = "selected_models_by_provider";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ProviderConfigSummary {
    pub provider_id: ProviderId,
    pub display_name: String,
    pub has_credential: bool,
    pub keychain_ref: Option<String>,
    pub default_model_id: Option<String>,
    pub enabled: bool,
    pub validation_status: ProviderConnectionState,
    pub validation_message: Option<String>,
    pub validated_at: Option<String>,
    pub updated_at: String,
    pub capabilities: ProviderCapabilitiesSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ProviderCapabilitiesSummary {
    pub supports_live_model_discovery: bool,
    pub supports_tool_calling: bool,
    pub supports_streaming: bool,
    pub requires_credential: bool,
    pub is_test_only: bool,
    pub discovery_note: String,
    pub privacy_disclosure: String,
}

impl From<ProviderCapabilities> for ProviderCapabilitiesSummary {
    fn from(value: ProviderCapabilities) -> Self {
        Self {
            supports_live_model_discovery: value.supports_live_model_discovery,
            supports_tool_calling: value.supports_tool_calling,
            supports_streaming: value.supports_streaming,
            requires_credential: value.requires_credential,
            is_test_only: value.is_test_only,
            discovery_note: value.discovery_note.to_string(),
            privacy_disclosure: value.privacy_disclosure.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct AppSettings {
    pub selected_provider: ProviderId,
    pub selected_model_id: String,
    pub selected_models_by_provider: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct SettingsUpdatePatch {
    #[serde(default)]
    pub selected_provider: Option<ProviderId>,
    #[serde(default)]
    pub selected_model_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ProviderSelectionResponse {
    pub providers: Vec<ProviderConfigSummary>,
    pub settings: AppSettings,
    pub credential_store_backend: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ProviderTestResponse {
    pub status: ConnectionStatus,
    pub provider: ProviderConfigSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ProviderCatalogueResponse {
    pub provider_id: ProviderId,
    pub models: Vec<ModelInfo>,
    pub cache_source: String,
    pub last_fetched_at: Option<String>,
    pub discovery_note: String,
}

/// Orchestrates registered `ChatProvider` adapters, OS credential storage (`CredentialStore`),
/// hybrid SQLite `model_cache`, non-secret `provider_configs`, and active selection preferences.
#[derive(Clone)]
pub struct ProviderManager {
    storage: StorageService,
    credentials: Arc<dyn CredentialStore>,
    adapters: HashMap<ProviderId, Arc<dyn ChatProvider>>,
}

impl ProviderManager {
    pub fn new(
        storage: StorageService,
        credentials: Arc<dyn CredentialStore>,
        adapters_list: Vec<Arc<dyn ChatProvider>>,
    ) -> Result<Self, AppError> {
        let mut adapters = HashMap::new();
        for adapter in adapters_list {
            adapters.insert(adapter.provider_id(), adapter);
        }

        let manager = Self {
            storage,
            credentials,
            adapters,
        };
        manager.seed_provider_configs_and_curated_cache()?;
        Ok(manager)
    }

    pub fn credential_store_backend(&self) -> &'static str {
        self.credentials.store_name()
    }

    fn adapter_for(&self, provider_id: ProviderId) -> Result<Arc<dyn ChatProvider>, AppError> {
        self.adapters.get(&provider_id).cloned().ok_or_else(|| {
            AppError::new(
                ErrorCode::NotFound,
                format!(
                    "No adapter registered for provider '{}'",
                    provider_id.as_str()
                ),
                false,
            )
        })
    }

    fn seed_provider_configs_and_curated_cache(&self) -> Result<(), AppError> {
        let now = now_rfc3339();
        self.storage.with_connection(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| AppError::storage(format!("Failed to start provider seed tx: {e}")))?;

            for provider_id in ProviderId::all() {
                let Some(adapter) = self.adapters.get(&provider_id) else {
                    if provider_id == ProviderId::Fake {
                        continue;
                    }
                    return Err(AppError::internal(format!(
                        "Missing adapter during seed for {}",
                        provider_id.as_str()
                    )));
                };
                let curated = curated_models_for_provider(provider_id);
                let default_model = curated.first().map(|m| m.model_id.as_str());
                let initial_status = if provider_id == ProviderId::Fake {
                    ProviderConnectionState::Validated.as_db_str()
                } else {
                    ProviderConnectionState::NotConfigured.as_db_str()
                };
                let initial_msg = if provider_id == ProviderId::Fake {
                    Some("FakeProvider ready offline (no network requests)")
                } else {
                    None
                };

                tx.execute(
                    "INSERT INTO provider_configs (
                        id, provider_id, display_name, keychain_ref, default_model_id,
                        enabled, updated_at, validation_status, validation_message, validated_at
                     ) VALUES (?1, ?2, ?3, NULL, ?4, 1, ?5, ?6, ?7, NULL)
                     ON CONFLICT(provider_id) DO NOTHING",
                    params![
                        format!("prov_{}", provider_id.as_str()),
                        provider_id.as_str(),
                        adapter.display_name(),
                        default_model,
                        now,
                        initial_status,
                        initial_msg,
                    ],
                )
                .map_err(|e| AppError::storage(format!("Failed to seed provider_configs: {e}")))?;

                // Seed curated rows if model_cache has zero rows for this provider
                let cached_count: i64 = tx
                    .query_row(
                        "SELECT COUNT(*) FROM model_cache WHERE provider_id = ?1",
                        params![provider_id.as_str()],
                        |r| r.get(0),
                    )
                    .map_err(|e| AppError::storage(format!("Failed to count model_cache: {e}")))?;

                if cached_count == 0 {
                    for model in curated {
                        insert_or_update_cached_model(&tx, &model, &now)?;
                    }
                }
            }

            tx.commit().map_err(|e| {
                AppError::storage(format!("Failed to commit provider seed tx: {e}"))
            })?;
            Ok(())
        })
    }

    /// Reconciles `provider_configs` against OS Credential Manager state without network I/O,
    /// returning all registered providers (real cloud BYOK providers first, `Fake` explicitly last).
    pub fn list_providers(&self) -> Result<ProviderSelectionResponse, AppError> {
        let now = now_rfc3339();
        let mut summaries = Vec::new();

        for provider_id in ProviderId::all() {
            let Some(adapter) = self.adapters.get(&provider_id).cloned() else {
                if provider_id == ProviderId::Fake {
                    continue;
                }
                return Err(AppError::new(
                    ErrorCode::NotFound,
                    format!(
                        "No adapter registered for provider '{}'",
                        provider_id.as_str()
                    ),
                    false,
                ));
            };
            let summary = self.reconcile_and_load_provider(provider_id, &adapter, &now)?;
            summaries.push(summary);
        }

        let settings = self.get_settings()?;
        Ok(ProviderSelectionResponse {
            providers: summaries,
            settings,
            credential_store_backend: self.credentials.store_name().to_string(),
        })
    }

    fn reconcile_and_load_provider(
        &self,
        provider_id: ProviderId,
        adapter: &Arc<dyn ChatProvider>,
        now: &str,
    ) -> Result<ProviderConfigSummary, AppError> {
        if provider_id == ProviderId::Fake {
            return self.load_provider_row(provider_id, false, adapter);
        }

        let account = credential_account_key(provider_id)?;
        let expected_ref = credential_ref_label(provider_id)?;
        let has_cred = self.credentials.exists(&account)?;

        self.storage.with_connection(|conn| {
            let row = conn
                .query_row(
                    "SELECT keychain_ref, validation_status FROM provider_configs WHERE provider_id = ?1",
                    params![provider_id.as_str()],
                    |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?)),
                )
                .map_err(|e| AppError::storage(format!("Failed to query provider row: {e}")))?;

            if !has_cred && (row.0.is_some() || row.1 != "not_configured") {
                conn.execute(
                    "UPDATE provider_configs
                     SET keychain_ref = NULL,
                         validation_status = 'not_configured',
                         validation_message = 'Credential not present in OS store.',
                         validated_at = NULL,
                         updated_at = ?2
                     WHERE provider_id = ?1",
                    params![provider_id.as_str(), now],
                )
                .map_err(|e| AppError::storage(format!("Failed to reconcile missing cred: {e}")))?;
            } else if has_cred && row.0.is_none() {
                conn.execute(
                    "UPDATE provider_configs
                     SET keychain_ref = ?2,
                         validation_status = CASE
                             WHEN validation_status = 'not_configured' THEN 'not_yet_validated'
                             ELSE validation_status
                         END,
                         updated_at = ?3
                     WHERE provider_id = ?1",
                    params![provider_id.as_str(), expected_ref, now],
                )
                .map_err(|e| AppError::storage(format!("Failed to reconcile found cred: {e}")))?;
            }

            Ok(())
        })?;

        self.load_provider_row(provider_id, has_cred, adapter)
    }

    fn load_provider_row(
        &self,
        provider_id: ProviderId,
        has_credential: bool,
        adapter: &Arc<dyn ChatProvider>,
    ) -> Result<ProviderConfigSummary, AppError> {
        let row = self.storage.with_connection(|conn| {
            conn.query_row(
                "SELECT display_name, keychain_ref, default_model_id, enabled,
                        validation_status, validation_message, validated_at, updated_at
                 FROM provider_configs WHERE provider_id = ?1",
                params![provider_id.as_str()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, i64>(3)? != 0,
                        r.get::<_, String>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, Option<String>>(6)?,
                        r.get::<_, String>(7)?,
                    ))
                },
            )
            .map_err(|e| AppError::storage(format!("Failed to load provider config: {e}")))
        })?;

        let status = if provider_id == ProviderId::Fake {
            ProviderConnectionState::Validated
        } else if !has_credential {
            ProviderConnectionState::NotConfigured
        } else {
            ProviderConnectionState::from_db_str(&row.4)
        };

        Ok(ProviderConfigSummary {
            provider_id,
            display_name: row.0,
            has_credential,
            keychain_ref: row.1,
            default_model_id: row.2,
            enabled: row.3,
            validation_status: status,
            validation_message: row.5,
            validated_at: row.6,
            updated_at: row.7,
            capabilities: adapter.capabilities().into(),
        })
    }

    /// Saves or replaces a provider API key inside `CredentialStore` and invalidates any stale
    /// validation state in SQLite (`never` storing the key itself in SQLite).
    pub fn save_credential(
        &self,
        provider_id: ProviderId,
        raw_api_key: &str,
    ) -> Result<ProviderConfigSummary, AppError> {
        let cleaned = validate_non_empty_trimmed("api_key", raw_api_key, 512)?;
        if cleaned.chars().any(char::is_whitespace) {
            return Err(AppError::invalid_input(
                "API key must not contain spaces or line breaks",
            ));
        }

        let adapter = self.adapter_for(provider_id)?;
        let account = credential_account_key(provider_id)?;
        let ref_label = credential_ref_label(provider_id)?;
        let secret = SecretString::new(cleaned);
        let had_existing = self.credentials.exists(&account)?;

        // Write secret to OS Credential Manager first
        self.credentials.save(&account, &secret)?;
        drop(secret);

        let now = now_rfc3339();
        let db_res = self.storage.with_connection(|conn| {
            conn.execute(
                "UPDATE provider_configs
                 SET keychain_ref = ?2,
                     validation_status = 'not_yet_validated',
                     validation_message = 'Credential saved; run Test Connection to verify.',
                     validated_at = NULL,
                     updated_at = ?3
                 WHERE provider_id = ?1",
                params![provider_id.as_str(), ref_label, now],
            )
            .map_err(|e| AppError::storage(format!("Failed to persist provider metadata: {e}")))
        });

        if let Err(err) = db_res {
            // Avoid orphaned OS credential when metadata persistence fails on fresh add
            if !had_existing {
                let _ = self.credentials.delete(&account);
            }
            return Err(err);
        }

        self.load_provider_row(provider_id, true, &adapter)
    }

    /// Removes the provider credential from `CredentialStore` and clears SQLite status metadata.
    /// Never reports success if OS credential deletion fails.
    pub fn delete_credential(
        &self,
        provider_id: ProviderId,
    ) -> Result<ProviderConfigSummary, AppError> {
        let adapter = self.adapter_for(provider_id)?;
        let account = credential_account_key(provider_id)?;

        // Delete from OS vault first; propagate error immediately on failure
        self.credentials.delete(&account)?;

        let now = now_rfc3339();
        self.storage.with_connection(|conn| {
            conn.execute(
                "UPDATE provider_configs
                 SET keychain_ref = NULL,
                     validation_status = 'not_configured',
                     validation_message = NULL,
                     validated_at = NULL,
                     updated_at = ?2
                 WHERE provider_id = ?1",
                params![provider_id.as_str(), now],
            )
            .map_err(|e| AppError::storage(format!("Failed to clear provider metadata: {e}")))
        })?;

        self.load_provider_row(provider_id, false, &adapter)
    }

    /// Tests provider authentication directly from the OS Credential Manager using HTTPS without
    /// consuming paid message generation tokens (`GET /models` or OpenRouter `GET /key`).
    pub async fn test_connection(
        &self,
        provider_id: ProviderId,
        cancel: CancellationToken,
    ) -> Result<ProviderTestResponse, AppError> {
        let adapter = self.adapter_for(provider_id)?;

        let (secret, has_cred) = if provider_id == ProviderId::Fake {
            (None, false)
        } else {
            let account = credential_account_key(provider_id)?;
            let loaded = self.credentials.load(&account)?;
            let present = loaded.is_some();
            (loaded, present)
        };

        let status = if provider_id != ProviderId::Fake && !has_cred {
            ConnectionStatus {
                ok: false,
                provider_id,
                state: ProviderConnectionState::NotConfigured,
                message: format!(
                    "No API key configured for {}. Save your key before testing connection.",
                    adapter.display_name()
                ),
            }
        } else {
            adapter.test_connection(secret.as_ref(), cancel).await?
        };
        drop(secret);

        let now = now_rfc3339();
        let validated_at = if status.ok { Some(now.clone()) } else { None };
        let safe_msg = redact_sensitive(&status.message);

        if provider_id != ProviderId::Fake {
            self.storage.with_connection(|conn| {
                conn.execute(
                    "UPDATE provider_configs
                     SET validation_status = ?2,
                         validation_message = ?3,
                         validated_at = COALESCE(?4, validated_at),
                         updated_at = ?5
                     WHERE provider_id = ?1",
                    params![
                        provider_id.as_str(),
                        status.state.as_db_str(),
                        safe_msg,
                        validated_at,
                        now
                    ],
                )
                .map_err(|e| AppError::storage(format!("Failed to save connection status: {e}")))
            })?;
        }

        let provider = self.load_provider_row(provider_id, has_cred, &adapter)?;
        Ok(ProviderTestResponse { status, provider })
    }

    /// Loads hybrid model catalogue for `provider_id`.
    /// - `refresh == false`: returns cached SQLite / curated models offline without external I/O.
    /// - `refresh == true`: requires stored credential (except `Fake`), queries vendor `/models`,
    ///   merges & deduplicates with curated capabilities, and updates `model_cache` atomically.
    pub async fn list_models(
        &self,
        provider_id: ProviderId,
        refresh: bool,
        cancel: CancellationToken,
    ) -> Result<ProviderCatalogueResponse, AppError> {
        let adapter = self.adapter_for(provider_id)?;
        let note = adapter.capabilities().discovery_note.to_string();

        if !refresh {
            let (models, latest_fetched) = self.read_cached_models(provider_id)?;
            if !models.is_empty() {
                let source = if models
                    .iter()
                    .any(|m| m.discovery_source != ModelDiscoverySource::Curated)
                {
                    "cached"
                } else {
                    "curated"
                };
                return Ok(ProviderCatalogueResponse {
                    provider_id,
                    models,
                    cache_source: source.to_string(),
                    last_fetched_at: latest_fetched,
                    discovery_note: note,
                });
            }

            let curated = deduplicate_models(curated_models_for_provider(provider_id));
            return Ok(ProviderCatalogueResponse {
                provider_id,
                models: curated,
                cache_source: "curated".to_string(),
                last_fetched_at: None,
                discovery_note: note,
            });
        }

        let secret = if provider_id == ProviderId::Fake {
            None
        } else {
            let account = credential_account_key(provider_id)?;
            let loaded = self.credentials.load(&account)?;
            if loaded.is_none() {
                return Err(AppError::new(
                    ErrorCode::MissingCredential,
                    format!(
                        "Save a {} API key before refreshing live models.",
                        adapter.display_name()
                    ),
                    false,
                ));
            }
            loaded
        };

        let discovered = adapter.list_models(secret.as_ref(), cancel).await?;
        drop(secret);

        let now = now_rfc3339();
        let live_ids: HashSet<String> = discovered.iter().map(|m| m.model_id.clone()).collect();

        self.storage.with_connection(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| AppError::storage(format!("Failed to begin model_cache tx: {e}")))?;

            // Mark previously cached entries missing from the latest live scan as unavailable
            // rather than fabricating ongoing availability.
            let mut stmt = tx
                .prepare("SELECT model_id FROM model_cache WHERE provider_id = ?1")
                .map_err(|e| AppError::storage(format!("Failed to query model_cache ids: {e}")))?;
            let existing_ids: Vec<String> = stmt
                .query_map(params![provider_id.as_str()], |r| r.get(0))
                .map_err(|e| AppError::storage(format!("Failed to read model_cache ids: {e}")))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| AppError::storage(format!("Failed to collect cache ids: {e}")))?;
            drop(stmt);

            for old_id in existing_ids {
                if !live_ids.contains(&old_id) {
                    tx.execute(
                        "UPDATE model_cache SET is_available = 0 WHERE provider_id = ?1 AND model_id = ?2",
                        params![provider_id.as_str(), old_id],
                    )
                    .map_err(|e| {
                        AppError::storage(format!("Failed to mark unavailable cached model: {e}"))
                    })?;
                }
            }

            for model in &discovered {
                insert_or_update_cached_model(&tx, model, &now)?;
            }

            tx.commit()
                .map_err(|e| AppError::storage(format!("Failed to commit model_cache tx: {e}")))?;
            Ok(())
        })?;

        let (stored_models, fetched_at) = self.read_cached_models(provider_id)?;
        Ok(ProviderCatalogueResponse {
            provider_id,
            models: stored_models,
            cache_source: "live_refreshed".to_string(),
            last_fetched_at: fetched_at,
            discovery_note: note,
        })
    }

    fn read_cached_models(
        &self,
        provider_id: ProviderId,
    ) -> Result<(Vec<ModelInfo>, Option<String>), AppError> {
        self.storage.with_connection(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT model_id, display_name, context_window, supports_tools,
                            supports_streaming, is_curated, is_deprecated, discovery_source,
                            supports_vision, supports_structured_outputs, supports_reasoning,
                            is_available, fetched_at
                     FROM model_cache
                     WHERE provider_id = ?1
                     ORDER BY is_available DESC, is_curated DESC, is_deprecated ASC, display_name ASC",
                )
                .map_err(|e| AppError::storage(format!("Failed to prepare model_cache query: {e}")))?;

            let mut latest_fetched: Option<String> = None;
            let rows = stmt
                .query_map(params![provider_id.as_str()], |r| {
                    let is_curated = r.get::<_, i64>(5)? != 0;
                    let src_raw = r.get::<_, String>(7)?;
                    let source = if src_raw == "curated" && !is_curated {
                        ModelDiscoverySource::Live
                    } else {
                        ModelDiscoverySource::from_db_str(&src_raw)
                    };
                    let fetched = r.get::<_, String>(12)?;
                    Ok((
                        ModelInfo {
                            provider_id,
                            model_id: r.get(0)?,
                            display_name: r.get(1)?,
                            context_window: r
                                .get::<_, Option<i64>>(2)?
                                .and_then(|n| u32::try_from(n).ok()),
                            supports_tools: r.get::<_, i64>(3)? != 0,
                            supports_streaming: r.get::<_, i64>(4)? != 0,
                            supports_vision: r.get::<_, Option<i64>>(8)?.map(|v| v != 0),
                            supports_structured_outputs: r.get::<_, Option<i64>>(9)?.map(|v| v != 0),
                            supports_reasoning: r.get::<_, Option<i64>>(10)?.map(|v| v != 0),
                            discovery_source: source,
                            is_deprecated: r.get::<_, i64>(6)? != 0,
                            is_available: r.get::<_, i64>(11)? != 0,
                        },
                        fetched,
                    ))
                })
                .map_err(|e| AppError::storage(format!("Failed to read model_cache rows: {e}")))?;

            let mut out = Vec::new();
            for item in rows {
                let (m, fetched) = item
                    .map_err(|e| AppError::storage(format!("Failed to decode model_cache: {e}")))?;
                if latest_fetched.as_deref().map_or(true, |cur| fetched.as_str() > cur) {
                    latest_fetched = Some(fetched);
                }
                out.push(m);
            }
            Ok((deduplicate_models(out), latest_fetched))
        })
    }

    /// Fetches/refreshes models from the BYOK provider and returns only free-tier models
    /// (`:free`, zero-cost OpenRouter pricing, or Gemini free-tier models).
    pub async fn list_free_models(
        &self,
        provider_id: ProviderId,
        refresh: bool,
        cancel: CancellationToken,
    ) -> Result<ProviderCatalogueResponse, AppError> {
        let mut resp = self.list_models(provider_id, refresh, cancel).await?;
        resp.models.retain(super::is_free_model);
        Ok(resp)
    }

    pub fn get_settings(&self) -> Result<AppSettings, AppError> {
        self.storage.with_connection(|conn| {
            let raw_selected: ProviderId = conn
                .query_row(
                    "SELECT value_json FROM settings WHERE key = ?1",
                    params![SETTINGS_PROVIDER_KEY],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .map_err(|e| AppError::storage(format!("Failed to read selected_provider: {e}")))?
                .and_then(|raw| serde_json::from_str::<ProviderId>(&raw).ok())
                .unwrap_or(ProviderId::Anthropic);
            let selected_provider = if raw_selected == ProviderId::Fake
                && !self.adapters.contains_key(&ProviderId::Fake)
            {
                ProviderId::Anthropic
            } else {
                raw_selected
            };

            let mut map: BTreeMap<String, String> = conn
                .query_row(
                    "SELECT value_json FROM settings WHERE key = ?1",
                    params![SETTINGS_MODELS_MAP_KEY],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .map_err(|e| AppError::storage(format!("Failed to read selected_models_map: {e}")))?
                .and_then(|raw| serde_json::from_str::<BTreeMap<String, String>>(&raw).ok())
                .unwrap_or_default();

            for pid in ProviderId::all() {
                let key = pid.as_str().to_string();
                if let std::collections::btree_map::Entry::Vacant(entry) = map.entry(key) {
                    if let Some(first) = curated_models_for_provider(pid).first() {
                        entry.insert(first.model_id.clone());
                    }
                }
            }

            let selected_model_id = map
                .get(selected_provider.as_str())
                .cloned()
                .or_else(|| {
                    curated_models_for_provider(selected_provider)
                        .first()
                        .map(|m| m.model_id.clone())
                })
                .unwrap_or_default();

            Ok(AppSettings {
                selected_provider,
                selected_model_id,
                selected_models_by_provider: map,
            })
        })
    }

    pub fn update_settings(&self, patch: SettingsUpdatePatch) -> Result<AppSettings, AppError> {
        let mut current = self.get_settings()?;
        let now = now_rfc3339();

        if let Some(next_provider) = patch.selected_provider {
            let _ = self.adapter_for(next_provider)?;
            current.selected_provider = next_provider;
        }

        if let Some(raw_model) = patch.selected_model_id {
            let valid_model = validate_non_empty_trimmed("selected_model_id", &raw_model, 256)?;
            current.selected_models_by_provider.insert(
                current.selected_provider.as_str().to_string(),
                valid_model.clone(),
            );
            current.selected_model_id = valid_model.clone();

            self.storage.with_connection(|conn| {
                conn.execute(
                    "UPDATE provider_configs SET default_model_id = ?2, updated_at = ?3 WHERE provider_id = ?1",
                    params![current.selected_provider.as_str(), valid_model, now],
                )
                .map_err(|e| AppError::storage(format!("Failed to update default_model_id: {e}")))
            })?;
        } else {
            current.selected_model_id = current
                .selected_models_by_provider
                .get(current.selected_provider.as_str())
                .cloned()
                .unwrap_or_default();
        }

        let provider_json = serde_json::to_string(&current.selected_provider).map_err(|e| {
            AppError::internal(format!("Failed to serialize provider setting: {e}"))
        })?;
        let map_json =
            serde_json::to_string(&current.selected_models_by_provider).map_err(|e| {
                AppError::internal(format!("Failed to serialize model map setting: {e}"))
            })?;

        self.storage.with_connection(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| AppError::storage(format!("Failed to start settings tx: {e}")))?;

            tx.execute(
                "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
                params![SETTINGS_PROVIDER_KEY, provider_json, now],
            )
            .map_err(|e| AppError::storage(format!("Failed to save selected_provider: {e}")))?;

            tx.execute(
                "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
                params![SETTINGS_MODELS_MAP_KEY, map_json, now],
            )
            .map_err(|e| AppError::storage(format!("Failed to save selected_models: {e}")))?;

            tx.commit()
                .map_err(|e| AppError::storage(format!("Failed to commit settings tx: {e}")))?;
            Ok(())
        })?;

        Ok(current)
    }

    /// Resolves stored credential for backend agent runtime calls; never exposes key to IPC.
    pub fn load_credential_internal(
        &self,
        provider_id: ProviderId,
    ) -> Result<Option<SecretString>, AppError> {
        if provider_id == ProviderId::Fake {
            return Ok(None);
        }
        let account = credential_account_key(provider_id)?;
        self.credentials.load(&account)
    }

    /// Validates provider, model, and credential availability for a turn, returning the
    /// adapter handle, transient secret (if required), and verified catalogue metadata.
    #[allow(clippy::type_complexity)]
    pub fn resolve_for_turn(
        &self,
        provider_id: ProviderId,
        model_id: &str,
    ) -> Result<(Arc<dyn ChatProvider>, Option<SecretString>, ModelInfo), AppError> {
        let valid_model_id = validate_non_empty_trimmed("model_id", model_id, 256)?;
        let adapter = self.adapter_for(provider_id)?;
        let model_info = self.lookup_model_metadata(provider_id, &valid_model_id)?;
        let caps = adapter.capabilities();

        let secret = if caps.requires_credential {
            let loaded = self.load_credential_internal(provider_id)?;
            if loaded.is_none() {
                return Err(AppError::new(
                    ErrorCode::MissingCredential,
                    format!(
                        "No API key configured for {}. Open Provider Settings to add your key.",
                        adapter.display_name()
                    ),
                    false,
                ));
            }
            loaded
        } else {
            None
        };

        Ok((adapter, secret, model_info))
    }

    /// Looks up a model from the SQLite cache or curated baseline; rejects unknown empty IDs
    /// and returns a conservative fallback `ModelInfo` if a custom live model ID is already cached.
    pub fn lookup_model_metadata(
        &self,
        provider_id: ProviderId,
        model_id: &str,
    ) -> Result<ModelInfo, AppError> {
        let valid_id = validate_non_empty_trimmed("model_id", model_id, 256)?;
        let (cached, _) = self.read_cached_models(provider_id)?;
        if let Some(found) = cached.into_iter().find(|m| m.model_id == valid_id) {
            return Ok(found);
        }

        let curated = curated_models_for_provider(provider_id);
        if let Some(found) = curated.into_iter().find(|m| m.model_id == valid_id) {
            return Ok(found);
        }

        Err(AppError::invalid_input(format!(
            "Model '{valid_id}' is not in the catalogue for provider '{}'. Refresh models or choose an available model.",
            provider_id.as_str()
        )))
    }
}

fn insert_or_update_cached_model(
    tx: &rusqlite::Transaction<'_>,
    model: &ModelInfo,
    fetched_at: &str,
) -> Result<(), AppError> {
    let is_curated = i64::from(matches!(
        model.discovery_source,
        ModelDiscoverySource::Curated | ModelDiscoverySource::Hybrid
    ));
    tx.execute(
        "INSERT INTO model_cache (
            provider_id, model_id, display_name, context_window,
            supports_tools, supports_streaming, is_curated, is_deprecated,
            fetched_at, discovery_source, supports_vision, supports_structured_outputs,
            supports_reasoning, is_available
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
         ON CONFLICT(provider_id, model_id) DO UPDATE SET
            display_name = excluded.display_name,
            context_window = excluded.context_window,
            supports_tools = excluded.supports_tools,
            supports_streaming = excluded.supports_streaming,
            is_curated = excluded.is_curated,
            is_deprecated = excluded.is_deprecated,
            fetched_at = excluded.fetched_at,
            discovery_source = excluded.discovery_source,
            supports_vision = excluded.supports_vision,
            supports_structured_outputs = excluded.supports_structured_outputs,
            supports_reasoning = excluded.supports_reasoning,
            is_available = excluded.is_available",
        params![
            model.provider_id.as_str(),
            model.model_id,
            model.display_name,
            model.context_window.map(i64::from),
            i64::from(model.supports_tools),
            i64::from(model.supports_streaming),
            is_curated,
            i64::from(model.is_deprecated),
            fetched_at,
            model.discovery_source.as_db_str(),
            model.supports_vision.map(i64::from),
            model.supports_structured_outputs.map(i64::from),
            model.supports_reasoning.map(i64::from),
            i64::from(model.is_available),
        ],
    )
    .map_err(|e| AppError::storage(format!("Failed to upsert model_cache entry: {e}")))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::InMemoryCredentialStore;
    use crate::providers::anthropic::AnthropicProvider;
    use crate::providers::fake::FakeProvider;
    use crate::providers::gemini::GeminiProvider;
    use crate::providers::openai::OpenAIProvider;
    use crate::providers::openrouter::OpenRouterProvider;
    use crate::providers::transport::test_http::{spawn_mock_server, MockHttpResponse};
    use crate::providers::transport::ProviderHttpClient;
    use tempfile::tempdir;

    fn build_test_manager(
        db_path: &std::path::Path,
        creds: Arc<InMemoryCredentialStore>,
        anthropic_base: String,
    ) -> ProviderManager {
        let (storage, _) = StorageService::open_and_initialize(db_path).unwrap();
        let http = ProviderHttpClient::new_for_test_http().unwrap();
        let adapters: Vec<Arc<dyn ChatProvider>> = vec![
            Arc::new(AnthropicProvider::with_base_url(
                http.clone(),
                anthropic_base,
            )),
            Arc::new(OpenRouterProvider::new(http.clone())),
            Arc::new(OpenAIProvider::new(http.clone())),
            Arc::new(GeminiProvider::new(http)),
            Arc::new(FakeProvider::new()),
        ];
        ProviderManager::new(storage, creds, adapters).unwrap()
    }

    #[tokio::test]
    async fn credential_lifecycle_validation_invalidation_and_restart_persistence() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("providers.db");
        let creds = Arc::new(InMemoryCredentialStore::new());

        let models_live = serde_json::json!({
            "data": [
                {
                    "id": "claude-sonnet-4-5-20250929",
                    "display_name": "Claude Sonnet 4.5",
                    "max_input_tokens": 200000,
                    "lifecycle": "active"
                },
                {
                    "id": "claude-live-custom-1",
                    "display_name": "Claude Custom Live",
                    "max_input_tokens": 128000,
                    "lifecycle": "active"
                }
            ],
            "has_more": false
        })
        .to_string();

        let (base_url, _) = spawn_mock_server(vec![
            MockHttpResponse::json(200, "{\"data\":[]}"),
            MockHttpResponse::json(200, &models_live),
        ])
        .await;

        let mgr = build_test_manager(&db_path, Arc::clone(&creds), base_url.clone());

        // 1. Initial state has zero raw secrets, NotConfigured for real providers, curated offline models
        let list0 = mgr.list_providers().unwrap();
        let anth0 = list0
            .providers
            .iter()
            .find(|p| p.provider_id == ProviderId::Anthropic)
            .unwrap();
        assert!(!anth0.has_credential);
        assert_eq!(
            anth0.validation_status,
            ProviderConnectionState::NotConfigured
        );
        assert!(anth0.keychain_ref.is_none());

        // Offline model load returns curated baseline without network call
        let cat0 = mgr
            .list_models(ProviderId::Anthropic, false, CancellationToken::new())
            .await
            .unwrap();
        assert!(!cat0.models.is_empty());

        // Refresh without credential returns MissingCredential cleanly
        let no_cred_refresh = mgr
            .list_models(ProviderId::Anthropic, true, CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(no_cred_refresh.code, ErrorCode::MissingCredential);

        // 2. Save credential -> status becomes NotYetValidated, never stores raw key in SQLite
        let saved = mgr
            .save_credential(ProviderId::Anthropic, "sk-ant-canary-secret-999")
            .unwrap();
        assert!(saved.has_credential);
        assert_eq!(
            saved.validation_status,
            ProviderConnectionState::NotYetValidated
        );
        assert_eq!(
            saved.keychain_ref.as_deref(),
            Some("wincred:ARPCODE/provider:anthropic")
        );
        assert!(!serde_json::to_string(&saved)
            .unwrap()
            .contains("canary-secret"));

        // Verify SQLite never contains the secret anywhere in provider_configs or settings
        let sqlite_bytes = std::fs::read(&db_path).unwrap();
        assert!(
            !String::from_utf8_lossy(&sqlite_bytes).contains("canary-secret"),
            "SQLite file must never contain raw API keys"
        );

        // 3. Test connection validates against endpoint & persists Validated
        let test_res = mgr
            .test_connection(ProviderId::Anthropic, CancellationToken::new())
            .await
            .unwrap();
        assert!(test_res.status.ok);
        assert_eq!(
            test_res.provider.validation_status,
            ProviderConnectionState::Validated
        );

        // 4. Refresh models merges curated + live and persists in model_cache
        let refreshed = mgr
            .list_models(ProviderId::Anthropic, true, CancellationToken::new())
            .await
            .unwrap();
        assert!(refreshed
            .models
            .iter()
            .any(|m| m.model_id == "claude-live-custom-1" && m.is_available));
        assert!(refreshed
            .models
            .iter()
            .any(|m| m.model_id == "claude-sonnet-4-20250514" && !m.is_available));

        // 5. Updating credential invalidates previous Validated status back to NotYetValidated
        let updated = mgr
            .save_credential(ProviderId::Anthropic, "sk-ant-rotated-canary-000")
            .unwrap();
        assert_eq!(
            updated.validation_status,
            ProviderConnectionState::NotYetValidated
        );

        // 6. Updating selected provider/model persists cleanly across Manager restart
        let updated_settings = mgr
            .update_settings(SettingsUpdatePatch {
                selected_provider: Some(ProviderId::Anthropic),
                selected_model_id: Some("claude-live-custom-1".to_string()),
            })
            .unwrap();
        assert_eq!(updated_settings.selected_model_id, "claude-live-custom-1");
        drop(mgr);

        let mgr2 = build_test_manager(&db_path, Arc::clone(&creds), base_url);
        let list2 = mgr2.list_providers().unwrap();
        assert_eq!(list2.settings.selected_provider, ProviderId::Anthropic);
        assert_eq!(list2.settings.selected_model_id, "claude-live-custom-1");
        let cached2 = mgr2
            .list_models(ProviderId::Anthropic, false, CancellationToken::new())
            .await
            .unwrap();
        assert!(cached2
            .models
            .iter()
            .any(|m| m.model_id == "claude-live-custom-1"));

        // 7. Credential deletion failure must NOT report success or clear SQLite metadata
        creds.set_fail_delete(true);
        assert!(mgr2.delete_credential(ProviderId::Anthropic).is_err());
        assert!(
            mgr2.list_providers()
                .unwrap()
                .providers
                .iter()
                .find(|p| p.provider_id == ProviderId::Anthropic)
                .unwrap()
                .has_credential
        );

        // Clean deletion succeeds and clears keychain_ref + status cleanly
        creds.set_fail_delete(false);
        let deleted = mgr2.delete_credential(ProviderId::Anthropic).unwrap();
        assert!(!deleted.has_credential);
        assert!(deleted.keychain_ref.is_none());
        assert_eq!(
            deleted.validation_status,
            ProviderConnectionState::NotConfigured
        );
    }

    #[test]
    fn provider_contracts_match_golden_fixtures() {
        let list_raw = include_str!("../../../../../fixtures/contracts/provider_list.json");
        let parsed_list: ProviderSelectionResponse =
            serde_json::from_str(list_raw).expect("valid provider_list fixture");
        assert_eq!(parsed_list.providers[0].provider_id, ProviderId::Anthropic);
        assert_eq!(
            parsed_list.providers[0].validation_status,
            ProviderConnectionState::Validated
        );

        let models_raw = include_str!("../../../../../fixtures/contracts/provider_models.json");
        let parsed_models: ProviderCatalogueResponse =
            serde_json::from_str(models_raw).expect("valid provider_models fixture");
        assert_eq!(parsed_models.provider_id, ProviderId::Openrouter);
        assert_eq!(
            parsed_models.models[0].discovery_source,
            ModelDiscoverySource::Hybrid
        );
    }

    #[tokio::test]
    async fn shared_provider_contract_enforces_missing_cred_and_precancel() {
        let http = ProviderHttpClient::new_for_test_http().unwrap();
        let providers: Vec<Arc<dyn ChatProvider>> = vec![
            Arc::new(AnthropicProvider::with_base_url(
                http.clone(),
                "http://127.0.0.1:9",
            )),
            Arc::new(OpenRouterProvider::with_base_url(
                http.clone(),
                "http://127.0.0.1:9",
            )),
            Arc::new(OpenAIProvider::with_base_url(
                http.clone(),
                "http://127.0.0.1:9",
            )),
            Arc::new(GeminiProvider::with_base_url(http, "http://127.0.0.1:9")),
            Arc::new(FakeProvider::new()),
        ];

        for p in providers {
            let caps = p.capabilities();
            assert!(!caps.privacy_disclosure.is_empty());
            assert!(!caps.discovery_note.is_empty());

            if p.provider_id() != ProviderId::Fake {
                assert!(caps.requires_credential);
                let conn = p
                    .test_connection(None, CancellationToken::new())
                    .await
                    .unwrap();
                assert!(!conn.ok);
                assert_eq!(conn.state, ProviderConnectionState::NotConfigured);

                let cancelled = CancellationToken::new();
                cancelled.cancel();
                let err = p
                    .list_models(Some(&SecretString::new("dummy-key")), cancelled)
                    .await
                    .unwrap_err();
                assert_eq!(err.code, ErrorCode::Cancelled);
            }
        }
    }

    #[tokio::test]
    async fn provider_adapters_normalize_401_429_interrupted_streams_and_midstream_cancel() {
        use crate::domain::AgentMode;
        use crate::providers::curated::deduplicate_models;
        use crate::providers::{ProviderRequest, ProviderStreamEvent};

        let sample_req = |model: &str| ProviderRequest {
            session_id: "s1".into(),
            turn_id: "t1".into(),
            model_id: model.into(),
            mode: AgentMode::Plan,
            prompt: "test".into(),
            system_prompt: None,
            messages: Vec::new(),
            tools: Vec::new(),
            max_output_tokens: None,
            temperature_tenths: None,
            timeout_ms: 5000,
        };

        // 1. OpenAI: 401, 429, interrupted SSE (missing [DONE]), mid-stream cancel
        let (oai_url, _) = spawn_mock_server(vec![
            MockHttpResponse::json(
                401,
                "{\"error\":{\"message\":\"Incorrect API key provided\"}}",
            ),
            MockHttpResponse::json(429, "{\"error\":{\"message\":\"Rate limit exceeded\"}}"),
            MockHttpResponse::sse_chunks(vec![(
                b"data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"partial\"}}]}\n\n"
                    .to_vec(),
                0,
            )]),
            MockHttpResponse::sse_chunks(vec![
                (
                    b"data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"first\"}}]}\n\n"
                        .to_vec(),
                    0,
                ),
                (
                    b"data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"second\"}}]}\n\n"
                        .to_vec(),
                    500,
                ),
            ]),
        ])
        .await;
        let http = ProviderHttpClient::new_for_test_http().unwrap();
        let oai = OpenAIProvider::with_base_url(http.clone(), oai_url);
        let oai_secret = SecretString::new("sk-oai-test");

        assert_eq!(
            oai.test_connection(Some(&oai_secret), CancellationToken::new())
                .await
                .unwrap()
                .state,
            ProviderConnectionState::AuthenticationFailed
        );
        assert_eq!(
            oai.test_connection(Some(&oai_secret), CancellationToken::new())
                .await
                .unwrap()
                .state,
            ProviderConnectionState::RateLimited
        );

        let mut rx_eof = oai
            .stream(
                sample_req("gpt-4.1"),
                Some(&oai_secret),
                CancellationToken::new(),
            )
            .await
            .unwrap();
        let mut saw_partial = false;
        let mut eof_err = None;
        while let Some(item) = rx_eof.recv().await {
            match item {
                Ok(ProviderStreamEvent::TextDelta { text }) if text == "partial" => {
                    saw_partial = true
                }
                Err(e) => eof_err = Some(e),
                _ => {}
            }
        }
        assert!(saw_partial);
        assert_eq!(eof_err.unwrap().code, ErrorCode::MalformedProviderResponse);

        let cancel_oai = CancellationToken::new();
        let mut rx_cancel = oai
            .stream(sample_req("gpt-4.1"), Some(&oai_secret), cancel_oai.clone())
            .await
            .unwrap();
        let _first = rx_cancel.recv().await.unwrap().unwrap();
        cancel_oai.cancel();
        let canceled = rx_cancel.recv().await.unwrap().unwrap_err();
        assert_eq!(canceled.code, ErrorCode::Cancelled);

        // 2. OpenRouter: 401 + 429 + interrupted stream
        let (or_url, _) = spawn_mock_server(vec![
            MockHttpResponse::json(
                401,
                "{\"error\":{\"message\":\"Invalid OpenRouter credentials\"}}",
            ),
            MockHttpResponse::json(429, "{\"error\":{\"message\":\"Too many requests\"}}"),
            MockHttpResponse::sse_chunks(vec![(
                b"data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"half\"}}]}\n\n"
                    .to_vec(),
                0,
            )]),
        ])
        .await;
        let or = OpenRouterProvider::with_base_url(http.clone(), or_url);
        let or_secret = SecretString::new("sk-or-test");
        assert_eq!(
            or.test_connection(Some(&or_secret), CancellationToken::new())
                .await
                .unwrap()
                .state,
            ProviderConnectionState::AuthenticationFailed
        );
        assert_eq!(
            or.test_connection(Some(&or_secret), CancellationToken::new())
                .await
                .unwrap()
                .state,
            ProviderConnectionState::RateLimited
        );
        let mut rx_or = or
            .stream(
                sample_req("anthropic/claude-sonnet-4"),
                Some(&or_secret),
                CancellationToken::new(),
            )
            .await
            .unwrap();
        let _ = rx_or.recv().await.unwrap().unwrap();
        assert_eq!(
            rx_or.recv().await.unwrap().unwrap_err().code,
            ErrorCode::MalformedProviderResponse
        );

        // 3. Gemini: 400 API_KEY_INVALID -> AuthenticationFailed, 429 -> RateLimited, truncated stream
        let (gem_url, _) = spawn_mock_server(vec![
            MockHttpResponse::json(400, "{\"error\":{\"status\":\"INVALID_ARGUMENT\",\"message\":\"API_KEY_INVALID: API key not valid\"}}"),
            MockHttpResponse::json(429, "{\"error\":{\"status\":\"RESOURCE_EXHAUSTED\",\"message\":\"Quota exceeded\"}}"),
            MockHttpResponse::sse_chunks(vec![(b"data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"trunc\"}]}}]}\n\n".to_vec(), 0)]),
        ])
        .await;
        let gem = GeminiProvider::with_base_url(http, gem_url);
        let gem_secret = SecretString::new("AIzaTestBad");
        assert_eq!(
            gem.test_connection(Some(&gem_secret), CancellationToken::new())
                .await
                .unwrap()
                .state,
            ProviderConnectionState::AuthenticationFailed
        );
        assert_eq!(
            gem.test_connection(Some(&gem_secret), CancellationToken::new())
                .await
                .unwrap()
                .state,
            ProviderConnectionState::RateLimited
        );
        let mut rx_gem = gem
            .stream(
                sample_req("gemini-2.5-pro"),
                Some(&gem_secret),
                CancellationToken::new(),
            )
            .await
            .unwrap();
        let _ = rx_gem.recv().await.unwrap().unwrap();
        assert_eq!(
            rx_gem.recv().await.unwrap().unwrap_err().code,
            ErrorCode::MalformedProviderResponse
        );

        // 4. Model deduplication helper preserves unique IDs cleanly
        let mut dup = curated_models_for_provider(ProviderId::Openai);
        dup.push(dup[0].clone());
        let deduped = deduplicate_models(dup);
        assert_eq!(
            deduped.len(),
            curated_models_for_provider(ProviderId::Openai).len()
        );
    }
}
