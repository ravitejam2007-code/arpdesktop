# 14 — Implementation Backlog and Acceptance Gates

Use these IDs to create issues/tasks in the actual project. Split tasks into small reviewed changes.

## Phase 0 — Repository audit (AUDIT)

- [x] AUDIT-001 Record `git status`, branch, remotes and uncommitted changes. *(Resolved 2026-12-29: Git initialized on `main`, remote `origin` set to `https://github.com/ravitejam2007-code/arpdesktop.git`, `.gitignore` added; working tree uncommitted pending explicit user commit authorization.)*
- [x] AUDIT-002 Record top-level tree and Cargo/npm workspace arrangement. *(Resolved 2026-12-28/29: verified documentation-only greenfield root with `README.md`, `manifest.json`, `.gitignore`, and `docs/`.)*
- [x] AUDIT-003 Run current format/lint/build/test commands; save baseline. *(Resolved 2026-12-28/29: greenfield baseline has no existing `Cargo.toml`/`package.json` tests; verified Windows 10/11 toolchain — `rustc`/`cargo 1.100.0`, `node v24.24.0`, `npm 11.21.3`, `git 2.56.1`, WebView2 `159.0.4402.78`, VS 2022 MSVC `14.44.35207` `cl.exe`/`link.exe`, Windows SDK `10.0.26100.0`.)*
- [x] AUDIT-004 Map TUI entry point, agent/session/provider/tool/storage/config modules. *(Resolved 2026-12-29 as N/A — Greenfield: standalone desktop implementation with no automatic legacy TUI/CLI import; see [PHASE_0_REPOSITORY_AUDIT.md](audits/PHASE_0_REPOSITORY_AUDIT.md).)*
- [x] AUDIT-005 Classify existing code as reuse, extract, wrap, defer or replace. *(Resolved 2026-12-29 as N/A — Greenfield: no legacy code imported or extracted; `BE-0` legacy extraction retired.)*
- [x] AUDIT-006 Confirm target operating systems and whether TUI remains. *(Resolved 2026-12-29: Windows 10/11 initial desktop OS, macOS/Linux future; desktop-only v1 without TUI.)*
- [x] AUDIT-007 Approve desktop shell/stack ADR before scaffolding. *(Resolved 2026-12-29: `ADR-001` through `ADR-008` accepted under `docs/adr/` and [16-architecture-decisions.md](16-architecture-decisions.md).)*

**Gate A:** existing state is understood and protected; no speculative repo restructuring. *(Verified 2026-12-29 in [PHASE_0_REPOSITORY_AUDIT.md](audits/PHASE_0_REPOSITORY_AUDIT.md); awaiting final Gate A user approval and optional commit authorization before Stage 1 `SPEC-*`.)*

## Phase 1 — Product and design (SPEC)

