/**
 * Synchronized TypeScript IPC and domain contracts matching `docs/11-ipc-contracts.md`
 * and `apps/desktop/src-tauri/src/{domain.rs, errors/mod.rs, events/mod.rs}`.
 */

export type AgentMode = "plan" | "build";

export type SessionStatus = "ready" | "working" | "needs_approval" | "interrupted" | "failed";

export type TurnStatus =
  | "created"
  | "validating"
  | "streaming"
  | "tool_pending"
  | "tool_running"
  | "waiting_approval"
  | "completed"
  | "cancelled"
  | "interrupted"
  | "failed";

export type ToolStatus =
  | "requested"
  | "schema_validated"
  | "denied"
  | "awaiting_approval"
  | "approved"
  | "running"
  | "succeeded"
  | "failed"
  | "cancelled";

export type ApprovalStatus = "pending" | "approved" | "rejected" | "stale" | "cancelled";

export type PatchStatus =
  | "proposed"
  | "awaiting_approval"
  | "approved"
  | "rejected"
  | "applied"
  | "reverted"
  | "stale"
  | "failed";

export type ProviderId = "fake" | "anthropic" | "openrouter" | "openai" | "google";

export type ApprovalKind = "apply_patch" | "revert_patch" | "run_command";

export type ApprovalDecision = "approve" | "reject";

export type PatchOperation = "create" | "modify" | "delete";

export type ErrorCode =
  | "invalid_input"
  | "not_found"
  | "permission_denied"
  | "missing_credential"
  | "provider_auth"
  | "provider_rate_limit"
  | "provider_unavailable"
  | "malformed_provider_response"
  | "context_limit_exceeded"
  | "tool_failure"
  | "timeout"
  | "cancelled"
  | "patch_conflict"
  | "stale_patch"
  | "stale_approval"
  | "git_error"
  | "storage_error"
  | "internal_error";

export interface ErrorEnvelope {
  code: ErrorCode;
  message: string;
  correlation_id: string;
  retryable: boolean;
  details?: Record<string, unknown> | undefined;
}

export interface PatchFileSummary {
  relative_path: string;
  operation: PatchOperation;
  additions: number;
  deletions: number;
}

export type ApprovalDetails =
  | { kind: "apply_patch"; details: { patch_id: string; files: PatchFileSummary[] } }
  | { kind: "revert_patch"; details: { patch_id: string; files: PatchFileSummary[] } }
  | {
      kind: "run_command";
      details: { executable: string; args: string[]; cwd: string; timeout_ms: number };
    };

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

export interface DbVerificationSummary {
  db_path: string;
  migration_version: number;
  table_count: number;
  index_count: number;
  foreign_keys_enabled: boolean;
  journal_mode: string;
  integrity_ok: boolean;
  recovered_orphaned_turns: number;
}

export interface SecurityPostureSummary {
  least_privilege_capabilities: boolean;
  csp_configured: boolean;
  redacted_logging_enabled: boolean;
  credential_architecture: string;
}

export interface FoundationHealthReport {
  app_name: string;
  app_version: string;
  target_os: string;
  backend_ready: boolean;
  sqlite: DbVerificationSummary;
  fake_provider_ready: boolean;
  fake_provider_message: string;
  implemented_commands: string[];
  planned_command_count: number;
  planned_event_count: number;
  security: SecurityPostureSummary;
}

export interface FoundationRoundtripPayload {
  label: string;
  message: string;
  backend_component: string;
}

export type GitAvailability = "repository" | "not_a_git_repository" | "git_unavailable";

export interface GitStatusSummary {
  availability: GitAvailability;
  git_root: string | null;
  branch: string | null;
  is_detached: boolean;
  is_clean: boolean;
  staged_count: number;
  unstaged_count: number;
  untracked_count: number;
  conflicted_count: number;
  changed_count: number;
  error_message: string | null;
}

export interface ProjectSummary {
  id: string;
  display_name: string;
  selected_path: string;
  canonical_path: string;
  git_root: string | null;
  created_at: string;
  last_opened_at: string;
}

export interface ProjectOpenResponse {
  project: ProjectSummary;
  git_status: GitStatusSummary;
  recent_projects: ProjectSummary[];
}

