# ADR-008 — Typed Tauri IPC Commands and Sequenced Streaming Events

- **Status:** Accepted
- **Date:** 2026-12-29
- **Decision owner:** ARPCODE Project Owner

## Context
Streaming AI text, interleaved tool runs, approval requests, and patch lifecycle updates are asynchronous and long-running. Blocking IPC commands would freeze the UI, while untyped or unsequenced events risk race conditions, cross-session leaks, and state corruption (`R-009`).

## Decision
Use narrow, typed Tauri 2 IPC commands for request/response operations paired with versioned, structured backend-to-frontend streaming event envelopes:
- Every event envelope carries `schema_version`, unique `event_id`, `session_id`, `turn_id`, monotonic per-turn `sequence`, RFC 3339 `occurred_at`, `kind`, and typed `payload`.
- Frontend reducers ignore duplicate `event_id`s, reject cross-session contamination or updates to terminal turns, and trigger a full snapshot reconciliation (`session_get`) on sequence gaps.
- Standardize a typed error envelope (`code`, safe user `message`, `correlation_id`, `retryable`, safe `details`) across all IPC commands and failure events.
- Reconcile missing IPC commands/enums from the initial `docs/11-ipc-contracts.md` baseline (such as `session_delete`, `/compact` contracts, immediate mode/model switch, `patch_revert`, `run_command` approval payload, and aligned `SessionStatus`/`TurnStatus`/`ToolStatus`/reducer event names) during Stage 1 before Stage 3 implementation.

## Alternatives considered
- **Polling backend state from React on timers** — wastes CPU/IPC bandwidth and adds UI lag.
- **Unsequenced raw text events** — cannot recover cleanly from dropped/out-of-order events or duplicate delivery.

## Consequences

### Positive
- Smooth non-blocking streaming UI (`NFR-001`) with deterministic state recovery across React re-renders or missed events.
- Strict TypeScript/Rust contract alignment testable via serialization fixtures.

### Trade-offs
- Requires synchronizing Rust structs/enums and TypeScript types/validators plus maintaining contract fixture tests.

### Security and privacy
- Narrow typed IPC commands prevent exposing generic `fs_read_any_path` or `run_arbitrary_shell` primitives to the WebView (`R-002`).
- Error sanitization ensures secrets and internal headers never cross the IPC boundary.

### Migration and compatibility
- `schema_version` on event envelopes enables explicit contract evolution without silent breakage.

## Verification
- Contract tests covering Rust/TypeScript serialization fixtures for every command, event, and error variant; reducer tests for duplicate, out-of-order, cross-session, and sequence-gap recovery.

## Revisit conditions
- High-throughput streaming optimizations (e.g., backend delta batching intervals) if IPC event frequency impacts WebView frame times during Stage 5 benchmarking.
