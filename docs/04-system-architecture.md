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

## 4. Module boundaries

| Module | Owns | Must not own |
|---|---|---|
| `arpcode-core` | Session lifecycle, messages, mode transitions, agent loop, command metadata, provider-neutral types. | React, window state, raw filesystem implementation. |
| `arpcode-providers` | Provider protocol conversion, streaming parser, model capabilities, retry classification. | Workspace policy or direct file writes. |
| `arpcode-tools` | File list/read/search, patch validation/apply, Git, process runner. | Provider keys or UI. |
| `arpcode-storage` | SQLite, migrations, repositories, transactions. | UI state or provider prompts. |
| `arpcode-security` | Workspace policy, approval decisions, keychain, redaction. | Visual presentation. |
| Tauri host | IPC endpoints, event emission, lifecycle and capabilities. | Duplicated business logic. |
| React app | Components, state, focus, keyboard and design tokens. | Security enforcement. |

Start with fewer crates if needed; split only at stable boundaries. Do not create empty crates just to match a diagram.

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

- One active turn per session in MVP.
- Bound concurrent sessions/tools.
- Keep DB transactions short; never hold them over network/process I/O.
- Each active turn owns cancellation tokens and child handles.
- Graceful shutdown cancels work and persists interrupted state.
- On restart, orphaned turns become interrupted unless safe resume is proven.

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
