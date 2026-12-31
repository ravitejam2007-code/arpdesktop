# ARPCODE Desktop — User Guide (`v0.1.0`)

## 1. Opening a Project Workspace

Launch ARPCODE from the Start Menu and select a local project folder. ARPCODE binds all file reads, `@` context attachments, patches, and verification commands strictly to the active workspace root.

## 2. BYOK Provider Setup & Privacy Disclosure

1. Click **Providers** (top-right) to open **AI Provider & BYOK Settings**.
2. Enter your API key for **Anthropic**, **OpenRouter**, **OpenAI**, or **Google Gemini**. Keys are stored natively in **Windows Credential Manager** and cleared from the UI immediately on submit.
3. **Privacy & Billing Disclosure:** Prompts and explicitly attached `@` context or tool outputs are sent directly over HTTPS from your machine to your selected provider. You are responsible for provider usage charges and rate limits. Launching ARPCODE or switching providers never sends prompts or project files automatically.

## 3. Plan vs. Build Modes

- **Plan Mode (`/plan`):** Strictly read-only (`list_files`, `read_file`, `search_workspace`, `git_status`, `git_diff`). Mutations and `run_command` are blocked by the Rust backend.
- **Build Mode (`/build`):** Allows structured patch proposals (`propose_patch`) and verification command proposals (`run_command`). Every patch apply, patch revert, and command execution requires explicit user approval.

## 4. Command Palette & Slash Commands

- Press **`Ctrl+K`** to open the Command Palette (`/` commands and `@` workspace context search).
- Supported slash commands: `/plan`, `/build`, `/model`, `/diff` (read-only Git diff), `/compact` (non-destructive conversation summary).

## 5. Patch Approvals & Command Execution

- **Patches:** Inspect line-level `+`/`-` diffs, then choose **Approve & Apply** or **Reject**. Stale patches (whose target files changed on disk) are rejected automatically. Applied patches can be reverted via **Patches** -> **Request Revert** -> **Approve & Revert**.
- **Commands:** Review the resolved executable path, exact arguments, working directory, and timeout (`<= 120s`), then choose **Approve & Run** or **Reject**. Running commands execute shell-free inside a Windows Job Object (`Stop command` terminates the entire process tree; combined stdout/stderr is capped at `64 KiB`). *Note: Approved build/test tools execute with your OS user permissions.*

## 6. Known Limitations (`v0.1.0` Internal RC)

- Live cloud provider APIs (`PROV-005`/`PROV-007`) require user-supplied BYOK keys and were verified via mock-HTTP contracts rather than live paid cloud endpoints.
- Installer binaries are unsigned (`SmartScreen` prompt expected until Authenticode signing is configured).
- Windows-first v1; macOS/Linux packaging is deferred.