- [x] SPEC-001 Approve P0 requirements. *(Reconciled 2026-12-29 in [01-product-requirements.md](01-product-requirements.md): `36 FRs` (`34 P0`, `2 P1`), including `/compact` promoted to `P0` (`FR-018`) and `FR-034`–`FR-036`, plus `12 NFRs` and [REQUIREMENT_TRACEABILITY_MATRIX.md](audits/REQUIREMENT_TRACEABILITY_MATRIX.md).)*
- [x] SPEC-002 Confirm patch approval and process execution policy. *(Resolved 2026-12-29 in `ADR-006`, [01-product-requirements.md](01-product-requirements.md) § 6, and [08-workspace-tools-git.md](08-workspace-tools-git.md): explicit approval bound to `action_hash` required in v1 for every patch apply, tracked patch revert, and command execution.)*
- [x] SPEC-003 Confirm provider implementation order/model catalogue approach. *(Resolved 2026-12-29 in `ADR-003` and [07-ai-provider-agent-runtime.md](07-ai-provider-agent-runtime.md): `FakeProvider` -> `AnthropicProvider` -> `OpenRouterProvider`, `OpenAIProvider`, `GeminiProvider`, with hybrid curated + cached live discovery catalogue.)*
- [x] SPEC-004 Recreate Home screen. *(Finalized in [02-ux-ui-specification.md](02-ux-ui-specification.md) § 3 for light-mode Screen A layout, composer, selectors, project/Git states, and settings entry.)*
- [x] SPEC-005 Recreate Session screen including tool/patch states. *(Finalized in [02-ux-ui-specification.md](02-ux-ui-specification.md) § 4 including bounded/virtualized messages, auto-scroll/Return-to-latest, tool/command output cards, patch review/revert, and `/compact` inspection.)*
- [x] SPEC-006 Recreate slash/context palette and keyboard map. *(Finalized in [02-ux-ui-specification.md](02-ux-ui-specification.md) § 5 covering all 5 P0 commands, `@` references, `Ctrl+K`, focus restore, and Windows WebView2 shortcut collision check requirement.)*
- [x] SPEC-007 Define empty, loading, error, approval, compact and narrow states. *(Finalized in [01-product-requirements.md](01-product-requirements.md) § 4 and [02-ux-ui-specification.md](02-ux-ui-specification.md) § 6.)*
- [x] SPEC-008 Calibrate design tokens from screenshots. *(Conditional Gate B exception initially kept `SPEC-008` open for Stage 2; on 2026-12-29 the 3 original screenshots were supplied into `docs/references/01-home-screen.png`, `02-conversation-screen.png`, `03-command-palette.png`, exact hex colors/dimensions/radii were measured and calibrated in [02-ux-ui-specification.md](02-ux-ui-specification.md) § 7, and final implemented-app pixel comparison remains tracked under `REL-003`.)*
- [x] SPEC-009 Complete threat model and IPC contract. *(Finalized in [09-data-storage.md](09-data-storage.md) (`13` SQLite tables + `0001_initial.sql` DDL), [10-security-privacy.md](10-security-privacy.md) (Tauri capabilities + CSP), and [11-ipc-contracts.md](11-ipc-contracts.md) (`29` commands, `22` events, Rust/TS wire contracts).)*

**Gate B:** UX, permission policy and contracts reviewed. *(Gate B conditional exception initially allowed nonblocked Stage 2 design while `SPEC-008` lacked reference PNGs; after saving and measuring the 3 reference PNGs in `docs/references/`, `SPEC-008` token calibration and all Stage 2 design deliverables are complete as of 2026-12-29. Stopped for explicit user approval prior to Stage 3 `FOUND-*` scaffolding.)*

## Phase 2 — Desktop foundation (FOUND)

- [x] FOUND-001 Add Tauri desktop shell without breaking current app. *(Completed 2026-12-29: Tauri `2.13.1` shell initialized in `apps/desktop/src-tauri/` with standalone greenfield `arpcode-desktop.exe` verified in `tauri dev` and `tauri build --debug --no-bundle`.)*
- [x] FOUND-002 Add React/TypeScript/Vite frontend. *(Completed 2026-12-29: React `19.3.1`, TypeScript `5.9.3` strict mode, Vite `7.3.8`, calibrated `tokens.css`/`global.css`, UI primitives, `ErrorBoundary`, and Foundation Shell verified in `apps/desktop/src/`.)*
- [x] FOUND-003 Add production capability/CSP baseline. *(Completed 2026-12-29: `capabilities/default.json` grants only narrow core window/event permissions with zero `fs:*`/`shell:*`; CSP in `tauri.conf.json` restricts to `'self'` and `ipc: http://ipc.localhost` per official Tauri v2 docs and passed standalone production-CSP smoke test.)*
- [x] FOUND-004 Add typed IPC wrappers. *(Completed 2026-12-29: `src/types/ipc.ts` & `src/ipc/client.ts` wrap `foundation_health_check` and `foundation_trigger_roundtrip_event` cleanly without registering unfinished slice commands; contract fixture parity verified in Rust & Vitest.)*
- [x] FOUND-005 Add typed event envelope and subscription cleanup. *(Completed 2026-12-29: `events/mod.rs` `EventEnvelope<T>` with monotonic sequence + `subscribeFoundationEvents` listener deduplication & `unlisten` cleanup verified.)*
- [x] FOUND-006 Add Rust errors and frontend mapping. *(Completed 2026-12-29: `errors/mod.rs` implements all `18` `ErrorCode`s -> redacted `ErrorEnvelope`; `normalizeIpcError` & live UI validation rejection verified.)*
- [x] FOUND-007 Add structured redacted logging. *(Completed 2026-12-29: `security/mod.rs` configures structured `tracing_subscriber` JSON logging & secret-redaction helpers verified by unit tests and live Tauri logs.)*
- [x] FOUND-008 Add SQLite migration runner/app data directory. *(Completed 2026-12-29: `storage/mod.rs` & `0001_initial.sql` create all `13` tables + `8` indexes with WAL, `PRAGMA foreign_keys = ON`, `busy_timeout = 5000`, SHA-256 checksums, orphan recovery, and real `%APPDATA%\com.arpcode.desktop\arpcode.db` verification.)*
- [x] FOUND-009 Add CI format/lint/type-check/test/build gates. *(Completed 2026-12-29: `.github/workflows/ci.yml`, `fixtures/fixture-project/`, `fixtures/contracts/*.json`, Prettier, ESLint, `tsc --noEmit`, Vitest, `cargo fmt`, `cargo clippy -- -D warnings`, and `cargo test` verified green.)*

