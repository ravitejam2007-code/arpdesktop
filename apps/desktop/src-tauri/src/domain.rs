use serde::{Deserialize, Serialize};

/// Execution mode enforced in the Rust backend and tool registry.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AgentMode {
    Plan,
    Build,
}

/// Session lifecycle states persisted in SQLite and emitted to the UI.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Ready,
    Working,
    NeedsApproval,
    Interrupted,
    Failed,
}

/// Turn execution states inside a session.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TurnStatus {
    Created,
    Validating,
    Streaming,
    ToolPending,
    ToolRunning,
    WaitingApproval,
    Completed,
    Cancelled,
    Interrupted,
    Failed,
}

/// Tool invocation states enforced by the runtime.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolStatus {
    Requested,
    SchemaValidated,
    Denied,
    AwaitingApproval,
    Approved,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

/// Explicit approval record status.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Rejected,
    Stale,
    Cancelled,
}

/// Patch lifecycle status tracked across proposal, approval, application, and reversion.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PatchStatus {
    Proposed,
    AwaitingApproval,
    Approved,
    Rejected,
    Applied,
    Reverted,
    Stale,
    Failed,
}

/// Supported BYOK provider identifiers (`Fake` is strictly for development and testing).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ProviderId {
    Fake,
    Anthropic,
    Openrouter,
    Openai,
    Google,
}

impl ProviderId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fake => "fake",
            Self::Anthropic => "anthropic",
            Self::Openrouter => "openrouter",
            Self::Openai => "openai",
            Self::Google => "google",
        }
    }

    pub const fn all() -> [Self; 5] {
        [
            Self::Anthropic,
            Self::Openrouter,
            Self::Openai,
            Self::Google,
            Self::Fake,
        ]
    }
}

/// Discriminator for explicit user approval actions.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalKind {
    ApplyPatch,
    RevertPatch,
    RunCommand,
}

/// User decision on a pending approval prompt.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    Approve,
    Reject,
}

/// File-level patch operation kind.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PatchOperation {
    Create,
    Modify,
    Delete,
}

/// Concise patch file metadata displayed in review/approval UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct PatchFileSummary {
    pub relative_path: String,
    pub operation: PatchOperation,
    pub additions: u32,
    pub deletions: u32,
}

/// Discriminated payload attached to `approval.required` events and approval records.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "details", rename_all = "snake_case")]
pub enum ApprovalDetails {
    ApplyPatch {
        patch_id: String,
        files: Vec<PatchFileSummary>,
    },
    RevertPatch {
        patch_id: String,
        files: Vec<PatchFileSummary>,
    },
    RunCommand {
        executable: String,
        args: Vec<String>,
        cwd: String,
        timeout_ms: u64,
    },
}

/// Canonical catalogue of the 29 planned v1 IPC commands (`docs/11-ipc-contracts.md`).
/// Foundation only exposes `foundation_*` commands; slice commands are registered when implemented.
pub const PLANNED_IPC_COMMANDS: [&str; 29] = [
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
];

/// Canonical catalogue of the 22 planned v1 streaming event kinds (`docs/11-ipc-contracts.md`).
pub const PLANNED_EVENT_KINDS: [&str; 22] = [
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
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_enums_match_golden_fixture() {
        let golden = include_str!("../../../../fixtures/contracts/domain_enums.json");
        let parsed: serde_json::Value = serde_json::from_str(golden).expect("valid golden JSON");

        assert_eq!(
            serde_json::to_value(AgentMode::Plan).unwrap(),
            parsed["agent_modes"][0]
        );
        assert_eq!(
            serde_json::to_value(AgentMode::Build).unwrap(),
            parsed["agent_modes"][1]
        );
        assert_eq!(
            serde_json::to_value(SessionStatus::NeedsApproval).unwrap(),
            parsed["session_statuses"][2]
        );
        assert_eq!(
            serde_json::to_value(TurnStatus::WaitingApproval).unwrap(),
            parsed["turn_statuses"][5]
        );
        assert_eq!(
            serde_json::to_value(PatchStatus::Reverted).unwrap(),
            parsed["patch_statuses"][5]
        );
        assert_eq!(
            serde_json::to_value(ProviderId::Anthropic).unwrap(),
            parsed["provider_ids"][1]
        );
        assert_eq!(PLANNED_IPC_COMMANDS.len(), 29);
        assert_eq!(PLANNED_EVENT_KINDS.len(), 22);
    }
}
