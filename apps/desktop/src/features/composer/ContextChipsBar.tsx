import { IconClose, IconFolder } from "../../components/ui/Icons";
import type { ContextBudgetSummary } from "../../types/ipc";

export interface ContextChip {
  id: string;
  label: string;
  kind: "file" | "folder";
  warning?: string;
  excludedReason?: string;
}

interface ContextChipsBarProps {
  chips: ContextChip[];
  budget?: ContextBudgetSummary | null;
  onRemove?: (chipId: string) => void;
  onOpenPreview?: () => void;
}

export function ContextChipsBar({
  chips,
  budget = null,
  onRemove,
  onOpenPreview,
}: ContextChipsBarProps) {
  if (chips.length === 0) {
    return null;
  }

  return (
    <div className="arp-chips-bar" aria-label="Selected project context">
      {chips.map((chip) => {
        const hasIssue = Boolean(chip.excludedReason || chip.warning);
        return (
          <span
            key={chip.id}
            className={`arp-context-chip ${hasIssue ? "is-warning" : ""}`}
            title={chip.excludedReason ?? chip.warning ?? chip.label}
          >
            {chip.kind === "folder" && <IconFolder className="arp-icon arp-icon--sm" />}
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
        );
      })}

      {onOpenPreview && (
        <button
          type="button"
          className={`arp-context-budget-pill ${budget?.exceeds_budget ? "is-over-budget" : ""}`}
          aria-label="Preview attached context and token budget"
          onClick={onOpenPreview}
        >
          {budget
            ? `Preview · ~${budget.context_tokens_est.toLocaleString()} tok`
            : "Preview context"}
        </button>
      )}
    </div>
  );
}
