import { useState } from "react";
import { useWorkspaceState } from "../../state/useWorkspaceState";
import type { AgentMode, ProviderId } from "../../types/ipc";
import { getDefaultModelForProvider, PROVISIONAL_PROVIDERS } from "../composer/provisionalModels";
import { PromptComposer } from "../composer/PromptComposer";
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

  const [prompt, setPrompt] = useState("");
  const [mode, setMode] = useState<AgentMode>("build");
  const [provider, setProvider] = useState<ProviderId>("anthropic");
  const [modelId, setModelId] = useState<string>(() => getDefaultModelForProvider("anthropic"));
  const [provisionalNotice, setProvisionalNotice] = useState<string | null>(null);

  const handleProviderChange = (nextProvider: ProviderId) => {
    setProvider(nextProvider);
    setModelId(getDefaultModelForProvider(nextProvider));
    const found = PROVISIONAL_PROVIDERS.find((p) => p.id === nextProvider);
    setProvisionalNotice(
      found
        ? `${found.label} selected (${found.provisionalNote}).`
        : "Provider selected (BYOK integration arrives in Slice 3)."
    );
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
    setProvisionalNotice(
      "Prompt captured in Home composer. BYOK credentials (Slice 3) and Conversation streaming (Slice 4) are required before sending to a provider."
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

  return (
    <main className="arp-home-screen">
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
          provider={provider}
          onProviderChange={handleProviderChange}
          modelId={modelId}
          onModelChange={setModelId}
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

        {(error || accessibilityWarning) && (
          <div className="arp-home-alert arp-home-alert--error" role="alert">
            <span>{error ? `${error.code}: ${error.message}` : accessibilityWarning}</span>
            <button
              type="button"
              className="arp-alert-dismiss"
              aria-label="Dismiss workspace error"
              onClick={clearError}
            >
              Dismiss
            </button>
          </div>
        )}

        {provisionalNotice && !error && (
          <div className="arp-home-alert arp-home-alert--info" role="status">
            <span>{provisionalNotice}</span>
            <button
              type="button"
              className="arp-alert-dismiss"
              aria-label="Dismiss notice"
              onClick={() => setProvisionalNotice(null)}
            >
              Dismiss
            </button>
          </div>
        )}
      </div>
    </main>
  );
}
