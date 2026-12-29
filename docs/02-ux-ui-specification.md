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

## 3. Screen A — Home / project start (`SPEC-004`)

### Layout
1. Full-window neutral background (light mode prioritized for v1).
2. ARPCODE wordmark centered horizontally with generous vertical space and settings trigger access.
3. Primary composer centered beneath it with a constrained max width (`Ask anything, / for commands, @ for context...`).
4. Composer content area plus toolbar containing:
   - `+` context/attachment button;
   - Build/Plan segmented selector;
   - provider selector;
   - model selector;
   - Enter/send action.
5. Metadata row below composer: project/folder selector trigger, Git branch, clean/modified/non-Git/unavailable state and full path where space permits.

### Behaviour
- Enter sends; Shift+Enter inserts newline; respect IME composition.
- `+` opens only approved context/attachment actions.
- Build/Plan selected state is programmatic and visible.
- Provider change refreshes available models from the hybrid curated/cached catalogue.
- Opening a folder validates the canonical root and fetches Git info without automatically transmitting any project contents to an AI provider.
- No project means show an explicit open-folder state; prevent invalid submissions; never fake a path or branch.
- No configured provider or missing/invalid credential means show an explicit setup/error state and direct route to Provider Settings.
- Valid submission transitions cleanly to Screen B (Active session).

## 4. Screen B — Active session (`SPEC-005`)

### Header
- Left: ARPCODE identity, session/task title (with rename/delete affordance in session list/controls), and active project/mode badge.
- Right: Ready/Working/Needs approval/Interrupted/Error status pill, token usage/limit when known, `/compact` summary indicator when compacted, and `Ctrl+K` palette shortcut hint.
- Mark token count as approximate when computed locally rather than returned by provider.

### Conversation
- Constrained reading width; code and structured diff viewers may use wider container space.
- Bounded/virtualized message list support for long conversations without UI lag.
- User prompt is visually distinct.
- Assistant response renders safe Markdown and syntax-highlighted code blocks (never executing HTML or exposing/claiming private chain-of-thought).
- Tool activity cards show tool name, target summary, execution status (`Requested`/`Running`/`Succeeded`/`Failed`/`Cancelled`/`Denied`), measured duration and concise result.
- Command execution cards show exact `executable`, `args`, `cwd`, approval request/decision controls, bounded streaming stdout/stderr with explicit truncation markers, and exit code.
- Patch cards show affected file paths, additions/deletions counts, status (`Proposed`/`AwaitingApproval`/`Approved`/`Applied`/`Rejected`/`Reverted`/`Stale`/`Failed`), structured line-level diff viewer, Approve/Reject controls, and tracked Revert affordance when `Applied`.
- Tool failures and error cards remain visible in conversation history with safe diagnostic/correlation IDs.
- Auto-scroll follows new streaming output while the user is at the bottom; manual upward scroll pauses auto-scroll and shows a non-intrusive `Return to latest` control.

### Persistent composer
- Anchored at bottom of session content.
- Displays removable `@` context chips.
- Supports prompt, attachments, mode (`Build`/`Plan`), provider/model and `Send`/`Stop` (preventing duplicate submissions while active).
- Grows to a max height, then scrolls internally.
- Must not cover the last message or steal focus on async updates.
- Resizing preserves draft, caret, selection and context chips.

### Metadata
- Show project/path and Git branch/state compactly.
- Derive modified status from Git/workspace, not merely from agent activity.
- Display elapsed time only when measured.
- Never invent exact provider token usage.

## 5. Screen C — Command palette (`SPEC-006`)

### Invocation
- `/` opens Slash Commands.
- `@` opens Project Context.
- `Ctrl+K` opens palette globally; `Escape` closes and restores prior focus.
- Preserve unsent prompt text, caret position, and selected context.

### Structure
1. Centered dialog over current surface.
2. Query row.
3. Tabs: `Slash Commands (/)` and `Project Context (@)`.
4. Filtered list with monochromatic icon, title/relative path, one-line description and shortcut hint.
5. Highlighted selected row with visible focus.
6. Footer hints for navigation/execution plus current project/branch.

### V1 commands (all 5 P0 — no placeholder commands)

