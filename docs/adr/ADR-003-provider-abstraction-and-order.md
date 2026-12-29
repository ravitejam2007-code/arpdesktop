# ADR-003 — AI Provider Abstraction, Implementation Order and Model Catalogue

- **Status:** Accepted
- **Date:** 2026-12-29
- **Decision owner:** ARPCODE Project Owner

## Context
ARPCODE must support multiple BYOK providers (Anthropic, OpenRouter, OpenAI, and Google Gemini) that use distinct request schemas, SSE/streaming formats, tool-calling representations, and error payloads. Automated testing must also run deterministically without live API keys or paid network calls.

## Decision
Implement a provider-neutral Rust abstraction (`ChatProvider` trait and normalized domain events/errors) with native provider-specific adapters:
1. Build **`FakeProvider`** first for deterministic development, CI, and integration testing.
2. Implement **`AnthropicProvider`** as the first real end-to-end provider adapter.
3. Implement **`OpenRouterProvider`**, **`OpenAIProvider`**, and **`GeminiProvider`** subsequently against the same shared adapter contract suite.
4. Implement a **hybrid model catalogue** combining curated local metadata (verified IDs, tool-calling and streaming flags, verified context window limits) with live provider model discovery where supported, cached locally with graceful offline fallback and clear handling of deprecated/unavailable models.
5. Never silently fail over from one provider to another.

## Alternatives considered
- **Single third-party SDK flattening all providers into OpenAI format** — hides provider-specific capabilities, token/usage structures, and native tool-calling semantics.
- **Static model list only** — breaks as providers release or retire models (`R-007`).
- **Live discovery only** — leaves the model selector unusable offline or before entering a key, and discovery endpoints often omit capability metadata.

## Consequences

### Positive
- Deterministic offline testability via `FakeProvider`.
- Core agent loop and UI remain independent of vendor wire formats.
- Accurate capability gating (e.g., models lacking tool-calling support) and offline resilience.

### Trade-offs
- Requires maintaining four separate wire-format adapters and keeping curated capability metadata up to date against official vendor documentation.

### Security and privacy
- Prevents silent cross-provider failover so prompt data never leaves to an unintended vendor (`R-018`).
- All provider requests enforce HTTPS and strict credential redaction.

### Migration and compatibility
- New providers can be added behind the same Rust trait without altering frontend state reducers or database schemas.

## Verification
- Shared provider adapter contract test suite passes against `FakeProvider` and recorded fixture streams (valid chunks, split tool calls, malformed streams, 401/403, 429, 5xx, timeout, cancellation).
- Opt-in manual live smoke tests validate each real provider against official APIs.

## Revisit conditions
- Provider deprecations, API breaking changes, or addition of local/self-hosted model backends in a future release.
