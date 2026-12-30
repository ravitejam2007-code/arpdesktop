use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::context::policy::WorkspacePathPolicy;
use crate::errors::{AppError, ErrorCode};

pub const MAX_COMMAND_TIMEOUT_MS: u64 = 120_000;
pub const MAX_COMMAND_ARGS: usize = 64;
pub const MAX_COMMAND_ARG_LEN: usize = 2048;

/// Conservative v1 native `.exe` verification tools permitted in Build mode after approval.
/// `.bat`/`.cmd` wrappers and shell interpreters remain prohibited in v1.
const ALLOWED_EXECUTABLES: [&str; 6] = ["cargo", "rustc", "rustfmt", "node", "git", "python"];

/// Shell interpreters, script wrappers, and batch extensions prohibited in Slice 8.
const PROHIBITED_EXECUTABLES: [&str; 12] = [
    "cmd",
    "cmd.exe",
    "powershell",
    "powershell.exe",
    "pwsh",
    "pwsh.exe",
    "bash",
    "sh",
    "wsl",
    "wscript",
    "cscript",
    "mshta",
];

const PROHIBITED_SHELL_CHARS: [char; 10] = ['&', '|', ';', '>', '<', '`', '$', '\n', '\r', '\0'];

const ALLOWED_GIT_SUBCOMMANDS: [&str; 6] = ["status", "diff", "log", "branch", "rev-parse", "show"];

const PROHIBITED_NODE_FLAGS: [&str; 4] = ["-e", "--eval", "-p", "--print"];

const PROHIBITED_NPM_SUBCOMMANDS: [&str; 6] = ["install", "i", "add", "update", "publish", "login"];

#[derive(Debug, Clone)]
pub struct ValidatedCommand {
    pub executable_name: String,
    pub resolved_executable: PathBuf,
    pub args: Vec<String>,
    pub canonical_cwd: PathBuf,
    pub relative_cwd: String,
    pub timeout_ms: u64,
}

pub struct CommandValidator;

