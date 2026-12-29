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
