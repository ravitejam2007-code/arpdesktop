# 15 — ARPCODE Desktop Risk Register

Initial estimates; revise after repository audit and threat model.

| ID | Risk | Likelihood | Impact | Mitigation / detection |
|---|---|---:|---:|---|
| R-001 | Desktop port breaks or duplicates Rust/TUI logic. | Closed (N/A) | Low | **Phase 0 resolved (2026-12-29):** Standalone greenfield desktop build confirmed; no legacy TUI/CLI imported or extracted. |
| R-002 | WebView receives excessive filesystem/shell privilege. | Medium | Critical | Least-privilege Tauri capabilities, narrow app IPC, review every plugin. |
| R-003 | Model path escapes workspace. | Medium | Critical | Canonical path check per operation, symlink/junction tests, strict schemas. |
| R-004 | Build runs harmful command unnoticed. | Low | Critical | **Slice 8 mitigated (2026-12-30):** Shell-free `CommandValidator` allowlist (`cargo`, `rustc`, `rustfmt`, `node`, `git`, `python`), `JobObjectGuard` process-tree containment, `ProcessEnvironmentPolicy` key stripping, single-use `action_hash`-bound `ApprovalKind::RunCommand`, `CommandExecutionCard` pre-approval display, and strict Plan-mode denial verified (`SLICE_8_COMMAND_APPROVAL.png`..`SLICE_8_COMMAND_HISTORY.png`). |
| R-005 | API key leaks through UI/log/database/diagnostics. | Low | Critical | **Slice 3 mitigated:** `WindowsCredentialStore` (`keyring` `3.6.3` `windows-native` + `SecretString` `zeroize`), transient UI input clear on submit/close, canary scans passing across SQLite DB/WAL, `localStorage`/`sessionStorage`, UIA nodes, and error messages (`REL-008` ongoing). |
| R-006 | Stale patch overwrites user edit. | Medium | High | Preimage hash check at apply; reject stale patch and retain audit record. |
| R-007 | Provider API/model changes break integration; live cloud endpoints untested until user keys supplied. | High | Medium | **Slice 3 mock-verified (2026-12-29):** Hybrid curated + live `model_cache` (`0002_provider_catalogue_metadata.sql`), adapter mock-HTTP contract suite (`Anthropic`, `OpenRouter`, `OpenAI`, `Gemini`, `Fake`), and graceful deprecation handling complete; live external cloud API smoke tests remain pending user-supplied credentials & authorization (Gate E partial). |
| R-008 | Streaming/tool-call framing parsed incorrectly. | Low | High | **Slice 4 runtime-verified (2026-12-29):** `SseFrameParser` + `TurnManager` streaming runtime + `sessionReducer` verified end-to-end with `FakeProvider` chunks, cancellation, and error normalization. |
| R-009 | Event race causes incorrect UI state. | Low | High | **Slice 4 mitigated (2026-12-29):** `sessionReducer.ts` implements `event_id` deduplication, cross-session isolation, early pre-IPC event buffering with sequence-preserving `upsertMessage` re-sorting, terminal-turn immunity, and `session_get` snapshot refresh on sequence gaps. |
| R-010 | Draft lost on palette/provider/resize. | Medium | Medium | Dedicated composer state, focus/caret tests and resize regression. |
| R-011 | Large repository context exhausts memory/model budget. | High | Medium | File/byte/count caps, ignore rules, budget estimator and P0 `/compact`. |
| R-012 | Tool output floods UI/database. | Low | Medium | **Slice 8 mitigated (2026-12-30):** Aggregate `MAX_TOOL_OUTPUT_BYTES = 64 KiB` cap across stdout+stderr enforced in `ProcessManager::drain_stream_sync`, ANSI/control-char sanitization, secret redaction, and truncated SQLite excerpt persistence (`0004_command_execution_metadata.sql`). |
| R-013 | Compact window layout becomes unusable. | Medium | Medium | Responsive layouts, graceful compact mode, resize tests under streaming. |
| R-014 | DB migration corrupts history. | Low | Critical | Versioned migrations, backups, upgrade/recovery tests. |
| R-015 | OS keychain differs across supported platforms. | Low (Win) / Med | High | **Slice 3 Windows verified (2026-12-29):** `WindowsCredentialStore` (`keyring` `3.6.3` `windows-native`, `ARPCODE`/`provider:<id>`) passed host `CredWriteW`/`CredReadW`/`CredDeleteW` roundtrip and live desktop restart/deletion; isolated `CredentialStore` trait retained for future macOS/Linux verification. |
| R-016 | Scope delays first usable release. | High | Medium | Lock P0; defer editor, sync, marketplace and multi-agent features. |
| R-017 | Visual parity between built app and reference screens (`REL-003`). | Low | Medium | **Slice 4–6 Screen A/B/C verified (2026-12-29):** Collision-aware `usePopoverPosition` resolved compact-viewport (`< 680px`) popover overflow ([SLICE_4_POPOVER_FIX.png](audits/SLICE_4_POPOVER_FIX.png)), Screen B aligns with [02-conversation-screen.png](references/02-conversation-screen.png), and Screen C `CommandPalette` aligns with [03-command-palette.png](references/03-command-palette.png) ([SLICE_6_COMMAND_PALETTE.png](audits/SLICE_6_COMMAND_PALETTE.png), [SLICE_6_COMPACT_VIEWPORT.png](audits/SLICE_6_COMPACT_VIEWPORT.png)). Final resize/patch review matrix tracked under `REL-003`. |
| R-018 | User assumes all prompt data stays local. | Medium | High | Provider data-transfer disclosure, show provider/model, no silent failover. |
| R-019 | Process behaviour differs across OSs. | Medium | High | Process abstraction, Windows-first verification, structured argv, avoid shell assumptions. |
| R-020 | Existing uncommitted work lost during restructuring. | Low | Critical | **Stage 0–4 Slice 7 committed locally (`9838511`..`2734cc0`):** Local Git baseline active on `main`; Slice 8 changes verified in working tree awaiting user commit/push authorization. |
| R-021 | Sandboxed `vswhere` COM lookup vs. Windows Rust/Tauri build. | **Closed (Mitigated)** | Low | **Stage 3 verified (2026-12-29):** VS 2022 Community MSVC `14.44.35207` (`cl.exe`/`link.exe`) + Windows SDK `10.0.26100.0` compiled and linked Tauri `2.13.1`, `libsqlite3-sys`, `11/11` Rust tests, `tauri dev`, and standalone embedded `arpcode-desktop.exe` using `vcvars64.bat`. |
| R-022 | Dev-only npm advisories (`vitest`/`jsdom`), `esbuild@0.28.2` install-script notice; `RUSTSEC-2026-0459` remediated. | Low | Medium | **Slice 7 remediated (2026-12-30):** Upgraded `rusqlite` `0.32.1` -> `0.44.0` (`libsqlite3-sys 0.41.0`), resolving `RUSTSEC-2026-0459` (`cargo audit` passed with 0 vulnerabilities). `npm audit --omit=dev` has 0 vulnerabilities; 5 dev-only advisories (`vitest`/`jsdom`/`parse5`/`tinypool`) remain tracked here rather than applying breaking `--force` upgrades. |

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
