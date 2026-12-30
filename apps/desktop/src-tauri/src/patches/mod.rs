use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;

use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::context::policy::{SensitiveFilePolicy, WorkspacePathPolicy};
use crate::domain::{
    AgentMode, ApprovalDecision, ApprovalKind, ApprovalStatus, PatchOperation, PatchStatus,
};
use crate::errors::{AppError, ErrorCode};
use crate::events::now_rfc3339;
use crate::security::sha256_hex;
use crate::storage::StorageService;

pub const MAX_PATCH_FILES: usize = 10;
pub const MAX_PATCH_TOTAL_BYTES: usize = 512 * 1024;
pub const MAX_PATCH_SINGLE_FILE_BYTES: usize = 256 * 1024;
pub const APPROVAL_EXPIRY_SECONDS: i64 = 30 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PatchProposalFileInput {
    pub relative_path: String,
    pub operation: PatchOperation,
    #[serde(default)]
    pub proposed_content: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct PatchFileRecord {
    pub id: String,
    pub patch_id: String,
    pub relative_path: String,
    pub operation: PatchOperation,
    pub unified_diff: String,
    pub preimage_hash: Option<String>,
    pub postimage_hash: Option<String>,
    pub additions: u32,
    pub deletions: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ApprovalRecord {
    pub id: String,
    pub session_id: String,
    pub turn_id: String,
    pub action_kind: ApprovalKind,
    pub target_id: String,
    pub action_hash: String,
    pub status: ApprovalStatus,
    pub created_at: String,
    pub decided_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct PatchRecord {
    pub id: String,
    pub turn_id: String,
    pub session_id: String,
    pub project_id: String,
    pub description: String,
    pub status: PatchStatus,
    pub patch_hash: String,
    pub outcome_summary: Option<String>,
    pub created_at: String,
    pub applied_at: Option<String>,
    pub reverted_at: Option<String>,
    pub files: Vec<PatchFileRecord>,
    pub approval: Option<ApprovalRecord>,
}

#[derive(Debug, Clone)]
struct PreparedPatchFile {
    relative_path: String,
    operation: PatchOperation,
    unified_diff: String,
    preimage_hash: Option<String>,
    postimage_hash: Option<String>,
    preimage_content: Option<String>,
    postimage_content: Option<String>,
    additions: u32,
    deletions: u32,
}

#[derive(Debug, Clone)]
struct StoredPatchFileWithContent {
    record: PatchFileRecord,
    preimage_content: Option<String>,
    postimage_content: Option<String>,
}

pub fn operation_to_str(op: PatchOperation) -> &'static str {
    match op {
        PatchOperation::Create => "create",
        PatchOperation::Modify => "modify",
        PatchOperation::Delete => "delete",
    }
}

pub fn str_to_operation(raw: &str) -> PatchOperation {
    match raw {
        "create" => PatchOperation::Create,
        "delete" => PatchOperation::Delete,
        _ => PatchOperation::Modify,
    }
}

pub fn patch_status_to_str(status: PatchStatus) -> &'static str {
    match status {
        PatchStatus::Proposed => "proposed",
        PatchStatus::AwaitingApproval => "awaiting_approval",
        PatchStatus::Approved => "approved",
        PatchStatus::Rejected => "rejected",
        PatchStatus::Applied => "applied",
        PatchStatus::Reverted => "reverted",
        PatchStatus::Stale => "stale",
        PatchStatus::Failed => "failed",
    }
}

pub fn str_to_patch_status(raw: &str) -> PatchStatus {
    match raw {
        "proposed" => PatchStatus::Proposed,
        "awaiting_approval" => PatchStatus::AwaitingApproval,
        "approved" => PatchStatus::Approved,
        "rejected" => PatchStatus::Rejected,
        "applied" => PatchStatus::Applied,
        "reverted" => PatchStatus::Reverted,
        "stale" => PatchStatus::Stale,
        _ => PatchStatus::Failed,
    }
}

pub fn approval_status_to_str(status: ApprovalStatus) -> &'static str {
    match status {
        ApprovalStatus::Pending => "pending",
        ApprovalStatus::Approved => "approved",
        ApprovalStatus::Rejected => "rejected",
        ApprovalStatus::Stale => "stale",
        ApprovalStatus::Cancelled => "cancelled",
    }
}

pub fn str_to_approval_status(raw: &str) -> ApprovalStatus {
    match raw {
        "pending" => ApprovalStatus::Pending,
        "approved" => ApprovalStatus::Approved,
        "rejected" => ApprovalStatus::Rejected,
        "stale" => ApprovalStatus::Stale,
        _ => ApprovalStatus::Cancelled,
    }
}

pub fn approval_kind_to_str(kind: ApprovalKind) -> &'static str {
    match kind {
        ApprovalKind::ApplyPatch => "apply_patch",
        ApprovalKind::RevertPatch => "revert_patch",
        ApprovalKind::RunCommand => "run_command",
    }
}

