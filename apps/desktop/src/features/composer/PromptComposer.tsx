import { useRef, type ReactNode } from "react";
import { IconPlus } from "../../components/ui/Icons";
import type {
  AgentMode,
  ContextBudgetSummary,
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
  contextBudget?: ContextBudgetSummary | null;
  onRemoveChip?: (chipId: string) => void;
  onOpenContextPreview?: () => void;
  onAddContextClick: () => void;
  renderContextPicker?: (anchorRef: React.RefObject<HTMLButtonElement | null>) => ReactNode;
  renderSlashPopover?: (anchorRef: React.RefObject<HTMLElement | null>) => ReactNode;
  modelOpenSignal?: number;
  onSubmit: () => void;
  onStop?: () => void;
  onTriggerShortcutHint?: (trigger: "/" | "@") => void;
  canSubmit: boolean;
  isStreaming?: boolean;
  isCancelling?: boolean;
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
  contextBudget = null,
  onRemoveChip,
  onOpenContextPreview,
  onAddContextClick,
  renderContextPicker,
  renderSlashPopover,
  modelOpenSignal = 0,
  onSubmit,
  onStop,
  onTriggerShortcutHint,
  canSubmit,
  isStreaming = false,
  isCancelling = false,
  disabled = false,
  variant = "home",
}: PromptComposerProps) {
  const attachBtnRef = useRef<HTMLButtonElement | null>(null);
  const composerRef = useRef<HTMLElement | null>(null);

  return (
    <section
      ref={composerRef}
      className={`arp-composer arp-composer--${variant}`}
      aria-label="Prompt composer"
    >
      {renderSlashPopover?.(composerRef)}
      <ContextChipsBar
        chips={contextChips}
        budget={contextBudget}
        {...(onRemoveChip ? { onRemove: onRemoveChip } : {})}
        {...(onOpenContextPreview ? { onOpenPreview: onOpenContextPreview } : {})}
      />

      <ComposerTextarea
        value={prompt}
        onChange={onPromptChange}
        onSubmit={() => {
          if (canSubmit && !disabled && !isStreaming) {
            onSubmit();
          }
        }}
        {...(onTriggerShortcutHint ? { onTriggerShortcutHint } : {})}
        disabled={disabled}
      />

      <div className="arp-composer-toolbar">
        <div className="arp-toolbar-left">
          <div className="arp-popover-anchor">
            <button
              ref={attachBtnRef}
              type="button"
              className="arp-icon-pill-btn"
              aria-label="Attach workspace context (@)"
              title="Attach workspace files or folders (@)"
              disabled={disabled}
              onClick={onAddContextClick}
            >
              <IconPlus />
            </button>
            {renderContextPicker?.(attachBtnRef)}
          </div>

          <ModeSegmentedControl
            mode={mode}
            onChange={onModeChange}
            disabled={disabled || isStreaming}
          />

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
            openSignal={modelOpenSignal}
            onSelectModel={onModelChange}
            onRefreshModels={onRefreshModels}
            onOpenSettings={() => onOpenProviderSettings(provider)}
          />
        </div>

        <div className="arp-toolbar-right">
          <SendStopButton
            disabled={!canSubmit || disabled}
            isStreaming={isStreaming}
            isCancelling={isCancelling}
            onClick={onSubmit}
            {...(onStop ? { onStop } : {})}
          />
        </div>
      </div>
    </section>
  );
}
