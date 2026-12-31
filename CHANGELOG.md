# Changelog

All notable changes to ARPCODE Desktop are documented in this file.

## [0.2.0] — 2026-12-31

### Added
- **BYOK Free Model Discovery:** Added dynamic free-tier model discovery across configured providers (including OpenRouter) and updated `ModelSelector` / provider state.
- **Dark Theme & Floating Sidebar:** Updated global design tokens for dark theme styling, floating sidebar layout, and direct search shortcut.

### Fixed
- **UI Controls & Slash Commands:** Refined header controls, settings gear icon, and single-slash command handling across `HomeScreen` and `ConversationScreen`.

## [0.1.0] — 2026-12-30 (Internal Release Candidate)

### Added
- **Stage 3 Foundation & Home:** Tauri 2 + React + TypeScript strict + Vite + Rust + SQLite (`0001_initial.sql`), project picker, Git status/branch bar, and shared `PromptComposer`.
- **Slice 3 BYOK Provider Management:** `WindowsCredentialStore` (`keyring` + `SecretString` zeroize), `ProviderManager`, `Anthropic`, `OpenRouter`, `OpenAI`, and `Gemini` adapters, `SseFrameParser`, and `0002_provider_catalogue_metadata.sql`.
- **Slice 4 Conversations & Streaming Runtime:** `SessionService`, `TurnManager`, monotonic `sessionReducer`, Markdown + syntax-highlighted `CodeBlock`, `SessionHistory`, and interrupted-turn recovery.
- **Slice 5 Workspace Context & File Intelligence:** `WorkspacePathPolicy` (component-aware containment, NTFS junction/ADS/reserved-name rejection), `SensitiveFilePolicy`, `ContextEngine`, `@` `ContextPicker`, `ContextChipsBar`, and `ContextPreviewDialog`.
- **Slice 6 Command Palette & Slash Commands:** `Ctrl+K` `CommandPalette`, `/plan`, `/build`, `/model`, `/diff`, `/compact`, and `session_compact` persistence.
- **Slice 7 Agent Runtime & Patch Management:** `ToolRegistry` (9 tools), Plan/Build backend policy, `PatchEngine` with preimage/postimage SHA-256 verification, `PatchReviewCard`, `PatchHistoryDialog`, and `0003_patch_file_contents.sql`.
- **Slice 8 Controlled Command Execution:** Shell-free `CommandValidator` allowlist, `ProcessEnvironmentPolicy`, Windows `JobObjectGuard` process-tree termination, `CommandExecutionCard`, `CommandHistoryDialog`, and `0004_command_execution_metadata.sql`.
- **Stage 5–6 Hardening & Windows Packaging:** Release-mode stripping/LTO, `FakeProvider` & dev-diagnostics gating in release builds, `ARPCODE_0.1.0_x64-setup.exe` NSIS per-user installer, and audit/user documentation.