pub fn str_to_approval_kind(raw: &str) -> ApprovalKind {
    match raw {
        "revert_patch" => ApprovalKind::RevertPatch,
        "run_command" => ApprovalKind::RunCommand,
        _ => ApprovalKind::ApplyPatch,
    }
}

/// Computes a deterministic canonical SHA-256 hash binding an approval to its exact
/// project, session, turn, action kind, target patch, affected paths, and pre/post hashes.
pub fn compute_action_hash(
    kind: ApprovalKind,
    target_id: &str,
    project_id: &str,
    session_id: &str,
    turn_id: &str,
    files: &[PatchFileRecord],
) -> String {
    let mut sorted = files.to_vec();
    sorted.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    let canonical = serde_json::json!({
        "kind": approval_kind_to_str(kind),
        "target_id": target_id,
        "project_id": project_id,
        "session_id": session_id,
        "turn_id": turn_id,
        "files": sorted.iter().map(|f| serde_json::json!({
            "relative_path": f.relative_path,
            "operation": operation_to_str(f.operation),
            "preimage_hash": f.preimage_hash,
            "postimage_hash": f.postimage_hash,
        })).collect::<Vec<_>>(),
    });
    sha256_hex(canonical.to_string().as_bytes())
}

/// Generates a bounded unified diff and exact line addition/deletion counts from original & new text.
pub fn compute_unified_diff(
    relative_path: &str,
    old_text: &str,
    new_text: &str,
) -> (String, u32, u32) {
    let old_lines: Vec<&str> = if old_text.is_empty() {
        Vec::new()
    } else {
        old_text.lines().collect()
    };
    let new_lines: Vec<&str> = if new_text.is_empty() {
        Vec::new()
    } else {
        new_text.lines().collect()
    };

    // LCS-based diff for clean line-level hunks (bounded by MAX_PATCH_SINGLE_FILE_BYTES)
    let n = old_lines.len();
    let m = new_lines.len();
    let mut additions: u32 = 0;
    let mut deletions: u32 = 0;
    let mut diff_lines = Vec::new();
    diff_lines.push(format!("--- a/{relative_path}"));
    diff_lines.push(format!("+++ b/{relative_path}"));

    if n * m <= 250_000 {
        let mut dp = vec![vec![0usize; m + 1]; n + 1];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                if old_lines[i] == new_lines[j] {
                    dp[i][j] = dp[i + 1][j + 1] + 1;
                } else {
                    dp[i][j] = dp[i + 1][j].max(dp[i][j + 1]);
                }
            }
        }
        diff_lines.push(format!("@@ -1,{n} +1,{m} @@"));
        let (mut i, mut j) = (0usize, 0usize);
        while i < n && j < m {
            if old_lines[i] == new_lines[j] {
                diff_lines.push(format!(" {}", old_lines[i]));
                i += 1;
                j += 1;
            } else if dp[i + 1][j] >= dp[i][j + 1] {
                diff_lines.push(format!("-{}", old_lines[i]));
                deletions += 1;
                i += 1;
            } else {
                diff_lines.push(format!("+{}", new_lines[j]));
                additions += 1;
                j += 1;
            }
        }
        while i < n {
            diff_lines.push(format!("-{}", old_lines[i]));
            deletions += 1;
            i += 1;
        }
        while j < m {
            diff_lines.push(format!("+{}", new_lines[j]));
            additions += 1;
            j += 1;
        }
    } else {
        diff_lines.push(format!("@@ -1,{n} +1,{m} @@"));
        for line in &old_lines {
            diff_lines.push(format!("-{line}"));
            deletions += 1;
        }
        for line in &new_lines {
            diff_lines.push(format!("+{line}"));
            additions += 1;
        }
    }

    (diff_lines.join("\n"), additions, deletions)
}

fn read_checked_utf8(
    policy: &WorkspacePathPolicy,
    abs_path: &Path,
    clean_rel: &str,
) -> Result<String, AppError> {
    let mut file = policy.open_regular_file_checked(abs_path, clean_rel)?;
    let meta = file
        .metadata()
        .map_err(|e| AppError::invalid_input(format!("Cannot inspect '{clean_rel}': {e}")))?;
    if meta.len() as usize > MAX_PATCH_SINGLE_FILE_BYTES {
        return Err(AppError::invalid_input(format!(
            "File '{clean_rel}' exceeds maximum patch file size ({MAX_PATCH_SINGLE_FILE_BYTES} bytes)."
        )));
    }
    let mut buf = Vec::with_capacity(meta.len() as usize);
    file.read_to_end(&mut buf)
        .map_err(|e| AppError::invalid_input(format!("Failed reading '{clean_rel}': {e}")))?;
    if buf.contains(&0) {
        return Err(AppError::invalid_input(format!(
            "Binary file cannot be patched: {clean_rel}"
        )));
    }
    String::from_utf8(buf).map_err(|_| {
        AppError::invalid_input(format!("File '{clean_rel}' is not valid UTF-8 text."))
    })
}

