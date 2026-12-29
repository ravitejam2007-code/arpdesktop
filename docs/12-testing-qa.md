# 12 — Testing and Quality Assurance

## 1. Objectives

Prove the product is usable, correct, recoverable, secure and visually consistent with the supplied references. Because model output is nondeterministic, test application behaviour with fake providers and fixtures; use real-provider smoke tests separately.

## 2. Test pyramid and Stage 2 Testing Architecture

Mapped across [REQUIREMENT_TRACEABILITY_MATRIX.md](audits/REQUIREMENT_TRACEABILITY_MATRIX.md):

| Level | Tooling / Runner | Focus | Examples |
|---|---|---|---|
| Frontend Unit & Component | Vitest + React Testing Library (`npm test`) | UI components, reducer, keyboard/IME, safe Markdown | Composer, selectors, palette, tool/command cards, diff viewer, duplicate/gap reducer, XSS sanitization. |
| Backend Unit | Rust `cargo test` | Pure logic/state without WebView | State machine transitions, Plan/Build policy, SHA-256 `action_hash`, path/junction validation, log redaction. |
| Contract | `cargo test` + Vitest fixtures | Rust/TypeScript wire parity | Golden JSON serialization for all `29` commands, `22` events, `18` error codes, and `ApprovalPayload` variants. |
| Integration | `cargo test` + SQLite + `FakeProvider` | Module interaction | `0001_initial.sql` migrations, orphan recovery, SSE fixtures, temporary Git/workspace fixtures, `ProcessManager` tree kill. |
| Security | Adversarial Rust & Frontend suites | Boundary attacks | Traversal, Windows junctions, forged IPC, Plan mutation, tampered `action_hash`, shell/arg injection, canary key scans. |
| E2E | Tauri + `FakeProvider` + fixture repo | Full `19` user journeys | Open repo -> `FakeProvider` -> stream -> `@` -> Plan reject -> Build propose/reject/apply/stale/revert -> `run_command` -> cancel -> `/compact` -> restart -> Git diff. |
| Visual / Compatibility | Screenshot & OS resize checks | Windows 10/11 + reference PNG parity | Compare built UI against `docs/references/01..03*.png`, resize (`1280`–`< 640px`), high DPI, NSIS/MSI install/upgrade/uninstall. |
| Usability / Accessibility | Keyboard & ARIA audit | Human task quality | Keyboard-only traversal, focus trap/restore, contrast, screen reader announcements, reduced motion. |

## 3. Test fixtures

Create a disposable workspace:

```text
fixture-project/
├─ README.md
├─ package.json
├─ src/
│  ├─ index.ts
│  ├─ math.ts
│  └─ styles.css
├─ tests/
│  └─ math.test.ts
├─ .gitignore
└─ .env.example       # Fake values only
```

Also include non-Git, clean Git, modified/staged/untracked, detached HEAD, ignored directories, large/binary files, symlink/traversal cases and fake provider responses.

## 4. Functional scenarios

### Home/project
- Launch with no project.
- Open repository and non-Git folder.
- Path with spaces, Unicode and long Windows path.
- Switch project while sessions exist.
- Project disappears/becomes inaccessible.

### Provider/model
- Configure every supported provider.
- Missing, invalid, revoked and replaced key.
- Empty/unavailable model list.
- Model lacks tool calling.
- Rate limit, timeout and offline.
- Switch provider with unsent draft.

### Session/streaming
- Multiline prompt, incremental stream and final response.
- Auto-scroll follows latest response; manual upward scroll pauses auto-scroll and shows `Return to latest`.
- Safe Markdown and syntax-highlighted code rendering without HTML execution or private chain-of-thought claims.
- Cancel before first token, during response and during tool/command.
- Duplicate/out-of-order/cross-session events and sequence-gap snapshot recovery.
- App restart during stream (orphaned turn recovers to `Interrupted`).
- Reopen, rename and delete prior session (app SQLite records removed; project files untouched).
- Provider failure after partial text.

