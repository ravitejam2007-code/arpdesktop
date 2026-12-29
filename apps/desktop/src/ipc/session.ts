import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  SESSION_EVENT_CHANNEL,
  type AgentMode,
  type CancelTurnResponse,
  type ContextAttachmentInput,
  type ProviderId,
  type SendMessageResponse,
  type SessionCompactResponse,
  type SessionDeleteResponse,
  type SessionEventEnvelope,
  type SessionListResponse,
  type SessionSnapshot,
  type SessionSummary,
} from "../types/ipc";

export async function sessionCreate(params: {
  projectId: string;
  mode: AgentMode;
  providerId: ProviderId;
  modelId: string;
  title?: string;
}): Promise<SessionSnapshot> {
  return invoke<SessionSnapshot>("session_create", {
    projectId: params.projectId,
    mode: params.mode,
    providerId: params.providerId,
    modelId: params.modelId,
    ...(params.title !== undefined ? { title: params.title } : {}),
  });
}

export async function sessionList(params?: {
  projectId?: string;
  limit?: number;
  offset?: number;
}): Promise<SessionListResponse> {
  return invoke<SessionListResponse>("session_list", {
    ...(params?.projectId !== undefined ? { projectId: params.projectId } : {}),
    ...(params?.limit !== undefined ? { limit: params.limit } : {}),
    ...(params?.offset !== undefined ? { offset: params.offset } : {}),
  });
}

export async function sessionGet(sessionId: string): Promise<SessionSnapshot> {
  return invoke<SessionSnapshot>("session_get", { sessionId });
}

export async function sessionRename(sessionId: string, title: string): Promise<SessionSummary> {
  return invoke<SessionSummary>("session_rename", { sessionId, title });
}

export async function sessionDelete(sessionId: string): Promise<SessionDeleteResponse> {
  return invoke<SessionDeleteResponse>("session_delete", { sessionId });
}

export async function sessionSetMode(sessionId: string, mode: AgentMode): Promise<SessionSummary> {
  return invoke<SessionSummary>("session_set_mode", { sessionId, mode });
}

export async function sessionSetModel(
  sessionId: string,
  providerId: ProviderId,
  modelId: string
): Promise<SessionSummary> {
  return invoke<SessionSummary>("session_set_model", { sessionId, providerId, modelId });
}

export async function sessionSendMessage(params: {
  sessionId: string;
  text: string;
  contextRefs?: ContextAttachmentInput[];
  mode?: AgentMode;
  providerId?: ProviderId;
  modelId?: string;
  clientMessageId?: string;
}): Promise<SendMessageResponse> {
  return invoke<SendMessageResponse>("session_send_message", {
    sessionId: params.sessionId,
    text: params.text,
    ...(params.contextRefs !== undefined ? { contextRefs: params.contextRefs } : {}),
    ...(params.mode !== undefined ? { mode: params.mode } : {}),
    ...(params.providerId !== undefined ? { providerId: params.providerId } : {}),
    ...(params.modelId !== undefined ? { modelId: params.modelId } : {}),
    ...(params.clientMessageId !== undefined ? { clientMessageId: params.clientMessageId } : {}),
  });
}

export async function sessionCancelTurn(
  sessionId: string,
  turnId: string
): Promise<CancelTurnResponse> {
  return invoke<CancelTurnResponse>("session_cancel_turn", { sessionId, turnId });
}

export async function sessionCompact(params: {
  sessionId: string;
  providerId?: ProviderId;
  modelId?: string;
}): Promise<SessionCompactResponse> {
  return invoke<SessionCompactResponse>("session_compact", {
    sessionId: params.sessionId,
    ...(params.providerId !== undefined ? { providerId: params.providerId } : {}),
    ...(params.modelId !== undefined ? { modelId: params.modelId } : {}),
  });
}

export async function sessionCompactCancel(sessionId: string): Promise<boolean> {
  return invoke<boolean>("session_compact_cancel", { sessionId });
}

export async function subscribeSessionEvents(
  handler: (event: SessionEventEnvelope) => void
): Promise<UnlistenFn> {
  return listen<SessionEventEnvelope>(SESSION_EVENT_CHANNEL, (tauriEvent) => {
    const envelope = tauriEvent.payload;
    if (
      !envelope ||
      typeof envelope !== "object" ||
      typeof envelope.event_id !== "string" ||
      typeof envelope.session_id !== "string" ||
      typeof envelope.kind !== "string" ||
      typeof envelope.sequence !== "number"
    ) {
      return;
    }
    handler(envelope);
  });
}
