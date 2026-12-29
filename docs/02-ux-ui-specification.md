# 02 — UX and UI Specification

## 1. Design direction

**Reference:** the three supplied ARPCODE screenshots. **Inspiration:** Samsung One UI 9.5 as named by the product owner, used as a design influence rather than a pixel-for-pixel Samsung copy.

Use the general principles of focus, natural interaction, comfortable readability and responsiveness. The supplied screenshots remain the authority for ARPCODE's specific desktop composition. Use ARPCODE branding and assets.

## 2. Visual principles

- Quiet neutral canvas; avoid heavy decoration, gradients, glow and excessive shadows.
- White/high-contrast focus surfaces for composer, tool activity, command palette and patch detail.
- Consistent rounded geometry for controls, cards and dialogs.
- Low-noise status: dot plus text for Ready/Working/Modified; never colour alone.
- Clear title/body/metadata hierarchy; monospace for paths, commands, model IDs and code.
- Group frequent actions and composer in the bottom interaction area.
- Collapse secondary metadata before making prompt entry unusably narrow.

Do not use Samsung logo, proprietary icons or Samsung branding. Establish ARPCODE's own identity.

## 3. Screen A — Home / project start

### Layout
1. Full-window neutral background.
2. ARPCODE wordmark centered horizontally with generous vertical space.
3. Primary composer centered beneath it with a constrained max width.
4. Composer content area plus toolbar containing:
   - `+` context/attachment button;
   - Build/Plan segmented selector;
   - provider selector;
   - model selector;
   - Enter/send action.
5. Metadata row below composer: project/folder, Git branch, clean/modified/unavailable state and full path where space permits.

### Behaviour
- Suggested placeholder: `Ask anything, / for commands, @ for context...`
- Enter sends; Shift+Enter inserts newline.
- `+` opens only approved context/attachment actions.
- Build/Plan selected state is programmatic and visible.
- Provider change refreshes available models.
- No project means show an explicit open-folder state; never fake a path or branch.
- No configured provider key means show a setup state and a clear route to settings.

## 4. Screen B — Active session

### Header
- Left: ARPCODE identity and session/task title.
- Right: Ready/Working/Needs approval/Error, token usage/limit when known, palette shortcut hint.
- Mark token count as approximate when computed locally rather than returned by provider.

### Conversation
- Constrained reading width; code and diff may use more available width.
- User prompt is visually distinct.
- Assistant response supports readable prose and code blocks.
- Tool activity cards show name, target summary, state, measured duration and concise result.
- Keep raw stdout collapsed/bounded with an explicit truncation marker.
- Patch card shows file name, change counts, status and diff affordance.
- Tool failures remain visible in conversation history.

### Persistent composer
- Anchored at bottom of session content.
- Displays removable `@` context chips.
- Supports prompt, attachments, mode, provider/model and Send/Stop.
- Grows to a max height, then scrolls internally.
- Must not cover the last message or steal focus on async updates.
- Resizing preserves draft, caret, selection and context chips.

### Metadata
- Show project/path and Git branch/state compactly.
- Derive modified status from Git/workspace, not merely from agent activity.
- Display elapsed time only when measured.
- Never invent exact provider token usage.

## 5. Screen C — Command palette

### Invocation
- `/` opens Slash Commands.
- `@` opens Project Context.
- `Ctrl+K` opens palette globally; `Escape` closes.
- Preserve unsent prompt text and selected context.

### Structure
1. Centered dialog over current surface.
2. Query row.
3. Tabs: `Slash Commands (/)` and `Project Context (@)`.
4. Filtered list with icon, title/path, one-line description and shortcut hint.
5. Highlighted selected row with visible focus.
6. Footer hints for navigation/execution plus current project/branch.

### V1 commands

| Command | Behaviour | Shortcut from reference |
|---|---|---|
| `/plan` | Switch to Plan; outline steps before editing. | Tab hint only if the exact interaction is confirmed. |
| `/build` | Switch to Build; tools remain approval-controlled. | Ctrl+B |
| `/model` | Switch provider or model. | Ctrl+M |
| `/diff` | Inspect current/agent workspace changes. | Ctrl+D |
| `/compact` | Summarise conversation while preserving original transcript. | Ctrl+L |

`Ctrl+K` opens the palette. Use `Cmd` equivalent on macOS. Check shortcut conflicts before release.

### Keyboard behaviour
- Up/Down changes selection.
- Enter executes command or opens selected context item.
- Tab completes/inserts only where clearly indicated.
- Escape closes and restores focus.
- Screen reader announces tab, result count, selected item and outcome.

## 6. Required states beyond screenshots

First launch/no project; project/no key; invalid key; provider offline/rate limit; empty session; streaming; tool running/completed/failed/cancelled; approval; stale patch; no Git; Git unavailable; detached HEAD; excluded/large/binary file; interrupted session; database migration failure; narrow window; high text scale; keyboard-only; reduced motion.

## 7. Design tokens (provisional)

Use semantic CSS variables. Sample exact colours/spacing from the uploaded screenshots during visual implementation; values below are roles, not final hex codes.

| Token | Role |
|---|---|
| `--app-bg` | Soft neutral canvas |
| `--surface-primary` | White/high-contrast composer and focus surfaces |
| `--surface-secondary` | Secondary panel and selected list row |
| `--text-primary` | Main text |
| `--text-secondary` | Metadata/helper text |
| `--border-subtle` | Quiet surface boundaries |
| `--accent` | ARPCODE action/selection accent |
| `--success`, `--warning`, `--danger` | Status semantics |
| `--radius-control`, `--radius-card`, `--radius-dialog` | Consistent geometry |
| `--space-*` | 4px-based spacing scale, tuned against screenshots |

Typography: system UI font stack; monospace for code/path/commands. Avoid proprietary font embedding without licensing review. Use weight/contrast for hierarchy, and support OS text scaling.

## 8. Responsive desktop behaviour

Suggested validation widths, to be adjusted by usability testing:

| Width | Behaviour |
|---:|---|
| >= 1100px | Full metadata and descriptions. |
| 800–1099px | Reduce padding; truncate long path metadata. |
| 640–799px | Compact controls; wrap secondary metadata; palette uses safe margins. |
| < 640px | Constrained mode; stack/hide non-essential metadata while preserving prompt and send/stop. |

A declared minimum supported window is acceptable after testing, but smaller resizing must degrade gracefully rather than crash.

## 9. Accessibility

- All actions keyboard-operable.
- Icon-only buttons have accessible names and tooltips.
- Colour is never the only status cue.
- Visible focus, semantic roles and dialog focus trap/restore.
- Contrast tested for body, muted text, statuses and diff colours.
- Respect reduced motion.
- Avoid collisions with OS/text-editing shortcuts.

## 10. Visual QA checklist

Compare all three implemented screens with the references. Check composer width/alignment/radius/control density, header height, activity/diff readability, long path/model/session title behaviour, resize while composer is focused, resize while streaming, and no horizontal overflow. Stabilise light theme before adding dark/system themes.
