import { useEffect, useState } from "react";
import { useContextState } from "../../state/useContextState";
import type { TurnRuntimeMeta } from "../../state/sessionReducer";
import type {
  AgentMode,
  CommandExecutionRecord,
  ContextAttachmentInput,
  ErrorEnvelope,
  GitStatusSummary,
  MessageRecord,
  ModelInfo,
  PatchRecord,
  ProjectSummary,
  ProviderCatalogueResponse,
  ProviderConfigSummary,
  ProviderId,
  SessionSummary,
  SessionSummaryRecord,
  ToolRunRecord,
  TurnRecord,
} from "../../types/ipc";
import { extractSlashCommandQuery, type SlashCommandId } from "../command-palette/commandRegistry";
import { SlashCommandPopover } from "../command-palette/SlashCommandPopover";
import { PromptComposer } from "../composer/PromptComposer";
import { ContextPicker } from "../context/ContextPicker";
import { ContextPreviewDialog } from "../context/ContextPreviewDialog";
import { WorkspaceMetadataBar } from "../home/WorkspaceMetadataBar";
import { ConversationHeader } from "./ConversationHeader";
import { ConversationTimeline } from "./ConversationTimeline";

interface ConversationScreenProps {
  session: SessionSummary;
  latestSummary?: SessionSummaryRecord | null;
  messages: MessageRecord[];
  turns: TurnRecord[];
  turnMeta: Record<string, TurnRuntimeMeta>;
  toolRuns?: ToolRunRecord[];
  patches?: PatchRecord[];
  commands?: CommandExecutionRecord[];
  resolvingPatch?: boolean;
  resolvingCommand?: boolean;
  streamingMessageId: string | null;
  isStreaming: boolean;
  isCancelling: boolean;
  compacting?: boolean;
  loadingSnapshot: boolean;
  error: ErrorEnvelope | null;
  activeProject: ProjectSummary | null;
  gitStatus: GitStatusSummary | null;
  recentProjects: ProjectSummary[];
  workspaceLoading: boolean;
  gitRefreshing: boolean;
  accessibilityWarning: string | null;
  providers: ProviderConfigSummary[];
  selectedProvider: ProviderId;
  selectedModelId: string;
  models: ModelInfo[];
  catalogueMeta: Omit<ProviderCatalogueResponse, "models"> | null;
  loadingProviders: boolean;
  loadingModels: boolean;
  refreshingModels: boolean;
  onModeChange: (mode: AgentMode) => void;
  onProviderChange: (providerId: ProviderId) => void;
  onModelChange: (modelId: string) => void;
  onRefreshModels: () => void;
  onOpenSettings: (providerId?: ProviderId) => void;
  onOpenFolderPicker: () => void;
  onSelectRecentProject: (canonicalPath: string) => void;
  onRefreshGit: () => void;
  onCloseProject: () => void;
  onToggleHistory: () => void;
  onNewConversation: () => void;
  onGoHome: () => void;
  onOpenCommandPalette?: () => void;
  onOpenPatchHistory?: () => void;
  onOpenCommandHistory?: () => void;
  onExecuteSlashCommand?: (commandId: SlashCommandId) => void;
  onApprovePatch?: (approvalId: string, actionHash: string) => void;
  onRejectPatch?: (patchId: string, approvalId?: string, actionHash?: string) => void;
  onRequestRevertPatch?: (patchId: string) => void;
  onApproveCommand?: (approvalId: string, actionHash: string) => void;
  onRejectCommand?: (approvalId: string, actionHash: string) => void;
  onCancelCommand?: (toolRunId: string) => void;
  modelOpenSignal?: number;
  commandFeedback?: string | null;
  onClearCommandFeedback?: () => void;
  onSendMessage: (text: string, contextRefs?: ContextAttachmentInput[]) => Promise<boolean>;
  onStopGeneration: () => void;
  onClearError: () => void;
}

