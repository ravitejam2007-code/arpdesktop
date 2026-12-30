use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::errors::{AppError, ErrorCode};
use crate::events::now_rfc3339;
use crate::git::{GitService, GitStatusSummary};
use crate::storage::StorageService;

const ACTIVE_PROJECT_SETTING_KEY: &str = "active_project_id";
const MAX_RECENT_PROJECTS: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ProjectSummary {
    pub id: String,
    pub display_name: String,
    pub selected_path: String,
    pub canonical_path: String,
    pub git_root: Option<String>,
    pub created_at: String,
    pub last_opened_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ProjectOpenResponse {
    pub project: ProjectSummary,
    pub git_status: GitStatusSummary,
    pub recent_projects: Vec<ProjectSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ActiveProjectResponse {
    pub active_project: Option<ProjectSummary>,
    pub git_status: Option<GitStatusSummary>,
    pub accessibility_error: Option<String>,
    pub recent_projects: Vec<ProjectSummary>,
}

/// Manages local workspace selection, canonical root validation, SQLite project persistence,
/// active project restoration, and read-only Git status inspection.
#[derive(Clone)]
pub struct ProjectService {
    storage: StorageService,
    active_project_id: Arc<Mutex<Option<String>>>,
}

impl ProjectService {
    pub fn new(storage: StorageService) -> Result<Self, AppError> {
        let active_id = load_active_project_setting(&storage)?;
        Ok(Self {
            storage,
            active_project_id: Arc::new(Mutex::new(active_id)),
        })
    }

    pub fn open_project(&self, selected_path: &str) -> Result<ProjectOpenResponse, AppError> {
        let canonical = validate_and_canonicalize_dir(selected_path)?;
        let canonical_str = canonical.to_string_lossy().to_string();
        let display_name = canonical
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| canonical_str.clone());

        let git_status = GitService::inspect(&canonical);
        let now = now_rfc3339();
        let selected_clean = selected_path.trim().to_string();

        let project = self.storage.with_connection(|conn| {
            let tx = conn
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                .map_err(|e| AppError::storage(format!("Failed to begin project_open tx: {e}")))?;

            let existing_id: Option<String> = tx
                .query_row(
                    "SELECT id FROM projects WHERE canonical_path = ?1",
                    params![canonical_str],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| AppError::storage(format!("Failed to query existing project: {e}")))?;

            let project_id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
            let git_root = git_status.git_root.clone();

            tx.execute(
                "INSERT INTO projects (id, display_name, selected_path, canonical_path, git_root, created_at, last_opened_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(canonical_path) DO UPDATE SET
                   display_name = excluded.display_name,
                   selected_path = excluded.selected_path,
                   git_root = excluded.git_root,
                   last_opened_at = excluded.last_opened_at",
                params![
                    project_id,
                    display_name,
                    selected_clean,
                    canonical_str,
                    git_root,
                    now,
                    now
                ],
            )
            .map_err(|e| AppError::storage(format!("Failed to upsert project: {e}")))?;

            let active_json = serde_json::to_string(&project_id)
                .map_err(|e| AppError::storage(format!("Failed to serialize active_project_id: {e}")))?;
            tx.execute(
                "INSERT INTO settings (key, value_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET
                   value_json = excluded.value_json,
                   updated_at = excluded.updated_at",
                params![ACTIVE_PROJECT_SETTING_KEY, active_json, now],
            )
            .map_err(|e| AppError::storage(format!("Failed to save active_project_id setting: {e}")))?;

            let saved = query_project_by_id(&tx, &project_id)?
                .ok_or_else(|| AppError::storage("Saved project missing after upsert"))?;

            tx.commit()
                .map_err(|e| AppError::storage(format!("Failed to commit project_open tx: {e}")))?;

            Ok(saved)
        })?;

        if let Ok(mut guard) = self.active_project_id.lock() {
            *guard = Some(project.id.clone());
        }

        let recent_projects = self.list_recent_projects()?;
        Ok(ProjectOpenResponse {
            project,
            git_status,
            recent_projects,
        })
    }

    pub fn get_project(&self, project_id: &str) -> Result<ProjectSummary, AppError> {
        self.storage
            .with_connection(|conn| query_project_by_id(conn, project_id))?
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::NotFound,
                    format!("Project '{project_id}' not found."),
                    false,
                )
            })
    }

    pub fn get_active_project(&self) -> Result<ActiveProjectResponse, AppError> {
        let active_id = self
            .active_project_id
            .lock()
            .map_err(|_| AppError::storage("Active project lock poisoned"))?
            .clone();

        let recent_projects = self.list_recent_projects()?;

        let Some(project_id) = active_id else {
            return Ok(ActiveProjectResponse {
                active_project: None,
                git_status: None,
                accessibility_error: None,
                recent_projects,
            });
        };

        let found = self
            .storage
            .with_connection(|conn| query_project_by_id(conn, &project_id))?;
        let Some(project) = found else {
            self.clear_active_project_setting()?;
            return Ok(ActiveProjectResponse {
                active_project: None,
                git_status: None,
                accessibility_error: None,
                recent_projects,
            });
        };

        match validate_and_canonicalize_dir(&project.canonical_path) {
            Ok(canonical) => {
                let git_status = GitService::inspect(&canonical);
                Ok(ActiveProjectResponse {
                    active_project: Some(project),
                    git_status: Some(git_status),
                    accessibility_error: None,
                    recent_projects,
                })
            }
            Err(err) => Ok(ActiveProjectResponse {
                active_project: Some(project),
                git_status: None,
                accessibility_error: Some(err.message),
                recent_projects,
            }),
        }
    }

    pub fn close_project(&self, project_id: &str) -> Result<ActiveProjectResponse, AppError> {
        let trimmed = project_id.trim();
        if trimmed.is_empty() {
            return Err(AppError::invalid_input("project_id must not be empty"));
        }

        let exists = self
            .storage
            .with_connection(|conn| query_project_by_id(conn, trimmed))?;
        if exists.is_none() {
            return Err(AppError::new(
                ErrorCode::NotFound,
                format!("Project '{trimmed}' was not found"),
                false,
            ));
        }

        let current_active = self
            .active_project_id
            .lock()
            .map_err(|_| AppError::storage("Active project lock poisoned"))?
            .clone();

        if current_active.as_deref() == Some(trimmed) {
            self.clear_active_project_setting()?;
        }

        self.get_active_project()
    }

    pub fn get_git_status(&self, project_id: &str) -> Result<GitStatusSummary, AppError> {
        let trimmed = project_id.trim();
        if trimmed.is_empty() {
            return Err(AppError::invalid_input("project_id must not be empty"));
        }

        let project = self
            .storage
            .with_connection(|conn| query_project_by_id(conn, trimmed))?
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::NotFound,
                    format!("Project '{trimmed}' was not found"),
                    false,
                )
            })?;

        let canonical = validate_and_canonicalize_dir(&project.canonical_path)?;
        let status = GitService::inspect(&canonical);

        // Keep persisted git_root synchronized if repository status changed outside ARPCODE.
        if status.git_root != project.git_root {
            let new_root = status.git_root.clone();
            let id_copy = project.id.clone();
            let _ = self.storage.with_connection(|conn| {
                conn.execute(
                    "UPDATE projects SET git_root = ?1 WHERE id = ?2",
                    params![new_root, id_copy],
                )
                .map_err(|e| AppError::storage(format!("Failed to update git_root: {e}")))
            });
        }

        Ok(status)
    }

    pub fn resolve_project_root_by_id(
        &self,
        project_id: &str,
    ) -> Result<(String, PathBuf), AppError> {
        let trimmed = project_id.trim();
        if trimmed.is_empty() {
            return Err(AppError::invalid_input("project_id must not be empty"));
        }
        let project = self
            .storage
            .with_connection(|conn| query_project_by_id(conn, trimmed))?
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::NotFound,
                    format!("Project '{trimmed}' was not found"),
                    false,
                )
            })?;
        let canonical = validate_and_canonicalize_dir(&project.canonical_path)?;
        Ok((project.id, canonical))
    }

    pub fn list_recent_projects(&self) -> Result<Vec<ProjectSummary>, AppError> {
        self.storage.with_connection(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, display_name, selected_path, canonical_path, git_root, created_at, last_opened_at
                     FROM projects
                     ORDER BY last_opened_at DESC
                     LIMIT ?1",
                )
                .map_err(|e| AppError::storage(format!("Failed to prepare recent projects query: {e}")))?;

            let rows = stmt
                .query_map(params![MAX_RECENT_PROJECTS as i64], map_project_row)
                .map_err(|e| AppError::storage(format!("Failed to query recent projects: {e}")))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| AppError::storage(format!("Failed to map project rows: {e}")))?;

            Ok(rows)
        })
    }

    fn clear_active_project_setting(&self) -> Result<(), AppError> {
        self.storage.with_connection(|conn| {
            conn.execute(
                "DELETE FROM settings WHERE key = ?1",
                params![ACTIVE_PROJECT_SETTING_KEY],
            )
            .map_err(|e| {
                AppError::storage(format!("Failed to clear active project setting: {e}"))
            })?;
            Ok(())
        })?;
        if let Ok(mut guard) = self.active_project_id.lock() {
            *guard = None;
        }
        Ok(())
    }
}