fn is_approval_expired(created_at: &str) -> bool {
    let Ok(parsed) =
        OffsetDateTime::parse(created_at, &time::format_description::well_known::Rfc3339)
    else {
        return true;
    };
    let elapsed = OffsetDateTime::now_utc() - parsed;
    elapsed.whole_seconds() > APPROVAL_EXPIRY_SECONDS
}

fn write_atomic_checked(
    policy: &WorkspacePathPolicy,
    clean_rel: &str,
    content: &str,
) -> Result<(), AppError> {
    let (abs_path, validated_rel) = policy.validate_mutation_target(clean_rel, false)?;
    let parent = abs_path
        .parent()
        .ok_or_else(|| AppError::invalid_input("Target path has no parent directory."))?;
    fs::create_dir_all(parent).map_err(|e| {
        AppError::invalid_input(format!(
            "Failed creating parent directories for '{validated_rel}': {e}"
        ))
    })?;
    policy.verify_no_ancestor_reparse_points(&validated_rel)?;

    let temp_name = format!(
        ".arpcode_tmp_{}_{}",
        std::process::id(),
        Uuid::new_v4().simple()
    );
    let temp_path = parent.join(temp_name);
    let mut temp_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp_path)
        .map_err(|e| {
            AppError::invalid_input(format!(
                "Failed creating temp file for '{validated_rel}': {e}"
            ))
        })?;

    if let Err(e) = temp_file
        .write_all(content.as_bytes())
        .and_then(|_| temp_file.sync_all())
    {
        let _ = fs::remove_file(&temp_path);
        return Err(AppError::invalid_input(format!(
            "Failed writing temp file for '{validated_rel}': {e}"
        )));
    }
    drop(temp_file);

    // Final re-check before rename
    if let Err(e) = policy.verify_no_ancestor_reparse_points(&validated_rel) {
        let _ = fs::remove_file(&temp_path);
        return Err(e);
    }

    if let Err(e) = fs::rename(&temp_path, &abs_path) {
        let _ = fs::remove_file(&temp_path);
        return Err(AppError::invalid_input(format!(
            "Failed replacing '{validated_rel}': {e}"
        )));
    }
    Ok(())
}

pub struct PatchEngine;

