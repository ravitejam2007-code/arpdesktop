# 07 — AI Provider Integration and Agent Runtime

## 1. Provider scope

ARPCODE supports Bring Your Own Key (BYOK) access to **Anthropic**, **OpenRouter**, **OpenAI**, and **Google Gemini**, plus **`FakeProvider`** for deterministic development and testing. Build a provider-neutral internal interface (`ChatProvider`); provider-specific request and stream formats belong inside adapters:
- `FakeProvider` (test/dev deterministic provider)
- `AnthropicProvider` (first real provider)
- `OpenRouterProvider`
- `OpenAIProvider`
- `GeminiProvider`

The model name in the screenshot (`Claude 3.7 Sonnet`) is illustrative. Do not hard-code it as the only model or assume it remains available. Use official vendor API documentation for endpoints, parameters, model IDs, context limits, and tool-calling capabilities.

## 2. Provider adapter contract

Each adapter must support, where available:
- Provider identity (`ProviderId`) and display name.
- Credential test/validation.
- Hybrid model catalogue: curated local metadata (verified IDs, context windows, tool-calling & streaming flags) combined with cached live discovery (`model_cache`) and graceful offline fallback.
- Request construction and response parsing using native tool-call protocols mapped to normalized internal types.
- Streaming text deltas, tool-call deltas, structured tool results, and usage metadata/request ID.
- Explicit cancellation (`CancellationToken`) and request timeouts.
- Typed provider error classification (invalid key/auth, insufficient credits, rate limit, network failure, provider outage, invalid model, unsupported tool call, context length, timeout, interrupted/malformed stream).

Conceptual Rust contract (not final code):

```rust
trait ChatProvider {
    fn provider_id(&self) -> ProviderId;
    async fn list_models(&self, secret: &SecretHandle) -> Result<Vec<ModelInfo>>;
    async fn test_connection(&self, secret: &SecretHandle) -> Result<ConnectionStatus>;
    async fn stream(
        &self,
        request: ProviderRequest,
        secret: &SecretHandle,
        cancel: CancellationToken,
    ) -> Result<ProviderEventStream>;
}
```

Use native tool-call protocols inside adapters, then map them to a common internal representation. Do not flatten away provider-specific capability differences.

## 3. Confirmed implementation order (`ADR-003`)

1. **`FakeProvider`** first for deterministic offline tests and UI development.
2. **`AnthropicProvider`** first real provider end-to-end (streaming, native tools, usage, error mapping).
3. **`OpenRouterProvider`**, **`OpenAIProvider`**, and **`GeminiProvider`** integrated through the shared `ChatProvider` interface.
4. Run the shared adapter contract suite against every supported provider (never calling paid APIs in automated CI without explicit authorization).

### Slice 3 Concrete Provider Adapter Architecture & API Selections (2026-12-29)
- **HTTP Transport (`providers/transport.rs`):** Shared `reqwest` `0.13.5` HTTPS client configured with Windows Schannel `native-tls`, `redirect::Policy::none()` (prevents forwarding `Authorization`, `x-api-key`, or `x-goog-api-key` headers across redirects), explicit connect (`10_000 ms`) and request (`120_000 ms`) timeouts, bounded validation/discovery read caps, `CancellationToken` race termination, and HTTP status error normalization (`401`/`403`, `402`, `429`, `404`/`400`, `5xx`).
- **UTF-8 Streaming & SSE Framing (`providers/sse.rs`):** Incremental buffer carrying split multi-byte UTF-8 sequences cleanly across network chunks (`<= 64 KiB` chunk guard, `1 MiB` frame guard) and extracting multi-event `data:` / `event:` SSE batches deterministically.
- **Provider Protocol Choices:**
  - `AnthropicProvider`: Messages API (`POST /v1/messages` with `anthropic-version: 2023-06-01`, `x-api-key`, native `tool_use` + `input_json_delta` accumulation) and `GET /v1/models?limit=1` credential test + `GET /v1/models` catalogue discovery (API does not expose context window/tool capability metadata dynamically, so capabilities merge from `providers/curated.rs`).
  - `OpenRouterProvider`: OpenAI-compatible Chat Completions (`POST /api/v1/chat/completions`, `Authorization: Bearer`), `GET /api/v1/key` for auth & remaining-credit checks (avoids false positives against public `/api/v1/models`), `GET /api/v1/models` parsing `supported_parameters` (`tools`) and `context_length`, mid-stream JSON error event handling inside `200 OK` SSE, and routing privacy disclosures.
  - `OpenAIProvider`: Chat Completions API (`POST /v1/chat/completions`, `Authorization: Bearer`) chosen for v1 due to deterministic streaming `tool_calls` accumulation parity and clean separation from OpenRouter compatibility (`providers/openai_compat.rs`); omits unsupported custom `temperature` and maps token limits to `max_completion_tokens` for `o1`/`o3`/`o4` reasoning models; credential validation + ID discovery via `GET /v1/models` merged with curated capability & deprecation metadata (`chatgpt-4o-latest`). (Migrate to OpenAI Responses API in a future release if Stateful/Built-in tool workflows require it.)
  - `GeminiProvider`: Gemini REST & SSE endpoints (`/v1beta/models/{model}:streamGenerateContent?alt=sse`, `/v1beta/models?pageSize=1` auth test, `/v1beta/models` discovery) passing the API key **strictly** in the `x-goog-api-key` header (never URL query `?key=` strings so keys cannot appear in URL logs); normalizes `functionCall` parts, `usageMetadata`, and `promptFeedback.blockReason` / `finishReason` (`SAFETY`, `RECITATION`, `MALFORMED_FUNCTION_CALL`, `PROHIBITED_CONTENT`) as structured errors without fabricating assistant output.
