use std::fs;
use std::io::Read;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use walkdir::WalkDir;

use crate::errors::AppError;

use super::explorer::{FileClassification, MAX_FILE_READ_BYTES};
use super::policy::{IgnorePolicy, SensitiveFilePolicy, WorkspacePathPolicy, MAX_DIRECTORY_DEPTH};

pub const DEFAULT_FILE_SEARCH_LIMIT: usize = 60;
pub const MAX_FILE_SEARCH_LIMIT: usize = 200;
pub const DEFAULT_CONTENT_SEARCH_MATCHES: usize = 100;
pub const MAX_CONTENT_SEARCH_MATCHES: usize = 200;
pub const MAX_CONTENT_SEARCH_SCANNED_BYTES: usize = 16 * 1024 * 1024;
pub const CONTENT_SEARCH_TIMEOUT: Duration = Duration::from_secs(4);
const MAX_LINE_EXCERPT_CHARS: usize = 220;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ContextEntryKind {
    File,
    Folder,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ContextSearchItem {
    pub project_id: String,
    pub relative_path: String,
    pub display_name: String,
    pub kind: ContextEntryKind,
    pub size_bytes: Option<u64>,
    pub classification: Option<FileClassification>,
    pub sensitive_blocked: bool,
    pub block_reason: Option<String>,
    pub score: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ContextSearchResponse {
    pub project_id: String,
    pub query: String,
    pub items: Vec<ContextSearchItem>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ContentSearchMatch {
    pub relative_path: String,
    pub line_number: u32,
    pub line_excerpt: String,
    pub match_start: usize,
    pub match_end: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ContentSearchResponse {
    pub project_id: String,
    pub query: String,
    pub matches: Vec<ContentSearchMatch>,
    pub files_scanned: usize,
    pub bytes_scanned: usize,
    pub truncated: bool,
    pub timed_out: bool,
}

pub struct FileSearchService;

impl FileSearchService {
    pub fn search(
        project_id: &str,
        policy: &WorkspacePathPolicy,
        query: &str,
        kind_filter: Option<ContextEntryKind>,
        limit: Option<usize>,
        cancel: &CancellationToken,
    ) -> Result<ContextSearchResponse, AppError> {
        let max_items = limit
            .unwrap_or(DEFAULT_FILE_SEARCH_LIMIT)
            .clamp(1, MAX_FILE_SEARCH_LIMIT);
        let q = query.trim().to_ascii_lowercase();
        let root = policy.canonical_root();
        let mut ignore = IgnorePolicy::load_for_workspace(root);

        let mut candidates: Vec<ContextSearchItem> = Vec::new();
        let mut total_eligible = 0usize;

        let walker = WalkDir::new(root)
            .follow_links(false)
            .max_depth(MAX_DIRECTORY_DEPTH)
            .into_iter()
            .filter_entry(|entry| {
                if entry.depth() == 0 {
                    return true;
                }
                let name = entry.file_name().to_string_lossy();
                if entry.file_type().is_dir() && IgnorePolicy::is_default_excluded_dir(&name) {
                    return false;
                }
                if entry.file_type().is_symlink() {
                    return false;
                }
                let Ok(rel) = entry.path().strip_prefix(root) else {
                    return false;
                };
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                if ignore.is_ignored(&rel_str, entry.file_type().is_dir()) {
                    return false;
                }
                if entry.file_type().is_dir() {
                    ignore.load_nested_gitignore(&rel_str, entry.path());
                }
                true
            });

        for entry_res in walker {
            if cancel.is_cancelled() {
                return Err(AppError::cancelled("Workspace file search cancelled."));
            }
            let Ok(entry) = entry_res else {
                continue;
            };
            if entry.depth() == 0 {
                continue;
            }
            let is_dir = entry.file_type().is_dir();
            let kind = if is_dir {
                ContextEntryKind::Folder
            } else {
                ContextEntryKind::File
            };
            if let Some(filter) = kind_filter {
                if filter != kind {
                    continue;
                }
            }

            let Ok(rel) = policy.verify_discovered_entry(entry.path()) else {
                continue;
            };
            if rel.is_empty() {
                continue;
            }

            let display_name = entry.file_name().to_string_lossy().to_string();
            let name_lower = display_name.to_ascii_lowercase();
            let rel_lower = rel.to_ascii_lowercase();

            let score = if q.is_empty() {
                // Prefer shallow root files/folders when query is empty
                100u32.saturating_sub((entry.depth() as u32) * 10)
            } else if name_lower == q {
                1000
            } else if name_lower.starts_with(&q) {
                800
            } else if rel_lower.starts_with(&q) {
                650
            } else if name_lower.contains(&q) {
                500
            } else if rel_lower.contains(&q) {
                300
            } else {
                continue;
            };

            let sensitive = if is_dir {
                None
            } else {
                SensitiveFilePolicy::check_relative_path(&rel)
            };
            let size_bytes = if is_dir {
                None
            } else {
                entry.metadata().ok().map(|m| m.len())
            };
            let classification = if is_dir {
                None
            } else {
                Some(FileClassification::from_path_and_bytes(&rel, None))
            };

            total_eligible += 1;
            candidates.push(ContextSearchItem {
                project_id: project_id.to_string(),
                relative_path: rel,
                display_name,
                kind,
                size_bytes,
                classification,
                sensitive_blocked: sensitive.is_some(),
                block_reason: sensitive.map(|r| r.message()),
                score,
            });
        }

        candidates.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| {
                    (a.kind != ContextEntryKind::Folder).cmp(&(b.kind != ContextEntryKind::Folder))
                })
                .then_with(|| {
                    a.relative_path
                        .to_ascii_lowercase()
                        .cmp(&b.relative_path.to_ascii_lowercase())
                })
        });

        let truncated = candidates.len() > max_items || total_eligible > max_items;
        candidates.truncate(max_items);

        Ok(ContextSearchResponse {
            project_id: project_id.to_string(),
            query: query.to_string(),
            items: candidates,
            truncated,
        })
    }
}

pub struct ContentSearchService;

impl ContentSearchService {
    #[allow(clippy::too_many_arguments)]
    pub fn search(
        project_id: &str,
        policy: &WorkspacePathPolicy,
        query: &str,
        case_sensitive: bool,
        is_regex: bool,
        limit: Option<usize>,
        cancel: &CancellationToken,
    ) -> Result<ContentSearchResponse, AppError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Err(AppError::invalid_input("Search query must not be empty."));
        }
        if trimmed.len() > 512 {
            return Err(AppError::invalid_input(
                "Search query exceeds maximum length of 512 characters.",
            ));
        }

        let pattern = if is_regex {
            trimmed.to_string()
        } else {
            regex::escape(trimmed)
        };
        let re = regex::RegexBuilder::new(&pattern)
            .case_insensitive(!case_sensitive)
            .size_limit(1024 * 1024)
            .build()
            .map_err(|e| AppError::invalid_input(format!("Invalid search pattern: {e}")))?;

        let max_matches = limit
            .unwrap_or(DEFAULT_CONTENT_SEARCH_MATCHES)
            .clamp(1, MAX_CONTENT_SEARCH_MATCHES);
        let root = policy.canonical_root();
        let mut ignore = IgnorePolicy::load_for_workspace(root);
        let started = Instant::now();

        let mut matches = Vec::new();
        let mut files_scanned = 0usize;
        let mut bytes_scanned = 0usize;
        let mut truncated = false;
        let mut timed_out = false;

        let walker = WalkDir::new(root)
            .follow_links(false)
            .max_depth(MAX_DIRECTORY_DEPTH)
            .into_iter()
            .filter_entry(|entry| {
                if entry.depth() == 0 {
                    return true;
                }
                let name = entry.file_name().to_string_lossy();
                if entry.file_type().is_dir() && IgnorePolicy::is_default_excluded_dir(&name) {
                    return false;
                }
                if entry.file_type().is_symlink() {
                    return false;
                }
                let Ok(rel) = entry.path().strip_prefix(root) else {
                    return false;
                };
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                if ignore.is_ignored(&rel_str, entry.file_type().is_dir()) {
                    return false;
                }
                if entry.file_type().is_dir() {
                    ignore.load_nested_gitignore(&rel_str, entry.path());
                }
                true
            });

        for entry_res in walker {
            if cancel.is_cancelled() {
                return Err(AppError::cancelled("Workspace content search cancelled."));
            }
            if started.elapsed() > CONTENT_SEARCH_TIMEOUT {
                timed_out = true;
                truncated = true;
                break;
            }
            if bytes_scanned >= MAX_CONTENT_SEARCH_SCANNED_BYTES || matches.len() >= max_matches {
                truncated = true;
                break;
            }

            let Ok(entry) = entry_res else {
                continue;
            };
            if !entry.file_type().is_file() {
                continue;
            }

            let Ok(rel) = policy.verify_discovered_entry(entry.path()) else {
                continue;
            };
            if SensitiveFilePolicy::check_relative_path(&rel).is_some() {
                continue;
            }
            let Ok(meta) = fs::metadata(entry.path()) else {
                continue;
            };
            if meta.len() > MAX_FILE_READ_BYTES {
                continue;
            }

            let Ok(file) = policy.open_regular_file_checked(entry.path(), &rel) else {
                continue;
            };
            let mut buf = Vec::with_capacity(meta.len().min(MAX_FILE_READ_BYTES) as usize);
            if file
                .take(MAX_FILE_READ_BYTES)
                .read_to_end(&mut buf)
                .is_err()
            {
                continue;
            }

            let class = FileClassification::from_path_and_bytes(&rel, Some(&buf));
            if !class.is_readable_text() {
                continue;
            }
            let Ok(text) = std::str::from_utf8(&buf) else {
                continue;
            };
            if SensitiveFilePolicy::check_content_sample(text).is_some() {
                continue;
            }

            files_scanned += 1;
            bytes_scanned += buf.len();

            for (idx, line) in text.lines().enumerate() {
                if let Some(m) = re.find(line) {
                    let excerpt: String = line.chars().take(MAX_LINE_EXCERPT_CHARS).collect();
                    matches.push(ContentSearchMatch {
                        relative_path: rel.clone(),
                        line_number: (idx + 1) as u32,
                        line_excerpt: excerpt,
                        match_start: m.start(),
                        match_end: m.end().min(MAX_LINE_EXCERPT_CHARS),
                    });
                    if matches.len() >= max_matches {
                        truncated = true;
                        break;
                    }
                }
            }
        }

        Ok(ContentSearchResponse {
            project_id: project_id.to_string(),
            query: trimmed.to_string(),
            matches,
            files_scanned,
            bytes_scanned,
            truncated,
            timed_out,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::errors::ErrorCode;
    use tempfile::tempdir;

    #[test]
    fn ranks_file_search_and_excludes_ignored_and_sensitive() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("ws");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
        fs::write(
            root.join("src/main.rs"),
            "fn main() { let token_count = 1; }",
        )
        .unwrap();
        fs::write(root.join("src/main_test.rs"), "fn test_it() {}").unwrap();
        fs::write(root.join(".env"), "SECRET=123").unwrap();
        fs::write(root.join("node_modules/pkg/main.rs"), "ignored").unwrap();

        let policy = WorkspacePathPolicy::new(root).unwrap();
        let cancel = CancellationToken::new();

        let res = FileSearchService::search("p1", &policy, "main.rs", None, None, &cancel).unwrap();
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].relative_path, "src/main.rs");

        // Sensitive .env is flagged when searched explicitly
        let env_res =
            FileSearchService::search("p1", &policy, ".env", None, None, &cancel).unwrap();
        assert!(env_res.items.iter().all(|i| i.sensitive_blocked));

        // Content search finds main.rs but skips .env and node_modules
        let content_res =
            ContentSearchService::search("p1", &policy, "token_count", false, false, None, &cancel)
                .unwrap();
        assert_eq!(content_res.matches.len(), 1);
        assert_eq!(content_res.matches[0].relative_path, "src/main.rs");

        // Invalid regex returns structured invalid_input
        let bad_re =
            ContentSearchService::search("p1", &policy, "[unclosed", false, true, None, &cancel);
        assert_eq!(bad_re.unwrap_err().code, ErrorCode::InvalidInput);
    }
}
