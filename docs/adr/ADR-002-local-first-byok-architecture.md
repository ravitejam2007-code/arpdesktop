# ADR-002 — Local-First Architecture Without Hosted Backend

- **Status:** Accepted
- **Date:** 2026-12-29
- **Decision owner:** ARPCODE Project Owner

## Context
ARPCODE operates directly on local software repositories using user-supplied Bring Your Own Key (BYOK) provider credentials. Introducing an unnecessary hosted backend or local HTTP server would add operational complexity, latency, credential-handling exposure, and maintenance burden.

## Decision
ARPCODE v1 uses a strictly local-first architecture:
- No hosted ARPCODE server, user account system, cloud database, or remote proxy is used in v1.
- Do not introduce an Express server or localhost HTTP API between React and Rust; communicate exclusively over typed Tauri 2 IPC commands and events.
- The Rust backend communicates directly over HTTPS with the AI provider explicitly chosen by the user.

## Alternatives considered
- **Localhost HTTP/WebSocket daemon (e.g., Node/Express or Axum server)** — opens local port binding, auth-token, and CSRF/CORS surfaces unnecessary for a single-window desktop app.
- **Hosted ARPCODE proxy backend** — requires authentication, key custody or pass-through, and cloud infrastructure outside v1 non-goals.

## Consequences

### Positive
- Minimal attack surface (no open local network ports or server process management).
- Single native desktop executable lifecycle with clean shutdown cancellation.
- Full user ownership of local session history and workspace data.

### Trade-offs
- Cloud sync, multi-device history, and team collaboration are deferred out of v1.
- Local-first does not mean offline when querying cloud AI providers: user prompts and explicitly selected project context leave the machine to the chosen provider.

### Security and privacy
- Privacy disclosures must state clearly that prompts and selected context are transmitted to the user-selected AI provider, with zero hidden telemetry or automatic repository upload.

### Migration and compatibility
- Core domain services (`Project`, `Session`, `AgentRuntime`, `Provider`, `Storage`) stay isolated from Tauri transport so a separate daemon could be introduced in a future major release if needed.

## Verification
- Architecture review and Stage 3–5 checks confirm zero localhost HTTP listeners and direct Rust-to-provider HTTPS calls only upon user submission.

## Revisit conditions
- Approved future requirement for headless background execution, remote workspaces, or multi-device cloud synchronization.