- **Offline/Deterministic Verification:** All 4 cloud adapters plus `FakeProvider` pass local mock-HTTP TCP server tests (`test_http`) covering auth, credits, rate limits, 5xx, timeouts, cancellation, fragmented UTF-8/SSE, partial JSON tool calls, and safety blocks. Live cloud endpoint smoke tests remain separate manual opt-in checks requiring user-supplied API keys and explicit authorization.

## 4. Credentials

- Store keys in OS credential store/keychain through Rust.
- Frontend sends a key once to a narrow save command. Rust stores it and returns only saved/masked status and a secret handle.
- Never return a saved raw key.
- Never store raw keys in SQLite, JSON config, environment files, crash dumps, logs or clipboard.
- Delete the keychain entry and metadata reference when the user removes credentials.
- Provider testing uses the stored key internally.
- Do not silently fail over to a different provider; prompt data, privacy terms and costs may differ.

## 5. Request construction

Include model ID/capabilities, Plan/Build mode, operating policy, conversation history/summary, selected context, permitted tool schemas, output/iteration limits, timeout and cancellation token.

Do not include keys or unrelated app internals in the prompt. Never rely on the model to enforce permissions; Rust independently authorises every tool.

## 6. Agent loop

```text
receive user message
  ├─ validate project/session/mode/provider/model/context
  ├─ persist user message and turn
  ├─ build provider request with allowed tools
  └─ stream provider events
       ├─ text delta → persist + emit
       ├─ tool call → schema validation
       │    ├─ denied → return typed denial
       │    ├─ approval needed → emit and wait
       │    └─ approved → run bounded tool
       │                    ├─ persist result
       │                    ├─ emit progress/result
       │                    └─ continue provider loop
       ├─ usage update → persist/emit
       ├─ provider error → persist failure
       └─ final response → persist completed state
```

Set hard limits for iterations (`max_iterations = 12`), tool calls per turn (`max_tool_calls_per_turn = 25`), provider request timeout (`120_000 ms`), command timeout (`120_000 ms`), request/context byte budget, and tool output caps (`64 KiB` per tool result), calibrated further via Stage 5 benchmarks; never leave loops or buffers unbounded.

### Streaming Normalization & Usage Tracking
- Adapters map native vendor SSE/JSON frames (`content_block_delta` / `tool_use` in Anthropic; SSE `choices[].delta` in OpenRouter/OpenAI; `candidates[].content.parts` in Gemini) into normalized internal events: `TextDelta`, `ToolCallDelta`, `ToolCallComplete`, `Usage(UsageStats)`, `Finished(StopReason)`.
- Never emit raw provider wire frames or unvalidated JSON directly to React; never expose or fabricate private model chain-of-thought.
- `UsageStats` explicitly records `usage_is_estimated: bool` (`false` when reported by provider headers/body, `true` when computed locally) and persists into `turns` alongside emitting `usage.updated`.
- Every adapter receives the turn's `CancellationToken` and aborts underlying HTTPS requests immediately on `session_cancel_turn` or app shutdown.

## 7. Plan and Build rules

### Plan
- Strictly read-only on user projects: expose only `list_files`, `read_file`, `search_workspace`, `git_status`, and `git_diff`.
- Do not expose `propose_patch`, `apply_patch`, `revert_patch`, `run_command`, file writes/deletions, or Git mutation tools.
- Reject any mutating request in Rust backend and tool registry even if requested by a model or forged IPC.
- Switching to/from Plan updates backend session policy immediately so race conditions cannot bypass read-only enforcement.
- Return structured plan guidance: steps, affected files, assumptions, risks and verification.

### Build
- Expose read tools plus `propose_patch`, `apply_patch`, `revert_patch`, and `run_command`.
- Every patch application, patch reversion, and workspace command execution requires explicit user approval in v1 (`ADR-006`).
- Keep operations inside selected workspace root.
- Never auto-commit, auto-push, reset, clean, delete files unapproved, or edit global developer config.

## 8. Context budget and compaction (`/compact` — P0)

- Use selected model metadata for context budget when available (from hybrid catalogue).
- Label approximate local token counts as estimates.
- Reserve budget for system policy, tool schemas/results and assistant output.
- Apply file/byte/count limits before request construction.
- Implement `/compact` as a **P0** command storing summaries locally in SQLite (`session_summaries`) linked to covered sequence/turns while **preserving all original conversation messages** non-destructively.
- Let users inspect the summary and clearly disclose when compaction triggers a cloud AI provider call that may consume API credits; handle compaction failures gracefully without losing messages.
- Never silently truncate a file; report omitted content and reason.

## 9. Retry and failure strategy

- Retry only known transient and safe operations.
- Use capped provider-aware rate-limit/backoff handling.
- Never blindly replay an ambiguous side-effecting tool after a disconnect.
- Reconcile workspace state if a tool may have completed before the connection failed.
- Invalid tool arguments are rejected; never transform them into a shell command.
- Distinguish auth, quota, rate-limit, model-unavailable, network, provider-internal and malformed-response errors.

## 10. Provider contract tests

Test valid/empty/multi-chunk stream, tool call split across chunks, malformed/incomplete stream, cancellation, 401/403, 429, 5xx, timeout, disconnect, usage present/absent, unsupported tools and unexpected model ID.
