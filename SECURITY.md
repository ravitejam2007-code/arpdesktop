# Security Policy

## Architecture & Threat Model Controls

- **Local-First BYOK:** API keys are stored natively in **Windows Credential Manager** (`ARPCODE/provider:<id>`) using `zeroize`-backed `SecretString` and are never written to SQLite, `localStorage`, `sessionStorage`, logs, or child-process environments.
- **Least-Privilege Tauri Boundary:** Strict CSP (`default-src 'self'`; `object-src 'none'`; `frame-ancestors 'none'`) and narrow `capabilities/default.json` without WebView `fs` or `shell` plugins.
- **Workspace Containment:** All workspace file reads, searches, patches, and command working directories pass through `WorkspacePathPolicy` and `SensitiveFilePolicy`.
- **Shell-Free Command Execution:** Only allowlisted native `.exe` tools (`cargo`, `rustc`, `rustfmt`, `node`, `git`, `python`) with validated arguments are permitted in Build mode after explicit user approval, executing inside a Windows Job Object with a `120s` max timeout and `64 KiB` aggregate output cap.

## Known Limitations (`v0.1.0` Internal RC)

- Approved development tools and project scripts run under the OS user's permissions (not an OS filesystem or network sandbox).
- `ARPCODE_0.1.0_x64-setup.exe` and `arpcode-desktop.exe` are currently unsigned.
- `5` dev-only npm advisories (`vitest`/`jsdom`) remain tracked under `R-022`; `npm audit --omit=dev` and `cargo audit` report `0` vulnerabilities.

## Reporting a Vulnerability

Please report security issues privately to the repository maintainers rather than opening public issues with exploit details or credentials.
