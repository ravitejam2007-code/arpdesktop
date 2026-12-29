# 10 — Security, Privacy and Safety Plan

## 1. Objectives

1. Prevent model/user input from escaping selected workspace.
2. Prevent model tool calls bypassing backend permissions.
3. Protect BYOK credentials from frontend, disk and logs.
4. Prevent unapproved or ambiguous process execution.
5. Prevent stale patches overwriting concurrent user changes.
6. Keep data local except prompts/context intentionally sent to selected provider.
7. Make permission decisions auditable.

## 2. Trust boundaries

| Boundary | Trust | Control |
|---|---|---|
| React WebView → Rust IPC | Untrusted request | Narrow commands, typed schemas, capabilities, backend validation. |
| Model → tool registry | Untrusted content | Schema validation, registry, policy check. |
| Workspace file → prompt | Untrusted repository content | Bounded reads, ignore rules, secret exclusions, injection-aware treatment. |
| Model patch → filesystem | Untrusted proposal | Path validation, diff, approval, stale hash check. |
| Model/user text → process | Untrusted command | Exact argv, approval, cwd scope, timeout/output cap, no shell by default. |
| Rust → provider | External network | TLS, endpoint validation, key redaction, cancellation and error mapping. |
| App → keychain | Privileged secret operation | Rust-only access, least privilege, no raw key response. |

## 3. Threat model

| Threat | Example | Mitigation |
|---|---|---|
| Path traversal | `../../.ssh/id_rsa` | Canonical path validation and per-operation workspace boundary; acknowledge canonicalization alone does not stop all TOCTOU races and validate file opens safely. |
| Symlink / junction escape | Project link targets outside root | Reject outside targets on Windows junctions/symlinks; platform containment tests. |
| Prompt injection | README or tool stdout instructs model to exfiltrate secrets | Treat repository text and tool output as untrusted data; backend enforces tools; exclude `.env`/key files. |
| Command injection | `test; destructive-command` | No shell interpolation; structured `executable` + `args`, approval bound to `action_hash`; document non-sandbox OS privilege caveat. |
| Secret leakage | Key in React state, SQLite, or logs | Windows Credential Manager (`ADR-004`), secret handles, redaction filters and automated canary scans. |
| IPC / shortcut abuse | WebView invokes broad FS/shell or browser shortcut leaks | Least-privilege capabilities, narrow typed IPC, Rust validation, controlled WebView2 shortcut handling. |
| Unsafe Markdown / XSS | Model emits `<script>` or `javascript:` link | Strict Markdown sanitization, disable raw HTML execution, safe external-link validation. |
| Stale patch | User edits target after preview | Preimage hash check at apply (and postimage hash check at revert); mark stale and reject. |
| Tool replay | Network fails after a side effect | Reconcile state; never blindly replay ambiguous paid/side-effecting calls. |
| Output flood | Process emits huge output | Streaming stdout/stderr byte cap, timeout, cancellation and child-process cleanup. |
| Dependency compromise | Malicious package update | Locked dependencies (`Cargo.lock`, `package-lock.json`), minimal dependency policy, CI checks. |

## 4. Credential policy

- Store keys only in OS-native credential store (Windows Credential Manager on Windows 10/11 under service target `ARPCODE` and provider key name `provider:<provider_id>` behind a `CredentialStore` trait backed by `keyring` `3.6.3` `windows-native` and `SecretString` wrapping `zeroize::Zeroizing<String>`).
- Frontend gets configured/masked status (`wincred:ARPCODE/provider:<provider_id>`), never saved raw key; transient input state is cleared immediately on submit/close/unmount.
- SQLite `provider_configs` stores non-secret validation metadata and keychain reference only (`0002_provider_catalogue_metadata.sql`).
- HTTP transport (`ProviderHttpClient`) uses Windows Schannel TLS (`reqwest` `0.13.5`, `redirect::Policy::none()`, connect/request timeouts, `CancellationToken`), sends Gemini API keys exclusively via `x-goog-api-key` header (never URL query parameters), and restricts endpoints to official Anthropic, OpenRouter, OpenAI, and Google hosts.
- Redact `Authorization`, `x-api-key`, `x-goog-api-key`, Bearer tokens and provider-specific headers from logs, errors and crash exports.
- Never pass stored key to project process environment.
- Never send key to fallback provider or automatically initiate external API traffic on startup/provider switch.
- Explicit add/validate/replace/remove flows (with explicit inline UI confirmation before deletion; metadata updates avoid silently masking OS credential deletion failures).
- Scan logs, SQLite DB + WAL, crash exports and UI snapshots using canary test secrets (verified clean in Rust tests and live Slice 3 Windows Credential Manager desktop run).

