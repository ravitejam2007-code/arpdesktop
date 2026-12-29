# 15 — ARPCODE Desktop Risk Register

Initial estimates; revise after repository audit and threat model.

| ID | Risk | Likelihood | Impact | Mitigation / detection |
|---|---|---:|---:|---|
| R-001 | Desktop port breaks or duplicates Rust/TUI logic. | Closed (N/A) | Low | **Phase 0 resolved (2026-12-29):** Standalone greenfield desktop build confirmed; no legacy TUI/CLI imported or extracted. |
| R-002 | WebView receives excessive filesystem/shell privilege. | Medium | Critical | Least-privilege Tauri capabilities, narrow app IPC, review every plugin. |
| R-003 | Model path escapes workspace. | Medium | Critical | Canonical path check per operation, symlink/junction tests, strict schemas. |
| R-004 | Build runs harmful command unnoticed. | Medium | Critical | Ask-before-execute, exact argv/cwd shown, no shell interpolation, time/output caps. |
| R-005 | API key leaks through UI/log/database/diagnostics. | Medium | Critical | OS keychain, secret handles, redaction and automated scans. |
| R-006 | Stale patch overwrites user edit. | Medium | High | Preimage hash check at apply; reject stale patch and retain audit record. |
| R-007 | Provider API/model changes break integration. | High | Medium | Adapter contract tests, hybrid curated + live model catalogue, controlled updates. |
| R-008 | Streaming/tool-call framing parsed incorrectly. | Medium | High | Provider-specific parsers and chunk-boundary/malformed-stream tests. |
| R-009 | Event race causes incorrect UI state. | Medium | High | Stable IDs/sequence, idempotent reducer and snapshot refresh on gaps. |
| R-010 | Draft lost on palette/provider/resize. | Medium | Medium | Dedicated composer state, focus/caret tests and resize regression. |
| R-011 | Large repository context exhausts memory/model budget. | High | Medium | File/byte/count caps, ignore rules, budget estimator and P0 `/compact`. |
| R-012 | Tool output floods UI/database. | Medium | Medium | Output caps, truncation markers, summaries and bounded persistence. |
| R-013 | Compact window layout becomes unusable. | Medium | Medium | Responsive layouts, graceful compact mode, resize tests under streaming. |
| R-014 | DB migration corrupts history. | Low | Critical | Versioned migrations, backups, upgrade/recovery tests. |
| R-015 | OS keychain differs across supported platforms. | Medium | High | Windows 10/11 Credential Manager first; isolated OS trait for future macOS/Linux verification. |
| R-016 | Scope delays first usable release. | High | Medium | Lock P0; defer editor, sync, marketplace and multi-agent features. |
| R-017 | Visual parity between built app and reference screens (`REL-003`). | Medium | Medium | **Stage 2 calibrated (2026-12-29):** After Gate B conditional exception, all 3 screenshots were added to `docs/references/*.png` and tokens calibrated (`SPEC-008`); run final implemented-UI visual comparison in Stage 5 (`REL-003`). |
| R-018 | User assumes all prompt data stays local. | Medium | High | Provider data-transfer disclosure, show provider/model, no silent failover. |
| R-019 | Process behaviour differs across OSs. | Medium | High | Process abstraction, Windows-first verification, structured argv, avoid shell assumptions. |
| R-020 | Existing uncommitted work lost during restructuring. | Low | Critical | **Stage 0/1/2 committed (`9838511`, `d96ddad`, `98b04ab`):** Local Git baseline active on `main`; Stage 3 foundation files & lockfiles uncommitted pending review and explicit commit approval. |
| R-021 | Sandboxed `vswhere` COM lookup vs. Windows Rust/Tauri build. | **Closed (Mitigated)** | Low | **Stage 3 verified (2026-12-29):** VS 2022 Community MSVC `14.44.35207` (`cl.exe`/`link.exe`) + Windows SDK `10.0.26100.0` compiled and linked Tauri `2.13.1`, `libsqlite3-sys`, `11/11` Rust tests, `tauri dev`, and standalone embedded `arpcode-desktop.exe` using `vcvars64.bat`. |

## Automatic release blockers

- Confirmed credential disclosure.
- Workspace path escape or unapproved process execution.
- Plan mode can mutate or execute.
- Patch silently overwrites a changed file.
- Critical data loss/database corruption.
- Installer/update executes unverified code.
- Core workflow has an unhandled crash.

## Risk review cadence

Update after Phase 0; revisit when tool types/Tauri plugins are added; revisit provider risks before model-catalog releases; review data risks before migrations; review all high risks before release candidate.
