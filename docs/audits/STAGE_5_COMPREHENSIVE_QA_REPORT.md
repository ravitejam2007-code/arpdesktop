# Stage 5 — Comprehensive QA Report

**Date:** 2026-12-30  
**Scope:** Full-application regression, recalculated implementation inventory, SQLite integrity, 27-step E2E workflow, and Stage 5 findings.

## 1. Recalculated Implementation Inventory (Actual Codebase)

| Artifact Category | Original Baseline | Current Implemented Count | Source |
|---|---:|---:|---|
| IPC Commands (`invoke_handler`) | `29` | **`39`** | `apps/desktop/src-tauri/src/lib.rs` |
| SQLite Migrations | `1` (`0001`) | **`4`** (`0001`–`0004`) | `apps/desktop/src-tauri/migrations/*.sql` |
| Registered Agent Tools | `9` | **`9`** (`run_command` enabled in Build mode) | `apps/desktop/src-tauri/src/tools/mod.rs` |
| Functional Requirements (`FR`) | `36` (`34` P0, `2` P1) | **`36`** | `docs/audits/REQUIREMENT_TRACEABILITY_MATRIX.md` |
| Non-Functional Requirements (`NFR`) | `12` | **`12`** | `docs/audits/REQUIREMENT_TRACEABILITY_MATRIX.md` |
| ADRs | `8` | **`8`** | `docs/adr/ADR-001`..`ADR-008` |

## 2. Test Suite Summary

- **Frontend (`vitest run`):** `11` test files, **`35` passed**, `0` failed (`App.test.tsx`, `HomeScreen.test.tsx`, `ConversationScreen.test.tsx`, `ProviderSettingsDialog.test.tsx`, `ContextPicker.test.tsx`, `CommandPalette.test.tsx`, `PatchReviewCard.test.tsx`, `CommandExecutionCard.test.tsx`, `sessionReducer.test.ts`, `contracts.test.ts`, `usePopoverPosition.test.ts`).
- **Rust (`cargo test --offline`):** **`52` passed**, `0` failed, `3` ignored (host-only).
- **Windows Host (`cargo test --offline -- --ignored`):** **`3` passed**, `0` failed (`windows_credential_manager_disposable_roundtrip`, `blocks_windows_junction_targeting_outside_workspace`, `resolves_windows_junction_to_canonical_root_without_duplicate`).
- **SQLite Integrity & Migrations:** Migrations `0001`–`0004` verified immutable (SHA-256 matched); `PRAGMA foreign_keys = ON`, checksum tamper rejection, v1->v2 upgrade, session cascade delete, and restart recovery all verified.

## 3. 27-Step Live Desktop E2E Workflow (`verify_stage5_e2e.mjs`)

Executed end-to-end against `arpcode-desktop.exe` + `FakeProvider` + disposable Git repo (`exit 0`):
- Launched desktop app, opened project, attached `@` context (`src/main.ts`), ran Plan mode read-only `agent analyze`, switched to Build mode, rejected first patch (file unchanged), approved & applied second patch (file updated on disk), approved & ran `node --version` (`Exit 0`), inspected `/diff` (`Ctrl+D`), requested & approved revert via `PatchHistoryDialog` (file restored on disk), compacted conversation (`Ctrl+L`), verified zero secrets in `localStorage`/`sessionStorage`, restarted app, and verified persisted summary, patches, and commands.

## 4. Stage 5 Defects Found & Fixed

1. **`sessionReducer.ts` post-turn `approval.required`:** Added `approval.required` to `POST_TURN_ACTION_EVENTS` so `Request Revert` on an already-completed turn transitions immediately to `Approve & Revert` in the UI.
2. **`process/policy.rs` Git argument hardening:** Blocked `-c`, `--exec-path`, `--ext-diff`, `--upload-pack`, and `--receive-pack` flags on allowlisted `git` inspection commands.
3. **`process/mod.rs` nested Job Object test:** Added `stage5_nested_process_tree_termination_on_cancel_and_timeout` verifying Windows Job Object terminates grandchild processes on cancel.
