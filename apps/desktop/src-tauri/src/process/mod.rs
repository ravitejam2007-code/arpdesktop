pub mod policy;
pub mod win_job;

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::domain::{AgentMode, ApprovalDecision, ApprovalKind, ApprovalStatus, ToolStatus};
use crate::errors::{AppError, ErrorCode};
use crate::events::now_rfc3339;
use crate::patches::{str_to_approval_kind, str_to_approval_status, ApprovalRecord};
use crate::security::{redact_sensitive, sha256_hex};
use crate::storage::StorageService;
use crate::tools::{str_to_tool_status, tool_status_to_str, MAX_TOOL_OUTPUT_BYTES};

use policy::{CommandValidator, ProcessEnvironmentPolicy};
use win_job::JobObjectGuard;

pub const COMMAND_APPROVAL_EXPIRY_SECONDS: i64 = 30 * 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct CommandRequestMetadata {
    pub project_id: String,
    pub tool_run_id: String,
    pub executable: String,
    pub resolved_executable: String,
    pub args: Vec<String>,
    pub cwd: String,
    pub relative_cwd: String,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct CommandExecutionRecord {
    pub tool_run_id: String,
    pub turn_id: String,
    pub session_id: String,
    pub command: CommandRequestMetadata,
    pub approval: Option<ApprovalRecord>,
    pub status: ToolStatus,
    pub exit_code: Option<i32>,
    pub stdout_excerpt: String,
    pub stderr_excerpt: String,
    pub output_truncated: bool,
    pub duration_ms: Option<u64>,
    pub error_code: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
}

struct ActiveCommandHandle {
    cancel_token: CancellationToken,
    job: Arc<JobObjectGuard>,
}

#[derive(Clone, Default)]
pub struct ProcessManager {
    active_commands: Arc<Mutex<HashMap<String, ActiveCommandHandle>>>,
}

impl ProcessManager {
    pub fn cancel_command(&self, tool_run_id: &str) -> bool {
        let handle = if let Ok(map) = self.active_commands.lock() {
            map.get(tool_run_id)
                .map(|h| (h.cancel_token.clone(), h.job.clone()))
        } else {
            None
        };
        if let Some((tok, job)) = handle {
            tok.cancel();
            let _ = job.terminate_tree();
            return true;
        }
        false
    }

    pub fn cancel_all(&self) {
        let handles: Vec<(CancellationToken, Arc<JobObjectGuard>)> =
            if let Ok(map) = self.active_commands.lock() {
                map.values()
                    .map(|h| (h.cancel_token.clone(), h.job.clone()))
                    .collect()
            } else {
                Vec::new()
            };
        for (tok, job) in handles {
            tok.cancel();
            let _ = job.terminate_tree();
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn propose_command(
        storage: &StorageService,
        project_id: &str,
        session_id: &str,
        turn_id: &str,
        canonical_root: &Path,
        mode: AgentMode,
        executable: &str,
        args: &[String],
        relative_cwd: Option<&str>,
        timeout_ms: Option<u64>,
    ) -> Result<CommandExecutionRecord, AppError> {
        if mode == AgentMode::Plan {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                "Command execution is prohibited in Plan mode (Plan mode is strictly read-only).",
                false,
            ));
        }

        let validated = CommandValidator::validate_and_resolve(
            canonical_root,
            executable,
            args,
            relative_cwd,
            timeout_ms,
        )?;

        let tool_run_id = Uuid::new_v4().to_string();
        let approval_id = Uuid::new_v4().to_string();
        let created_at = now_rfc3339();
        let resolved_str = validated.resolved_executable.to_string_lossy().to_string();
        let cwd_str = validated.canonical_cwd.to_string_lossy().to_string();

        let meta = CommandRequestMetadata {
            project_id: project_id.to_string(),
            tool_run_id: tool_run_id.clone(),
            executable: validated.executable_name.clone(),
            resolved_executable: resolved_str.clone(),
            args: validated.args.clone(),
            cwd: cwd_str.clone(),
            relative_cwd: validated.relative_cwd.clone(),
            timeout_ms: validated.timeout_ms,
        };

        let action_hash = compute_command_action_hash(
            &tool_run_id,
            project_id,
            session_id,
            turn_id,
            &resolved_str,
            &validated.args,
            &cwd_str,
            validated.timeout_ms,
        );

        let input_summary = if validated.args.is_empty() {
            validated.executable_name.clone()
        } else {
            format!("{} {}", validated.executable_name, validated.args.join(" "))
                .chars()
                .take(120)
                .collect()
        };

        let command_json = serde_json::to_string(&meta).unwrap_or_default();
        let payload_json = command_json.clone();

        storage.with_connection(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute(
                "INSERT INTO tool_runs (id, turn_id, tool_name, input_summary, status, started_at, ended_at, result_summary, output_truncated, exit_code, error_code, command_json, stdout_excerpt, stderr_excerpt, duration_ms)
                 VALUES (?1, ?2, 'run_command', ?3, 'awaiting_approval', ?4, NULL, NULL, 0, NULL, NULL, ?5, '', '', NULL)",
                params![tool_run_id, turn_id, input_summary, created_at, command_json],
            )?;
            tx.execute(
                "INSERT INTO approvals (id, session_id, turn_id, action_kind, target_id, action_hash, payload_json, status, created_at, decided_at)
                 VALUES (?1, ?2, ?3, 'run_command', ?4, ?5, ?6, 'pending', ?7, NULL)",
                params![
                    approval_id,
                    session_id,
                    turn_id,
                    tool_run_id,
                    action_hash,
                    payload_json,
                    created_at
                ],
            )?;
            tx.commit()?;
            Ok(())
        })?;

        Ok(CommandExecutionRecord {
            tool_run_id: tool_run_id.clone(),
            turn_id: turn_id.to_string(),
            session_id: session_id.to_string(),
            command: meta,
            approval: Some(ApprovalRecord {
                id: approval_id,
                session_id: session_id.to_string(),
                turn_id: turn_id.to_string(),
                action_kind: ApprovalKind::RunCommand,
                target_id: tool_run_id,
                action_hash,
                status: ApprovalStatus::Pending,
                created_at,
                decided_at: None,
            }),
            status: ToolStatus::AwaitingApproval,
            exit_code: None,
            stdout_excerpt: String::new(),
            stderr_excerpt: String::new(),
            output_truncated: false,
            duration_ms: None,
            error_code: None,
            started_at: now_rfc3339(),
            ended_at: None,
        })
    }

    pub fn list_session_commands(
        storage: &StorageService,
        session_id: &str,
    ) -> Result<Vec<CommandExecutionRecord>, AppError> {
        storage.with_connection(|conn| {
            let mut stmt = conn.prepare(
                "SELECT tr.id, tr.turn_id, t.session_id, tr.status, tr.exit_code, tr.output_truncated, tr.error_code, tr.started_at, tr.ended_at, tr.command_json, tr.stdout_excerpt, tr.stderr_excerpt, tr.duration_ms
                 FROM tool_runs tr
                 INNER JOIN turns t ON t.id = tr.turn_id
                 WHERE t.session_id = ?1 AND tr.tool_name = 'run_command' AND tr.command_json IS NOT NULL
                 ORDER BY tr.started_at ASC",
            )?;
            let rows = stmt.query_map(params![session_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<i32>>(4)?,
                    row.get::<_, i32>(5)? != 0,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, Option<String>>(10)?,
                    row.get::<_, Option<String>>(11)?,
                    row.get::<_, Option<i64>>(12)?,
                ))
            })?;

            let mut out = Vec::new();
            for r in rows {
                let (
                    tool_run_id,
                    turn_id,
                    sess_id,
                    status_raw,
                    exit_code,
                    output_truncated,
                    error_code,
                    started_at,
                    ended_at,
                    command_json,
                    stdout_excerpt,
                    stderr_excerpt,
                    duration_ms,
                ) = r?;
                let Ok(command) = serde_json::from_str::<CommandRequestMetadata>(&command_json)
                else {
                    continue;
                };
                let approval = load_approval_for_tool_run(conn, &tool_run_id)?;
                out.push(CommandExecutionRecord {
                    tool_run_id,
                    turn_id,
                    session_id: sess_id,
                    command,
                    approval,
                    status: str_to_tool_status(&status_raw),
                    exit_code,
                    stdout_excerpt: stdout_excerpt.unwrap_or_default(),
                    stderr_excerpt: stderr_excerpt.unwrap_or_default(),
                    output_truncated,
                    duration_ms: duration_ms.map(|d| d.max(0) as u64),
                    error_code,
                    started_at,
                    ended_at,
                });
            }
            Ok(out)
        })
    }

    pub fn get_command(
        storage: &StorageService,
        tool_run_id: &str,
    ) -> Result<CommandExecutionRecord, AppError> {
        storage.with_connection(|conn| load_command_by_id(conn, tool_run_id))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn resolve_and_execute<F>(
        &self,
        storage: &StorageService,
        approval_id: &str,
        action_hash: &str,
        decision: ApprovalDecision,
        active_mode: AgentMode,
        active_project_id: &str,
        canonical_root: &Path,
        shutdown_token: &CancellationToken,
        on_chunk: F,
    ) -> Result<CommandExecutionRecord, AppError>
    where
        F: Fn(&str, &str, bool, u64) + Send + Sync + 'static,
    {
        if decision == ApprovalDecision::Approve && active_mode == AgentMode::Plan {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                "Plan mode is strictly read-only; switch to Build mode to run commands.",
                false,
            ));
        }

        let approval = storage.with_connection(|conn| load_approval_by_id(conn, approval_id))?;
        if approval.action_kind != ApprovalKind::RunCommand {
            return Err(AppError::invalid_input(
                "Approval record is not a run_command request.",
            ));
        }

        let cmd_rec = Self::get_command(storage, &approval.target_id)?;
        if cmd_rec.command.project_id != active_project_id {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                "Command approval does not belong to the active project.",
                false,
            ));
        }
        if approval.action_hash != action_hash {
            return Err(AppError::new(
                ErrorCode::StaleApproval,
                "Command action hash mismatch; the requested command changed.",
                false,
            ));
        }
        if approval.status != ApprovalStatus::Pending {
            return Err(AppError::new(
                ErrorCode::StaleApproval,
                "Command approval has already been consumed, rejected, or cancelled.",
                false,
            ));
        }
        if is_approval_expired(&approval.created_at) {
            let now = now_rfc3339();
            let _ = storage.with_connection(|conn| {
                conn.execute(
                    "UPDATE approvals SET status = 'stale', decided_at = ?1 WHERE id = ?2 AND status = 'pending'",
                    params![now, approval_id],
                )?;
                conn.execute(
                    "UPDATE tool_runs SET status = 'cancelled', ended_at = ?1, result_summary = 'Approval expired before execution.' WHERE id = ?2",
                    params![now, cmd_rec.tool_run_id],
                )?;
                Ok(())
            });
            return Err(AppError::new(
                ErrorCode::StaleApproval,
                "Command approval expired; request a fresh command proposal.",
                false,
            ));
        }

        let expected_hash = compute_command_action_hash(
            &cmd_rec.tool_run_id,
            &cmd_rec.command.project_id,
            &cmd_rec.session_id,
            &cmd_rec.turn_id,
            &cmd_rec.command.resolved_executable,
            &cmd_rec.command.args,
            &cmd_rec.command.cwd,
            cmd_rec.command.timeout_ms,
        );
        if expected_hash != action_hash {
            return Err(AppError::new(
                ErrorCode::StaleApproval,
                "Canonical command action hash verification failed.",
                false,
            ));
        }

        let now = now_rfc3339();
        if decision == ApprovalDecision::Reject {
            storage.with_connection(|conn| {
                let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
                tx.execute(
                    "UPDATE approvals SET status = 'rejected', decided_at = ?1 WHERE id = ?2",
                    params![now, approval_id],
                )?;
                tx.execute(
                    "UPDATE tool_runs SET status = 'denied', ended_at = ?1, result_summary = 'Command rejected by user before execution.' WHERE id = ?2",
                    params![now, cmd_rec.tool_run_id],
                )?;
                tx.commit()?;
                Ok(())
            })?;
            return Self::get_command(storage, &cmd_rec.tool_run_id);
        }

        // Revalidate executable & working directory immediately before spawn
        let rel_cwd = if cmd_rec.command.relative_cwd == "." {
            None
        } else {
            Some(cmd_rec.command.relative_cwd.as_str())
        };
        let revalidated = CommandValidator::validate_and_resolve(
            canonical_root,
            &cmd_rec.command.executable,
            &cmd_rec.command.args,
            rel_cwd,
            Some(cmd_rec.command.timeout_ms),
        )?;
        if revalidated.resolved_executable.to_string_lossy() != cmd_rec.command.resolved_executable
            || revalidated.canonical_cwd.to_string_lossy() != cmd_rec.command.cwd
        {
            return Err(AppError::new(
                ErrorCode::StaleApproval,
                "Resolved executable or working directory changed since approval.",
                false,
            ));
        }

        // Atomically consume approval and mark tool_run running
        storage.with_connection(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let updated = tx.execute(
                "UPDATE approvals SET status = 'approved', decided_at = ?1 WHERE id = ?2 AND status = 'pending'",
                params![now, approval_id],
            )?;
            if updated == 0 {
                return Err(AppError::new(
                    ErrorCode::StaleApproval,
                    "Approval was already consumed.",
                    false,
                ));
            }
            tx.execute(
                "UPDATE tool_runs SET status = 'running' WHERE id = ?1",
                params![cmd_rec.tool_run_id],
            )?;
            tx.commit()?;
            Ok(())
        })?;

        let env_map = ProcessEnvironmentPolicy::build_filtered_env();
        let mut command = Command::new(&revalidated.resolved_executable);
        command
            .args(&revalidated.args)
            .current_dir(&revalidated.canonical_cwd)
            .env_clear()
            .envs(env_map)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = command.spawn().map_err(|e| {
            let err_now = now_rfc3339();
            let _ = storage.with_connection(|conn| {
                conn.execute(
                    "UPDATE tool_runs SET status = 'failed', ended_at = ?1, result_summary = ?2, error_code = 'tool_failure' WHERE id = ?3",
                    params![err_now, format!("Failed to spawn process: {e}"), cmd_rec.tool_run_id],
                )?;
                Ok(())
            });
            AppError::new(ErrorCode::ToolFailure, format!("Failed to spawn process: {e}"), false)
        })?;

        // Fail closed if Windows Job Object containment cannot be established
        let job = match JobObjectGuard::create_and_assign(&child) {
            Ok(j) => Arc::new(j),
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                let err_now = now_rfc3339();
                let _ = storage.with_connection(|conn| {
                    conn.execute(
                        "UPDATE tool_runs SET status = 'failed', ended_at = ?1, result_summary = ?2, error_code = 'tool_failure' WHERE id = ?3",
                        params![err_now, err.message, cmd_rec.tool_run_id],
                    )?;
                    Ok(())
                });
                return Err(err);
            }
        };

        let cancel_token = shutdown_token.child_token();
        if let Ok(mut map) = self.active_commands.lock() {
            map.insert(
                cmd_rec.tool_run_id.clone(),
                ActiveCommandHandle {
                    cancel_token: cancel_token.clone(),
                    job: job.clone(),
                },
            );
        }

        let started_at_instant = Instant::now();
        let stdout_pipe = child.stdout.take();
        let stderr_pipe = child.stderr.take();

        let shared_bytes = Arc::new(Mutex::new(0usize));
        let shared_truncated = Arc::new(Mutex::new(false));
        let on_chunk_arc = Arc::new(on_chunk);

        let sb1 = shared_bytes.clone();
        let st1 = shared_truncated.clone();
        let oc1 = on_chunk_arc.clone();
        let stdout_task = std::thread::spawn(move || {
            drain_stream_sync(stdout_pipe, "stdout", started_at_instant, sb1, st1, oc1)
        });
        let sb2 = shared_bytes.clone();
        let st2 = shared_truncated.clone();
        let oc2 = on_chunk_arc;
        let stderr_task = std::thread::spawn(move || {
            drain_stream_sync(stderr_pipe, "stderr", started_at_instant, sb2, st2, oc2)
        });

        let timeout_dur = Duration::from_millis(revalidated.timeout_ms);
        let mut timed_out = false;
        let mut was_cancelled = false;
        let mut exit_code: Option<i32> = None;

        loop {
            if cancel_token.is_cancelled() {
                was_cancelled = true;
                let _ = job.terminate_tree();
                let _ = child.wait();
                break;
            }
            if started_at_instant.elapsed() >= timeout_dur {
                timed_out = true;
                let _ = job.terminate_tree();
                let _ = child.wait();
                break;
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    exit_code = status.code();
                    break;
                }
                Ok(None) => {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                Err(_) => {
                    let _ = job.terminate_tree();
                    let _ = child.wait();
                    break;
                }
            }
        }

        if let Ok(mut map) = self.active_commands.lock() {
            map.remove(&cmd_rec.tool_run_id);
        }

        let raw_stdout = stdout_task.join().unwrap_or_default();
        let raw_stderr = stderr_task.join().unwrap_or_default();
        let stdout_clean = redact_sensitive(&raw_stdout);
        let stderr_clean = redact_sensitive(&raw_stderr);
        let truncated = *shared_truncated.lock().unwrap_or_else(|e| e.into_inner());
        let duration_ms = started_at_instant.elapsed().as_millis() as u64;

        let (final_status, error_code, summary) = if was_cancelled {
            (
                ToolStatus::Cancelled,
                Some("cancelled".to_string()),
                "Command cancelled and managed process tree terminated.".to_string(),
            )
        } else if timed_out {
            (
                ToolStatus::Failed,
                Some("timeout".to_string()),
                format!(
                    "Command timed out after {}s and managed process tree was terminated.",
                    revalidated.timeout_ms / 1000
                ),
            )
        } else if exit_code == Some(0) {
            (
                ToolStatus::Succeeded,
                None,
                format!("Exited with code 0 in {duration_ms}ms."),
            )
        } else {
            (
                ToolStatus::Failed,
                Some("tool_failure".to_string()),
                format!(
                    "Exited with nonzero code {} in {duration_ms}ms.",
                    exit_code.map_or_else(|| "unknown".into(), |c| c.to_string())
                ),
            )
        };

        let ended_at = now_rfc3339();
        storage.with_connection(|conn| {
            conn.execute(
                "UPDATE tool_runs SET status = ?1, ended_at = ?2, result_summary = ?3, output_truncated = ?4, exit_code = ?5, error_code = ?6, stdout_excerpt = ?7, stderr_excerpt = ?8, duration_ms = ?9 WHERE id = ?10",
                params![
                    tool_status_to_str(final_status),
                    ended_at,
                    summary,
                    i32::from(truncated),
                    exit_code,
                    error_code,
                    stdout_clean,
                    stderr_clean,
                    duration_ms as i64,
                    cmd_rec.tool_run_id,
                ],
            )?;
            Ok(())
        })?;

        Self::get_command(storage, &cmd_rec.tool_run_id)
    }
}

