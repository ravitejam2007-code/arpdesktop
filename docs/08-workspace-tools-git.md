# 08 — Workspace Tools, Git and Patch Safety

## 1. Workspace model

A workspace is a user-selected canonical local directory. Default operations are bound to this root. Opening a project must not grant access to parent directories or the whole home directory.

Record project ID, selected display path, canonical root, Git root if present and timestamps. Revalidate the root for each operation. Handle removable drives, renamed folders, symlinks and permission changes explicitly.

> **Slice 2 Implementation Status (2026-12-29):** `ProjectService` ([workspace/mod.rs](../apps/desktop/src-tauri/src/workspace/mod.rs)) is implemented and verified with `dunce` canonicalization (`1.0.5`), SQLite `projects` deduplication (`ON CONFLICT(canonical_path)`), `settings.active_project_id` restart persistence, readable-directory validation, moved/deleted workspace recovery (`accessibility_error`), Unicode/space handling, Windows slash/case/`..`/`\\?\` alias deduplication, and host-verified NTFS junction resolution.

## 2. Initial tool registry (`9` tools)

Every tool registered in Rust must define: unique `id`, `description`, typed `input_schema`, typed `output_schema`, `allowed_modes`, required permissions, `approval_policy`, `timeout_ms`, `output_limit_bytes`, and typed error behavior. Internal privileged operations (like `apply_patch`) must never execute directly from model text without passing schema validation, policy, and user approval.

| Tool | Mode | Default approval | Purpose |
|---|---|---|---|
| `list_files` | Plan + Build | Automatic within scope | Enumerate eligible project files under ignore/secret exclusions. |
| `read_file` | Plan + Build | Automatic within scope | Read bounded text files (detect/reject binary or invalid UTF-8). |
| `search_workspace` | Plan + Build | Automatic within scope | Search eligible text files with bounded match/byte limits. |
| `git_status` | Plan + Build | Read-only | Repository detection, branch/detached HEAD, staged/unstaged/untracked state. |
| `git_diff` | Plan + Build | Read-only | Bounded staged/unstaged workspace diff inspection. |
| `propose_patch` | Build | Proposal only (no write) | Validate target paths, capture preimage hashes, create reviewable patch artifact. |
| `apply_patch` | Build | Explicit approval (hash-bound) | Apply approved, non-stale patch to workspace files. |
| `revert_patch` | Build | Explicit approval (hash-bound) | Safely revert app-tracked `Applied` patch only if post-apply hashes still match. |
| `run_command` | Build | Explicit approval (hash-bound) | Run exact `executable` + structured `args` inside workspace under timeout/output caps. |

Exclude `delete_directory`, `git_reset`, `git_clean`, `git_stash`, `git_commit`, `git_push`, destructive checkout, arbitrary network, registry editing and global config changes from MVP.

### Initial Context Limits & Secret Exclusions (`ContextEngine`)
- Default limits (refined in Stage 5 benchmarks): `max_file_read_bytes = 256 KiB`, `max_context_total_bytes = 512 KiB`, `max_context_files = 20`, `max_search_matches = 200`, `max_tool_output_bytes = 64 KiB`.
- Default excluded paths/patterns: `.git/`, `node_modules/`, `target/`, `dist/`, `build/`, `.env`, `.env.*` (except explicit `.env.example`), `*.pem`, `*.key`, `*.p12`, `*.pfx`, `id_rsa*`, `id_ed25519*`, `.npmrc`, `.pypirc`, cloud credential configs, and binary/non-UTF-8 files.

### Hash-Bound Approval Calculation (`ApprovalManager`)
- Every pending approval (`ApplyPatch`, `RevertPatch`, `RunCommand`) computes `action_hash = SHA-256(canonical_json(action_kind, target_id, exact_payload))` (`patch_id` + ordered file hashes for patches; exact `executable`, `args`, `cwd`, `timeout_ms` for commands).
- `approval_resolve` and `patch_apply`/`patch_revert`/`run_command` verify both `approval_id` status (`Pending`) and `action_hash` equality inside a SQLite transaction before execution.

## 3. File access controls

- Canonicalise requested path and ensure it remains under approved root.
- Reject symlink targets that resolve outside the root; consider denying symlink traversal entirely in v1.
- Reject model-supplied absolute paths unless they resolve to a separately approved root.
- Normalise separators and validate traversal after canonicalisation.
- Respect `.gitignore` and add app-level exclusions.
- Exclude `.git`, build outputs, dependency trees and binary files from default context.
- Exclude likely secret files (`.env`, private keys, credentials/cloud config) by default.
- Enforce maximum file size, total context bytes, file count, search result count and tool output.
- Detect binary/invalid UTF-8 content and explain why it was skipped.
- Acknowledge TOCTOU limitations: canonicalization alone does not eliminate all filesystem race/containment risks; mitigate symlink/junction races between validation and file open using safe platform file-handle checks where possible.

## 4. `@` context picker

- Search names and paths only inside current workspace.
- Distinguish files and folders.
- Display excluded/unsupported reason.
- Allow multiple selections as stable project ID + relative path + version/hash references.
- Remove or warn on a missing/changed file.
- Show file-too-large/excluded state.
- Do not send entire file contents to frontend unless display requires it.

Resolve references and read content in Rust immediately before request construction, then recheck path/size rules.

## 5. Patch lifecycle

1. Model returns structured patch intent.
2. Rust validates schema and relative target paths.
3. Backend records current file state/hash.
4. Store patch as Proposed; no write yet.
5. UI shows file list and line-level diff.
6. User approves/rejects. Approval is bound to patch ID and exact hash.
7. Before apply, reread files and compare preimage hashes.
8. If any target changed, mark Stale and require new proposal/review.
9. Apply per file atomically where possible; accurately report partial failure.
10. Record before/after hashes, files, time, approval and result.

Prefer explicit contextual/structured patch formats; support new files, approved modifications, and file deletions only with explicit review and authorization. Do not use broad unvalidated string replacement or destructive Git commands to revert patches. Never write binary files or paths outside scope.

## 6. Git behaviour (read-only in MVP)

- Detect worktree, current branch/detached HEAD, staged/unstaged/untracked state.
- Read bounded diff summary/content (`git_status`, `git_diff`), refreshing automatically after patch application or reversion.
- Distinguish agent-managed patch changes from changes already present before the session.
- If Git is missing, show `Git unavailable`; if folder is not a repo, show `Not a Git repository`.
- Never automatically run `git reset --hard`, `git clean`, `git stash`, `git commit`, `git push`, force pushes, or destructive checkouts.

> **Slice 2 Implementation Status (2026-12-29):** Read-only `GitService` ([git/mod.rs](../apps/desktop/src-tauri/src/git/mod.rs)) is implemented and verified with `env_clear()`, `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `--no-optional-locks -c core.fsmonitor=false -c diff.external= -c gc.auto=0`, 5s timeout, `CREATE_NO_WINDOW`, `--porcelain=v1 -z` parsing, detached HEAD inspection, non-Git handling, and missing-Git fallback. Read-only `git_diff` inspection arrives in Slices 6–7 (`CTX-005` / `BUILD-009`).

## 7. Process runner

- Use explicit `executable` + structured `args` list; no model text interpolated into an implicit shell.
- Validate working directory is strictly inside the approved workspace root.
- Require explicit user approval showing exact `executable`, `args`, `cwd`, timeout, and likely effects (bound to `action_hash`).
- Use minimal filtered environment and never pass provider keys.
- Enforce timeout, cancellation, Windows/OS child-process-tree termination, and bounded streaming stdout/stderr caps.
- Record exit code, duration and output truncation.
- Redact secrets in logs and before UI display where detected.
- Treat project scripts as untrusted code; explicitly acknowledge that approved processes run with normal OS user permissions and do **not** represent a complete OS-level security sandbox.

## 8. Security tests

Traversal, encoded traversal, mixed separators, absolute/drive paths, outside symlinks, Windows junctions, path changes after approval, file edits between preview/apply, large/binary/invalid UTF-8 files, `.env`/private-key exclusion, shell metacharacters, argument injection, malicious executables, output flood, process cancellation, detached HEAD and missing Git.
