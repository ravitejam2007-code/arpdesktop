-- Migration 0004: Persist structured command request metadata, bounded stdout/stderr
-- excerpts, and execution duration on tool_runs for Slice 8 recovery & history.

ALTER TABLE tool_runs ADD COLUMN command_json TEXT;
ALTER TABLE tool_runs ADD COLUMN stdout_excerpt TEXT;
ALTER TABLE tool_runs ADD COLUMN stderr_excerpt TEXT;
ALTER TABLE tool_runs ADD COLUMN duration_ms INTEGER;
