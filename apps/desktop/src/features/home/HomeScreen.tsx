import { useState } from "react";
import { IconHistory, IconSearch, IconSettings } from "../../components/ui/Icons";
import { useContextState } from "../../state/useContextState";
import { useProviderState } from "../../state/useProviderState";
import { useWorkspaceState } from "../../state/useWorkspaceState";
import type { AgentMode, ContextAttachmentInput, ErrorEnvelope, ProviderId } from "../../types/ipc";
import { extractSlashCommandQuery, type SlashCommandId } from "../command-palette/commandRegistry";
import { SlashCommandPopover } from "../command-palette/SlashCommandPopover";
import { PromptComposer } from "../composer/PromptComposer";
import { ContextPicker } from "../context/ContextPicker";
import { ContextPreviewDialog } from "../context/ContextPreviewDialog";
import { ProviderSettingsDialog } from "../providers/ProviderSettingsDialog";
import { getConnectionMeta } from "../providers/providerStatusMeta";
import { BrandWordmark } from "./BrandWordmark";
import { WorkspaceMetadataBar } from "./WorkspaceMetadataBar";

interface HomeScreenProps {
  onStartConversation?: (params: {
    projectId: string;
    text: string;
    contextRefs?: ContextAttachmentInput[];
    mode: AgentMode;
    providerId: ProviderId;
    modelId: string;
  }) => Promise<boolean>;
  sessionHistoryCount?: number;
  onToggleHistory?: () => void;
  sessionError?: ErrorEnvelope | null;
  onClearSessionError?: () => void;
  submitting?: boolean;
  workspaceOverride?: ReturnType<typeof useWorkspaceState>;
  providerOverride?: ReturnType<typeof useProviderState>;
  onOpenSettingsExternal?: (providerId: ProviderId) => void;
  modeOverride?: AgentMode;
  onModeChangeOverride?: (mode: AgentMode) => void;
  modelOpenSignal?: number;
  onOpenCommandPalette?: () => void;
  onExecuteSlashCommand?: (commandId: SlashCommandId) => void;
}

