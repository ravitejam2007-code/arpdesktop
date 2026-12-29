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
| `schema_migrations` | version, checksum, applied_at | Monotonic versioned migration ledger. |
| `projects` | id, display_name, selected_path, canonical_path, git_root, created_at, last_opened_at | Local path is sensitive metadata; supports recent projects. |
| `sessions` | id, project_id, title, mode, provider_id, model_id, status, context_refs_json, created_at, updated_at | Foreign key to `projects`; one project per session in v1. |
| `turns` | id, session_id, mode, provider_id, model_id, status, started_at, ended_at, cancel_reason, input_tokens, output_tokens, usage_is_estimated, error_code | Lifecycle/recovery record; orphaned turns recover to `Interrupted`. |
| `messages` | id, session_id, turn_id, role, sequence, parts_json, occurred_at | Never store auth headers; preserved even after `/compact`. |
| `session_summaries` | id, session_id, source_turn_id, summary_text, covered_until_sequence, provider_id, model_id, created_at | P0 `/compact` non-destructive summaries linked to covered history. |
| `tool_runs` | id, turn_id, tool_name, input_summary, status, started_at, ended_at, result_summary, output_truncated, exit_code, error_code | Bounded output/summaries; foreign key to `turns`. |
| `patches` | id, turn_id, status, patch_hash, outcome_summary, created_at, applied_at, reverted_at | Tracks `Proposed`/`AwaitingApproval`/`Approved`/`Rejected`/`Applied`/`Reverted`/`Stale`/`Failed`. |
| `patch_files` | id, patch_id, relative_path, operation, unified_diff, preimage_hash, postimage_hash, additions, deletions | Child table recording file-level hashes for stale detection and safe `revert_patch`. |
| `approvals` | id, session_id, turn_id, action_kind, target_id, action_hash, payload_json, status, created_at, decided_at | Binds explicit user approval to exact patch/revert/command payload SHA-256 hash. |
| `provider_configs` | id, provider_id, display_name, keychain_ref, default_model_id, enabled, updated_at | Non-secret metadata + Windows Credential Manager reference only; zero credential columns. |
| `model_cache` | provider_id, model_id, display_name, context_window, supports_tools, supports_streaming, is_curated, is_deprecated, fetched_at | Hybrid model catalogue cache for offline resilience and capability gating. |
| `settings` | key, value_json, updated_at | Non-secret preferences only. |

### Concrete Migration DDL (`migrations/0001_initial.sql`)

