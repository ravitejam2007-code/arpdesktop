# 14 — Implementation Backlog and Acceptance Gates

Use these IDs to create issues/tasks in the actual project. Split tasks into small reviewed changes.

## Phase 0 — Repository audit (AUDIT)

- [x] AUDIT-001 Record `git status`, branch, remotes and uncommitted changes. *(Resolved 2026-12-29: Git initialized on `main`, remote `origin` set to `https://github.com/ravitejam2007-code/arpdesktop.git`, `.gitignore` added; working tree uncommitted pending explicit user commit authorization.)*
- [x] AUDIT-002 Record top-level tree and Cargo/npm workspace arrangement. *(Resolved 2026-12-28/29: verified documentation-only greenfield root with `README.md`, `manifest.json`, `.gitignore`, and `docs/`.)*
- [x] AUDIT-003 Run current format/lint/build/test commands; save baseline. *(Resolved 2026-12-28/29: greenfield baseline has no existing `Cargo.toml`/`package.json` tests; verified Windows 10/11 toolchain — `rustc`/`cargo 1.100.0`, `node v24.24.0`, `npm 11.21.3`, `git 2.56.1`, WebView2 `159.0.4402.78`, VS 2022 MSVC `14.44.35207` `cl.exe`/`link.exe`, Windows SDK `10.0.26100.0`.)*
- [x] AUDIT-004 Map TUI entry point, agent/session/provider/tool/storage/config modules. *(Resolved 2026-12-29 as N/A — Greenfield: standalone desktop implementation with no automatic legacy TUI/CLI import; see [PHASE_0_REPOSITORY_AUDIT.md](audits/PHASE_0_REPOSITORY_AUDIT.md).)*
- [x] AUDIT-005 Classify existing code as reuse, extract, wrap, defer or replace. *(Resolved 2026-12-29 as N/A — Greenfield: no legacy code imported or extracted; `BE-0` legacy extraction retired.)*
- [x] AUDIT-006 Confirm target operating systems and whether TUI remains. *(Resolved 2026-12-29: Windows 10/11 initial desktop OS, macOS/Linux future; desktop-only v1 without TUI.)*
- [x] AUDIT-007 Approve desktop shell/stack ADR before scaffolding. *(Resolved 2026-12-29: `ADR-001` through `ADR-008` accepted under `docs/adr/` and [16-architecture-decisions.md](16-architecture-decisions.md).)*

**Gate A:** existing state is understood and protected; no speculative repo restructuring. *(Verified 2026-12-29 in [PHASE_0_REPOSITORY_AUDIT.md](audits/PHASE_0_REPOSITORY_AUDIT.md); awaiting final Gate A user approval and optional commit authorization before Stage 1 `SPEC-*`.)*

## Phase 1 — Product and design (SPEC)

- [ ] SPEC-001 Approve P0 requirements.
- [ ] SPEC-002 Confirm patch approval and process execution policy.
- [ ] SPEC-003 Confirm provider implementation order/model catalogue approach.
- [ ] SPEC-004 Recreate Home screen.
- [ ] SPEC-005 Recreate Session screen including tool/patch states.
- [ ] SPEC-006 Recreate slash/context palette and keyboard map.
- [ ] SPEC-007 Define empty, loading, error, approval, compact and narrow states.
- [ ] SPEC-008 Calibrate design tokens from screenshots.
- [ ] SPEC-009 Complete threat model and IPC contract.

**Gate B:** UX, permission policy and contracts reviewed.

## Phase 2 — Desktop foundation (FOUND)

- [ ] FOUND-001 Add Tauri desktop shell without breaking current app.
- [ ] FOUND-002 Add React/TypeScript/Vite frontend.
- [ ] FOUND-003 Add production capability/CSP baseline.
- [ ] FOUND-004 Add typed IPC wrappers.
- [ ] FOUND-005 Add typed event envelope and subscription cleanup.
- [ ] FOUND-006 Add Rust errors and frontend mapping.
- [ ] FOUND-007 Add structured redacted logging.
- [ ] FOUND-008 Add SQLite migration runner/app data directory.
- [ ] FOUND-009 Add CI format/lint/type-check/test/build gates.

**Gate C:** clean checkout launches desktop shell and typed Rust round-trip; CI green.

## Phase 3 — Home and project (HOME)

- [ ] HOME-001 Build light-theme tokens and surface primitives.
- [ ] HOME-002 Build centered Home composer.
- [ ] HOME-003 Build Build/Plan selector.
- [ ] HOME-004 Build native folder picker.
- [ ] HOME-005 Add Rust ProjectService/canonical root.
- [ ] HOME-006 Add read-only Git branch/status service.
- [ ] HOME-007 Wire project metadata and error/empty states.