/// Validates that `selected_path` resolves to an existing, readable directory and returns
/// its canonical path (`dunce::canonicalize` normalizes Windows `\\?\` drive paths while preserving symlink/junction resolution).
pub fn validate_and_canonicalize_dir(selected_path: &str) -> Result<PathBuf, AppError> {
    let trimmed = selected_path.trim();
    if trimmed.is_empty() {
        return Err(AppError::invalid_input(
            "Project directory path must not be empty",
        ));
    }
    if trimmed.contains('\0') {
        return Err(AppError::invalid_input(
            "Project directory path contains invalid null byte",
        ));
    }

    let raw = Path::new(trimmed);
    let meta = std::fs::symlink_metadata(raw).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => AppError::new(
            ErrorCode::NotFound,
            format!("Selected folder does not exist: {trimmed}"),
            false,
        ),
        std::io::ErrorKind::PermissionDenied => {
            AppError::permission_denied(format!("Permission denied accessing folder: {trimmed}"))
        }
        _ => AppError::invalid_input(format!("Invalid folder path '{trimmed}': {e}")),
    })?;

    let canonical = dunce::canonicalize(raw).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => AppError::new(
            ErrorCode::NotFound,
            format!(
                "Selected folder target does not exist (broken link or moved directory): {trimmed}"
            ),
            false,
        ),
        std::io::ErrorKind::PermissionDenied => {
            AppError::permission_denied(format!("Permission denied resolving folder: {trimmed}"))
        }
        _ => AppError::invalid_input(format!(
            "Could not resolve canonical path for '{trimmed}': {e}"
        )),
    })?;

    let target_meta = std::fs::metadata(&canonical).map_err(|e| {
        AppError::new(
            ErrorCode::NotFound,
            format!("Could not inspect canonical folder '{trimmed}': {e}"),
            false,
        )
    })?;
    if !target_meta.is_dir() && !meta.is_dir() {
        return Err(AppError::invalid_input(format!(
            "Selected path must be a directory, not a file: {trimmed}"
        )));
    }
    if !target_meta.is_dir() {
        return Err(AppError::invalid_input(format!(
            "Selected path resolves to a file instead of a directory: {trimmed}"
        )));
    }

    // Confirm directory is actually readable without scanning contents.
    std::fs::read_dir(&canonical).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => AppError::permission_denied(format!(
            "Directory is not readable: {}",
            canonical.display()
        )),
        _ => AppError::invalid_input(format!(
            "Directory cannot be opened ({}): {e}",
            canonical.display()
        )),
    })?;

    Ok(canonical)
}