**Gate C:** clean checkout launches desktop shell and typed Rust round-trip; CI green. *(Verified and committed locally at `17dca5e` on 2026-12-29.)*

## Phase 3 — Home and project (HOME)

- [x] HOME-001 Build light-theme tokens and surface primitives. *(Completed 2026-12-29: calibrated `#F2F2F7`/`#FFFFFF`/`#E9E9EF`/`#ECECF1`/`#1C1C1E` tokens in `tokens.css`, `Icons.tsx`, reduced-motion/focus-visible accessibility rules in `global.css`, and responsive layout verified cleanly.)*
- [x] HOME-002 Build centered Home composer. *(Completed 2026-12-29: `HomeScreen`, `BrandWordmark`, reusable `PromptComposer` `580px` variant, `ComposerTextarea` auto-height & Enter/Shift+Enter/IME guard, `ContextChipsBar`, provisional `ProviderSelector`/`ModelSelector`, and `SendStopButton`.)*
- [x] HOME-003 Build Build/Plan selector. *(Completed 2026-12-29: `ModeSegmentedControl` with ARIA `radiogroup`/`radio` semantics, arrow-key switching without form submit, and verified live UIA toggle.)*
- [x] HOME-004 Build native folder picker. *(Completed 2026-12-29: `@tauri-apps/plugin-dialog` `2.9.0` + `tauri-plugin-dialog` `2.9.0` under narrow `dialog:allow-open` capability with verified Windows `#32770` Cancel preservation and directory selection.)*
- [x] HOME-005 Add Rust ProjectService/canonical root. *(Completed 2026-12-29: `ProjectService` in `workspace/mod.rs` with `dunce` `1.0.5`, readable-dir validation, `projects` upsert deduplication, `settings.active_project_id` restart persistence, recent project ordering, moved/deleted recovery, and registered `project_*` IPC commands.)*
- [x] HOME-006 Add read-only Git branch/status service. *(Completed 2026-12-29: `GitService` in `git/mod.rs` with env-cleared `--no-optional-locks` shell-free `git --porcelain=v1 -z`, detached HEAD, clean/staged/unstaged/untracked/conflicted counts, non-Git, and missing-Git handling.)*
- [x] HOME-007 Wire project metadata and error/empty states. *(Completed 2026-12-29: `WorkspaceMetadataBar`, `ProjectSelector` popover, `GitBranchIndicator`, `GitStatusIndicator`, `useWorkspaceState` stale-response sequence protection, and honest provisional/error/empty states.)*

**Gate D:** fixture repository opens and shows truthful path/Git state. *(Verified 2026-12-29: `11/11` Vitest, `17/17` sandboxed Rust tests + `1/1` host NTFS junction test, standalone embedded build, live `tauri dev` + `.exe` picker/Git/persistence/resize suite, and [SLICE_2_HOME_SCREEN.png](audits/SLICE_2_HOME_SCREEN.png); awaiting Gate D commit & Slice 3 approval.)*

## Phase 4 — Providers and secrets (PROV)

