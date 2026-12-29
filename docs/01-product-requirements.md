# 01 — Product Requirements Specification (SRS)

Requirement IDs should remain stable through implementation and testing. **P0** is release-blocking; **P1** is important; **P2** is a later candidate.

**Baseline & Stage 1 Reconciliation Note (2026-12-29):** The original planning baseline defined `33` functional requirements (`30 P0`, `3 P1`) and `12` non-functional requirements. During Stage 1 (`SPEC-001`), `FR-018` (`/compact`) was promoted to **P0**, and `FR-034`–`FR-036` were added to cover session deletion, approved bounded command execution, and tracked patch reversion cleanly (`36` functional requirements: `34 P0`, `2 P1`; `12` non-functional requirements). Full mapping is maintained in [REQUIREMENT_TRACEABILITY_MATRIX.md](audits/REQUIREMENT_TRACEABILITY_MATRIX.md).

## 1. Scope

The first release is a standalone Windows 10/11 desktop application (with macOS and Linux as future platforms) covering project selection, BYOK provider setup (`FakeProvider` for tests, `Anthropic` first real provider, plus OpenRouter, OpenAI, and Google Gemini), Plan/Build sessions, streamed conversation, scoped project context, command palette (`/plan`, `/build`, `/model`, `/diff`, `/compact`), visible tool activity, diff review/approval/reversion, bounded command execution, read-only Git status/diff, SQLite session persistence, and desktop packaging.

## 2. Functional requirements

| ID | Requirement | Priority | Acceptance evidence |
|---|---|---:|---|
| FR-001 | Launch to the supplied project-start screen layout. | P0 | UI test checks wordmark, composer, mode, provider/model, project and send states. |
| FR-002 | Open a local folder via native picker and show its path. | P0 | Fixture project opens and canonical root is recorded. |
| FR-003 | Detect Git repo/branch and clean/modified/unavailable state. | P0 | Tests cover clean, modified, non-Git, detached HEAD and missing Git. |
| FR-004 | Select Plan or Build before sending. | P0 | Mode is visible and persisted on session. |
| FR-005 | Plan mode is read-only; no patch application or arbitrary process execution. | P0 | Backend policy rejects mutation/process tools. |
| FR-006 | Build mode permits only tools authorised by backend policy. | P0 | Forged frontend IPC cannot bypass policy. |
| FR-007 | Configure Anthropic, OpenRouter, OpenAI and Google BYOK credentials. | P0 | Provider setup works; secrets absent from DB/logs/frontend state. |
| FR-008 | Select a model valid for the chosen provider. | P0 | Selector filters/validates provider-model compatibility. |
| FR-009 | Test provider connection without revealing credentials. | P0 | UI and log redaction tests. |
| FR-010 | Stream assistant output without freezing the UI. | P0 | Streaming integration test. |
| FR-011 | Show tool name, state, concise result and measured duration where available. | P0 | Tests cover queued/running/success/failure/cancel states. |
| FR-012 | Support multiline composer; Enter sends, Shift+Enter inserts newline. | P0 | Keyboard interaction tests. |
| FR-013 | Support `/` commands and `@` project-context selection. | P0 | Palette invocation/filter/select/Escape tests. |
| FR-014 | Provide `/plan`, `/build`, `/model`, `/diff` and `/compact`. | P0 | Each command has real handler and tests. |
| FR-015 | `/plan` and `/build` switch mode with clear status. | P0 | Mode transition and accessibility tests. |
| FR-016 | `/model` opens provider/model selection without losing draft/session. | P0 | Draft state-retention test. |
| FR-017 | `/diff` opens current workspace/agent diff. | P0 | Tests distinguish app patches from unrelated user changes. |
| FR-018 | `/compact` stores a summary without deleting the transcript and discloses when cloud provider calls are used. | P0 | Original messages remain retrievable; summary stored in `session_summaries`; failure handled cleanly. |
| FR-019 | `@` selects files/folders/references only from approved workspace. | P0 | Root-boundary and exclusion tests. |
| FR-020 | Enforce file size, file count, context byte and output limits. | P0 | At-limit and over-limit tests. |
| FR-021 | Read/list/search allowed workspace files. | P0 | Fixture tool tests. |
| FR-022 | Represent file edits as structured patches and show reviewable diffs (deletions require explicit review). | P0 | Patch lifecycle tests; preimage hash recorded at proposal. |
| FR-023 | Refuse stale patches rather than overwriting concurrent user edits. | P0 | File-hash mismatch test. |
| FR-024 | Show changed-file count and truthful Git status after patch apply/revert. | P0 | Integration test after apply/reject/revert. |
| FR-025 | Cancel active response and tool/process work. | P0 | Cancellation tests. |
| FR-026 | Persist conversations/session state across app restart. | P0 | Restart/reopen test. |
| FR-027 | Show Ready, Preparing, Streaming, Tool running, Needs approval, Applying patch, Completed, Interrupted and Error states accurately. | P0 | State-machine/UI tests matching backend status mapping. |
| FR-028 | Preserve draft/context chips through selector and palette overlays. | P0 | Interaction regression tests. |
| FR-029 | Provide provider/default model, appearance, approval and shortcut settings. | P1 | Settings persistence test (light mode prioritized for v1). |
| FR-030 | Export redacted diagnostics without prompt content/credentials by default. | P1 | Archive secret scan. |
| FR-031 | List, reopen and rename prior sessions. | P0 | Persistence test. |
| FR-032 | Support keyboard navigation and visible focus. | P0 | Keyboard-only/accessibility audit. |
| FR-033 | Resize without crash, overflow or composer disappearance. | P0 | Automated and manual resize matrix. |
| FR-034 | Delete prior sessions (app records only) without deleting user project files. | P0 | Persistence & filesystem-safety test. |
| FR-035 | Execute approved bounded commands using explicit executable + args (no implicit shell), streaming bounded output with timeout and cancellation. | P0 | Approval hash-binding, argv, timeout, output-cap and cancel tests. |
| FR-036 | Revert an app-tracked applied patch only after explicit approval and verification that target files match expected post-apply hashes. | P0 | Tracked patch revert and post-hash mismatch tests. |

