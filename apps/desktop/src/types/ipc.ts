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
export const SESSION_EVENT_CHANNEL = "arpcode://session-event" as const;

export type MessagePart = {
  kind: "text";
  text: string;
};

export interface MessageRecord {
  id: string;
  session_id: string;
  turn_id: string | null;
  role: "user" | "assistant" | "system";
  sequence: number;
  parts: MessagePart[];
  occurred_at: string;
}

export interface TurnRecord {
  id: string;
  session_id: string;
  mode: AgentMode;
  provider_id: ProviderId;
  model_id: string;
  status: TurnStatus;
  started_at: string;
  ended_at: string | null;
  cancel_reason: string | null;
  input_tokens: number | null;
  output_tokens: number | null;
  usage_is_estimated: boolean;
  error_code: string | null;
}

export interface SessionSummary {
  id: string;
  project_id: string;
  project_name: string;
  title: string;
  mode: AgentMode;
  provider_id: ProviderId;
  model_id: string;
  status: SessionStatus;
  message_count: number;
  created_at: string;
  updated_at: string;
}

export interface SessionSummaryRecord {
  id: string;
  session_id: string;
  source_turn_id: string | null;
  summary_text: string;
  covered_until_sequence: number;
  provider_id: ProviderId | null;
  model_id: string | null;
  created_at: string;
}

export interface SessionSnapshot {
  session: SessionSummary;
  messages: MessageRecord[];
  turns: TurnRecord[];
  latest_summary: SessionSummaryRecord | null;
}

export interface SessionListResponse {
  sessions: SessionSummary[];
}

export interface SessionDeleteResponse {
  session_id: string;
  deleted: boolean;
}

export interface SendMessageResponse {
  session: SessionSummary;
  user_message: MessageRecord;
  assistant_message_id: string;
  turn: TurnRecord;
  accepted_at: string;
  duplicate_suppressed: boolean;
}

export interface CancelTurnResponse {
  session_id: string;
  turn_id: string;
  status: TurnStatus;
  accepted: boolean;
}

export type StopReason = "end_turn" | "tool_use" | "max_tokens" | "cancelled";

export interface SessionStatusChangedPayload {
  status: SessionStatus;
  mode: AgentMode;
}

export interface TurnStartedPayload {
  turn_id: string;
  mode: AgentMode;
  provider_id: ProviderId;
  model_id: string;
  assistant_message_id: string;
}

export interface AssistantDeltaPayload {
  message_id: string;
  text: string;
}

export interface AssistantCompletedPayload {
  message_id: string;
  text: string;
  stop_reason: StopReason;
}

export interface UsageUpdatedPayload {
  input_tokens: number;
  output_tokens: number;
  total_tokens: number;
  is_estimated: boolean;
}

export interface TurnCompletedPayload {
  turn_id: string;
  message_id: string;
  stop_reason: StopReason;
  duration_ms: number;
  usage: UsageUpdatedPayload | null;
}

export interface TurnCancelledPayload {
  turn_id: string;
  message_id: string;
  partial_text: string;
  reason: string;
  duration_ms: number;
}

export interface TurnInterruptedPayload {
  turn_id: string;
  message_id: string;
  partial_text: string;
  reason: string;
}

export interface TurnFailedPayload {
  turn_id: string;
  message_id: string;
  error: ErrorEnvelope;
  partial_text: string;
  duration_ms: number;
}

export interface SessionCompactedPayload {
  summary: SessionSummaryRecord;
  usage: UsageUpdatedPayload | null;
}

export interface SessionCompactResponse {
  summary: SessionSummaryRecord;
  usage: {
    input_tokens: number;
    output_tokens: number;
    is_estimated: boolean;
  } | null;
  message_count_preserved: number;
}

export type GitDiffChangeType = "modified" | "added" | "deleted" | "renamed" | "binary";
export type GitDiffLineKind = "context" | "add" | "del";

export interface GitDiffLine {
  kind: GitDiffLineKind;
  old_line: number | null;
  new_line: number | null;
  text: string;
}

export interface GitDiffHunk {
  header: string;
  lines: GitDiffLine[];
}

export interface GitDiffFile {
  relative_path: string;
  old_path: string | null;
  change_type: GitDiffChangeType;
  staged: boolean;
  is_binary: boolean;
  additions: number;
  deletions: number;
  hunks: GitDiffHunk[];
  truncated: boolean;
}

