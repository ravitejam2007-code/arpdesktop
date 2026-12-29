# 09 — Data Model and Persistence

## 1. Principles

- SQLite stores local session/history/settings metadata.
- Raw provider credentials live only in OS credential store/keychain.
- SQLite stores keychain reference, never raw key.
- Every schema change has a versioned migration.
- Use transactions for related writes; never hold one over network/process I/O.
- Preserve original conversation messages after compaction.
- Do not persist whole repository snapshots by default.

## 2. Proposed entities

| Entity | Fields | Notes |
|---|---|---|
| `projects` | id, display_name, selected_path, canonical_path, git_root, created_at, last_opened_at | Local path is sensitive metadata. |
| `sessions` | id, project_id, title, mode, provider_id, model_id, status, timestamps | One project per session in MVP. |
| `turns` | id, session_id, status, started_at, ended_at, cancel_reason, usage metadata | Lifecycle/recovery record. |
| `messages` | id, session_id, turn_id, role, timestamp, sequence, typed content | Never store auth headers. |
| `tool_runs` | id, turn_id, tool_name, input_summary, status, timestamps, result_summary, exit_code | Minimise raw output. |
| `patches` | id, turn_id, status, patch_hash, file metadata, timestamps, outcome | Audit proposal and application. |
| `provider_configs` | id, provider_id, display_name, keychain_ref, default_model_id, enabled, updated_at | No credential column. |
| `settings` | key, value_json, updated_at | Non-secret preferences only. |
| `schema_migrations` | version, applied_at, checksum | Migration ledger. |

## 3. Relationships

- One project has many sessions.
- One session has many turns/messages.
- One turn has many tool runs and patches.
- Tool calls have stable IDs for event correlation.
- A patch affects one or more files; use a child table or versioned structured JSON.
- Provider configurations are global and referenced by provider/model ID; credentials remain in keychain.

## 4. Persistence rules

- Persist user message before provider call.
- Persist event sequence and durable state transitions.
- Deltas may be batched; final content and order must be durable.
- Persist tool start before execution and result after execution.
- Persist patch proposal before showing approval UI.
- Persist approval decision against exact action hash.
- On graceful shutdown persist Interrupted; recover orphaned active turns as Interrupted unless safe resume is proven.
- Version JSON message parts and event payloads.

## 5. Database configuration

- Use platform app-data directory.
- Use SQLite migrations and a controlled connection/pool strategy.
- Evaluate WAL mode and test backup/restore including WAL/SHM files.
- Configure busy timeout and transaction boundaries.
- Add integrity checks to migration/diagnostic tests.
- Do not cloud-sync the DB in v1.

## 6. Retention and privacy

- Define whether deleting a session removes only local history or also local artifacts.
- Explain that provider requests transmit prompt/context to selected provider.
- Do not retain full source contents unless a feature requires it.
- Cap stored raw command output; prefer summaries and opt-in bounded output.
- Diagnostic export is explicit and omits messages/files unless user selects them.

## 7. Migration strategy

1. Add monotonic migration file/version.
2. Test empty DB and previous released schema.
3. Validate constraints and indexes.
4. Use transactional migration where supported.
5. Back up before destructive migration.
6. Fail safely and retain original DB on migration failure.
7. Test restore against copied fixtures.

## 8. Suggested indexes

- `sessions(project_id, updated_at)`
- `messages(session_id, sequence)` with sequence uniqueness.
- `turns(session_id, started_at)`
- `tool_runs(turn_id, started_at)`
- `patches(turn_id, created_at)`

Confirm using actual query patterns.

## 9. Acceptance tests

Fresh DB creation, migration upgrade, simulated crash/reopen, duplicate event handling, secret absence in DB, explicit history deletion semantics, and secret scans of DB/backups/diagnostics.
