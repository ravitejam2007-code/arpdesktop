# 03 — SDLC and Delivery Roadmap

## 1. Delivery model

Use an iterative SDLC with formal stage gates and short vertical slices. Do not complete the entire frontend first and then build the backend. A feature is complete only when its UI, Rust service, permission rule, persistence behaviour, tests and acceptance evidence are all present.

## 2. SDLC stages

### Stage 0 — Initiation and repository discovery *(Completed — Gate A)*
**Objective:** establish the real starting point and protect existing work.

Activities:
- Inspect current branch, worktree, uncommitted changes, tags and recent commits (initialized `main` with `origin` and `.gitignore` for greenfield baseline).
- Record package layout, language/runtime versions, build/test/lint commands and verified Windows 10/11 toolchain (`rustc`/`cargo 1.100.0`, `node v24.24.0`, `npm 11.21.3`, Edge WebView2 `159.0.4402.78`, VS 2022 MSVC `14.44.35207` `cl.exe`/`link.exe`, Windows SDK `10.0.26100.0`).
- Confirm standalone greenfield desktop implementation; legacy TUI/CLI extraction (`AUDIT-004`/`005`/`BE-0`) retired as N/A.
- Record accepted architecture decisions (`ADR-001`–`ADR-008`).

Deliverables: [PHASE_0_REPOSITORY_AUDIT.md](audits/PHASE_0_REPOSITORY_AUDIT.md), `.gitignore`, `docs/adr/ADR-001..008`, and baseline commit on `main`.

**Exit gate:** greenfield baseline verified, Git baseline committed locally, Windows prerequisites verified, and `ADR-001`–`ADR-008` accepted.

### Stage 1 — Requirements and scope
**Objective:** approve the v1 product boundary.

Activities:
- Review charter and SRS.
- Confirm desktop-only v1, Windows 10/11 initial OS scope, `FakeProvider` -> `Anthropic` provider order, explicit patch/command approval defaults, `/compact` as `P0`, and reconciled DB/IPC contracts.
- Ensure every P0 requirement (`FR-001`–`FR-028`, `FR-031`–`FR-036`) has acceptance criteria.
- Build a complete traceability matrix: requirement → UX → contract → implementation → tests ([REQUIREMENT_TRACEABILITY_MATRIX.md](audits/REQUIREMENT_TRACEABILITY_MATRIX.md)).

Deliverables: reconciled SRS/storage/IPC specs, approved P0/P1 scope, traceability matrix and updated product backlog.

**Exit gate:** every P0 has acceptance criteria and a test strategy; no open contract contradiction blocks Stage 2/3. *(Gate B conditional exception recorded 2026-12-29 allowing Stage 2 design; the 3 reference PNGs were subsequently supplied in `docs/references/`, resolving `SPEC-008` token calibration.)*

### Stage 2 — UX, architecture and threat design *(Completed 2026-12-29)*
**Objective:** define screens, module boundaries and security controls before implementation.

Activities:
- Saved and visually calibrated the three reference screens (`docs/references/01-home-screen.png`, `02-conversation-screen.png`, `03-command-palette.png`) in [02-ux-ui-specification.md](02-ux-ui-specification.md), resolving `SPEC-008`.
- Defined complete frontend component hierarchy ([05-frontend-plan.md](05-frontend-plan.md)) and empty/working/error/approval/compact/resize states.
- Finalized directional system architecture, Rust module hierarchy, startup/shutdown lifecycle ([04-system-architecture.md](04-system-architecture.md)), concrete `0001_initial.sql` DDL for all `13` tables ([09-data-storage.md](09-data-storage.md)), unified Rust/TypeScript wire types for `29` IPC commands and `22` events ([11-ipc-contracts.md](11-ipc-contracts.md)), all `12` state machine lifecycles + Windows build procedure ([06-backend-plan.md](06-backend-plan.md)), agent/provider/tool schemas ([07-ai-provider-agent-runtime.md](07-ai-provider-agent-runtime.md), [08-workspace-tools-git.md](08-workspace-tools-git.md)), Tauri capabilities/CSP threat controls ([10-security-privacy.md](10-security-privacy.md)), and multi-layer QA architecture ([12-testing-qa.md](12-testing-qa.md)).

