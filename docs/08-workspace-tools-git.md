# 08 — Workspace Tools, Git and Patch Safety

## 1. Workspace model

A workspace is a user-selected canonical local directory. Default operations are bound to this root. Opening a project must not grant access to parent directories or the whole home directory.

Record project ID, selected display path, canonical root, Git root if present and timestamps. Revalidate the root for each operation. Handle removable drives, renamed folders, symlinks and permission changes explicitly.

## 2. Initial tool registry

| Tool | Mode | Default approval | Purpose |
|---|---|---|---|
| `list_files` | Plan + Build | Automatic within scope | Enumerate eligible project files. |
| `read_file` | Plan + Build | Automatic within scope | Read bounded text files. |
| `search_workspace` | Plan + Build | Automatic within scope | Search eligible text files. |
| `get_git_status` | Both | Read-only | Branch and working-tree status. |
| `get_git_diff` | Both | Read-only | Bounded current diff. |
| `propose_patch` | Build | Proposal only | Create reviewable patch artifact. |
| `apply_patch` | Build | Ask | Apply approved, validated patch. |
| `run_command` | Build | Ask | Run exact executable/args under limits. |
| `revert_patch` | Build | Ask | Revert only app-tracked patch if state still matches expected post-apply version. |

Exclude `delete_directory`, `git_reset`, `git_clean`, `git_push`, `git_commit`, arbitrary network, registry editing and global config changes from MVP.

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
- Prevent symlink race between validation and open using safe platform APIs where possible.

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

Prefer explicit contextual patch formats. Do not use broad unvalidated string replacement. Never write binary files or paths outside scope.

## 6. Git behaviour (read-only in MVP)

- Detect worktree, current branch/detached HEAD, staged/unstaged/untracked state.
- Read bounded diff summary/content.
- Distinguish agent-managed patch changes from changes already present before the session.
- If Git is missing, show `Git unavailable`; if folder is not a repo, show `Not a Git repository`.
- Never stage, commit, reset, clean, rebase or push automatically.

## 7. Process runner

- Use executable + structured argument list; no model text interpolated into a shell.
- Resolve/validate executable policy.
- Require user approval showing command, args, working directory and likely effects.
- Use minimal environment and never pass provider keys.
- Enforce timeout, cancellation, process-tree termination and stdout/stderr caps.
- Record exit code, duration and output truncation.
- Redact secrets in logs and consider redaction before UI display.
- Treat project scripts as untrusted code even when invoking familiar package/build tools.

## 8. Security tests

Traversal, encoded traversal, mixed separators, absolute/drive paths, outside symlinks, Windows junctions, path changes after approval, file edits between preview/apply, large/binary/invalid UTF-8 files, `.env`/private-key exclusion, shell metacharacters, argument injection, malicious executables, output flood, process cancellation, detached HEAD and missing Git.