export interface GitDiffResponse {
  project_id: string;
  availability: GitAvailability;
  branch: string | null;
  is_clean: boolean;
  files: GitDiffFile[];
  excluded_sensitive_files: string[];
  total_additions: number;
  total_deletions: number;
  truncated: boolean;
  error_message: string | null;
}

export interface ToolRunRecord {
  id: string;
  turn_id: string;
  tool_name: string;
  input_summary: string;
  status: ToolStatus;
  started_at: string;
  ended_at: string | null;
  result_summary: string | null;
  output_truncated: boolean;
  exit_code: number | null;
  error_code: string | null;
}

export interface PatchFileRecord {
  id: string;
  patch_id: string;
  relative_path: string;
  operation: PatchOperation;
  unified_diff: string;
  preimage_hash: string | null;
  postimage_hash: string | null;
  additions: number;
  deletions: number;
}

export interface ApprovalRecord {
  id: string;
  session_id: string;
  turn_id: string;
  action_kind: ApprovalKind;
  target_id: string;
  action_hash: string;
  status: ApprovalStatus;
  created_at: string;
  decided_at: string | null;
}

export interface PatchRecord {
  id: string;
  turn_id: string;
  session_id: string;
  project_id: string;
  description: string;
  status: PatchStatus;
  patch_hash: string;
  outcome_summary: string | null;
  created_at: string;
  applied_at: string | null;
  reverted_at: string | null;
  files: PatchFileRecord[];
  approval: ApprovalRecord | null;
}

export interface ToolRequestedPayload {
  tool_run: ToolRunRecord;
  call_id: string;
}

export interface ToolStartedPayload {
  tool_run_id: string;
  call_id: string;
  tool_name: string;
}

export interface ToolCompletedPayload {
  tool_run_id: string;
  call_id: string;
  tool_name: string;
  result_summary: string;
  output_truncated: boolean;
}

export interface ToolFailedPayload {
  tool_run_id: string;
  call_id: string;
  tool_name: string;
  status: ToolStatus;
  error: ErrorEnvelope;
}

export interface ApprovalRequiredPayload {
  approval_id: string;
  action_hash: string;
  kind: ApprovalKind;
  patch_id: string;
  files: PatchFileRecord[];
}

export interface ApprovalResolvedPayload {
  approval_id: string;
  action_hash: string;
  decision: ApprovalDecision;
  patch: PatchRecord;
}

export interface PatchProposedPayload {
  patch: PatchRecord;
}

export interface PatchOutcomePayload {
  patch: PatchRecord;
  reason: string | null;
}

export interface CommandRequestMetadata {
  project_id: string;
  tool_run_id: string;
  executable: string;
  resolved_executable: string;
  args: string[];
  cwd: string;
  relative_cwd: string;
  timeout_ms: number;
}

export interface CommandExecutionRecord {
  tool_run_id: string;
  turn_id: string;
  session_id: string;
  command: CommandRequestMetadata;
  approval: ApprovalRecord | null;
  status: ToolStatus;
  exit_code: number | null;
  stdout_excerpt: string;
  stderr_excerpt: string;
  output_truncated: boolean;
  duration_ms: number | null;
  error_code: string | null;
  started_at: string;
  ended_at: string | null;
}

export interface ToolProgressPayload {
  tool_run_id: string;
  stream: "stdout" | "stderr";
  chunk: string;
  truncated: boolean;
  elapsed_ms: number;
}

export interface CommandProposedPayload {
  command: CommandExecutionRecord;
}

export type AnyApprovalRequiredPayload =
  | ApprovalRequiredPayload
  | {
      approval_id: string;
      action_hash: string;
      kind: "run_command";
      tool_run_id: string;
      command: CommandExecutionRecord;
    };

export type AnyApprovalResolvedPayload =
  | ApprovalResolvedPayload
  | {
      approval_id: string;
      action_hash: string;
      decision: ApprovalDecision;
      command: CommandExecutionRecord;
    };

