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
| R-017 | Visual parity between built app and reference screens (`REL-003`). | Medium | Medium | **Slice 2 Home compared (2026-12-29):** [SLICE_2_HOME_SCREEN.png](audits/SLICE_2_HOME_SCREEN.png) visually inspected against [01-home-screen.png](references/01-home-screen.png) (matches palette, typography, composer proportions, and metadata row; provisional `(Preview)` model label and empty-prompt disabled Send state preserved intentionally per Slice 2 spec). Screen B/C & final parity tracked under Slices 4/6 and `REL-003`. |
| R-018 | User assumes all prompt data stays local. | Medium | High | Provider data-transfer disclosure, show provider/model, no silent failover. |
| R-019 | Process behaviour differs across OSs. | Medium | High | Process abstraction, Windows-first verification, structured argv, avoid shell assumptions. |
| R-020 | Existing uncommitted work lost during restructuring. | Low | Critical | **Stage 0–3 committed (`9838511`, `d96ddad`, `98b04ab`, `17dca5e`):** Local Git baseline active on `main`; Slice 2 implementation & lockfiles (`@tauri-apps/plugin-dialog`, `dunce`, `tauri-plugin-dialog`) uncommitted pending user review and commit approval. |
| R-021 | Sandboxed `vswhere` COM lookup vs. Windows Rust/Tauri build. | **Closed (Mitigated)** | Low | **Stage 3 verified (2026-12-29):** VS 2022 Community MSVC `14.44.35207` (`cl.exe`/`link.exe`) + Windows SDK `10.0.26100.0` compiled and linked Tauri `2.13.1`, `libsqlite3-sys`, `11/11` Rust tests, `tauri dev`, and standalone embedded `arpcode-desktop.exe` using `vcvars64.bat`. |
| R-022 | Dev-only npm advisories (`vitest`/`jsdom`) and `esbuild@0.28.2` install-script notice. | Low | Low | **Investigated in Slice 2 (2026-12-29):** `npm audit --omit=dev` reports `0` production vulnerabilities; `5` advisories in `npm audit` are test-only (`vitest` / `jsdom` / `parse5` / `tinypool`, requiring breaking `vitest@5` / `jsdom@31` major bump to resolve) and `esbuild@0.28.2` postinstall script is intentionally blocked by npm 11 `allowScripts` policy (`@esbuild/win32-x64` prebuilt binary operates cleanly). Defer major test-tooling upgrades to a separate authorized maintenance change. |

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
