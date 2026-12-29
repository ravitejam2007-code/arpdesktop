# 04 — System Architecture

## 1. Architecture goals

- Local-first desktop operation with BYOK.
- Presentation separated from privileged OS operations.
- Reuse Rust domain logic independently of Tauri and UI.
- Provider-neutral session orchestration with provider-specific adapters.
- Event-driven streaming and tool progress.
- Enforceable permissions for files, processes and patches.
- Durable and recoverable sessions.

## 2. Recommended architecture

```text
┌─────────────────────────────────────────────────────────────┐
│ ARPCODE Desktop Window — React + TypeScript + Vite          │
│ Home · Session · Composer · Slash/@ Palette · Diff · Settings│
└──────────────────────┬──────────────────────────────────────┘
                       │ Typed Tauri IPC
                       │ Commands + Events
┌──────────────────────▼──────────────────────────────────────┐
│ Tauri Host (Rust)                                            │
│ IPC validation · app lifecycle · capability boundary         │
└──────────────────────┬──────────────────────────────────────┘
                       │
┌──────────────────────▼──────────────────────────────────────┐
│ Application Services                                        │
│ Project · Session · Provider · Context · Approval · Settings │
└────────────┬──────────────────┬─────────────────┬────────────┘
             │                  │                 │
┌────────────▼──────┐ ┌─────────▼────────┐ ┌──────▼───────────┐
│ arpcode-core      │ │ arpcode-providers│ │ arpcode-tools    │
│ Domain/agent loop │ │ Anthropic        │ │ Files/context    │
│ Plan/Build        │ │ OpenRouter       │ │ Patch/diff       │
│ command parser    │ │ OpenAI           │ │ Git              │
│ event types       │ │ Google           │ │ Process runner   │
└────────────┬──────┘ └──────────────────┘ └──────────────────┘
             │
     ┌───────▼────────┐       ┌─────────────────────────────┐
     │ arpcode-storage│       │ arpcode-security            │
     │ SQLite/migrate │       │ Policy + OS credential store│
     └────────────────┘       └─────────────────────────────┘

      Rust sends requests directly to selected AI provider.
```

## 3. Frontend/backend separation

### Frontend
- Render screens and local UI state.
- Collect user intent and show progress/results.
- Call declared Tauri commands.
- Subscribe to typed events and reduce them into session state.
- Perform lightweight validation for usability.
- Never directly access keys, arbitrary filesystem paths, shell execution or provider HTTP.

### Backend
- Revalidate every request and permission scope.
- Resolve provider credentials from OS secure storage.
- Execute provider requests and parse streams/tool calls.
- Own Plan/Build state and enforce policy.
- Read/search files, inspect Git, run approved processes.
- Create, validate and apply patches.
- Persist session/tool state and redact logs.

### No separately deployed backend in v1
React is the desktop WebView frontend; Rust is the local backend. A localhost HTTP server adds no necessary value to the first release. Use Tauri commands for request/response and events for streaming. Revisit only if a concrete requirement demands it.

## 4. Module boundaries and directional dependencies

| Layer / Module | Owns | Must not own |
|---|---|---|
| React app (`apps/desktop/src/`) | Components, reducer state, focus, keyboard, CSS tokens, IPC client wrapper. | Security enforcement, raw FS/shell/keychain/provider HTTP. |
| Tauri host (`commands/`, `events/`, `capabilities/`) | Typed IPC validation, event emission, app init/shutdown lifecycle, CSP/capabilities. | Duplicated domain/business logic. |
| Domain & Agent Core (`agent/`, `errors/`) | Session/turn/mode lifecycle, agent loop, slash commands, state machines, typed errors. | React, WebView state, raw OS/HTTP implementations. |
| Providers (`providers/`) | `ChatProvider` trait, native request/stream parsers, model catalogue, retry classification. | Workspace policy or direct file writes. |
| Tools & Workspace (`workspace/`, `tools/`, `patches/`, `git/`, `process/`) | Workspace containment, `@` context, 9 tools, structured patches, read-only Git, bounded `argv` runner. | Provider keys or UI. |
| Storage (`storage/`, `migrations/`) | SQLite pool, `0001_initial.sql` migrations, short transactions, orphan recovery. | UI state or provider prompt formatting. |
| Security & Credentials (`security/`, `credentials/`) | Plan/Build enforcement, `ApprovalManager`, SHA-256 `action_hash`, Windows Credential Manager, log redaction. | Visual presentation. |

### Directional Dependency Graph (Acyclic)

```text
React UI (src/)
   │  typed Tauri IPC commands + events
   ▼
Tauri Host (src-tauri/src/commands/, events/)
   ├──► Agent & Domain Core (agent/, errors/)
   │       ├──► Security & Approvals (security/, credentials/)
   │       ├──► AI Providers (providers/)
   │       ├──► Workspace / Tools / Patches / Git / Process (workspace/, tools/, patches/, git/, process/)
   │       └──► SQLite Storage (storage/)
   └──► AppState & Cancellation Registry (Tokio runtime + CancellationToken map)
```