impl PatchEngine {
    #[allow(clippy::too_many_arguments)]
    pub fn propose_patch(
        storage: &StorageService,
        project_id: &str,
        session_id: &str,
        turn_id: &str,
        canonical_root: &Path,
        description: &str,
        files_input: Vec<PatchProposalFileInput>,
    ) -> Result<PatchRecord, AppError> {
        if files_input.is_empty() {
            return Err(AppError::invalid_input(
                "Patch proposal must include at least one file.",
            ));
        }
        if files_input.len() > MAX_PATCH_FILES {
            return Err(AppError::invalid_input(format!(
                "Patch proposal exceeds maximum of {MAX_PATCH_FILES} affected files."
            )));
        }

        let policy = WorkspacePathPolicy::new(canonical_root.to_path_buf())?;
        let mut seen_paths = HashSet::new();
        let mut total_bytes: usize = 0;
        let mut prepared = Vec::with_capacity(files_input.len());

        for item in files_input {
            let must_exist = matches!(
                item.operation,
                PatchOperation::Modify | PatchOperation::Delete
            );
            let (abs_path, clean_rel) =
                policy.validate_mutation_target(&item.relative_path, must_exist)?;

            if !seen_paths.insert(clean_rel.to_ascii_lowercase()) {
                return Err(AppError::invalid_input(format!(
                    "Duplicate target path in patch proposal: {clean_rel}"
                )));
            }

            let (preimage_content, preimage_hash) = if must_exist {
                let text = read_checked_utf8(&policy, &abs_path, &clean_rel)?;
                if let Some(reason) = SensitiveFilePolicy::check_content_sample(&text) {
                    return Err(AppError::new(
                        ErrorCode::PermissionDenied,
                        format!("Patch blocked on '{clean_rel}': {}", reason.message()),
                        false,
                    ));
                }
                let hash = sha256_hex(text.as_bytes());
                (Some(text), Some(hash))
            } else {
                if fs::symlink_metadata(&abs_path).is_ok() {
                    return Err(AppError::new(
                        ErrorCode::PatchConflict,
                        format!("Cannot create file that already exists: {clean_rel}"),
                        false,
                    ));
                }
                (None, None)
            };

            let (postimage_content, postimage_hash) = match item.operation {
                PatchOperation::Delete => (None, None),
                PatchOperation::Create | PatchOperation::Modify => {
                    let next = item.proposed_content.ok_or_else(|| {
                        AppError::invalid_input(format!(
                            "Operation '{}' requires proposed_content for '{clean_rel}'.",
                            operation_to_str(item.operation)
                        ))
                    })?;
                    if next.len() > MAX_PATCH_SINGLE_FILE_BYTES {
                        return Err(AppError::invalid_input(format!(
                            "Proposed content for '{clean_rel}' exceeds {MAX_PATCH_SINGLE_FILE_BYTES} bytes."
                        )));
                    }
                    if next.as_bytes().contains(&0) {
                        return Err(AppError::invalid_input(format!(
                            "Proposed content for '{clean_rel}' contains NUL bytes."
                        )));
                    }
                    if let Some(reason) = SensitiveFilePolicy::check_content_sample(&next) {
                        return Err(AppError::new(
                            ErrorCode::PermissionDenied,
                            format!("Proposed patch contains restricted credential pattern in '{clean_rel}': {}", reason.message()),
                            false,
                        ));
                    }
                    let hash = sha256_hex(next.as_bytes());
                    (Some(next), Some(hash))
                }
            };

            total_bytes += postimage_content.as_ref().map_or(0, |s| s.len());
            if total_bytes > MAX_PATCH_TOTAL_BYTES {
                return Err(AppError::invalid_input(format!(
                    "Patch proposal exceeds maximum total size ({MAX_PATCH_TOTAL_BYTES} bytes)."
                )));
            }

            let old_str = preimage_content.as_deref().unwrap_or("");
            let new_str = postimage_content.as_deref().unwrap_or("");
            let (unified_diff, additions, deletions) =
                compute_unified_diff(&clean_rel, old_str, new_str);

            prepared.push(PreparedPatchFile {
                relative_path: clean_rel,
                operation: item.operation,
                unified_diff,
                preimage_hash,
                postimage_hash,
                preimage_content,
                postimage_content,
                additions,
                deletions,
            });
        }

        let patch_id = Uuid::new_v4().to_string();
        let approval_id = Uuid::new_v4().to_string();
        let created_at = now_rfc3339();
        let desc = description.trim().to_string();

        let file_records: Vec<PatchFileRecord> = prepared
            .iter()
            .map(|p| PatchFileRecord {
                id: Uuid::new_v4().to_string(),
                patch_id: patch_id.clone(),
                relative_path: p.relative_path.clone(),
                operation: p.operation,
                unified_diff: p.unified_diff.clone(),
                preimage_hash: p.preimage_hash.clone(),
                postimage_hash: p.postimage_hash.clone(),
                additions: p.additions,
                deletions: p.deletions,
            })
            .collect();

        let patch_hash = compute_action_hash(
            ApprovalKind::ApplyPatch,
            &patch_id,
            project_id,
            session_id,
            turn_id,
            &file_records,
        );
        let action_hash = patch_hash.clone();

        storage.with_connection(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute(
                "INSERT INTO patches (id, turn_id, status, patch_hash, outcome_summary, created_at, applied_at, reverted_at, description)
                 VALUES (?1, ?2, 'awaiting_approval', ?3, NULL, ?4, NULL, NULL, ?5)",
                params![patch_id, turn_id, patch_hash, created_at, desc],
            )?;

            for (idx, p) in prepared.iter().enumerate() {
                let rec = &file_records[idx];
                tx.execute(
                    "INSERT INTO patch_files (id, patch_id, relative_path, operation, unified_diff, preimage_hash, postimage_hash, additions, deletions, preimage_content, postimage_content)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        rec.id,
                        patch_id,
                        rec.relative_path,
                        operation_to_str(rec.operation),
                        rec.unified_diff,
                        rec.preimage_hash,
                        rec.postimage_hash,
                        rec.additions as i64,
                        rec.deletions as i64,
                        p.preimage_content,
                        p.postimage_content,
                    ],
                )?;
            }

            let payload_json = serde_json::json!({
                "project_id": project_id,
                "patch_id": patch_id,
                "file_count": file_records.len(),
            })
            .to_string();

            tx.execute(
                "INSERT INTO approvals (id, session_id, turn_id, action_kind, target_id, action_hash, payload_json, status, created_at, decided_at)
                 VALUES (?1, ?2, ?3, 'apply_patch', ?4, ?5, ?6, 'pending', ?7, NULL)",
                params![approval_id, session_id, turn_id, patch_id, action_hash, payload_json, created_at],
            )?;
            tx.commit()?;
            Ok(())
        })?;

        Ok(PatchRecord {
            id: patch_id.clone(),
            turn_id: turn_id.to_string(),
            session_id: session_id.to_string(),
            project_id: project_id.to_string(),
            description: desc,
            status: PatchStatus::AwaitingApproval,
            patch_hash,
            outcome_summary: None,
            created_at: created_at.clone(),
            applied_at: None,
            reverted_at: None,
            files: file_records,
            approval: Some(ApprovalRecord {
                id: approval_id,
                session_id: session_id.to_string(),
                turn_id: turn_id.to_string(),
                action_kind: ApprovalKind::ApplyPatch,
                target_id: patch_id,
                action_hash,
                status: ApprovalStatus::Pending,
                created_at,
                decided_at: None,
            }),
        })
    }

    pub fn list_session_patches(
        storage: &StorageService,
        session_id: &str,
    ) -> Result<Vec<PatchRecord>, AppError> {
        storage.with_connection(|conn| {
            let mut stmt = conn.prepare(
                "SELECT p.id, p.turn_id, s.id, s.project_id, p.description, p.status, p.patch_hash, p.outcome_summary, p.created_at, p.applied_at, p.reverted_at
                 FROM patches p
                 INNER JOIN turns t ON t.id = p.turn_id
                 INNER JOIN sessions s ON s.id = t.session_id
                 WHERE s.id = ?1
                 ORDER BY p.created_at ASC",
            )?;
            let rows = stmt.query_map(params![session_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, Option<String>>(9)?,
                    row.get::<_, Option<String>>(10)?,
                ))
            })?;

            let mut out = Vec::new();
            for row in rows {
                let (
                    id,
                    turn_id,
                    sess_id,
                    project_id,
                    description,
                    status_raw,
                    patch_hash,
                    outcome_summary,
                    created_at,
                    applied_at,
                    reverted_at,
                ) = row?;
                let files = load_patch_files(conn, &id)?
                    .into_iter()
                    .map(|f| f.record)
                    .collect();
                let approval = load_latest_approval_for_target(conn, &id)?;
                out.push(PatchRecord {
                    id,
                    turn_id,
                    session_id: sess_id,
                    project_id,
                    description,
                    status: str_to_patch_status(&status_raw),
                    patch_hash,
                    outcome_summary,
                    created_at,
                    applied_at,
                    reverted_at,
                    files,
                    approval,
                });
            }
            Ok(out)
        })
    }

    pub fn get_patch(storage: &StorageService, patch_id: &str) -> Result<PatchRecord, AppError> {
        storage.with_connection(|conn| load_patch_record(conn, patch_id))
    }

    pub fn reject_patch(
        storage: &StorageService,
        patch_id: &str,
        expected_project_id: &str,
    ) -> Result<PatchRecord, AppError> {
        let decided_at = now_rfc3339();
        storage.with_connection(|conn| {
            let patch = load_patch_record(conn, patch_id)?;
            if patch.project_id != expected_project_id {
                return Err(AppError::new(
                    ErrorCode::PermissionDenied,
                    "Patch does not belong to the active project.",
                    false,
                ));
            }
            if !matches!(patch.status, PatchStatus::Proposed | PatchStatus::AwaitingApproval) {
                return Err(AppError::new(
                    ErrorCode::StaleApproval,
                    format!("Patch '{}' cannot be rejected in state '{:?}'.", patch_id, patch.status),
                    false,
                ));
            }
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute(
                "UPDATE patches SET status = 'rejected', outcome_summary = 'Rejected by user without modifying workspace.' WHERE id = ?1",
                params![patch_id],
            )?;
            tx.execute(
                "UPDATE approvals SET status = 'rejected', decided_at = ?1 WHERE target_id = ?2 AND status = 'pending'",
                params![decided_at, patch_id],
            )?;
            tx.commit()?;
            load_patch_record(conn, patch_id)
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn resolve_approval(
        storage: &StorageService,
        approval_id: &str,
        action_hash: &str,
        decision: ApprovalDecision,
        active_mode: AgentMode,
        active_project_id: &str,
        canonical_root: &Path,
    ) -> Result<PatchRecord, AppError> {
        if decision == ApprovalDecision::Approve && active_mode == AgentMode::Plan {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                "Plan mode is strictly read-only; switch to Build mode to apply or revert patches.",
                false,
            ));
        }

        let approval = storage.with_connection(|conn| load_approval_by_id(conn, approval_id))?;
        let patch = Self::get_patch(storage, &approval.target_id)?;

        if patch.project_id != active_project_id {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                "Approval does not match the active workspace project.",
                false,
            ));
        }
        if approval.action_hash != action_hash {
            return Err(AppError::new(
                ErrorCode::StaleApproval,
                "Approval action hash mismatch; the requested patch changed.",
                false,
            ));
        }
        if approval.status != ApprovalStatus::Pending {
            return Err(AppError::new(
                ErrorCode::StaleApproval,
                "Approval has already been consumed, rejected, or cancelled.",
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
                Ok(())
            });
            return Err(AppError::new(
                ErrorCode::StaleApproval,
                "Approval expired; request a fresh patch proposal.",
                false,
            ));
        }

        let expected_hash = compute_action_hash(
            approval.action_kind,
            &patch.id,
            &patch.project_id,
            &patch.session_id,
            &patch.turn_id,
            &patch.files,
        );
        if expected_hash != action_hash {
            return Err(AppError::new(
                ErrorCode::StaleApproval,
                "Canonical action hash verification failed.",
                false,
            ));
        }

        if decision == ApprovalDecision::Reject {
            if approval.action_kind == ApprovalKind::RevertPatch {
                let decided_at = now_rfc3339();
                storage.with_connection(|conn| {
                    conn.execute(
                        "UPDATE approvals SET status = 'rejected', decided_at = ?1 WHERE id = ?2",
                        params![decided_at, approval_id],
                    )?;
                    Ok(())
                })?;
                return Self::get_patch(storage, &patch.id);
            }
            return Self::reject_patch(storage, &patch.id, active_project_id);
        }

        match approval.action_kind {
            ApprovalKind::ApplyPatch => {
                Self::apply_verified_patch(storage, &patch.id, approval_id, canonical_root)
            }
            ApprovalKind::RevertPatch => {
                Self::revert_verified_patch(storage, &patch.id, approval_id, canonical_root)
            }
            ApprovalKind::RunCommand => Err(AppError::new(
                ErrorCode::PermissionDenied,
                "Terminal command execution is disabled in Slice 7 (scheduled for Slice 8).",
                false,
            )),
        }
    }

    fn apply_verified_patch(
        storage: &StorageService,
        patch_id: &str,
        approval_id: &str,
        canonical_root: &Path,
    ) -> Result<PatchRecord, AppError> {
        let policy = WorkspacePathPolicy::new(canonical_root.to_path_buf())?;
        let stored_files = storage.with_connection(|conn| load_patch_files(conn, patch_id))?;

        // Phase 1: Re-validate every file and preimage hash before touching disk
        for f in &stored_files {
            let must_exist = matches!(
                f.record.operation,
                PatchOperation::Modify | PatchOperation::Delete
            );
            let (abs_path, clean_rel) =
                policy.validate_mutation_target(&f.record.relative_path, must_exist)?;

            if must_exist {
                let current_text = read_checked_utf8(&policy, &abs_path, &clean_rel)?;
                let current_hash = sha256_hex(current_text.as_bytes());
                if f.record.preimage_hash.as_deref() != Some(current_hash.as_str()) {
                    mark_stale(
                        storage,
                        patch_id,
                        approval_id,
                        &format!("Stale patch: '{clean_rel}' changed on disk since proposal."),
                    )?;
                    return Err(AppError::new(
                        ErrorCode::StalePatch,
                        format!("Stale patch: '{clean_rel}' changed on disk since proposal. Original contents preserved."),
                        false,
                    ));
                }
            } else if fs::symlink_metadata(&abs_path).is_ok() {
                mark_stale(
                    storage,
                    patch_id,
                    approval_id,
                    &format!("Stale patch: '{clean_rel}' already exists on disk."),
                )?;
                return Err(AppError::new(
                    ErrorCode::StalePatch,
                    format!("Stale patch: '{clean_rel}' already exists on disk."),
                    false,
                ));
            }
        }

        // Phase 2: Apply writes sequentially with best-effort guarded rollback on mid-patch failure
        let mut applied_so_far: Vec<&StoredPatchFileWithContent> = Vec::new();
        for f in &stored_files {
            let write_res: Result<(), AppError> = match f.record.operation {
                PatchOperation::Create | PatchOperation::Modify => {
                    let next = f.postimage_content.as_deref().ok_or_else(|| {
                        AppError::internal("Missing stored postimage content for patch.")
                    })?;
                    write_atomic_checked(&policy, &f.record.relative_path, next)
                }
                PatchOperation::Delete => {
                    let (abs_path, clean_rel) =
                        policy.validate_mutation_target(&f.record.relative_path, true)?;
                    fs::remove_file(&abs_path).map_err(|e| {
                        AppError::invalid_input(format!("Failed deleting '{clean_rel}': {e}"))
                    })
                }
            };

            if let Err(err) = write_res {
                // Attempt rollback only when current file hash still equals our newly written hash
                let mut rolled_back = 0usize;
                for prev in applied_so_far.iter().rev() {
                    if rollback_single_file(&policy, prev).is_ok() {
                        rolled_back += 1;
                    }
                }
                let now = now_rfc3339();
                let summary = format!(
                    "Patch failed on '{}': {} (rolled back {} of {} prior file(s)).",
                    f.record.relative_path,
                    err.message,
                    rolled_back,
                    applied_so_far.len()
                );
                let _ = storage.with_connection(|conn| {
                    conn.execute(
                        "UPDATE patches SET status = 'failed', outcome_summary = ?1 WHERE id = ?2",
                        params![summary, patch_id],
                    )?;
                    conn.execute(
                        "UPDATE approvals SET status = 'cancelled', decided_at = ?1 WHERE id = ?2",
                        params![now, approval_id],
                    )?;
                    Ok(())
                });
                return Err(err);
            }
            applied_so_far.push(f);
        }

        // Phase 3: Verify resulting postimage hashes on disk
        for f in &stored_files {
            if matches!(
                f.record.operation,
                PatchOperation::Create | PatchOperation::Modify
            ) {
                let (abs_path, clean_rel) =
                    policy.validate_mutation_target(&f.record.relative_path, true)?;
                let disk_text = read_checked_utf8(&policy, &abs_path, &clean_rel)?;
                let disk_hash = sha256_hex(disk_text.as_bytes());
                if f.record.postimage_hash.as_deref() != Some(disk_hash.as_str()) {
                    return Err(AppError::internal(format!(
                        "Postimage verification failed on '{clean_rel}'."
                    )));
                }
            }
        }

        let now = now_rfc3339();
        let summary = format!("Applied {} file(s) cleanly.", stored_files.len());
        storage.with_connection(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute(
                "UPDATE approvals SET status = 'approved', decided_at = ?1 WHERE id = ?2",
                params![now, approval_id],
            )?;
            tx.execute(
                "UPDATE patches SET status = 'applied', applied_at = ?1, outcome_summary = ?2 WHERE id = ?3",
                params![now, summary, patch_id],
            )?;
            tx.commit()?;
            load_patch_record(conn, patch_id)
        })
    }

    pub fn request_revert_approval(
        storage: &StorageService,
        patch_id: &str,
        active_project_id: &str,
        canonical_root: &Path,
    ) -> Result<PatchRecord, AppError> {
        let patch = Self::get_patch(storage, patch_id)?;
        if patch.project_id != active_project_id {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                "Patch does not belong to the active project.",
                false,
            ));
        }
        if patch.status != PatchStatus::Applied {
            return Err(AppError::new(
                ErrorCode::StalePatch,
                "Only applied patches can be reverted.",
                false,
            ));
        }

        let policy = WorkspacePathPolicy::new(canonical_root.to_path_buf())?;
        let stored_files = storage.with_connection(|conn| load_patch_files(conn, patch_id))?;

        // Check current disk state matches postimage_hash before offering revert
        for f in &stored_files {
            match f.record.operation {
                PatchOperation::Create | PatchOperation::Modify => {
                    let (abs_path, clean_rel) =
                        policy.validate_mutation_target(&f.record.relative_path, true)?;
                    let current = read_checked_utf8(&policy, &abs_path, &clean_rel)?;
                    let current_hash = sha256_hex(current.as_bytes());
                    if f.record.postimage_hash.as_deref() != Some(current_hash.as_str()) {
                        return Err(AppError::new(
                            ErrorCode::StalePatch,
                            format!(
                                "Cannot revert '{clean_rel}': file changed on disk after patch was applied."
                            ),
                            false,
                        ));
                    }
                }
                PatchOperation::Delete => {
                    let (abs_path, clean_rel) =
                        policy.validate_mutation_target(&f.record.relative_path, false)?;
                    if fs::symlink_metadata(&abs_path).is_ok() {
                        return Err(AppError::new(
                            ErrorCode::StalePatch,
                            format!(
                                "Cannot revert deletion of '{clean_rel}': a new file now exists at that path."
                            ),
                            false,
                        ));
                    }
                }
            }
        }

        let approval_id = Uuid::new_v4().to_string();
        let created_at = now_rfc3339();
        let action_hash = compute_action_hash(
            ApprovalKind::RevertPatch,
            &patch.id,
            &patch.project_id,
            &patch.session_id,
            &patch.turn_id,
            &patch.files,
        );
        let payload_json = serde_json::json!({
            "project_id": patch.project_id,
            "patch_id": patch.id,
            "file_count": patch.files.len(),
        })
        .to_string();

        storage.with_connection(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute(
                "UPDATE approvals SET status = 'cancelled', decided_at = ?1 WHERE target_id = ?2 AND action_kind = 'revert_patch' AND status = 'pending'",
                params![created_at, patch.id],
            )?;
            tx.execute(
                "INSERT INTO approvals (id, session_id, turn_id, action_kind, target_id, action_hash, payload_json, status, created_at, decided_at)
                 VALUES (?1, ?2, ?3, 'revert_patch', ?4, ?5, ?6, 'pending', ?7, NULL)",
                params![
                    approval_id,
                    patch.session_id,
                    patch.turn_id,
                    patch.id,
                    action_hash,
                    payload_json,
                    created_at
                ],
            )?;
            tx.commit()?;
            load_patch_record(conn, patch_id)
        })
    }

    fn revert_verified_patch(
        storage: &StorageService,
        patch_id: &str,
        approval_id: &str,
        canonical_root: &Path,
    ) -> Result<PatchRecord, AppError> {
        let policy = WorkspacePathPolicy::new(canonical_root.to_path_buf())?;
        let stored_files = storage.with_connection(|conn| load_patch_files(conn, patch_id))?;

        // Re-check postimage matches before reverting
        for f in &stored_files {
            match f.record.operation {
                PatchOperation::Create | PatchOperation::Modify => {
                    let (abs_path, clean_rel) =
                        policy.validate_mutation_target(&f.record.relative_path, true)?;
                    let current = read_checked_utf8(&policy, &abs_path, &clean_rel)?;
                    let current_hash = sha256_hex(current.as_bytes());
                    if f.record.postimage_hash.as_deref() != Some(current_hash.as_str()) {
                        return Err(AppError::new(
                            ErrorCode::StalePatch,
                            format!(
                                "Cannot revert '{clean_rel}': file changed on disk since approval."
                            ),
                            false,
                        ));
                    }
                }
                PatchOperation::Delete => {
                    let (abs_path, clean_rel) =
                        policy.validate_mutation_target(&f.record.relative_path, false)?;
                    if fs::symlink_metadata(&abs_path).is_ok() {
                        return Err(AppError::new(
                            ErrorCode::StalePatch,
                            format!(
                                "Cannot revert deletion of '{clean_rel}': a new file now exists at that path."
                            ),
                            false,
                        ));
                    }
                }
            }
        }

        for f in &stored_files {
            rollback_single_file(&policy, f)?;
        }

        let now = now_rfc3339();
        let summary = format!("Reverted {} file(s) safely.", stored_files.len());
        storage.with_connection(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute(
                "UPDATE approvals SET status = 'approved', decided_at = ?1 WHERE id = ?2",
                params![now, approval_id],
            )?;
            tx.execute(
                "UPDATE patches SET status = 'reverted', reverted_at = ?1, outcome_summary = ?2 WHERE id = ?3",
                params![now, summary, patch_id],
            )?;
            tx.commit()?;
            load_patch_record(conn, patch_id)
        })
    }
}

