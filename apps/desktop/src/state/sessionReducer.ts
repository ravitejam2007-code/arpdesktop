import type {
  CommandExecutionRecord,
  ErrorEnvelope,
  MessageRecord,
  PatchRecord,
  SendMessageResponse,
  SessionEventEnvelope,
  SessionSnapshot,
  SessionSummary,
  SessionSummaryRecord,
  ToolRunRecord,
  TurnRecord,
  TurnStatus,
  UsageUpdatedPayload,
} from "../types/ipc";

const TERMINAL_TURN_STATUSES: ReadonlySet<TurnStatus> = new Set([
  "waiting_approval",
  "completed",
  "cancelled",
  "interrupted",
  "failed",
]);

export interface TurnRuntimeMeta {
  durationMs?: number;
  error?: ErrorEnvelope;
  usage?: UsageUpdatedPayload;
  cancelReason?: string;
}

export interface SessionState {
  sessions: SessionSummary[];
  activeSession: SessionSummary | null;
  latestSummary: SessionSummaryRecord | null;
  messages: MessageRecord[];
  turns: TurnRecord[];
  turnMeta: Record<string, TurnRuntimeMeta>;
  activeTurnId: string | null;
  streamingMessageId: string | null;
  toolRuns: ToolRunRecord[];
  patches: PatchRecord[];
  commands: CommandExecutionRecord[];
  seenEventIds: string[];
  lastSequenceByTurn: Record<string, number>;
  bufferedEventsByTurn: Record<string, SessionEventEnvelope[]>;
  sequenceGapDetected: boolean;
  isCancelling: boolean;
}

export const initialSessionState: SessionState = {
  sessions: [],
  activeSession: null,
  latestSummary: null,
  messages: [],
  turns: [],
  turnMeta: {},
  activeTurnId: null,
  streamingMessageId: null,
  toolRuns: [],
  patches: [],
  commands: [],
  seenEventIds: [],
  lastSequenceByTurn: {},
  bufferedEventsByTurn: {},
  sequenceGapDetected: false,
  isCancelling: false,
};

export type SessionAction =
  | { type: "SET_SESSIONS"; sessions: SessionSummary[] }
  | { type: "UPSERT_SESSION_SUMMARY"; summary: SessionSummary }
  | { type: "REMOVE_SESSION"; sessionId: string }
  | { type: "LOAD_SNAPSHOT"; snapshot: SessionSnapshot }
  | { type: "CLEAR_ACTIVE_SESSION" }
  | { type: "TURN_ACCEPTED"; response: SendMessageResponse }
  | { type: "SET_CANCELLING"; cancelling: boolean }
  | { type: "SET_COMPACT_SUMMARY"; summary: SessionSummaryRecord }
  | {
      type: "SET_AGENT_RECORDS";
      toolRuns: ToolRunRecord[];
      patches: PatchRecord[];
      commands: CommandExecutionRecord[];
    }
  | { type: "UPSERT_PATCH"; patch: PatchRecord }
  | { type: "UPSERT_COMMAND"; command: CommandExecutionRecord }
  | { type: "CLEAR_SEQUENCE_GAP" }
  | { type: "APPLY_EVENT"; event: SessionEventEnvelope };

const MAX_SEEN_EVENT_IDS = 1024;

function rememberEventId(seen: string[], eventId: string): string[] {
  const next = [...seen, eventId];
  return next.length > MAX_SEEN_EVENT_IDS ? next.slice(next.length - MAX_SEEN_EVENT_IDS) : next;
}

function upsertMessage(messages: MessageRecord[], incoming: MessageRecord): MessageRecord[] {
  const idx = messages.findIndex((m) => m.id === incoming.id);
  if (idx >= 0) {
    const next = [...messages];
    next[idx] = incoming;
    return next.sort((a, b) => a.sequence - b.sequence);
  }
  return [...messages, incoming].sort((a, b) => a.sequence - b.sequence);
}

