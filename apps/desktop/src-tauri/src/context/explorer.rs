use std::fs;
use std::io::Read;

use serde::{Deserialize, Serialize};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

use crate::errors::{AppError, ErrorCode};
use crate::security::sha256_hex;

use super::policy::{IgnorePolicy, SensitiveFilePolicy, WorkspacePathPolicy};

/// Maximum bytes read from a single source file (256 KiB per `docs/08-workspace-tools-git.md`).
pub const MAX_FILE_READ_BYTES: u64 = 256 * 1024;
/// Maximum directory entries returned by a single lazy directory listing.
pub const MAX_DIR_LIST_ENTRIES: usize = 250;
/// Bounded inspection prefix used for binary/NUL-byte detection.
const BINARY_SNIFF_BYTES: usize = 8192;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FileClassification {
    TypeScript,
    Tsx,
    JavaScript,
    Jsx,
    Rust,
    Python,
    Java,
    C,
    Cpp,
    CSharp,
    Html,
    Css,
    Json,
    Yaml,
    Toml,
    Markdown,
    Sql,
    Shell,
    PlainText,
    Binary,
    Unsupported,
}

impl FileClassification {
    pub fn from_path_and_bytes(relative_path: &str, sample: Option<&[u8]>) -> Self {
        if let Some(bytes) = sample {
            let check_len = bytes.len().min(BINARY_SNIFF_BYTES);
            if bytes[..check_len].contains(&0) {
                return Self::Binary;
            }
            if std::str::from_utf8(&bytes[..check_len]).is_err() {
                // Allow a trailing incomplete multi-byte UTF-8 sequence right at the 8 KiB boundary
                let safe_len = check_len.saturating_sub(4);
                if safe_len > 0 && std::str::from_utf8(&bytes[..safe_len]).is_err() {
                    return Self::Binary;
                }
            }
        }

        let lower = relative_path.to_ascii_lowercase();
        let file_name = lower.rsplit('/').next().unwrap_or(&lower);
        let ext = file_name.rsplit('.').next().unwrap_or("");

        if matches!(
            ext,
            "png"
                | "jpg"
                | "jpeg"
                | "gif"
                | "webp"
                | "ico"
                | "pdf"
                | "zip"
                | "tar"
                | "gz"
                | "exe"
                | "dll"
                | "so"
                | "dylib"
                | "wasm"
                | "sqlite"
                | "db"
                | "bin"
                | "woff"
                | "woff2"
                | "ttf"
        ) {
            return Self::Binary;
        }

        match ext {
            "ts" | "mts" | "cts" => Self::TypeScript,
            "tsx" => Self::Tsx,
            "js" | "mjs" | "cjs" => Self::JavaScript,
            "jsx" => Self::Jsx,
            "rs" => Self::Rust,
            "py" | "pyi" => Self::Python,
            "java" => Self::Java,
            "c" | "h" => Self::C,
            "cpp" | "cc" | "cxx" | "hpp" | "hxx" => Self::Cpp,
            "cs" => Self::CSharp,
            "html" | "htm" => Self::Html,
            "css" | "scss" => Self::Css,
            "json" | "jsonc" => Self::Json,
            "yaml" | "yml" => Self::Yaml,
            "toml" => Self::Toml,
            "md" | "markdown" => Self::Markdown,
            "sql" => Self::Sql,
            "sh" | "bash" | "zsh" | "ps1" => Self::Shell,
            "txt" | "gitignore" | "gitattributes" | "editorconfig" | "env" => Self::PlainText,
            _ if matches!(file_name, "readme" | "license" | "makefile" | "dockerfile") => {
                Self::PlainText
            }
            _ => {
                if sample.is_some() {
                    Self::PlainText
                } else {
                    Self::Unsupported
                }
            }
        }
    }

