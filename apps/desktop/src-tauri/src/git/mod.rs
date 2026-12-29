use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::errors::{AppError, ErrorCode};

const GIT_TIMEOUT_MS: u64 = 5_000;
const MAX_GIT_OUTPUT_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GitAvailability {
    Repository,
    NotAGitRepository,
    GitUnavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct GitStatusSummary {
    pub availability: GitAvailability,
    pub git_root: Option<String>,
    pub branch: Option<String>,
    pub is_detached: bool,
    pub is_clean: bool,
    pub staged_count: usize,
    pub unstaged_count: usize,
    pub untracked_count: usize,
    pub conflicted_count: usize,
    pub changed_count: usize,
    pub error_message: Option<String>,
}

/// Strictly read-only Git inspector using explicit binary/argv invocation without shell interpolation.
pub struct GitService;

impl GitService {
    /// Inspects repository state for `workspace_root` using read-only Git commands.
    /// Never creates repositories, modifies the index, writes objects, or executes user diff/fsmonitor hooks.
    pub fn inspect(workspace_root: &Path) -> GitStatusSummary {
        Self::inspect_with_binary("git", workspace_root)
    }

    pub fn inspect_with_binary(git_bin: &str, workspace_root: &Path) -> GitStatusSummary {
        let top_out = match run_git_command(
            git_bin,
            Some(workspace_root),
            &["rev-parse", "--show-toplevel"],
        ) {
            Ok(out) => out,
            Err(GitExecError::BinaryNotFound) => {
                return GitStatusSummary {
                    availability: GitAvailability::GitUnavailable,
                    git_root: None,
                    branch: None,
                    is_detached: false,
                    is_clean: false,
                    staged_count: 0,
                    unstaged_count: 0,
                    untracked_count: 0,
                    conflicted_count: 0,
                    changed_count: 0,
                    error_message: Some("Git executable was not found on PATH.".to_string()),
                };
            }
            Err(GitExecError::Timeout) => {
                return unavailable_with_message("Git inspection timed out.");
            }
            Err(GitExecError::Io(msg)) => {
                return unavailable_with_message(format!("Git inspection failed: {msg}"));
            }
        };

        if !top_out.success {
            let stderr_lower = String::from_utf8_lossy(&top_out.stderr).to_lowercase();
            if stderr_lower.contains("not a git repository") {
                return GitStatusSummary {
                    availability: GitAvailability::NotAGitRepository,
                    git_root: None,
                    branch: None,
                    is_detached: false,
                    is_clean: false,
                    staged_count: 0,
                    unstaged_count: 0,
                    untracked_count: 0,
                    conflicted_count: 0,
                    changed_count: 0,
                    error_message: None,
                };
            }
            return unavailable_with_message(
                String::from_utf8_lossy(&top_out.stderr).trim().to_string(),
            );
        }

        let raw_root = String::from_utf8_lossy(&top_out.stdout).trim().to_string();
        let canonical_root = dunce::canonicalize(&raw_root)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or(raw_root);

        let (branch, is_detached) = detect_branch(git_bin, workspace_root);

        let status_out = match run_git_command(
            git_bin,
            Some(workspace_root),
            &["status", "--porcelain=v1", "-z"],
        ) {
            Ok(out) if out.success => out,
            Ok(out) => {
                return GitStatusSummary {
                    availability: GitAvailability::Repository,
                    git_root: Some(canonical_root),
                    branch,
                    is_detached,
                    is_clean: false,
                    staged_count: 0,
                    unstaged_count: 0,
                    untracked_count: 0,
                    conflicted_count: 0,
                    changed_count: 0,
                    error_message: Some(String::from_utf8_lossy(&out.stderr).trim().to_string()),
                };
            }
            Err(err) => {
                return GitStatusSummary {
                    availability: GitAvailability::Repository,
                    git_root: Some(canonical_root),
                    branch,
                    is_detached,
                    is_clean: false,
                    staged_count: 0,
                    unstaged_count: 0,
                    untracked_count: 0,
                    conflicted_count: 0,
                    changed_count: 0,
                    error_message: Some(err.to_string()),
                };
            }
        };

        let counts = parse_porcelain_z(&status_out.stdout);

        GitStatusSummary {
            availability: GitAvailability::Repository,
            git_root: Some(canonical_root),
            branch,
            is_detached,
            is_clean: counts.changed_count == 0,
            staged_count: counts.staged_count,
            unstaged_count: counts.unstaged_count,
            untracked_count: counts.untracked_count,
            conflicted_count: counts.conflicted_count,
            changed_count: counts.changed_count,
            error_message: None,
        }
    }
}

fn unavailable_with_message(msg: impl Into<String>) -> GitStatusSummary {
    let text = msg.into();
    GitStatusSummary {
        availability: GitAvailability::GitUnavailable,
        git_root: None,
        branch: None,
        is_detached: false,
        is_clean: false,
        staged_count: 0,
        unstaged_count: 0,
        untracked_count: 0,
        conflicted_count: 0,
        changed_count: 0,
        error_message: if text.is_empty() {
            Some("Git inspection unavailable.".to_string())
        } else {
            Some(text)
        },
    }
}

fn detect_branch(git_bin: &str, workspace_root: &Path) -> (Option<String>, bool) {
    if let Ok(sym) = run_git_command(
        git_bin,
        Some(workspace_root),
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
    ) {
        if sym.success {
            let name = String::from_utf8_lossy(&sym.stdout).trim().to_string();
            if !name.is_empty() {
                return (Some(name), false);
            }
        }
    }

    if let Ok(sha) = run_git_command(
        git_bin,
        Some(workspace_root),
        &["rev-parse", "--short", "HEAD"],
    ) {
        if sha.success {
            let short_sha = String::from_utf8_lossy(&sha.stdout).trim().to_string();
            if !short_sha.is_empty() {
                return (Some(short_sha), true);
            }
        }
    }

    (None, false)
}

#[derive(Debug, Default, PartialEq, Eq)]
struct StatusCounts {
    staged_count: usize,
    unstaged_count: usize,
    untracked_count: usize,
    conflicted_count: usize,
    changed_count: usize,
}

fn parse_porcelain_z(bytes: &[u8]) -> StatusCounts {
    let mut counts = StatusCounts::default();
    let entries: Vec<&[u8]> = bytes.split(|b| *b == 0).filter(|s| !s.is_empty()).collect();
    let mut i = 0;

    while i < entries.len() {
        let rec = entries[i];
        if rec.len() < 3 {
            i += 1;
            continue;
        }

        let x = rec[0] as char;
        let y = rec[1] as char;
        counts.changed_count += 1;

        if x == '?' && y == '?' {
            counts.untracked_count += 1;
        } else if x == 'U' || y == 'U' || (x == 'A' && y == 'A') || (x == 'D' && y == 'D') {
            counts.conflicted_count += 1;
        } else {
            if x != ' ' {
                counts.staged_count += 1;
            }
            if y != ' ' {
                counts.unstaged_count += 1;
            }
        }

        // Porcelain -z emits an extra source path entry right after R/C entries.
        if x == 'R' || x == 'C' {
            i += 2;
        } else {
            i += 1;
        }
    }

    counts
}

struct GitRawOutput {
    success: bool,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

enum GitExecError {
    BinaryNotFound,
    Timeout,
    Io(String),
}

impl std::fmt::Display for GitExecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GitExecError::BinaryNotFound => write!(f, "Git binary not found"),
            GitExecError::Timeout => write!(f, "Git command timed out"),
            GitExecError::Io(msg) => write!(f, "{msg}"),
        }
    }
}

