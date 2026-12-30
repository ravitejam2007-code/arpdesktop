use std::path::Path;

use rusqlite::{params, TransactionBehavior};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::context::explorer::{DirectoryExplorer, FileReader};
use crate::context::policy::{IgnorePolicy, WorkspacePathPolicy};
use crate::context::search::ContentSearchService;
use crate::domain::{AgentMode, PatchOperation, ToolStatus};
use crate::errors::{AppError, ErrorCode};
use crate::events::now_rfc3339;
use crate::git::GitService;
use crate::patches::{PatchEngine, PatchProposalFileInput, PatchRecord};
use crate::process::{CommandExecutionRecord, ProcessManager};
use crate::providers::ToolDefinition;
use crate::storage::StorageService;

pub const MAX_AGENT_ITERATIONS: usize = 12;
pub const MAX_TOOL_CALLS_PER_TURN: usize = 25;
pub const MAX_TOOL_OUTPUT_BYTES: usize = 64 * 1024;
pub const MAX_TOOL_ARGS_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolPermissionClass {
    ReadOnly,
    ProposalOnly,
    ApprovalRequiredMutation,
    DisabledInSlice7,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ToolRunRecord {
    pub id: String,
    pub turn_id: String,
    pub tool_name: String,
    pub input_summary: String,
    pub status: ToolStatus,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub result_summary: Option<String>,
    pub output_truncated: bool,
    pub exit_code: Option<i32>,
    pub error_code: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ToolDispatchOutcome {
    Completed {
        result_json: String,
        result_summary: String,
        truncated: bool,
    },
    PatchProposed {
        patch: Box<PatchRecord>,
        result_json: String,
        result_summary: String,
    },
    CommandProposed {
        command: Box<CommandExecutionRecord>,
        result_json: String,
        result_summary: String,
    },
}

pub fn tool_status_to_str(status: ToolStatus) -> &'static str {
    match status {
        ToolStatus::Requested => "requested",
        ToolStatus::SchemaValidated => "schema_validated",
        ToolStatus::Denied => "denied",
        ToolStatus::AwaitingApproval => "awaiting_approval",
        ToolStatus::Approved => "approved",
        ToolStatus::Running => "running",
        ToolStatus::Succeeded => "succeeded",
        ToolStatus::Failed => "failed",
        ToolStatus::Cancelled => "cancelled",
    }
}

pub fn str_to_tool_status(raw: &str) -> ToolStatus {
    match raw {
        "requested" => ToolStatus::Requested,
        "schema_validated" => ToolStatus::SchemaValidated,
        "denied" => ToolStatus::Denied,
        "awaiting_approval" => ToolStatus::AwaitingApproval,
        "approved" => ToolStatus::Approved,
        "running" => ToolStatus::Running,
        "succeeded" => ToolStatus::Succeeded,
        "cancelled" => ToolStatus::Cancelled,
        _ => ToolStatus::Failed,
    }
}

pub struct ToolRegistry;

impl ToolRegistry {
    /// All 9 approved tool identifiers from `docs/08-workspace-tools-git.md` & `docs/14`.
    pub const ALL_TOOL_NAMES: [&'static str; 9] = [
        "list_files",
        "read_file",
        "search_workspace",
        "git_status",
        "git_diff",
        "propose_patch",
        "apply_patch",
        "revert_patch",
        "run_command",
    ];

    pub fn permission_class(tool_name: &str) -> Option<ToolPermissionClass> {
        match tool_name {
            "list_files" | "read_file" | "search_workspace" | "git_status" | "git_diff" => {
                Some(ToolPermissionClass::ReadOnly)
            }
            "propose_patch" => Some(ToolPermissionClass::ProposalOnly),
            "apply_patch" | "revert_patch" => Some(ToolPermissionClass::ApprovalRequiredMutation),
            "run_command" => Some(ToolPermissionClass::DisabledInSlice7),
            _ => None,
        }
    }

    /// Returns the provider-exposed tool definitions permitted for `mode`.
    /// `apply_patch`, `revert_patch`, and `run_command` are never directly invocable by the model.
    pub fn definitions_for_mode(mode: AgentMode) -> Vec<ToolDefinition> {
        let mut defs = vec![
            ToolDefinition {
                name: "list_files".into(),
                description:
                    "List workspace files and folders in a relative directory (read-only).".into(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "relative_path": { "type": "string", "description": "Workspace-relative directory path (empty for root)." },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 200 }
                    },
                    "additionalProperties": false
                }),
            },
            ToolDefinition {
                name: "read_file".into(),
                description: "Read a bounded UTF-8 workspace file or line range (read-only)."
                    .into(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "required": ["relative_path"],
                    "properties": {
                        "relative_path": { "type": "string" },
                        "start_line": { "type": "integer", "minimum": 1 },
                        "end_line": { "type": "integer", "minimum": 1 }
                    },
                    "additionalProperties": false
                }),
            },
            ToolDefinition {
                name: "search_workspace".into(),
                description: "Search source code text inside the workspace (read-only).".into(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "required": ["query"],
                    "properties": {
                        "query": { "type": "string" },
                        "case_sensitive": { "type": "boolean" },
                        "regex": { "type": "boolean" },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 100 }
                    },
                    "additionalProperties": false
                }),
            },
            ToolDefinition {
                name: "git_status".into(),
                description: "Inspect read-only Git branch and working-tree status.".into(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                }),
            },
            ToolDefinition {
                name: "git_diff".into(),
                description: "Inspect read-only Git diff in the active workspace.".into(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                }),
            },
        ];

        if mode == AgentMode::Build {
            defs.push(ToolDefinition {
                name: "propose_patch".into(),
                description: "Propose a structured file patch for explicit user review and approval (does not modify disk directly).".into(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "required": ["description", "files"],
                    "properties": {
                        "description": { "type": "string" },
                        "files": {
                            "type": "array",
                            "minItems": 1,
                            "maxItems": 10,
                            "items": {
                                "type": "object",
                                "required": ["relative_path", "operation"],
                                "properties": {
                                    "relative_path": { "type": "string" },
                                    "operation": { "type": "string", "enum": ["create", "modify", "delete"] },
                                    "proposed_content": { "type": "string" }
                                },
                                "additionalProperties": false
                            }
                        }
                    },
                    "additionalProperties": false
                }),
            });

            defs.push(ToolDefinition {
                name: "run_command".into(),
                description: "Propose a shell-free verification command (cargo, rustc, rustfmt, node, git read-only, python -m pytest/unittest) for explicit user approval.".into(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "required": ["executable"],
                    "properties": {
                        "executable": { "type": "string" },
                        "args": { "type": "array", "items": { "type": "string" } },
                        "cwd": { "type": "string" },
                        "timeout_ms": { "type": "integer", "minimum": 1000, "maximum": 120000 }
                    },
                    "additionalProperties": false
                }),
            });
        }

        defs
    }
}

