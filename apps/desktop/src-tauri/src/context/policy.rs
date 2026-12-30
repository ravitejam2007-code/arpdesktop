use std::fs::{self, File, OpenOptions};
use std::path::{Component, Path, PathBuf};

#[cfg(windows)]
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};

use crate::errors::{AppError, ErrorCode};
use crate::security::redact_sensitive;

/// Windows reserved device filenames (case-insensitive, with or without extension).
const WINDOWS_RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Directories excluded by default from workspace discovery and search.
pub const DEFAULT_EXCLUDED_DIRS: [&str; 12] = [
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".next",
    ".venv",
    "venv",
    "__pycache__",
    "coverage",
    ".turbo",
    ".cache",
];

/// Maximum recursion depth for directory traversal / folder attachment expansion.
pub const MAX_DIRECTORY_DEPTH: usize = 6;

/// Validates and resolves paths strictly inside an authorized canonical workspace root.
#[derive(Debug, Clone)]
pub struct WorkspacePathPolicy {
    canonical_root: PathBuf,
}

impl WorkspacePathPolicy {
    pub fn new(canonical_root: PathBuf) -> Result<Self, AppError> {
        let canonical = dunce::canonicalize(&canonical_root).map_err(|e| {
            AppError::new(
                ErrorCode::NotFound,
                format!("Workspace root is inaccessible: {e}"),
                false,
            )
        })?;
        if !canonical.is_dir() {
            return Err(AppError::invalid_input(
                "Workspace root is not a directory.",
            ));
        }
        Ok(Self {
            canonical_root: canonical,
        })
    }

    pub fn canonical_root(&self) -> &Path {
        &self.canonical_root
    }

