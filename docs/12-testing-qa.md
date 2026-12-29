# 12 — Testing and Quality Assurance

## 1. Objectives

Prove the product is usable, correct, recoverable, secure and visually consistent with the supplied references. Because model output is nondeterministic, test application behaviour with fake providers and fixtures; use real-provider smoke tests separately.

## 2. Test pyramid

| Level | Focus | Examples |
|---|---|---|
| Unit | Pure logic/state | Mode policy, slash parser, event reducer, path validator, patch hash, redaction. |
| Component | UI behaviour | Composer, selector, palette, tool card, diff. |
| Contract | Rust/TypeScript agreement | IPC payloads, events, error mapping, provider adapter. |
| Integration | Module interaction | SQLite, mock provider, workspace fixtures, Git and process runner. |
| E2E | Full user journeys | Open project → provider → prompt → patch review. |
| Security | Adversarial behaviour | Traversal, symlink, injection, secret leak, forged IPC, stale patch. |
| Compatibility | OS/window | Install/run, DPI, resize, path formats and process cancellation. |
| Usability/accessibility | Human task quality | Keyboard-only, contrast, screen reader labels, focus. |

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
- Cancel before first token, during response and during tool.
- Duplicate/out-of-order events.
- App restart during stream.
- Reopen prior session.
- Provider failure after partial text.

### Palette/context
- `/`, `@`, `Ctrl+K`, Escape, Up/Down, Enter and Tab.
- No command matches.
- Long paths/names.
- Excluded files and reason.
- File changes between selection and send.
- Context size/count limit reached.

### Build/patch/process
- Apply/reject proposal.
- Target changes after proposal => stale.
- Patch path outside workspace or malformed diff.
- Partial apply/read-only target.
- Process asks approval; timeout/cancel/output flood.
- Git unavailable or state changes after patch.

## 5. Security QA

Test traversal/encoded traversal/mixed separators; symlink/junction escape; forged IPC; Plan mode mutation; approval reuse after argument changes; shell/argument injection; environment leakage; key in error/log/DB/export; prompt-injection repository content; unsafe HTML output; huge output; cancellation race; and concurrent file edit before patch apply.

## 6. Visual/responsive QA

Compare the Home, Session and Command Palette screens against references.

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