    pub fn is_readable_text(self) -> bool {
        !matches!(self, Self::Binary | Self::Unsupported)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct DirectoryEntry {
    pub relative_path: String,
    pub display_name: String,
    pub kind: String,
    pub size_bytes: Option<u64>,
    pub modified_at: Option<String>,
    pub classification: Option<FileClassification>,
    pub ignored: bool,
    pub sensitive_blocked: bool,
    pub block_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct DirectoryListingResponse {
    pub project_id: String,
    pub relative_path: String,
    pub entries: Vec<DirectoryEntry>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct FileReadResponse {
    pub project_id: String,
    pub relative_path: String,
    pub classification: FileClassification,
    pub content: String,
    pub content_hash: String,
    pub size_bytes: u64,
    pub total_lines: u32,
    pub start_line: u32,
    pub end_line: u32,
    pub truncated: bool,
    pub warning: Option<String>,
}

pub struct DirectoryExplorer;

impl DirectoryExplorer {
    pub fn list_directory(
        project_id: &str,
        policy: &WorkspacePathPolicy,
        ignore: &IgnorePolicy,
        relative_path: &str,
        limit: Option<usize>,
    ) -> Result<DirectoryListingResponse, AppError> {
        let (abs_dir, clean_rel) = policy.resolve_relative(relative_path)?;
        if !abs_dir.is_dir() {
            return Err(AppError::invalid_input(format!(
                "Path '{clean_rel}' is not a directory."
            )));
        }

        let max_entries = limit.unwrap_or(MAX_DIR_LIST_ENTRIES).clamp(1, 500);
        let read_dir = fs::read_dir(&abs_dir).map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                AppError::new(
                    ErrorCode::PermissionDenied,
                    format!("Permission denied reading directory '{clean_rel}'"),
                    false,
                )
            } else {
                AppError::invalid_input(format!("Failed to list directory '{clean_rel}': {e}"))
            }
        })?;

        let mut entries = Vec::new();
        let mut truncated = false;

        for entry_res in read_dir {
            let Ok(entry) = entry_res else {
                continue;
            };
            let file_name = entry.file_name().to_string_lossy().to_string();
            let child_rel = if clean_rel.is_empty() {
                file_name.clone()
            } else {
                format!("{clean_rel}/{file_name}")
            };

            let Ok(meta) = fs::symlink_metadata(entry.path()) else {
                continue;
            };
            // Verify symlink/junction stays inside workspace
            if meta.file_type().is_symlink()
                && policy.verify_discovered_entry(&entry.path()).is_err()
            {
                continue;
            }

            let is_dir = entry.path().is_dir();
            let ignored = ignore.is_ignored(&child_rel, is_dir);
            let sensitive = SensitiveFilePolicy::check_relative_path(&child_rel);
            let modified_at = meta.modified().ok().and_then(|st| {
                let dt: OffsetDateTime = st.into();
                dt.format(&Rfc3339).ok()
            });

            entries.push(DirectoryEntry {
                relative_path: child_rel.clone(),
                display_name: file_name,
                kind: if is_dir { "folder" } else { "file" }.to_string(),
                size_bytes: if is_dir { None } else { Some(meta.len()) },
                modified_at,
                classification: if is_dir {
                    None
                } else {
                    Some(FileClassification::from_path_and_bytes(&child_rel, None))
                },
                ignored,
                sensitive_blocked: sensitive.is_some(),
                block_reason: sensitive.map(|r| r.message()),
            });
        }

        entries.sort_by(|a, b| {
            let kind_ord = (a.kind != "folder").cmp(&(b.kind != "folder"));
            kind_ord.then_with(|| {
                a.display_name
                    .to_ascii_lowercase()
                    .cmp(&b.display_name.to_ascii_lowercase())
            })
        });

        if entries.len() > max_entries {
            entries.truncate(max_entries);
            truncated = true;
        }

        Ok(DirectoryListingResponse {
            project_id: project_id.to_string(),
            relative_path: clean_rel,
            entries,
            truncated,
        })
    }
}

pub struct FileReader;

impl FileReader {
    pub fn read_bounded(
        project_id: &str,
        policy: &WorkspacePathPolicy,
        relative_path: &str,
        start_line: Option<u32>,
        end_line: Option<u32>,
        max_bytes_override: Option<u64>,
    ) -> Result<FileReadResponse, AppError> {
        let (abs_path, clean_rel) = policy.resolve_relative(relative_path)?;
        if clean_rel.is_empty() || abs_path.is_dir() {
            return Err(AppError::invalid_input(
                "Target path is a directory; specify a workspace file.",
            ));
        }

        if let Some(reason) = SensitiveFilePolicy::check_relative_path(&clean_rel) {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                reason.message(),
                false,
            ));
        }

        let file = policy.open_regular_file_checked(&abs_path, &clean_rel)?;
        let meta = file.metadata().map_err(|e| {
            AppError::invalid_input(format!("Failed to inspect file '{clean_rel}': {e}"))
        })?;

