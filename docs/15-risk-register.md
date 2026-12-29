# 15 — ARPCODE Desktop Risk Register

Initial estimates; revise after repository audit and threat model.

| ID | Risk | Likelihood | Impact | Mitigation / detection |
|---|---|---:|---:|---|
| R-001 | Desktop port breaks or duplicates Rust/TUI logic. | Closed (N/A) | Low | **Phase 0 resolved (2026-12-29):** Standalone greenfield desktop build confirmed; no legacy TUI/CLI imported or extracted. |
| R-002 | WebView receives excessive filesystem/shell privilege. | Medium | Critical | Least-privilege Tauri capabilities, narrow app IPC, review every plugin. |
| R-003 | Model path escapes workspace. | Medium | Critical | Canonical path check per operation, symlink/junction tests, strict schemas. |
| R-004 | Build runs harmful command unnoticed. | Medium | Critical | Ask-before-execute, exact argv/cwd shown, no shell interpolation, time/output caps. |
| R-005 | API key leaks through UI/log/database/diagnostics. | Low | Critical | **Slice 3 mitigated:** `WindowsCredentialStore` (`keyring` `3.6.3` `windows-native` + `SecretString` `zeroize`), transient UI input clear on submit/close, canary scans passing across SQLite DB/WAL, `localStorage`/`sessionStorage`, UIA nodes, and error messages (`REL-008` ongoing). |
| R-006 | Stale patch overwrites user edit. | Medium | High | Preimage hash check at apply; reject stale patch and retain audit record. |
| R-007 | Provider API/model changes break integration; live cloud endpoints untested until user keys supplied. | High | Medium | **Slice 3 mock-verified (2026-12-29):** Hybrid curated + live `model_cache` (`0002_provider_catalogue_metadata.sql`), adapter mock-HTTP contract suite (`Anthropic`, `OpenRouter`, `OpenAI`, `Gemini`, `Fake`), and graceful deprecation handling complete; live external cloud API smoke tests remain pending user-supplied credentials & authorization (Gate E partial). |
| R-008 | Streaming/tool-call framing parsed incorrectly. | Low | High | **Slice 3 unit-verified:** `SseFrameParser` tested on split multi-byte UTF-8 chunks, partial JSON `tool_use`/`tool_calls`, multi-event packets, OpenRouter mid-stream SSE errors, and Gemini `SAFETY`/`MALFORMED_FUNCTION_CALL` states (end-to-end UI rendering completes in Slice 4). |
| R-009 | Event race causes incorrect UI state. | Medium | High | Stable IDs/sequence, idempotent reducer and snapshot refresh on gaps. |
| R-010 | Draft lost on palette/provider/resize. | Medium | Medium | Dedicated composer state, focus/caret tests and resize regression. |
| R-011 | Large repository context exhausts memory/model budget. | High | Medium | File/byte/count caps, ignore rules, budget estimator and P0 `/compact`. |
| R-012 | Tool output floods UI/database. | Medium | Medium | Output caps, truncation markers, summaries and bounded persistence. |
| R-013 | Compact window layout becomes unusable. | Medium | Medium | Responsive layouts, graceful compact mode, resize tests under streaming. |
| R-014 | DB migration corrupts history. | Low | Critical | Versioned migrations, backups, upgrade/recovery tests. |
| R-015 | OS keychain differs across supported platforms. | Low (Win) / Med | High | **Slice 3 Windows verified (2026-12-29):** `WindowsCredentialStore` (`keyring` `3.6.3` `windows-native`, `ARPCODE`/`provider:<id>`) passed host `CredWriteW`/`CredReadW`/`CredDeleteW` roundtrip and live desktop restart/deletion; isolated `CredentialStore` trait retained for future macOS/Linux verification. |
| R-016 | Scope delays first usable release. | High | Medium | Lock P0; defer editor, sync, marketplace and multi-agent features. |
| R-017 | Visual parity between built app and reference screens (`REL-003`). | Medium | Medium | **Slice 2 Home & Slice 3 BYOK UI inspected (2026-12-29):** [SLICE_2_HOME_SCREEN.png](audits/SLICE_2_HOME_SCREEN.png) matches [01-home-screen.png](references/01-home-screen.png); Slice 3 [SLICE_3_PROVIDER_SETTINGS.png](audits/SLICE_3_PROVIDER_SETTINGS.png), [SLICE_3_MODEL_SELECTOR.png](audits/SLICE_3_MODEL_SELECTOR.png), and [SLICE_3_PROVIDER_STATUS.png](audits/SLICE_3_PROVIDER_STATUS.png) adhere to One UI light tokens (`#F2F2F7`/`#FFFFFF`/`#1C1C1E`); minor bottom-edge popover scroll fold occurs on compact viewports (< 680 CSS px height). Screen B/C & final parity tracked under Slices 4/6 and `REL-003`. |
| R-018 | User assumes all prompt data stays local. | Medium | High | Provider data-transfer disclosure, show provider/model, no silent failover. |
| R-019 | Process behaviour differs across OSs. | Medium | High | Process abstraction, Windows-first verification, structured argv, avoid shell assumptions. |
| R-020 | Existing uncommitted work lost during restructuring. | Low | Critical | **Stage 0–4 Slice 2 committed locally (`9838511`, `d96ddad`, `98b04ab`, `17dca5e`, `a7129f5`):** Local Git baseline active on `main`; Slice 3 BYOK provider implementation, migration `0002`, and Cargo crates (`futures-util`, `keyring`, `reqwest`, `zeroize`) uncommitted in working tree pending user review and commit approval. |
| R-021 | Sandboxed `vswhere` COM lookup vs. Windows Rust/Tauri build. | **Closed (Mitigated)** | Low | **Stage 3 verified (2026-12-29):** VS 2022 Community MSVC `14.44.35207` (`cl.exe`/`link.exe`) + Windows SDK `10.0.26100.0` compiled and linked Tauri `2.13.1`, `libsqlite3-sys`, `11/11` Rust tests, `tauri dev`, and standalone embedded `arpcode-desktop.exe` using `vcvars64.bat`. |
| R-022 | Dev-only npm advisories (`vitest`/`jsdom`) and `esbuild@0.28.2` install-script notice (`cargo-audit` not installed). | Low | Low | **Re-checked in Slice 3 (2026-12-29):** `npm audit --omit=dev` reports `0` production vulnerabilities; `5` advisories remain dev-only (`vitest`/`jsdom`), and `esbuild@0.28.2` postinstall remains blocked by npm `allowScripts`. On Cargo side, `reqwest` `0.13.5` uses Windows Schannel `native-tls` (avoiding `aws-lc-rs`/CMake build risks), and `cargo-audit` is not installed locally (offline security audit pending tool install/CI). |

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
