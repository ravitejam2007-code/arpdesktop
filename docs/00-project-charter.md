# 00 — ARPCODE Desktop Project Charter

## Product statement

ARPCODE Desktop is a local-first AI coding workspace. It lets a developer work with an AI assistant inside a selected local repository to understand code, plan tasks, propose changes, inspect diffs and run approved development operations.

## Product goals

1. Make starting a task immediate: open a project, select Build or Plan, choose provider/model and submit a prompt.
2. Make agent activity observable: show tool name, target, status, duration/result, patch summary and final outcome.
3. Make code changes reviewable through diffs, approval state and rejection/recovery paths.
4. Keep project access scoped and enforce permissions in Rust.
5. Follow the supplied screens: calm, focused, minimal desktop experience.
6. Keep AI provider choice flexible through BYOK.
7. Build cleanly on the approved greenfield Tauri 2 + Rust + React desktop architecture while preserving the specification baseline and keeping domain logic decoupled from UI.

## First-release non-goals

- A full IDE replacement with debugger, extension marketplace and complete editor ecosystem.
- Mandatory ARPCODE account, hosted coding execution or cloud sync.
- Multi-user collaboration or shared workspaces.
- Unattended background agents that modify projects without a visible active session.
- Arbitrary MCP/plugin execution or unrestricted network access.
- Automatic Git commit/push, deployment or destructive cleanup.
- Billing or provider resale.

## Primary user and environment

**Primary user:** a developer working locally in one repository at a time and seeking AI-assisted understanding, planning, implementation and verification.

**Usage assumptions:** desktop workstation, keyboard-first interaction, potentially dirty Git worktree, user-supplied provider key, and a requirement not to overwrite work silently.

## Core journeys

### A. Start a task
1. Launch ARPCODE.
2. Select/open a local project.
3. Choose provider and compatible model.
4. Choose Plan or Build.
5. Enter prompt and optionally add `@` context.
6. Submit and enter the session screen.

### B. Plan without editing
1. Select Plan or use `/plan`.
2. Submit the task.
3. Agent reads only allowed project context.
4. Agent returns steps, affected files, assumptions, risks and verification.
5. No patch application or process execution is possible in this mode.

### C. Implement and review
1. Select Build or `/build`.
2. Agent analyses the task and requests tools.
3. Tool activity appears in the conversation.
4. Proposed file changes appear as diffs.
5. User approves/rejects according to the active policy.
6. Agent runs approved checks and reports results and remaining work.

### D. Inspect or change session controls
1. Open palette with `/` or `Ctrl+K`.
2. Choose `/model`, `/diff` or `/compact`.
3. Execute the command without losing the current draft or session.

## Success measures

| Measure | Desired outcome | Evidence |
|---|---|---|
| Onboarding | User can open a repo and send first prompt without documentation. | Usability test. |
| Session reliability | No lost message or corrupt session after normal restart/interruption. | Persistence/recovery tests. |
| Change transparency | Every applied patch has a reviewable change record. | Audit and integration tests. |
| Permission safety | No workspace escape or unapproved process execution. | Adversarial tests. |
| Responsive UI | No clipping/crash/composer loss while resizing. | Resize matrix. |
| Provider portability | Common workflows work for every provider declared supported. | Provider contract suite. |

## Assumptions requiring validation

- Screenshots are the visual authority for v1. *(Stage 2 calibrated 2026-12-29: the three reference screenshots are stored in `docs/references/01-home-screen.png`, `02-conversation-screen.png`, `03-command-palette.png` and calibrated into CSS tokens in `docs/02-ux-ui-specification.md`; implemented-UI visual parity runs in Stage 5 `REL-003`.)*
- **Stage 0/1 Resolved Scope Decisions (2026-12-29):**
  - Standalone greenfield Tauri 2 + React + TypeScript (strict) + Vite + Rust desktop application (`ADR-001`); no legacy ARPCODE TUI or CLI is imported or maintained.
  - Windows 10/11 is the initial target operating system; macOS and Linux support are future platforms claimed only after verification.
  - Product is local-first and BYOK; prompts and selected context are transmitted directly over HTTPS from Rust to the user-selected provider.
  - Every patch application, tracked patch reversion, and workspace command execution requires explicit user approval in v1 (`ADR-006`).
  - `/compact` is a **P0** v1 requirement (`ADR-007`).
  - `FakeProvider` is implemented first for deterministic testing, followed by `AnthropicProvider` as the first real provider, then OpenRouter, OpenAI, and Google Gemini (`ADR-003`).
- `Claude 3.7 Sonnet` in the screenshot is an illustrative label, not a promise of current availability. Model IDs and capabilities must come from a hybrid curated + live discovery catalogue (`ADR-003`).

## Roles (even for a solo developer)

| Role | Accountability |
|---|---|
| Product owner | Scope and acceptance. |
| UX owner | Screen flows, visual system, accessibility. |
| Frontend owner | React UI and event/state handling. |
| Backend owner | Rust services, tools, providers and storage. |
| Security reviewer | IPC, filesystem, process, secret and provider boundaries. |
| QA owner | Test plan, regression and release evidence. |

## Approval gates

No feature moves to implementation until its UI state, IPC contract, security implications and acceptance criteria are recorded. No release candidate ships until the release checklist is satisfied.
