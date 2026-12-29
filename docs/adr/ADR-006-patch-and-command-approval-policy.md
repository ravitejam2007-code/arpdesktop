# ADR-006 — Patch Approval, Stale Detection and Command Execution Policy

- **Status:** Accepted
- **Date:** 2026-12-29
- **Decision owner:** ARPCODE Project Owner

## Context
Developers using ARPCODE may have dirty Git working trees or concurrent local edits. Allowing an AI agent to overwrite files silently, apply unvalidated text replacements, or run arbitrary shell commands risks data corruption (`R-006`) and unintended code execution (`R-004`).

## Decision
1. **Explicit approval in v1:** Every patch application (`apply_patch`), patch reversion (`revert_patch`), and command execution (`run_command`) requires explicit user approval in v1. No unrestricted auto-apply or autonomous command execution is permitted.
2. **Action-hash binding:** Approvals are bound in Rust to the exact patch ID/content hash or exact command (`executable`, `args`, `cwd`). Any modification invalidates the approval.
3. **Structured patch & stale-file protection:** Patches record preimage file hashes at proposal time (`propose_patch`), revalidate workspace containment and preimage hashes right before writing, reject stale patches if files changed concurrently, handle partial failures transparently without corrupting unrelated changes, and support safe tracked patch reversion (`revert_patch`) without destructive Git commands.
4. **Controlled shell-free process runner:** Commands run via explicit `executable` + structured `args` (no implicit shell interpolation), inside validated workspace working directories, with filtered minimal environment variables (never provider keys), timeouts, bounded stdout/stderr streaming, and cancellation/child-process cleanup.

## Alternatives considered
- **Auto-apply edits with Git revert fallback** — risks overwriting uncommitted developer work (`R-006`) and breaks on non-Git projects.
- **Unrestricted shell string execution (`cmd /C ...`)** — vulnerable to argument/command injection (`R-004`).

## Consequences

### Positive
- Eliminates silent overwrites and preserves dirty Git worktrees.
- Full audit trail of proposed, approved, rejected, applied, stale, and reverted patches.
- Clear user visibility into exact commands and file diffs before side effects occur.

### Trade-offs
- Adds an approval interaction step for patches and commands in Build mode.
- Approved OS processes still run with user OS privileges unless a true OS sandbox is later added (documentation and UI must never falsely claim OS-level process sandboxing).

### Security and privacy
- Mitigates command injection, stale-patch corruption, and approval-replay attacks.

### Migration and compatibility
- Configurable command allowlists or scoped auto-approval policies remain explicitly deferred until post-v1 threat review.

## Verification
- Security and integration tests for traversal/symlink escape, preimage hash mismatch (`Stale`), approval hash tampering, argument injection, output flood caps, timeouts, and cancellation.

## Revisit conditions
- Post-v1 security review evaluating opt-in allowlists for verified read-only test runners.