    /// Validates a user- or IPC-supplied relative path string and resolves it against
    /// `canonical_root`, rejecting traversal, absolute/UNC/device/ADS paths, and symlink/junction
    /// escapes outside the workspace root.
    pub fn resolve_relative(&self, raw_relative: &str) -> Result<(PathBuf, String), AppError> {
        let trimmed = raw_relative.trim();
        if trimmed.is_empty() || trimmed == "." {
            return Ok((self.canonical_root.clone(), String::new()));
        }

        if trimmed.contains('\0') {
            return Err(AppError::invalid_input("Path must not contain NUL bytes."));
        }
        if trimmed.starts_with('/') || trimmed.starts_with('\\') {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                "Absolute or UNC paths are not allowed; use a workspace-relative path.",
                false,
            ));
        }
        // Reject Windows drive-letter prefixes (e.g. C:\...) and Alternate Data Streams (file.txt:stream)
        if trimmed.contains(':') {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                "Drive-letter paths and NTFS alternate data streams are not allowed.",
                false,
            ));
        }

        let normalized_input = trimmed.replace('\\', "/");
        let rel_path = Path::new(&normalized_input);
        let mut clean_segments: Vec<String> = Vec::new();
        let mut current = self.canonical_root.clone();

        for comp in rel_path.components() {
            match comp {
                Component::CurDir => continue,
                Component::ParentDir => {
                    return Err(AppError::new(
                        ErrorCode::PermissionDenied,
                        "Path traversal ('..') outside workspace is prohibited.",
                        false,
                    ));
                }
                Component::RootDir | Component::Prefix(_) => {
                    return Err(AppError::new(
                        ErrorCode::PermissionDenied,
                        "Absolute paths are prohibited.",
                        false,
                    ));
                }
                Component::Normal(seg) => {
                    let seg_str = seg.to_string_lossy();
                    if seg_str.trim().is_empty() {
                        continue;
                    }
                    validate_segment_name(&seg_str)?;
                    current.push(seg);

                    // Check each intermediate/final component for symlink or NTFS junction escape.
                    let meta = fs::symlink_metadata(&current).map_err(|e| {
                        if e.kind() == std::io::ErrorKind::NotFound {
                            AppError::new(
                                ErrorCode::NotFound,
                                format!("Path does not exist in workspace: {normalized_input}"),
                                false,
                            )
                        } else if e.kind() == std::io::ErrorKind::PermissionDenied {
                            AppError::new(
                                ErrorCode::PermissionDenied,
                                format!("Permission denied accessing: {normalized_input}"),
                                false,
                            )
                        } else {
                            AppError::invalid_input(format!(
                                "Unable to inspect path '{normalized_input}': {e}"
                            ))
                        }
                    })?;

                    if meta.file_type().is_symlink() {
                        let target_canonical = dunce::canonicalize(&current).map_err(|_| {
                            AppError::new(
                                ErrorCode::PermissionDenied,
                                format!(
                                    "Symlink or junction could not be verified inside workspace: {normalized_input}"
                                ),
                                false,
                            )
                        })?;
                        if !is_contained_in_root(&target_canonical, &self.canonical_root) {
                            return Err(AppError::new(
                                ErrorCode::PermissionDenied,
                                format!(
                                    "Symlink or junction target escapes authorized workspace: {normalized_input}"
                                ),
                                false,
                            ));
                        }
                    }

                    clean_segments.push(seg_str.to_string());
                }
            }
        }

        let resolved_canonical = dunce::canonicalize(&current).map_err(|e| {
            AppError::new(
                ErrorCode::NotFound,
                format!("Failed to canonicalize workspace path '{normalized_input}': {e}"),
                false,
            )
        })?;

        if !is_contained_in_root(&resolved_canonical, &self.canonical_root) {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                format!("Resolved path escapes authorized workspace: {normalized_input}"),
                false,
            ));
        }

        Ok((resolved_canonical, clean_segments.join("/")))
    }

    /// Re-verifies containment for an already-discovered filesystem entry before reading.
    pub fn verify_discovered_entry(&self, candidate: &Path) -> Result<String, AppError> {
        let canonical = dunce::canonicalize(candidate).map_err(|e| {
            AppError::new(
                ErrorCode::PermissionDenied,
                format!("Failed to verify discovered path: {e}"),
                false,
            )
        })?;
        if !is_contained_in_root(&canonical, &self.canonical_root) {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                "Discovered path resolves outside workspace root.",
                false,
            ));
        }
        let rel = canonical.strip_prefix(&self.canonical_root).map_err(|_| {
            AppError::new(
                ErrorCode::PermissionDenied,
                "Discovered path is not relative to workspace root.",
                false,
            )
        })?;
        Ok(rel.to_string_lossy().replace('\\', "/"))
    }

    /// Opens a regular workspace file with reparse-point following disabled on Windows
    /// (`FILE_FLAG_OPEN_REPARSE_POINT`) to mitigate post-validation symlink/junction TOCTOU swaps,
    /// then validates the opened file descriptor's metadata before returning it.
    pub fn open_regular_file_checked(
        &self,
        abs_path: &Path,
        clean_rel: &str,
    ) -> Result<File, AppError> {
        let mut opts = OpenOptions::new();
        opts.read(true);
        #[cfg(windows)]
        {
            const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
            opts.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
        }

        let file = opts.open(abs_path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                AppError::new(
                    ErrorCode::NotFound,
                    format!("File not found: {clean_rel}"),
                    false,
                )
            } else if e.kind() == std::io::ErrorKind::PermissionDenied {
                AppError::new(
                    ErrorCode::PermissionDenied,
                    format!("Permission denied reading file: {clean_rel}"),
                    false,
                )
            } else {
                AppError::invalid_input(format!("Failed to open file '{clean_rel}': {e}"))
            }
        })?;

        let meta = file.metadata().map_err(|e| {
            AppError::invalid_input(format!("Failed to inspect opened file '{clean_rel}': {e}"))
        })?;

        if meta.file_type().is_symlink() {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                format!("Opened handle is a reparse point/symlink and was rejected: {clean_rel}"),
                false,
            ));
        }
        if !meta.is_file() {
            return Err(AppError::invalid_input(format!(
                "Path '{clean_rel}' is not a regular file."
            )));
        }

        // Re-verify canonical containment after opening
        let _ = self.verify_discovered_entry(abs_path)?;
        Ok(file)
    }

    /// Walks every component under `canonical_root` for `clean_rel` using `symlink_metadata`
    /// and rejects any symlink or Windows NTFS reparse point (`FILE_ATTRIBUTE_REPARSE_POINT`).
    /// This mitigates parent-directory junction races before workspace mutations.
    pub fn verify_no_ancestor_reparse_points(&self, clean_rel: &str) -> Result<(), AppError> {
        let mut cursor = self.canonical_root.clone();
        for segment in clean_rel.split('/').filter(|s| !s.is_empty()) {
            cursor.push(segment);
            match fs::symlink_metadata(&cursor) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() {
                        return Err(AppError::new(
                            ErrorCode::PermissionDenied,
                            format!("Symlink detected along workspace mutation path: {clean_rel}"),
                            false,
                        ));
                    }
                    #[cfg(windows)]
                    {
                        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
                        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
                            return Err(AppError::new(
                                ErrorCode::PermissionDenied,
                                format!(
                                    "Windows reparse point/junction prohibited on mutation path: {clean_rel}"
                                ),
                                false,
                            ));
                        }
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    // Remaining components do not yet exist (e.g. create target)
                    break;
                }
                Err(e) => {
                    return Err(AppError::invalid_input(format!(
                        "Failed to inspect mutation path '{clean_rel}': {e}"
                    )));
                }
            }
        }
        Ok(())
    }

    /// Validates a workspace-relative target path for patch proposal, application, or reversion.
    /// Enforces containment, no-symlink/no-reparse-point ancestor chain, sensitive-file block,
    /// and existence expectations without following symlinks outside the root.
    pub fn validate_mutation_target(
        &self,
        raw_relative: &str,
        must_exist: bool,
    ) -> Result<(PathBuf, String), AppError> {
        let (abs_path, clean_rel) = self.resolve_relative(raw_relative)?;
        if clean_rel.is_empty() {
            return Err(AppError::invalid_input(
                "Target path cannot be the workspace root directory.",
            ));
        }
        if let Some(reason) = SensitiveFilePolicy::check_relative_path(&clean_rel) {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                format!("Mutation blocked on '{clean_rel}': {}", reason.message()),
                false,
            ));
        }
        self.verify_no_ancestor_reparse_points(&clean_rel)?;
        if must_exist {
            let meta = fs::symlink_metadata(&abs_path).map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    AppError::new(
                        ErrorCode::NotFound,
                        format!("Target file does not exist: {clean_rel}"),
                        false,
                    )
                } else {
                    AppError::invalid_input(format!("Cannot access '{clean_rel}': {e}"))
                }
            })?;
            if !meta.is_file() {
                return Err(AppError::invalid_input(format!(
                    "Target path is not a regular file: {clean_rel}"
                )));
            }
        }
        Ok((abs_path, clean_rel))
    }
}