**Gate D:** fixture repository opens and shows truthful path/Git state.

## Phase 4 — Providers and secrets (PROV)

- [ ] PROV-001 Implement fake provider and shared contract suite.
- [ ] PROV-002 Implement OS keychain abstraction.
- [ ] PROV-003 Add credential save/test/delete commands.
- [ ] PROV-004 Build provider settings UI.
- [ ] PROV-005 Implement first real provider.
- [ ] PROV-006 Add model catalogue/capabilities contract.
- [ ] PROV-007 Add remaining Anthropic/OpenAI/Google/OpenRouter adapters.
- [ ] PROV-008 Add provider error/retry/cancel tests.

**Gate E:** chosen provider works; raw key never enters frontend/logs/database.

## Phase 5 — Session and streaming (SESS)

- [ ] SESS-001 Implement project/session/message/turn storage.
- [ ] SESS-002 Implement session create/list/load.
- [ ] SESS-003 Build session header and message list.
- [ ] SESS-004 Implement provider streaming parser.
- [ ] SESS-005 Emit ordered assistant delta events.
- [ ] SESS-006 Implement React event reducer.
- [ ] SESS-007 Build persistent composer.
- [ ] SESS-008 Implement cancel/stop/interrupted state.
- [ ] SESS-009 Implement session restoration after restart.

**Gate F:** open project → select provider → send → stream → restart → reopen session works.

## Phase 6 — Context and command palette (CTX)

- [ ] CTX-001 Implement bounded file list/read/search.
- [ ] CTX-002 Add path/symlink controls and security tests.
- [ ] CTX-003 Build `@` context palette.
- [ ] CTX-004 Build slash command palette.
- [ ] CTX-005 Implement `/plan`, `/build`, `/model`, `/diff`, `/compact`.
- [ ] CTX-006 Add shortcuts/focus/IME tests.
- [ ] CTX-007 Implement compaction summary without deleting transcript.

**Gate G:** context and commands work without workspace boundary bypass.

## Phase 7 — Build tools and review (BUILD)

- [ ] BUILD-001 Define tool registry and schema validation.
- [ ] BUILD-002 Implement backend Plan/Build policy state machine.
- [ ] BUILD-003 Implement tool activity events/cards.
- [ ] BUILD-004 Implement structured patch proposal.
- [ ] BUILD-005 Build diff viewer and review UI.
- [ ] BUILD-006 Implement approval request/resolution.
- [ ] BUILD-007 Implement stale-patch detection and safe apply.
- [ ] BUILD-008 Implement reject/audit trail.
- [ ] BUILD-009 Implement Git diff summary after changes.
- [ ] BUILD-010 Implement bounded command runner with approval.
- [ ] BUILD-011 Test process cancellation/output caps.

**Gate H:** user can review/approve patch; Plan cannot mutate; process execution is bounded/approved.

## Phase 8 — Hardening and release (REL)

- [ ] REL-001 Complete functional/regression suites.
- [ ] REL-002 Complete adversarial security suite.
- [ ] REL-003 Complete reference visual/resize regression.
- [ ] REL-004 Complete accessibility audit.
- [ ] REL-005 Measure performance baseline.
- [ ] REL-006 Complete Windows installer/upgrade/uninstall smoke test.
- [ ] REL-007 Test other OSs before claiming support.
- [ ] REL-008 Write provider/data privacy disclosure.
- [ ] REL-009 Prepare release checklist, changelog and known issues.

**Gate I:** all P0 pass, no critical/high finding, verified release package.

## Vertical slices

| Slice | User-visible outcome | Frontend | Backend | Exit test |
|---|---|---|---|---|
| 1 | App opens | Window/theme/home shell | Tauri host/health command | Clean build launches. |
| 2 | Project opened | Picker/metadata | Canonical root/Git read | Fixture repo status is correct. |
| 3 | Provider selected | Provider/model control | Keychain/provider test | Key saved securely. |
| 4 | Chat response | Session/composer | Store/stream | Output streams and persists. |
| 5 | Context selected | `@` picker/chips | Bounded search/read | Only allowed files attach. |
| 6 | Plan/Build | Selector/commands | Enforced mode policy | Plan mutation is rejected. |
| 7 | Patch reviewed | Tool card/diff UI | Proposal/approval/apply | Stale patch cannot overwrite. |
| 8 | Test command run | Approval/output UI | Process runner | Timeout/cancel behaves safely. |

## Commit discipline

- Keep each change scoped to one task/slice.
- Do not restructure before AUDIT-007.
- Run targeted tests, then wider suite before merge.
- Do not commit or push unless explicitly requested.
- Record deviations in the issue/ADR.