type OutputChunkCallback = Arc<dyn Fn(&str, &str, bool, u64) + Send + Sync>;

fn drain_stream_sync<R: Read>(
    pipe: Option<R>,
    stream_name: &'static str,
    started_at: Instant,
    shared_bytes: Arc<Mutex<usize>>,
    shared_truncated: Arc<Mutex<bool>>,
    on_chunk: OutputChunkCallback,
) -> String {
    let Some(mut reader) = pipe else {
        return String::new();
    };
    let mut collected = String::new();
    let mut buf = [0u8; 4096];
    let mut pending_utf8 = Vec::new();

    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                pending_utf8.extend_from_slice(&buf[..n]);
                let valid_len = match std::str::from_utf8(&pending_utf8) {
                    Ok(s) => s.len(),
                    Err(e) => e.valid_up_to(),
                };
                if valid_len == 0 {
                    continue;
                }
                let raw_chunk = String::from_utf8_lossy(&pending_utf8[..valid_len]).to_string();
                pending_utf8.drain(..valid_len);
                let sanitized = sanitize_terminal_output(&raw_chunk);
                if sanitized.is_empty() {
                    continue;
                }

                let mut used = shared_bytes.lock().unwrap_or_else(|e| e.into_inner());
                if *used >= MAX_TOOL_OUTPUT_BYTES {
                    *shared_truncated.lock().unwrap_or_else(|e| e.into_inner()) = true;
                    continue;
                }
                let remaining = MAX_TOOL_OUTPUT_BYTES - *used;
                let (slice, did_trunc) = if sanitized.len() > remaining {
                    let mut end = remaining;
                    while end > 0 && !sanitized.is_char_boundary(end) {
                        end -= 1;
                    }
                    *shared_truncated.lock().unwrap_or_else(|e| e.into_inner()) = true;
                    (&sanitized[..end], true)
                } else {
                    (sanitized.as_str(), false)
                };
                *used += slice.len();
                drop(used);

                let redacted = redact_sensitive(slice);
                collected.push_str(&redacted);
                on_chunk(
                    stream_name,
                    &redacted,
                    did_trunc,
                    started_at.elapsed().as_millis() as u64,
                );
            }
            Err(_) => break,
        }
    }
    collected
}

