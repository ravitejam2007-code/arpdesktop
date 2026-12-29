-- Versioned Migration 2: Track provider credential validation states and hybrid model capabilities.
-- Preserves 0001_initial.sql verbatim and stores zero raw API credentials.

ALTER TABLE provider_configs
    ADD COLUMN validation_status TEXT NOT NULL DEFAULT 'not_configured'
    CHECK (validation_status IN (
        'not_configured',
        'credential_saved',
        'not_yet_validated',
        'validating',
        'validated',
        'authentication_failed',
        'rate_limited',
        'insufficient_credits',
        'network_unavailable',
        'provider_unavailable',
        'unknown_error'
    ));

ALTER TABLE provider_configs
    ADD COLUMN validation_message TEXT;

ALTER TABLE provider_configs
    ADD COLUMN validated_at TEXT;

ALTER TABLE model_cache
    ADD COLUMN discovery_source TEXT NOT NULL DEFAULT 'curated'
    CHECK (discovery_source IN ('curated', 'live', 'hybrid'));

ALTER TABLE model_cache
    ADD COLUMN supports_vision INTEGER
    CHECK (supports_vision IS NULL OR supports_vision IN (0, 1));

ALTER TABLE model_cache
    ADD COLUMN supports_structured_outputs INTEGER
    CHECK (supports_structured_outputs IS NULL OR supports_structured_outputs IN (0, 1));

ALTER TABLE model_cache
    ADD COLUMN supports_reasoning INTEGER
    CHECK (supports_reasoning IS NULL OR supports_reasoning IN (0, 1));

ALTER TABLE model_cache
    ADD COLUMN is_available INTEGER NOT NULL DEFAULT 1
    CHECK (is_available IN (0, 1));
