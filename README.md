# ARPCODE Desktop — Engineering Blueprint

**Prepared:** 25 December 2026 (Stage 6 Release Candidate Verification: 30 December 2026)  
**Status:** Stage 0–5 committed locally on `main` (`8622baf`); Stage 6 Windows Release Build (`arpcode-desktop.exe`, `10.58 MB`) & NSIS Installer (`ARPCODE_0.1.0_x64-setup.exe`, `3.52 MiB`) packaged and verified for Internal Release Candidate (uncommitted pending user approval). Gate E live cloud API smoke tests (`PROV-005`/`PROV-007`), formal Narrator/multi-DPI hardware checks (`REL-004`), and Authenticode signing remain open prior to public release. See [docs/installation-guide.md](docs/installation-guide.md) and [docs/user-guide.md](docs/user-guide.md).

## Purpose

This document set turns the three supplied ARPCODE design screens into a product specification and an SDLC-based implementation plan. It covers product scope, user experience, architecture, frontend, backend, AI providers, workspace tools, persistence, security, IPC, QA, release, backlog and risks.

It is a plan, not a claim that these modules already exist or that implementation is complete.

## What the three reference screens represent

| Reference | Product surface | Core responsibilities |
|---|---|---|
| Home screen | Project-start experience | ARPCODE identity, centered prompt composer, Build/Plan selector, provider/model selection, project/folder, branch, clean/modified status, path and Send. |
| Session screen | Active coding conversation | Session header/status, usage indicator, user/assistant messages, visible tool activity, patch summary/diff, persistent bottom composer and context chips. |
| Command palette | Slash command and context selector | `/` commands, `@` project context, search, keyboard navigation, selected result and shortcut hints. |

The screenshots are the concrete visual source of truth. The One UI influence should guide hierarchy, comfort, focus surfaces, rounded components and responsive interaction. Use ARPCODE branding and assets; do not copy Samsung logos, proprietary icons or imply affiliation.

## Proposed technical baseline

| Layer | Proposed technology | Responsibility |
|---|---|---|
| Desktop shell | Tauri 2 | Native window, lifecycle, WebView/Rust bridge and packaging. |
| Frontend | React + TypeScript + Vite | Screens, state, composer, palette, streaming presentation and settings. |
| Local backend | Rust | Agent orchestration, filesystem, Git, processes, provider adapters, permissions and storage. |
| Persistence | SQLite | Projects, sessions, messages, tool runs, patch metadata and settings metadata. |
| Secrets | OS credential store/keychain | Provider API keys; never persist raw keys in SQLite or frontend storage. |
| AI networking | Rust HTTP client + streaming parsers | Anthropic, OpenRouter, OpenAI and Google adapters. |

**Backend clarification:** v1 does not need a separately deployed web service or localhost HTTP server. React runs in the desktop WebView and calls Rust application services through typed Tauri IPC. Rust communicates directly over HTTPS with the provider selected by the user.

Phase 0 confirmed a **standalone greenfield build** targeting Windows 10/11 first (macOS and Linux future), without importing any legacy ARPCODE TUI or CLI implementation. Paths below are target structures created incrementally only as responsibilities are implemented.

## Recommended reading order

1. [Project charter](docs/00-project-charter.md)
2. [Product requirements / SRS](docs/01-product-requirements.md)
3. [UX and UI specification](docs/02-ux-ui-specification.md)
4. [SDLC and delivery roadmap](docs/03-sdlc-roadmap.md)
5. [System architecture](docs/04-system-architecture.md)
6. [Frontend plan](docs/05-frontend-plan.md)
7. [Backend plan](docs/06-backend-plan.md)
8. [AI providers and agent runtime](docs/07-ai-provider-agent-runtime.md)
9. [Workspace tools and Git](docs/08-workspace-tools-git.md)
10. [Data storage](docs/09-data-storage.md)
11. [Security and privacy](docs/10-security-privacy.md)
12. [IPC contracts](docs/11-ipc-contracts.md)
13. [Testing and QA](docs/12-testing-qa.md)
14. [Release and maintenance](docs/13-release-maintenance.md)
15. [Implementation backlog](docs/14-implementation-backlog.md)
16. [Risk register](docs/15-risk-register.md)
17. [Architecture decisions](docs/16-architecture-decisions.md)
18. [Technical references](docs/17-technical-references.md)
19. [Phase 0 repository audit](docs/audits/PHASE_0_REPOSITORY_AUDIT.md)
20. [Requirement traceability matrix](docs/audits/REQUIREMENT_TRACEABILITY_MATRIX.md)

## Proposed target repository structure

```text
ARPCODE/
├─ apps/
│  ├─ desktop/
│  │  ├─ src/                  # React + TypeScript frontend
│  │  └─ src-tauri/            # Tauri host and IPC commands
│  └─ tui/                     # Keep only if TUI remains supported
├─ crates/
│  ├─ arpcode-core/            # Domain, sessions, modes, agent loop
│  ├─ arpcode-providers/       # Provider adapters and streaming
│  ├─ arpcode-tools/           # Workspace, patches, Git, process runner
│  ├─ arpcode-storage/         # SQLite repositories and migrations
│  └─ arpcode-security/        # Permission policy and secret-store boundary
├─ docs/
├─ tests/
│  ├─ fixtures/
│  ├─ integration/
│  └─ e2e/
├─ Cargo.toml
└─ package.json                # Only if a root JS workspace is adopted
```

Do not create this structure blindly. Phase 0 must inspect the actual repository, package boundaries, tests, build commands and uncommitted changes. Adapt the design if a sound structure already exists.

## Non-negotiable engineering rules

- Keep presentation separate from filesystem, shell, Git, credential and network privileges.
- Enforce permissions in Rust; frontend checks and model instructions are not security boundaries.
- Plan mode is strictly read-only.
- Build mode is scoped and approval-controlled, not unrestricted.
- Bind every filesystem operation to an explicitly opened workspace root.
- Do not invoke commands through an unrestricted shell by default.
- Show and record diffs; detect stale patches before writing.
- Persist messages and tool state so sessions recover after interruption.
- Treat provider output, repository content and tool output as untrusted input.
- Never commit, push, delete or overwrite user work automatically.
- Never log API keys, authorization headers, raw environment variables or prompt content by default.
- Keep desktop v1 focused; do not import legacy TUI/CLI packages automatically.

## First-release outcome

A user can open a local project, configure a provider key safely, select a compatible model, start a Plan or Build session, send a prompt, see streamed output and tool activity, attach project context with `@`, inspect Git status, review/approve/reject a patch, run approved verification commands and reopen sessions after restarting the app. The UI remains usable while streaming and resizing.

## How to use this plan

Treat each section as an SDLC gate. Build small vertical slices. Every feature needs a requirement ID, UI states, a Rust contract, a permission rule, tests and acceptance evidence. Record important technical choices in ADRs.

## Repeatable Development & Verification Commands (Windows)

From `apps/desktop/` (initialize Visual Studio MSVC environment via `vcvars64.bat` if running outside a Developer PowerShell):

```powershell
# Frontend quality & test suite
npm install
npm run format:check
npm run lint
npm run typecheck
npm test
npm run build

# Rust & Tauri backend checks (inside apps/desktop/src-tauri/ with vcvars64.bat)
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test

# Desktop dev launch & standalone embedded debug build (inside apps/desktop/)
npm run tauri dev
npx tauri build --debug --no-bundle
```
