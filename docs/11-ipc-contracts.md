# 11 — Frontend / Backend IPC Contracts

## 1. Contract rules and serialization conventions

- Tauri commands are request/response operations; Tauri events carry streaming/progress.
- **Wire Serialization Convention:** All Rust request/response structs, event envelopes, error envelopes, and tagged enums use `#[serde(rename_all = "snake_case")]` (with `#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]` for discriminated unions). Timestamps use RFC 3339 strings (`YYYY-MM-DDTHH:MM:SS.sssZ`), and entity IDs use opaque UUID strings.
- Rust is authoritative for validation and permission.
- **Contract Synchronization Strategy:** Maintain Rust domain/IPC definitions alongside canonical TypeScript types in `apps/desktop/src/types/ipc.ts` and thin wrappers in `apps/desktop/src/ipc/`. Every command request/response, event payload, and error code must pass golden JSON fixture round-trip tests in both `cargo test` and Vitest runtime validation.
- Never return raw keys, broad filesystem capability or arbitrary process handle to frontend.

## 2. Reconciled command catalogue (`29` commands)

> **Stage 1 Reconciliation (2026-12-29):** Expanded from the original `23`-command baseline to `29` typed commands by adding `session_rename`, `session_delete`, `session_set_mode`, `session_set_model`, `session_compact`, and `patch_revert`, plus typed `approval_resolve` action-hash discrimination (`apply_patch`, `revert_patch`, `run_command`).
>
> **Slice 2–5 Registered Status (2026-12-29):** `22` of the `29` contract commands (`project_open`, `project_get_active`, `project_close`, `project_get_git_status`, `session_create`, `session_list`, `session_get`, `session_rename`, `session_delete`, `session_send_message`, `session_cancel_turn`, `session_set_mode`, `session_set_model`, `provider_list`, `provider_save_credential`, `provider_delete_credential`, `provider_test_connection`, `provider_list_models`, `context_search`, `context_resolve`, `settings_get`, `settings_update`) plus `3` Slice 5 read-only workspace commands (`workspace_list_dir`, `workspace_read_file`, `workspace_search_content`) and `2` Stage 3 diagnostic commands (`foundation_health_check`, `foundation_trigger_roundtrip_event`) are implemented and registered, verified against `fixtures/contracts/{project_open,provider_list,provider_models,session_snapshot,context_search,context_resolve}.json`. The remaining `7` contract commands (`session_compact`, `approval_resolve`, `diff_get`, `patch_*`, `diagnostics_export`) stay unregistered until Slices 6–8.