fn rollback_single_file(
    policy: &WorkspacePathPolicy,
    f: &StoredPatchFileWithContent,
) -> Result<(), AppError> {
    match f.record.operation {
        PatchOperation::Modify | PatchOperation::Delete => {
            let prev = f.preimage_content.as_deref().ok_or_else(|| {
                AppError::internal("Missing stored preimage content for patch revert.")
            })?;
            write_atomic_checked(policy, &f.record.relative_path, prev)
        }
        PatchOperation::Create => {
            let (abs_path, clean_rel) =
                policy.validate_mutation_target(&f.record.relative_path, true)?;
            let current = read_checked_utf8(policy, &abs_path, &clean_rel)?;
            let current_hash = sha256_hex(current.as_bytes());
            if f.record.postimage_hash.as_deref() != Some(current_hash.as_str()) {
                return Err(AppError::new(
                    ErrorCode::StalePatch,
                    format!("Cannot remove '{clean_rel}': modified externally after creation."),
                    false,
                ));
            }
            fs::remove_file(&abs_path).map_err(|e| {
                AppError::invalid_input(format!("Failed removing created file '{clean_rel}': {e}"))
            })
        }
    }
}

fn mark_stale(
    storage: &StorageService,
    patch_id: &str,
    approval_id: &str,
    reason: &str,
) -> Result<(), AppError> {
    let now = now_rfc3339();
    storage.with_connection(|conn| {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "UPDATE patches SET status = 'stale', outcome_summary = ?1 WHERE id = ?2",
            params![reason, patch_id],
        )?;
        tx.execute(
            "UPDATE approvals SET status = 'stale', decided_at = ?1 WHERE id = ?2",
            params![now, approval_id],
        )?;
        tx.commit()?;
        Ok(())
    })
}