## 5. Permission policy

### Plan
Only read/list/search and read-only Git tools. Mutating tools and process execution are unavailable. Rust rejects direct calls regardless of UI/model intent.

### Build
Build enables additional tool types, not unrestricted access:
- read/list/search/Git status: allowed within workspace/limits;
- propose patch: allowed without write;
- apply patch: explicit approval required in v1;
- run process: separate explicit approval;
- outside roots: denied unless separately opened/approved;
- commit/push/delete/reset/global config: excluded from MVP.

Approval is bound to exact action ID/hash. Changed arguments invalidate approval.

## 6. Tauri hardening (Stage 2 Concrete Policy)

- **Least-privilege capability (`src-tauri/capabilities/default.json`):** Grant only main window core window/event permissions and native folder dialog (`dialog:allow-open` scoped to directory selection only). Grant **zero** `fs:*` or `shell:*` WebView plugin permissions—all project filesystem, Git, credential, provider HTTP, and process operations execute strictly behind ARPCODE's `29` narrow Rust IPC commands.
- **Content Security Policy (`tauri.conf.json`):**
  `default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`
  *(Verified against official Tauri v2 docs: WebView makes zero external network calls, allowing only `ipc:` and `http://ipc.localhost` for the Tauri IPC bridge; in `tauri dev`, Tauri automatically supplements dev HMR connectivity.)*
- **Safe Markdown & External Links:** Disable raw HTML evaluation in the Markdown renderer, block `javascript:`/`data:` URI schemes in rendered links, and validate external link openings to `https://` only with explicit confirmation or safe opener policy.
- Exclude development capabilities and devtools permissions from release builds.

## 7. Provider/network privacy

- Clearly disclose that ARPCODE is **local-first, not offline** when using cloud AI providers: user-submitted prompts, attached `@` context, and P0 `/compact` summarization requests transmit data over HTTPS to the chosen provider.
- Display active provider and model before send; never open a project and auto-send contents.
- Do not transmit unrelated repository files/metadata.
- No silent cross-provider fallback.
- Telemetry off by default; no hidden telemetry or central key collection.
- Do not claim end-to-end encryption or OS-level sandboxing guarantees that are not implemented and verified.
- No remote ARPCODE proxy in v1 without a separate threat review.

## 8. Logging and diagnostics

Allowed: lifecycle timestamps, component/operation names, IDs/status codes, duration/byte counts, error categories and correlation IDs.

Disallowed by default: raw keys/auth headers, full prompts/conversation, full source files, unrestricted command output, environment dumps and secret files.

Diagnostic export must show included data, be inspectable and require deliberate user action.

## 9. Release security checklist

- [ ] API keys absent from SQLite, config, React state, logs and diagnostic archive.
- [ ] Plan mode cannot mutate through direct IPC.
- [ ] Patch approval bound to exact hash.
- [ ] Traversal/symlink tests pass on each claimed OS.
- [ ] Stale patch is refused.
- [ ] Commands do not use shell interpolation by default.
- [ ] Process output/time/concurrency bounded.
- [ ] Provider errors do not leak credentials/headers.
- [ ] Production capabilities have no dev-only permissions.
- [ ] Dependency changes are locked/reviewed.
- [ ] No critical/high unresolved finding remains.