pub struct ToolPermissionPolicy;

impl ToolPermissionPolicy {
    pub fn authorize(mode: AgentMode, tool_name: &str) -> Result<ToolPermissionClass, AppError> {
        let Some(class) = ToolRegistry::permission_class(tool_name) else {
            return Err(AppError::invalid_input(format!(
                "Unknown tool '{tool_name}' is not in the ARPCODE tool registry."
            )));
        };

        match class {
            ToolPermissionClass::ReadOnly => Ok(class),
            ToolPermissionClass::ProposalOnly => {
                if mode == AgentMode::Plan {
                    return Err(AppError::new(
                        ErrorCode::PermissionDenied,
                        format!(
                            "Tool '{tool_name}' is prohibited in Plan mode (Plan mode is strictly read-only)."
                        ),
                        false,
                    ));
                }
                Ok(class)
            }
            ToolPermissionClass::ApprovalRequiredMutation => Err(AppError::new(
                ErrorCode::PermissionDenied,
                format!(
                    "Tool '{tool_name}' cannot be invoked autonomously by the model; explicit user approval via IPC is required."
                ),
                false,
            )),
            ToolPermissionClass::DisabledInSlice7 => {
                if mode == AgentMode::Plan {
                    return Err(AppError::new(
                        ErrorCode::PermissionDenied,
                        "Tool 'run_command' is prohibited in Plan mode (Plan mode is strictly read-only).",
                        false,
                    ));
                }
                Ok(ToolPermissionClass::ProposalOnly)
            }
        }
    }
}

pub struct ToolDispatcher;

