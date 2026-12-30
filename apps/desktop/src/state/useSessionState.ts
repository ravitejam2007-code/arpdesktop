import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import {
  approvalResolve,
  commandCancel,
  commandList,
  commandResolveApproval,
  normalizeIpcError,
  patchList,
  patchReject,
  patchRevert,
  sessionCancelTurn,
  sessionCompact,
  sessionCompactCancel,
  sessionCreate,
  sessionDelete,
  sessionGet,
  sessionList,
  sessionRename,
  sessionSendMessage,
  sessionSetMode,
  sessionSetModel,
  subscribeSessionEvents,
  toolRunsList,
} from "../ipc";
import type { AgentMode, ContextAttachmentInput, ErrorEnvelope, ProviderId } from "../types/ipc";
import { initialSessionState, sessionReducer } from "./sessionReducer";

function createClientMessageId(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  return `req-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
}

export function useSessionState(activeProjectId: string | null) {
  const [state, dispatch] = useReducer(sessionReducer, initialSessionState);
  const [loadingSessions, setLoadingSessions] = useState(false);
  const [loadingSnapshot, setLoadingSnapshot] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [compacting, setCompacting] = useState(false);
  const [resolvingPatch, setResolvingPatch] = useState(false);
  const [error, setError] = useState<ErrorEnvelope | null>(null);

  const sendingRef = useRef(false);
  const listenerReadyRef = useRef<Promise<void> | null>(null);
  const activeSessionIdRef = useRef<string | null>(null);
  activeSessionIdRef.current = state.activeSession?.id ?? null;

  // Subscribe once before any turn starts so early events are never missed.
  useEffect(() => {
    let active = true;
    let unlistenFn: (() => void) | null = null;

    const setupPromise = subscribeSessionEvents((event) => {
      if (!active) return;
      dispatch({ type: "APPLY_EVENT", event });
    })
      .then((unlisten) => {
        if (!active) {
          unlisten();
        } else {
          unlistenFn = unlisten;
        }
      })
      .catch(() => {
        // Non-Tauri unit test environments may mock IPC without event listener setup
      });

    listenerReadyRef.current = setupPromise;

    return () => {
      active = false;
      if (unlistenFn) {
        unlistenFn();
      }
    };
  }, []);

  const refreshSessions = useCallback(async (projectId?: string | null) => {
    setLoadingSessions(true);
    try {
      const target = projectId !== undefined ? projectId : null;
      const res = await sessionList(target ? { projectId: target } : undefined);
      dispatch({ type: "SET_SESSIONS", sessions: res.sessions });
    } catch (err) {
      setError(normalizeIpcError(err));
    } finally {
      setLoadingSessions(false);
    }
  }, []);

  // Refresh session history when the active project changes or on initial mount
  useEffect(() => {
    void refreshSessions(activeProjectId ?? null);
  }, [activeProjectId, refreshSessions]);

  // Recover from sequence gaps via authoritative SQLite snapshot refresh
  useEffect(() => {
    if (!state.sequenceGapDetected || !state.activeSession) return;
    const sessionId = state.activeSession.id;
    dispatch({ type: "CLEAR_SEQUENCE_GAP" });
    void sessionGet(sessionId)
      .then((snapshot) => {
        if (activeSessionIdRef.current === sessionId) {
          dispatch({ type: "LOAD_SNAPSHOT", snapshot });
        }
      })
      .catch((err) => setError(normalizeIpcError(err)));
  }, [state.sequenceGapDetected, state.activeSession]);

  const openSession = useCallback(async (sessionId: string) => {
    setLoadingSnapshot(true);
    setError(null);
    try {
      const snapshot = await sessionGet(sessionId);
      dispatch({ type: "LOAD_SNAPSHOT", snapshot });
      const [toolRuns, patches, commands] = await Promise.all([
        toolRunsList(sessionId).catch(() => []),
        patchList(sessionId).catch(() => []),
        commandList(sessionId).catch(() => []),
      ]);
      if (activeSessionIdRef.current === sessionId) {
        dispatch({ type: "SET_AGENT_RECORDS", toolRuns, patches, commands });
      }
      return snapshot;
    } catch (err) {
      setError(normalizeIpcError(err));
      return null;
    } finally {
      setLoadingSnapshot(false);
    }
  }, []);

  const startNewConversation = useCallback(() => {
    setError(null);
    dispatch({ type: "CLEAR_ACTIVE_SESSION" });
  }, []);

  const createAndSend = useCallback(
    async (params: {
      projectId: string;
      text: string;
      contextRefs?: ContextAttachmentInput[];
      mode: AgentMode;
      providerId: ProviderId;
      modelId: string;
    }): Promise<boolean> => {
      if (sendingRef.current) return false;
      const trimmed = params.text.trim();
      if (!trimmed) return false;

      sendingRef.current = true;
      setSubmitting(true);
      setError(null);

      try {
        if (listenerReadyRef.current) {
          await listenerReadyRef.current;
        }
        const snapshot = await sessionCreate({
          projectId: params.projectId,
          mode: params.mode,
          providerId: params.providerId,
          modelId: params.modelId,
        });
        dispatch({ type: "LOAD_SNAPSHOT", snapshot });

        const clientMessageId = createClientMessageId();
        const accepted = await sessionSendMessage({
          sessionId: snapshot.session.id,
          text: trimmed,
          ...(params.contextRefs && params.contextRefs.length > 0
            ? { contextRefs: params.contextRefs }
            : {}),
          mode: params.mode,
          providerId: params.providerId,
          modelId: params.modelId,
          clientMessageId,
        });
        dispatch({ type: "TURN_ACCEPTED", response: accepted });
        return true;
      } catch (err) {
        setError(normalizeIpcError(err));
        return false;
      } finally {
        sendingRef.current = false;
        setSubmitting(false);
      }
    },
    []
  );

  const sendMessage = useCallback(
    async (params: {
      text: string;
      contextRefs?: ContextAttachmentInput[];
      mode: AgentMode;
      providerId: ProviderId;
      modelId: string;
    }): Promise<boolean> => {
      const active = state.activeSession;
      if (!active || sendingRef.current || state.activeTurnId) return false;
      const trimmed = params.text.trim();
      if (!trimmed) return false;

      sendingRef.current = true;
      setSubmitting(true);
      setError(null);

      try {
        if (listenerReadyRef.current) {
          await listenerReadyRef.current;
        }
        const accepted = await sessionSendMessage({
          sessionId: active.id,
          text: trimmed,
          ...(params.contextRefs && params.contextRefs.length > 0
            ? { contextRefs: params.contextRefs }
            : {}),
          mode: params.mode,
          providerId: params.providerId,
          modelId: params.modelId,
          clientMessageId: createClientMessageId(),
        });
        dispatch({ type: "TURN_ACCEPTED", response: accepted });
        return true;
      } catch (err) {
        setError(normalizeIpcError(err));
        return false;
      } finally {
        sendingRef.current = false;
        setSubmitting(false);
      }
    },
    [state.activeSession, state.activeTurnId]
  );

  const cancelActiveTurn = useCallback(async () => {
    const active = state.activeSession;
    const turnId = state.activeTurnId;
    if (!active || !turnId || state.isCancelling) return;

    dispatch({ type: "SET_CANCELLING", cancelling: true });
    try {
      await sessionCancelTurn(active.id, turnId);
    } catch (err) {
      dispatch({ type: "SET_CANCELLING", cancelling: false });
      setError(normalizeIpcError(err));
    }
  }, [state.activeSession, state.activeTurnId, state.isCancelling]);

  const renameSession = useCallback(async (sessionId: string, title: string) => {
    setError(null);
    try {
      const summary = await sessionRename(sessionId, title);
      dispatch({ type: "UPSERT_SESSION_SUMMARY", summary });
      return true;
    } catch (err) {
      setError(normalizeIpcError(err));
      return false;
    }
  }, []);

  const deleteSession = useCallback(async (sessionId: string) => {
    setError(null);
    try {
      await sessionDelete(sessionId);
      dispatch({ type: "REMOVE_SESSION", sessionId });
      return true;
    } catch (err) {
      setError(normalizeIpcError(err));
      return false;
    }
  }, []);

  const changeMode = useCallback(
    async (mode: AgentMode) => {
      const active = state.activeSession;
      if (!active || state.activeTurnId) return;
      setError(null);
      try {
        const updated = await sessionSetMode(active.id, mode);
        dispatch({ type: "UPSERT_SESSION_SUMMARY", summary: updated });
      } catch (err) {
        setError(normalizeIpcError(err));
      }
    },
    [state.activeSession, state.activeTurnId]
  );

  const changeModel = useCallback(
    async (providerId: ProviderId, modelId: string) => {
      const active = state.activeSession;
      if (!active) return;
      setError(null);
      try {
        const updated = await sessionSetModel(active.id, providerId, modelId);
        dispatch({ type: "UPSERT_SESSION_SUMMARY", summary: updated });
      } catch (err) {
        setError(normalizeIpcError(err));
      }
    },
    [state.activeSession]
  );

  const clearError = useCallback(() => setError(null), []);

  const compactSession = useCallback(
    async (providerId?: ProviderId, modelId?: string) => {
      const active = state.activeSession;
      if (!active || state.activeTurnId || compacting) return null;
      setCompacting(true);
      setError(null);
      try {
        const res = await sessionCompact({
          sessionId: active.id,
          ...(providerId ? { providerId } : {}),
          ...(modelId ? { modelId } : {}),
        });
        dispatch({ type: "SET_COMPACT_SUMMARY", summary: res.summary });
        return res;
      } catch (err) {
        setError(normalizeIpcError(err));
        return null;
      } finally {
        setCompacting(false);
      }
    },
    [state.activeSession, state.activeTurnId, compacting]
  );

  const cancelCompaction = useCallback(async () => {
    const active = state.activeSession;
    if (!active || !compacting) return;
    try {
      await sessionCompactCancel(active.id);
    } catch (err) {
      setError(normalizeIpcError(err));
    }
  }, [state.activeSession, compacting]);

  const approvePatch = useCallback(async (approvalId: string, actionHash: string) => {
    setResolvingPatch(true);
    setError(null);
    try {
      const updated = await approvalResolve({
        approvalId,
        actionHash,
        decision: "approve",
      });
      dispatch({ type: "UPSERT_PATCH", patch: updated });
      return updated;
    } catch (err) {
      setError(normalizeIpcError(err));
      return null;
    } finally {
      setResolvingPatch(false);
    }
  }, []);

  const rejectPatch = useCallback(
    async (patchId: string, approvalId?: string, actionHash?: string) => {
      setResolvingPatch(true);
      setError(null);
      try {
        const updated =
          approvalId && actionHash
            ? await approvalResolve({ approvalId, actionHash, decision: "reject" })
            : await patchReject(patchId);
        dispatch({ type: "UPSERT_PATCH", patch: updated });
        return updated;
      } catch (err) {
        setError(normalizeIpcError(err));
        return null;
      } finally {
        setResolvingPatch(false);
      }
    },
    []
  );

  const requestRevertPatch = useCallback(async (patchId: string) => {
    setResolvingPatch(true);
    setError(null);
    try {
      const updated = await patchRevert({ patchId });
      dispatch({ type: "UPSERT_PATCH", patch: updated });
      return updated;
    } catch (err) {
      setError(normalizeIpcError(err));
      return null;
    } finally {
      setResolvingPatch(false);
    }
  }, []);

  const approveCommand = useCallback(async (approvalId: string, actionHash: string) => {
    setResolvingPatch(true);
    setError(null);
    try {
      const updated = await commandResolveApproval({
        approvalId,
        actionHash,
        decision: "approve",
      });
      dispatch({ type: "UPSERT_COMMAND", command: updated });
      return updated;
    } catch (err) {
      setError(normalizeIpcError(err));
      return null;
    } finally {
      setResolvingPatch(false);
    }
  }, []);

  const rejectCommand = useCallback(async (approvalId: string, actionHash: string) => {
    setResolvingPatch(true);
    setError(null);
    try {
      const updated = await commandResolveApproval({
        approvalId,
        actionHash,
        decision: "reject",
      });
      dispatch({ type: "UPSERT_COMMAND", command: updated });
      return updated;
    } catch (err) {
      setError(normalizeIpcError(err));
      return null;
    } finally {
      setResolvingPatch(false);
    }
  }, []);

  const cancelCommandRun = useCallback(async (toolRunId: string) => {
    try {
      await commandCancel(toolRunId);
    } catch (err) {
      setError(normalizeIpcError(err));
    }
  }, []);

  return {
    sessions: state.sessions,
    activeSession: state.activeSession,
    latestSummary: state.latestSummary,
    messages: state.messages,
    turns: state.turns,
    turnMeta: state.turnMeta,
    toolRuns: state.toolRuns,
    patches: state.patches,
    commands: state.commands,
    activeTurnId: state.activeTurnId,
    streamingMessageId: state.streamingMessageId,
    isStreaming: state.activeTurnId !== null,
    isCancelling: state.isCancelling,
    loadingSessions,
    loadingSnapshot,
    submitting,
    compacting,
    resolvingPatch,
    error,
    refreshSessions,
    openSession,
    startNewConversation,
    createAndSend,
    sendMessage,
    cancelActiveTurn,
    renameSession,
    deleteSession,
    changeMode,
    changeModel,
    compactSession,
    cancelCompaction,
    approvePatch,
    rejectPatch,
    requestRevertPatch,
    approveCommand,
    rejectCommand,
    cancelCommandRun,
    clearError,
  };
}
