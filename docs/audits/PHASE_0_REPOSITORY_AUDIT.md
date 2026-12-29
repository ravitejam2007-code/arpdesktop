# Phase 0 — Repository Audit & Baseline Report

- **Audit Date:** 2026-12-28 (Gate A updated 2026-12-29)
- **Repository Root:** `C:\Users\ravit\Desktop\ARPCODE`
- **Audit Mode:** Stage 0 / Gate A verification and baseline establishment (existing planning docs preserved in place; no source scaffolding added; no automatic Git commit/push)
- **Deliverable Path:** `docs/audits/PHASE_0_REPOSITORY_AUDIT.md`
- **Reference Gates:** [SDLC Roadmap — Stage 0 & Gate G0](../03-sdlc-roadmap.md) · [Implementation Backlog — AUDIT-001..007 & Gate A](../14-implementation-backlog.md)

---

## 1. Executive Summary & Gate Verdict

**Overall Baseline Finding:** `C:\Users\ravit\Desktop\ARPCODE` began Phase 0 as a **documentation-only greenfield workspace** containing 21 files (2 root files, 18 numbered planning documents under `docs/`, and 1 ADR template under `docs/adr/`), with no source code, no test suite, and no visual reference screenshot files.

On **2026-12-29**, all Phase 0 blocking assumptions and Windows build prerequisites were resolved and verified:
- **Greenfield Standalone Confirmation:** Confirmed standalone greenfield development in `C:\Users\ravit\Desktop\ARPCODE` targeting **Windows 10/11** first (macOS and Linux future), desktop-only (`Tauri 2 + React + TypeScript + Vite + Rust`), with **no automatic import of any legacy ARPCODE TUI/CLI** (`arp-code@1.0.0` in global npm remains untouched). Legacy extraction tasks (`AUDIT-004`, `AUDIT-005`, `BE-0`, `R-001`) are formally retired/N/A.
- **Git Baseline Established (Uncommitted):** Initialized `.git` on branch `main`, configured `origin` (`https://github.com/ravitejam2007-code/arpdesktop.git`), and added [.gitignore](../../.gitignore). Per repository safety policy, no commit or push has been executed without explicit authorization.
- **Windows Toolchain Verified:** Confirmed Visual Studio 2022 Community MSVC `14.44.35207` (`cl.exe` `19.44.35230`, `link.exe` `14.44.35230.0`, `vcvars64.bat`) and Windows SDK `10.0.26100.0` alongside `rustc`/`cargo 1.100.0`, `node v24.24.0`, `npm 11.21.3`, `git 2.56.1`, and Edge WebView2 Runtime `159.0.4402.78`.
- **Accepted ADRs Recorded:** `ADR-001` through `ADR-008` are recorded as `Accepted` under `docs/adr/` and indexed in [16-architecture-decisions.md](../16-architecture-decisions.md).

### Phase 0 Task & Gate Status

