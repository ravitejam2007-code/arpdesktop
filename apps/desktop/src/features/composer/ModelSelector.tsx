import { IconChevronDown } from "../../components/ui/Icons";
import type { ProviderId } from "../../types/ipc";
import { PROVISIONAL_MODELS_BY_PROVIDER } from "./provisionalModels";

interface ModelSelectorProps {
  provider: ProviderId;
  modelId: string;
  onChange: (nextModelId: string) => void;
  disabled?: boolean;
}

export function ModelSelector({
  provider,
  modelId,
  onChange,
  disabled = false,
}: ModelSelectorProps) {
  const models = PROVISIONAL_MODELS_BY_PROVIDER[provider] ?? [];

  return (
    <div className="arp-select-wrap" title="Provisional preview list until Slice 3 model catalogue">
      <select
        className="arp-select-pill"
        aria-label="AI model (provisional until Slice 3)"
        value={modelId}
        disabled={disabled || models.length === 0}
        onChange={(e) => onChange(e.target.value)}
      >
        {models.map((m) => (
          <option key={m.id} value={m.id}>
            {m.label}
          </option>
        ))}
      </select>
      <IconChevronDown className="arp-select-chevron" />
    </div>
  );
}
