import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import { ErrorBoundary } from "./components/ui";
import type { SlashCommandId } from "./features/command-palette/commandRegistry";
import { ConversationScreen } from "./features/conversation/ConversationScreen";
import { HomeScreen } from "./features/home/HomeScreen";
import { contextSearch, diffGet, normalizeIpcError } from "./ipc";
import { useProviderState } from "./state/useProviderState";
import { useSessionState } from "./state/useSessionState";
import { useWorkspaceState } from "./state/useWorkspaceState";
import type {
  AgentMode,
  ContextSearchItem,
  ErrorEnvelope,
  GitDiffResponse,
  ProviderId,
} from "./types/ipc";

const CommandPalette = lazy(() =>
  import("./features/command-palette/CommandPalette").then((m) => ({ default: m.CommandPalette }))
);
const GitDiffDialog = lazy(() =>
  import("./features/diff/GitDiffDialog").then((m) => ({ default: m.GitDiffDialog }))
);
const CompactionDialog = lazy(() =>
  import("./features/conversation/CompactionDialog").then((m) => ({ default: m.CompactionDialog }))
);
const PatchHistoryDialog = lazy(() =>
  import("./features/conversation/PatchHistoryDialog").then((m) => ({
    default: m.PatchHistoryDialog,
  }))
);
const CommandHistoryDialog = lazy(() =>
  import("./features/conversation/CommandHistoryDialog").then((m) => ({
    default: m.CommandHistoryDialog,
  }))
);
const SessionHistory = lazy(() =>
  import("./features/conversation/SessionHistory").then((m) => ({ default: m.SessionHistory }))
);
const ProviderSettingsDialog = lazy(() =>
  import("./features/providers/ProviderSettingsDialog").then((m) => ({
    default: m.ProviderSettingsDialog,
  }))
);
const FoundationDiagnosticsModal = lazy(() =>
  import("./features/diagnostics/FoundationDiagnosticsModal").then((m) => ({
    default: m.FoundationDiagnosticsModal,
  }))
);

