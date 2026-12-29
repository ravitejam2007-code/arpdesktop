# ARPCODE Desktop — Engineering Blueprint

**Prepared:** 25 December 2026  
**Status:** Proposed baseline; validate against the current repository before implementation.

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

**Backend clarification:** v1 does not need a separately deployed web service. React runs in the desktop WebView and calls Rust application services through Tauri IPC. Rust communicates directly with the provider selected by the user. Consider a remote service later only if sync, accounts or collaboration becomes a real requirement.

The current ARPCODE Rust/TUI code must be audited before restructuring. Reuse stable domain logic, keep the existing app buildable during extraction and avoid a destructive rewrite. Paths below are proposed targets, not a statement about the current repository.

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
- Keep the current TUI operational until the desktop path is stable, unless a deliberate product decision retires it.

## First-release outcome

A user can open a local project, configure a provider key safely, select a compatible model, start a Plan or Build session, send a prompt, see streamed output and tool activity, attach project context with `@`, inspect Git status, review/approve/reject a patch, run approved verification commands and reopen sessions after restarting the app. The UI remains usable while streaming and resizing.

## How to use this plan

Treat each section as an SDLC gate. Build small vertical slices. Every feature needs a requirement ID, UI states, a Rust contract, a permission rule, tests and acceptance evidence. Record important technical choices in ADRs.