impl From<GitExecError> for AppError {
    fn from(value: GitExecError) -> Self {
        AppError::new(ErrorCode::GitError, value.to_string(), false)
    }
}

fn run_git_command(
    git_bin: &str,
    dir: Option<&Path>,
    sub_args: &[&str],
) -> Result<GitRawOutput, GitExecError> {
    let mut cmd = Command::new(git_bin);
    cmd.env_clear();

    for key in [
        "PATH",
        "Path",
        "SYSTEMROOT",
        "SystemRoot",
        "WINDIR",
        "TEMP",
        "TMP",
    ] {
        if let Some(val) = std::env::var_os(key) {
            cmd.env(key, val);
        }
    }
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    cmd.env("GIT_OPTIONAL_LOCKS", "0");

    if let Some(cwd) = dir {
        cmd.arg("-C").arg(cwd);
    }

    // Prevent optional index writes, fsmonitor hooks, and external diff commands.
    cmd.args([
        "--no-optional-locks",
        "-c",
        "core.fsmonitor=false",
        "-c",
        "diff.external=",
        "-c",
        "gc.auto=0",
    ]);
    cmd.args(sub_args);

    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            GitExecError::BinaryNotFound
        } else {
            GitExecError::Io(e.to_string())
        }
    })?;

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();

    let stdout_handle = std::thread::spawn(move || read_bounded(stdout_pipe.take()));
    let stderr_handle = std::thread::spawn(move || read_bounded(stderr_pipe.take()));

    let deadline = Instant::now() + Duration::from_millis(GIT_TIMEOUT_MS);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(GitExecError::Timeout);
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(e) => return Err(GitExecError::Io(e.to_string())),
        }
    };

    let stdout = stdout_handle.join().unwrap_or_default();
    let stderr = stderr_handle.join().unwrap_or_default();

    Ok(GitRawOutput {
        success: status.success(),
        stdout,
        stderr,
    })
}