impl ToolDispatcher {
    pub fn insert_tool_run(storage: &StorageService, run: &ToolRunRecord) -> Result<(), AppError> {
        storage.with_connection(|conn| {
            conn.execute(
                "INSERT INTO tool_runs (id, turn_id, tool_name, input_summary, status, started_at, ended_at, result_summary, output_truncated, exit_code, error_code)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    run.id,
                    run.turn_id,
                    run.tool_name,
                    run.input_summary,
                    tool_status_to_str(run.status),
                    run.started_at,
                    run.ended_at,
                    run.result_summary,
                    i32::from(run.output_truncated),
                    run.exit_code,
                    run.error_code,
                ],
            )?;
            Ok(())
        })
    }

    pub fn update_tool_run(
        storage: &StorageService,
        id: &str,
        status: ToolStatus,
        result_summary: Option<&str>,
        output_truncated: bool,
        error_code: Option<&str>,
    ) -> Result<(), AppError> {
        let ended_at = matches!(
            status,
            ToolStatus::Succeeded | ToolStatus::Failed | ToolStatus::Denied | ToolStatus::Cancelled
        )
        .then(now_rfc3339);

        storage.with_connection(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute(
                "UPDATE tool_runs SET status = ?1, ended_at = COALESCE(?2, ended_at), result_summary = COALESCE(?3, result_summary), output_truncated = ?4, error_code = ?5 WHERE id = ?6",
                params![
                    tool_status_to_str(status),
                    ended_at,
                    result_summary,
                    i32::from(output_truncated),
                    error_code,
                    id,
                ],
            )?;
            tx.commit()?;
            Ok(())
        })
    }

    pub fn list_session_tool_runs(
        storage: &StorageService,
        session_id: &str,
    ) -> Result<Vec<ToolRunRecord>, AppError> {
        storage.with_connection(|conn| {
            let mut stmt = conn.prepare(
                "SELECT tr.id, tr.turn_id, tr.tool_name, tr.input_summary, tr.status, tr.started_at, tr.ended_at, tr.result_summary, tr.output_truncated, tr.exit_code, tr.error_code
                 FROM tool_runs tr
                 INNER JOIN turns t ON t.id = tr.turn_id
                 WHERE t.session_id = ?1
                 ORDER BY tr.started_at ASC",
            )?;
            let rows = stmt.query_map(params![session_id], |row| {
                Ok(ToolRunRecord {
                    id: row.get(0)?,
                    turn_id: row.get(1)?,
                    tool_name: row.get(2)?,
                    input_summary: row.get(3)?,
                    status: str_to_tool_status(&row.get::<_, String>(4)?),
                    started_at: row.get(5)?,
                    ended_at: row.get(6)?,
                    result_summary: row.get(7)?,
                    output_truncated: row.get::<_, i32>(8)? != 0,
                    exit_code: row.get(9)?,
                    error_code: row.get(10)?,
                })
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    pub fn summarize_arguments(tool_name: &str, args: &serde_json::Value) -> String {
        let raw = match tool_name {
            "list_files" => args
                .get("relative_path")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(".")
                .to_string(),
            "read_file" => args
                .get("relative_path")
                .and_then(|v| v.as_str())
                .unwrap_or("<missing>")
                .to_string(),
            "search_workspace" => args
                .get("query")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            "propose_patch" => args
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("Patch proposal")
                .to_string(),
            _ => tool_name.to_string(),
        };
        raw.chars().take(120).collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn dispatch(
        storage: &StorageService,
        project_id: &str,
        session_id: &str,
        turn_id: &str,
        canonical_root: &Path,
        mode: AgentMode,
        tool_name: &str,
        arguments: &serde_json::Value,
        cancel: &CancellationToken,
    ) -> Result<ToolDispatchOutcome, AppError> {
        if cancel.is_cancelled() {
            return Err(AppError::new(
                ErrorCode::Cancelled,
                "Turn cancelled before tool execution.",
                false,
            ));
        }
        let arg_bytes = serde_json::to_vec(arguments)
            .map(|b| b.len())
            .unwrap_or(usize::MAX);
        if arg_bytes > MAX_TOOL_ARGS_BYTES {
            return Err(AppError::invalid_input(
                "Tool arguments exceed maximum allowed payload size.",
            ));
        }

        let _class = ToolPermissionPolicy::authorize(mode, tool_name)?;
        let policy = WorkspacePathPolicy::new(canonical_root.to_path_buf())?;

        match tool_name {
            "list_files" => {
                let rel = arguments
                    .get("relative_path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let limit = arguments
                    .get("limit")
                    .and_then(|v| v.as_u64())
                    .map(|n| n.clamp(1, 200) as usize)
                    .unwrap_or(100);
                let ignore = IgnorePolicy::load_for_workspace(policy.canonical_root());
                let res = DirectoryExplorer::list_directory(
                    project_id,
                    &policy,
                    &ignore,
                    rel,
                    Some(limit),
                )?;
                let count = res.entries.len();
                let (json, truncated) =
                    cap_tool_json(&serde_json::to_value(&res).unwrap_or_default());
                Ok(ToolDispatchOutcome::Completed {
                    result_json: json,
                    result_summary: format!(
                        "Listed {count} entries in '{}'.",
                        if rel.is_empty() { "." } else { rel }
                    ),
                    truncated: truncated || res.truncated,
                })
            }
            "read_file" => {
                let rel = arguments
                    .get("relative_path")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| {
                        AppError::invalid_input("read_file requires 'relative_path'.")
                    })?;
                let start_line = arguments
                    .get("start_line")
                    .and_then(|v| v.as_u64())
                    .map(|n| n as u32);
                let end_line = arguments
                    .get("end_line")
                    .and_then(|v| v.as_u64())
                    .map(|n| n as u32);
                let res =
                    FileReader::read_bounded(project_id, &policy, rel, start_line, end_line, None)?;
                let lines = res.content.lines().count();
                let (json, truncated) =
                    cap_tool_json(&serde_json::to_value(&res).unwrap_or_default());
                Ok(ToolDispatchOutcome::Completed {
                    result_json: json,
                    result_summary: format!("Read {lines} lines from '{}'.", res.relative_path),
                    truncated: truncated || res.truncated,
                })
            }
            "search_workspace" => {
                let query = arguments
                    .get("query")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| AppError::invalid_input("search_workspace requires 'query'."))?;
                let case_sensitive = arguments
                    .get("case_sensitive")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let is_regex = arguments
                    .get("regex")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let limit = arguments
                    .get("limit")
                    .and_then(|v| v.as_u64())
                    .map(|n| n.clamp(1, 100) as usize)
                    .unwrap_or(50);
                let res = ContentSearchService::search(
                    project_id,
                    &policy,
                    query,
                    case_sensitive,
                    is_regex,
                    Some(limit),
                    cancel,
                )?;
                let count = res.matches.len();
                let (json, truncated) =
                    cap_tool_json(&serde_json::to_value(&res).unwrap_or_default());
                Ok(ToolDispatchOutcome::Completed {
                    result_json: json,
                    result_summary: format!("Found {count} match(es) for '{query}'."),
                    truncated: truncated || res.truncated,
                })
            }
            "git_status" => {
                let status = GitService::inspect(canonical_root);
                let (json, truncated) =
                    cap_tool_json(&serde_json::to_value(&status).unwrap_or_default());
                Ok(ToolDispatchOutcome::Completed {
                    result_json: json,
                    result_summary: format!(
                        "Branch '{}' · {} changed file(s).",
                        status.branch.as_deref().unwrap_or("none"),
                        status.changed_count
                    ),
                    truncated,
                })
            }
            "git_diff" => {
                let diff = GitService::inspect_diff(project_id, canonical_root);
                let count = diff.files.len();
                let (json, truncated) =
                    cap_tool_json(&serde_json::to_value(&diff).unwrap_or_default());
                Ok(ToolDispatchOutcome::Completed {
                    result_json: json,
                    result_summary: format!("Inspected Git diff across {count} file(s)."),
                    truncated: truncated || diff.truncated,
                })
            }
            "propose_patch" => {
                let description = arguments
                    .get("description")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| {
                        AppError::invalid_input("propose_patch requires 'description'.")
                    })?;
                let raw_files = arguments
                    .get("files")
                    .and_then(|v| v.as_array())
                    .ok_or_else(|| {
                        AppError::invalid_input("propose_patch requires 'files' array.")
                    })?;

                let mut files_input = Vec::with_capacity(raw_files.len());
                for item in raw_files {
                    let rel = item
                        .get("relative_path")
                        .and_then(|v| v.as_str())
                        .ok_or_else(|| {
                            AppError::invalid_input("Patch file requires 'relative_path'.")
                        })?;
                    let op_raw =
                        item.get("operation")
                            .and_then(|v| v.as_str())
                            .ok_or_else(|| {
                                AppError::invalid_input("Patch file requires 'operation'.")
                            })?;
                    let operation = match op_raw {
                        "create" => PatchOperation::Create,
                        "modify" => PatchOperation::Modify,
                        "delete" => PatchOperation::Delete,
                        other => {
                            return Err(AppError::invalid_input(format!(
                                "Unsupported patch operation '{other}'."
                            )))
                        }
                    };
                    let proposed_content = item
                        .get("proposed_content")
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    files_input.push(PatchProposalFileInput {
                        relative_path: rel.to_string(),
                        operation,
                        proposed_content,
                    });
                }

                let patch = PatchEngine::propose_patch(
                    storage,
                    project_id,
                    session_id,
                    turn_id,
                    canonical_root,
                    description,
                    files_input,
                )?;
                let summary_json = serde_json::json!({
                    "patch_id": patch.id,
                    "status": "awaiting_approval",
                    "file_count": patch.files.len(),
                    "note": "Patch proposal recorded and awaiting explicit user approval. Files on disk have not been modified."
                })
                .to_string();
                let summary_text = format!(
                    "Proposed patch across {} file(s) awaiting user approval.",
                    patch.files.len()
                );
                Ok(ToolDispatchOutcome::PatchProposed {
                    patch: Box::new(patch),
                    result_json: summary_json,
                    result_summary: summary_text,
                })
            }
            "run_command" => {
                let executable = arguments
                    .get("executable")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| AppError::invalid_input("run_command requires 'executable'."))?;
                let args: Vec<String> = arguments
                    .get("args")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                let cwd = arguments.get("cwd").and_then(|v| v.as_str());
                let timeout_ms = arguments.get("timeout_ms").and_then(|v| v.as_u64());

                let cmd_rec = ProcessManager::propose_command(
                    storage,
                    project_id,
                    session_id,
                    turn_id,
                    canonical_root,
                    mode,
                    executable,
                    &args,
                    cwd,
                    timeout_ms,
                )?;
                let summary_json = serde_json::json!({
                    "tool_run_id": cmd_rec.tool_run_id,
                    "status": "awaiting_approval",
                    "executable": cmd_rec.command.executable,
                    "args": cmd_rec.command.args,
                    "note": "Command proposal recorded and awaiting explicit user approval."
                })
                .to_string();
                let summary_text = format!(
                    "Proposed command '{}' awaiting user approval.",
                    cmd_rec.command.executable
                );
                Ok(ToolDispatchOutcome::CommandProposed {
                    command: Box::new(cmd_rec),
                    result_json: summary_json,
                    result_summary: summary_text,
                })
            }
            _ => Err(AppError::invalid_input(format!(
                "Tool '{tool_name}' is not dispatchable."
            ))),
        }
    }
}

fn cap_tool_json(val: &serde_json::Value) -> (String, bool) {
    let raw = val.to_string();
    if raw.len() <= MAX_TOOL_OUTPUT_BYTES {
        return (raw, false);
    }
    let mut end = MAX_TOOL_OUTPUT_BYTES;
    while end > 0 && !raw.is_char_boundary(end) {
        end -= 1;
    }
    let truncated = format!(
        "{}\n... [tool output truncated at {} bytes]",
        &raw[..end],
        MAX_TOOL_OUTPUT_BYTES
    );
    (truncated, true)
}

pub fn create_tool_run_record(
    turn_id: &str,
    tool_name: &str,
    arguments: &serde_json::Value,
    status: ToolStatus,
) -> ToolRunRecord {
    ToolRunRecord {
        id: Uuid::new_v4().to_string(),
        turn_id: turn_id.to_string(),
        tool_name: tool_name.to_string(),
        input_summary: ToolDispatcher::summarize_arguments(tool_name, arguments),
        status,
        started_at: now_rfc3339(),
        ended_at: None,
        result_summary: None,
        output_truncated: false,
        exit_code: None,
        error_code: None,
    }
}