- [x] PROV-001 Implement fake provider (`FakeProvider`) and shared contract suite. *(Completed 2026-12-29: offline `FakeProvider` supporting normal, streaming, tool-call, usage, error, timeout, and cancellation scenarios cleanly separated under `FakeProvider (Offline Test)`.)*
- [x] PROV-002 Implement OS credential storage abstraction (Windows Credential Manager). *(Completed 2026-12-29: `CredentialStore` trait + `SecretString` wrapping `zeroize::Zeroizing<String>` + `WindowsCredentialStore` via `keyring` `3.6.3` `windows-native`, verified with real Windows Credential Manager `CredWriteW`/`CredReadW`/`CredDeleteW` roundtrip and zero DB/WAL/UI secret leak.)*
- [x] PROV-003 Add credential save/test/delete commands. *(Completed 2026-12-29: `provider_list`, `provider_save_credential`, `provider_delete_credential`, `provider_test_connection`, `provider_list_models`, `settings_get`, `settings_update` registered and aligned with golden JSON fixtures in `contracts.test.ts`.)*
- [x] PROV-004 Build provider settings UI. *(Completed 2026-12-29: `ProviderSettingsDialog`, live `ProviderSelector`, searchable capability `ModelSelector`, focus trap/restore, Show/Hide transient input, `Confirm remove`, `useProviderState` race guards, obsolete `provisionalModels.ts` removed, Vitest & live UIA verified.)*
- [ ] PROV-005 Implement `AnthropicProvider` (first real provider). *(Implementation & deterministic local mock-HTTP/SSE/tool-call/error/cancel tests completed 2026-12-29; live cloud `api.anthropic.com` smoke test pending user-supplied API key & explicit authorization.)*
- [x] PROV-006 Add hybrid model catalogue/capabilities contract (`model_cache`). *(Completed 2026-12-29: migration `0002_provider_catalogue_metadata.sql`, curated baseline metadata, live merge/dedup/deprecation flags, and offline SQLite cache restart persistence.)*
- [ ] PROV-007 Add `OpenRouterProvider`, `OpenAIProvider` and `GeminiProvider` adapters. *(All three adapters implemented & deterministic local mock-HTTP/SSE/error/credit/safety/deprecation/cancel tests passed 2026-12-29; live cloud API smoke tests pending user-supplied API keys & explicit authorization.)*
- [x] PROV-008 Add provider error/retry/cancel tests. *(Completed 2026-12-29: fragmented UTF-8/SSE frames, partial JSON tool accumulation, 401/402/403/429/5xx normalization, Gemini safety blocks, timeouts, cancellation, and log/error secret redaction verified.)*

**Gate E (Partially Completed — 2026-12-29):** `FakeProvider`, OS Windows Credential Manager lifecycle (`Save`/`Update`/Restart/`Confirm remove`), `ProviderSettingsDialog`, live `ProviderSelector`/`ModelSelector`, hybrid SQLite `model_cache`, and deterministic mock-HTTP adapter suites for `AnthropicProvider`, `OpenRouterProvider`, `OpenAIProvider`, and `GeminiProvider` pass cleanly with zero raw credential leaks. **Live external cloud provider API smoke verification remains pending explicit user authorization and user-supplied API keys.**

## Phase 5 — Session and streaming (SESS)