| Backlog ID | Check | Status | Observed Result |
|---|---|---|---|
| `AUDIT-001` | Record `git status`, branch, remotes, uncommitted changes | **Complete** | `.git` initialized on `main`; `origin` set to `https://github.com/ravitejam2007-code/arpdesktop.git`; `.gitignore` created; working tree uncommitted awaiting explicit commit authorization. |
| `AUDIT-002` | Record top-level tree and Cargo/npm workspace layout | **Complete** | Documentation-only greenfield workspace verified (`README.md`, `manifest.json`, `.gitignore`, `docs/`); no application `Cargo.toml` or `package.json` scaffolded before Gate A/B approval. |
| `AUDIT-003` | Run current format/lint/build/test commands; save baseline | **Complete (Greenfield Baseline)** | No existing app manifests/tests exist to fail; full Windows toolchain (`rustc`, `cargo`, `node`, `npm`, `git`, WebView2, MSVC `cl.exe`/`link.exe`, Windows SDK `10.0.26100.0`) verified. |
| `AUDIT-004` | Map TUI entry point, agent/session/provider/tool/storage/config modules | **Resolved (N/A — Greenfield)** | Standalone greenfield desktop build confirmed; no legacy TUI/CLI imported. |
| `AUDIT-005` | Classify existing code as reuse, extract, wrap, defer, or replace | **Resolved (N/A — Greenfield)** | Zero legacy source code present or imported; `BE-0` legacy extraction retired. |
| `AUDIT-006` | Confirm target operating systems and whether TUI remains | **Complete** | Windows 10/11 initial OS (macOS and Linux future); desktop-only v1 (no TUI). |
| `AUDIT-007` | Approve desktop shell/stack ADR before scaffolding | **Complete** | `ADR-001` through `ADR-008` recorded as `Accepted` in `docs/adr/` and [16-architecture-decisions.md](../16-architecture-decisions.md). |
| **Gate A / G0** | **Existing state understood & protected; baseline safe** | **READY FOR GATE A APPROVAL** | All Gate A activities (`AUDIT-001`–`AUDIT-007`) are satisfied. Stopped for explicit user Gate A approval (and commit/push authorization if desired) prior to **Stage 1 (`SPEC-*` / Gate B)** specification reconciliation. |

---

## 2. Repository & Git State Inspection (`AUDIT-001`, `AUDIT-002`)

### 2.1 Git Inspection Output

Initial read-only check on 2026-12-28 found no `.git` repository (`fatal: not a git repository (or any of the parent directories): .git`).

On 2026-12-29, as part of Gate A Step 5, a local Git baseline was established **without committing or pushing automatically**:

```text
$ git init -b main
Initialized empty Git repository in C:/Users/ravit/Desktop/ARPCODE/.git/

$ git remote add origin https://github.com/ravitejam2007-code/arpdesktop.git
origin  https://github.com/ravitejam2007-code/arpdesktop.git (fetch)
origin  https://github.com/ravitejam2007-code/arpdesktop.git (push)

$ git status --short --branch
## No commits yet on main
```

Configured global Git identity observed via `git config --list --show-origin`:
- `user.name = ravitejam2007-code`
- `user.email = ravitejam2007@gmail.com`
- `core.autocrlf = true`, `core.symlinks = false`

**Implications:**
- Branch `main`, remote `origin`, and `.gitignore` are in place, protecting against `R-020`.
- An initial baseline commit and optional push await explicit user authorization per Git safety policy.

### 2.2 Complete File Inventory (Before Audit Report Creation)

Every file observed in `C:\Users\ravit\Desktop\ARPCODE` shares the modification timestamp `2026-12-25 11:58:54 AM`:

