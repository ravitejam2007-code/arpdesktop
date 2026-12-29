# 09 — Data Model and Persistence

## 1. Principles

- SQLite stores local session/history/settings metadata.
- Raw provider credentials live only in OS credential store/keychain.
- SQLite stores keychain reference, never raw key.
- Every schema change has a versioned migration.
- Use transactions for related writes; never hold one over network/process I/O.
- Preserve original conversation messages after compaction.
- Do not persist whole repository snapshots by default.

## 2. Reconciled SQLite entities (`13` tables)

| Entity | Fields | Notes |
|---|---|---|
| `projects` | id, display_name, selected_path, canonical_path, git_root, created_at, last_opened_at | Local path is sensitive metadata; supports recent projects. |
| `sessions` | id, project_id, title, mode, provider_id, model_id, status, context_refs_json, created_at, updated_at | Foreign key to `projects`; one project per session in v1. |
| `turns` | id, session_id, mode, provider_id, model_id, status, started_at, ended_at, cancel_reason, input_tokens, output_tokens, usage_is_estimated | Lifecycle/recovery record; orphaned turns recover to `Interrupted`. |
| `messages` | id, session_id, turn_id, role, occurred_at, sequence, parts_json | Never store auth headers; preserved even after `/compact`. |
| `session_summaries` | id, session_id, source_turn_id, summary_text, covered_until_sequence, provider_id, model_id, created_at | P0 `/compact` non-destructive summaries linked to covered history. |
| `tool_runs` | id, turn_id, tool_name, input_summary, status, started_at, ended_at, result_summary, output_truncated, exit_code | Bounded output/summaries; foreign key to `turns`. |
| `patches` | id, turn_id, status, patch_hash, outcome_summary, created_at, applied_at, reverted_at | Tracks `Proposed`/`Approved`/`Rejected`/`Applied`/`Reverted`/`Stale`/`Failed`. |
| `patch_files` | id, patch_id, relative_path, operation, preimage_hash, postimage_hash, additions, deletions | Child table recording file-level hashes for stale detection and safe `revert_patch`. |
| `approvals` | id, session_id, turn_id, action_kind, target_id, action_hash, payload_json, status, created_at, decided_at | Binds explicit user approval to exact patch/revert/command payload hash. |
| `provider_configs` | id, provider_id, display_name, keychain_ref, default_model_id, enabled, updated_at | Non-secret metadata + OS keychain reference only; no credential column. |
| `model_cache` | provider_id, model_id, display_name, context_window, supports_tools, supports_streaming, is_curated, is_deprecated, fetched_at | Hybrid model catalogue cache for offline resilience and capability gating. |
| `settings` | key, value_json, updated_at | Non-secret preferences only. |
| `schema_migrations` | version, applied_at, checksum | Versioned migration ledger. |

## 3. Relationships

- One project has many sessions (`ON DELETE CASCADE` for app records; never touches user repository files).
- One session has many turns, messages, and `session_summaries` (linked to `covered_until_sequence`).
- One turn has many `tool_runs`, `patches`, and `approvals`.
- Each `patch` has one or more `patch_files` rows capturing `preimage_hash` and `postimage_hash`.
- Tool calls and approvals have stable IDs and exact `action_hash` values for correlation and tamper resistance.
- `provider_configs` and `model_cache` are global non-secret metadata; raw API keys remain strictly in OS credential storage.

## 4. Persistence rules

- Enable `PRAGMA foreign_keys = ON` on every SQLite connection.
- Persist user message and `TurnStatus::Created` before provider network I/O.
- Persist durable event transitions and sequence numbers; deltas may be batched while preserving exact order.
- Persist `tool_runs` start before execution and bounded result/exit code after execution.
- Persist `patches` + `patch_files` proposal before showing approval UI.
- Persist `approvals` decision against exact `action_hash` before executing `apply_patch`, `revert_patch`, or `run_command`.
- Persist `/compact` `session_summaries` without deleting any rows in `messages` or `turns`.
- On graceful shutdown persist `Interrupted`; on startup recover orphaned non-terminal turns cleanly as `Interrupted`.
- Version JSON message parts and event payloads.

## 5. Database configuration

- Use platform app-data directory.
- Use SQLite migrations and a controlled connection/pool strategy.
- Evaluate WAL mode and test backup/restore including WAL/SHM files.
- Configure busy timeout and transaction boundaries.
- Add integrity checks to migration/diagnostic tests.
- Do not cloud-sync the DB in v1.

## 6. Retention and privacy

- **Session deletion semantics (`FR-034`):** Deleting a session removes only application-owned SQLite records (`sessions`, `turns`, `messages`, `session_summaries`, `tool_runs`, `patches`, `patch_files`, `approvals`) inside a transaction and **never deletes or modifies user repository files**.
- Explain clearly that provider requests and `/compact` provider summaries transmit prompt/context to the selected provider.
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
- `session_summaries(session_id, created_at)`
- `turns(session_id, started_at)`
- `tool_runs(turn_id, started_at)`
- `patches(turn_id, created_at)`
- `patch_files(patch_id, relative_path)`
- `approvals(session_id, turn_id, status)`
- `model_cache(provider_id, model_id)`

Confirm using actual query patterns.

## 9. Acceptance tests

Fresh DB creation, migration upgrade, foreign-key cascade/constraint tests, simulated crash/reopen, duplicate event handling, non-destructive `/compact` summary persistence, secret absence in DB, session deletion leaving user project files untouched, and secret scans of DB/backups/diagnostics.