```sql
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS schema_migrations (
    version     INTEGER PRIMARY KEY,
    checksum    TEXT NOT NULL,
    applied_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS projects (
    id              TEXT PRIMARY KEY,
    display_name    TEXT NOT NULL,
    selected_path   TEXT NOT NULL,
    canonical_path  TEXT NOT NULL UNIQUE,
    git_root        TEXT,
    created_at      TEXT NOT NULL,
    last_opened_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions (
    id                TEXT PRIMARY KEY,
    project_id        TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title             TEXT NOT NULL,
    mode              TEXT NOT NULL CHECK (mode IN ('plan', 'build')),
    provider_id       TEXT NOT NULL CHECK (provider_id IN ('fake', 'anthropic', 'openrouter', 'openai', 'google')),
    model_id          TEXT NOT NULL,
    status            TEXT NOT NULL CHECK (status IN ('ready', 'working', 'needs_approval', 'interrupted', 'failed')),
    context_refs_json TEXT NOT NULL DEFAULT '[]',
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS turns (
    id                 TEXT PRIMARY KEY,
    session_id         TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    mode               TEXT NOT NULL CHECK (mode IN ('plan', 'build')),
    provider_id        TEXT NOT NULL CHECK (provider_id IN ('fake', 'anthropic', 'openrouter', 'openai', 'google')),
    model_id           TEXT NOT NULL,
    status             TEXT NOT NULL CHECK (status IN (
        'created', 'validating', 'streaming', 'tool_pending', 'tool_running',
        'waiting_approval', 'completed', 'cancelled', 'interrupted', 'failed'
    )),
    started_at         TEXT NOT NULL,
    ended_at           TEXT,
    cancel_reason      TEXT,
    input_tokens       INTEGER CHECK (input_tokens IS NULL OR input_tokens >= 0),
    output_tokens      INTEGER CHECK (output_tokens IS NULL OR output_tokens >= 0),
    usage_is_estimated INTEGER NOT NULL DEFAULT 0 CHECK (usage_is_estimated IN (0, 1)),
    error_code         TEXT
);

CREATE TABLE IF NOT EXISTS messages (
    id          TEXT PRIMARY KEY,
    session_id  TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    turn_id     TEXT REFERENCES turns(id) ON DELETE SET NULL,
    role        TEXT NOT NULL CHECK (role IN ('user', 'assistant', 'system')),
    sequence    INTEGER NOT NULL CHECK (sequence >= 0),
    parts_json  TEXT NOT NULL,
    occurred_at TEXT NOT NULL,
    UNIQUE (session_id, sequence)
);

CREATE TABLE IF NOT EXISTS session_summaries (
    id                      TEXT PRIMARY KEY,
    session_id              TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    source_turn_id          TEXT REFERENCES turns(id) ON DELETE SET NULL,
    summary_text            TEXT NOT NULL,
    covered_until_sequence  INTEGER NOT NULL CHECK (covered_until_sequence >= 0),
    provider_id             TEXT CHECK (provider_id IS NULL OR provider_id IN ('fake', 'anthropic', 'openrouter', 'openai', 'google')),
    model_id                TEXT,
    created_at              TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tool_runs (
    id               TEXT PRIMARY KEY,
    turn_id          TEXT NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
    tool_name        TEXT NOT NULL,
    input_summary    TEXT NOT NULL,
    status           TEXT NOT NULL CHECK (status IN (
        'requested', 'schema_validated', 'denied', 'awaiting_approval',
        'approved', 'running', 'succeeded', 'failed', 'cancelled'
    )),
    started_at       TEXT NOT NULL,
    ended_at         TEXT,
    result_summary   TEXT,
    output_truncated INTEGER NOT NULL DEFAULT 0 CHECK (output_truncated IN (0, 1)),
    exit_code        INTEGER,
    error_code       TEXT
);

CREATE TABLE IF NOT EXISTS patches (
    id              TEXT PRIMARY KEY,
    turn_id         TEXT NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
    status          TEXT NOT NULL CHECK (status IN (
        'proposed', 'awaiting_approval', 'approved', 'rejected',
        'applied', 'reverted', 'stale', 'failed'
    )),
    patch_hash      TEXT NOT NULL,
    outcome_summary TEXT,
    created_at      TEXT NOT NULL,
    applied_at      TEXT,
    reverted_at     TEXT
);

CREATE TABLE IF NOT EXISTS patch_files (
    id              TEXT PRIMARY KEY,
    patch_id        TEXT NOT NULL REFERENCES patches(id) ON DELETE CASCADE,
    relative_path   TEXT NOT NULL,
    operation       TEXT NOT NULL CHECK (operation IN ('create', 'modify', 'delete')),
    unified_diff    TEXT NOT NULL,
    preimage_hash   TEXT,
    postimage_hash  TEXT,
    additions       INTEGER NOT NULL DEFAULT 0 CHECK (additions >= 0),
    deletions       INTEGER NOT NULL DEFAULT 0 CHECK (deletions >= 0),
    UNIQUE (patch_id, relative_path)
);

CREATE TABLE IF NOT EXISTS approvals (
    id           TEXT PRIMARY KEY,
    session_id   TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    turn_id      TEXT NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
    action_kind  TEXT NOT NULL CHECK (action_kind IN ('apply_patch', 'revert_patch', 'run_command')),
    target_id    TEXT NOT NULL,
    action_hash  TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    status       TEXT NOT NULL CHECK (status IN ('pending', 'approved', 'rejected', 'stale', 'cancelled')),
    created_at   TEXT NOT NULL,
    decided_at   TEXT
);

CREATE TABLE IF NOT EXISTS provider_configs (
    id               TEXT PRIMARY KEY,
    provider_id      TEXT NOT NULL UNIQUE CHECK (provider_id IN ('fake', 'anthropic', 'openrouter', 'openai', 'google')),
    display_name     TEXT NOT NULL,
    keychain_ref     TEXT,
    default_model_id TEXT,
    enabled          INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    updated_at       TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS model_cache (
    provider_id        TEXT NOT NULL CHECK (provider_id IN ('fake', 'anthropic', 'openrouter', 'openai', 'google')),
    model_id           TEXT NOT NULL,
    display_name       TEXT NOT NULL,
    context_window     INTEGER CHECK (context_window IS NULL OR context_window > 0),
    supports_tools     INTEGER NOT NULL DEFAULT 0 CHECK (supports_tools IN (0, 1)),
    supports_streaming INTEGER NOT NULL DEFAULT 1 CHECK (supports_streaming IN (0, 1)),
    is_curated         INTEGER NOT NULL DEFAULT 0 CHECK (is_curated IN (0, 1)),
    is_deprecated      INTEGER NOT NULL DEFAULT 0 CHECK (is_deprecated IN (0, 1)),
    fetched_at         TEXT NOT NULL,
    PRIMARY KEY (provider_id, model_id)
);

CREATE TABLE IF NOT EXISTS settings (
    key        TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sessions_project_updated
    ON sessions(project_id, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_messages_session_seq
    ON messages(session_id, sequence ASC);
CREATE INDEX IF NOT EXISTS idx_session_summaries_session_created
    ON session_summaries(session_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_turns_session_started
    ON turns(session_id, started_at DESC);
CREATE INDEX IF NOT EXISTS idx_tool_runs_turn_started
    ON tool_runs(turn_id, started_at ASC);
CREATE INDEX IF NOT EXISTS idx_patches_turn_created
    ON patches(turn_id, created_at ASC);
CREATE INDEX IF NOT EXISTS idx_patch_files_patch_path
    ON patch_files(patch_id, relative_path);
CREATE INDEX IF NOT EXISTS idx_approvals_session_turn_status
    ON approvals(session_id, turn_id, status);
```