- [x] SESS-001 Implement project/session/message/turn/summary storage. *(Completed 2026-12-29: `SessionService` in `apps/desktop/src-tauri/src/sessions/mod.rs` using `0001_initial.sql` `sessions`, `turns`, `messages`, `session_summaries` with atomic `BEGIN IMMEDIATE` transactions, `derive_session_title`, and zero-secret persistence.)*
- [x] SESS-002 Implement session create/list/load/rename/delete. *(Completed 2026-12-29: `session_create`, `session_list`, `session_get`, `session_rename`, `session_delete`, `session_set_mode`, `session_set_model` registered and verified with `SessionHistory` drawer + confirmed delete leaving project files untouched.)*
- [x] SESS-003 Build conversation header and bounded/auto-scroll message list. *(Completed 2026-12-29: `ConversationHeader`, `ConversationTimeline` with `Return to latest` auto-scroll pause/resume, `UserMessage`, `AssistantMessage`, secure `MarkdownRenderer` with `react-markdown`/`remark-gfm`/`rehype-highlight`/`lowlight`, and `CodeBlock` with exact raw copy.)*
- [x] SESS-004 Implement provider streaming parser. *(Completed 2026-12-29: `TurnManager` in `apps/desktop/src-tauri/src/runtime/mod.rs` connected to `ProviderManager::resolve_for_turn` consuming normalized `ProviderStreamEvent` streams across `FakeProvider` and all 4 cloud adapters.)*
- [x] SESS-005 Emit ordered assistant delta events. *(Completed 2026-12-29: `arpcode://session-event` emitting `EventEnvelope` with monotonic per-turn `sequence` for `session.status_changed`, `turn.started`, `assistant.delta`, `assistant.completed`, `usage.updated`, `turn.completed`, `turn.cancelled`, `turn.interrupted`, `turn.failed`.)*
- [x] SESS-006 Implement React event reducer aligned to `22` IPC events. *(Completed 2026-12-29: `sessionReducer.ts` + `useSessionState.ts` implementing Slice 4 event subset with session isolation, `event_id` deduplication, early pre-IPC event buffering, terminal turn immunity, and `session_get` snapshot refresh on sequence gaps.)*
- [x] SESS-007 Build persistent composer. *(Completed 2026-12-29: shared `PromptComposer` reused across Home and Conversation with `SendStopButton`, `ModeSegmentedControl`, collision-aware `ProviderSelector`/`ModelSelector`, and `WorkspaceMetadataBar`.)*
- [x] SESS-008 Implement cancel/stop/interrupted state. *(Completed 2026-12-29: `session_cancel_turn`, `CancellationToken` stream abort, partial content preservation, `TurnStatus::Cancelled` / `Interrupted` persistence, and `Esc` / Stop button UX.)*
- [x] SESS-009 Implement session restoration after restart. *(Completed 2026-12-29: `StorageService::recover_orphaned_turns` + `SessionService` reload verified in unit tests and live desktop restart E2E via `arpcode-desktop.exe`.)*

**Gate F:** open project → select provider → send → stream → restart → reopen/rename/delete session works. *(Verified 2026-12-29 offline via `FakeProvider`, unit/integration suites, and live `arpcode-desktop.exe` CDP/UIA E2E; `PROV-005`/`PROV-007` live cloud API smoke tests remain open under Gate E.)*

## Phase 6 — Context and command palette (CTX)

- [x] CTX-001 Implement bounded file list/read/search. *(Completed 2026-12-29: `DirectoryExplorer`, `FileReader`, `FileClassifier`, `FileSearchService`, `ContentSearchService`, and `IgnorePolicy` in `apps/desktop/src-tauri/src/context/` with `256 KiB` file cap, `16 MiB` search scan cap, `200` match cap, `4s` timeout, and `CancellationToken`.)*
- [x] CTX-002 Add path/symlink/junction controls and security tests. *(Completed 2026-12-29: `WorkspacePathPolicy` component-aware containment, traversal/UNC/drive/ADS/reserved-name rejection, `SensitiveFilePolicy` taking precedence over `.gitignore` negations; sandboxed Windows `mklink /J` `#[ignore]` test requires host privilege.)*
- [x] CTX-003 Build `@` context palette. *(Completed 2026-12-29: `ContextPicker`, `ContextChipsBar`, `ContextPreviewDialog`, `useContextState`, `ContextEngine`, `ContextBudgetManager`, and `TurnManager` untrusted `<workspace_context>` integration verified in Vitest, Rust, and desktop CDP E2E.)*
- [x] CTX-004 Build slash command palette. *(Completed 2026-12-29: `CommandPalette` (`Ctrl+K`) with `Slash Commands (/)` & `Project Context (@)` tabs, deterministic ranking in `commandRegistry.ts`, availability disabled reasons, focus restoration, and `SlashCommandPopover` `/` suggestions in `PromptComposer`.)*
- [x] CTX-005 Implement `/plan`, `/build`, `/model`, `/diff`, `/compact` (all P0). *(Completed 2026-12-29: `/plan`/`/build` via `session_set_mode`, `/model` opening live `ModelSelector`, `/diff` via bounded read-only `diff_get` + `GitDiffDialog` excluding sensitive files, and `/compact` via `session_compact` + `CompactionDialog`.)*
- [x] CTX-006 Add shortcuts/WebView2 collision/focus/IME tests. *(Completed 2026-12-29: Vitest `CommandPalette.test.tsx`, `HomeScreen.test.tsx`, and live desktop CDP E2E across `Ctrl+K`, `Ctrl+M`, `Ctrl+L`, `Enter`, `Escape`, and `960x600` compact viewport.)*
- [x] CTX-007 Implement P0 `/compact` non-destructive summary without deleting transcript. *(Completed 2026-12-29: `TurnManager::compact_session` + `SessionService::save_compaction_summary` (`session_summaries` table) + `session.compacted` event + `TurnManager` summary context reconstruction + `FakeProvider` fixture; original `messages`/`turns` preserved.)*