fn load_patch_files(
    conn: &rusqlite::Connection,
    patch_id: &str,
) -> Result<Vec<StoredPatchFileWithContent>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, patch_id, relative_path, operation, unified_diff, preimage_hash, postimage_hash, additions, deletions, preimage_content, postimage_content
         FROM patch_files WHERE patch_id = ?1 ORDER BY relative_path ASC",
    )?;
    let rows = stmt.query_map(params![patch_id], |row| {
        Ok(StoredPatchFileWithContent {
            record: PatchFileRecord {
                id: row.get(0)?,
                patch_id: row.get(1)?,
                relative_path: row.get(2)?,
                operation: str_to_operation(&row.get::<_, String>(3)?),
                unified_diff: row.get(4)?,
                preimage_hash: row.get(5)?,
                postimage_hash: row.get(6)?,
                additions: row.get::<_, i64>(7)?.max(0) as u32,
                deletions: row.get::<_, i64>(8)?.max(0) as u32,
            },
            preimage_content: row.get(9)?,
            postimage_content: row.get(10)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

fn load_latest_approval_for_target(
    conn: &rusqlite::Connection,
    patch_id: &str,
) -> Result<Option<ApprovalRecord>, AppError> {
    let row = conn
        .query_row(
            "SELECT id, session_id, turn_id, action_kind, target_id, action_hash, status, created_at, decided_at
             FROM approvals WHERE target_id = ?1 ORDER BY created_at DESC LIMIT 1",
            params![patch_id],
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
        .optional()?;
    Ok(row)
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

fn load_patch_record(conn: &rusqlite::Connection, patch_id: &str) -> Result<PatchRecord, AppError> {
    let row = conn
        .query_row(
            "SELECT p.id, p.turn_id, s.id, s.project_id, p.description, p.status, p.patch_hash, p.outcome_summary, p.created_at, p.applied_at, p.reverted_at
             FROM patches p
             INNER JOIN turns t ON t.id = p.turn_id
             INNER JOIN sessions s ON s.id = t.session_id
             WHERE p.id = ?1",
            params![patch_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, Option<String>>(9)?,
                    row.get::<_, Option<String>>(10)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Patch record not found.", false))?;

    let files = load_patch_files(conn, patch_id)?
        .into_iter()
        .map(|f| f.record)
        .collect();
    let approval = load_latest_approval_for_target(conn, patch_id)?;

    Ok(PatchRecord {
        id: row.0,
        turn_id: row.1,
        session_id: row.2,
        project_id: row.3,
        description: row.4,
        status: str_to_patch_status(&row.5),
        patch_hash: row.6,
        outcome_summary: row.7,
        created_at: row.8,
        applied_at: row.9,
        reverted_at: row.10,
        files,
        approval,
    })
}
