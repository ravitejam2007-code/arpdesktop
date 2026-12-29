# 06 — Backend Implementation Plan

## 1. Purpose and baseline

The backend is the trusted local application layer. It owns filesystem, Git, process, credential, provider, storage and agent privileges.

**Language:** Rust. **Desktop bridge:** Tauri 2 commands/events. **Execution:** asynchronous tasks with explicit cancellation and bounded concurrency.

## 2. Backend Module Hierarchy (`apps/desktop/src-tauri/src/`)

```text
apps/desktop/src-tauri/src/
├─ main.rs                  # Windows/desktop entry point delegating to lib::run()
├─ lib.rs                   # Tauri builder, setup lifecycle, shutdown hook, IPC registration
├─ app_state.rs             # Arc<AppState> (SQLite pool, CancellationTokens, active turn map, policy lock)
├─ commands/                # Thin Tauri IPC endpoints (validate inputs, delegate to services)
│  ├─ mod.rs
│  ├─ project.rs            # project_open, project_get_active, project_close, project_get_git_status
│  ├─ session.rs            # session_create/list/get/rename/delete/send_message/cancel_turn/set_mode/set_model/compact
│  ├─ provider.rs           # provider_list/save_credential/delete_credential/test_connection/list_models
│  ├─ context.rs            # context_search, context_resolve
│  ├─ approval.rs           # approval_resolve
│  ├─ diff.rs               # diff_get, patch_apply, patch_reject, patch_revert
│  └─ settings.rs           # settings_get, settings_update, diagnostics_export
├─ agent/                   # Agent loop, turn orchestration, slash command dispatch, budget/compaction
├─ providers/               # ChatProvider trait, Fake, Anthropic, OpenRouter, OpenAI, Google, model catalogue
├─ workspace/               # Canonical root validation, @ search/resolve, secret & ignore exclusions
├─ tools/                   # ToolRegistry, schema validation, Plan/Build policy enforcement (9 tools)
├─ patches/                 # Structured diff parser, preimage/postimage SHA-256 checks, atomic apply/revert
├─ git/                     # Read-only Git branch, working-tree status, staged/unstaged diff
├─ process/                 # Shell-free argv executor, timeout, bounded output streaming, Windows tree kill
├─ security/                # ApprovalManager (SHA-256 action_hash), capability policy, log/error redactor
├─ credentials/             # CredentialStore trait + Windows Credential Manager integration (+ mock for tests)
├─ storage/                 # SQLite pool, migration runner, repositories, startup orphan recovery
├─ events/                  # Versioned EventEnvelope<T> emitter + monotonic per-turn sequence allocator
└─ errors/                  # AppError enum -> sanitized ErrorEnvelope with 18 error codes + correlation_id
```

Non-Tauri unit/integration domain tests compile directly against the internal modules/services without booting a WebView window (`ADR-001`, `NFR-009`). Split into separate `crates/*` packages later only if compile times or reuse boundaries warrant it.

## 3. Backend services

| Service | Responsibility | Core rule |
|---|---|---|
| ProjectService | Open/close project, canonical root, project metadata. | User chooses root; canonicalise; no implicit parent access. |
| SessionService | Create/list/load, send message, cancel, recover. | One active turn per session initially. |
| AgentRuntime | Provider/tool loop. | Never run unvalidated model text as a tool. |
| ProviderService | List providers/models, credential save/delete/test. | Never return raw secret. |
| ContextService | Resolve `@`, list/read/search. | Reapply path and size limits per operation. |
| ApprovalService | Evaluate permissions and resolve approvals. | Bind approval to exact action hash. |
| PatchService | Propose/validate/apply/reject. | Detect stale file and record outcome. |
| GitService | Branch/status/diff. | Read-only for v1. |
| ProcessService | Run approved commands. | No unrestricted shell; enforce cwd, timeout, cancellation/output cap. |
| StorageService | Repositories and migrations. | Short transactions; versioned schema. |
| DiagnosticsService | Redacted export. | Explicit action; no prompt/source leak by default. |

## 4. Backend milestones