| Command | Request | Response |
|---|---|---|
| `project_open` *(Implemented — Slice 2)* | `{ selectedPath }` (validated directory string) | `ProjectOpenResponse` (`project`, `git_status`, `recent_projects`). |
| `project_get_active` *(Implemented — Slice 2)* | None | `ActiveProjectResponse` (`active_project`, `git_status`, `accessibility_error`, `recent_projects`). |
| `project_close` *(Implemented — Slice 2)* | `{ projectId }` | `ActiveProjectResponse` (`active_project: null`, `git_status: null`, preserved `recent_projects`). |
| `project_get_git_status` *(Implemented — Slice 2)* | `{ projectId }` | `GitStatusSummary` (branch/detached HEAD, staged/unstaged/untracked/conflicted counts, availability). |
| `session_create` | Project ID, mode, provider, model, optional title | Session ID and full snapshot. |
| `session_list` | Optional project ID + pagination | Session summaries ordered by `updated_at`. |
| `session_get` | Session ID | Full session snapshot (messages, latest `/compact` summary, turns, patches, approvals). |
| `session_rename` | Session ID + validated title | Updated session summary. |
| `session_delete` | Session ID | Deleted status (removes SQLite session records only; never user project files). |
| `session_send_message` | Session ID, text, context refs, mode/provider/model | Turn ID and accepted state (persists user turn before provider call). |
| `session_cancel_turn` | Session ID, Turn ID | Cancellation accepted/current status (cancels provider stream and child processes). |
| `session_set_mode` | Session ID, `AgentMode` (`Plan` \| `Build`) | Updated mode persisted atomically; rejects mid-turn race conditions. |
| `session_set_model` | Session ID, `ProviderId`, `model_id` | Updated active session provider/model validated against hybrid catalogue. |
| `session_compact` | Session ID | Stored non-destructive summary record (`session_summaries`) + usage/cloud notice. |
| `provider_list` *(Implemented — Slice 3)* | None | `ProviderListResponse` (`providers`, `selected_provider`, `selected_models_by_provider`, `credential_store_backend` — never raw credentials). |
| `provider_save_credential` *(Implemented — Slice 3)* | `{ providerId, apiKey }` (transient) | `ProviderConfigSummary` (masked `wincred:` reference, resets validation to `credential_saved`, never raw key). |
| `provider_delete_credential` *(Implemented — Slice 3)* | `{ providerId }` | `ProviderConfigSummary` (clears OS credential and SQLite metadata ref cleanly). |
| `provider_test_connection` *(Implemented — Slice 3)* | `{ providerId }` | `ProviderTestResponse` (`provider`, `checked_at` — normalized auth/credit/rate-limit/network status). |
| `provider_list_models` *(Implemented — Slice 3)* | `{ providerId, forceRefresh? }` | `ProviderCatalogueResponse` (hybrid curated + cached/live model IDs, context windows, and capabilities). |
| `context_search` | Project ID, query, filters | Bounded candidate files/dirs with exclusion reasons. |
| `context_resolve` | Project ID, context refs | Validated reference metadata + version hashes. |
| `approval_resolve` | `approval_id`, `action_hash`, decision (`Approve` \| `Reject`) | Updated approval + executed/rejected action state (`apply_patch`, `revert_patch`, or `run_command`). |
| `diff_get` | Project ID, optional Session ID and/or Patch ID | File-level Git workspace diff and/or app-tracked patch diff metadata/content. |
| `patch_apply` | `patch_id`, `approval_id`, `action_hash` | `Applied` / `Stale` / `Failed` result after preimage hash recheck. |
| `patch_reject` | `patch_id` | `Rejected` state. |
| `patch_revert` | `patch_id`, `approval_id`, `action_hash` | `Reverted` / `Stale` / `Failed` result after postimage hash recheck. |
| `settings_get` *(Implemented — Slice 3)* | None | `AppSettingsSummary` (`selected_provider`, `selected_models_by_provider`, `active_project_id`, `updated_at`). |
| `settings_update` *(Implemented — Slice 3)* | `{ patch }` (`SettingsUpdatePatch`) | `AppSettingsSummary` (validated non-secret settings). |
| `diagnostics_export` | Explicitly confirmed options | Redacted archive path + inspectable contents summary. |

Do not expose generic `fs_read_any_path` or `run_arbitrary_shell` APIs. `patch_apply`, `patch_revert`, and `run_command` execution require a valid persisted `approval_id` + matching `action_hash` in `Build` mode (`Plan` mode rejects them with `permission_denied`).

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

## 4. Reconciled event catalogue (`22` events)

| Event | Purpose |
|---|---|
| `session.status_changed` | Emits `SessionStatus` (`Ready`, `Working`, `NeedsApproval`, `Interrupted`, `Failed`) and active `AgentMode`. |
| `session.compacted` | New non-destructive P0 `/compact` summary stored (`summary_id`, `covered_until_sequence`, summary text). |
| `turn.started` | New agent turn begins (`turn_id`, `mode`, `provider_id`, `model_id`). |
| `assistant.delta` | Incremental assistant text chunk. |
| `assistant.completed` | Complete assistant message/final marker. |
| `tool.requested` | Tool call parsed and schema-validated from assistant response. |
| `tool.started` | Authorized tool begins executing. |
| `tool.progress` | Execution progress phase, bounded stdout/stderr stream chunk, or byte count. |
| `tool.completed` | Tool success, duration, exit code (if command), and bounded result. |
| `tool.failed` | Tool failure or denial with safe typed error. |
| `approval.required` | Discriminated approval prompt (`approval_id`, `action_hash`, kind: `ApplyPatch` \| `RevertPatch` \| `RunCommand`, plus file diff summary or exact `executable`, `args`, `cwd`, `timeout_ms`). |
| `approval.resolved` | Approval decision recorded (`approval_id`, `decision`, `action_hash`). |
| `patch.proposed` | Structured patch ready for review (`patch_id`, `patch_hash`, file list, additions/deletions). |
| `patch.applied` | Patch applied cleanly after preimage check. |
| `patch.rejected` | Patch rejected by user. |
| `patch.reverted` | App-tracked applied patch safely reverted after postimage check. |
| `patch.stale` | Target file(s) changed concurrently since proposal or apply; blocked overwrite. |
| `usage.updated` | Provider-reported or clearly flagged locally estimated token usage. |
| `turn.completed` | Turn ended normally with final summary. |
| `turn.cancelled` | Explicit user cancellation (`session_cancel_turn`). |
| `turn.interrupted` | App shutdown/restart recovery interruption preserving partial state. |
| `turn.failed` | Terminal turn failure with typed error envelope. |

