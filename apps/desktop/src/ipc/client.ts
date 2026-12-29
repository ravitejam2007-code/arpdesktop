import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  FOUNDATION_EVENT_CHANNEL,
  type ErrorEnvelope,
  type EventEnvelope,
  type FoundationHealthReport,
  type FoundationRoundtripPayload,
} from "../types/ipc";

export function isErrorEnvelope(err: unknown): err is ErrorEnvelope {
  if (typeof err !== "object" || err === null) return false;
  const candidate = err as Record<string, unknown>;
  return (
    typeof candidate.code === "string" &&
    typeof candidate.message === "string" &&
    typeof candidate.correlation_id === "string" &&
    typeof candidate.retryable === "boolean"
  );
}

export function normalizeIpcError(err: unknown): ErrorEnvelope {
  if (isErrorEnvelope(err)) {
    return err;
  }
  if (err instanceof Error) {
    return {
      code: "internal_error",
      message: err.message,
      correlation_id: "frontend-local",
      retryable: false,
    };
  }
  return {
    code: "internal_error",
    message: typeof err === "string" ? err : "Unexpected IPC error",
    correlation_id: "frontend-local",
    retryable: false,
  };
}

export function isValidEventEnvelope(value: unknown): value is EventEnvelope {
  if (typeof value !== "object" || value === null) return false;
  const obj = value as Record<string, unknown>;
  return (
    typeof obj.schema_version === "number" &&
    typeof obj.event_id === "string" &&
    typeof obj.session_id === "string" &&
    (obj.turn_id === null || typeof obj.turn_id === "string") &&
    typeof obj.sequence === "number" &&
    typeof obj.occurred_at === "string" &&
    typeof obj.kind === "string" &&
    "payload" in obj
  );
}

/** Calls the real Rust `foundation_health_check` Tauri IPC command. */
export async function getFoundationHealth(): Promise<FoundationHealthReport> {
  try {
    return await invoke<FoundationHealthReport>("foundation_health_check");
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

/** Triggers a real sequenced backend-to-frontend Tauri event round trip. */
export async function triggerRoundtripEvent(
  label: string
): Promise<EventEnvelope<"foundation.roundtrip", FoundationRoundtripPayload>> {
  try {
    return await invoke<EventEnvelope<"foundation.roundtrip", FoundationRoundtripPayload>>(
      "foundation_trigger_roundtrip_event",
      { label }
    );
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

/**
 * Subscribes to sequenced backend foundation events with automatic deduplication
 * by `event_id` and guaranteed unlisten cleanup.
 */
export async function subscribeFoundationEvents(
  onEvent: (envelope: EventEnvelope<"foundation.roundtrip", FoundationRoundtripPayload>) => void,
  onInvalidPayload?: (raw: unknown) => void
): Promise<UnlistenFn> {
  const seenIds = new Set<string>();
  return listen<unknown>(FOUNDATION_EVENT_CHANNEL, (event) => {
    if (!isValidEventEnvelope(event.payload)) {
      onInvalidPayload?.(event.payload);
      return;
    }
    if (seenIds.has(event.payload.event_id)) {
      return;
    }
    seenIds.add(event.payload.event_id);
    onEvent(event.payload as EventEnvelope<"foundation.roundtrip", FoundationRoundtripPayload>);
  });
}
