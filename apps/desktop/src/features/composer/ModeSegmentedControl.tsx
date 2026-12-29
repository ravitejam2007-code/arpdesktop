import type { KeyboardEvent } from "react";
import type { AgentMode } from "../../types/ipc";

interface ModeSegmentedControlProps {
  mode: AgentMode;
  onChange: (nextMode: AgentMode) => void;
  disabled?: boolean;
}

export function ModeSegmentedControl({
  mode,
  onChange,
  disabled = false,
}: ModeSegmentedControlProps) {
  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
      event.preventDefault();
      onChange(mode === "build" ? "plan" : "build");
    }
  };

  return (
    <div
      className="arp-segmented"
      role="radiogroup"
      aria-label="Execution mode"
      onKeyDown={handleKeyDown}
    >
      <button
        type="button"
        role="radio"
        aria-checked={mode === "build"}
        disabled={disabled}
        className={`arp-segmented-option${mode === "build" ? " is-active" : ""}`}
        onClick={() => onChange("build")}
      >
        <span
          className={`arp-segmented-dot${mode === "build" ? " is-visible" : ""}`}
          aria-hidden="true"
        />
        <span>Build</span>
      </button>
      <button
        type="button"
        role="radio"
        aria-checked={mode === "plan"}
        disabled={disabled}
        className={`arp-segmented-option${mode === "plan" ? " is-active" : ""}`}
        onClick={() => onChange("plan")}
      >
        <span
          className={`arp-segmented-dot${mode === "plan" ? " is-visible" : ""}`}
          aria-hidden="true"
        />
        <span>Plan</span>
      </button>
    </div>
  );
}