### BE-0 — Greenfield domain boundary (Legacy extraction retired)
- **Phase 0 resolution (2026-12-29):** Standalone greenfield build confirmed (`ADR-001`); no legacy Rust/TUI codebase exists or is imported.
- Preserve strict separation between pure Rust domain modules (`arpcode-core` / domain services) and Tauri IPC/window glue.

**Acceptance:** Core domain types, state machines, policy rules, and storage repositories compile and test independently of Tauri WebView runtime.

### BE-1 — Domain and contracts
Define IDs for project/session/message/turn/tool/patch/provider; `AgentMode::{Plan, Build}`; session/turn states; typed message parts; tool calls/results; approval and patch models; provider metadata without raw secret; typed error envelope.

**Acceptance:** valid/invalid transitions are unit-tested and contract fixtures match TypeScript.

### BE-2 — Persistence and settings
- SQLite under app data directory.
- Versioned migrations and repository boundaries.
- Persist projects, sessions, messages, turns, tool runs, patches and non-secret provider metadata.
- Persist keychain item references only.
- Test transaction and recovery paths.

**Acceptance:** fresh migration, reopen, recovery and secret-scan tests pass.

### BE-3 — Provider adapters
- Define `ChatProvider` trait, normalized stream events, and hybrid model catalogue (`model_cache` + curated metadata + live discovery).
- Build `FakeProvider` first for repeatable deterministic tests.
- Implement `AnthropicProvider` first end-to-end (streaming, native tools, usage, cancel, errors).
- Add `OpenRouterProvider`, `OpenAIProvider`, and `GeminiProvider` adapters behind the same interface.
- Test malformed stream, disconnect, rate-limit, auth failure, invalid model, context-length, and timeout.

**Acceptance:** shared adapter contract suite passes offline against `FakeProvider` and deterministic fixtures; live smoke tests are manual/opt-in only.

### BE-4 — Agent loop
- Persist user message before network I/O.
- Build request from mode, context, history and model capabilities.
- Stream/persist ordered events.
- Validate tool schema and policy before execution.
- Feed bounded tool result back to provider.
- Bound iterations, tool count, duration, bytes and output.
- Persist completed/failed/interrupted status.

**Acceptance:** fake provider completes multi-tool workflow deterministically; cancel stops provider/process tasks.

### BE-5 — Workspace, Git and patch tools
- Canonical root/path scope.
- Bounded file listing/read/search with exclusions.
- Read-only Git branch/status/diff.
- Patch proposal, stale check, approval, apply/reject and audit.
- Approved process runner.

**Acceptance:** path/symlink/process security suite passes.

### BE-6 — Tauri integration
- Expose narrow IPC commands.
- Emit typed events with IDs and sequence.
- Configure least-privilege capabilities.
- Cancel work safely on app shutdown.
- Test end-to-end IPC.

**Acceptance:** frontend drives v1 workflow through IPC only; no privileged WebView bypass.

## 5. Complete State Machine Specifications (Stage 2 Design)

Every state machine below is enforced atomically in Rust. Invalid transitions return typed errors (`invalid_input`, `permission_denied`, `stale_patch`, `stale_approval`) with **zero database or filesystem side effects**.

### 5.1 Application Lifecycle
- **States:** `Starting → Ready → ShuttingDown → Stopped` (or `Starting → InitFailed`).
- **Transitions & Recovery:** `Starting` initializes logger, applies SQLite migrations, transitions any orphaned non-terminal `turns` (`Created`, `Validating`, `Streaming`, `ToolPending`, `ToolRunning`, `WaitingApproval`) to `Interrupted`, and sets pending `approvals` to `Cancelled` before entering `Ready`. `ShuttingDown` triggers all turn `CancellationToken`s, terminates child process trees, commits `Interrupted`, and checkpoints WAL (`TRUNCATE`).
- **Rejected transitions:** IPC work requests while `Starting`, `ShuttingDown`, or `InitFailed` are rejected (`internal_error`/`unavailable`).