/// Strips ANSI CSI/OSC escape sequences and unsafe control characters (preserving `\n` and `\t`).
pub fn sanitize_terminal_output(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                for inner in chars.by_ref() {
                    if ('@'..='~').contains(&inner) {
                        break;
                    }
                }
            } else if matches!(chars.peek(), Some(']')) {
                chars.next();
                for inner in chars.by_ref() {
                    if inner == '\x07' {
                        break;
                    }
                }
            }
            continue;
        }
        if c == '\r' {
            continue;
        }
        if c.is_control() && c != '\n' && c != '\t' {
            continue;
        }
        out.push(c);
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn compute_command_action_hash(
    tool_run_id: &str,
    project_id: &str,
    session_id: &str,
    turn_id: &str,
    resolved_executable: &str,
    args: &[String],
    cwd: &str,
    timeout_ms: u64,
) -> String {
    let canonical = serde_json::json!({
        "kind": "run_command",
        "tool_run_id": tool_run_id,
        "project_id": project_id,
        "session_id": session_id,
        "turn_id": turn_id,
        "resolved_executable": resolved_executable,
        "args": args,
        "cwd": cwd,
        "timeout_ms": timeout_ms,
    });
    sha256_hex(canonical.to_string().as_bytes())
}

fn is_approval_expired(created_at: &str) -> bool {
    let Ok(parsed) =
        OffsetDateTime::parse(created_at, &time::format_description::well_known::Rfc3339)
    else {
        return true;
    };
    (OffsetDateTime::now_utc() - parsed).whole_seconds() > COMMAND_APPROVAL_EXPIRY_SECONDS
}