### Palette/context
- `/`, `@`, `Ctrl+K`, Escape, Up/Down, Enter and Tab.
- WebView2 shortcut interception (`Ctrl+K`, `Ctrl+B`, `Ctrl+M`, `Ctrl+D`, `Ctrl+L`) without breaking text editing or IME.
- All five P0 commands (`/plan`, `/build`, `/model`, `/diff`, `/compact`) executed end-to-end.
- `/compact` persists summary in `session_summaries`, preserves original `messages`, and handles compaction errors gracefully.
- No command matches.
- Long paths/names.
- Excluded files and reason.
- File changes between selection and send.
- Context size/count limit reached.

### Build/patch/process
- Apply, reject and revert tracked proposal (`patch_revert`).
- Target changes after proposal => `Stale`; target changes after apply => `patch_revert` rejected (`Stale`).
- Patch path outside workspace or malformed diff; deletion proposal requires explicit review.
- Partial apply/read-only target.
- Process (`run_command`) asks explicit approval with `executable`, `args`, `cwd` and `action_hash`; timeout/cancel/output flood/Windows child-tree kill.
- Git unavailable or state changes after patch (`git_status` / `git_diff` refresh).

## 5. Security QA

Test traversal/encoded traversal/mixed separators; symlink/Windows junction escape; forged IPC; Plan mode mutation and mode-switch races; approval reuse after argument changes (`action_hash` mismatch); shell/argument injection; environment leakage; canary key in error/log/DB/export/UI state; prompt-injection repository/tool output; unsafe Markdown HTML/`javascript:` link output; huge output; cancellation race; and concurrent file edit before patch apply or revert.

## 6. Visual/responsive QA

Compare the built Home, Conversation and Command Palette screens against the calibrated references stored in `docs/references/`:
- [01-home-screen.png](references/01-home-screen.png) (`967 × 763`)
- [02-conversation-screen.png](references/02-conversation-screen.png) (`969 × 763`)
- [03-command-palette.png](references/03-command-palette.png) (`963 × 745`)

Suggested test widths: 1280, 1100, 967, 800, 720 and 640 logical px, plus smallest supported size. Suggested heights: 900, 763, 650 and compact height. Test actual DPI/scaling options.

Manual actions:
- Resize with composer focused.
- Resize during streaming.
- Resize with palette open.
- Resize with expanded diff.
- Paste long prompt and use long paths/model/session names.
- Verify keyboard focus and no horizontal overflow.
- Verify Send/Stop remains visible.

## 7. Accessibility QA

Semantic headings/landmarks; accessible names; modal focus trap/restore; keyboard reachability; visible focus; contrast; scalable text; reduced motion; screen reader announcement for mode, approval, tool completion and errors.

## 8. Performance QA

Measure on a named reference machine:
- cold launch;
- project open/Git status;
- local IPC latency;
- stream event-to-paint;
- long-session rendering;
- bounded diff display;
- workspace search;
- process cancellation;
- idle CPU/memory.

Set target numbers after baseline. Separate provider network latency from application overhead.

## 9. CI quality gates

1. Rust/frontend formatting.
2. Rust lint/static analysis.
3. TypeScript type-check and frontend lint.
4. Unit tests.
5. IPC contract tests.
6. Integration tests using mock provider and fixture repositories.
7. Frontend production build.
8. Tauri compile/package smoke build.
9. Dependency/security checks.
10. Release artifact only from protected workflow.

CI must not require live API keys. Live smoke tests are manual or use protected secrets separately.

## 10. Defect severity

| Severity | Definition | Release policy |
|---|---|---|
| Critical | Data loss, code execution, key leak, workspace escape, app cannot launch. | Block release. |
| High | Core workflow failure, patch corruption, Plan mutation, security bypass. | Block release. |
| Medium | Important degraded interaction with workaround. | Fix unless explicitly accepted. |
| Low | Minor polish issue. | Track. |

## 11. V1 test evidence

All P0 pass; no critical/high security defects; provider fake contract suite passes; Plan/Build tests pass; persistence recovery passes; visual/resize evidence captured; keyboard/accessibility smoke test complete; installer smoke test complete on every claimed OS.