| Path | Size (Bytes) | Lines | Role |
|---|---:|---:|---|
| [README.md](../../README.md) | 6,660 | 83 | Engineering blueprint overview, reading order, proposed target structure, non-negotiable rules |
| [manifest.json](../../manifest.json) | 1,438 | 40 | Document index (`20` paths) and technical reference URLs (`11` links), prepared `2026-12-25` |
| [docs/00-project-charter.md](../00-project-charter.md) | 4,925 | 74 | Charter, goals, v1 non-goals, core journeys, success measures, roles, assumptions |
| [docs/01-product-requirements.md](../01-product-requirements.md) | 8,254 | 84 | SRS: `FR-001`–`FR-033`, `NFR-001`–`NFR-012`, UI states, MVP scenarios, open questions |
| [docs/02-ux-ui-specification.md](../02-ux-ui-specification.md) | 7,587 | 122 | Screen A (Home), Screen B (Session), Screen C (Command Palette), design tokens, responsive/a11y rules |
| [docs/03-sdlc-roadmap.md](../03-sdlc-roadmap.md) | 7,660 | 123 | Stages 0–7, parallel workstreams, DoR, DoD, release gates `G0`–`G6` |
| [docs/04-system-architecture.md](../04-system-architecture.md) | 8,554 | 120 | Tauri 2 + React + Rust architecture, crate boundaries, runtime flows, concurrency, error model |
| [docs/05-frontend-plan.md](../05-frontend-plan.md) | 6,346 | 101 | React/TypeScript/Vite structure, milestones `FE-0`–`FE-5`, reducer, IPC adapter, test plan |
| [docs/06-backend-plan.md](../06-backend-plan.md) | 6,610 | 110 | Rust services, milestones `BE-0`–`BE-6`, state machines, process runner, redacted logging |
| [docs/07-ai-provider-agent-runtime.md](../07-ai-provider-agent-runtime.md) | 6,067 | 98 | Provider adapters (Anthropic, OpenRouter, OpenAI, Google), credentials, agent loop, Plan/Build rules |
| [docs/08-workspace-tools-git.md](../08-workspace-tools-git.md) | 4,977 | 66 | Workspace scope, initial 9-tool registry, `@` picker, patch lifecycle, read-only Git, process runner |
| [docs/09-data-storage.md](../09-data-storage.md) | 4,069 | 67 | SQLite schema entities, persistence rules, WAL/backup notes, migrations, retention |
| [docs/10-security-privacy.md](../10-security-privacy.md) | 5,403 | 85 | Trust boundaries, threat model, credential policy, Plan/Build enforcement, Tauri hardening checklist |
| [docs/11-ipc-contracts.md](../11-ipc-contracts.md) | 5,327 | 99 | 23 commands, 17 events, envelope schema, error contract, domain type enums |
| [docs/12-testing-qa.md](../12-testing-qa.md) | 5,641 | 113 | Test pyramid, fixture layout, functional/security/visual/a11y/perf QA, CI gates, defect policy |
| [docs/13-release-maintenance.md](../13-release-maintenance.md) | 3,299 | 58 | Environments, semver, packaging, release checklist, update/crash/rollback strategy |
| [docs/14-implementation-backlog.md](../14-implementation-backlog.md) | 6,850 | 113 | 76 tasks across `AUDIT`, `SPEC`, `FOUND`, `HOME`, `PROV`, `SESS`, `CTX`, `BUILD`, `REL`, plus 8 slices |
| [docs/15-risk-register.md](../15-risk-register.md) | 3,692 | 34 | 20 risks (`R-001`–`R-020`) and automatic release blockers |
| [docs/16-architecture-decisions.md](../16-architecture-decisions.md) | 3,127 | 52 | 8 proposed ADRs (`ADR-001`–`ADR-008`) and ADR process |
| [docs/17-technical-references.md](../17-technical-references.md) | 2,256 | 22 | 13 external technical references (Tauri 2, React, Vite, One UI, SQLite) and version-pinning note |
| [docs/adr/ADR-template.md](../adr/ADR-template.md) | 658 | 24 | Standard ADR template (Status, Date, Owner, Context, Decision, Alternatives, Consequences, Verification, Revisit) |

### 2.3 Documentation Location & Link Integrity

- **Directory Layout Confirmation:** All planning documents reside directly inside `docs/` (plus `docs/adr/ADR-template.md`), matching the user's stated layout rather than `docs/development-plan/`. No files were moved or reorganized.
- **`manifest.json` Validation:** Valid JSON. All **20/20** entries in `documents` resolve to existing files in the repository (`README.md`, `docs/00`–`docs/17`, `docs/adr/ADR-template.md`).
- **Markdown Link Validation:** All **18/18** relative links in `README.md` (`docs/00`–`docs/17`) resolve to existing files. All **13/13** links in `docs/17-technical-references.md` are external `https://` URLs.
- **Note on `manifest.json`:** `docs/audits/PHASE_0_REPOSITORY_AUDIT.md` was added at the user's request; `manifest.json` was left unmodified per read-only scope.

---

## 3. Toolchain, Runtime & Build Baseline (`AUDIT-003`)

### 3.1 Observed Host Environment & Tools

