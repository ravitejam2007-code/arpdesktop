# Stage 5 — Security Audit Report

**Date:** 2026-12-30  
**Scope:** Full ARPCODE Desktop (`apps/desktop`) security, filesystem containment, command execution, credential privacy, SQLite integrity, and dependency audit.

## 1. Tauri Capabilities & Content Security Policy

- **CSP (`tauri.conf.json`):** `default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`
- **Capabilities (`capabilities/default.json`):** Restricted to `main` window with `core:app:default`, `core:event:default`, window controls (`allow-close`, `allow-minimize`, `allow-maximize`, `allow-unmaximize`, `allow-is-maximized`, `allow-set-title`), and `dialog:allow-open`. No `shell` plugin, no `fs` plugin, no unrestricted HTTP plugin exposed to WebView.

## 2. Filesystem & Patch Security

- `WorkspacePathPolicy` enforces component-aware canonical containment against the active `project_id` root, rejects traversal (`..`), unauthorized absolute/drive paths, UNC paths (`\\server\share`), Windows device paths (`\\?\`, `\\.\`), alternate data streams (`:`), reserved Windows device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`), and ancestor NTFS junctions/reparse points.
- `SensitiveFilePolicy` blocks `.env`, `.env.*` (except `.env.example`), `.npmrc`, `.netrc`, private keys/certs, credential stores, and scans bounded text samples for secret patterns (`sk-ant-`, `sk-proj-`, `sk-or-v1-`, `AIza`, `ghp_`, PEM headers).
- `PatchEngine` validates preimage SHA-256 hashes before applying (`patch_apply`) and postimage SHA-256 hashes before reverting (`patch_revert`), writing atomically via temporary files.
- **Residual Limitation (Documented):** Canonicalization, ancestor reparse checks, and atomic rename mitigate common path attacks but do **not** eliminate kernel-level TOCTOU races if an external local process swaps a directory for a junction concurrently during I/O.

## 3. Command Execution & Windows Job Object Security

- `CommandValidator` (`src/process/policy.rs`) enforces an explicit native `.exe` allowlist (`cargo`, `rustc`, `rustfmt`, `node`, `git`, `python`), rejects shell interpreters (`cmd`, `powershell`, `pwsh`, `bash`, `sh`), `.bat`/`.cmd`/`.ps1` wrappers, shell metacharacters, workspace-local executables, `node -e`/`-p`, `python` outside `--version`/`-V`/`-m pytest`/`-m unittest`, `git` outside read-only subcommands (`status`, `diff`, `log`, `branch`, `rev-parse`, `show`), and Stage 5-hardened `git` flags (`-c`, `--exec-path`, `--ext-diff`, `--upload-pack`, `--receive-pack`).
- `ProcessEnvironmentPolicy` clears the child environment (`env_clear()`) and rebuilds an allowlist excluding `ARPCODE_*`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, and unrelated tokens.
- `JobObjectGuard` (`src/process/win_job.rs`) assigns the child process to a Windows Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` and executes `TerminateJobObject` on cancellation, timeout, or drop. Verified on Windows host (`stage5_nested_process_tree_termination_on_cancel_and_timeout`) confirming grandchild PID termination.
- **Residual Limitations (Documented):** (1) `std::process::Command::spawn()` assigns the Job Object immediately after `CreateProcessW` returns, leaving a microsecond window before assignment; (2) a Windows Job Object + working-directory restriction is **not** a filesystem, network, or OS user-privilege sandbox—approved build tools and project scripts execute with the user's OS permissions, which `CommandExecutionCard` discloses prior to approval.

## 4. Credential & Privacy Verification

- API keys are stored solely in Windows Credential Manager (`keyring` `3.6.3`, `windows-native`) wrapped in `SecretString` (`zeroize`).
- Error envelopes, logs, command outputs, SQLite tables, `localStorage`, and `sessionStorage` are verified free of canary secrets (`sk-ant-*`, `sk-proj-*`, `sk-or-v1-*`, `AIza*`).

## 5. Dependency Security Audit

- **`cargo audit`:** `0` vulnerabilities across `470` crate dependencies (`1711` advisories scanned; `rusqlite 0.44.0` / `libsqlite3-sys 0.41.0` remediates `RUSTSEC-2026-0459`).
- **`npm audit --omit=dev`:** `0` production vulnerabilities.
- **`npm audit` (devDependencies):** `5` dev-only advisories (`@vitest/mocker` moderate, `parse5` high, `tinypool` critical — all via `vitest`/`jsdom`), tracked under `R-022` (not shipped in `dist/` or `arpcode-desktop.exe`; `--force` avoided to prevent breaking `vitest@5` migration).