### 5.2 Sessions (`SessionStatus`)
- **States:** `Ready | Working | NeedsApproval | Interrupted | Failed`.
- **Valid transitions:**
  - `Ready → Working` (`session_send_message` or `session_compact` accepted).
  - `Working → NeedsApproval` (`approval.required` persisted & emitted).
  - `NeedsApproval → Working` (`approval_resolve` resumes tool/turn).
  - `Working | NeedsApproval → Ready` (active turn reaches `Completed` or `Cancelled` cleanly).
  - `Working | NeedsApproval → Interrupted` (`session_cancel_turn` / shutdown / orphan startup recovery).
  - `Working | NeedsApproval → Failed` (unrecoverable turn error).
  - `Interrupted | Failed → Ready | Working` (user submits new follow-up message or switches mode/model).
- **Rejected transitions:** Reject concurrent `session_send_message`, `session_compact`, or `session_delete` while session is `Working` or `NeedsApproval` without first cancelling the active turn.

### 5.3 AI Turns & Streaming Responses (`TurnStatus`)
- **States:** `Created → Validating → Streaming → ToolPending → ToolRunning → WaitingApproval → Streaming → Completed` (terminal alternatives: `Cancelled`, `Interrupted`, `Failed`).
- **Streaming rules:** `Created` and `Validating` persist the user message and validate project/mode/provider/model/context before opening provider network I/O. `Streaming` emits monotonically sequenced `assistant.delta` events; on `assistant.completed` without pending tools, transitions to `Completed`. On stream error or cancellation mid-stream, partial text already received is preserved durably alongside `Failed` or `Cancelled`/`Interrupted`.
- **Rejected transitions:** Any event, delta, or tool completion targeting an already-terminal turn (`Completed`, `Cancelled`, `Interrupted`, `Failed`) is dropped/rejected without modifying state.

### 5.4 Tool Execution (`ToolStatus`)
- **States:** `Requested → SchemaValidated → Denied | AwaitingApproval | Approved → Running → Succeeded | Failed | Cancelled`.
- **Rules & rejections:**
  - In `Plan` mode, any request for `propose_patch`, `apply_patch`, `revert_patch`, or `run_command` transitions immediately to `Denied` (`permission_denied`).
  - `SchemaValidated` paths outside canonical workspace or violating secret exclusions transition to `Denied`.
  - Read-only in-scope tools (`list_files`, `read_file`, `search_workspace`, `git_status`, `git_diff`) and `propose_patch` (non-mutating) transition `SchemaValidated → Approved → Running`.
  - `apply_patch`, `revert_patch`, and `run_command` must pass `AwaitingApproval → Approved` via explicit `approvals` record before `Running`.

### 5.5 Approval Requests (`ApprovalStatus`)
- **States:** `Pending → Approved | Rejected | Stale | Cancelled`.
- **Guards:** Every approval binds `approval_id` to `SHA-256(action_kind, target_id, canonical_payload)`. `approval_resolve` rejects mismatched `action_hash` (`stale_approval`) and rejects any decision on non-`Pending` records.

### 5.6 Patch Proposals, Application & Reversion (`PatchStatus`)
- **States:** `Proposed → AwaitingApproval → Approved → Applied → Reverted` (alternatives: `Rejected`, `Stale`, `Failed`).
- **Guards & transitions:**
  - `propose_patch` validates relative paths, captures `preimage_hash` per file in `patch_files`, and stores `Proposed` -> `AwaitingApproval` (zero disk writes).
  - `apply_patch` requires an `Approved` approval matching `patch_hash`, rechecks workspace containment and current file SHA-256 == `preimage_hash` for every file; any mismatch transitions `PatchStatus` -> `Stale` (`stale_patch`) with zero writes.
  - `revert_patch` is valid **only** from `Applied` (with explicit `RevertPatch` approval) and verifies current file SHA-256 == `postimage_hash`; mismatch transitions to `Stale` without overwriting user edits.
- **Rejected transitions:** Applying a `Rejected`, `Stale`, `Applied`, or `Reverted` patch, or reverting a non-`Applied` patch, fails cleanly without modifying files.