## 3. Non-functional requirements

| ID | Attribute | Requirement |
|---|---|---|
| NFR-001 | Responsiveness | No disk/provider/Git/process work on frontend UI thread. Measure local IPC and event-to-render delay. |
| NFR-002 | Startup | Establish cold-start target on a named reference machine after baseline measurement. |
| NFR-003 | Reliability | Persist user messages, tool transitions, patch decisions and terminal turn state; recover interrupted sessions clearly. |
| NFR-004 | Security | Filesystem, process, keychain and provider networking remain in Rust, behind narrow typed IPC. |
| NFR-005 | Privacy | Keys in OS secure storage; telemetry off by default; logs omit prompts/source by default. |
| NFR-006 | Safety | Plan read-only; Build scoped/approval-controlled; no automatic Git commit/push/delete. |
| NFR-007 | Compatibility | Isolate OS-specific code; claim platform support only after verified build/test matrix. |
| NFR-008 | Accessibility | Keyboard operation, semantic labels, focus, scalable text, contrast and reduced motion. |
| NFR-009 | Maintainability | Domain logic is independent of React and Tauri commands; tests at domain/adapter/E2E layers. |
| NFR-010 | Observability | Structured redacted logs with correlation/session/tool IDs and error categories. |
| NFR-011 | Data integrity | Versioned migrations; stale patch detection; recorded application outcomes. |
| NFR-012 | Resource control | Explicit timeout, size, concurrency, output and cancellation bounds. |

## 4. User-facing states