function updateMessageText(
  messages: MessageRecord[],
  messageId: string,
  updater: (current: string) => string
): MessageRecord[] {
  const idx = messages.findIndex((m) => m.id === messageId);
  if (idx < 0) return messages;
  const existing = messages[idx];
  if (!existing) return messages;
  const currentText = existing.parts.map((p) => p.text).join("");
  const updatedText = updater(currentText);
  const next = [...messages];
  next[idx] = {
    ...existing,
    parts: [{ kind: "text", text: updatedText }],
  };
  return next;
}

function upsertTurn(turns: TurnRecord[], incoming: TurnRecord): TurnRecord[] {
  const idx = turns.findIndex((t) => t.id === incoming.id);
  if (idx >= 0) {
    const next = [...turns];
    next[idx] = incoming;
    return next;
  }
  return [...turns, incoming];
}

const POST_TURN_ACTION_EVENTS = new Set<string>([
  "approval.required",
  "approval.resolved",
  "tool.started",
  "tool.progress",
  "patch.applied",
  "patch.rejected",
  "patch.reverted",
  "patch.stale",
]);

function isTurnTerminal(turns: TurnRecord[], turnId: string): boolean {
  const turn = turns.find((t) => t.id === turnId);
  return turn !== undefined && TERMINAL_TURN_STATUSES.has(turn.status);
}

function upsertSummaryInList(
  sessions: SessionSummary[],
  summary: SessionSummary
): SessionSummary[] {
  const filtered = sessions.filter((s) => s.id !== summary.id);
  return [summary, ...filtered].sort((a, b) => b.updated_at.localeCompare(a.updated_at));
}

