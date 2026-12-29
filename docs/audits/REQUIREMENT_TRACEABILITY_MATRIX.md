# Requirement Traceability Matrix (Stage 1 — Gate B)

- **Last Updated:** 2026-12-29 (Slice 2 Gate D Verified: `HOME-001`–`HOME-007`)
- **Baseline Summary:** `36` Functional Requirements (`34 P0`, `2 P1`) + `12` Non-Functional Requirements reconciled against [01-product-requirements.md](../01-product-requirements.md), [02-ux-ui-specification.md](../02-ux-ui-specification.md), [08-workspace-tools-git.md](../08-workspace-tools-git.md), [09-data-storage.md](../09-data-storage.md), [10-security-privacy.md](../10-security-privacy.md), [11-ipc-contracts.md](../11-ipc-contracts.md), [12-testing-qa.md](../12-testing-qa.md), and [14-implementation-backlog.md](../14-implementation-backlog.md).

---

## 1. Functional Requirements Traceability (`FR-001`–`FR-036`)

| ID | Priority | Summary | UX Surface | IPC Commands / Events | Backend / Tool / DB Entity | QA & Acceptance Evidence | Backlog IDs |
|---|---:|---|---|---|---|---|---|
| `FR-001` | P0 | Home project-start layout | Screen A (`HomeScreen`) | `project_get_active`, `provider_list` *(provisional UI in Slice 2)* | `ProjectService` *(Slice 2)*; `ProviderService` *(Slice 3)* | Slice 2 Vitest & live screenshot [SLICE_2_HOME_SCREEN.png](SLICE_2_HOME_SCREEN.png); responsive `1320`–`540px` checks passed | `SPEC-004`, `HOME-001`–`002` **[Done]** |
| `FR-002` | P0 | Open local folder + canonical root | Screen A (`ProjectSelector` / native dialog) | `project_open`, `project_close`, `project_get_active` | `ProjectService`, `projects` | Slice 2 Rust (`17` + host NTFS junction `1`), Vitest & live native dialog verified | `HOME-004`, `HOME-005` **[Done]** |
| `FR-003` | P0 | Git branch & status detection | Screen A & B metadata | `project_get_git_status` | `GitService`, `git_status` | Clean, dirty, staged, untracked, detached HEAD, non-Git, missing-Git Rust + live UI verified | `HOME-006`, `HOME-007` **[Done]** |
| `FR-004` | P0 | Plan / Build selector before send | Screen A & B composer | `session_create`, `session_send_message` *(Slices 4/7)* | `ModeSegmentedControl` **[Slice 2 Done]**; `SessionService` *(Slices 4/7)* | Slice 2 UI & UIA toggle verified; backend session persistence deferred to Slice 4 | `HOME-003` **[Done]**, `SESS-001` |
| `FR-005` | P0 | Plan mode strictly read-only | Screen A/B indicator | `session_set_mode`, `session.status_changed` | Rust policy + tool registry (`ADR-005`) | Backend/IPC rejection of mutation/process in Plan | `BUILD-002`, `REL-002` |
| `FR-006` | P0 | Build mode backend-scoped tools | Screen B approvals & cards | `approval_resolve`, `tool.requested`..`tool.failed` | Rust policy + `ToolRegistry` | Forged IPC bypass & unauthorized tool rejection | `BUILD-001`, `BUILD-002` |
| `FR-007` | P0 | Configure Anthropic/OpenRouter/OpenAI/Google BYOK | Provider Settings | `provider_save_credential`, `provider_delete_credential` | Windows Credential Manager (`ADR-004`), `provider_configs` | Key save/replace/delete + canary secret scan | `PROV-002`–`004` |
| `FR-008` | P0 | Provider-compatible model selection | Screen A/B `ModelSelector` | `provider_list_models`, `session_set_model` | Hybrid catalogue + `model_cache` | Compatibility & offline fallback tests | `PROV-006`, `SESS-002` |
| `FR-009` | P0 | Test provider connection safely | Provider Settings | `provider_test_connection` | `ProviderService`, `ChatProvider` | Auth success/401/429/timeout + log redaction tests | `PROV-003`, `PROV-008` |
| `FR-010` | P0 | Stream assistant output without UI freeze | Screen B (`ConversationScreen`) | `session_send_message`, `assistant.delta`, `assistant.completed` | `AgentRuntime`, `ChatProvider` | Streaming `FakeProvider` UI & reducer tests | `SESS-004`–`006` |
| `FR-011` | P0 | Visible tool name, state, result, duration | Screen B (`ToolCard`) | `tool.requested`, `tool.started`, `tool.progress`, `tool.completed`, `tool.failed` | `AgentRuntime`, `tool_runs` | Queued/running/success/fail/cancel/denied card tests | `BUILD-003`, `SESS-006` |
| `FR-012` | P0 | Multiline composer (`Enter` send, `Shift+Enter` newline, IME) | Screen A/B (`PromptComposer`) | `session_send_message` | Composer keyboard handler | Keyboard + IME composition tests | `HOME-002`, `SESS-007`, `CTX-006` |
| `FR-013` | P0 | `/` commands & `@` context palette | Screen C (`CommandPalette`) | `context_search`, `context_resolve` | `ContextService` | Palette trigger, filter, Esc/Enter/Up/Down tests | `SPEC-006`, `CTX-003`–`004` |
| `FR-014` | P0 | Five v1 commands (`/plan`, `/build`, `/model`, `/diff`, `/compact`) | Screen C (`SlashCommands`) | `session_set_mode`, `session_set_model`, `diff_get`, `session_compact` | Core command handlers | Real execution test per command (no placeholders) | `CTX-005` |
| `FR-015` | P0 | `/plan` & `/build` immediate mode switch | Screen B/C + status pill | `session_set_mode`, `session.status_changed` | `SessionService` + atomic policy | Mode-switch race & a11y announcement tests | `CTX-005`, `BUILD-002` |
| `FR-016` | P0 | `/model` switch without draft/session loss | Screen B/C + `ModelSelector` | `provider_list_models`, `session_set_model` | `SessionService`, `sessions` | Draft/caret preservation regression test | `CTX-005`, `SESS-007` |
| `FR-017` | P0 | `/diff` workspace & agent diff inspection | Screen B/C (`DiffViewer`) | `diff_get` | `GitService`, `PatchService`, `git_diff` | Distinguishes app patches from pre-existing user changes | `CTX-005`, `BUILD-009` |
| `FR-018` | P0 | `/compact` non-destructive summary + cloud disclosure | Screen B/C banner & modal | `session_compact`, `session.compacted`, `session_get` | `AgentRuntime`, `session_summaries`, `messages` | Summary stored, original messages preserved, failure safe | `CTX-005`, `CTX-007` |
| `FR-019` | P0 | `@` workspace-only context selection | Screen C + `ContextChips` | `context_search`, `context_resolve` | `ContextService` + path policy | Traversal, junction/symlink, secret exclusion tests | `CTX-001`–`003` |
| `FR-020` | P0 | File size, count, context byte & output limits | Context list & Tool/Command cards | `context_resolve`, `tool.progress`, `tool.completed` | `ContextService`, `ProcessService`, `ToolRegistry` | At-limit, over-limit, binary/UTF-8, truncation marker tests | `CTX-001`, `BUILD-011` |
| `FR-021` | P0 | Bounded list/read/search workspace files | Tool cards & `@` references | `tool.*`, `context_search` | `list_files`, `read_file`, `search_workspace` | Fixture workspace & `.gitignore`/secret exclusion tests | `CTX-001`–`002` |
| `FR-022` | P0 | Structured patches + reviewable diffs (explicit deletion review) | Screen B (`PatchCard`, `DiffViewer`) | `patch.proposed`, `diff_get` | `propose_patch`, `patches`, `patch_files` | Patch lifecycle, multi-file diff, deletion approval tests | `BUILD-004`–`005` |
| `FR-023` | P0 | Reject stale patches on preimage hash mismatch | Screen B (`PatchCard`) | `patch_apply`, `approval_resolve`, `patch.stale` | `PatchService`, `patch_files`, `approvals` | Concurrent target edit mismatch test | `BUILD-006`–`007` |
| `FR-024` | P0 | Changed-file count & truthful Git status after patch | Screen B header/diff metadata | `project_get_git_status`, `diff_get`, `patch.applied`, `patch.reverted` | `GitService`, `PatchService`, `git_status`, `git_diff` | Post-apply/reject/revert Git integration test | `BUILD-009` |
| `FR-025` | P0 | Cancel active response & tool/process execution | Screen B (`Stop` button) | `session_cancel_turn`, `turn.cancelled`, `tool.failed` | `AgentRuntime`, `ProcessService`, `CancellationToken` | Cancel before token, mid-stream, mid-tool, mid-process | `SESS-008`, `BUILD-011` |
| `FR-026` | P0 | Persist conversations & interrupted state across restart | Screen A/B session loader | `session_list`, `session_get` | SQLite (`sessions`, `turns`, `messages`), startup recovery | Restart mid-stream / reopen recovery tests | `FOUND-008`, `SESS-001`, `SESS-009` |
| `FR-027` | P0 | Deterministic 9 UI states mapped to backend enums | Screen B status & cards | `session.status_changed`, `turn.*`, `patch.*`, `approval.required` | Unified enums (`docs/11` § 7, `docs/01` § 4) | State-machine & React reducer contract tests | `SPEC-007`, `SESS-006` |
| `FR-028` | P0 | Preserve draft & `@` chips across overlays/resize | Screen A/B composer | Local composer state + `context_resolve` | `PromptComposer` state | Overlay open/close, `/model`, and resize tests | `SESS-007`, `CTX-006` |
| `FR-029` | P1 | Provider/model, appearance, approval & shortcut settings | Settings modal/view | `settings_get`, `settings_update` | `SettingsService`, `settings` | Settings persistence & validation tests | `HOME-001`, `PROV-004` |
| `FR-030` | P1 | Export redacted diagnostics | Settings / Diagnostics | `diagnostics_export` | `DiagnosticsService` | Archive canary-secret & prompt-omission scan | `FOUND-007`, `REL-002` |
| `FR-031` | P0 | List, reopen, and rename prior sessions | Session list / Header | `session_list`, `session_get`, `session_rename` | `SessionService`, `sessions` | Multi-session persistence & rename tests | `SESS-002` |
| `FR-032` | P0 | Keyboard navigation & visible focus | All screens & modals | Keyboard hooks / ARIA | UI primitives, `CommandPalette` | Keyboard-only traversal, focus trap/restore, a11y audit | `CTX-006`, `REL-004` |
| `FR-033` | P0 | Graceful desktop resizing without overflow or draft loss | Desktop window (`>= 640px` & `< 640px`) | Window resize handlers | CSS responsive layout (`docs/02` § 8) | Automated & manual resize matrix while streaming | `REL-003` |
| `FR-034` | P0 | Delete session (app SQLite records only) | Session list | `session_delete` | `SessionService` + cascading SQLite delete | Verify SQLite records removed & user workspace untouched | `SESS-002`, `REL-001` |
| `FR-035` | P0 | Approved bounded command execution (`argv`, stream, timeout, cancel) | Screen B approval & output card | `approval_resolve`, `approval.required`, `tool.progress`, `tool.completed` | `ProcessService`, `run_command`, `approvals`, `tool_runs` | `action_hash` binding, no-shell injection, timeout/cap/cancel tests | `BUILD-006`, `BUILD-010`–`011` |
| `FR-036` | P0 | Tracked patch reversion (`Applied` + post-apply hash check) | Screen B patch card / Diff | `patch_revert`, `approval_resolve`, `patch.reverted`, `patch.stale` | `PatchService`, `revert_patch`, `patch_files`, `approvals` | Tracked revert success & post-apply mismatch rejection tests | `BUILD-007`–`008` |

