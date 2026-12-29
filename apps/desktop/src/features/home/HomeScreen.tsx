import { useState } from "react";
import { IconSettings } from "../../components/ui/Icons";
import { useProviderState } from "../../state/useProviderState";
import { useWorkspaceState } from "../../state/useWorkspaceState";
import type { AgentMode, ProviderId } from "../../types/ipc";
import { PromptComposer } from "../composer/PromptComposer";
import { ProviderSettingsDialog } from "../providers/ProviderSettingsDialog";
import { getConnectionMeta } from "../providers/providerStatusMeta";
import { BrandWordmark } from "./BrandWordmark";
import { WorkspaceMetadataBar } from "./WorkspaceMetadataBar";

export function HomeScreen() {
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
  } = useWorkspaceState();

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
  } = useProviderState();

  const [prompt, setPrompt] = useState("");
  const [mode, setMode] = useState<AgentMode>("build");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsInitialProvider, setSettingsInitialProvider] = useState<ProviderId>("anthropic");
  const [provisionalNotice, setProvisionalNotice] = useState<string | null>(null);

  const activeProviderConfig = providers.find((p) => p.provider_id === selectedProvider) ?? null;
  const statusMeta = activeProviderConfig
    ? getConnectionMeta(activeProviderConfig.validation_status)
    : getConnectionMeta("not_configured");
  const needsCredentialSetup =
    activeProviderConfig !== null &&
    activeProviderConfig.capabilities.requires_credential &&
    !activeProviderConfig.has_credential;

  const openSettingsFor = (providerId?: ProviderId) => {
    setSettingsInitialProvider(providerId ?? selectedProvider);
    clearProviderError();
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
    if (prompt.trim().length === 0) {
      return;
    }
    if (needsCredentialSetup && activeProviderConfig) {
      setProvisionalNotice(
        `No API key configured for ${activeProviderConfig.display_name}. Open Provider Settings to add your key.`
      );
      return;
    }
    setProvisionalNotice(
      `Prompt captured in Home composer (${activeProviderConfig?.display_name ?? selectedProvider} / ${selectedModelId || "default"}). Conversation streaming arrives in Slice 4.`
    );
  };

  const handleShortcutHint = (trigger: "/" | "@") => {
    setProvisionalNotice(
      trigger === "/"
        ? "Slash command palette (/plan, /build, /model, /diff, /compact) activates in Slice 6."
        : "Workspace context (@) picker activates in Slice 5."
    );
  };

  const canSubmit =
    prompt.trim().length > 0 && Boolean(activeProject) && !loading && !accessibilityWarning;

  const activeBannerError = error ?? (!settingsOpen ? providerError : null);

  return (
    <main className="arp-home-screen">
      <div className="arp-home-top-bar">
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
          onAddContextClick={() => handleShortcutHint("@")}
          onTriggerShortcutHint={handleShortcutHint}
          onSubmit={handleSubmit}
          canSubmit={canSubmit}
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
    </main>
  );
}
