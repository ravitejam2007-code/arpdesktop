# ADR-004 — OS-Native Credential Storage for BYOK Keys

- **Status:** Accepted
- **Date:** 2026-12-29
- **Decision owner:** ARPCODE Project Owner

## Context
ARPCODE uses Bring Your Own Key (BYOK) credentials for Anthropic, OpenRouter, OpenAI, and Google Gemini. Storing plaintext API keys in SQLite, JSON configuration files, environment files, logs, or browser storage (`localStorage`/`IndexedDB`/React state) poses a high credential disclosure risk (`R-005`).

## Decision
Store all provider API keys exclusively in operating-system-native credential storage accessed only by the Rust backend:
- On Windows 10/11, use Windows Credential Manager integration behind a dedicated Rust credential-store abstraction (isolated per OS for future macOS Keychain and Linux Secret Service support).
- SQLite `provider_configs` stores only non-secret provider metadata and a keychain entry reference (never the raw key).
- The frontend submits a credential once over a narrow IPC command (`provider_save_credential`) and receives only configured status, masked preview/status if needed, and reference metadata—never the saved raw secret.
- Redact `Authorization`, `x-api-key`, Bearer tokens, and provider secret headers from all logs, error envelopes, and diagnostic exports; never inject provider keys into child-process environments.

## Alternatives considered
- **Encrypted SQLite column using an app-embedded key** — provides weak protection if the key or passphrase derivation is local to the binary/config.
- **`.env` or plaintext JSON config file** — easily leaked through backups, screenshots, diagnostics, or workspace reads.

## Consequences

### Positive
- Secrets rely on OS user-session protection rather than custom key-encryption files.
- Secret absence from SQLite, React state, logs, and diagnostic archives can be automatically tested using canary test keys.

### Trade-offs
- OS keychain backends behave differently across Windows, macOS, and Linux (`R-015`), requiring platform-specific integration testing.
- Running headless tests requires an injected in-memory mock credential store behind the same Rust trait.

### Security and privacy
- Eliminates plaintext keys at rest in app data and prevents WebView XSS or IPC listeners from retrieving saved credentials.

### Migration and compatibility
- Credential deletion removes both the OS credential entry and the SQLite reference cleanly.

## Verification
- Unit and integration tests verify save/test/replace/delete flows via a test store and Windows Credential Manager smoke checks.
- Automated secret-scanning tests assert canary keys are absent from SQLite dumps, logs, IPC responses, and diagnostic archives.

## Revisit conditions
- Platform-specific Windows Credential Manager payload size/compatibility issues or future support for OAuth token refresh flows.