fn load_approval_by_id(
    conn: &rusqlite::Connection,
    approval_id: &str,
) -> Result<ApprovalRecord, AppError> {
    conn.query_row(
        "SELECT id, session_id, turn_id, action_kind, target_id, action_hash, status, created_at, decided_at
         FROM approvals WHERE id = ?1",
        params![approval_id],
        |row| {
            Ok(ApprovalRecord {
                id: row.get(0)?,
                session_id: row.get(1)?,
                turn_id: row.get(2)?,
                action_kind: str_to_approval_kind(&row.get::<_, String>(3)?),
                target_id: row.get(4)?,
                action_hash: row.get(5)?,
                status: str_to_approval_status(&row.get::<_, String>(6)?),
                created_at: row.get(7)?,
                decided_at: row.get(8)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Approval record not found.", false))
}

fn load_approval_for_tool_run(
    conn: &rusqlite::Connection,
    tool_run_id: &str,
) -> Result<Option<ApprovalRecord>, AppError> {
    conn.query_row(
        "SELECT id, session_id, turn_id, action_kind, target_id, action_hash, status, created_at, decided_at
         FROM approvals WHERE target_id = ?1 AND action_kind = 'run_command' ORDER BY created_at DESC LIMIT 1",
        params![tool_run_id],
        |row| {
            Ok(ApprovalRecord {
                id: row.get(0)?,
                session_id: row.get(1)?,
                turn_id: row.get(2)?,
                action_kind: str_to_approval_kind(&row.get::<_, String>(3)?),
                target_id: row.get(4)?,
                action_hash: row.get(5)?,
                status: str_to_approval_status(&row.get::<_, String>(6)?),
                created_at: row.get(7)?,
                decided_at: row.get(8)?,
            })
        },
    )
    .optional()
    .map_err(Into::into)
}

fn load_command_by_id(
    conn: &rusqlite::Connection,
    tool_run_id: &str,
) -> Result<CommandExecutionRecord, AppError> {
    let row = conn
        .query_row(
            "SELECT tr.id, tr.turn_id, t.session_id, tr.status, tr.exit_code, tr.output_truncated, tr.error_code, tr.started_at, tr.ended_at, tr.command_json, tr.stdout_excerpt, tr.stderr_excerpt, tr.duration_ms
             FROM tool_runs tr
             INNER JOIN turns t ON t.id = tr.turn_id
             WHERE tr.id = ?1",
            params![tool_run_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<i32>>(4)?,
                    row.get::<_, i32>(5)? != 0,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, Option<String>>(9)?,
                    row.get::<_, Option<String>>(10)?,
                    row.get::<_, Option<String>>(11)?,
                    row.get::<_, Option<i64>>(12)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Command execution record not found.", false))?;

    let command_json = row
        .9
        .ok_or_else(|| AppError::invalid_input("Tool run has no command metadata."))?;
    let command: CommandRequestMetadata = serde_json::from_str(&command_json)
        .map_err(|e| AppError::storage(format!("Corrupt command_json: {e}")))?;
    let approval = load_approval_for_tool_run(conn, &row.0)?;

    Ok(CommandExecutionRecord {
        tool_run_id: row.0,
        turn_id: row.1,
        session_id: row.2,
        command,
        approval,
        status: str_to_tool_status(&row.3),
        exit_code: row.4,
        stdout_excerpt: row.10.unwrap_or_default(),
        stderr_excerpt: row.11.unwrap_or_default(),
        output_truncated: row.5,
        duration_ms: row.12.map(|d| d.max(0) as u64),
        error_code: row.6,
        started_at: row.7,
        ended_at: row.8,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{AgentMode, ProviderId};
    use crate::sessions::SessionService;
    use crate::storage::StorageService;
    use tempfile::TempDir;

    #[test]
    fn stage5_command_policy_blocks_indirect_git_and_python_abuse() {
        let tmp = TempDir::new().unwrap();
        let root = std::fs::canonicalize(tmp.path()).unwrap();

        assert!(CommandValidator::validate_and_resolve(
            &root,
            "git",
            &["diff".into(), "--ext-diff".into()],
            None,
            None,
        )
        .is_err());
        assert!(CommandValidator::validate_and_resolve(
            &root,
            "git",
            &["--exec-path=C:\\evil".into(), "status".into()],
            None,
            None,
        )
        .is_err());
        assert!(CommandValidator::validate_and_resolve(
            &root,
            "python",
            &["-c".into(), "print(1)".into()],
            None,
            None,
        )
        .is_err());
        assert!(CommandValidator::validate_and_resolve(
            &root,
            "node",
            &["-e".into(), "process.exit(0)".into()],
            None,
            None,
        )
        .is_err());
        assert!(CommandValidator::validate_and_resolve(
            &root,
            "powershell",
            &["-Command".into(), "echo hi".into()],
            None,
            None,
        )
        .is_err());
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn stage5_nested_process_tree_termination_on_cancel_and_timeout() {
        let tmp = TempDir::new().unwrap();
        let ws = tmp.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::write(
            ws.join("package.json"),
            r#"{"name":"job-tree-test","version":"1.0.0"}"#,
        )
        .unwrap();
        std::fs::write(
            ws.join("spawn_tree.js"),
            r#"
const { spawn } = require('child_process');
const child = spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)'], { stdio: 'ignore' });
console.log('GRANDCHILD_PID=' + child.pid);
setInterval(() => {}, 1000);
"#,
        )
        .unwrap();
        let root = std::fs::canonicalize(&ws).unwrap();

        let db_path = tmp.path().join("test.sqlite3");
        let (storage, _) = StorageService::open_and_initialize(&db_path).unwrap();
        let projects = crate::workspace::ProjectService::new(storage.clone()).unwrap();
        let proj = projects.open_project(&root.to_string_lossy()).unwrap();
        let sessions = SessionService::new(storage.clone());
        let sess = sessions
            .create_session(
                &proj.project.id,
                AgentMode::Build,
                ProviderId::Fake,
                "fake-deterministic-v1",
                Some("Tree Test"),
            )
            .unwrap();
        let turn_id = "turn-tree-1";
        let now = crate::events::now_rfc3339();
        storage
            .with_connection(|conn| {
                conn.execute(
                    "INSERT INTO turns (id, session_id, mode, provider_id, model_id, status, started_at, ended_at, cancel_reason, input_tokens, output_tokens, usage_is_estimated, error_code)
                     VALUES (?1, ?2, 'build', 'fake', 'fake-deterministic-v1', 'completed', ?3, ?3, NULL, 0, 0, 0, NULL)",
                    params![turn_id, sess.session.id, now],
                )?;
                Ok(())
            })
            .unwrap();

        let pm = Arc::new(ProcessManager::default());
        let rec = ProcessManager::propose_command(
            &storage,
            &proj.project.id,
            &sess.session.id,
            turn_id,
            &root,
            AgentMode::Build,
            "node",
            &["spawn_tree.js".into()],
            None,
            Some(15_000),
        )
        .unwrap();
        let app = rec.approval.clone().unwrap();

        let pm_cancel = pm.clone();
        let run_id = rec.tool_run_id.clone();
        let grandchild_pid = Arc::new(std::sync::Mutex::new(None::<u32>));
        let pid_slot = grandchild_pid.clone();
        let shutdown = CancellationToken::new();

        let exec_handle = tokio::spawn(async move {
            pm.resolve_and_execute(
                &storage,
                &app.id,
                &app.action_hash,
                ApprovalDecision::Approve,
                AgentMode::Build,
                &proj.project.id,
                &root,
                &shutdown,
                move |_stream, chunk, _trunc, _elapsed| {
                    if let Some(rest) = chunk.strip_prefix("GRANDCHILD_PID=") {
                        if let Ok(pid) = rest.trim().parse::<u32>() {
                            *pid_slot.lock().unwrap() = Some(pid);
                            let _ = pm_cancel.cancel_command(&run_id);
                        }
                    }
                },
            )
            .await
        });

        let outcome = exec_handle.await.unwrap().unwrap();
        assert_eq!(outcome.status, ToolStatus::Cancelled);

        let pid = grandchild_pid
            .lock()
            .unwrap()
            .expect("expected grandchild PID");
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let check = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .unwrap();
        let out_str = String::from_utf8_lossy(&check.stdout);
        assert!(
            !out_str.contains(&pid.to_string()),
            "Grandchild PID {pid} should be terminated by Windows Job Object, got: {out_str}"
        );
    }
}
