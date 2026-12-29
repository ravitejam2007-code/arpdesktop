import { describe, expect, it } from "vitest";
import { initialSessionState, sessionReducer } from "./sessionReducer";
import type {
  SendMessageResponse,
  SessionEventEnvelope,
  SessionSnapshot,
  SessionSummary,
} from "../types/ipc";

const sampleSession: SessionSummary = {
  id: "sess-1",
  project_id: "proj-1",
  project_name: "Demo",
  title: "Test Session",
  mode: "build",
  provider_id: "fake",
  model_id: "fake-deterministic-v1",
  status: "ready",
  message_count: 0,
  created_at: "2026-12-29T08:00:00Z",
  updated_at: "2026-12-29T08:00:00Z",
};

const emptySnapshot: SessionSnapshot = {
  session: sampleSession,
  messages: [],
  turns: [],
  latest_summary: null,
};

function makeTurnAccepted(): SendMessageResponse {
  return {
    session: { ...sampleSession, status: "working", message_count: 2 },
    user_message: {
      id: "msg-u1",
      session_id: "sess-1",
      turn_id: "turn-1",
      role: "user",
      sequence: 0,
      parts: [{ kind: "text", text: "Hello" }],
      occurred_at: "2026-12-29T08:00:01Z",
    },
    assistant_message_id: "msg-a1",
    turn: {
      id: "turn-1",
      session_id: "sess-1",
      mode: "build",
      provider_id: "fake",
      model_id: "fake-deterministic-v1",
      status: "created",
      started_at: "2026-12-29T08:00:01Z",
      ended_at: null,
      cancel_reason: null,
      input_tokens: null,
      output_tokens: null,
      usage_is_estimated: false,
      error_code: null,
    },
    accepted_at: "2026-12-29T08:00:01Z",
    duplicate_suppressed: false,
  };
}