export type SessionEventEnvelope =
  | EventEnvelope<"session.status_changed", SessionStatusChangedPayload>
  | EventEnvelope<"session.compacted", SessionCompactedPayload>
  | EventEnvelope<"turn.started", TurnStartedPayload>
  | EventEnvelope<"assistant.delta", AssistantDeltaPayload>
  | EventEnvelope<"assistant.completed", AssistantCompletedPayload>
  | EventEnvelope<"usage.updated", UsageUpdatedPayload>
  | EventEnvelope<"turn.completed", TurnCompletedPayload>
  | EventEnvelope<"turn.cancelled", TurnCancelledPayload>
  | EventEnvelope<"turn.interrupted", TurnInterruptedPayload>
  | EventEnvelope<"turn.failed", TurnFailedPayload>
  | EventEnvelope<"tool.requested", ToolRequestedPayload>
  | EventEnvelope<"tool.started", ToolStartedPayload>
  | EventEnvelope<"tool.progress", ToolProgressPayload>
  | EventEnvelope<"tool.completed", ToolCompletedPayload>
  | EventEnvelope<"tool.failed", ToolFailedPayload>
  | EventEnvelope<"approval.required", AnyApprovalRequiredPayload>
  | EventEnvelope<"approval.resolved", AnyApprovalResolvedPayload>
  | EventEnvelope<"command.proposed", CommandProposedPayload>
  | EventEnvelope<"patch.proposed", PatchProposedPayload>
  | EventEnvelope<"patch.applied", PatchOutcomePayload>
  | EventEnvelope<"patch.rejected", PatchOutcomePayload>
  | EventEnvelope<"patch.reverted", PatchOutcomePayload>
  | EventEnvelope<"patch.stale", PatchOutcomePayload>;

export type ContextEntryKind = "file" | "folder";

export type FileClassification =
  | "type_script"
  | "tsx"
  | "java_script"
  | "jsx"
  | "rust"
  | "python"
  | "java"
  | "c"
  | "cpp"
  | "c_sharp"
  | "html"
  | "css"
  | "json"
  | "yaml"
  | "toml"
  | "markdown"
  | "sql"
  | "shell"
  | "plain_text"
  | "binary"
  | "unsupported";

export interface ContextSearchItem {
  project_id: string;
  relative_path: string;
  display_name: string;
  kind: ContextEntryKind;
  size_bytes: number | null;
  classification: FileClassification | null;
  sensitive_blocked: boolean;
  block_reason: string | null;
  score: number;
}

export interface ContextSearchResponse {
  project_id: string;
  query: string;
  items: ContextSearchItem[];
  truncated: boolean;
}

export interface ContextAttachmentInput {
  project_id: string;
  relative_path: string;
  kind: ContextEntryKind;
  start_line?: number;
  end_line?: number;
  expected_hash?: string;
}

export interface ResolvedContextFile {
  project_id: string;
  relative_path: string;
  source_ref: string;
  classification: FileClassification;
  size_bytes: number;
  estimated_tokens: number;
  content_hash: string;
  truncated: boolean;
  stale_since_preview: boolean;
  warning: string | null;
}

export interface ExcludedContextItem {
  relative_path: string;
  reason: string;
}

export interface ContextBudgetSummary {
  model_context_window: number;
  context_window_is_known: boolean;
  reserved_output_tokens: number;
  available_input_tokens: number;
  system_and_history_tokens_est: number;
  context_tokens_est: number;
  total_estimated_tokens: number;
  total_context_bytes: number;
  max_context_bytes: number;
  max_context_files: number;
  exceeds_budget: boolean;
  is_estimated: boolean;
}

export interface ContextPreviewResponse {
  project_id: string;
  included_files: ResolvedContextFile[];
  excluded_items: ExcludedContextItem[];
  warnings: string[];
  budget: ContextBudgetSummary;
}

export interface DirectoryEntry {
  relative_path: string;
  display_name: string;
  kind: ContextEntryKind;
  size_bytes: number | null;
  modified_at: string | null;
  classification: FileClassification | null;
  ignored: boolean;
  sensitive_blocked: boolean;
  block_reason: string | null;
}

export interface DirectoryListingResponse {
  project_id: string;
  relative_path: string;
  entries: DirectoryEntry[];
  truncated: boolean;
}

export interface FileReadResponse {
  project_id: string;
  relative_path: string;
  classification: FileClassification;
  content: string;
  content_hash: string;
  size_bytes: number;
  total_lines: number;
  start_line: number;
  end_line: number;
  truncated: boolean;
  warning: string | null;
}

export interface ContentSearchMatch {
  relative_path: string;
  line_number: number;
  line_excerpt: string;
  match_start: number;
  match_end: number;
}

export interface ContentSearchResponse {
  project_id: string;
  query: string;
  matches: ContentSearchMatch[];
  files_scanned: number;
  bytes_scanned: number;
  truncated: boolean;
  timed_out: boolean;
}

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
