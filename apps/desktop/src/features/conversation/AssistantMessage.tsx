import { BouncingDots, Pulse } from "loading-dev";
import type { ErrorEnvelope, MessageRecord, TurnRecord } from "../../types/ipc";
import { CopyButton } from "./CopyButton";
import { MarkdownRenderer } from "./MarkdownRenderer";

interface AssistantMessageProps {
  message: MessageRecord;
  turn: TurnRecord | null;
  isStreaming: boolean;
  durationMs?: number;
  error?: ErrorEnvelope;
}

function formatDuration(ms: number): string {
  if (ms < 1000) return `${ms}ms`;
  return `${(ms / 1000).toFixed(1)}s`;
}

function formatTokens(count: number): string {
  if (count >= 1000) {
    return `${(count / 1000).toFixed(1)}k`;
  }
  return String(count);
}

export function AssistantMessage({
  message,
  turn,
  isStreaming,
  durationMs,
  error,
}: AssistantMessageProps) {
  const text = message.parts.map((p) => p.text).join("");
  const isFake = turn?.provider_id === "fake";
  const modelLabel = turn?.model_id ?? "assistant";
  const hasUsage = turn !== null && turn.input_tokens !== null && turn.output_tokens !== null;
  const totalTokens = hasUsage ? (turn!.input_tokens ?? 0) + (turn!.output_tokens ?? 0) : null;

  return (
    <article className="arp-msg arp-msg--assistant" aria-label="Assistant message">
      <div className="arp-msg-meta">
        <div className="arp-msg-meta-left">
          <span className="arp-msg-author">ARPCODE</span>
          <span className="arp-msg-model">{modelLabel}</span>
          {isFake && (
            <span className="arp-offline-badge" title="Generated offline by FakeProvider">
              Offline Test
            </span>
          )}
          {isStreaming && (
            <span className="arp-turn-pill arp-turn-pill--streaming" role="status">
              <Pulse size={12} />
              Streaming
            </span>
          )}
          {!isStreaming && turn?.status === "cancelled" && (
            <span className="arp-turn-pill arp-turn-pill--muted">Cancelled</span>
          )}
          {!isStreaming && turn?.status === "interrupted" && (
            <span className="arp-turn-pill arp-turn-pill--warn">Interrupted</span>
          )}
          {!isStreaming && turn?.status === "failed" && (
            <span className="arp-turn-pill arp-turn-pill--danger">Failed</span>
          )}
        </div>

        <div className="arp-msg-meta-right">
          {totalTokens !== null && (
            <span
              className="arp-msg-usage"
              title={`Input: ${turn?.input_tokens ?? 0} · Output: ${turn?.output_tokens ?? 0}${turn?.usage_is_estimated ? " (local estimate)" : " (provider reported)"}`}
            >
              {turn?.usage_is_estimated ? "~" : ""}
              {formatTokens(totalTokens)} tok
            </span>
          )}
          {durationMs !== undefined && !isStreaming && (
            <span className="arp-msg-time">{formatDuration(durationMs)}</span>
          )}
          {text.length > 0 && !isStreaming && (
            <CopyButton text={text} label="Copy" copiedLabel="Copied" className="arp-msg-copy" />
          )}
        </div>
      </div>

      {text.length > 0 ? (
        <div className="arp-assistant-body">
          <MarkdownRenderer content={text} />
        </div>
      ) : isStreaming ? (
        <div className="arp-thinking-placeholder arp-loading-inline" aria-live="polite">
          <BouncingDots size={18} />
          <span>Waiting for response…</span>
        </div>
      ) : null}

      {error && (
        <div className="arp-turn-error" role="alert">
          <span className="arp-turn-error-code">{error.code}</span>
          <span className="arp-turn-error-msg">{error.message}</span>
        </div>
      )}

      {!error && turn?.status === "failed" && turn.error_code && (
        <div className="arp-turn-error" role="alert">
          <span className="arp-turn-error-code">{turn.error_code}</span>
          <span className="arp-turn-error-msg">
            This turn failed before completing. Partial content received before the error is
            preserved above.
          </span>
        </div>
      )}

      {turn?.status === "interrupted" && (
        <div className="arp-turn-notice" role="status">
          Turn interrupted{turn.cancel_reason ? ` (${turn.cancel_reason})` : ""}. Send a follow-up
          prompt to continue — ARPCODE does not automatically replay interrupted requests.
        </div>
      )}
    </article>
  );
}