function applySingleEvent(state: SessionState, event: SessionEventEnvelope): SessionState {
  // 1. Strict session isolation
  if (!state.activeSession || event.session_id !== state.activeSession.id) {
    return state;
  }

  // 2. Deduplicate repeated event IDs
  if (state.seenEventIds.includes(event.event_id)) {
    return state;
  }

  const turnId = event.turn_id;
  const turnIsTerminal = turnId ? isTurnTerminal(state.turns, turnId) : false;
  const isPostTurnAction = turnIsTerminal && POST_TURN_ACTION_EVENTS.has(event.kind);

  // 3. Reject events for already-terminal turns (terminal states are final),
  // except post-turn user-approved actions (patch/command resolution & live progress).
  if (turnIsTerminal && !isPostTurnAction) {
    return {
      ...state,
      seenEventIds: rememberEventId(state.seenEventIds, event.event_id),
    };
  }

  // 4. Buffer events arriving before `session_send_message` IPC response resolves.
  // Do not mark as seen yet so TURN_ACCEPTED can replay them in order.
  if (
    turnId &&
    !state.turns.some((t) => t.id === turnId) &&
    event.kind !== "turn.started" &&
    event.kind !== "session.status_changed"
  ) {
    const existingBuf = state.bufferedEventsByTurn[turnId] ?? [];
    if (existingBuf.some((e) => e.event_id === event.event_id)) {
      return state;
    }
    return {
      ...state,
      bufferedEventsByTurn: {
        ...state.bufferedEventsByTurn,
        [turnId]: [...existingBuf, event].sort((a, b) => a.sequence - b.sequence),
      },
    };
  }

  let nextState: SessionState = {
    ...state,
    seenEventIds: rememberEventId(state.seenEventIds, event.event_id),
  };

  // 5. Per-turn monotonic sequence check (detect gaps -> trigger snapshot refresh)
  // Post-turn approval/execution actions use their own command-scoped sequence, so bypass turn seq gate.
  if (turnId && !isPostTurnAction) {
    const lastSeq = state.lastSequenceByTurn[turnId] ?? 0;
    if (event.sequence <= lastSeq) {
      return nextState;
    }
    const hasGap = lastSeq > 0 && event.sequence > lastSeq + 1;
    nextState = {
      ...nextState,
      lastSequenceByTurn: {
        ...nextState.lastSequenceByTurn,
        [turnId]: event.sequence,
      },
      sequenceGapDetected: nextState.sequenceGapDetected || hasGap,
    };
  }

  switch (event.kind) {
    case "session.status_changed": {
      const updatedSession: SessionSummary = {
        ...nextState.activeSession!,
        status: event.payload.status,
        mode: event.payload.mode,
        updated_at: event.occurred_at,
      };
      return {
        ...nextState,
        activeSession: updatedSession,
        sessions: upsertSummaryInList(nextState.sessions, updatedSession),
      };
    }

    case "session.compacted": {
      return {
        ...nextState,
        latestSummary: event.payload.summary,
      };
    }

    case "turn.started": {
      const p = event.payload;
      const existingTurn = nextState.turns.find((t) => t.id === p.turn_id);
      const turnRecord: TurnRecord = existingTurn
        ? { ...existingTurn, status: "streaming" }
        : {
            id: p.turn_id,
            session_id: event.session_id,
            mode: p.mode,
            provider_id: p.provider_id,
            model_id: p.model_id,
            status: "streaming",
            started_at: event.occurred_at,
            ended_at: null,
            cancel_reason: null,
            input_tokens: null,
            output_tokens: null,
            usage_is_estimated: false,
            error_code: null,
          };

      let messages = nextState.messages;
      if (!messages.some((m) => m.id === p.assistant_message_id)) {
        const maxSeq = messages.reduce((acc, m) => Math.max(acc, m.sequence), -1);
        messages = upsertMessage(messages, {
          id: p.assistant_message_id,
          session_id: event.session_id,
          turn_id: p.turn_id,
          role: "assistant",
          sequence: maxSeq + 1,
          parts: [{ kind: "text", text: "" }],
          occurred_at: event.occurred_at,
        });
      }

      return {
        ...nextState,
        messages,
        turns: upsertTurn(nextState.turns, turnRecord),
        activeTurnId: p.turn_id,
        streamingMessageId: p.assistant_message_id,
      };
    }

    case "assistant.delta": {
      const p = event.payload;
      let messages = nextState.messages;
      if (!messages.some((m) => m.id === p.message_id)) {
        const maxSeq = messages.reduce((acc, m) => Math.max(acc, m.sequence), -1);
        messages = upsertMessage(messages, {
          id: p.message_id,
          session_id: event.session_id,
          turn_id: turnId,
          role: "assistant",
          sequence: maxSeq + 1,
          parts: [{ kind: "text", text: p.text }],
          occurred_at: event.occurred_at,
        });
      } else {
        messages = updateMessageText(messages, p.message_id, (cur) => cur + p.text);
      }

      return {
        ...nextState,
        messages,
        streamingMessageId: p.message_id,
      };
    }

    case "assistant.completed": {
      const p = event.payload;
      const messages = updateMessageText(nextState.messages, p.message_id, () => p.text);
      return {
        ...nextState,
        messages,
      };
    }

    case "usage.updated": {
      if (!turnId) return nextState;
      const p = event.payload;
      const existing = nextState.turns.find((t) => t.id === turnId);
      const turns = existing
        ? upsertTurn(nextState.turns, {
            ...existing,
            input_tokens: p.input_tokens,
            output_tokens: p.output_tokens,
            usage_is_estimated: p.is_estimated,
          })
        : nextState.turns;
      return {
        ...nextState,
        turns,
        turnMeta: {
          ...nextState.turnMeta,
          [turnId]: {
            ...nextState.turnMeta[turnId],
            usage: p,
          },
        },
      };
    }

    case "turn.completed": {
      const p = event.payload;
      const existing = nextState.turns.find((t) => t.id === p.turn_id);
      const turns = existing
        ? upsertTurn(nextState.turns, {
            ...existing,
            status: "completed",
            ended_at: event.occurred_at,
            ...(p.usage
              ? {
                  input_tokens: p.usage.input_tokens,
                  output_tokens: p.usage.output_tokens,
                  usage_is_estimated: p.usage.is_estimated,
                }
              : {}),
          })
        : nextState.turns;

      const updatedSession: SessionSummary = {
        ...nextState.activeSession!,
        status: "ready",
        message_count: nextState.messages.length,
        updated_at: event.occurred_at,
      };

      return {
        ...nextState,
        activeSession: updatedSession,
        sessions: upsertSummaryInList(nextState.sessions, updatedSession),
        turns,
        turnMeta: {
          ...nextState.turnMeta,
          [p.turn_id]: {
            ...nextState.turnMeta[p.turn_id],
            durationMs: p.duration_ms,
            ...(p.usage ? { usage: p.usage } : {}),
          },
        },
        activeTurnId: nextState.activeTurnId === p.turn_id ? null : nextState.activeTurnId,
        streamingMessageId:
          nextState.streamingMessageId === p.message_id ? null : nextState.streamingMessageId,
        isCancelling: false,
      };
    }

    case "turn.cancelled": {
      const p = event.payload;
      const messages = updateMessageText(nextState.messages, p.message_id, () => p.partial_text);
      const existing = nextState.turns.find((t) => t.id === p.turn_id);
      const turns = existing
        ? upsertTurn(nextState.turns, {
            ...existing,
            status: "cancelled",
            ended_at: event.occurred_at,
            cancel_reason: p.reason,
          })
        : nextState.turns;

      const updatedSession: SessionSummary = {
        ...nextState.activeSession!,
        status: "ready",
        message_count: messages.length,
        updated_at: event.occurred_at,
      };

      return {
        ...nextState,
        activeSession: updatedSession,
        sessions: upsertSummaryInList(nextState.sessions, updatedSession),
        messages,
        turns,
        turnMeta: {
          ...nextState.turnMeta,
          [p.turn_id]: {
            ...nextState.turnMeta[p.turn_id],
            durationMs: p.duration_ms,
            cancelReason: p.reason,
          },
        },
        activeTurnId: nextState.activeTurnId === p.turn_id ? null : nextState.activeTurnId,
        streamingMessageId:
          nextState.streamingMessageId === p.message_id ? null : nextState.streamingMessageId,
        isCancelling: false,
      };
    }

    case "turn.interrupted": {
      const p = event.payload;
      const messages = updateMessageText(nextState.messages, p.message_id, () => p.partial_text);
      const existing = nextState.turns.find((t) => t.id === p.turn_id);
      const turns = existing
        ? upsertTurn(nextState.turns, {
            ...existing,
            status: "interrupted",
            ended_at: event.occurred_at,
            cancel_reason: p.reason,
          })
        : nextState.turns;

      const updatedSession: SessionSummary = {
        ...nextState.activeSession!,
        status: "interrupted",
        message_count: messages.length,
        updated_at: event.occurred_at,
      };

      return {
        ...nextState,
        activeSession: updatedSession,
        sessions: upsertSummaryInList(nextState.sessions, updatedSession),
        messages,
        turns,
        turnMeta: {
          ...nextState.turnMeta,
          [p.turn_id]: {
            ...nextState.turnMeta[p.turn_id],
            cancelReason: p.reason,
          },
        },
        activeTurnId: nextState.activeTurnId === p.turn_id ? null : nextState.activeTurnId,
        streamingMessageId:
          nextState.streamingMessageId === p.message_id ? null : nextState.streamingMessageId,
        isCancelling: false,
      };
    }

    case "turn.failed": {
      const p = event.payload;
      const messages = updateMessageText(nextState.messages, p.message_id, () => p.partial_text);
      const existing = nextState.turns.find((t) => t.id === p.turn_id);
      const turns = existing
        ? upsertTurn(nextState.turns, {
            ...existing,
            status: "failed",
            ended_at: event.occurred_at,
            error_code: p.error.code,
          })
        : nextState.turns;

      const updatedSession: SessionSummary = {
        ...nextState.activeSession!,
        status: "failed",
        message_count: messages.length,
        updated_at: event.occurred_at,
      };

      return {
        ...nextState,
        activeSession: updatedSession,
        sessions: upsertSummaryInList(nextState.sessions, updatedSession),
        messages,
        turns,
        turnMeta: {
          ...nextState.turnMeta,
          [p.turn_id]: {
            ...nextState.turnMeta[p.turn_id],
            durationMs: p.duration_ms,
            error: p.error,
          },
        },
        activeTurnId: nextState.activeTurnId === p.turn_id ? null : nextState.activeTurnId,
        streamingMessageId:
          nextState.streamingMessageId === p.message_id ? null : nextState.streamingMessageId,
        isCancelling: false,
      };
    }

    case "tool.requested": {
      const incoming = event.payload.tool_run;
      const idx = nextState.toolRuns.findIndex((r) => r.id === incoming.id);
      const toolRuns =
        idx >= 0
          ? nextState.toolRuns.map((r, i) => (i === idx ? incoming : r))
          : [...nextState.toolRuns, incoming];
      return { ...nextState, toolRuns };
    }

    case "tool.started": {
      const p = event.payload;
      const toolRuns = nextState.toolRuns.map((r) =>
        r.id === p.tool_run_id ? { ...r, status: "running" as const } : r
      );
      const commands =
        p.tool_name === "run_command"
          ? nextState.commands.map((c) =>
              c.tool_run_id === p.tool_run_id ? { ...c, status: "running" as const } : c
            )
          : nextState.commands;
      return { ...nextState, toolRuns, commands };
    }

    case "tool.progress": {
      const p = event.payload;
      const commands = nextState.commands.map((c) => {
        if (c.tool_run_id !== p.tool_run_id) return c;
        return {
          ...c,
          status: c.status === "awaiting_approval" ? ("running" as const) : c.status,
          stdout_excerpt: p.stream === "stdout" ? c.stdout_excerpt + p.chunk : c.stdout_excerpt,
          stderr_excerpt: p.stream === "stderr" ? c.stderr_excerpt + p.chunk : c.stderr_excerpt,
          output_truncated: c.output_truncated || p.truncated,
          duration_ms: p.elapsed_ms,
        };
      });
      return { ...nextState, commands };
    }

    case "tool.completed": {
      const p = event.payload;
      const toolRuns = nextState.toolRuns.map((r) =>
        r.id === p.tool_run_id
          ? {
              ...r,
              status: "succeeded" as const,
              ended_at: event.occurred_at,
              result_summary: p.result_summary,
              output_truncated: p.output_truncated,
            }
          : r
      );
      return { ...nextState, toolRuns };
    }

    case "tool.failed": {
      const p = event.payload;
      const toolRuns = nextState.toolRuns.map((r) =>
        r.id === p.tool_run_id
          ? {
              ...r,
              status: p.status,
              ended_at: event.occurred_at,
              result_summary: p.error.message,
              error_code: p.error.code,
            }
          : r
      );
      return { ...nextState, toolRuns };
    }

    case "command.proposed": {
      const incoming = event.payload.command;
      const idx = nextState.commands.findIndex((c) => c.tool_run_id === incoming.tool_run_id);
      const commands =
        idx >= 0
          ? nextState.commands.map((c, i) => (i === idx ? incoming : c))
          : [...nextState.commands, incoming];
      return { ...nextState, commands };
    }

    case "approval.required": {
      const p = event.payload;
      if ("command" in p) {
        const incoming = p.command;
        const idx = nextState.commands.findIndex((c) => c.tool_run_id === incoming.tool_run_id);
        const commands =
          idx >= 0
            ? nextState.commands.map((c, i) => (i === idx ? incoming : c))
            : [...nextState.commands, incoming];
        return { ...nextState, commands };
      }
      const patches = nextState.patches.map((patch) =>
        patch.id === p.patch_id
          ? {
              ...patch,
              approval: {
                id: p.approval_id,
                session_id: event.session_id,
                turn_id: patch.turn_id,
                action_kind: p.kind,
                target_id: p.patch_id,
                action_hash: p.action_hash,
                status: "pending" as const,
                created_at: event.occurred_at,
                decided_at: null,
              },
            }
          : patch
      );
      return { ...nextState, patches };
    }

    case "approval.resolved": {
      const p = event.payload;
      if ("command" in p) {
        const incoming = p.command;
        const idx = nextState.commands.findIndex((c) => c.tool_run_id === incoming.tool_run_id);
        const commands =
          idx >= 0
            ? nextState.commands.map((c, i) => (i === idx ? incoming : c))
            : [...nextState.commands, incoming];
        return { ...nextState, commands };
      }
      const incoming = p.patch;
      const idx = nextState.patches.findIndex((x) => x.id === incoming.id);
      const patches =
        idx >= 0
          ? nextState.patches.map((x, i) => (i === idx ? incoming : x))
          : [...nextState.patches, incoming];
      return { ...nextState, patches };
    }

    case "patch.proposed":
    case "patch.applied":
    case "patch.rejected":
    case "patch.reverted":
    case "patch.stale": {
      const incoming = event.payload.patch;
      const idx = nextState.patches.findIndex((p) => p.id === incoming.id);
      const patches =
        idx >= 0
          ? nextState.patches.map((p, i) => (i === idx ? incoming : p))
          : [...nextState.patches, incoming];
      return { ...nextState, patches };
    }
  }
}