export interface ActiveProjectResponse {
  active_project: ProjectSummary | null;
  git_status: GitStatusSummary | null;
  accessibility_error: string | null;
  recent_projects: ProjectSummary[];
}

export type ProviderConnectionState =
  | "not_configured"
  | "credential_saved"
  | "not_yet_validated"
  | "validating"
  | "validated"
  | "authentication_failed"
  | "rate_limited"
  | "insufficient_credits"
  | "network_unavailable"
  | "provider_unavailable"
  | "unknown_error";

export type ModelDiscoverySource = "curated" | "live" | "hybrid";

export interface ModelInfo {
  provider_id: ProviderId;
  model_id: string;
  display_name: string;
  context_window: number | null;
  supports_tools: boolean;
  supports_streaming: boolean;
  supports_vision: boolean | null;
  supports_structured_outputs: boolean | null;
  supports_reasoning: boolean | null;
  discovery_source: ModelDiscoverySource;
  is_deprecated: boolean;
  is_available: boolean;
}

export interface ProviderCapabilitiesSummary {
  supports_live_model_discovery: boolean;
  supports_tool_calling: boolean;
  supports_streaming: boolean;
  requires_credential: boolean;
  is_test_only: boolean;
  discovery_note: string;
  privacy_disclosure: string;
}

export interface ProviderConfigSummary {
  provider_id: ProviderId;
  display_name: string;
  has_credential: boolean;
  keychain_ref: string | null;
  default_model_id: string | null;
  enabled: boolean;
  validation_status: ProviderConnectionState;
  validation_message: string | null;
  validated_at: string | null;
  updated_at: string;
  capabilities: ProviderCapabilitiesSummary;
}

export interface AppSettings {
  selected_provider: ProviderId;
  selected_model_id: string;
  selected_models_by_provider: Record<string, string>;
}

export interface SettingsUpdatePatch {
  selected_provider?: ProviderId;
  selected_model_id?: string;
}

export interface ProviderSelectionResponse {
  providers: ProviderConfigSummary[];
  settings: AppSettings;
  credential_store_backend: string;
}

export interface ConnectionStatus {
  ok: boolean;
  provider_id: ProviderId;
  state: ProviderConnectionState;
  message: string;
}

export interface ProviderTestResponse {
  status: ConnectionStatus;
  provider: ProviderConfigSummary;
}

export interface ProviderCatalogueResponse {
  provider_id: ProviderId;
  models: ModelInfo[];
  cache_source: string;
  last_fetched_at: string | null;
  discovery_note: string;
}

export const FOUNDATION_EVENT_CHANNEL = "arpcode://foundation-event" as const;

/** Planned 29 v1 commands (`docs/11-ipc-contracts.md`). Not registered until their vertical slice lands. */
export const PLANNED_IPC_COMMANDS = [
  "project_open",
  "project_get_active",
  "project_close",
  "project_get_git_status",
  "session_create",
  "session_list",
  "session_get",
  "session_rename",
  "session_delete",
  "session_send_message",
  "session_cancel_turn",
  "session_set_mode",
  "session_set_model",
  "session_compact",
  "provider_list",
  "provider_save_credential",
  "provider_delete_credential",
  "provider_test_connection",
  "provider_list_models",
  "context_search",
  "context_resolve",
  "approval_resolve",
  "diff_get",
  "patch_apply",
  "patch_reject",
  "patch_revert",
  "settings_get",
  "settings_update",
  "diagnostics_export",
] as const;

/** Planned 22 v1 streaming events (`docs/11-ipc-contracts.md`). */
export const PLANNED_EVENT_KINDS = [
  "session.status_changed",
  "session.compacted",
  "turn.started",
  "assistant.delta",
  "assistant.completed",
  "tool.requested",
  "tool.started",
  "tool.progress",
  "tool.completed",
  "tool.failed",
  "approval.required",
  "approval.resolved",
  "patch.proposed",
  "patch.applied",
  "patch.rejected",
  "patch.reverted",
  "patch.stale",
  "usage.updated",
  "turn.completed",
  "turn.cancelled",
  "turn.interrupted",
  "turn.failed",
] as const;
