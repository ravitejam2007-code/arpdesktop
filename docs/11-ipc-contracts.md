# 11 — Frontend / Backend IPC Contracts

## 1. Contract rules

- Tauri commands are request/response operations; Tauri events carry streaming/progress.
- Every payload is typed and versioned.
- Rust is authoritative for validation and permission.
- Synchronise Rust/TypeScript contracts through code generation if stable; otherwise maintain shared serialisation fixtures and contract tests.
- Never return raw keys, broad filesystem capability or arbitrary process handle to frontend.

## 2. Proposed command catalogue

| Command | Request | Response |
|---|---|---|
| `project_open` | Picker request/options | Project ID, display name/path label, Git summary. |
| `project_get_active` | None | Active project summary or null. |
| `project_close` | Project ID | Closed state. |
| `project_get_git_status` | Project ID | Branch, status, changed-file counts, repo availability. |
| `session_create` | Project, mode, provider, model, optional title | Session ID and snapshot. |
| `session_list` | Optional project ID + pagination | Session summaries. |
| `session_get` | Session ID | Snapshot or paged history. |
| `session_send_message` | Session ID, text, context refs, mode/provider/model | Turn ID and accepted state. |
| `session_cancel_turn` | Session and turn IDs | Cancellation accepted/current status. |
| `provider_list` | None | Provider configured-state metadata. |
| `provider_save_credential` | Provider ID + credential value | Saved status + secure-store reference, never key. |
| `provider_delete_credential` | Provider ID | Removed status. |
| `provider_test_connection` | Provider ID | Typed connection result. |
| `provider_list_models` | Provider ID | Model IDs and capabilities. |
| `context_search` | Project ID, query, filters | Bounded candidate list. |
| `context_resolve` | Project ID, context refs | Validated reference metadata. |
| `approval_resolve` | Approval ID, decision | Updated action state. |
| `diff_get` | Session and/or patch ID | File-level diff metadata/content. |
| `patch_apply` | Patch ID + approval reference | Applied/stale/failed result. |
| `patch_reject` | Patch ID | Rejected state. |
| `settings_get` | None | Non-secret settings. |
| `settings_update` | Typed settings patch | Saved settings. |
| `diagnostics_export` | Explicitly confirmed options | Archive path + contents summary. |

Finalise names and payload fields before implementation. Do not expose generic `fs_read_any_path` or `run_arbitrary_shell` APIs.

## 3. Event envelope

All events have a versioned envelope:

```json
{
  "schema_version": 1,
  "event_id": "stable-event-id",
  "session_id": "session-id",
  "turn_id": "turn-id",
  "sequence": 12,
  "occurred_at": "2026-12-25T11:00:00+05:30",
  "kind": "assistant.delta",
  "payload": {}
}
```

Values are illustrative; use generated IDs and RFC 3339 timestamps.

## 4. Event catalogue

| Event | Purpose |
|---|---|
| `session.status_changed` | Ready/working/approval/error/interrupted/completed. |
| `turn.started` | New agent turn begins. |
| `assistant.delta` | Incremental assistant text. |
| `assistant.completed` | Complete assistant message/final marker. |
| `tool.started` | Tool accepted and starts. |
| `tool.progress` | Progress phase/byte count. |
| `tool.completed` | Tool success and bounded result. |
| `tool.failed` | Tool failure with safe typed error. |
| `approval.required` | User decision needed. |
| `patch.proposed` | Patch ready for review. |
| `patch.applied` | Patch applied. |
| `patch.rejected` | Patch rejected. |
| `patch.stale` | Target changed since proposal. |
| `usage.updated` | Provider-reported or estimated usage. |
| `turn.completed` | Turn ended normally. |
| `turn.interrupted` | User/app cancellation. |
| `turn.failed` | Terminal failure. |

## 5. Ordering and recovery

- `sequence` is monotonic per turn; `event_id` is unique/idempotent.
- Frontend ignores duplicates.
- Sequence gap triggers snapshot refresh via `session_get`.
- Persist durable events/state before emitting success where feasible.
- If persistence fails, do not report completed success.
- In-memory event delivery is not the only record of tool outcomes.

## 6. Error contract

```json
{
  "code": "permission_denied",
  "message": "This action is not allowed in Plan mode.",
  "correlation_id": "correlation-id",
  "retryable": false,
  "details": {"action": "apply_patch"}
}
```

Do not expose secrets, provider headers, full environment variables or unsafe internal paths.

## 7. Domain types

```text
AgentMode = Plan | Build
SessionStatus = Ready | Working | NeedsApproval | Interrupted | Failed
TurnStatus = Created | Validating | Streaming | WaitingApproval | Completed | Cancelled | Interrupted | Failed
ToolStatus = Requested | AwaitingApproval | Running | Succeeded | Failed | Cancelled | Denied
PatchStatus = Proposed | AwaitingApproval | Approved | Rejected | Applied | Stale | Failed
ProviderId = Anthropic | OpenRouter | OpenAI | Google | Custom (future, gated)
```

Use exhaustive enums; reject unknown critical state values. Add forward compatibility only where safe.

## 8. Contract tests

Rust serialisation fixtures for every command/event; TypeScript runtime validation; unknown enum/missing field; duplicate/out-of-order events; error redaction; version migration; fuzz malformed tool-call/IPC payloads where feasible.
