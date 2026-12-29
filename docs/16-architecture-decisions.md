# 16 — Architecture Decision Records (ADRs)

Phase 0 and project-owner approvals (2026-12-29) accepted `ADR-001` through `ADR-008`. Individual full records following [ADR-template.md](adr/ADR-template.md) reside under `docs/adr/`.

## ADR Index

| ID | Title | Status | Date | Record |
|---|---|---|---|---|
| `ADR-001` | Desktop Shell, Stack, Target OS and Greenfield Scope | Accepted | 2026-12-29 | [ADR-001-desktop-shell-and-stack.md](adr/ADR-001-desktop-shell-and-stack.md) |
| `ADR-002` | Local-First Architecture Without Hosted Backend | Accepted | 2026-12-29 | [ADR-002-local-first-byok-architecture.md](adr/ADR-002-local-first-byok-architecture.md) |
| `ADR-003` | AI Provider Abstraction, Implementation Order and Model Catalogue | Accepted | 2026-12-29 | [ADR-003-provider-abstraction-and-order.md](adr/ADR-003-provider-abstraction-and-order.md) |
| `ADR-004` | OS-Native Credential Storage for BYOK Keys | Accepted | 2026-12-29 | [ADR-004-os-credential-storage.md](adr/ADR-004-os-credential-storage.md) |
| `ADR-005` | Plan and Build Mode Permission Enforcement | Accepted | 2026-12-29 | [ADR-005-plan-build-permission-enforcement.md](adr/ADR-005-plan-build-permission-enforcement.md) |
| `ADR-006` | Patch Approval, Stale Detection and Command Execution Policy | Accepted | 2026-12-29 | [ADR-006-patch-and-command-approval-policy.md](adr/ADR-006-patch-and-command-approval-policy.md) |
| `ADR-007` | SQLite Local Persistence, Migrations and P0 Compaction | Accepted | 2026-12-29 | [ADR-007-sqlite-local-persistence.md](adr/ADR-007-sqlite-local-persistence.md) |
| `ADR-008` | Typed Tauri IPC Commands and Sequenced Streaming Events | Accepted | 2026-12-29 | [ADR-008-typed-tauri-ipc-and-streaming-events.md](adr/ADR-008-typed-tauri-ipc-and-streaming-events.md) |

## ADR-001 — Desktop shell

**Status:** Accepted (2026-12-29) — see [ADR-001](adr/ADR-001-desktop-shell-and-stack.md)  
**Decision:** Tauri 2 host, React/TypeScript (strict mode)/Vite WebView (`npm`), and Rust privileged application layer (`Cargo`), built as a standalone greenfield desktop app targeting Windows 10/11 first (macOS and Linux future); no legacy TUI/CLI import.  
**Context:** Desktop UI needs local project, Git, provider network, secure key storage and process execution.  
**Why:** Keeps presentation and privileged local operations separated while providing strong Rust boundaries.  
**Consequences:** Review capabilities and IPC; verify Windows MSVC linker (`14.44.35207`) and WebView2 behavior.  
**Alternatives:** Electron, native Rust UI, TUI coexistence.  
**Revisit:** If Tauri 2 or WebView2 blockers prevent accessibility, shortcut, or streaming requirements.

## ADR-002 — Local-first backend

**Status:** Accepted (2026-12-29) — see [ADR-002](adr/ADR-002-local-first-byok-architecture.md)  
**Decision:** No hosted ARPCODE service, Express server, or localhost HTTP API in v1; Rust communicates directly over HTTPS with the user-selected AI provider.  
**Why:** Local project access and BYOK do not require an account/server.  
**Consequences:** Sessions local; no cloud sync/collaboration; provider requests still leave device.

## ADR-003 — Provider abstraction

**Status:** Accepted (2026-12-29) — see [ADR-003](adr/ADR-003-provider-abstraction-and-order.md)  
**Decision:** Provider-neutral Rust interface (`ChatProvider`) with native provider-specific request and stream parsers (`FakeProvider` first, then `AnthropicProvider`, followed by OpenRouter, OpenAI, and Google Gemini; hybrid curated + live model catalogue).  
**Why:** Supported providers have different API and capability models; deterministic offline testing is required.  
**Consequences:** Common contract tests plus provider-specific capability handling and no silent cross-provider failover.

## ADR-004 — Credential storage

**Status:** Accepted (2026-12-29) — see [ADR-004](adr/ADR-004-os-credential-storage.md)  
**Decision:** OS-native credential store (Windows Credential Manager on Windows 10/11) for API keys; SQLite holds non-secret metadata/reference only.  
**Why:** Avoid raw credentials in application data, logs, or frontend state.  
**Consequences:** Per-platform keychain adapter and tests.

## ADR-005 — Plan/Build permissions

**Status:** Accepted (2026-12-29) — see [ADR-005](adr/ADR-005-plan-build-permission-enforcement.md)  
**Decision:** Plan strictly read-only; Build exposes additional scoped tools subject to Rust backend and tool-registry policy enforcement, with immediate mode-switch enforcement.  
**Why:** Mode is a primary reference-screen control and explicit user intent boundary.  
**Consequences:** Rust enforcement; frontend toggle and prompts are not authorisation.

## ADR-006 — Patch approval

**Status:** Accepted (2026-12-29) — see [ADR-006](adr/ADR-006-patch-and-command-approval-policy.md)  
**Decision:** Build proposes structured patches with preimage hashes; v1 requires explicit user approval for every patch application and every command execution, with stale-patch rejection and shell-free `argv` execution.  
**Why:** Prevent silent overwrite, command injection, and preserve user control.  
**Consequences:** Diff UI, hash-bound approval, and stale checking are release-blocking.

## ADR-007 — Persistence

**Status:** Accepted (2026-12-29) — see [ADR-007](adr/ADR-007-sqlite-local-persistence.md)  
**Decision:** SQLite for local session/history metadata with versioned migrations, interrupted-turn recovery, and P0 non-destructive `/compact` summaries.  
**Why:** Durable local history without a server.  
**Consequences:** Migration/recovery tests; WAL backup behaviour if enabled.

## ADR-008 — Streaming events

**Status:** Accepted (2026-12-29) — see [ADR-008](adr/ADR-008-typed-tauri-ipc-and-streaming-events.md)  
**Decision:** Typed Tauri IPC commands for request/response; versioned, monotonically sequenced events for stream/tool progress with snapshot recovery.  
**Why:** Long-running work must not block UI.  
**Consequences:** Event IDs, sequence numbers, durable state, snapshot recovery, and Stage 1 contract reconciliation.

## ADR process

1. State decision and context.
2. List alternatives.
3. Describe security, UX, data and maintenance consequences.
4. Record owner and date.
5. Update index and affected plans.
6. Supersede accepted decisions explicitly rather than silently rewriting history.
