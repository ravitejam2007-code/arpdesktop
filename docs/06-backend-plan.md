# 06 — Backend Implementation Plan

## 1. Purpose and baseline

The backend is the trusted local application layer. It owns filesystem, Git, process, credential, provider, storage and agent privileges.

**Language:** Rust. **Desktop bridge:** Tauri 2 commands/events. **Execution:** asynchronous tasks with explicit cancellation and bounded concurrency.

## 2. Suggested module layout

```text
apps/desktop/src-tauri/src/
├─ main.rs, lib.rs, app_state.rs
├─ commands/
│  ├─ project.rs, session.rs, provider.rs, context.rs
│  ├─ approval.rs, diff.rs, settings.rs
├─ events/                  # envelope and emitter
├─ errors.rs
├─ permissions.rs
└─ capabilities/

crates/
├─ arpcode-core/
├─ arpcode-providers/
├─ arpcode-tools/
├─ arpcode-storage/
└─ arpcode-security/
```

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

## 5. State machines (aligned with `docs/11-ipc-contracts.md` § 7)

**Session:**
`Ready | Working | NeedsApproval | Interrupted | Failed`

**Turn:**
`Created → Validating → Streaming → ToolPending → ToolRunning → WaitingApproval → Streaming → Completed`

Terminal alternatives: `Cancelled`, `Interrupted`, `Failed`. Waiting/approval states are never success states.

**Tool:**
`Requested → SchemaValidated → Denied | AwaitingApproval | Approved → Running → Succeeded | Failed | Cancelled`

**Patch:**
`Proposed → AwaitingApproval → Rejected | Approved → Applied → Reverted | Stale | Failed`

Reject illegal transitions and stale/tampered approvals without side effects. Enforce mode transitions (`Plan` / `Build`) atomically so an in-flight switch cannot authorize disallowed tools.

## 6. Process execution

- Use executable path + structured argument list (`argv`); no string interpolation into an implicit shell.
- Every command execution requires explicit user approval in v1 (`ADR-006`), showing exact executable, arguments, working directory (`cwd`), timeout, and likely side effects, bound by `action_hash`.
- Working directory must be inside the validated workspace.
- Set timeout, cancellation token, stdout/stderr byte cap, streaming output events, and concurrency cap.
- Use minimal filtered environment variables; never pass provider keys.
- Terminate child process tree on cancellation where platform permits (Windows job objects/tree kill).
- Record exit code, duration, and truncation state.
- **Boundary honesty:** Approved processes still execute under normal OS user permissions unless a verified OS sandbox is implemented; never describe the process runner as a full OS sandbox.

## 7. Logging and diagnostics

Log timestamp, level, component, session/turn/tool IDs, provider ID, error category and correlation ID. Redact keys/headers/env vars. Do not log full prompts, source files or command output by default. User-triggered diagnostic export must be inspectable and redacted.

## 8. Backend tests

- Unit: state machines, command parser, provider error classification, path/patch validation, redaction.
- Integration: SQLite, mock provider, workspace tools, Git fixtures, process runner.
- Security: traversal, symlink, injection, stale patch, secret leak and permission bypass.
- Contract: serialisation of every IPC command/event.
- Recovery: cancellation, app interruption, DB reopen and pending approval reconciliation.