fn load_active_project_setting(storage: &StorageService) -> Result<Option<String>, AppError> {
    storage.with_connection(|conn| {
        let json_val: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = ?1",
                params![ACTIVE_PROJECT_SETTING_KEY],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| AppError::storage(format!("Failed to load active_project_id: {e}")))?;

        match json_val {
            Some(raw) => Ok(serde_json::from_str::<String>(&raw).ok()),
            None => Ok(None),
        }
    })
}

fn query_project_by_id(
    conn: &rusqlite::Connection,
    project_id: &str,
) -> Result<Option<ProjectSummary>, AppError> {
    conn.query_row(
        "SELECT id, display_name, selected_path, canonical_path, git_root, created_at, last_opened_at
         FROM projects WHERE id = ?1",
        params![project_id],
        map_project_row,
    )
    .optional()
    .map_err(|e| AppError::storage(format!("Failed to load project '{project_id}': {e}")))
}

fn map_project_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProjectSummary> {
    Ok(ProjectSummary {
        id: row.get(0)?,
        display_name: row.get(1)?,
        selected_path: row.get(2)?,
        canonical_path: row.get(3)?,
        git_root: row.get(4)?,
        created_at: row.get(5)?,
        last_opened_at: row.get(6)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::GitAvailability;
    use tempfile::tempdir;

    #[test]
    fn validates_canonicalizes_deduplicates_switches_restores_and_closes_projects() {
        let temp = tempdir().unwrap();
        let db_path = temp.path().join("test.db");
        let (storage, _) = StorageService::open_and_initialize(&db_path).unwrap();
        let svc = ProjectService::new(storage.clone()).unwrap();

        // Missing path & file path rejected
        let missing_err = svc.open_project(&temp.path().join("missing_dir").to_string_lossy());
        assert_eq!(missing_err.unwrap_err().code, ErrorCode::NotFound);

        let file_path = temp.path().join("plain_file.txt");
        std::fs::write(&file_path, "abc").unwrap();
        let file_err = svc.open_project(&file_path.to_string_lossy());
        assert_eq!(file_err.unwrap_err().code, ErrorCode::InvalidInput);

        // Directory with spaces + Unicode characters
        let unicode_dir = temp.path().join("проект with spaces 🚀");
        std::fs::create_dir_all(&unicode_dir).unwrap();

        let opened = svc.open_project(&unicode_dir.to_string_lossy()).unwrap();
        assert_eq!(opened.project.display_name, "проект with spaces 🚀");
        assert_eq!(
            opened.git_status.availability,
            GitAvailability::NotAGitRepository
        );

        // Re-opening same path via relative `.` segment does not create duplicate row
        let with_dot = unicode_dir.join(".");
        let reopened = svc.open_project(&with_dot.to_string_lossy()).unwrap();
        assert_eq!(reopened.project.id, opened.project.id);
        assert_eq!(reopened.recent_projects.len(), 1);

        // Switching to a second Git-backed directory
        let repo_dir = temp.path().join("second repo");
        std::fs::create_dir_all(&repo_dir).unwrap();
        let init_status = std::process::Command::new("git")
            .arg("-C")
            .arg(&repo_dir)
            .args(["init", "-b", "main"])
            .status()
            .unwrap();
        assert!(init_status.success());

        let switched = svc.open_project(&repo_dir.to_string_lossy()).unwrap();
        assert_ne!(switched.project.id, opened.project.id);
        assert_eq!(
            switched.git_status.availability,
            GitAvailability::Repository
        );
        assert_eq!(switched.git_status.branch.as_deref(), Some("main"));
        assert_eq!(switched.recent_projects.len(), 2);

        // Active project restores cleanly across new service instance
        let (storage2, _) = StorageService::open_and_initialize(&db_path).unwrap();
        let restored_svc = ProjectService::new(storage2).unwrap();
        let active = restored_svc.get_active_project().unwrap();
        assert_eq!(
            active.active_project.as_ref().map(|p| p.id.as_str()),
            Some(switched.project.id.as_str())
        );

        // Closing active project clears active state without deleting recent history
        let closed = restored_svc.close_project(&switched.project.id).unwrap();
        assert!(closed.active_project.is_none());
        assert_eq!(closed.recent_projects.len(), 2);
    }

    #[test]
    fn handles_moved_or_deleted_active_project_gracefully() {
        let temp = tempdir().unwrap();
        let db_path = temp.path().join("moved.db");
        let proj_dir = temp.path().join("ephemeral_proj");
        std::fs::create_dir_all(&proj_dir).unwrap();

        let (storage, _) = StorageService::open_and_initialize(&db_path).unwrap();
        let svc = ProjectService::new(storage).unwrap();
        let opened = svc.open_project(&proj_dir.to_string_lossy()).unwrap();
        assert!(opened.project.id.len() > 10);

        std::fs::remove_dir_all(&proj_dir).unwrap();

        let active = svc.get_active_project().unwrap();
        assert!(active.active_project.is_some());
        assert!(active.git_status.is_none());
        assert!(active.accessibility_error.is_some());

        let git_err = svc.get_git_status(&opened.project.id);
        assert_eq!(git_err.unwrap_err().code, ErrorCode::NotFound);
    }

    #[cfg(windows)]
    #[test]
    fn canonicalizes_windows_aliases_case_slashes_parent_and_verbatim_prefixes() {
        let temp = tempdir().unwrap();
        let db_path = temp.path().join("aliases.db");
        let real_dir = temp.path().join("Alpha_Workspace");
        let sibling_dir = temp.path().join("Sibling");
        std::fs::create_dir_all(&real_dir).unwrap();
        std::fs::create_dir_all(&sibling_dir).unwrap();

        let (storage, _) = StorageService::open_and_initialize(&db_path).unwrap();
        let svc = ProjectService::new(storage).unwrap();

        let base_str = real_dir.to_string_lossy().to_string();
        let p_base = svc.open_project(&base_str).unwrap();

        // Forward slashes + parent traversal + trailing separator
        let slash_parent = format!(
            "{}/Sibling/../Alpha_Workspace/",
            temp.path().to_string_lossy().replace('\\', "/")
        );
        let p_slash = svc.open_project(&slash_parent).unwrap();
        assert_eq!(
            p_base.project.canonical_path,
            p_slash.project.canonical_path
        );
        assert_eq!(p_base.project.id, p_slash.project.id);

        // Mixed NTFS case + lowercase drive letter + verbatim \\?\ prefix
        let upper_alias = base_str.replace("Alpha_Workspace", "ALPHA_WORKSPACE");
        let p_case = svc.open_project(&upper_alias).unwrap();
        assert_eq!(p_base.project.canonical_path, p_case.project.canonical_path);
        assert_eq!(p_base.project.id, p_case.project.id);

        let verbatim_alias = format!(r"\\?\{}", p_base.project.canonical_path);
        let p_verbatim = svc.open_project(&verbatim_alias).unwrap();
        assert_eq!(
            p_base.project.canonical_path,
            p_verbatim.project.canonical_path
        );
        assert_eq!(p_base.project.id, p_verbatim.project.id);
        assert!(!p_verbatim.project.canonical_path.starts_with(r"\\?\"));
        assert_eq!(p_verbatim.recent_projects.len(), 1);
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Requires OS NTFS reparse-point creation privilege (blocked in restricted sandbox)"]
    fn resolves_windows_junction_to_canonical_root_without_duplicate() {
        let temp = tempdir().unwrap();
        let db_path = temp.path().join("junction.db");
        let real_dir = temp.path().join("real_target");
        let junction_dir = temp.path().join("junction_alias");
        std::fs::create_dir_all(&real_dir).unwrap();

        // Create Windows NTFS directory junction without elevated symlink privileges
        let out = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &junction_dir.to_string_lossy(),
                &real_dir.to_string_lossy(),
            ])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "mklink /J failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        let (storage, _) = StorageService::open_and_initialize(&db_path).unwrap();
        let svc = ProjectService::new(storage).unwrap();
        let p1 = svc.open_project(&real_dir.to_string_lossy()).unwrap();
        let p2 = svc.open_project(&junction_dir.to_string_lossy()).unwrap();

        assert_eq!(p1.project.canonical_path, p2.project.canonical_path);
        assert_eq!(p1.project.id, p2.project.id);
    }

    #[test]
    fn project_open_response_matches_golden_fixture() {
        let golden = include_str!("../../../../../fixtures/contracts/project_open.json");
        let parsed: ProjectOpenResponse =
            serde_json::from_str(golden).expect("valid project_open golden JSON");
        assert_eq!(parsed.project.display_name, "fixture-project");
        assert_eq!(parsed.git_status.availability, GitAvailability::Repository);
        assert_eq!(parsed.git_status.branch.as_deref(), Some("main"));
    }
}
