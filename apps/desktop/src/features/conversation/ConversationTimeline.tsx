import { Arc } from "loading-dev";
import { useCallback, useEffect, useRef, useState } from "react";
import { IconArrowDown } from "../../components/ui/Icons";
import type { TurnRuntimeMeta } from "../../state/sessionReducer";
import type {
  AgentMode,
  CommandExecutionRecord,
  MessageRecord,
  PatchRecord,
  SessionSummaryRecord,
  ToolRunRecord,
  TurnRecord,
} from "../../types/ipc";
import { AssistantMessage } from "./AssistantMessage";
import { CommandExecutionCard } from "./CommandExecutionCard";
import { PatchReviewCard } from "./PatchReviewCard";
import { ToolActivityCard } from "./ToolActivityCard";
import { UserMessage } from "./UserMessage";

interface ConversationTimelineProps {
  messages: MessageRecord[];
  turns: TurnRecord[];
  turnMeta: Record<string, TurnRuntimeMeta>;
  streamingMessageId: string | null;
  latestSummary?: SessionSummaryRecord | null;
  mode?: AgentMode;
  toolRuns?: ToolRunRecord[];
  patches?: PatchRecord[];
  commands?: CommandExecutionRecord[];
  resolvingPatch?: boolean;
  resolvingCommand?: boolean;
  onApprovePatch?: (approvalId: string, actionHash: string) => void;
  onRejectPatch?: (patchId: string, approvalId?: string, actionHash?: string) => void;
  onRequestRevertPatch?: (patchId: string) => void;
  onApproveCommand?: (approvalId: string, actionHash: string) => void;
  onRejectCommand?: (approvalId: string, actionHash: string) => void;
  onCancelCommand?: (toolRunId: string) => void;
  loading?: boolean;
}

const NEAR_BOTTOM_PX = 80;

export function ConversationTimeline({
  messages,
  turns,
  turnMeta,
  streamingMessageId,
  latestSummary = null,
  mode = "build",
  toolRuns = [],
  patches = [],
  commands = [],
  resolvingPatch = false,
  resolvingCommand = false,
  onApprovePatch,
  onRejectPatch,
  onRequestRevertPatch,
  onApproveCommand,
  onRejectCommand,
  onCancelCommand,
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
  }, [
    messages.length,
    lastMsgTextLen,
    streamingMessageId,
    toolRuns.length,
    patches.length,
    commands.length,
  ]);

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
            <div className="arp-conv-empty arp-loading-inline">
              <Arc size={16} />
              <span>Loading conversation…</span>
            </div>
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
                const turnToolRuns = msg.turn_id
                  ? toolRuns.filter((r) => r.turn_id === msg.turn_id)
                  : [];
                const turnPatches = msg.turn_id
                  ? patches.filter((p) => p.turn_id === msg.turn_id)
                  : [];
                const turnCommands = msg.turn_id
                  ? commands.filter((c) => c.turn_id === msg.turn_id)
                  : [];
                return (
                  <div key={msg.id} className="arp-turn-group">
                    {turnToolRuns.length > 0 && (
                      <div className="arp-tool-list">
                        {turnToolRuns.map((tr) => (
                          <ToolActivityCard key={tr.id} toolRun={tr} />
                        ))}
                      </div>
                    )}
                    <AssistantMessage
                      message={msg}
                      turn={turn}
                      isStreaming={isStreaming}
                      {...(meta?.durationMs !== undefined ? { durationMs: meta.durationMs } : {})}
                      {...(meta?.error ? { error: meta.error } : {})}
                    />
                    {turnPatches.length > 0 &&
                      onApprovePatch &&
                      onRejectPatch &&
                      onRequestRevertPatch && (
                        <div className="arp-patch-list">
                          {turnPatches.map((patch) => (
                            <PatchReviewCard
                              key={patch.id}
                              patch={patch}
                              mode={mode}
                              resolving={resolvingPatch}
                              onApprove={onApprovePatch}
                              onReject={onRejectPatch}
                              onRequestRevert={onRequestRevertPatch}
                            />
                          ))}
                        </div>
                      )}
                    {turnCommands.length > 0 &&
                      onApproveCommand &&
                      onRejectCommand &&
                      onCancelCommand && (
                        <div className="arp-command-list">
                          {turnCommands.map((cmd) => (
                            <CommandExecutionCard
                              key={cmd.tool_run_id}
                              record={cmd}
                              mode={mode}
                              resolving={resolvingCommand}
                              onApprove={onApproveCommand}
                              onReject={onRejectCommand}
                              onCancel={onCancelCommand}
                            />
                          ))}
                        </div>
                      )}
                  </div>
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