function AppShell() {
  const workspace = useWorkspaceState();
  const providerState = useProviderState();
  const sessionState = useSessionState(workspace.activeProject?.id ?? null);

  const [homeMode, setHomeMode] = useState<AgentMode>("build");
  const [diagnosticsOpen, setDiagnosticsOpen] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(true);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsInitialProvider, setSettingsInitialProvider] = useState<ProviderId>("anthropic");

  // Slice 6: Command Palette, Slash Commands, /model signal, /diff, /compact
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [modelOpenSignal, setModelOpenSignal] = useState(0);
  const [diffOpen, setDiffOpen] = useState(false);
  const [diffData, setDiffData] = useState<GitDiffResponse | null>(null);
  const [diffLoading, setDiffLoading] = useState(false);
  const [diffError, setDiffError] = useState<ErrorEnvelope | null>(null);
  const [compactOpen, setCompactOpen] = useState(false);
  const [compactError, setCompactError] = useState<ErrorEnvelope | null>(null);
  const [patchHistoryOpen, setPatchHistoryOpen] = useState(false);
  const [commandHistoryOpen, setCommandHistoryOpen] = useState(false);
  const [commandFeedback, setCommandFeedback] = useState<string | null>(null);

  // Command Palette "Project Context (@)" tab search state
  const [paletteCtxQuery, setPaletteCtxQuery] = useState("");
  const [paletteCtxResults, setPaletteCtxResults] = useState<ContextSearchItem[]>([]);
  const [paletteCtxSearching, setPaletteCtxSearching] = useState(false);
  const [paletteCtxError, setPaletteCtxError] = useState<ErrorEnvelope | null>(null);
  const paletteCtxReqRef = useRef(0);

  const openSettingsFor = useCallback(
    (providerId?: ProviderId) => {
      setSettingsInitialProvider(providerId ?? providerState.selectedProvider);
      providerState.clearError();
      setSettingsOpen(true);
    },
    [providerState]
  );

  const loadGitDiff = useCallback(async () => {
    const project = workspace.activeProject;
    if (!project) {
      setDiffError({
        code: "invalid_input",
        message: "Select a local project folder before inspecting /diff.",
        correlation_id: "diff-no-project",
        retryable: false,
      });
      setDiffData(null);
      return;
    }
    setDiffLoading(true);
    setDiffError(null);
    try {
      const res = await diffGet({ projectId: project.id });
      setDiffData(res);
    } catch (err) {
      setDiffError(normalizeIpcError(err));
    } finally {
      setDiffLoading(false);
    }
  }, [workspace.activeProject]);

  const executeSlashCommand = useCallback(
    (commandId: SlashCommandId) => {
      setCommandFeedback(null);
      switch (commandId) {
        case "plan": {
          if (sessionState.activeSession) {
            if (sessionState.isStreaming) {
              setCommandFeedback("Stop or finish the active turn before switching to Plan mode.");
              return;
            }
            void sessionState.changeMode("plan");
            setCommandFeedback("Switched session mode to Plan (read-only).");
          } else {
            setHomeMode("plan");
          }
          break;
        }
        case "build": {
          if (sessionState.activeSession) {
            if (sessionState.isStreaming) {
              setCommandFeedback("Stop or finish the active turn before switching to Build mode.");
              return;
            }
            void sessionState.changeMode("build");
            setCommandFeedback("Switched session mode to Build.");
          } else {
            setHomeMode("build");
          }
          break;
        }
        case "model": {
          setModelOpenSignal((n) => n + 1);
          break;
        }
        case "diff": {
          if (!workspace.activeProject) {
            setCommandFeedback("Open a local project folder to inspect /diff.");
            return;
          }
          setDiffOpen(true);
          void loadGitDiff();
          break;
        }
        case "compact": {
          if (!sessionState.activeSession || sessionState.messages.length === 0) {
            setCommandFeedback("Start a conversation with messages before running /compact.");
            return;
          }
          if (sessionState.isStreaming) {
            setCommandFeedback("Wait for or stop the active turn before compacting.");
            return;
          }
          setCompactError(null);
          setCompactOpen(true);
          break;
        }
      }
    },
    [sessionState, workspace.activeProject, loadGitDiff]
  );

  // Centralized global keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (
        (import.meta as unknown as { env?: { DEV?: boolean } }).env?.DEV &&
        event.ctrlKey &&
        event.shiftKey &&
        event.key.toLowerCase() === "d"
      ) {
        event.preventDefault();
        setDiagnosticsOpen((prev) => !prev);
        return;
      }

      // Pressing '/' or '\' outside an input/textarea directly opens the search bar
      const targetEl = event.target as HTMLElement | null;
      const inEditable =
        targetEl !== null &&
        (targetEl.tagName === "INPUT" ||
          targetEl.tagName === "TEXTAREA" ||
          targetEl.tagName === "SELECT" ||
          targetEl.isContentEditable);

      if (
        !inEditable &&
        !event.ctrlKey &&
        !event.metaKey &&
        !event.altKey &&
        (event.key === "/" || event.key === "\\")
      ) {
        event.preventDefault();
        setPaletteOpen(true);
        return;
      }

      const mod = event.ctrlKey || event.metaKey;
      if (!mod || event.altKey) return;

      const key = event.key.toLowerCase();
      if (key === "k") {
        event.preventDefault();
        setPaletteOpen((prev) => !prev);
        return;
      }

      // Secondary command shortcuts only fire when no modal/palette overlay is open
      const overlayOpen = paletteOpen || diffOpen || compactOpen || settingsOpen || diagnosticsOpen;
      if (overlayOpen) return;

      if (key === "b" && !sessionState.isStreaming) {
        event.preventDefault();
        const currentMode = sessionState.activeSession?.mode ?? homeMode;
        executeSlashCommand(currentMode === "plan" ? "build" : "plan");
      } else if (key === "m") {
        event.preventDefault();
        executeSlashCommand("model");
      } else if (key === "d" && !event.shiftKey && workspace.activeProject) {
        event.preventDefault();
        executeSlashCommand("diff");
      } else if (
        key === "l" &&
        sessionState.activeSession &&
        sessionState.messages.length > 0 &&
        !sessionState.isStreaming
      ) {
        event.preventDefault();
        executeSlashCommand("compact");
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    paletteOpen,
    diffOpen,
    compactOpen,
    settingsOpen,
    historyOpen,
    diagnosticsOpen,
    sessionState.isStreaming,
    sessionState.activeSession,
    sessionState.messages.length,
    homeMode,
    workspace.activeProject,
    executeSlashCommand,
  ]);

  // Workspace search for Command Palette Project Context (@) tab
  useEffect(() => {
    if (!paletteOpen || !workspace.activeProject) {
      setPaletteCtxResults([]);
      setPaletteCtxError(null);
      return;
    }
    const reqId = ++paletteCtxReqRef.current;
    const projectId = workspace.activeProject.id;
    setPaletteCtxSearching(true);
    const timer = setTimeout(() => {
      void contextSearch({
        projectId,
        query: paletteCtxQuery,
        limit: 40,
      })
        .then((res) => {
          if (paletteCtxReqRef.current !== reqId) return;
          setPaletteCtxResults(res.items);
          setPaletteCtxError(null);
        })
        .catch((err: unknown) => {
          if (paletteCtxReqRef.current !== reqId) return;
          setPaletteCtxError(normalizeIpcError(err));
        })
        .finally(() => {
          if (paletteCtxReqRef.current === reqId) {
            setPaletteCtxSearching(false);
          }
        });
    }, 90);
    return () => clearTimeout(timer);
  }, [paletteOpen, paletteCtxQuery, workspace.activeProject]);

  const handleConversationProviderChange = (nextProvider: ProviderId) => {
    providerState.clearError();
    void providerState.selectProvider(nextProvider);
    const nextModel =
      providerState.selectedModelsByProvider[nextProvider] ?? providerState.selectedModelId;
    if (sessionState.activeSession && nextModel) {
      void sessionState.changeModel(nextProvider, nextModel);
    }
  };

  const handleConversationModelChange = (nextModelId: string) => {
    void providerState.selectModel(nextModelId);
    if (sessionState.activeSession) {
      void sessionState.changeModel(providerState.selectedProvider, nextModelId);
    }
  };

  const activeProviderConfig =
    providerState.providers.find((p) => p.provider_id === providerState.selectedProvider) ?? null;

  return (
    <>
      {sessionState.activeSession ? (
        <ConversationScreen
          session={sessionState.activeSession}
          latestSummary={sessionState.latestSummary}
          messages={sessionState.messages}
          turns={sessionState.turns}
          turnMeta={sessionState.turnMeta}
          toolRuns={sessionState.toolRuns}
          patches={sessionState.patches}
          resolvingPatch={sessionState.resolvingPatch}
          streamingMessageId={sessionState.streamingMessageId}
          isStreaming={sessionState.isStreaming}
          isCancelling={sessionState.isCancelling}
          compacting={sessionState.compacting}
          loadingSnapshot={sessionState.loadingSnapshot}
          error={sessionState.error}
          activeProject={workspace.activeProject}
          gitStatus={workspace.gitStatus}
          recentProjects={workspace.recentProjects}
          workspaceLoading={workspace.loading}
          gitRefreshing={workspace.gitRefreshing}
          accessibilityWarning={workspace.accessibilityWarning}
          providers={providerState.providers}
          selectedProvider={providerState.selectedProvider}
          selectedModelId={providerState.selectedModelId}
          models={providerState.models}
          catalogueMeta={providerState.catalogueMeta}
          loadingProviders={providerState.loadingProviders}
          loadingModels={providerState.loadingModels}
          refreshingModels={providerState.refreshingModels}
          onModeChange={(nextMode) => void sessionState.changeMode(nextMode)}
          onProviderChange={handleConversationProviderChange}
          onModelChange={handleConversationModelChange}
          onRefreshModels={() => void providerState.refreshModels(providerState.selectedProvider)}
          onOpenSettings={openSettingsFor}
          onOpenFolderPicker={() => {
            workspace.clearError();
            void workspace.openViaPicker();
          }}
          onSelectRecentProject={(canonicalPath) => {
            workspace.clearError();
            void workspace.openPath(canonicalPath);
          }}
          onRefreshGit={() => void workspace.refreshGitStatus()}
          onCloseProject={() => void workspace.closeActiveProject()}
          onToggleHistory={() => {
            void sessionState.refreshSessions(workspace.activeProject?.id ?? null);
            setHistoryOpen((prev) => !prev);
          }}
          onNewConversation={sessionState.startNewConversation}
          onGoHome={sessionState.startNewConversation}
          onOpenCommandPalette={() => setPaletteOpen(true)}
          onOpenPatchHistory={() => setPatchHistoryOpen(true)}
          onOpenCommandHistory={() => setCommandHistoryOpen(true)}
          onExecuteSlashCommand={executeSlashCommand}
          commands={sessionState.commands}
          resolvingCommand={sessionState.resolvingPatch}
          onApprovePatch={(aid, hash) => void sessionState.approvePatch(aid, hash)}
          onRejectPatch={(pid, aid, hash) => void sessionState.rejectPatch(pid, aid, hash)}
          onRequestRevertPatch={(pid) => void sessionState.requestRevertPatch(pid)}
          onApproveCommand={(aid, hash) => void sessionState.approveCommand(aid, hash)}
          onRejectCommand={(aid, hash) => void sessionState.rejectCommand(aid, hash)}
          onCancelCommand={(tid) => void sessionState.cancelCommandRun(tid)}
          modelOpenSignal={modelOpenSignal}
          commandFeedback={commandFeedback}
          onClearCommandFeedback={() => setCommandFeedback(null)}
          onSendMessage={(text, contextRefs) =>
            sessionState.sendMessage({
              text,
              ...(contextRefs && contextRefs.length > 0 ? { contextRefs } : {}),
              mode: sessionState.activeSession!.mode,
              providerId: providerState.selectedProvider,
              modelId: providerState.selectedModelId,
            })
          }
          onStopGeneration={() => void sessionState.cancelActiveTurn()}
          onClearError={sessionState.clearError}
        />
      ) : (
        <HomeScreen
          workspaceOverride={workspace}
          providerOverride={providerState}
          sessionHistoryCount={sessionState.sessions.length}
          sessionError={sessionState.error}
          onClearSessionError={sessionState.clearError}
          submitting={sessionState.submitting}
          modeOverride={homeMode}
          onModeChangeOverride={setHomeMode}
          modelOpenSignal={modelOpenSignal}
          onOpenCommandPalette={() => setPaletteOpen(true)}
          onExecuteSlashCommand={executeSlashCommand}
          onToggleHistory={() => {
            void sessionState.refreshSessions(workspace.activeProject?.id ?? null);
            setHistoryOpen((prev) => !prev);
          }}
          onOpenSettingsExternal={openSettingsFor}
          onStartConversation={sessionState.createAndSend}
        />
      )}

      <Suspense fallback={null}>
        {paletteOpen && (
          <CommandPalette
            open={paletteOpen}
            availabilityCtx={{
              hasProject: Boolean(workspace.activeProject),
              hasSession: Boolean(sessionState.activeSession),
              messageCount: sessionState.messages.length,
              isStreaming: sessionState.isStreaming,
              compacting: sessionState.compacting,
            }}
            activeProject={workspace.activeProject}
            gitStatus={workspace.gitStatus}
            contextQuery={paletteCtxQuery}
            contextResults={paletteCtxResults}
            contextSearching={paletteCtxSearching}
            contextError={paletteCtxError}
            selectedContextPaths={new Set()}
            onContextQueryChange={setPaletteCtxQuery}
            onSelectContextItem={(entry) => {
              setPaletteOpen(false);
              setCommandFeedback(
                `Selected ${entry.relative_path}. Use @ in the composer to attach workspace context.`
              );
            }}
            onExecuteCommand={executeSlashCommand}
            onClose={() => setPaletteOpen(false)}
          />
        )}

        {diffOpen && (
          <GitDiffDialog
            open={diffOpen}
            diff={diffData}
            loading={diffLoading}
            error={diffError}
            onRefresh={() => void loadGitDiff()}
            onClose={() => setDiffOpen(false)}
          />
        )}

        {compactOpen && sessionState.activeSession && (
          <CompactionDialog
            open={compactOpen}
            messageCount={sessionState.messages.length}
            providerId={providerState.selectedProvider}
            providerName={activeProviderConfig?.display_name ?? providerState.selectedProvider}
            modelId={providerState.selectedModelId}
            latestSummary={sessionState.latestSummary}
            compacting={sessionState.compacting}
            error={compactError}
            onConfirm={() => {
              setCompactError(null);
              void sessionState
                .compactSession(providerState.selectedProvider, providerState.selectedModelId)
                .then((res) => {
                  if (res) {
                    setCompactOpen(false);
                    setCommandFeedback(
                      `Conversation compacted through message #${res.summary.covered_until_sequence}.`
                    );
                  } else {
                    setCompactError(
                      sessionState.error ?? {
                        code: "internal_error",
                        message: "Compaction failed or was cancelled.",
                        correlation_id: "compact-failed",
                        retryable: true,
                      }
                    );
                  }
                });
            }}
            onCancel={() => void sessionState.cancelCompaction()}
            onClose={() => {
              if (!sessionState.compacting) {
                setCompactOpen(false);
              }
            }}
          />
        )}

        {patchHistoryOpen && sessionState.activeSession && (
          <PatchHistoryDialog
            open={patchHistoryOpen}
            patches={sessionState.patches}
            mode={sessionState.activeSession.mode}
            resolving={sessionState.resolvingPatch}
            onApprove={(aid, hash) => void sessionState.approvePatch(aid, hash)}
            onReject={(pid, aid, hash) => void sessionState.rejectPatch(pid, aid, hash)}
            onRequestRevert={(pid) => void sessionState.requestRevertPatch(pid)}
            onClose={() => setPatchHistoryOpen(false)}
          />
        )}

        {commandHistoryOpen && sessionState.activeSession && (
          <CommandHistoryDialog
            open={commandHistoryOpen}
            commands={sessionState.commands}
            mode={sessionState.activeSession.mode}
            resolving={sessionState.resolvingPatch}
            onApprove={(aid, hash) => void sessionState.approveCommand(aid, hash)}
            onReject={(aid, hash) => void sessionState.rejectCommand(aid, hash)}
            onCancel={(tid) => void sessionState.cancelCommandRun(tid)}
            onClose={() => setCommandHistoryOpen(false)}
          />
        )}

        {historyOpen && (
          <SessionHistory
            open={historyOpen}
            sessions={sessionState.sessions}
            activeSessionId={sessionState.activeSession?.id ?? null}
            loading={sessionState.loadingSessions}
            onClose={() => setHistoryOpen(false)}
            onSelectSession={(sid) => void sessionState.openSession(sid)}
            onNewConversation={sessionState.startNewConversation}
            onRenameSession={sessionState.renameSession}
            onDeleteSession={sessionState.deleteSession}
          />
        )}

        {settingsOpen && (
          <ProviderSettingsDialog
            open={settingsOpen}
            initialProvider={settingsInitialProvider}
            providers={providerState.providers}
            credentialStoreBackend={providerState.credentialStoreBackend}
            selectedModelByProvider={providerState.selectedModelsByProvider}
            activeProviderModels={providerState.models}
            activeCatalogueMeta={providerState.catalogueMeta}
            savingProvider={providerState.savingProvider}
            testingProvider={providerState.testingProvider}
            deletingProvider={providerState.deletingProvider}
            refreshingModels={providerState.refreshingModels}
            error={providerState.error}
            onClose={() => setSettingsOpen(false)}
            onSelectProvider={(pid) => void providerState.selectProvider(pid)}
            onSaveCredential={providerState.saveCredential}
            onDeleteCredential={providerState.deleteCredential}
            onTestConnection={providerState.testConnection}
            onRefreshModels={(pid) => providerState.refreshModels(pid)}
            onClearError={providerState.clearError}
          />
        )}

        {diagnosticsOpen && (
          <FoundationDiagnosticsModal
            open={diagnosticsOpen}
            onClose={() => setDiagnosticsOpen(false)}
          />
        )}
      </Suspense>
    </>
  );
}

export function App() {
  return (
    <ErrorBoundary>
      <AppShell />
    </ErrorBoundary>
  );
}

export default App;
