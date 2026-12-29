import { IconClose } from "../../components/ui/Icons";

export interface ContextChip {
  id: string;
  label: string;
  kind: "file" | "folder";
}

interface ContextChipsBarProps {
  chips: ContextChip[];
  onRemove?: (chipId: string) => void;
}

export function ContextChipsBar({ chips, onRemove }: ContextChipsBarProps) {
  if (chips.length === 0) {
    return null;
  }

  return (
    <div className="arp-chips-bar" aria-label="Selected project context">
      {chips.map((chip) => (
        <span key={chip.id} className="arp-context-chip">
          <span className="arp-context-chip-label">@{chip.label}</span>
          {onRemove && (
            <button
              type="button"
              className="arp-context-chip-remove"
              aria-label={`Remove context ${chip.label}`}
              onClick={() => onRemove(chip.id)}
            >
              <IconClose />
            </button>
          )}
        </span>
      ))}
    </div>
  );
}