export function HomeScreen(props: HomeScreenProps = {}) {
  const internalWorkspace = useWorkspaceState();
  const internalProvider = useProviderState();

  const workspace = props.workspaceOverride ?? internalWorkspace;
  const providerState = props.providerOverride ?? internalProvider;

  const {
    activeProject,
    gitStatus,
    recentProjects,
    loading,
    gitRefreshing,
    error,
    accessibilityWarning,
    openViaPicker,
    openPath,
    closeActiveProject,
    refreshGitStatus,
    clearError,
  } = workspace;

  const {
    providers,
    selectedProvider,
    selectedModelId,
    selectedModelsByProvider,
    models,
    catalogueMeta,
    credentialStoreBackend,
    loadingProviders,
    loadingModels,
    refreshingModels,
    savingProvider,
    testingProvider,
    deletingProvider,
    error: providerError,
    selectProvider,
    selectModel,
    refreshModels,
    saveCredential,
    deleteCredential,
    testConnection,
    clearError: clearProviderError,
  } = providerState;

  const [prompt, setPrompt] = useState("");
  const [internalMode, setInternalMode] = useState<AgentMode>("build");
  const mode = props.modeOverride ?? internalMode;
  const setMode = (nextMode: AgentMode) => {
    if (props.onModeChangeOverride) {
      props.onModeChangeOverride(nextMode);
    } else {
      setInternalMode(nextMode);
    }
  };
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsInitialProvider, setSettingsInitialProvider] = useState<ProviderId>("anthropic");
  const [provisionalNotice, setProvisionalNotice] = useState<string | null>(null);
  const [dismissedSlashFor, setDismissedSlashFor] = useState<string | null>(null);
  const [localModelSignal, setLocalModelSignal] = useState(0);

  const slashQuery = extractSlashCommandQuery(prompt);
  const slashOpen = slashQuery !== null && dismissedSlashFor !== prompt;

  const contextState = useContextState({
    activeProjectId: activeProject?.id ?? null,
    mode,
    providerId: selectedProvider,
    modelId: selectedModelId,
    sessionId: null,
    promptText: prompt,
  });

  const activeProviderConfig = providers.find((p) => p.provider_id === selectedProvider) ?? null;
  const statusMeta = activeProviderConfig
    ? getConnectionMeta(activeProviderConfig.validation_status)
    : getConnectionMeta("not_configured");
  const needsCredentialSetup =
    activeProviderConfig !== null &&
    activeProviderConfig.capabilities.requires_credential &&
    !activeProviderConfig.has_credential;

  const openSettingsFor = (providerId?: ProviderId) => {
    const target = providerId ?? selectedProvider;
    clearProviderError();
    if (props.onOpenSettingsExternal) {
      props.onOpenSettingsExternal(target);
      return;
    }
    setSettingsInitialProvider(target);
    setSettingsOpen(true);
  };

  const handleProviderChange = (nextProvider: ProviderId) => {
    setProvisionalNotice(null);
    clearProviderError();
    void selectProvider(nextProvider);
  };

  const handleSubmit = () => {
    if (!activeProject) {
      setProvisionalNotice("Select a local project folder before starting a task.");
      return;
    }
    if (accessibilityWarning) {
      setProvisionalNotice("Selected project folder is unavailable. Choose an accessible folder.");
      return;
    }
    const trimmed = prompt.trim();
    if (trimmed.length === 0 || props.submitting) {
      return;
    }
    if (needsCredentialSetup && activeProviderConfig) {
      setProvisionalNotice(
        `No API key configured for ${activeProviderConfig.display_name}. Open Provider Settings to add your key.`
      );
      return;
    }

    if (props.onStartConversation) {
      setProvisionalNotice(null);
      const refs = contextState.toAttachmentInputs();
      void props
        .onStartConversation({
          projectId: activeProject.id,
          text: trimmed,
          ...(refs.length > 0 ? { contextRefs: refs } : {}),
          mode,
          providerId: selectedProvider,
          modelId: selectedModelId,
        })
        .then((ok) => {
          if (ok) {
            setPrompt("");
            contextState.clearAttachments();
          }
        });
      return;
    }

    setProvisionalNotice(
      `Prompt captured in Home composer (${activeProviderConfig?.display_name ?? selectedProvider} / ${selectedModelId || "default"}). Conversation streaming arrives in Slice 4.`
    );
  };

  const handleShortcutHint = (trigger: "/" | "@") => {
    if (trigger === "@") {
      setProvisionalNotice(null);
      contextState.setPickerOpen(true);
      return;
    }
    setProvisionalNotice(null);
    setDismissedSlashFor(null);
    if (!prompt.startsWith("/")) {
      setPrompt("/");
    }
  };

  const handleSelectSlashCommand = (commandId: SlashCommandId) => {
    setPrompt("");
    setDismissedSlashFor(null);
    if (props.onExecuteSlashCommand) {
      props.onExecuteSlashCommand(commandId);
      return;
    }
    if (commandId === "plan") {
      setMode("plan");
    } else if (commandId === "build") {
      setMode("build");
    } else if (commandId === "model") {
      setLocalModelSignal((n) => n + 1);
    }
  };

  const canSubmit =
    prompt.trim().length > 0 &&
    Boolean(activeProject) &&
    !loading &&
    !props.submitting &&
    !accessibilityWarning &&
    !(contextState.preview?.budget.exceeds_budget ?? false);

  const activeBannerError = error ?? props.sessionError ?? (!settingsOpen ? providerError : null);

  return (
    <main className="arp-home-screen">
      <div className="arp-home-top-bar">
        {props.onToggleHistory && (
          <button
            type="button"
            className="arp-top-settings-btn"
            aria-label="Open saved session history"
            onClick={props.onToggleHistory}
          >
            <IconHistory className="arp-icon arp-icon--sm" />
            <span>History</span>
            {props.sessionHistoryCount !== undefined && props.sessionHistoryCount > 0 && (
              <>
                <span className="arp-top-settings-sep" aria-hidden="true">
                  ·
                </span>
                <span className="arp-top-settings-state">{props.sessionHistoryCount}</span>
              </>
            )}
          </button>
        )}

        {props.onOpenCommandPalette && (
          <button
            type="button"
            className="arp-top-settings-btn"
            aria-label="Open command palette (Ctrl+K)"
            onClick={props.onOpenCommandPalette}
          >
            <IconSearch className="arp-icon arp-icon--sm" />
            <span>Commands</span>
            <kbd className="arp-header-kbd">Ctrl K</kbd>
          </button>
        )}

        <button
          type="button"
          className="arp-top-settings-btn"
          aria-label="Open AI provider and BYOK settings"
          onClick={() => openSettingsFor(selectedProvider)}
        >
          <span
            className={`arp-status-dot arp-status-dot--${statusMeta.tone}`}
            aria-hidden="true"
          />
          <IconSettings className="arp-icon arp-icon--sm" />
          <span>Providers</span>
          <span className="arp-top-settings-sep" aria-hidden="true">
            ·
          </span>
          <span className="arp-top-settings-state">{statusMeta.shortLabel}</span>
        </button>
      </div>

      <div className="arp-home-center">
        <BrandWordmark />

        <PromptComposer
          variant="home"
          prompt={prompt}
          onPromptChange={(next) => {
            setPrompt(next);
            if (provisionalNotice) setProvisionalNotice(null);
          }}
          mode={mode}
          onModeChange={(nextMode) => {
            setMode(nextMode);
            setProvisionalNotice(null);
          }}
          provider={selectedProvider}
          providers={providers}
          onProviderChange={handleProviderChange}
          modelId={selectedModelId}
          models={models}
          catalogueMeta={catalogueMeta}
          hasCredential={activeProviderConfig?.has_credential ?? false}
          isTestOnly={activeProviderConfig?.capabilities.is_test_only ?? false}
          loadingProviders={loadingProviders}
          loadingModels={loadingModels}
          refreshingModels={refreshingModels}
          onModelChange={(nextModel) => {
            setProvisionalNotice(null);
            void selectModel(nextModel);
          }}
          onRefreshModels={() => void refreshModels(selectedProvider)}
          onOpenProviderSettings={(pid) => openSettingsFor(pid)}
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
            setProvisionalNotice(null);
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
                  setPrompt((prev) => (prev.endsWith("@") ? prev.slice(0, -1) : prev));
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
                hasSession: false,
                messageCount: 0,
                isStreaming: false,
                compacting: false,
              }}
              onSelectCommand={handleSelectSlashCommand}
              onClose={() => setDismissedSlashFor(prompt)}
            />
          )}
          modelOpenSignal={(props.modelOpenSignal ?? 0) + localModelSignal}
          onTriggerShortcutHint={handleShortcutHint}
          onSubmit={handleSubmit}
          canSubmit={canSubmit}
          disabled={Boolean(props.submitting)}
        />

        <WorkspaceMetadataBar
          activeProject={activeProject}
          gitStatus={gitStatus}
          recentProjects={recentProjects}
          loading={loading}
          gitRefreshing={gitRefreshing}
          accessibilityWarning={accessibilityWarning}
          onOpenFolderPicker={() => {
            clearError();
            setProvisionalNotice(null);
            void openViaPicker();
          }}
          onSelectRecent={(canonicalPath) => {
            clearError();
            setProvisionalNotice(null);
            void openPath(canonicalPath);
          }}
          onRefreshGit={() => void refreshGitStatus()}
          onCloseProject={() => {
            setProvisionalNotice(null);
            void closeActiveProject();
          }}
        />

        {(activeBannerError || accessibilityWarning) && (
          <div className="arp-home-alert arp-home-alert--error" role="alert">
            <span>
              {activeBannerError
                ? `${activeBannerError.code}: ${activeBannerError.message}`
                : accessibilityWarning}
            </span>
            <button
              type="button"
              className="arp-alert-dismiss"
              aria-label="Dismiss error"
              onClick={() => {
                clearError();
                clearProviderError();
                props.onClearSessionError?.();
              }}
            >
              Dismiss
            </button>
          </div>
        )}

        {provisionalNotice && !activeBannerError && (
          <div className="arp-home-alert arp-home-alert--info" role="status">
            <span>{provisionalNotice}</span>
            <div className="arp-alert-actions">
              {needsCredentialSetup && (
                <button
                  type="button"
                  className="arp-inline-link-btn"
                  onClick={() => openSettingsFor(selectedProvider)}
                >
                  Open Provider Settings
                </button>
              )}
              <button
                type="button"
                className="arp-alert-dismiss"
                aria-label="Dismiss notice"
                onClick={() => setProvisionalNotice(null)}
              >
                Dismiss
              </button>
            </div>
          </div>
        )}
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

      {!props.onOpenSettingsExternal && (
        <ProviderSettingsDialog
          open={settingsOpen}
          initialProvider={settingsInitialProvider}
          providers={providers}
          credentialStoreBackend={credentialStoreBackend}
          selectedModelByProvider={selectedModelsByProvider}
          activeProviderModels={models}
          activeCatalogueMeta={catalogueMeta}
          savingProvider={savingProvider}
          testingProvider={testingProvider}
          deletingProvider={deletingProvider}
          refreshingModels={refreshingModels}
          error={providerError}
          onClose={() => setSettingsOpen(false)}
          onSelectProvider={(pid) => void selectProvider(pid)}
          onSaveCredential={saveCredential}
          onDeleteCredential={deleteCredential}
          onTestConnection={testConnection}
          onRefreshModels={(pid) => refreshModels(pid)}
          onClearError={clearProviderError}
        />
      )}
    </main>
  );
}