---

## 2. Non-Functional Requirements Traceability (`NFR-001`–`NFR-012`)

| ID | Attribute | Enforcement & Architecture Mechanism | Verification & Evidence | Backlog IDs |
|---|---|---|---|---|
| `NFR-001` | Responsiveness | Zero disk/provider/Git/process I/O on React thread; async Rust + throttled stream reducer | IPC latency & stream-to-paint benchmarks; non-blocking UI test | `FOUND-004`–`005`, `SESS-006`, `REL-005` |
| `NFR-002` | Startup | Minimal Tauri 2 + Vite bundle; deferred heavy operations until user action | Cold-start measurement on Windows 10/11 reference hardware | `FOUND-001`–`002`, `REL-005` |
| `NFR-003` | Reliability | Short SQLite TXs, pre-call user turn persistence, startup orphan-turn recovery | Crash/restart recovery & duplicate-event reducer tests | `FOUND-008`, `SESS-001`, `SESS-009` |
| `NFR-004` | Security | Narrow typed IPC (`29` commands), restrictive Tauri capabilities & CSP, Rust-only FS/process/keychain | Capability audit & forged-IPC rejection tests | `FOUND-003`, `REL-002` |
| `NFR-005` | Privacy | Windows Credential Manager (`ADR-004`), telemetry off, cloud data-transfer disclosure, redacted logs | Canary-secret scans on SQLite, logs, UI state, and diagnostic archives | `PROV-002`, `FOUND-007`, `REL-008` |
| `NFR-006` | Safety | Plan strictly read-only (`ADR-005`), Build explicit approval (`ADR-006`), no auto Git mutation | Plan mutation rejection & unapproved action rejection tests | `BUILD-002`, `BUILD-006`, `REL-002` |
| `NFR-007` | Compatibility | Windows 10/11 first (`x86_64-pc-windows-msvc`); OS adapters behind traits for future macOS/Linux | Windows clean install/upgrade/uninstall/WebView2/DPI smoke tests | `REL-006`, `REL-007` |
| `NFR-008` | Accessibility | Semantic roles/labels, visible focus ring, contrast tokens, text scale, reduced motion | Keyboard-only & screen-reader/contrast checks (`HOME-001`–`003` Home verified 2026-12-29) | `HOME-001` **[Done]**, `CTX-006`, `REL-004` |
| `NFR-009` | Maintainability | Domain crates/services decoupled from React & Tauri; strict TS mode; modular UI | Pure Rust domain unit tests + TS strict `tsc --noEmit` + lint CI | `FOUND-009`, `BE-0` (retired) |
| `NFR-010` | Observability | Structured redacted logging with correlation/session/turn/tool IDs & error codes | Log format & secret redaction unit tests | `FOUND-006`, `FOUND-007` |
| `NFR-011` | Data integrity | Monotonic `schema_migrations`, `PRAGMA foreign_keys = ON`, preimage/postimage hashes | Migration upgrade tests & stale/corrupt patch rejection tests | `FOUND-008`, `BUILD-007` |
| `NFR-012` | Resource control | Bounded file/context/search/output sizes, timeouts, concurrency caps, process-tree cancel | At-limit/over-limit, timeout, and output-flood tests | `CTX-001`, `BUILD-011` |
