use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use zeroize::Zeroizing;

use crate::domain::ProviderId;
use crate::errors::{AppError, ErrorCode};
use crate::security::redact_sensitive;

pub const CREDENTIAL_SERVICE_NAME: &str = "ARPCODE";

/// Non-printable secret wrapper whose backing memory is zeroized on drop via `zeroize::Zeroizing`.
/// Never implements `Serialize` or `Display` and always renders `[REDACTED]` in `Debug`.
#[derive(Clone)]
pub struct SecretString(Zeroizing<String>);

impl SecretString {
    pub fn new(raw: impl Into<String>) -> Self {
        Self(Zeroizing::new(raw.into()))
    }

    pub fn expose_secret(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretString([REDACTED])")
    }
}

/// Stable Windows Credential Manager account key (`provider:<provider_id>`).
pub fn credential_account_key(provider_id: ProviderId) -> Result<String, AppError> {
    if provider_id == ProviderId::Fake {
        return Err(AppError::invalid_input(
            "FakeProvider is an offline test fixture and does not store API credentials",
        ));
    }
    Ok(format!("provider:{}", provider_id.as_str()))
}

/// Non-secret metadata reference persisted in SQLite `provider_configs.keychain_ref`.
pub fn credential_ref_label(provider_id: ProviderId) -> Result<String, AppError> {
    let account = credential_account_key(provider_id)?;
    Ok(format!("wincred:{CREDENTIAL_SERVICE_NAME}/{account}"))
}

/// Abstract credential store separating OS credential vault access from `ProviderManager`
/// (`ADR-004`). Enables isolated in-memory testing alongside Windows Credential Manager integration.
pub trait CredentialStore: Send + Sync {
    fn store_name(&self) -> &'static str;
    fn save(&self, account: &str, secret: &SecretString) -> Result<(), AppError>;
    fn load(&self, account: &str) -> Result<Option<SecretString>, AppError>;
    fn delete(&self, account: &str) -> Result<(), AppError>;
    fn exists(&self, account: &str) -> Result<bool, AppError>;
}

/// Operating-system-native credential store backed by `keyring` (`windows-native` Windows
/// Credential Manager `CredWriteW` / `CredReadW` / `CredDeleteW`).
#[derive(Clone)]
pub struct WindowsCredentialStore {
    service_name: String,
}

impl Default for WindowsCredentialStore {
    fn default() -> Self {
        Self {
            service_name: CREDENTIAL_SERVICE_NAME.to_string(),
        }
    }
}

impl WindowsCredentialStore {
    pub fn new(service_name: impl Into<String>) -> Self {
        Self {
            service_name: service_name.into(),
        }
    }

    fn entry(&self, account: &str) -> Result<keyring::Entry, AppError> {
        keyring::Entry::new(&self.service_name, account).map_err(|e| {
            AppError::new(
                ErrorCode::StorageError,
                format!(
                    "Failed to open OS credential entry for '{}': {}",
                    account,
                    redact_sensitive(&e.to_string())
                ),
                false,
            )
        })
    }
}

impl CredentialStore for WindowsCredentialStore {
    fn store_name(&self) -> &'static str {
        "Windows Credential Manager"
    }

    fn save(&self, account: &str, secret: &SecretString) -> Result<(), AppError> {
        let entry = self.entry(account)?;
        entry.set_password(secret.expose_secret()).map_err(|e| {
            AppError::new(
                ErrorCode::StorageError,
                format!(
                    "Failed to save credential to OS store: {}",
                    redact_sensitive(&e.to_string())
                ),
                false,
            )
        })
    }

    fn load(&self, account: &str) -> Result<Option<SecretString>, AppError> {
        let entry = self.entry(account)?;
        match entry.get_password() {
            Ok(pw) => Ok(Some(SecretString::new(pw))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AppError::new(
                ErrorCode::StorageError,
                format!(
                    "Failed to retrieve credential from OS store: {}",
                    redact_sensitive(&e.to_string())
                ),
                false,
            )),
        }
    }

    fn delete(&self, account: &str) -> Result<(), AppError> {
        let entry = self.entry(account)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::new(
                ErrorCode::StorageError,
                format!(
                    "Failed to delete credential from OS store: {}",
                    redact_sensitive(&e.to_string())
                ),
                false,
            )),
        }
    }

    fn exists(&self, account: &str) -> Result<bool, AppError> {
        Ok(self.load(account)?.is_some())
    }
}

/// Deterministic thread-safe in-memory credential store for automated unit and IPC contract tests.
#[derive(Clone, Default)]
pub struct InMemoryCredentialStore {
    entries: Arc<Mutex<HashMap<String, Zeroizing<String>>>>,
    fail_delete: Arc<Mutex<bool>>,
    fail_save: Arc<Mutex<bool>>,
}