impl CommandValidator {
    pub fn validate_and_resolve(
        canonical_root: &Path,
        executable: &str,
        args: &[String],
        relative_cwd: Option<&str>,
        timeout_ms: Option<u64>,
    ) -> Result<ValidatedCommand, AppError> {
        let exe_trimmed = executable.trim();
        if exe_trimmed.is_empty() {
            return Err(AppError::invalid_input(
                "Command executable must not be empty.",
            ));
        }
        if exe_trimmed.contains('/') || exe_trimmed.contains('\\') || exe_trimmed.contains(':') {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                "Executable must be an allowlisted command name without path separators.",
                false,
            ));
        }

        let lower_exe = exe_trimmed
            .strip_suffix(".exe")
            .unwrap_or(exe_trimmed)
            .to_ascii_lowercase();

        if PROHIBITED_EXECUTABLES.contains(&lower_exe.as_str())
            || lower_exe.ends_with(".bat")
            || lower_exe.ends_with(".cmd")
            || lower_exe.ends_with(".ps1")
        {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                format!("Shell or batch executable '{exe_trimmed}' is prohibited; shell-free native tools only."),
                false,
            ));
        }

        if !ALLOWED_EXECUTABLES.contains(&lower_exe.as_str()) {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                format!(
                    "Executable '{exe_trimmed}' is not in the approved v1 verification allowlist ({}).",
                    ALLOWED_EXECUTABLES.join(", ")
                ),
                false,
            ));
        }

        if args.len() > MAX_COMMAND_ARGS {
            return Err(AppError::invalid_input(format!(
                "Command exceeds maximum of {MAX_COMMAND_ARGS} arguments."
            )));
        }

        for arg in args {
            if arg.len() > MAX_COMMAND_ARG_LEN {
                return Err(AppError::invalid_input(format!(
                    "Command argument exceeds maximum length of {MAX_COMMAND_ARG_LEN} bytes."
                )));
            }
            if arg.chars().any(|c| PROHIBITED_SHELL_CHARS.contains(&c)) {
                return Err(AppError::new(
                    ErrorCode::PermissionDenied,
                    "Command arguments must not contain shell chaining or redirection characters.",
                    false,
                ));
            }
        }

        Self::validate_command_semantics(&lower_exe, args)?;

        let resolved_executable = Self::resolve_system_executable(&lower_exe, canonical_root)?;

        let policy = WorkspacePathPolicy::new(canonical_root.to_path_buf())?;
        let rel_cwd = relative_cwd.unwrap_or("").trim();
        let (canonical_cwd, clean_rel_cwd) = policy.resolve_relative(rel_cwd)?;
        if !clean_rel_cwd.is_empty() {
            policy.verify_no_ancestor_reparse_points(&clean_rel_cwd)?;
        }
        if !canonical_cwd.is_dir() {
            return Err(AppError::invalid_input(format!(
                "Working directory is not a directory: {}",
                if clean_rel_cwd.is_empty() {
                    "."
                } else {
                    &clean_rel_cwd
                }
            )));
        }

        let clamped_timeout = timeout_ms
            .unwrap_or(MAX_COMMAND_TIMEOUT_MS)
            .clamp(1_000, MAX_COMMAND_TIMEOUT_MS);

        Ok(ValidatedCommand {
            executable_name: lower_exe,
            resolved_executable,
            args: args.to_vec(),
            canonical_cwd,
            relative_cwd: if clean_rel_cwd.is_empty() {
                ".".to_string()
            } else {
                clean_rel_cwd
            },
            timeout_ms: clamped_timeout,
        })
    }

    fn validate_command_semantics(exe: &str, args: &[String]) -> Result<(), AppError> {
        match exe {
            "git" => {
                let sub = args
                    .first()
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                if !ALLOWED_GIT_SUBCOMMANDS.contains(&sub.as_str()) {
                    return Err(AppError::new(
                        ErrorCode::PermissionDenied,
                        format!(
                            "Git subcommand '{sub}' is not permitted; only read-only Git inspection ({}) is allowed.",
                            ALLOWED_GIT_SUBCOMMANDS.join(", ")
                        ),
                        false,
                    ));
                }
                if args.iter().any(|a| {
                    let l = a.to_ascii_lowercase();
                    l == "-c"
                        || l.starts_with("--exec-path")
                        || l == "--ext-diff"
                        || l.starts_with("--upload-pack")
                        || l.starts_with("--receive-pack")
                }) {
                    return Err(AppError::new(
                        ErrorCode::PermissionDenied,
                        "Git external helper/config override flags are prohibited.",
                        false,
                    ));
                }
            }
            "node" => {
                if args
                    .iter()
                    .any(|a| PROHIBITED_NODE_FLAGS.contains(&a.as_str()))
                {
                    return Err(AppError::new(
                        ErrorCode::PermissionDenied,
                        "Inline Node evaluation flags (-e/--eval/-p/--print) are prohibited.",
                        false,
                    ));
                }
            }
            "npm" | "pnpm" => {
                let sub = args
                    .first()
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                if PROHIBITED_NPM_SUBCOMMANDS.contains(&sub.as_str()) {
                    return Err(AppError::new(
                        ErrorCode::PermissionDenied,
                        format!("Package manager subcommand '{sub}' is prohibited in Slice 8."),
                        false,
                    ));
                }
            }
            "python" => {
                let ok = matches!(
                    args.first().map(String::as_str),
                    Some("--version" | "-V" | "-m")
                ) && if args.first().map(String::as_str) == Some("-m") {
                    matches!(args.get(1).map(String::as_str), Some("pytest" | "unittest"))
                } else {
                    true
                };
                if !ok {
                    return Err(AppError::new(
                        ErrorCode::PermissionDenied,
                        "Python execution is restricted to '--version', '-m pytest', or '-m unittest'.",
                        false,
                    ));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn resolve_system_executable(
        exe_name: &str,
        canonical_root: &Path,
    ) -> Result<PathBuf, AppError> {
        let path_var = std::env::var_os("PATH").unwrap_or_default();
        let candidate_name = if cfg!(windows) {
            format!("{exe_name}.exe")
        } else {
            exe_name.to_string()
        };

        for dir in std::env::split_paths(&path_var) {
            if dir.as_os_str().is_empty() || dir == Path::new(".") {
                continue;
            }
            // Reject executables located inside the untrusted user workspace
            if let Ok(canon_dir) = dunce::canonicalize(&dir) {
                if canon_dir.starts_with(canonical_root) {
                    continue;
                }
                let candidate = canon_dir.join(&candidate_name);
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }

        Err(AppError::new(
            ErrorCode::NotFound,
            format!("Approved executable '{candidate_name}' was not found on the system PATH."),
            false,
        ))
    }
}

pub struct ProcessEnvironmentPolicy;

impl ProcessEnvironmentPolicy {
    const ALLOWED_VARS: [&'static str; 14] = [
        "PATH",
        "SystemRoot",
        "WINDIR",
        "TEMP",
        "TMP",
        "USERPROFILE",
        "HOME",
        "CARGO_HOME",
        "RUSTUP_HOME",
        "APPDATA",
        "LOCALAPPDATA",
        "NUMBER_OF_PROCESSORS",
        "OS",
        "PROCESSOR_ARCHITECTURE",
    ];

    /// Builds a minimal filtered environment omitting AI provider keys, tokens, and ARPCODE_* vars.
    pub fn build_filtered_env() -> BTreeMap<String, String> {
        let mut env = BTreeMap::new();
        for key in Self::ALLOWED_VARS {
            if let Some(val) = std::env::var_os(key) {
                if let Some(s) = val.to_str() {
                    env.insert(key.to_string(), s.to_string());
                }
            }
        }
        env.insert("NO_COLOR".to_string(), "1".to_string());
        env
    }
}