**Gate G (Conditionally Verified — 2026-12-29):** context and commands work offline and in desktop CDP E2E without workspace boundary bypass. *(Host-privileged `cargo test --offline -- --ignored` NTFS junction / Credential Manager tests and live cloud `/compact` verification remain pending host execution / user API keys.)*

## Phase 7 — Build tools and review (BUILD)

- [x] BUILD-001 Define tool registry (`9` tools) and schema validation. *(Completed 2026-12-30: `ToolRegistry` & `ToolDispatcher` in `apps/desktop/src-tauri/src/tools/mod.rs` registering all 9 approved tools, enforcing `MAX_AGENT_ITERATIONS = 12`, `MAX_TOOL_CALLS_PER_TURN = 25`, `MAX_TOOL_OUTPUT_BYTES = 64 KiB`, with `run_command` disabled until Slice 8.)*
- [x] BUILD-002 Implement backend Plan/Build policy state machine + atomic mode switch. *(Completed 2026-12-30: `ToolPermissionPolicy::authorize` enforces read-only Plan mode; `SessionService::set_mode` locks mode changes during active or `waiting_approval` turns.)*
- [x] BUILD-003 Implement tool activity events/cards. *(Completed 2026-12-30: `tool.requested`, `tool.started`, `tool.completed`, `tool.failed` events, `tool_runs` persistence, `tool_runs_list` IPC, and `ToolActivityCard`.)*
- [x] BUILD-004 Implement structured patch proposal (`propose_patch`). *(Completed 2026-12-30: `PatchEngine::propose_patch` with `WorkspacePathPolicy::validate_mutation_target`, ancestor reparse-point checks, `SensitiveFilePolicy` content checks, `0003_patch_file_contents.sql`.)*
- [x] BUILD-005 Build diff viewer and review UI. *(Completed 2026-12-30: `PatchReviewCard` and lazy-loaded `PatchHistoryDialog` with accessible `+`/`-` sigils, line-level LCS diffs, and Plan-mode read-only guard.)*
- [x] BUILD-006 Implement hash-bound approval request/resolution (`approvals`). *(Completed 2026-12-30: `compute_action_hash`, 30-min expiry, replay prevention, `approval_resolve` IPC, `approval.required`/`approval.resolved` events.)*
- [x] BUILD-007 Implement stale-patch detection and safe `apply_patch`. *(Completed 2026-12-30: preimage hash re-check, atomic temp-file write + rename, mid-patch rollback best-effort, postimage verification, `patch.stale` emission.)*
- [x] BUILD-008 Implement reject, tracked `revert_patch`, and audit trail. *(Completed 2026-12-30: `patch_reject`, `patch_revert` two-step approval + postimage verification, `patch_list` history.)*
- [x] BUILD-009 Implement read-only `git_status` / `git_diff` summary after changes. *(Completed 2026-12-30: read-only `git_status` & `git_diff` tools in `ToolDispatcher` + `diff_get` without automatic Git mutations.)*
- [x] BUILD-010 Implement bounded shell-free `run_command` with approval. *(Completed 2026-12-30: `ProcessManager`, `CommandValidator`, `ProcessEnvironmentPolicy`, `JobObjectGuard` in `apps/desktop/src-tauri/src/process/`, `0004_command_execution_metadata.sql`, `command_resolve_approval`/`command_cancel`/`command_list` IPC, and `CommandExecutionCard` / `CommandHistoryDialog`.)*
- [x] BUILD-011 Test process cancellation/timeout/output caps. *(Completed 2026-12-30: Rust `slice8_controlled_command_execution_security_and_job_tree` + live desktop CDP E2E covering Plan rejection, `Approve & Run` `Exit 0`, `Reject`, `Exit 1`, `Stop command` Job Object tree termination, `1s` timeout enforcement, `64 KiB` output cap, and restart persistence.)*