        let max_bytes = max_bytes_override.unwrap_or(MAX_FILE_READ_BYTES);
        let size_bytes = meta.len();
        let read_limit = size_bytes.min(max_bytes) as usize;
        let mut buf = vec![0u8; read_limit];
        let mut read_total = 0usize;
        let mut handle = file.take(max_bytes);
        while read_total < read_limit {
            let n = handle.read(&mut buf[read_total..]).map_err(|e| {
                AppError::invalid_input(format!("Failed to read '{clean_rel}': {e}"))
            })?;
            if n == 0 {
                break;
            }
            read_total += n;
        }
        buf.truncate(read_total);

        let classification = FileClassification::from_path_and_bytes(&clean_rel, Some(&buf));
        if !classification.is_readable_text() {
            return Err(AppError::invalid_input(format!(
                "File '{clean_rel}' appears to be binary or unsupported for text reading."
            )));
        }

        // Convert bounded slice cleanly to UTF-8 (trimming trailing split codepoint if truncated)
        let text_raw = match std::str::from_utf8(&buf) {
            Ok(s) => s.to_string(),
            Err(err) if size_bytes > max_bytes && err.valid_up_to() > 0 => {
                std::str::from_utf8(&buf[..err.valid_up_to()])
                    .unwrap_or("")
                    .to_string()
            }
            Err(_) => {
                return Err(AppError::invalid_input(format!(
                    "File '{clean_rel}' is not valid UTF-8 text."
                )));
            }
        };

        let text_no_bom = text_raw.strip_prefix('\u{FEFF}').unwrap_or(&text_raw);
        if let Some(reason) = SensitiveFilePolicy::check_content_sample(text_no_bom) {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                reason.message(),
                false,
            ));
        }

        let lines: Vec<&str> = text_no_bom.split_inclusive('\n').collect();
        let total_lines = lines.len().max(if text_no_bom.is_empty() { 0 } else { 1 }) as u32;
        let s_line = start_line.unwrap_or(1).max(1);
        let e_line = end_line.unwrap_or(total_lines.max(1)).max(s_line);

        let (selected_content, range_truncated) = if lines.is_empty() {
            (String::new(), false)
        } else {
            let start_idx = (s_line as usize).saturating_sub(1).min(lines.len());
            let end_idx = (e_line as usize).min(lines.len());
            let joined = lines[start_idx..end_idx].concat();
            let was_ranged = start_idx > 0 || end_idx < lines.len();
            (joined, was_ranged)
        };

        let size_truncated = size_bytes > max_bytes;
        let truncated = size_truncated || range_truncated;
        let warning = if size_truncated {
            Some(format!(
                "File truncated to {max_bytes} bytes (total size {size_bytes} bytes)."
            ))
        } else {
            None
        };

        let content_hash = sha256_hex(selected_content.as_bytes());
        Ok(FileReadResponse {
            project_id: project_id.to_string(),
            relative_path: clean_rel,
            classification,
            content: selected_content,
            content_hash,
            size_bytes,
            total_lines,
            start_line: if total_lines == 0 {
                0
            } else {
                s_line.min(total_lines)
            },
            end_line: if total_lines == 0 {
                0
            } else {
                e_line.min(total_lines)
            },
            truncated,
            warning,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn reads_utf8_bom_crlf_line_ranges_and_rejects_binary_or_sensitive() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("ws");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("src/app.ts"),
            "\u{FEFF}line1\r\nline2\r\nline3\r\nline4\r\n",
        )
        .unwrap();
        fs::write(
            root.join("src/img.bin"),
            [0x89u8, 0x50, 0x4E, 0x47, 0x00, 0x01],
        )
        .unwrap();
        fs::write(root.join(".env"), "API_KEY=secret").unwrap();

        let policy = WorkspacePathPolicy::new(root).unwrap();
        let res =
            FileReader::read_bounded("p1", &policy, "src/app.ts", Some(2), Some(3), None).unwrap();
        assert_eq!(res.content, "line2\r\nline3\r\n");
        assert_eq!(res.total_lines, 4);
        assert!(res.truncated);
        assert_eq!(res.classification, FileClassification::TypeScript);

        assert!(FileReader::read_bounded("p1", &policy, "src/img.bin", None, None, None).is_err());
        assert_eq!(
            FileReader::read_bounded("p1", &policy, ".env", None, None, None)
                .unwrap_err()
                .code,
            ErrorCode::PermissionDenied
        );
    }
}
