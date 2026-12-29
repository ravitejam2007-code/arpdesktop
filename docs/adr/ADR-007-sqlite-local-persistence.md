# ADR-007 — SQLite Local Persistence, Migrations and P0 Compaction

- **Status:** Accepted
- **Date:** 2026-12-29
- **Decision owner:** ARPCODE Project Owner

## Context
ARPCODE must persist projects, sessions, turns, conversation messages, tool runs, patch proposals/outcomes, approval records, non-secret provider metadata, cached model catalogues, settings, usage metadata, and `/compact` conversation summaries locally across restarts without losing history or corrupting active state.

## Decision
Use **SQLite** in the platform app-data directory as the local persistence engine:
- Manage every schema change via monotonic, versioned, transactional SQL migrations recorded in `schema_migrations`, with foreign-key constraints and integrity checks.
- Keep transactions short; never hold database transactions open across network calls or process execution.
- Persist user turns before provider network I/O; persist durable lifecycle transitions; on graceful shutdown mark active turns `Interrupted`, and on restart recover orphaned turns safely as `Interrupted`.
- Implement **`/compact` as a P0 requirement**, storing compacted conversation summaries locally linked to session history while preserving all original conversation messages non-destructively (and clearly informing users when summarization uses a cloud provider call).
- Support explicit session deletion that removes application-owned records without deleting user project files.

## Alternatives considered
- **Flat JSON files per session** — error-prone under concurrent writes/crashes, weak indexing for session listing/search, and fragile schema evolution.
- **Destructive compaction overwriting messages** — violates auditability and loses user conversation history.

## Consequences

### Positive
- Atomic transactional state updates, fast indexed queries, and deterministic crash/interruption recovery.
- Clean separation between non-secret SQLite metadata and OS-keychain credentials (`ADR-004`).

### Trade-offs
- Enabling WAL mode introduces `-wal`/`-shm` sidecar files requiring proper busy-timeout configuration and backup/restore handling (`docs/17-technical-references.md`).
- Bundled SQLite compilation on Windows requires verified MSVC C++ tools (`cl.exe`/`link.exe`, verified in Phase 0).

### Security and privacy
- No raw API keys stored in SQLite (`ADR-004`).
- Command outputs and large context payloads are bounded before persistence (`R-012`).

### Migration and compatibility
- Automated migration tests must verify fresh database creation, upgrades from prior schema versions, backup safety, and recovery on interrupted turns.

## Verification
- Database unit/integration suite covering fresh migrations, foreign-key enforcement, simulated crash/restart recovery, non-destructive `/compact` storage, session deletion semantics, and canary-secret database scans.

## Revisit conditions
- Performance bottlenecks on massive conversation archives requiring FTS5 indexing or archival partitioning.