export function sessionReducer(state: SessionState, action: SessionAction): SessionState {
  switch (action.type) {
    case "SET_SESSIONS":
      return { ...state, sessions: action.sessions };

    case "UPSERT_SESSION_SUMMARY": {
      const updated = action.summary;
      return {
        ...state,
        sessions: upsertSummaryInList(state.sessions, updated),
        activeSession: state.activeSession?.id === updated.id ? updated : state.activeSession,
      };
    }

    case "REMOVE_SESSION": {
      const isCurrent = state.activeSession?.id === action.sessionId;
      return {
        ...state,
        sessions: state.sessions.filter((s) => s.id !== action.sessionId),
        ...(isCurrent
          ? {
              activeSession: null,
              latestSummary: null,
              messages: [],
              turns: [],
              turnMeta: {},
              activeTurnId: null,
              streamingMessageId: null,
              toolRuns: [],
              patches: [],
              commands: [],
              lastSequenceByTurn: {},
              bufferedEventsByTurn: {},
              sequenceGapDetected: false,
              isCancelling: false,
            }
          : {}),
      };
    }

    case "LOAD_SNAPSHOT": {
      const snap = action.snapshot;
      const runningTurn = snap.turns.find((t) => !TERMINAL_TURN_STATUSES.has(t.status)) ?? null;
      const streamingMsg = runningTurn
        ? ([...snap.messages]
            .reverse()
            .find((m) => m.turn_id === runningTurn.id && m.role === "assistant")?.id ?? null)
        : null;

      return {
        ...state,
        activeSession: snap.session,
        latestSummary: snap.latest_summary,
        sessions: upsertSummaryInList(state.sessions, snap.session),
        messages: [...snap.messages].sort((a, b) => a.sequence - b.sequence),
        turns: snap.turns,
        turnMeta: {},
        activeTurnId: runningTurn?.id ?? null,
        streamingMessageId: streamingMsg,
        toolRuns: [],
        patches: [],
        commands: [],
        lastSequenceByTurn: {},
        bufferedEventsByTurn: {},
        sequenceGapDetected: false,
        isCancelling: false,
      };
    }

    case "CLEAR_ACTIVE_SESSION":
      return {
        ...state,
        activeSession: null,
        latestSummary: null,
        messages: [],
        turns: [],
        turnMeta: {},
        activeTurnId: null,
        streamingMessageId: null,
        toolRuns: [],
        patches: [],
        commands: [],
        lastSequenceByTurn: {},
        bufferedEventsByTurn: {},
        sequenceGapDetected: false,
        isCancelling: false,
      };

    case "TURN_ACCEPTED": {
      const resp = action.response;
      const existingTurn = state.turns.find((t) => t.id === resp.turn.id);
      const turnAlreadyTerminal = existingTurn
        ? TERMINAL_TURN_STATUSES.has(existingTurn.status)
        : false;
      const mergedTurn = existingTurn
        ? {
            ...resp.turn,
            status: existingTurn.status,
            ended_at: existingTurn.ended_at,
            input_tokens: existingTurn.input_tokens ?? resp.turn.input_tokens,
            output_tokens: existingTurn.output_tokens ?? resp.turn.output_tokens,
            error_code: existingTurn.error_code ?? resp.turn.error_code,
          }
        : resp.turn;

      let nextMessages = upsertMessage(state.messages, resp.user_message);
      const existingAssistant = nextMessages.find((m) => m.id === resp.assistant_message_id);
      if (existingAssistant) {
        nextMessages = upsertMessage(nextMessages, {
          ...existingAssistant,
          sequence: resp.user_message.sequence + 1,
        });
      } else {
        nextMessages = upsertMessage(nextMessages, {
          id: resp.assistant_message_id,
          session_id: resp.session.id,
          turn_id: resp.turn.id,
          role: "assistant",
          sequence: resp.user_message.sequence + 1,
          parts: [{ kind: "text", text: "" }],
          occurred_at: resp.accepted_at,
        });
      }

      const buffered = state.bufferedEventsByTurn[resp.turn.id] ?? [];
      const remainingBuffer = { ...state.bufferedEventsByTurn };
      delete remainingBuffer[resp.turn.id];

      let nextState: SessionState = {
        ...state,
        activeSession: turnAlreadyTerminal ? state.activeSession : resp.session,
        sessions: upsertSummaryInList(
          state.sessions,
          turnAlreadyTerminal && state.activeSession ? state.activeSession : resp.session
        ),
        messages: nextMessages,
        turns: upsertTurn(state.turns, mergedTurn),
        activeTurnId: turnAlreadyTerminal ? null : resp.turn.id,
        streamingMessageId: turnAlreadyTerminal ? null : resp.assistant_message_id,
        bufferedEventsByTurn: remainingBuffer,
        isCancelling: false,
      };

      // Replay any early events that arrived before the IPC promise resolved
      for (const earlyEv of buffered) {
        nextState = applySingleEvent(nextState, earlyEv);
      }
      return nextState;
    }

    case "SET_CANCELLING":
      return { ...state, isCancelling: action.cancelling };

    case "SET_COMPACT_SUMMARY":
      return { ...state, latestSummary: action.summary };

    case "SET_AGENT_RECORDS":
      return {
        ...state,
        toolRuns: action.toolRuns,
        patches: action.patches,
        commands: action.commands,
      };

    case "UPSERT_PATCH": {
      const idx = state.patches.findIndex((p) => p.id === action.patch.id);
      const patches =
        idx >= 0
          ? state.patches.map((p, i) => (i === idx ? action.patch : p))
          : [...state.patches, action.patch];
      return { ...state, patches };
    }

    case "UPSERT_COMMAND": {
      const idx = state.commands.findIndex((c) => c.tool_run_id === action.command.tool_run_id);
      const commands =
        idx >= 0
          ? state.commands.map((c, i) => (i === idx ? action.command : c))
          : [...state.commands, action.command];
      return { ...state, commands };
    }

    case "CLEAR_SEQUENCE_GAP":
      return { ...state, sequenceGapDetected: false };

    case "APPLY_EVENT":
      return applySingleEvent(state, action.event);
  }
}