## 5. Ordering and recovery

- `sequence` is monotonic per turn; `event_id` is unique/idempotent.
- Frontend reducer ignores duplicate `event_id`s, rejects cross-session events, and ignores events targeting already terminal turns.
- Sequence gap triggers snapshot refresh via `session_get`.
- Persist durable events/state before emitting completion success.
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

Standardized error `code` categories: `invalid_input`, `not_found`, `permission_denied`, `missing_credential`, `provider_auth`, `provider_rate_limit`, `provider_unavailable`, `malformed_provider_response`, `context_limit_exceeded`, `tool_failure`, `timeout`, `cancelled`, `patch_conflict`, `stale_patch`, `stale_approval`, `git_error`, `storage_error`, `internal_error`. Never expose raw secrets, auth headers, full environment variables, or unsafe internal paths.

## 7. Domain types (unified across Rust, SQLite & TypeScript)

```text
AgentMode      = Plan | Build
SessionStatus  = Ready | Working | NeedsApproval | Interrupted | Failed
TurnStatus     = Created | Validating | Streaming | ToolPending | ToolRunning | WaitingApproval | Completed | Cancelled | Interrupted | Failed
ToolStatus     = Requested | SchemaValidated | Denied | AwaitingApproval | Approved | Running | Succeeded | Failed | Cancelled
ApprovalStatus = Pending | Approved | Rejected | Stale | Cancelled
PatchStatus    = Proposed | AwaitingApproval | Approved | Rejected | Applied | Reverted | Stale | Failed
ProviderId     = Fake | Anthropic | OpenRouter | OpenAI | Google
ApprovalKind   = ApplyPatch | RevertPatch | RunCommand
```

`ProviderId::Fake` is enabled only for development/test suites and clearly labeled; never treat mock provider data as production AI behavior. Use exhaustive enums; reject unknown critical state values. See [01-product-requirements.md](01-product-requirements.md) § 4 for the exact mapping from backend enums to the 9 user-facing UI states.

### Canonical Rust & TypeScript Wire Contracts

```rust
// Rust wire structs/enums (serde(rename_all = "snake_case"))
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AgentMode { Plan, Build }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProviderId { Fake, Anthropic, Openrouter, Openai, Google }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision { Approve, Reject }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "details", rename_all = "snake_case")]
pub enum ApprovalPayload {
    ApplyPatch { patch_id: String, files: Vec<PatchFileSummary> },
    RevertPatch { patch_id: String, files: Vec<PatchFileSummary> },
    RunCommand { executable: String, args: Vec<String>, cwd: String, timeout_ms: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventEnvelope<T> {
    pub schema_version: u16,
    pub event_id: String,
    pub session_id: String,
    pub turn_id: Option<String>,
    pub sequence: u64,
    pub occurred_at: String,
    pub kind: String,
    pub payload: T,
}
```

```typescript
// TypeScript contracts (apps/desktop/src/types/ipc.ts)
export type AgentMode = "plan" | "build";
export type ProviderId = "fake" | "anthropic" | "openrouter" | "openai" | "google";
export type SessionStatus = "ready" | "working" | "needs_approval" | "interrupted" | "failed";
export type TurnStatus =
  | "created" | "validating" | "streaming" | "tool_pending" | "tool_running"
  | "waiting_approval" | "completed" | "cancelled" | "interrupted" | "failed";
export type ToolStatus =
  | "requested" | "schema_validated" | "denied" | "awaiting_approval"
  | "approved" | "running" | "succeeded" | "failed" | "cancelled";
export type PatchStatus =
  | "proposed" | "awaiting_approval" | "approved" | "rejected"
  | "applied" | "reverted" | "stale" | "failed";

export type ApprovalDetails =
  | { kind: "apply_patch"; details: { patch_id: string; files: PatchFileSummary[] } }
  | { kind: "revert_patch"; details: { patch_id: string; files: PatchFileSummary[] } }
  | { kind: "run_command"; details: { executable: string; args: string[]; cwd: string; timeout_ms: number } };

export interface EventEnvelope<K extends string = string, P = unknown> {
  schema_version: number;
  event_id: string;
  session_id: string;
  turn_id: string | null;
  sequence: number;
  occurred_at: string;
  kind: K;
  payload: P;
}
```

## 8. Contract tests

Rust serialisation fixtures for every command/event; TypeScript runtime validation; unknown enum/missing field; duplicate/out-of-order events; error redaction; version migration; fuzz malformed tool-call/IPC payloads where feasible.