**Gate H (Slice 7–8 Offline/Desktop Verified — 2026-12-30):** user can review/approve/reject/revert patches (`BUILD-001`–`009`) and approve/reject/stream/cancel bounded shell-free verification commands (`BUILD-010`–`011`); Plan cannot mutate or execute commands.

## Phase 8 — Hardening and release (REL)

- [x] REL-001 Complete functional/regression suites. *(Stage 5 verified 2026-12-30: `35/35` Vitest, `52/52` Rust offline, `3/3` host `--ignored`, 27-step live desktop CDP E2E.)*
- [x] REL-002 Complete adversarial security suite. *(Stage 5 verified 2026-12-30: `SECURITY_AUDIT_REPORT.md`, Windows Job Object grandchild termination, Git/Python/Node/FS path containment, `cargo audit` 0 & `npm audit --omit=dev` 0.)*
- [x] REL-003 Complete reference visual/resize regression. *(Stage 5 verified 2026-12-30: `1920x1080`, `1366x768`, `1100x750`, `960x600`, `640x520` zero overflow; visual alignment across Slices 2–8.)*
- [ ] REL-004 Complete accessibility audit. *(Keyboard/ARIA/focus verified; formal Narrator/NVDA & hardware DPI `125%`–`200%` pass open.)*
- [x] REL-005 Measure performance baseline. *(Stage 5 verified 2026-12-30: `PERFORMANCE_BENCHMARK_REPORT.md` — `568 ms` cold start, `37 MB` idle RAM, `11 ms` file search.)*
- [x] REL-006 Complete Windows installer/upgrade/uninstall smoke test. *(Stage 6 verified 2026-12-30: `ARPCODE_0.1.0_x64-setup.exe` NSIS per-user clean install, upgrade, DB retention, uninstall, and reinstall verified; unsigned binary.)*
- [ ] REL-007 Test other OSs before claiming support. *(Windows-first v1; macOS/Linux deferred.)*
- [x] REL-008 Write provider/data privacy disclosure. *(Completed 2026-12-30: `docs/user-guide.md`, `SECURITY.md`, and `ProviderSettingsDialog` BYOK billing/privacy disclosure.)*
- [x] REL-009 Prepare release checklist, changelog and known issues. *(Completed 2026-12-30: `CHANGELOG.md`, `docs/installation-guide.md`, `docs/audits/STAGE_6_RELEASE_REPORT.md`, `RELEASE_CANDIDATE_READINESS_REPORT.md`.)*

**Gate I (Internal Release Candidate — 2026-12-30):** All P0 offline/desktop suites, security hardening, benchmarks, and NSIS installer lifecycle pass; public distribution remains pending Gate E live cloud tests (`PROV-005`/`007`), formal Narrator/DPI hardware pass (`REL-004`), and Authenticode signing.

## Vertical slices

| Slice | User-visible outcome | Frontend | Backend | Exit test |
|---|---|---|---|---|
| 1 | App opens | Window/theme/home shell | Tauri host/health command | Clean build launches. |
| 2 | Project opened | Picker/metadata | Canonical root/Git read | Fixture repo status is correct. |
| 3 | Provider selected | Provider/model control | Keychain/provider test | Key saved securely. |
| 4 | Chat response | Session/composer | Store/stream | Output streams and persists. |
| 5 | Context selected | `@` picker/chips | Bounded search/read | Only allowed files attach. |
| 6 | Plan/Build | Selector/commands | Enforced mode policy | Plan mutation is rejected. |
| 7 | Patch reviewed | Tool card/diff UI | Proposal/approval/apply | Stale patch cannot overwrite. |
| 8 | Test command run | Approval/output UI | Process runner | Timeout/cancel behaves safely. |

## Commit discipline

- Keep each change scoped to one task/slice.
- Do not restructure before AUDIT-007.
- Run targeted tests, then wider suite before merge.
- Do not commit or push unless explicitly requested.
- Record deviations in the issue/ADR.