### Migration v0002 (`0002_provider_catalogue_metadata.sql` — Slice 3)
Preserves `0001_initial.sql` verbatim (checksum verified on every boot) and extends non-secret BYOK and hybrid catalogue metadata:
- `provider_configs`: adds `validation_status` (`not_configured`..`unknown_error`), `validation_message`, and `validated_at`; initializes `fake` (`FakeProvider (Offline Test)`, `validated`), `anthropic`, `openrouter`, `openai`, and `google` rows without raw secrets.
- `model_cache`: adds `supports_vision`, `supports_reasoning`, `discovery_source` (`curated` | `live` | `hybrid`), and `is_available`.
- Multi-version runner (`storage/mod.rs`) applies migrations `1..=2` atomically, verifies SHA-256 checksums across reopens, and preserves existing `settings` (`selected_provider`, `selected_model_by_provider`, `active_project_id`).

### Transaction Boundaries & Connection Configuration
- Every connection opens with `PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA busy_timeout = 5000;`.
- All multi-table writes (`session_delete`, `turn_start`, `patch_propose`, `approval_resolve`, `startup_orphan_recovery`) execute inside explicit `BEGIN IMMEDIATE` SQLite transactions and commit before awaiting network or process I/O.
- `session_delete` executes `DELETE FROM sessions WHERE id = ?1` inside a transaction (`ON DELETE CASCADE` removes `turns`, `messages`, `session_summaries`, `tool_runs`, `patches`, `patch_files`, `approvals` for that session) and never touches user repository files.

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