> **Slice 2 Test & Verification Evidence (2026-12-29):**
> - **Frontend (`apps/desktop`):** `prettier --check`, `eslint`, `tsc --noEmit`, `vitest run` (`11/11` tests across `contracts.test.ts`, `App.test.tsx`, `HomeScreen.test.tsx` including stale async race & picker cancel coverage), and `vite build` passed.
> - **Backend (`apps/desktop/src-tauri`):** `cargo fmt --all -- --check`, `cargo clippy --offline --all-targets -- -D warnings`, and `cargo test --offline` (`17 passed, 0 failed, 1 ignored` inside sandboxed Windows shell; host NTFS junction test `resolves_windows_junction_to_canonical_root_without_duplicate` verified `1 passed` via `-- --ignored`), plus standalone `npx tauri build --debug --no-bundle -- --offline`.
> - **Live Desktop & Visual Check:** Verified `npm run tauri dev` and standalone `arpcode-desktop.exe` launch/clean exit, `Build`/`Plan` toggle, native Windows `#32770` folder picker Cancel preservation and directory selection, clean Git (`main • clean`) and dirty Git (`2 modified`) status refresh, non-Git fallback (`Not a Git repository`), recent workspace switching, SQLite restart persistence, workspace closure, zero horizontal composer overflow across `1320`, `1100`, `900`, `720`, and `540px` widths, and visual inspection of [SLICE_2_HOME_SCREEN.png](audits/SLICE_2_HOME_SCREEN.png) against [01-home-screen.png](references/01-home-screen.png).
>
> **Slice 3 BYOK & Provider Verification Evidence (2026-12-29):**
> - **Frontend (`apps/desktop`):** `prettier --check`, `eslint .`, `tsc --noEmit`, `vitest run` (`15/15` tests across `contracts.test.ts`, `App.test.tsx`, `HomeScreen.test.tsx`, and `ProviderSettingsDialog.test.tsx` covering masked key input, reveal/hide toggle, input clearing after submit, empty `localStorage`/`sessionStorage`, focus trap/restore, confirmed key deletion, and stale async race protection for both workspaces and model lists), `vite build`, and `npm audit --omit=dev` (`0` vulnerabilities) passed.
> - **Backend (`apps/desktop/src-tauri`):** `cargo fmt --all -- --check`, `cargo clippy --offline --all-targets -- -D warnings`, `cargo test --offline` (`31 passed, 0 failed, 2 ignored` sandboxed), and host `cargo test --offline -- --ignored` (`2 passed, 0 failed` verifying real Windows Credential Manager `CredWriteW`/`CredReadW`/`CredDeleteW` roundtrip + NTFS junction resolution; `33/33` total Rust unit/contract/migration/mock-HTTP tests passing). Deterministic mock-HTTP TCP server tests (`test_http`) verified `AnthropicProvider`, `OpenRouterProvider`, `OpenAIProvider`, and `GeminiProvider` (auth, credits, rate limits, 5xx, timeouts, cancellation, fragmented UTF-8/SSE, partial JSON tool calls, safety blocks, no-redirect credential protection, and SQLite v1->v2 migration).
> - **Live Desktop & OS Vault Check:** Standalone `arpcode-desktop.exe` verified `FakeProvider (Offline Test)` status & offline model refresh, masked `OpenAI` key entry (`IsPassword=True`/Show/Hide/cleared after submit), real Windows Credential Manager persistence (`cmdkey /list` verified creation & UI `Confirm remove` deletion), SQLite DB + WAL zero-secret scan, searchable `ModelSelector` + `gpt-4o` restart persistence, mixed status badges in `ProviderSelector`, and responsive `740x760`/`560x740` dialog widths ([SLICE_3_PROVIDER_SETTINGS.png](audits/SLICE_3_PROVIDER_SETTINGS.png), [SLICE_3_MODEL_SELECTOR.png](audits/SLICE_3_MODEL_SELECTOR.png), [SLICE_3_PROVIDER_STATUS.png](audits/SLICE_3_PROVIDER_STATUS.png)). Live external cloud API smoke tests remain separate opt-in verification pending user-supplied credentials & explicit authorization.
