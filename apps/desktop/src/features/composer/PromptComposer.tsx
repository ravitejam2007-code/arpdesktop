import { IconPlus } from "../../components/ui/Icons";
import type {
  AgentMode,
  ModelInfo,
  ProviderCatalogueResponse,
  ProviderConfigSummary,
  ProviderId,
} from "../../types/ipc";
import { ComposerTextarea } from "./ComposerTextarea";
import { ContextChipsBar, type ContextChip } from "./ContextChipsBar";
import { ModeSegmentedControl } from "./ModeSegmentedControl";
import { ModelSelector } from "./ModelSelector";
import { ProviderSelector } from "./ProviderSelector";
import { SendStopButton } from "./SendStopButton";

interface PromptComposerProps {
  prompt: string;
  onPromptChange: (nextPrompt: string) => void;
  mode: AgentMode;
  onModeChange: (nextMode: AgentMode) => void;
  provider: ProviderId;
  providers: ProviderConfigSummary[];
  onProviderChange: (nextProvider: ProviderId) => void;
  modelId: string;
  models: ModelInfo[];
  catalogueMeta: Omit<ProviderCatalogueResponse, "models"> | null;
  hasCredential: boolean;
  isTestOnly: boolean;
  loadingProviders?: boolean;
  loadingModels?: boolean;
  refreshingModels?: boolean;
  onModelChange: (nextModelId: string) => void;
  onRefreshModels: () => void;
  onOpenProviderSettings: (providerId?: ProviderId) => void;
  contextChips?: ContextChip[];
  onRemoveChip?: (chipId: string) => void;
  onAddContextClick: () => void;
  onSubmit: () => void;
  onTriggerShortcutHint?: (trigger: "/" | "@") => void;
  canSubmit: boolean;
  disabled?: boolean;
  variant?: "home" | "conversation";
}

export function PromptComposer({
  prompt,
  onPromptChange,
  mode,
  onModeChange,
  provider,
  providers,
  onProviderChange,
  modelId,
  models,
  catalogueMeta,
  hasCredential,
  isTestOnly,
  loadingProviders = false,
  loadingModels = false,
  refreshingModels = false,
  onModelChange,
  onRefreshModels,
  onOpenProviderSettings,
  contextChips = [],
  onRemoveChip,
  onAddContextClick,
  onSubmit,
  onTriggerShortcutHint,
  canSubmit,
  disabled = false,
  variant = "home",
}: PromptComposerProps) {
  return (
    <section className={`arp-composer arp-composer--${variant}`} aria-label="Prompt composer">
      <ContextChipsBar chips={contextChips} {...(onRemoveChip ? { onRemove: onRemoveChip } : {})} />

      <ComposerTextarea
        value={prompt}
        onChange={onPromptChange}
        onSubmit={() => {
          if (canSubmit && !disabled) {
            onSubmit();
          }
        }}
        {...(onTriggerShortcutHint ? { onTriggerShortcutHint } : {})}
        disabled={disabled}
      />

      <div className="arp-composer-toolbar">
        <div className="arp-toolbar-left">
          <button
            type="button"
            className="arp-icon-pill-btn"
            aria-label="Attach workspace context (available in Slice 5)"
            title="Context attachment arrives in Slice 5"
            disabled={disabled}
            onClick={onAddContextClick}
          >
            <IconPlus />
          </button>

          <ModeSegmentedControl mode={mode} onChange={onModeChange} disabled={disabled} />

          <ProviderSelector
            providers={providers}
            selectedProvider={provider}
            onSelectProvider={onProviderChange}
            onOpenSettings={(pid) => onOpenProviderSettings(pid)}
            loading={loadingProviders}
            disabled={disabled}
          />

          <ModelSelector
            provider={provider}
            modelId={modelId}
            models={models}
            catalogueMeta={catalogueMeta}
            hasCredential={hasCredential}
            isTestOnly={isTestOnly}
            loading={loadingModels}
            refreshing={refreshingModels}
            disabled={disabled}
            onSelectModel={onModelChange}
            onRefreshModels={onRefreshModels}
            onOpenSettings={() => onOpenProviderSettings(provider)}
          />
        </div>

        <div className="arp-toolbar-right">
          <SendStopButton disabled={!canSubmit || disabled} onClick={onSubmit} />
        </div>
      </div>
    </section>
  );
}