Deliverables: calibrated UX specification & tokens, frontend/backend hierarchies, `0001_initial.sql` DDL, typed IPC contracts, state machines, security/CSP design, testing architecture, and `ADR-001`–`ADR-008`.

**Exit gate:** frontend/backend can implement against stable contracts; no privileged capability exists without a policy. *(Stage 2 completed 2026-12-29; awaiting user approval to start Stage 3 foundation scaffolding.)*

### Stage 3 — Foundation and developer experience *(Completed — Gate C Verified 2026-12-29)*
**Objective:** create a repeatable development environment.

Activities:
- Initialized Tauri `2.13.1` shell, React `19.3.1`/TypeScript `5.9.3` (strict)/Vite `7.3.8` frontend (`npm`) and Rust backend (`Cargo`) in `apps/desktop/`.
- Configured formatting, linting, type checks, Vitest, Rust tests, and `.github/workflows/ci.yml`.
- Implemented SQLite `0001_initial.sql` (`13` tables, `8` indexes, WAL, FKs, SHA-256 checksums, orphan recovery) and redacted `tracing` JSON logging.
- Configured least-privilege Tauri `capabilities/default.json` and Tauri v2 CSP (`ipc: http://ipc.localhost`).
- Created disposable `fixtures/fixture-project/`, golden `fixtures/contracts/*.json`, and deterministic `FakeProvider`.
- Generated `package-lock.json` and `Cargo.lock` (uncommitted pending explicit user commit authorization).

Deliverables: `apps/desktop` foundation shell, verified `tauri dev` + embedded binary launch, green local checks, and live IPC health/event round-trip (`STAGE_3_FOUNDATION_SCREENSHOT.png`).

**Exit gate:** a fresh checkout runs the documented dev command; tests do not require live API keys. *(Gate C verified & committed locally at `17dca5e` on 2026-12-29.)*

### Stage 4 — Implementation (vertical slices)
Recommended order matching the 8 vertical slices:
1. Application foundation (`FOUND` / Slice 1): Tauri shell, typed IPC, DB migrations, `FakeProvider`, basic CSP/capabilities.
2. Home and workspace (`HOME` / Slice 2 — **Completed & Committed Locally `a7129f5`**): calibrated light-mode tokens, UI primitives, `HomeScreen`, reusable `PromptComposer`, `ModeSegmentedControl` (`Build`/`Plan`), native folder picker (`tauri-plugin-dialog` `2.9.0` with `dialog:allow-open`), Rust `ProjectService` (`dunce` `1.0.5` + SQLite `projects`/`settings` persistence), read-only `GitService`, live desktop verification, and [SLICE_2_HOME_SCREEN.png](audits/SLICE_2_HOME_SCREEN.png).
3. AI provider management (`PROV` / Slice 3 — **Gate E Partially Completed 2026-12-29**): OS credential storage (`WindowsCredentialStore` via `keyring` `3.6.3` `windows-native` + `SecretString`), migration `0002_provider_catalogue_metadata.sql`, shared HTTPS `ProviderHttpClient` (`reqwest` `0.13.5` Schannel `native-tls`) + UTF-8 `SseFrameParser`, `AnthropicProvider`/`OpenRouterProvider`/`OpenAIProvider`/`GeminiProvider`/`FakeProvider`, hybrid SQLite `model_cache`, `ProviderManager`, `ProviderSettingsDialog`, live `ProviderSelector` + searchable `ModelSelector`, mock-HTTP/desktop/Credential Manager verification, and [SLICE_3_PROVIDER_SETTINGS.png](audits/SLICE_3_PROVIDER_SETTINGS.png) / [SLICE_3_MODEL_SELECTOR.png](audits/SLICE_3_MODEL_SELECTOR.png) / [SLICE_3_PROVIDER_STATUS.png](audits/SLICE_3_PROVIDER_STATUS.png). *(Offline, mock-HTTP, Windows Credential Manager, and live desktop checks pass; live external provider API smoke verification remains pending user-supplied credentials and explicit authorization.)*
4. Conversation and streaming (`SESS` / Slice 4): session/message/turn storage, Conversation screen, streaming parser, event reducer, persistent composer, cancel & restart recovery.
5. Workspace context (`CTX-001`..`003` / Slice 5): file list/read/search, secret exclusion, path/symlink containment, `@` file references.
6. Command palette (`CTX-004`..`007` / Slice 6): `/` palette, keyboard navigation, `/plan`, `/build`, `/model`, `/diff`, `/compact` (P0 non-destructive summary).
7. Agent and patch management (`BUILD-001`..`009` / Slice 7): mode-enforced tool registry, agent loop, tool cards, `propose_patch`, diff viewer, hash-bound approval, stale detection, `apply_patch`, `revert_patch`.
8. Command execution and verification (`BUILD-010`..`011` / Slice 8): controlled shell-free `run_command`, approval payload, streaming stdout/stderr, timeouts, cancellation, post-run Git diff refresh and final summary.

