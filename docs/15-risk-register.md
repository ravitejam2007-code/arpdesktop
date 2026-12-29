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
| R-008 | Streaming/tool-call framing parsed incorrectly. | Low | High | **Slice 4 runtime-verified (2026-12-29):** `SseFrameParser` + `TurnManager` streaming runtime + `sessionReducer` verified end-to-end with `FakeProvider` chunks, cancellation, and error normalization. |
| R-009 | Event race causes incorrect UI state. | Low | High | **Slice 4 mitigated (2026-12-29):** `sessionReducer.ts` implements `event_id` deduplication, cross-session isolation, early pre-IPC event buffering with sequence-preserving `upsertMessage` re-sorting, terminal-turn immunity, and `session_get` snapshot refresh on sequence gaps. |
| R-010 | Draft lost on palette/provider/resize. | Medium | Medium | Dedicated composer state, focus/caret tests and resize regression. |
| R-011 | Large repository context exhausts memory/model budget. | High | Medium | File/byte/count caps, ignore rules, budget estimator and P0 `/compact`. |
| R-012 | Tool output floods UI/database. | Medium | Medium | Output caps, truncation markers, summaries and bounded persistence. |
| R-013 | Compact window layout becomes unusable. | Medium | Medium | Responsive layouts, graceful compact mode, resize tests under streaming. |
| R-014 | DB migration corrupts history. | Low | Critical | Versioned migrations, backups, upgrade/recovery tests. |
| R-015 | OS keychain differs across supported platforms. | Low (Win) / Med | High | **Slice 3 Windows verified (2026-12-29):** `WindowsCredentialStore` (`keyring` `3.6.3` `windows-native`, `ARPCODE`/`provider:<id>`) passed host `CredWriteW`/`CredReadW`/`CredDeleteW` roundtrip and live desktop restart/deletion; isolated `CredentialStore` trait retained for future macOS/Linux verification. |
| R-016 | Scope delays first usable release. | High | Medium | Lock P0; defer editor, sync, marketplace and multi-agent features. |
| R-017 | Visual parity between built app and reference screens (`REL-003`). | Low | Medium | **Slice 4–6 Screen A/B/C verified (2026-12-29):** Collision-aware `usePopoverPosition` resolved compact-viewport (`< 680px`) popover overflow ([SLICE_4_POPOVER_FIX.png](audits/SLICE_4_POPOVER_FIX.png)), Screen B aligns with [02-conversation-screen.png](references/02-conversation-screen.png), and Screen C `CommandPalette` aligns with [03-command-palette.png](references/03-command-palette.png) ([SLICE_6_COMMAND_PALETTE.png](audits/SLICE_6_COMMAND_PALETTE.png), [SLICE_6_COMPACT_VIEWPORT.png](audits/SLICE_6_COMPACT_VIEWPORT.png)). Final resize/patch review matrix tracked under `REL-003`. |
| R-018 | User assumes all prompt data stays local. | Medium | High | Provider data-transfer disclosure, show provider/model, no silent failover. |
| R-019 | Process behaviour differs across OSs. | Medium | High | Process abstraction, Windows-first verification, structured argv, avoid shell assumptions. |
| R-020 | Existing uncommitted work lost during restructuring. | Low | Critical | **Stage 0–4 Slice 3 committed locally (`9838511`..`d6b428b`):** Local Git baseline active on `main`; Slice 4–6 changes remain uncommitted in working tree because sandbox denies `.git/index.lock` writes (host `git commit` required). |
| R-021 | Sandboxed `vswhere` COM lookup vs. Windows Rust/Tauri build. | **Closed (Mitigated)** | Low | **Stage 3 verified (2026-12-29):** VS 2022 Community MSVC `14.44.35207` (`cl.exe`/`link.exe`) + Windows SDK `10.0.26100.0` compiled and linked Tauri `2.13.1`, `libsqlite3-sys`, `11/11` Rust tests, `tauri dev`, and standalone embedded `arpcode-desktop.exe` using `vcvars64.bat`. |
| R-022 | Dev-only npm advisories (`vitest`/`jsdom`), `esbuild@0.28.2` install-script notice, and `libsqlite3-sys` `RUSTSEC-2026-0459`. | Medium | Medium | **Re-assessed in Slice 5 (2026-12-29):** Verified `RUSTSEC-2026-0459` against `advisory-db` (`CVE-2026-119375`, local `-wal` page-size mismatch in SQLite `< 3.54.0`; remediation requires `rusqlite >= 0.41.0` / `libsqlite3-sys >= 0.39.0`). Remediations (`rusqlite 0.41.0`, `vitest 5.1.2`, `jsdom 31.3.0`) are not cached offline and remain pending network-enabled fetch. |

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