describe("sessionReducer", () => {
  it("streams incremental deltas, usage, and completion cleanly", () => {
    let state = sessionReducer(initialSessionState, {
      type: "LOAD_SNAPSHOT",
      snapshot: emptySnapshot,
    });
    state = sessionReducer(state, { type: "TURN_ACCEPTED", response: makeTurnAccepted() });

    const events: SessionEventEnvelope[] = [
      {
        schema_version: 1,
        event_id: "e1",
        session_id: "sess-1",
        turn_id: "turn-1",
        sequence: 1,
        occurred_at: "2026-12-29T08:00:01Z",
        kind: "turn.started",
        payload: {
          turn_id: "turn-1",
          mode: "build",
          provider_id: "fake",
          model_id: "fake-deterministic-v1",
          assistant_message_id: "msg-a1",
        },
      },
      {
        schema_version: 1,
        event_id: "e2",
        session_id: "sess-1",
        turn_id: "turn-1",
        sequence: 2,
        occurred_at: "2026-12-29T08:00:01Z",
        kind: "assistant.delta",
        payload: { message_id: "msg-a1", text: "Hello " },
      },
      {
        schema_version: 1,
        event_id: "e3",
        session_id: "sess-1",
        turn_id: "turn-1",
        sequence: 3,
        occurred_at: "2026-12-29T08:00:02Z",
        kind: "assistant.delta",
        payload: { message_id: "msg-a1", text: "world!" },
      },
      {
        schema_version: 1,
        event_id: "e4",
        session_id: "sess-1",
        turn_id: "turn-1",
        sequence: 4,
        occurred_at: "2026-12-29T08:00:02Z",
        kind: "usage.updated",
        payload: { input_tokens: 10, output_tokens: 20, total_tokens: 30, is_estimated: false },
      },
      {
        schema_version: 1,
        event_id: "e5",
        session_id: "sess-1",
        turn_id: "turn-1",
        sequence: 5,
        occurred_at: "2026-12-29T08:00:02Z",
        kind: "turn.completed",
        payload: {
          turn_id: "turn-1",
          message_id: "msg-a1",
          stop_reason: "end_turn",
          duration_ms: 420,
          usage: { input_tokens: 10, output_tokens: 20, total_tokens: 30, is_estimated: false },
        },
      },
    ];

    for (const ev of events) {
      state = sessionReducer(state, { type: "APPLY_EVENT", event: ev });
    }

    expect(state.messages).toHaveLength(2);
    expect(state.messages[1]?.parts[0]?.text).toBe("Hello world!");
    expect(state.turns[0]?.status).toBe("completed");
    expect(state.turns[0]?.output_tokens).toBe(20);
    expect(state.activeTurnId).toBeNull();
    expect(state.streamingMessageId).toBeNull();
    expect(state.sequenceGapDetected).toBe(false);
  });

  it("ignores duplicate events, stale session events, and post-terminal events", () => {
    let state = sessionReducer(initialSessionState, {
      type: "LOAD_SNAPSHOT",
      snapshot: emptySnapshot,
    });
    state = sessionReducer(state, { type: "TURN_ACCEPTED", response: makeTurnAccepted() });

    const delta: SessionEventEnvelope = {
      schema_version: 1,
      event_id: "dup-1",
      session_id: "sess-1",
      turn_id: "turn-1",
      sequence: 1,
      occurred_at: "2026-12-29T08:00:01Z",
      kind: "assistant.delta",
      payload: { message_id: "msg-a1", text: "Once" },
    };

    state = sessionReducer(state, { type: "APPLY_EVENT", event: delta });
    state = sessionReducer(state, { type: "APPLY_EVENT", event: delta });

    // Cross-session event must be ignored
    state = sessionReducer(state, {
      type: "APPLY_EVENT",
      event: { ...delta, event_id: "other-sess", session_id: "sess-999", sequence: 2 },
    });

    expect(state.messages[1]?.parts[0]?.text).toBe("Once");

    // Complete turn, then send a stale delta/cancel -> must not mutate terminal turn
    state = sessionReducer(state, {
      type: "APPLY_EVENT",
      event: {
        schema_version: 1,
        event_id: "done-1",
        session_id: "sess-1",
        turn_id: "turn-1",
        sequence: 2,
        occurred_at: "2026-12-29T08:00:02Z",
        kind: "turn.completed",
        payload: {
          turn_id: "turn-1",
          message_id: "msg-a1",
          stop_reason: "end_turn",
          duration_ms: 100,
          usage: null,
        },
      },
    });

    state = sessionReducer(state, {
      type: "APPLY_EVENT",
      event: {
        schema_version: 1,
        event_id: "late-cancel",
        session_id: "sess-1",
        turn_id: "turn-1",
        sequence: 3,
        occurred_at: "2026-12-29T08:00:03Z",
        kind: "turn.cancelled",
        payload: {
          turn_id: "turn-1",
          message_id: "msg-a1",
          partial_text: "Overwrite",
          reason: "stale",
          duration_ms: 150,
        },
      },
    });

    expect(state.turns[0]?.status).toBe("completed");
    expect(state.messages[1]?.parts[0]?.text).toBe("Once");
  });

  it("buffers events arriving before TURN_ACCEPTED, preserves user-before-assistant order, and detects sequence gaps", () => {
    let state = sessionReducer(initialSessionState, {
      type: "LOAD_SNAPSHOT",
      snapshot: emptySnapshot,
    });

    // Early turn.started + assistant.delta arrive before IPC response resolves
    state = sessionReducer(state, {
      type: "APPLY_EVENT",
      event: {
        schema_version: 1,
        event_id: "early-start",
        session_id: "sess-1",
        turn_id: "turn-1",
        sequence: 1,
        occurred_at: "2026-12-29T08:00:01Z",
        kind: "turn.started",
        payload: {
          turn_id: "turn-1",
          mode: "build",
          provider_id: "fake",
          model_id: "fake-deterministic-v1",
          assistant_message_id: "msg-a1",
        },
      },
    });
    state = sessionReducer(state, {
      type: "APPLY_EVENT",
      event: {
        schema_version: 1,
        event_id: "early-1",
        session_id: "sess-1",
        turn_id: "turn-1",
        sequence: 2,
        occurred_at: "2026-12-29T08:00:01Z",
        kind: "assistant.delta",
        payload: { message_id: "msg-a1", text: "Early " },
      },
    });

    state = sessionReducer(state, { type: "TURN_ACCEPTED", response: makeTurnAccepted() });
    expect(state.messages[0]?.role).toBe("user");
    expect(state.messages[1]?.role).toBe("assistant");
    expect(state.messages[1]?.parts[0]?.text).toBe("Early ");

    // Sequence jump (2 -> 5) sets sequenceGapDetected
    state = sessionReducer(state, {
      type: "APPLY_EVENT",
      event: {
        schema_version: 1,
        event_id: "gap-5",
        session_id: "sess-1",
        turn_id: "turn-1",
        sequence: 5,
        occurred_at: "2026-12-29T08:00:02Z",
        kind: "assistant.delta",
        payload: { message_id: "msg-a1", text: "after gap" },
      },
    });
    expect(state.sequenceGapDetected).toBe(true);
  });
});
