import { IconPlus } from "../../components/ui/Icons";
import type { AgentMode, ProviderId } from "../../types/ipc";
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
  onProviderChange: (nextProvider: ProviderId) => void;
  modelId: string;
  onModelChange: (nextModelId: string) => void;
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
  onProviderChange,
  modelId,
  onModelChange,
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

          <ProviderSelector provider={provider} onChange={onProviderChange} disabled={disabled} />

          <ModelSelector
            provider={provider}
            modelId={modelId}
            onChange={onModelChange}
            disabled={disabled}
          />
        </div>

        <div className="arp-toolbar-right">
          <SendStopButton disabled={!canSubmit || disabled} onClick={onSubmit} />
        </div>
      </div>
    </section>
  );
}