impl InMemoryCredentialStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_fail_delete(&self, should_fail: bool) {
        if let Ok(mut guard) = self.fail_delete.lock() {
            *guard = should_fail;
        }
    }

    pub fn set_fail_save(&self, should_fail: bool) {
        if let Ok(mut guard) = self.fail_save.lock() {
            *guard = should_fail;
        }
    }
}

impl CredentialStore for InMemoryCredentialStore {
    fn store_name(&self) -> &'static str {
        "InMemory Test CredentialStore"
    }

    fn save(&self, account: &str, secret: &SecretString) -> Result<(), AppError> {
        if self.fail_save.lock().map(|g| *g).unwrap_or(false) {
            return Err(AppError::storage("Simulated credential store save failure"));
        }
        let mut map = self
            .entries
            .lock()
            .map_err(|_| AppError::storage("In-memory credential store mutex poisoned"))?;
        map.insert(
            account.to_string(),
            Zeroizing::new(secret.expose_secret().to_string()),
        );
        Ok(())
    }

    fn load(&self, account: &str) -> Result<Option<SecretString>, AppError> {
        let map = self
            .entries
            .lock()
            .map_err(|_| AppError::storage("In-memory credential store mutex poisoned"))?;
        Ok(map
            .get(account)
            .map(|v| SecretString::new(v.as_str().to_string())))
    }

    fn delete(&self, account: &str) -> Result<(), AppError> {
        if self.fail_delete.lock().map(|g| *g).unwrap_or(false) {
            return Err(AppError::storage(
                "Simulated credential store delete failure",
            ));
        }
        let mut map = self
            .entries
            .lock()
            .map_err(|_| AppError::storage("In-memory credential store mutex poisoned"))?;
        map.remove(account);
        Ok(())
    }

    fn exists(&self, account: &str) -> Result<bool, AppError> {
        let map = self
            .entries
            .lock()
            .map_err(|_| AppError::storage("In-memory credential store mutex poisoned"))?;
        Ok(map.contains_key(account))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn secret_string_redacts_debug_formatting() {
        let secret = SecretString::new("sk-ant-super-secret-value");
        let debug_str = format!("{secret:?}");
        assert!(!debug_str.contains("super-secret"));
        assert_eq!(debug_str, "SecretString([REDACTED])");
    }

    #[test]
    fn account_and_ref_labels_follow_architecture_namespace() {
        assert_eq!(
            credential_account_key(ProviderId::Anthropic).unwrap(),
            "provider:anthropic"
        );
        assert_eq!(
            credential_ref_label(ProviderId::Openrouter).unwrap(),
            "wincred:ARPCODE/provider:openrouter"
        );
        assert!(credential_account_key(ProviderId::Fake).is_err());
    }

    #[test]
    fn in_memory_store_lifecycle_works_and_handles_missing_delete() {
        let store = InMemoryCredentialStore::new();
        let account = "provider:anthropic";
        assert!(!store.exists(account).unwrap());
        assert!(store.load(account).unwrap().is_none());

        store
            .save(account, &SecretString::new("sk-ant-test-1"))
            .unwrap();
        assert!(store.exists(account).unwrap());
        assert_eq!(
            store.load(account).unwrap().unwrap().expose_secret(),
            "sk-ant-test-1"
        );

        // Replace
        store
            .save(account, &SecretString::new("sk-ant-test-2"))
            .unwrap();
        assert_eq!(
            store.load(account).unwrap().unwrap().expose_secret(),
            "sk-ant-test-2"
        );

        // Delete & idempotent re-delete
        store.delete(account).unwrap();
        assert!(!store.exists(account).unwrap());
        store.delete(account).unwrap();
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Writes disposable credential to real Windows Credential Manager; run explicitly on host"]
    fn windows_credential_manager_disposable_roundtrip() {
        let unique_service = format!("ARPCODE_TEST_{}", Uuid::new_v4());
        let account = "provider:test_disposable";
        let store = WindowsCredentialStore::new(&unique_service);

        store.delete(account).unwrap();
        assert!(store.load(account).unwrap().is_none());

        store
            .save(account, &SecretString::new("arp-test-secret-roundtrip"))
            .unwrap();

        // Read back through a fresh store instance using the same service & account
        let reopened = WindowsCredentialStore::new(&unique_service);
        let loaded = reopened.load(account).unwrap().expect("saved Windows cred");
        assert_eq!(loaded.expose_secret(), "arp-test-secret-roundtrip");

        // Replace cleanly
        reopened
            .save(account, &SecretString::new("arp-test-secret-updated"))
            .unwrap();
        let reloaded = WindowsCredentialStore::new(&unique_service)
            .load(account)
            .unwrap()
            .expect("updated Windows cred");
        assert_eq!(reloaded.expose_secret(), "arp-test-secret-updated");

        // Clean up disposable credential thoroughly
        reopened.delete(account).unwrap();
        assert!(
            WindowsCredentialStore::new(&unique_service)
                .load(account)
                .unwrap()
                .is_none(),
            "disposable Windows credential must be completely removed"
        );
    }
}
