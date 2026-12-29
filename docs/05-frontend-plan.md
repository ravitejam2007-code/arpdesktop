# 05 — Frontend Implementation Plan

## 1. Stack and boundaries

Approved stack (`ADR-001`): React + TypeScript (**strict mode**) + Vite (`npm`) inside Tauri 2. Use a compact component system, centralized light-mode CSS design tokens (`styles/tokens.css`), and typed reducer/state management first. Add a state library only if complexity warrants it.

Frontend is presentation/interaction only. It cannot access provider secrets, unrestricted file APIs, process execution or arbitrary network requests.

## 2. Suggested feature structure

```text
apps/desktop/src/
├─ app/                     # App.tsx, routes, providers
├─ features/
│  ├─ home/                 # HomeScreen, ProjectPicker, ProjectMetadata
│  ├─ conversation/         # ConversationScreen, Header, Messages, ToolCard, CommandOutput, ReturnToLatest
│  ├─ composer/             # PromptComposer, Toolbar, ContextChips, ModeSelector
│  ├─ command-palette/      # CommandPalette, SlashCommands, ProjectContext
│  ├─ providers/            # ProviderSelector, ModelSelector, ProviderSettings
│  ├─ workspace/            # WorkspaceContextList, GitStatusBadge
│  └─ patches/              # DiffViewer, PatchCard, PatchReview, RevertControl
├─ components/ui/           # Buttons, cards, dialogs, pills, status
├─ hooks/                   # Event subscription hooks, auto-scroll, keyboard shortcuts
├─ ipc/                     # Typed commands, events, runtime payload validators
├─ state/                   # App state, session reducer, selectors
├─ styles/                  # tokens.css, global.css, motion.css
├─ types/                   # Synchronized domain/IPC TypeScript types
└─ utils/
```

Create modules only when their responsibilities are implemented; avoid empty scaffolding layers.

## 3. Frontend milestones

### FE-0 — Foundation
- Create Tauri-hosted React app; verify dev and production builds.
- Add reset, semantic tokens, typography and surface primitives.
- Build Button, IconButton, SegmentedControl, Pill, Card, Dialog, Tooltip, Status, TextArea and CodeBlock.
- Add visible keyboard focus and reduced-motion support.
- Add visual test route for the three reference screens.

**Acceptance:** surface hierarchy matches reference; central tokens govern the UI; no ad hoc styling for core controls.

### FE-1 — Home screen
- Build wordmark and centered composer.
- Build Build/Plan selector.
- Build provider/model selectors with loading/empty/disabled/error states.
- Build project picker and metadata row.
- Render path, branch and status from backend truth.
- Preserve draft when palette/settings open.

**Acceptance:** user can select project/mode/provider/model and submit; UI state matches backend.

### FE-2 — Conversation screen
- Build compact header with task title, status, usage, `/compact` indicator and `Ctrl+K` hint.
- Render user/assistant messages with safe Markdown and syntax-highlighted code blocks (no HTML execution; no fake/private chain-of-thought).
- Render bounded/virtualized message history where conversation length warrants it.
- Implement auto-scroll while following latest output, pausing on upward user scroll and showing a `Return to latest` control.
- Render `Requested`/`Running`/`Succeeded`/`Failed`/`Cancelled`/`Denied` tool cards and bounded command output cards.
- Render patch cards, structured diff viewer, approval/rejection controls and tracked revert affordance.
- Add persistent bottom composer, context chips and Stop action.

**Acceptance:** fake provider stream with interleaved tool/command/patch events renders in correct order without freezing UI or losing scroll control.

### FE-3 — Composer and keyboard
- Enter sends; Shift+Enter adds newline.
- `/` opens commands; `@` opens project context.
- `+` opens approved context/attachment picker.
- Preserve selection/caret/draft when overlays open/close.
- Respect IME composition; never send while composition is active.
- Limit composer height and scroll internally.

**Acceptance:** keyboard-only use works; no draft loss during overlay/model switch/resize.

### FE-4 — Command palette
- Implement dialog, query field, tabs, filtered list and footer.
- Support Up/Down, Enter, Escape, global shortcut and Tab only where advertised.
- Use a typed command catalogue.
- Show disabled reasons when prerequisites are missing.

**Acceptance:** five v1 commands work; focus returns to previous control.

### FE-5 — Provider, context and diff UI
- Provider form with reveal/hide, test and clear saved-key actions.
- Never retain raw key in global state, browser storage or analytics.
- Context list shows path/type and exclusion reason.
- Diff view shows line numbers, additions/deletions, file tabs and loading/error states.

**Acceptance:** key can be saved/tested/cleared without appearing in UI state/logs; context list matches backend policy.

## 4. Frontend state domains

- **App:** project, current screen, preferences, overlays.
- **Composer:** draft, caret/selection, mode, provider/model, context chips.
- **Session:** messages, event sequence, status, active turn, approvals, tool activity, usage.
- **Provider:** configured status and available models; no raw credential.

Reconciled session reducer event types matching [11-ipc-contracts.md](11-ipc-contracts.md) § 4 (`22` backend events + local snapshot/hydration actions):
- Lifecycle & status: `session.status_changed`, `session.compacted`, `turn.started`, `turn.completed`, `turn.cancelled`, `turn.interrupted`, `turn.failed`
- Assistant output: `assistant.delta`, `assistant.completed`, `usage.updated`
- Tools & approvals: `tool.requested`, `tool.started`, `tool.progress`, `tool.completed`, `tool.failed`, `approval.required`, `approval.resolved`
- Patches: `patch.proposed`, `patch.applied`, `patch.rejected`, `patch.reverted`, `patch.stale`
- Snapshot hydration: `session_snapshot_loaded`

Event envelope identity (`event_id`, `session_id`, `turn_id`, `sequence`) is authoritative. The reducer must ignore duplicate `event_id`s, reject events for inactive/other sessions or terminal turns, and trigger `session_get` snapshot reconciliation on any sequence gap.

## 5. Tauri service adapter

- Wrap IPC `invoke` calls in typed functions; components do not use raw command names.
- Wrap event subscriptions in reusable hooks with cleanup.
- Validate event payloads at runtime where practical.
- Centralise error mapping and retry policy.
- Keep adapter thin; do not duplicate backend business rules.

## 6. Performance and rendering

- Use virtualized or bounded rendering when conversation history volume warrants it.
- Profile before memoising complex diff/Markdown rendering.
- Batch/throttle stream UI updates without dropping text, flickering or changing order.
- Bound large code/command/diff output with explicit truncation and expansion.
- Never render arbitrary provider HTML; configure safe Markdown sanitization and safe external-link handling.

## 7. Frontend testing

- Component: composer, selectors, palette, tool card, diff and status.
- Reducer: duplicate/out-of-order/missing events and cancellation.
- Keyboard: shortcuts, IME, focus restore, multiline input.
- Visual regression: reference dimensions and responsive widths.
- Tauri integration: command wrapper and event cleanup.
- Accessibility: roles, labels, focus and contrast.

## 8. Rules

- No raw secret in localStorage, sessionStorage, IndexedDB or React state.
- No direct filesystem/process/provider HTTP from WebView.
- Do not optimistically claim a security-sensitive operation succeeded.
- Derive state from backend events/snapshots, not model prose.
- Use stable IDs for messages, tools, patches and context refs.
- Treat model output and repository text as untrusted.