The 9 UI presentation states derive deterministically from backend `SessionStatus`, active `TurnStatus`, and active `PatchStatus` (see [11-ipc-contracts.md](11-ipc-contracts.md) § 7):

| State | Backend Source (`SessionStatus` / `TurnStatus` / `PatchStatus`) | Meaning | Required UI |
|---|---|---|---|
| Ready | `SessionStatus::Ready` (no active turn) | No operation running. | Composer enabled; calm status. |
| Preparing | `Working` + `TurnStatus::{Created, Validating}` | Validating prompt/context. | Progress feedback; prevent duplicate submit. |
| Streaming | `Working` + `TurnStatus::Streaming` | Provider response arriving. | Incremental text and Stop action. |
| Tool running | `Working` + `TurnStatus::{ToolPending, ToolRunning}` | Tool or command executing. | Named activity row and bounded output state. |
| Needs approval | `NeedsApproval` + `TurnStatus::WaitingApproval` | User decision required. | Exact action/path/diff/argv/cwd and Approve/Reject. |
| Applying patch | `Working` + `PatchStatus::Approved` in progress | Approved patch being written/reverted. | Progress; prevent conflicting actions. |
| Completed | `Ready` + latest `TurnStatus::Completed` | Turn finished. | Final answer, tool summary, changed files and verification. |
| Interrupted | `Interrupted` + `TurnStatus::{Cancelled, Interrupted}` | Cancelled or app stopped. | Preserve partial transcript; safe retry/resume path. |
| Error | `Failed` + `TurnStatus::Failed` | Provider/tool/storage/application failure. | Safe message, retry guidance and diagnostic/correlation ID. |

## 5. MVP acceptance scenarios

### Open a project
Given ARPCODE can open a folder, when a user selects a repository, the UI displays path/branch/status, Rust records its canonical root, and workspace tools cannot access files outside it.

### Plan cannot mutate
Given Plan mode is active, when the model requests a write, patch apply or process run, Rust rejects it and no side effect occurs, even if the frontend is bypassed.

### Review a patch
Given Build mode has a patch proposal, the UI shows file paths, change counts and line diff. Approval/rejection is explicit. A changed target file makes the proposal stale and prevents overwrite.

### Protect provider keys
After a key is saved and the app restarts or exports diagnostics, the key remains usable through its secure-store reference but is absent from SQLite, logs, UI state and archives.

### Resize while streaming
When the window is resized while the composer is focused and output streams, the composer and response remain usable; no overflow/panic or negative layout dimension occurs.

## 6. Stage 1 resolved scope decisions

- **Desktop vs. TUI:** Desktop-only v1 (`Tauri 2 + React + TypeScript + Vite + Rust`); no legacy TUI/CLI imported or maintained (`ADR-001`).
- **Target operating systems:** Windows 10/11 is the initial v1 release blocker; macOS and Linux are future platforms claimed only after verification (`ADR-001`).
- **Patch and command approval policy:** Explicit user approval is required in v1 for every patch application, tracked patch reversion, and workspace command execution (`ADR-006`).
- **Context budget limits:** Start with conservative, bounded defaults in Stage 3/5 (e.g., max file read bytes, max search hits, max command output bytes, reserved model output headroom) and calibrate via Stage 5/8 benchmarks rather than copying unverified numbers.
- **Provider order and model listing:** Implement `FakeProvider` first for deterministic tests, then `AnthropicProvider` as the first real provider, followed by `OpenRouterProvider`, `OpenAIProvider`, and `GeminiProvider`. Model lists use a hybrid curated metadata + cached live API discovery catalogue (`ADR-003`).
- **`/compact` priority:** Confirmed **P0** (`FR-014`, `FR-018`, `ADR-007`).
- **Traceability:** Full requirement-to-test mapping is recorded in [REQUIREMENT_TRACEABILITY_MATRIX.md](audits/REQUIREMENT_TRACEABILITY_MATRIX.md).
