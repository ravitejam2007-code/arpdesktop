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

### BE-0 — Preserve and extract current core
- Audit Rust/TUI source, agent loop, providers, tool registry, event model, config and tests.
- Identify pure domain logic that can be extracted without UI dependencies.
- Keep current TUI compiling during extraction.
- Add characterisation tests before refactoring.
- Avoid unrelated renderer changes.

**Acceptance:** current TUI remains buildable or intentional retirement is documented; shared core has no TUI renderer dependency.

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
- Define provider trait and normalized stream events.
- Build fake provider for repeatable tests.
- Implement one real provider end-to-end, then the remainder.
- Support streaming text, tool calls, usage, cancel and typed errors.
- Test malformed stream, disconnect, rate-limit, auth failure and timeout.

**Acceptance:** shared adapter suite passes; live smoke tests are opt-in.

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

## 5. State machines

Turn:
`Created → Validating → Streaming → ToolPending/ToolRunning → Streaming → Completed`

Terminal alternatives: `Cancelled`, `Interrupted`, `Failed`. Approval is a waiting state, not a success state.

Tool:
`Requested → SchemaValidated → Denied | AwaitingApproval | Approved → Running → Succeeded | Failed | Cancelled`

Patch:
`Proposed → AwaitingApproval → Rejected | Approved → Applied | Stale | Failed`

Reject illegal transitions without side effects.

## 6. Process execution

- Use executable path + structured argument list; no string interpolation into a shell.
- Keep default command policy conservative; scripts require explicit approval.
- Working directory must be inside workspace.
- Set timeout, cancellation token, stdout/stderr byte cap and concurrency cap.
- Use minimal environment; never pass provider keys.
- Terminate child process tree on cancellation where platform permits.
- Show exact executable, arguments, cwd and expected side effects in approval UI.
- Record exit code, duration and truncation state.

## 7. Logging and diagnostics

Log timestamp, level, component, session/turn/tool IDs, provider ID, error category and correlation ID. Redact keys/headers/env vars. Do not log full prompts, source files or command output by default. User-triggered diagnostic export must be inspectable and redacted.

## 8. Backend tests

- Unit: state machines, command parser, provider error classification, path/patch validation, redaction.
- Integration: SQLite, mock provider, workspace tools, Git fixtures, process runner.
- Security: traversal, symlink, injection, stale patch, secret leak and permission bypass.
- Contract: serialisation of every IPC command/event.
- Recovery: cancellation, app interruption, DB reopen and pending approval reconciliation.