fn read_bounded<R: Read>(reader: Option<R>) -> Vec<u8> {
    let Some(r) = reader else {
        return Vec::new();
    };
    let mut buf = Vec::new();
    let mut limited = r.take(MAX_GIT_OUTPUT_BYTES as u64);
    let _ = limited.read_to_end(&mut buf);
    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn git_setup(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .status()
            .expect("git test setup");
        assert!(status.success(), "git setup failed for {args:?}");
    }

    #[test]
    fn handles_non_git_and_missing_git_binary() {
        let dir = tempdir().unwrap();
        let non_git = GitService::inspect(dir.path());
        assert_eq!(non_git.availability, GitAvailability::NotAGitRepository);
        assert!(non_git.branch.is_none());
        assert!(!non_git.is_clean);

        let missing = GitService::inspect_with_binary("arpcode-nonexistent-git-bin", dir.path());
        assert_eq!(missing.availability, GitAvailability::GitUnavailable);
        assert!(missing.error_message.is_some());
    }

    #[test]
    fn inspects_clean_modified_staged_untracked_and_detached_head() {
        let dir = tempdir().unwrap();
        git_setup(dir.path(), &["init", "-b", "main"]);
        git_setup(dir.path(), &["config", "user.name", "ARPCODE Test"]);
        git_setup(dir.path(), &["config", "user.email", "test@arpcode.local"]);

        std::fs::write(dir.path().join("tracked.txt"), "hello\n").unwrap();
        git_setup(dir.path(), &["add", "tracked.txt"]);
        git_setup(dir.path(), &["commit", "-m", "initial"]);

        // Clean repository
        let clean = GitService::inspect(dir.path());
        assert_eq!(clean.availability, GitAvailability::Repository);
        assert_eq!(clean.branch.as_deref(), Some("main"));
        assert!(!clean.is_detached);
        assert!(clean.is_clean);
        assert_eq!(clean.changed_count, 0);

        // Unstaged modification + untracked file + staged file
        std::fs::write(dir.path().join("tracked.txt"), "modified\n").unwrap();
        std::fs::write(dir.path().join("untracked.txt"), "new\n").unwrap();
        std::fs::write(dir.path().join("staged.txt"), "staged\n").unwrap();
        git_setup(dir.path(), &["add", "staged.txt"]);

        let dirty = GitService::inspect(dir.path());
        assert!(!dirty.is_clean);
        assert_eq!(dirty.staged_count, 1);
        assert_eq!(dirty.unstaged_count, 1);
        assert_eq!(dirty.untracked_count, 1);
        assert_eq!(dirty.changed_count, 3);

        // Detached HEAD
        git_setup(dir.path(), &["checkout", "--detach", "HEAD"]);
        let detached = GitService::inspect(dir.path());
        assert_eq!(detached.availability, GitAvailability::Repository);
        assert!(detached.is_detached);
        assert!(detached.branch.is_some());
    }
}
