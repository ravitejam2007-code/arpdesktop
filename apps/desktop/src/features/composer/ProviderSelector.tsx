import { IconChevronDown } from "../../components/ui/Icons";
import type { ProviderId } from "../../types/ipc";
import { PROVISIONAL_PROVIDERS } from "./provisionalModels";

interface ProviderSelectorProps {
  provider: ProviderId;
  onChange: (nextProvider: ProviderId) => void;
  disabled?: boolean;
}

export function ProviderSelector({ provider, onChange, disabled = false }: ProviderSelectorProps) {
  return (
    <div className="arp-select-wrap" title="Provider integration activates in Slice 3 (BYOK)">
      <select
        className="arp-select-pill"
        aria-label="AI provider (provisional until Slice 3)"
        value={provider}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value as ProviderId)}
      >
        {PROVISIONAL_PROVIDERS.map((p) => (
          <option key={p.id} value={p.id}>
            {p.label}
          </option>
        ))}
      </select>
      <IconChevronDown className="arp-select-chevron" />
    </div>
  );
}
