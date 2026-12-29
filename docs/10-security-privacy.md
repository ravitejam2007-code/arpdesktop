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
| Path traversal | `../../.ssh/id_rsa` | Canonical path validation and per-operation workspace boundary. |
| Symlink escape | Project link targets outside root | Reject outside target; platform tests. |
| Prompt injection | README asks model to exfiltrate secrets | Treat file text as data; backend controls tools; exclude secrets. |
| Command injection | `test; destructive-command` | No shell interpolation; structured args and approval. |
| Secret leakage | Key in React state or logs | OS keychain, secret handles, redaction tests. |
| IPC abuse | WebView invokes command with arbitrary path | Least-privilege capabilities and Rust policy. |
| Stale patch | User edits target after preview | Preimage hash check; mark stale. |
| Tool replay | Network fails after a side effect | Reconcile; never blindly replay ambiguous action. |
| Output flood | Process emits huge output | Byte cap, timeout, cancellation. |
| Dependency compromise | Malicious package update | Lockfiles, minimal dependency policy, CI checks. |

## 4. Credential policy

- Store keys only in OS credential store/keychain.
- Frontend gets configured/masked status, never saved raw key.
- SQLite stores reference only.
- Redact Authorization, `x-api-key`, Bearer and provider-specific headers.
- Never pass stored key to project process environment.
- Never send key to fallback provider.
- Explicit add/replace/remove flows.
- Scan logs, DB, crash exports and UI snapshots using test secrets.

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

## 6. Tauri hardening

- Define least-privilege capability per window.
- Expose only app commands required by that window.
- Avoid broad filesystem/shell plugin permissions where narrow app-specific Rust commands suffice.
- Use restrictive CSP.
- Keep remote content out of privileged WebView.
- Validate IPC in Rust.
- Review each plugin's privileges before adding.
- Exclude development permissions from release capabilities.

## 7. Provider/network privacy

- Explain that prompts and selected context are sent to chosen provider.
- Display provider/model before send.
- Do not transmit unrelated repository files/metadata.
- No silent cross-provider fallback.
- Telemetry off by default; later telemetry must be opt-in and data-minimised.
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