**Exit gate per slice:** acceptance tests pass, no known security bypass exists, and UI/backend state stays consistent.

### Stage 5 — Verification and validation
Activities:
- Run unit, component, IPC contract, provider contract, integration, E2E, security, accessibility, performance and regression tests.
- Use mock provider servers for deterministic provider tests; use limited live smoke tests separately.
- Test Windows packaging/install/upgrade/uninstall.
- Test resize, long text, high DPI, keyboard-only use, offline and cancellation.
- Test path traversal, symlinks, shell injection, stale patches and secret leakage.

Deliverables: test report, security findings, performance baseline and release-candidate defect list.

**Exit gate:** all P0 requirements pass; no open critical/high security issue; release blockers are closed or explicitly accepted.

### Stage 6 — Release and deployment
Activities:
- Configure application metadata, icons and installer.
- Sign builds where platform requirements/certificates allow.
- Create versioning and release notes.
- Verify clean install, upgrade, recovery and uninstall behaviour.
- Publish checksums and verified install instructions.
- Keep diagnostics opt-in and redacted.

**Exit gate:** packaged build installs and launches on each claimed OS.

### Stage 7 — Operations and maintenance
Activities:
- Triage bugs/crashes.
- Monitor provider API and model changes.
- Patch dependencies on a planned cadence.
- Maintain migration compatibility and recovery tests.
- Prioritise based on user workflow quality, not feature count.

**Exit gate:** each release has known issues, rollback guidance and migration path.

## 3. Parallel workstreams

| Workstream | Deliverables | Dependency |
|---|---|---|
| Product/UX | SRS, screen states, tokens, usability checks | Scope |
| Frontend | React screens, composer, palette, event state | IPC + UX |
| Backend/core | Session, policy, tools, storage | Domain contracts |
| Providers | Adapters, streaming, model metadata | Secret store + provider interface |
| Security | Path/process, credentials, approvals | Threat model |
| QA/release | Automated tests, packages, regression | Continuous integration |

## 4. Delivery cadence

- Keep main branch buildable.
- Use small independently reviewable changes.
- Use short-lived feature branches if workstreams run in parallel.
- Require formatting, lint, type-check, tests and review before merge.
- Do not batch the whole frontend/backend into one enormous change.
- Add `CHANGELOG.md` when user-visible releases begin.

## 5. Definition of Ready

A work item is ready when it has a requirement ID, user outcome, affected UI/API state, happy/error paths, security implications, persistence/cancellation requirements, tests, dependencies and acceptance evidence.

## 6. Definition of Done

- Implementation matches approved contract.
- Rust and TypeScript types are synchronised.
- Backend permission checks exist.
- Success, loading, empty, error and cancellation states are handled.
- Tests pass.
- No secret/sensitive workspace content is logged.
- Keyboard and resize checks pass.
- Docs/ADRs updated.
- Change reviewed and scoped.

## 7. Release gates

| Gate | Evidence |
|---|---|
| G0 Baseline safe | Existing app builds/tests; worktree audit complete. |
| G1 Design approved | Requirements, flows, threat model, IPC approved. |
| G2 Foundation ready | CI green; app boots; secure capability baseline. |
| G3 First useful workflow | Open project → configure provider → send/stream. |
| G4 Coding workflow | Plan/Build, context, tools, diff and approval work. |
| G5 Release candidate | P0, security, accessibility, resize and packaging pass. |
| G6 Public release | Installer, checksums, release notes and known issues ready. |