export function ConversationScreen({
  session,
  latestSummary = null,
  messages,
  turns,
  turnMeta,
  toolRuns = [],
  patches = [],
  commands = [],
  resolvingPatch = false,
  resolvingCommand = false,
  streamingMessageId,
  isStreaming,
  isCancelling,
  compacting = false,
  loadingSnapshot,
  error,
  activeProject,
  gitStatus,
  recentProjects,
  workspaceLoading,
  gitRefreshing,
  accessibilityWarning,
  providers,
  selectedProvider,
  selectedModelId,
  models,
  catalogueMeta,
  loadingProviders,
  loadingModels,
  refreshingModels,
  onModeChange,
  onProviderChange,
  onModelChange,
  onRefreshModels,
  onOpenSettings,
  onOpenFolderPicker,
  onSelectRecentProject,
  onRefreshGit,
  onCloseProject,
  onToggleHistory,
  onNewConversation,
  onGoHome,
  onOpenCommandPalette,
  onOpenPatchHistory,
  onOpenCommandHistory,
  onExecuteSlashCommand,
  onApprovePatch,
  onRejectPatch,
  onRequestRevertPatch,
  onApproveCommand,
  onRejectCommand,
  onCancelCommand,
  modelOpenSignal = 0,
  commandFeedback = null,
  onClearCommandFeedback,
  onSendMessage,
  onStopGeneration,
  onClearError,
}: ConversationScreenProps) {
  const [draft, setDraft] = useState("");
  const [notice, setNotice] = useState<string | null>(null);
  const [dismissedSlashFor, setDismissedSlashFor] = useState<string | null>(null);
  const [localModelSignal, setLocalModelSignal] = useState(0);

  const slashQuery = extractSlashCommandQuery(draft);
  const slashOpen = slashQuery !== null && dismissedSlashFor !== draft;

  const contextState = useContextState({
    activeProjectId: activeProject?.id ?? session.project_id,
    mode: session.mode,
    providerId: selectedProvider,
    modelId: selectedModelId,
    sessionId: session.id,
    promptText: draft,
  });

  const activeProviderConfig = providers.find((p) => p.provider_id === selectedProvider) ?? null;
  const needsCredentialSetup =
    activeProviderConfig !== null &&
    activeProviderConfig.capabilities.requires_credential &&
    !activeProviderConfig.has_credential;

  const latestTurn = turns.length > 0 ? (turns[turns.length - 1] ?? null) : null;

  // Escape stops an active streaming response when no popover/modal handles it
  useEffect(() => {
    if (!isStreaming) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented) {
        onStopGeneration();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isStreaming, onStopGeneration]);

  const handleSubmit = () => {
    const trimmed = draft.trim();
    if (!trimmed || isStreaming) return;
    if (needsCredentialSetup && activeProviderConfig) {
      setNotice(
        `No API key configured for ${activeProviderConfig.display_name}. Open Provider Settings to add your key.`
      );
      return;
    }
    setNotice(null);
    const refs = contextState.toAttachmentInputs();
    void onSendMessage(trimmed, refs.length > 0 ? refs : undefined).then((ok) => {
      if (ok) {
        setDraft("");
        contextState.clearAttachments();
      }
    });
  };

  const handleShortcutHint = (trigger: "/" | "@") => {
    if (trigger === "@") {
      setNotice(null);
      contextState.setPickerOpen(true);
      return;
    }
    setNotice(null);
    setDismissedSlashFor(null);
    if (!draft.startsWith("/")) {
      setDraft("/");
    }
  };

  const handleSelectSlashCommand = (commandId: SlashCommandId) => {
    setDraft("");
    setDismissedSlashFor(null);
    if (onExecuteSlashCommand) {
      onExecuteSlashCommand(commandId);
      return;
    }
    if (commandId === "plan") {
      onModeChange("plan");
    } else if (commandId === "build") {
      onModeChange("build");
    } else if (commandId === "model") {
      setLocalModelSignal((n) => n + 1);
    }
  };

  const canSubmit =
    draft.trim().length > 0 &&
    !isStreaming &&
    !loadingSnapshot &&
    !(contextState.preview?.budget.exceeds_budget ?? false);

  return (
    <main className="arp-conv-screen">
      <ConversationHeader
        session={session}
        isStreaming={isStreaming}
        latestTurn={latestTurn}
        providerStatus={activeProviderConfig?.validation_status ?? "not_configured"}
        onToggleHistory={onToggleHistory}
        onNewConversation={onNewConversation}
        onOpenSettings={() => onOpenSettings(selectedProvider)}
        {...(onOpenCommandPalette ? { onOpenCommandPalette } : {})}
        patchCount={patches.length}
        {...(onOpenPatchHistory ? { onOpenPatchHistory } : {})}
        commandCount={commands.length}
        {...(onOpenCommandHistory ? { onOpenCommandHistory } : {})}
        onGoHome={onGoHome}
      />

      <ConversationTimeline
        messages={messages}
        turns={turns}
        turnMeta={turnMeta}
        streamingMessageId={streamingMessageId}
        latestSummary={latestSummary}
        mode={session.mode}
        toolRuns={toolRuns}
        patches={patches}
        commands={commands}
        resolvingPatch={resolvingPatch}
        resolvingCommand={resolvingCommand}
        {...(onApprovePatch ? { onApprovePatch } : {})}
        {...(onRejectPatch ? { onRejectPatch } : {})}
        {...(onRequestRevertPatch ? { onRequestRevertPatch } : {})}
        {...(onApproveCommand ? { onApproveCommand } : {})}
        {...(onRejectCommand ? { onRejectCommand } : {})}
        {...(onCancelCommand ? { onCancelCommand } : {})}
        loading={loadingSnapshot}
      />

      <div className="arp-conv-composer-dock">
        <div className="arp-conv-composer-inner">
          {error && (
            <div className="arp-home-alert arp-home-alert--error arp-conv-alert" role="alert">
              <span>
                {error.code}: {error.message}
              </span>
              <button type="button" className="arp-alert-dismiss" onClick={onClearError}>
                Dismiss
              </button>
            </div>
          )}

          {(notice || commandFeedback) && !error && (
            <div className="arp-home-alert arp-home-alert--info arp-conv-alert" role="status">
              <span>{commandFeedback ?? notice}</span>
              <div className="arp-alert-actions">
                {needsCredentialSetup && (
                  <button
                    type="button"
                    className="arp-inline-link-btn"
                    onClick={() => onOpenSettings(selectedProvider)}
                  >
                    Open Provider Settings
                  </button>
                )}
                <button
                  type="button"
                  className="arp-alert-dismiss"
                  onClick={() => {
                    setNotice(null);
                    onClearCommandFeedback?.();
                  }}
                >
                  Dismiss
                </button>
              </div>
            </div>
          )}

          <PromptComposer
            variant="conversation"
            prompt={draft}
            onPromptChange={(next) => {
              setDraft(next);
              if (notice) setNotice(null);
            }}
            mode={session.mode}
            onModeChange={onModeChange}
            provider={selectedProvider}
            providers={providers}
            onProviderChange={(pid) => {
              setNotice(null);
              onProviderChange(pid);
            }}
            modelId={selectedModelId}
            models={models}
            catalogueMeta={catalogueMeta}
            hasCredential={activeProviderConfig?.has_credential ?? false}
            isTestOnly={activeProviderConfig?.capabilities.is_test_only ?? false}
            loadingProviders={loadingProviders}
            loadingModels={loadingModels}
            refreshingModels={refreshingModels}
            onModelChange={(mid) => {
              setNotice(null);
              onModelChange(mid);
            }}
            onRefreshModels={onRefreshModels}
            onOpenProviderSettings={onOpenSettings}
            contextChips={contextState.attachments.map((a) => ({
              id: a.id,
              label: a.relativePath,
              kind: a.kind,
              ...(a.warning ? { warning: a.warning } : {}),
              ...(a.excludedReason ? { excludedReason: a.excludedReason } : {}),
            }))}
            contextBudget={contextState.preview?.budget ?? null}
            onRemoveChip={contextState.removeAttachment}
            onOpenContextPreview={() => contextState.setPreviewOpen(true)}
            onAddContextClick={() => {
              setNotice(null);
              contextState.setPickerOpen((prev) => !prev);
            }}
            renderContextPicker={(anchorRef) => (
              <ContextPicker
                open={contextState.pickerOpen}
                triggerRef={anchorRef}
                hasWorkspace={Boolean(activeProject)}
                query={contextState.query}
                results={contextState.results}
                truncated={contextState.truncatedResults}
                searching={contextState.searching}
                error={contextState.searchError}
                selectedPaths={new Set(contextState.attachments.map((a) => a.id))}
                onQueryChange={contextState.setQuery}
                onSelectItem={(item) => {
                  if (contextState.addAttachment(item)) {
                    contextState.setPickerOpen(false);
                    contextState.setQuery("");
                    setDraft((prev) => (prev.endsWith("@") ? prev.slice(0, -1) : prev));
                  }
                }}
                onClose={() => contextState.setPickerOpen(false)}
              />
            )}
            renderSlashPopover={(anchorRef) => (
              <SlashCommandPopover
                open={slashOpen}
                triggerRef={anchorRef}
                query={slashQuery ?? ""}
                availabilityCtx={{
                  hasProject: Boolean(activeProject),
                  hasSession: true,
                  messageCount: messages.length,
                  isStreaming,
                  compacting,
                }}
                onSelectCommand={handleSelectSlashCommand}
                onClose={() => setDismissedSlashFor(draft)}
              />
            )}
            modelOpenSignal={modelOpenSignal + localModelSignal}
            onTriggerShortcutHint={handleShortcutHint}
            onSubmit={handleSubmit}
            onStop={onStopGeneration}
            canSubmit={canSubmit}
            isStreaming={isStreaming}
            isCancelling={isCancelling}
          />

          <WorkspaceMetadataBar
            activeProject={activeProject}
            gitStatus={gitStatus}
            recentProjects={recentProjects}
            loading={workspaceLoading}
            gitRefreshing={gitRefreshing}
            accessibilityWarning={accessibilityWarning}
            onOpenFolderPicker={onOpenFolderPicker}
            onSelectRecent={onSelectRecentProject}
            onRefreshGit={onRefreshGit}
            onCloseProject={onCloseProject}
          />
        </div>
      </div>
      <ContextPreviewDialog
        open={contextState.previewOpen}
        preview={contextState.preview}
        providerId={selectedProvider}
        modelId={selectedModelId}
        loading={contextState.resolving}
        onClose={() => contextState.setPreviewOpen(false)}
        onRemoveSource={(sourceRef) => {
          const target = contextState.attachments.find((a) => a.relativePath === sourceRef);
          if (target) contextState.removeAttachment(target.id);
        }}
      />
    </main>
  );
}