| Command | Behaviour | Shortcut from reference |
|---|---|---|
| `/plan` | Switch immediately to read-only Plan mode; outline steps before editing. | Tab hint only if confirmed without colliding with focus traversal. |
| `/build` | Switch immediately to Build mode; tools remain backend-scoped and approval-controlled. | `Ctrl+B` |
| `/model` | Open provider/model selection without losing draft/session. | `Ctrl+M` |
| `/diff` | Inspect current Git workspace and app-tracked patch diffs. | `Ctrl+D` |
| `/compact` | Summarise older conversation context while preserving original transcript (discloses cloud call if provider is used). | `Ctrl+L` |

`Ctrl+K` opens the palette (use `Cmd` equivalent when macOS support is added later). Because WebView2/Chromium reserves default shortcuts such as `Ctrl+L`, `Ctrl+D`, and `Ctrl+K`, explicitly verify shortcut interception and text-editing/IME safety on Windows before Stage 5 exit (`CTX-006`).

### Keyboard behaviour
- `Up`/`Down` changes selection.
- `Enter` executes command or inserts selected context reference.
- `Tab` completes/inserts only where explicitly bound and never breaks dialog keyboard focus navigation.
- `Escape` closes and restores focus to previous control.
- Screen reader announces tab, result count, selected item and outcome.

## 6. Required states beyond screenshots (`SPEC-007`)

Every screen and flow must explicitly design and handle:
- **Empty / initial:** first launch with no project; empty session list; empty search results in `/` or `@`.
- **Setup / auth:** project selected with no configured provider; invalid/revoked key; missing credential; offline/rate-limited/timed-out provider; unavailable model list; unsupported tool-calling model.
- **Active / loading:** preparing prompt; streaming text; tool running; awaiting approval (patch apply, tracked patch revert, bounded command execution); applying/reverting patch; compacting session.
- **Conflict / recovery:** stale patch (file changed concurrently); command timeout/cancellation; interrupted turn on restart; DB migration failure.
- **Git / filesystem:** no Git repository; Git binary unavailable; detached HEAD; excluded/secret/large/binary/invalid-UTF-8 file.
- **Layout / accessibility:** narrow window (`< 640px`), high DPI/text scale, keyboard-only navigation, reduced motion.

## 7. Design tokens (`SPEC-008` — provisional semantic schema)

> **Visual Reference Blocker (`R-017`):** The three original ARPCODE screenshots are not yet stored inside the repository (`docs/references/`). The centralized CSS token architecture below governs v1 light-mode styling based on One UI 9.5 principles; final hex/pixel calibration and screenshot diff verification (`SPEC-008`, `REL-003`) remain blocked until the screenshots are supplied. Do not claim pixel-perfect parity before that comparison.

Use centralized CSS variables in `styles/tokens.css` (zero scattered arbitrary colors across components):

| Token Group | Required CSS Tokens | Purpose |
|---|---|---|
| Backgrounds & surfaces | `--app-bg`, `--surface-primary`, `--surface-secondary`, `--surface-elevated` | Soft neutral canvas and crisp white focus/card surfaces |
| Text hierarchy | `--text-primary`, `--text-secondary`, `--text-muted`, `--text-inverse` | High-contrast body, metadata, and accent button text |
| Borders & focus | `--border-subtle`, `--border-strong`, `--focus-ring` | Quiet 1px boundaries and high-visibility keyboard focus indicator |
| Status & accents | `--accent`, `--accent-hover`, `--success`, `--warning`, `--danger` | ARPCODE action accent and dot+text status semantics |
| Diff semantics | `--diff-add-bg`, `--diff-add-text`, `--diff-del-bg`, `--diff-del-text` | Accessible additions/removals in structured diff viewer |
| Typography | `--font-sans`, `--font-mono`, `--text-xs`..`--text-xl`, `--font-weight-regular`..`--font-weight-semibold` | System UI stack + monospace for paths/code/commands |
| Spacing & geometry | `--space-1`..`--space-12`, `--radius-control`, `--radius-card`, `--radius-dialog`, `--composer-max-width` | 4px spacing scale and consistent rounded geometry |
| Elevation, motion & layers | `--shadow-subtle`, `--shadow-dialog`, `--duration-fast`, `--duration-base`, `--z-base`, `--z-overlay`, `--z-modal` | Minimal elevation, restrained transitions, predictable layering |
| Breakpoints | `--bp-compact` (`640px`), `--bp-medium` (`800px`), `--bp-wide` (`1100px`) | Responsive desktop thresholds |

Typography: system UI font stack; monospace for code/path/commands. Avoid proprietary font embedding without licensing review. Use weight/contrast for hierarchy, and support OS text scaling. Avoid heavy gradients, neon colors, decorative glassmorphism, marketing sections, or Samsung branding/logos.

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