fn validate_segment_name(segment: &str) -> Result<(), AppError> {
    if segment.chars().any(|c| c.is_control()) {
        return Err(AppError::invalid_input(
            "Path segment contains invalid control characters.",
        ));
    }
    let stem = segment.split('.').next().unwrap_or(segment);
    let upper = stem.trim().to_ascii_uppercase();
    if WINDOWS_RESERVED_NAMES.contains(&upper.as_str()) {
        return Err(AppError::new(
            ErrorCode::PermissionDenied,
            format!("Windows reserved device name '{segment}' is prohibited."),
            false,
        ));
    }
    Ok(())
}

/// Component-aware containment check (never simple string prefix matching).
pub fn is_contained_in_root(candidate: &Path, canonical_root: &Path) -> bool {
    #[cfg(windows)]
    {
        let mut root_comps = canonical_root.components();
        let mut cand_comps = candidate.components();
        loop {
            match (root_comps.next(), cand_comps.next()) {
                (None, _) => return true,
                (Some(_), None) => return false,
                (Some(rc), Some(cc)) => {
                    let rs = rc.as_os_str().to_string_lossy().to_ascii_lowercase();
                    let cs = cc.as_os_str().to_string_lossy().to_ascii_lowercase();
                    if rs != cs {
                        return false;
                    }
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        candidate.starts_with(canonical_root)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SensitiveBlockReason {
    SensitiveFilename(String),
    SensitiveContentPattern(String),
}

impl SensitiveBlockReason {
    pub fn message(&self) -> String {
        match self {
            Self::SensitiveFilename(pattern) => {
                format!("Excluded by sensitive-file policy ({pattern}).")
            }
            Self::SensitiveContentPattern(kind) => {
                format!("Excluded because file content matched a credential pattern ({kind}).")
            }
        }
    }
}

/// Centralized sensitive-file & secret-pattern policy. Takes precedence over `.gitignore` negations.
pub struct SensitiveFilePolicy;

impl SensitiveFilePolicy {
    pub fn check_relative_path(relative_path: &str) -> Option<SensitiveBlockReason> {
        let normalized = relative_path.replace('\\', "/");
        let lower = normalized.to_ascii_lowercase();
        let file_name = lower.rsplit('/').next().unwrap_or(&lower);

        // Explicit safe templates
        if matches!(file_name, ".env.example" | ".env.sample" | ".env.template") {
            return None;
        }

        if file_name == ".env" || file_name.starts_with(".env.") {
            return Some(SensitiveBlockReason::SensitiveFilename(".env*".into()));
        }
        if matches!(
            file_name,
            ".npmrc"
                | ".pypirc"
                | ".netrc"
                | ".htpasswd"
                | "id_rsa"
                | "id_ed25519"
                | "id_ecdsa"
                | "id_dsa"
        ) {
            return Some(SensitiveBlockReason::SensitiveFilename(file_name.into()));
        }
        if file_name.starts_with("id_rsa.")
            || file_name.starts_with("id_ed25519.")
            || file_name.starts_with("id_ecdsa.")
            || file_name.starts_with("id_dsa.")
        {
            return Some(SensitiveBlockReason::SensitiveFilename(
                "ssh private key".into(),
            ));
        }
        if matches!(
            file_name.rsplit('.').next().unwrap_or(""),
            "pem" | "key" | "p12" | "pfx" | "jks" | "keystore" | "kdbx"
        ) {
            return Some(SensitiveBlockReason::SensitiveFilename(
                "private key / keystore".into(),
            ));
        }
        if file_name == "credentials.json"
            || (file_name.starts_with("service-account") && file_name.ends_with(".json"))
            || file_name == "arpcode.db"
            || file_name.starts_with("arpcode.db-")
        {
            return Some(SensitiveBlockReason::SensitiveFilename(file_name.into()));
        }
        if lower.contains("/.aws/credentials")
            || lower.starts_with(".aws/credentials")
            || lower.contains("/.kube/config")
            || lower.starts_with(".kube/config")
            || lower.contains("/.ssh/")
            || lower.starts_with(".ssh/")
        {
            return Some(SensitiveBlockReason::SensitiveFilename(
                "cloud/ssh credential path".into(),
            ));
        }

        None
    }

    /// Bounded secret-content heuristic check on text bytes. Never returns matched secret text.
    pub fn check_content_sample(text: &str) -> Option<SensitiveBlockReason> {
        let sample = if text.len() > 64 * 1024 {
            &text[..64 * 1024]
        } else {
            text
        };

        if sample.contains("-----BEGIN RSA PRIVATE KEY-----")
            || sample.contains("-----BEGIN OPENSSH PRIVATE KEY-----")
            || sample.contains("-----BEGIN EC PRIVATE KEY-----")
            || sample.contains("-----BEGIN PRIVATE KEY-----")
        {
            return Some(SensitiveBlockReason::SensitiveContentPattern(
                "PEM/OpenSSH private key block".into(),
            ));
        }

        // Check if redactor detects actual credential prefixes
        for marker in [
            "sk-ant-",
            "sk-proj-",
            "sk-or-v1-",
            "AIza",
            "AKIA",
            "ghp_",
            "xoxb-",
        ] {
            if let Some(idx) = sample.find(marker) {
                let after = &sample[idx + marker.len()..];
                let token_len = after
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                    .count();
                if token_len >= 12 {
                    let _ = redact_sensitive("");
                    return Some(SensitiveBlockReason::SensitiveContentPattern(
                        "API key / cloud token".into(),
                    ));
                }
            }
        }

        None
    }
}

#[derive(Debug, Clone)]
struct GitIgnoreRule {
    base_dir: String,
    negated: bool,
    dir_only: bool,
    anchored: bool,
    has_slash: bool,
    regex: regex::Regex,
}

/// Git-aware `.gitignore` + ARPCODE default directory ignore policy.
/// Sensitive-file restrictions always override `.gitignore` negations.
#[derive(Debug, Clone, Default)]
pub struct IgnorePolicy {
    rules: Vec<GitIgnoreRule>,
}

impl IgnorePolicy {
    pub fn load_for_workspace(canonical_root: &Path) -> Self {
        let mut policy = Self::default();
        let git_exclude = canonical_root.join(".git").join("info").join("exclude");
        if let Ok(content) = fs::read_to_string(&git_exclude) {
            policy.add_rules_from_str("", &content);
        }
        let root_gitignore = canonical_root.join(".gitignore");
        if let Ok(content) = fs::read_to_string(&root_gitignore) {
            policy.add_rules_from_str("", &content);
        }
        policy
    }

    pub fn load_nested_gitignore(&mut self, base_rel_dir: &str, dir_abs: &Path) {
        let gitignore = dir_abs.join(".gitignore");
        if let Ok(content) = fs::read_to_string(&gitignore) {
            self.add_rules_from_str(base_rel_dir, &content);
        }
    }

    pub fn add_rules_from_str(&mut self, base_dir: &str, content: &str) {
        let normalized_base = base_dir.trim_matches('/').to_string();
        for raw_line in content.lines() {
            let line = raw_line.trim_end_matches('\r');
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let (negated, rest) = if let Some(stripped) = trimmed.strip_prefix('!') {
                (true, stripped)
            } else {
                (false, trimmed)
            };
            if rest.is_empty() {
                continue;
            }
            let dir_only = rest.ends_with('/');
            let pat = rest.trim_end_matches('/');
            let anchored = pat.starts_with('/');
            let pat_clean = pat.trim_start_matches('/');
            if pat_clean.is_empty() {
                continue;
            }
            let has_slash = pat_clean.contains('/');
            if let Some(regex) = compile_gitignore_glob(pat_clean, anchored || has_slash) {
                self.rules.push(GitIgnoreRule {
                    base_dir: normalized_base.clone(),
                    negated,
                    dir_only,
                    anchored: anchored || has_slash,
                    has_slash,
                    regex,
                });
            }
        }
    }

    pub fn is_default_excluded_dir(name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        DEFAULT_EXCLUDED_DIRS.iter().any(|d| *d == lower)
    }

    pub fn is_ignored(&self, relative_path: &str, is_dir: bool) -> bool {
        let norm = relative_path.trim_matches('/');
        if norm.is_empty() {
            return false;
        }
        for seg in norm.split('/') {
            if Self::is_default_excluded_dir(seg) {
                return true;
            }
        }

        let mut ignored = false;
        for rule in &self.rules {
            if rule.dir_only && !is_dir {
                continue;
            }
            let scoped_path = if rule.base_dir.is_empty() {
                norm
            } else if let Some(sub) = norm.strip_prefix(&format!("{}/", rule.base_dir)) {
                sub
            } else {
                continue;
            };

            let matched = if rule.anchored || rule.has_slash {
                rule.regex.is_match(scoped_path)
            } else {
                let file_name = scoped_path.rsplit('/').next().unwrap_or(scoped_path);
                rule.regex.is_match(file_name) || rule.regex.is_match(scoped_path)
            };

            if matched {
                ignored = !rule.negated;
            }
        }
        ignored
    }
}

fn compile_gitignore_glob(pattern: &str, anchored: bool) -> Option<regex::Regex> {
    let mut re = String::from(if anchored { "^" } else { "(?:^|/)" });
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '*' {
            if i + 1 < chars.len() && chars[i + 1] == '*' {
                if i + 2 < chars.len() && chars[i + 2] == '/' {
                    re.push_str("(?:.*/)?");
                    i += 3;
                    continue;
                }
                re.push_str(".*");
                i += 2;
                continue;
            }
            re.push_str("[^/]*");
        } else if c == '?' {
            re.push_str("[^/]");
        } else {
            re.push_str(&regex::escape(&c.to_string()));
        }
        i += 1;
    }
    re.push_str("(?:$|/)");
    regex::RegexBuilder::new(&re)
        .size_limit(256 * 1024)
        .build()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn rejects_traversal_absolute_drive_unc_ads_and_reserved_names() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("workspace");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src").join("main.rs"), "fn main() {}").unwrap();

        let policy = WorkspacePathPolicy::new(root).unwrap();
        assert!(policy.resolve_relative("src/main.rs").is_ok());
        assert!(policy.resolve_relative("src\\main.rs").is_ok());

        for bad in [
            "../outside.txt",
            "src/../../outside.txt",
            "/etc/passwd",
            "\\Windows\\System32",
            "C:\\Windows\\win.ini",
            "\\\\server\\share\\file.txt",
            "src/main.rs:hiddenstream",
            "src/CON.txt",
            "NUL",
            "src/\0bad.rs",
        ] {
            assert!(
                policy.resolve_relative(bad).is_err(),
                "Expected rejection for {bad}"
            );
        }
    }

    #[test]
    fn component_containment_does_not_confuse_prefix_siblings() {
        let dir = tempdir().unwrap();
        let ws = dunce::canonicalize(dir.path()).unwrap().join("app");
        let sibling = dunce::canonicalize(dir.path()).unwrap().join("app-secret");
        assert!(!is_contained_in_root(&sibling, &ws));
        assert!(is_contained_in_root(&ws.join("src/lib.rs"), &ws));
    }

    #[test]
    fn sensitive_policy_blocks_env_keys_and_allows_env_example() {
        assert!(SensitiveFilePolicy::check_relative_path(".env").is_some());
        assert!(SensitiveFilePolicy::check_relative_path("config/.env.local").is_some());
        assert!(SensitiveFilePolicy::check_relative_path(".env.example").is_none());
        assert!(SensitiveFilePolicy::check_relative_path("certs/dev.pem").is_some());
        assert!(SensitiveFilePolicy::check_relative_path(".ssh/id_ed25519").is_some());
        assert!(SensitiveFilePolicy::check_relative_path("src/auth.ts").is_none());
        assert!(
            SensitiveFilePolicy::check_content_sample("-----BEGIN PRIVATE KEY-----\nABC").is_some()
        );
    }

    #[test]
    fn gitignore_respects_nested_rules_and_negation() {
        let mut policy = IgnorePolicy::default();
        policy.add_rules_from_str("", "*.log\n!important.log\nbuild/\n");
        policy.add_rules_from_str("apps/web", "*.tmp\n");

        assert!(policy.is_ignored("debug.log", false));
        assert!(!policy.is_ignored("important.log", false));
        assert!(policy.is_ignored("build", true));
        assert!(policy.is_ignored("apps/web/cache.tmp", false));
        assert!(!policy.is_ignored("apps/api/cache.tmp", false));
        assert!(policy.is_ignored("node_modules/pkg/index.js", false));
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Requires OS NTFS reparse-point creation privilege (run explicitly on host with --ignored)"]
    fn blocks_windows_junction_targeting_outside_workspace() {
        let dir = tempdir().unwrap();
        let ws = dir.path().join("workspace");
        let outside = dir.path().join("outside_secret");
        fs::create_dir_all(&ws).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.txt"), "top secret").unwrap();

        let junction = ws.join("escape_link");
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&junction)
            .arg(&outside)
            .status()
            .unwrap();
        assert!(status.success(), "mklink /J failed");

        let policy = WorkspacePathPolicy::new(ws).unwrap();
        let err = policy
            .resolve_relative("escape_link/secret.txt")
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::PermissionDenied);
    }
}