Inspected inside the Windows workspace environment on 2026-12-28:

| Component | Status | Observed Details |
|---|---|---|
| Operating System | Present | Microsoft Windows NT `10.0.26300.0` (`Win32NT`); Windows PowerShell `5.1.26100.10248` (`pwsh` not found) |
| Git | Installed | `git version 2.56.1.windows.1` (`C:\Program Files\Git\cmd\git.exe`) |
| Rust (`rustc` / `cargo` / `rustup`) | Installed | `rustc 1.100.0 (0ef1bc386 2026-11-09)`, `cargo 1.100.0 (3acc79c0c 2026-11-05)` |
| Active Rust Toolchain & Target | Configured | `stable-x86_64-pc-windows-msvc` (active, default); target `x86_64-pc-windows-msvc` |
| Node.js | Installed | `v24.24.0` (`C:\Program Files\nodejs\node.exe`) |
| npm | Installed | `11.21.3` (`C:\Program Files\nodejs\npm.ps1`) |
| Microsoft Edge WebView2 Runtime | Installed | Version `159.0.4402.78` (registry `HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`) |
| `pnpm` / `yarn` / `bun` | Not Found | Not present on `PATH` |
| Tauri CLI (`cargo-tauri` / `tauri`) | Not Found | Not present on `PATH` (typically installed locally via `@tauri-apps/cli` devDependency or `cargo-tauri`) |
| `cl` / `link` (MSVC Build Tools) | **Verified Installed** | VS 2022 Community (`C:\Program Files\Microsoft Visual Studio\2022\Community`); MSVC toolset `14.44.35207`: `cl.exe` (`19.44.35230` x64) and `link.exe` (`14.44.35230.0`) executed cleanly; `vcvars64.bat` present (`C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat`). Not on default `PATH` unless initialized via VS env. |
| Windows 10/11 SDK | **Verified Installed** | Version `10.0.26100.0` (`KitsRoot10 = C:\Program Files (x86)\Windows Kits\10\`, `Include\10.0.26100.0` and `Lib\10.0.26100.0` present). |
| `cmake` / `sqlite3` | Not Found on `PATH` | `sqlite3` CLI not required if `rusqlite` `bundled` (compiled with MSVC) is used; `cmake` not currently on `PATH`. |
| Visual Studio Installer (`vswhere.exe`) | Installed (Sandbox Caveat) | `C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe` exists; returned `[]` inside sandboxed shell (likely COM/instance access), while direct disk inspection confirmed VS 2022 Community + MSVC + SDK. |
| Global Cargo crates (`cargo install --list`) | Unreadable in Sandbox | Failed with `Access is denied (os error 5)` on `C:\Users\ravit\.cargo\.crates.toml` |
| Global npm packages (`npm list -g --depth=0`) | Observed | `C:\Users\ravit\AppData\Roaming\npm`: `@mediarulez/cli@`, `@opencode/cli@2.6.7`, `arp-code@1.0.0` (not imported per greenfield rule). |

### 3.2 Baseline Verification Results (`AUDIT-003`)

| Check Category | Command | Result | Notes |
|---|---|---|---|
| Rust format / lint / build / test | `cargo fmt --check`, `cargo clippy`, `cargo test` | **Not Run (No `Cargo.toml`)** | No Rust crates or workspace manifest exist in `C:\Users\ravit\Desktop\ARPCODE`. |
| Frontend typecheck / lint / build / test | `tsc --noEmit`, `npm test`, `npm run build` | **Not Run (No `package.json`)** | No Node/TypeScript/Vite frontend exists in `C:\Users\ravit\Desktop\ARPCODE`. |
| Tauri desktop compile / capability check | `cargo tauri` / `tauri.conf.json` | **Not Run (No Tauri host)** | No `src-tauri/` directory or capability files exist. |

### 3.3 Toolchain Readiness Notes for Windows Implementation

1. **MSVC C++ Build Tools & Windows SDK Confirmed:** Direct filesystem and binary checks on 2026-12-29 verified Visual Studio 2022 Community (`14.44.35207` `cl.exe` `19.44.35230`, `link.exe` `14.44.35230.0`, `vcvars64.bat`) and Windows SDK `10.0.26100.0`. Because `vswhere.exe` returned `[]` inside the sandboxed shell, Stage 3 Rust/Tauri builds should be verified with `vcvars64.bat` (or standard non-sandboxed build environment) if Cargo `cc`/linker auto-detection is blocked by sandbox COM restrictions.
2. **Package Manager Alignment:** `npm` (`11.21.3`) and `node` (`v24.24.0`) are installed and confirmed as the approved frontend package manager (`pnpm`, `yarn`, and `bun` are absent).
3. **Tauri CLI & Network Dependencies:** `tauri`/`cargo-tauri` is not yet installed; `@tauri-apps/cli` (via `npm`) or `cargo-tauri` will be installed during Stage 3 (`FOUND-001`) once Gates A and B pass.

---

## 4. Existing Codebase Mapping & Reuse Classification (`AUDIT-004`, `AUDIT-005`)

### 4.1 Expected vs. Observed Application Structure

The planning documents define a proposed workspace layout in [README.md](../../README.md), [04-system-architecture.md](../04-system-architecture.md), [05-frontend-plan.md](../05-frontend-plan.md), and [06-backend-plan.md](../06-backend-plan.md), and require auditing existing TUI/Rust modules first:

| Expected Area (`AUDIT-004` / Blueprint) | Observed State in `C:\Users\ravit\Desktop\ARPCODE` | Reuse Classification (`AUDIT-005`) |
|---|---|---|
| TUI Entry Point (`apps/tui/` or root binary) | **Absent** | Cannot classify — not present in repository |
| Agent Loop / Session / Mode Logic (`arpcode-core`) | **Absent** | Cannot classify — not present in repository |
| Provider Adapters & Streaming (`arpcode-providers`) | **Absent** | Cannot classify — not present in repository |
| Workspace, Patch, Git & Process Tools (`arpcode-tools`) | **Absent** | Cannot classify — not present in repository |
| SQLite Storage & Migrations (`arpcode-storage`) | **Absent** | Cannot classify — not present in repository |
| Security Policy & Keychain (`arpcode-security`) | **Absent** | Cannot classify — not present in repository |
| Desktop Frontend (`apps/desktop/src/`) | **Absent** | Greenfield (`FE-0`–`FE-5` / `HOME`–`BUILD`) |
| Tauri Host (`apps/desktop/src-tauri/`) | **Absent** | Greenfield (`FOUND-001`–`FOUND-006`) |
| Test Fixtures & Suites (`tests/`) | **Absent** | Greenfield (`12-testing-qa.md` § 3) |

### 4.2 Legacy Audit Resolution (Greenfield Standalone Approved)

`npm list -g --depth=0` observed a global npm package named `arp-code@1.0.0` at `C:\Users\ravit\AppData\Roaming\npm`. On **2026-12-29**, the project owner formally confirmed **Path B (Standalone Greenfield Build)**:
- ARPCODE is developed cleanly from scratch in `C:\Users\ravit\Desktop\ARPCODE` as a **Tauri 2 + React + TypeScript + Vite + Rust** desktop application targeting **Windows 10/11** first (macOS/Linux future).
- No legacy ARPCODE TUI or CLI package will be automatically imported, referenced, merged, or depended upon; `BE-0`, `AUDIT-004`, and `AUDIT-005` legacy extraction steps are retired as N/A.

---

## 5. Planning Blueprint & Cross-Document Audit

### 5.1 Blueprint Quantitative Inventory

- **Functional Requirements ([01-product-requirements.md](../01-product-requirements.md)):** 33 total (`FR-001`–`FR-033`): **30 P0**, **3 P1** (`FR-018`, `FR-029`, `FR-030`).
- **Non-Functional Requirements ([01-product-requirements.md](../01-product-requirements.md)):** 12 total (`NFR-001`–`NFR-012`).
- **Initial Workspace Tools ([08-workspace-tools-git.md](../08-workspace-tools-git.md)):** 9 tools (`list_files`, `read_file`, `search_workspace`, `get_git_status`, `get_git_diff`, `propose_patch`, `apply_patch`, `run_command`, `revert_patch`).
- **IPC Catalogue ([11-ipc-contracts.md](../11-ipc-contracts.md)):** **23 commands** and **17 event kinds**.
- **Backlog ([14-implementation-backlog.md](../14-implementation-backlog.md)):** **76 tasks** across 9 phases (`AUDIT`: 7, `SPEC`: 9, `FOUND`: 9, `HOME`: 7, `PROV`: 8, `SESS`: 9, `CTX`: 7, `BUILD`: 11, `REL`: 9) and **8 vertical slices**.
- **Risks ([15-risk-register.md](../15-risk-register.md)):** **20 risks** (`R-001`–`R-020`).
- **Architecture Decision Records ([16-architecture-decisions.md](../16-architecture-decisions.md)):** **8 ADRs** (`ADR-001`–`ADR-008`), promoted from `Proposed` to `Accepted` on 2026-12-29 in `docs/adr/`.

### 5.2 Gaps, Contradictions & Ambiguities Found Across Documents

1. **Missing Visual Reference Screenshots (Blocks `SPEC-004`–`SPEC-008`, `HOME-001`, `REL-003`):**
   [README.md](../../README.md), [00-project-charter.md](../00-project-charter.md), [02-ux-ui-specification.md](../02-ux-ui-specification.md), [12-testing-qa.md](../12-testing-qa.md), and [17-technical-references.md](../17-technical-references.md) designate the three supplied ARPCODE screenshots as *"the concrete visual source of truth"* and instruct developers to *"sample exact colours/spacing from the uploaded screenshots"*. However, **no image files exist in the repository**. The screenshots should be committed (e.g., under `docs/references/`) before Phase 1 UX work begins.

2. **IPC Contract (`docs/11`) Omissions vs. Functional, Tool & Storage Specs (`docs/01`, `docs/02`, `docs/07`, `docs/08`, `docs/09`):**
   - **Missing `session_delete` command:** [09-data-storage.md](../09-data-storage.md) (§ 6, § 9) requires defining session deletion semantics and testing explicit history deletion, but [11-ipc-contracts.md](../11-ipc-contracts.md) § 2 has no `session_delete` command.
   - **Missing `/compact` persistence & IPC contract:** `FR-014` / `FR-018` and [07-ai-provider-agent-runtime.md](../07-ai-provider-agent-runtime.md) § 8 require storing compacted summaries linked to original turns and letting users inspect the summary without deleting the transcript. Neither [09-data-storage.md](../09-data-storage.md) § 2 (proposed entities) nor [11-ipc-contracts.md](../11-ipc-contracts.md) § 2 (commands) defines a compaction entity/table or a `session_compact` / summary retrieval contract.
   - **Missing immediate mode/model switch commands:** `FR-015` (`/plan`, `/build`) and `FR-016` (`/model`) require switching mode or provider/model on the active session without submitting a prompt. [11-ipc-contracts.md](../11-ipc-contracts.md) only passes `mode/provider/model` on `session_create` and `session_send_message`; it lacks `session_set_mode` or `session_set_model` (if intended to persist immediately in SQLite before the next turn).
   - **Missing `patch_revert` command:** [08-workspace-tools-git.md](../08-workspace-tools-git.md) § 2 includes `revert_patch` in the initial tool registry, whereas [11-ipc-contracts.md](../11-ipc-contracts.md) § 2 includes `patch_apply` and `patch_reject` without a `patch_revert` user command (clarify whether revert is agent-only via `approval_resolve` or also user-invokable from UI).
   - **Process approval vs. patch approval schema:** `approval_resolve` and `approval.required` in [11-ipc-contracts.md](../11-ipc-contracts.md) do not yet distinguish payload schemas for `apply_patch`, `run_command` (exact `argv`, `cwd`, expected effects), `revert_patch`, or outside-root access.
   - **Patch batch vs. single patch granularity:** [01-product-requirements.md](../01-product-requirements.md) § 6 and [07-ai-provider-agent-runtime.md](../07-ai-provider-agent-runtime.md) § 7 refer to approving *"patch batches"*, whereas [09-data-storage.md](../09-data-storage.md) and [11-ipc-contracts.md](../11-ipc-contracts.md) model a single `patch_id` (affecting one or more files). Reconcile into one canonical data model in `SPEC-009` / `BE-1`.

3. **State Enum & Event Name Divergences (`docs/01`, `docs/05`, `docs/06`, `docs/11`):**
   - `SessionStatus` in [11-ipc-contracts.md](../11-ipc-contracts.md) (`Ready | Working | NeedsApproval | Interrupted | Failed`) differs from the 9 user-facing states in [01-product-requirements.md](../01-product-requirements.md) § 4 (`Ready`, `Preparing`, `Streaming`, `Tool running`, `Needs approval`, `Applying patch`, `Completed`, `Interrupted`, `Error`). Mapping which user-facing states derive from `SessionStatus` vs. active `TurnStatus` / `PatchStatus` needs explicit documentation.
   - `TurnStatus` uses `ToolPending/ToolRunning` in [06-backend-plan.md](../06-backend-plan.md) § 5 vs. `WaitingApproval` in [11-ipc-contracts.md](../11-ipc-contracts.md) § 7.
   - `ToolStatus` includes `SchemaValidated` and `Approved` in [06-backend-plan.md](../06-backend-plan.md) § 5, which are absent from [11-ipc-contracts.md](../11-ipc-contracts.md) § 7.
   - [05-frontend-plan.md](../05-frontend-plan.md) § 4 lists reducer actions (`message_delta`, `tool_started`, etc.) that omit `tool_failed`, `patch_stale`, `assistant_completed`, and `session_status_changed` present in [11-ipc-contracts.md](../11-ipc-contracts.md) § 4 (`assistant.delta`, `tool.failed`, `patch.stale`, `assistant.completed`, `session.status_changed`).

4. **`/compact` Priority Tension (`docs/01`) — Decision Confirmed, Doc Sync Pending Stage 1:**
   - `FR-014` (*Provide `/plan`, `/build`, `/model`, `/diff` and `/compact`*) is marked **P0**, while `FR-018` (*`/compact` stores a summary without deleting the transcript*) is marked **P1**. Approved Master Prompt § 23 confirms `/compact` as **P0**; update `FR-018` priority in [01-product-requirements.md](../01-product-requirements.md) during Stage 1 (`SPEC-001`).

5. **ADR Formalization Gap (`docs/16` vs. `docs/adr/ADR-template.md` & `AUDIT-007`) — Resolved (2026-12-29):**
   - `ADR-001` through `ADR-008` have been formalized under `docs/adr/` using [ADR-template.md](../adr/ADR-template.md) and indexed as `Accepted` in [16-architecture-decisions.md](../16-architecture-decisions.md).

6. **WebView2 Keyboard Shortcut Conflict Surface (`docs/02`):**
   - [02-ux-ui-specification.md](../02-ux-ui-specification.md) § 5 lists `Ctrl+K`, `Ctrl+B`, `Ctrl+M`, `Ctrl+D`, `Ctrl+L`, and conditional `Tab`. Several of these (`Ctrl+L`, `Ctrl+D`, `Ctrl+K`) overlap default Chromium/Edge WebView2 browser accelerators and must be explicitly tested and intercepted/configured during `SPEC-006` / `CTX-006`.

7. **Exact Version Pinning Pending (`docs/17`):**
   - [17-technical-references.md](../17-technical-references.md) notes that exact Rust, Tauri, React, Vite, TypeScript, and crate/package versions must be pinned and lockfiles committed before implementation. No pinned versions or lockfiles exist yet.

---

## 6. Phase 0 Risk Register Review (`docs/15-risk-register.md`)

Updated directly in [15-risk-register.md](../15-risk-register.md) on 2026-12-29:

| Risk ID | Planning Assumption | Observed Phase 0 Status / Adjustment |
|---|---|---|
| `R-001` | Desktop port breaks or duplicates Rust/TUI logic | **Closed / N/A (Greenfield).** Standalone desktop build confirmed; no legacy TUI/CLI imported. |
| `R-020` | Existing uncommitted work lost during restructuring | **Mitigated (Pending Commit Authorization).** `.git` initialized on `main`, `origin` configured, `.gitignore` added; ready for authorized baseline commit. |
| `R-015` / `R-019` | OS keychain and process differences across platforms | Windows (`10.0.26300.0`) + WebView2 (`159.0.4402.78`) + Windows SDK (`10.0.26100.0`) verified; Windows 10/11 locked as initial OS. |
| `R-017` | Visual parity / missing reference screenshots | **Elevated.** Original 3 screenshots remain absent from repo; follow [02-ux-ui-specification.md](../02-ux-ui-specification.md) and track missing images as a final visual QA blocker (`REL-003`). |
| `R-021` | **Sandboxed `vswhere` COM lookup vs. VS 2022 MSVC** | VS 2022 Community MSVC `14.44.35207` (`cl.exe`/`link.exe`) and Windows SDK `10.0.26100.0` verified on disk; run Stage 3 Rust builds with `vcvars64.bat` or non-sandboxed VS environment if needed. |

---

## 7. Gate A Results & Stage 1 Entry Checklist

**Gate A Status (2026-12-29):** All Phase 0 tasks (`AUDIT-001`–`AUDIT-007`) are complete:
1. Greenfield repository state verified; existing `docs/`, `README.md`, and `manifest.json` preserved in place.
2. Legacy TUI/CLI extraction assumptions resolved as retired/N/A.
3. Windows 10/11 build prerequisites (`rustc`/`cargo 1.100.0`, `node v24.24.0`, `npm 11.21.3`, `git 2.56.1`, WebView2 `159.0.4402.78`, VS 2022 MSVC `14.44.35207` `cl.exe`/`link.exe`, Windows SDK `10.0.26100.0`) verified.
4. Git baseline initialized on `main` with `origin` = `https://github.com/ravitejam2007-code/arpdesktop.git` and `.gitignore`, with zero automatic commits or pushes.
5. `ADR-001` through `ADR-008` recorded as `Accepted` in `docs/adr/` and [16-architecture-decisions.md](../16-architecture-decisions.md).
6. Audit ([PHASE_0_REPOSITORY_AUDIT.md](PHASE_0_REPOSITORY_AUDIT.md)), backlog ([14-implementation-backlog.md](../14-implementation-backlog.md)), and risk register ([15-risk-register.md](../15-risk-register.md)) updated.

### Pending Next Actions (After User Gate A Approval)
1. **Optional Git Baseline Commit (requires explicit user authorization):** Stage and commit the Phase 0 documentation, ADR, `.gitignore`, and audit baseline on `main`.
2. **Proceed to Stage 1 (`SPEC-001`–`SPEC-009` / Gate B):** Update planning docs (`00`, `01`, `03`, `06`, `07`, `09`, `11`, `12`, `manifest.json`) to reconcile `/compact` as P0, `session_delete`, `session_set_mode`, `patch_revert`, `run_command` approval payloads, aligned `SessionStatus`/`TurnStatus`/`ToolStatus` enums, event names, requirement traceability, and Stage 2 system/UI design before Stage 3 Tauri/React scaffolding.
