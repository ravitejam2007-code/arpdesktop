# ADR-005 — Plan and Build Mode Permission Enforcement

- **Status:** Accepted
- **Date:** 2026-12-29
- **Decision owner:** ARPCODE Project Owner

## Context
Plan and Build are primary controls on both the Home and Conversation screens and via `/plan` and `/build` slash commands. Treating Plan mode purely as a UI toggle or a model system-prompt instruction creates a severe privilege-bypass risk if a model hallucinates or a prompt-injected workspace file requests mutations.

## Decision
Enforce `AgentMode::{Plan, Build}` strictly in the Rust backend and tool registry:
- **Plan mode:** Strictly read-only with respect to user projects. Only bounded `list_files`, `read_file`, `search_workspace`, `git_status`, and `git_diff` are exposed and permitted. Any request to propose/apply/revert patches, write/delete files, execute commands, or modify Git state is rejected by Rust policy regardless of UI state or model output. (Application-owned session/message SQLite persistence remains permitted.)
- **Build mode:** Enables scoped patch proposal (`propose_patch`), patch application (`apply_patch`), patch reversion (`revert_patch`), and bounded command execution (`run_command`), all gated by backend validation and explicit user approval policies.
- **Immediate mode-switch consistency:** Switching modes via `/plan`, `/build`, or UI controls updates backend session policy immediately for subsequent operations and prevents in-flight mode-switch races from executing unauthorized tools.

## Alternatives considered
- **Prompt-only read-only enforcement** — trivially bypassed by prompt injection inside repository files or model non-compliance.
- **Frontend-only button disabling** — does not protect the IPC boundary (`R-002`).

## Consequences

### Positive
- Deterministic security guarantee that Plan mode cannot mutate user workspaces.
- Clear mental model for developers inspecting unfamiliar or sensitive repositories.

### Trade-offs
- Requires maintaining a synchronized mode state between frontend controls and backend session records, plus explicit IPC mode-switching semantics (`session_set_mode` to be finalized in Stage 1).

### Security and privacy
- Directly mitigates prompt-injection exfiltration/mutation threats and forged IPC invocations (`FR-005`, `FR-006`).

### Migration and compatibility
- Future fine-grained permission profiles can extend the central Rust policy engine without changing mode semantics.

## Verification
- Adversarial backend and IPC tests verify that invoking mutating tools or `apply_patch`/`run_command` while in Plan mode (or mid-switch race) returns `permission_denied` with zero side effects.

## Revisit conditions
- Introduction of additional execution modes or granular per-workspace capability profiles in post-v1 releases.
