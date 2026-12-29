# 07 — AI Provider Integration and Agent Runtime

## 1. Provider scope

The supplied command palette names Anthropic, OpenRouter, OpenAI and Google. Treat these as the intended initial provider set. Build a provider-neutral internal interface; provider-specific request and stream formats belong inside adapters.

The model name in the screenshot is illustrative. Do not hard-code it as the only model or assume it remains available. Model IDs, context sizes, tool support and usage reporting can change.

## 2. Provider adapter contract

Each adapter should support, where available:
- Provider identity and display name.
- Credential test/validation.
- Provider model catalogue or a controlled configured list.
- Model capabilities: streaming, tool calling, context budget, multimodal support if relevant, usage reporting.
- Request construction and response parsing.
- Streaming text and structured tool-call parsing.
- Cancellation and timeout.
- Usage metadata/provider request ID.
- Typed provider error classification.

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

## 3. Implementation order

1. Build a fake provider for deterministic tests.
2. Select the first real provider based on the user's preference and existing ARPCODE code.
3. Implement that provider end-to-end, including tools and streaming.
4. Add remaining Anthropic, OpenAI, Google and OpenRouter adapters in agreed order.
5. Run shared adapter contract tests against all supported adapters.

Confirm the first provider during discovery. Keep the adapter interface stable.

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

Set hard limits for tool count, provider duration, process duration, request/response bytes and context size. Tune limits through tests; never leave them unbounded.

## 7. Plan and Build rules

### Plan
- Expose only list/read/search and read-only Git status/diff.
- Do not expose patch application, file writes, process execution, commit or push tools.
- Reject any mutating request in backend.
- Return a structured plan: steps, affected files, assumptions, risks and verification.

### Build
- Expose read tools and patch proposal; mutation remains permission-controlled.
- Default v1 asks for approval before applying each patch batch.
- Process execution requires separate approval. A configurable allowlist is a later feature after threat review.
- Keep operations inside selected workspace unless the user explicitly authorises another root.
- Never auto-commit, auto-push, delete files or edit global developer config.

## 8. Context budget and compaction

- Use selected model metadata for context budget when available.
- Label approximate local token counts as estimates.
- Reserve budget for system policy, tool schemas/results and assistant output.
- Apply file/byte/count limits before request construction.
- Store compacted summaries linked to original turns.
- `/compact` does not delete original transcript.
- Let users inspect the summary.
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