### 5.7 Command Execution, Cancellation & Failure Recovery
- **Command flow:** `ToolStatus::Requested` -> `SchemaValidated` (`executable`, `args`, `cwd` inside workspace, non-shell) -> `AwaitingApproval` (`action_hash`) -> `Approved` -> `Running` (streams bounded `tool.progress` stdout/stderr) -> `Succeeded` | `Failed` (non-zero exit or timeout) | `Cancelled` (process tree terminated).
- **Cancellation:** `session_cancel_turn` cancels the turn `CancellationToken`, aborts HTTP streams, terminates child process trees, marks pending `approvals` as `Cancelled`, persists partial output, and marks turn `Cancelled` (`SessionStatus::Ready` or `Interrupted`).
- **Failure recovery:** Transient provider errors never auto-replay ambiguous mutating tools; startup recovery reconciles any interrupted state deterministically.

## 6. Process execution & Windows Build Environment

- Use executable path + structured argument list (`argv`); no string interpolation into an implicit shell.
- Every command execution requires explicit user approval in v1 (`ADR-006`), showing exact executable, arguments, working directory (`cwd`), timeout, and likely side effects, bound by `action_hash`.
- Working directory must be inside the validated workspace.
- Set timeout, cancellation token, stdout/stderr byte cap, streaming output events, and concurrency cap.
- Use minimal filtered environment variables; never pass provider keys.
- Terminate child process tree on cancellation where platform permits (Windows job objects/tree kill).
- Record exit code, duration, and truncation state.
- **Boundary honesty:** Approved processes still execute under normal OS user permissions unless a verified OS sandbox is implemented; never describe the process runner as a full OS sandbox.

### Windows Build Environment & Stage 3 / Slice 2 Verification Procedure

Recorded host installations (Phase 0):
- **Rust / Cargo:** `rustc 1.100.0`, `cargo 1.100.0` (`stable-x86_64-pc-windows-msvc`)
- **Node / npm:** `node v24.24.0`, `npm 11.21.3`
- **Visual Studio 2022 Community MSVC:** `14.44.35207` (`cl.exe` `19.44.35230` x64, `link.exe` `14.44.35230.0`, `C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat`)
- **Windows SDK:** `10.0.26100.0` (`C:\Program Files (x86)\Windows Kits\10\`)
- **Edge WebView2 Runtime:** `159.0.4402.78`

**Verification Status (Verified 2026-12-29 — Build-Verified):**
1. **Restricted-shell note:** Without `vcvars64.bat`, sandboxed `vswhere.exe` returns `[]` and `cargo` reports `link.exe not found`. Initializing `"C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat"` resolves `cl.exe`, `link.exe`, and Windows SDK `10.0.26100.0` cleanly. Also note Windows restricted sandbox blocks creating new NTFS junctions (`mklink /J` -> `Access is denied`), so `resolves_windows_junction_to_canonical_root_without_duplicate` is tagged `#[ignore]` for host verification while `canonicalizes_windows_aliases_case_slashes_parent_and_verbatim_prefixes` runs unconditionally in standard `cargo test`.
2. **Stage 3 & Slice 2 Verified passing (2026-12-29):** `npm run format:check`, `npm run lint`, `npm run typecheck`, `npm test` (`11/11`), `npm run build`, `cargo fmt --all -- --check`, `cargo clippy --offline --all-targets -- -D warnings`, `cargo test --offline` (`17 passed, 0 failed, 1 ignored` sandboxed + `1/1` NTFS junction test passed via `-- --ignored` on host), `npx tauri build --debug --no-bundle -- --offline`, live `npm run tauri dev`, and standalone embedded `arpcode-desktop.exe` verification (`ProjectService` + `tauri-plugin-dialog` `dialog:allow-open` + read-only `GitService` + restart persistence + workspace closure).

## 7. Logging and diagnostics

Log timestamp, level, component, session/turn/tool IDs, provider ID, error category and correlation ID. Redact keys/headers/env vars. Do not log full prompts, source files or command output by default. User-triggered diagnostic export must be inspectable and redacted.

## 8. Backend tests

- Unit: state machines, command parser, provider error classification, path/patch validation, redaction.
- Integration: SQLite, mock provider, workspace tools, Git fixtures, process runner.
- Security: traversal, symlink, injection, stale patch, secret leak and permission bypass.
- Contract: serialisation of every IPC command/event.
- Recovery: cancellation, app interruption, DB reopen and pending approval reconciliation.