Start with clean internal Rust modules inside `apps/desktop/src-tauri/src/` (splitting into `crates/*` workspace crates only when compilation or reuse boundaries demand it, avoiding premature empty crates).

### Application Initialization & Graceful Shutdown Behavior

1. **Startup Sequence (`setup` hook):**
   - Initialize redacted structured logger (`correlation_id`, masked credential filter).
   - Resolve platform app-data directory (`%APPDATA%\ARPCODE` on Windows) and open SQLite connection (`PRAGMA foreign_keys = ON`, `WAL`, `busy_timeout = 5000`).
   - Run transactional `schema_migrations` (`0001_initial.sql`) with SHA-256 checksum verification; abort startup safely with diagnostic error if migration fails.
   - Run orphan recovery: transition any non-terminal `turns` (`Created`, `Validating`, `Streaming`, `ToolPending`, `ToolRunning`, `WaitingApproval`) to `Interrupted` and pending `approvals` to `Cancelled`, updating affected `sessions` to `Interrupted`.
   - Hydrate non-secret `provider_configs`, cached `model_cache`, `settings`, and recent `projects` into `AppState`.
   - Build main desktop window with restrictive `capabilities/default.json` and CSP; emit ready state to React.
2. **Graceful Shutdown Sequence (`RunEvent::ExitRequested` / window close):**
   - Trigger global shutdown `CancellationToken` for all active turns.
   - Terminate active child process trees (`ProcessManager` job objects on Windows) with bounded wait.
   - Persist `TurnStatus::Interrupted` and partial assistant/tool output in SQLite (`SessionStatus::Interrupted`) without rolling back already-applied patches.
   - Run `PRAGMA wal_checkpoint(TRUNCATE)` and close SQLite pool cleanly before process exit.

## 5. Main runtime flows

### Send a message
1. Frontend submits `session_send_message`.
2. Rust validates project/session/mode/provider/model/context.
3. Persist user message and start turn.
4. Core builds provider-neutral request and policy.
5. Adapter streams text and structured tool calls.
6. Rust persists/emits ordered events.
7. Tool calls are schema-validated and policy-checked.
8. Approved tools run and bounded results return to the provider loop.
9. Final result, usage and terminal state are persisted.

### Plan mode
- Backend marks request as Plan.
- Only read-only tools are available.
- Mutating tools and process execution are rejected in Rust even if a provider requests them.
- Result includes steps, affected paths, assumptions, risks and verification.
- User deliberately switches to Build before modifications.

### Build mode
- Read tools are available within scope.
- Patch proposal is created without writing files.
- Approval service decides whether to ask or allow under explicit policy.
- Patch apply checks workspace scope and file hashes.
- Process execution is separately authorised and bounded.
- Tool outcomes are stored.

### Cancellation
- Frontend sends session/turn cancellation.
- Rust cancels provider stream and process tasks.
- Terminate child process groups where supported.
- Persist partial output as interrupted.
- Do not silently roll back already-applied changes; show them for inspection/revert.

## 6. IPC and event design

Commands are discrete request/response operations. Events carry assistant deltas, tool progress, approval requests, patch states, usage and turn lifecycle.

Every event has schema version, event ID, session ID, turn ID, monotonic per-turn sequence, timestamp and typed payload. Frontend ignores duplicates and refreshes snapshot after a sequence gap.

## 7. Concurrency and lifecycle

- One active turn per session in v1 (reject concurrent `session_send_message` on the same `session_id` with typed `invalid_input`/`conflict` error).
- Bound concurrent active sessions/tools (`Semaphore` / bounded task pool) and isolate turn execution contexts by `(session_id, turn_id)`.
- Keep SQLite transactions short (< 50 ms); never hold a DB lock or transaction across provider HTTPS I/O, filesystem scans, or child process execution.
- Each active turn owns a `tokio_util::sync::CancellationToken`, monotonic `AtomicU64` sequence counter, and active child-process handle registry.
- Mode switches (`session_set_mode`) acquire the session policy lock atomically so an active tool request cannot exploit a mode-switch race (`ADR-005`).
- Graceful shutdown cancels work, terminates child process trees, and persists `Interrupted` state; restart recovers orphaned turns as `Interrupted`.

## 8. Error model

Use typed errors: invalid input, not found, permission denied, provider auth/rate-limit/unavailable, malformed provider response, tool failure, timeout, cancelled, stale patch, storage failure and internal error. Return safe user text plus correlation ID; keep redacted diagnostics local.

## 9. Architecture guardrails

- Model content is untrusted data, not privileged instruction.
- Tool calls pass schema validation, registry and policy.
- Frontend visibility is not backend authorisation.
- Canonical workspace path is checked on every operation.
- Provider adapters return typed tool requests; they do not directly invoke tools.
- UI does not contact provider endpoints.
- No database lock is held while awaiting a provider or process.
