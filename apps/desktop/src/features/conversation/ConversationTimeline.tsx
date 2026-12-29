import { useCallback, useEffect, useRef, useState } from "react";
import { IconArrowDown } from "../../components/ui/Icons";
import type { TurnRuntimeMeta } from "../../state/sessionReducer";
import type { MessageRecord, SessionSummaryRecord, TurnRecord } from "../../types/ipc";
import { AssistantMessage } from "./AssistantMessage";
import { UserMessage } from "./UserMessage";

interface ConversationTimelineProps {
  messages: MessageRecord[];
  turns: TurnRecord[];
  turnMeta: Record<string, TurnRuntimeMeta>;
  streamingMessageId: string | null;
  latestSummary?: SessionSummaryRecord | null;
  loading?: boolean;
}

const NEAR_BOTTOM_PX = 80;

export function ConversationTimeline({
  messages,
  turns,
  turnMeta,
  streamingMessageId,
  latestSummary = null,
  loading = false,
}: ConversationTimelineProps) {
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const [autoFollow, setAutoFollow] = useState(true);
  const autoFollowRef = useRef(true);
  autoFollowRef.current = autoFollow;

  const isNearBottom = useCallback((el: HTMLDivElement): boolean => {
    return el.scrollHeight - el.scrollTop - el.clientHeight <= NEAR_BOTTOM_PX;
  }, []);

  const scrollToBottom = useCallback(() => {
    const el = scrollRef.current;
    if (!el) return;
    el.scrollTop = el.scrollHeight;
    setAutoFollow(true);
  }, []);

  const handleScroll = useCallback(() => {
    const el = scrollRef.current;
    if (!el) return;
    const near = isNearBottom(el);
    setAutoFollow(near);
  }, [isNearBottom]);

  // Compute last message length for smooth streaming auto-follow without re-running needlessly
  const lastMsgTextLen =
    messages.length > 0
      ? (messages[messages.length - 1]?.parts.reduce((acc, p) => acc + p.text.length, 0) ?? 0)
      : 0;

  useEffect(() => {
    if (!autoFollowRef.current) return;
    const el = scrollRef.current;
    if (!el) return;
    el.scrollTop = el.scrollHeight;
  }, [messages.length, lastMsgTextLen, streamingMessageId]);

  const turnsById = new Map<string, TurnRecord>();
  for (const t of turns) {
    turnsById.set(t.id, t);
  }

  return (
    <div className="arp-timeline-outer">
      <div
        ref={scrollRef}
        className="arp-timeline-scroll"
        role="log"
        aria-live="polite"
        aria-relevant="additions text"
        onScroll={handleScroll}
      >
        <div className="arp-timeline-inner">
          {loading && messages.length === 0 ? (
            <div className="arp-conv-empty">Loading conversation…</div>
          ) : messages.length === 0 ? (
            <div className="arp-conv-empty">
              <p className="arp-conv-empty-title">No messages yet</p>
              <p className="arp-conv-empty-sub">
                Enter a prompt below to start streaming a response.
              </p>
            </div>
          ) : (
            <>
              {latestSummary && (
                <details className="arp-compact-summary-banner">
                  <summary className="arp-compact-summary-toggle">
                    <span>
                      Conversation compacted through message #{latestSummary.covered_until_sequence}
                    </span>
                    <span className="arp-compact-summary-meta">
                      {latestSummary.provider_id ?? "summary"}
                      {latestSummary.model_id ? ` · ${latestSummary.model_id}` : ""}
                    </span>
                  </summary>
                  <div className="arp-compact-summary-body">
                    <pre className="arp-compact-summary-pre">{latestSummary.summary_text}</pre>
                  </div>
                </details>
              )}
              {messages.map((msg) => {
                if (msg.role === "user") {
                  return <UserMessage key={msg.id} message={msg} />;
                }
                const turn = msg.turn_id ? (turnsById.get(msg.turn_id) ?? null) : null;
                const meta = msg.turn_id ? turnMeta[msg.turn_id] : undefined;
                const isStreaming = streamingMessageId === msg.id;
                return (
                  <AssistantMessage
                    key={msg.id}
                    message={msg}
                    turn={turn}
                    isStreaming={isStreaming}
                    {...(meta?.durationMs !== undefined ? { durationMs: meta.durationMs } : {})}
                    {...(meta?.error ? { error: meta.error } : {})}
                  />
                );
              })}
            </>
          )}
        </div>
      </div>

      {!autoFollow && messages.length > 0 && (
        <button
          type="button"
          className="arp-return-bottom-btn"
          aria-label="Return to latest message"
          onClick={scrollToBottom}
        >
          <IconArrowDown />
          <span>Return to latest</span>
        </button>
      )}
    </div>
  );
}
