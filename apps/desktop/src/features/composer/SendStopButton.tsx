import { IconArrowUp } from "../../components/ui/Icons";

interface SendStopButtonProps {
  disabled: boolean;
  isStreaming?: boolean;
  onClick: () => void;
}

export function SendStopButton({ disabled, isStreaming = false, onClick }: SendStopButtonProps) {
  return (
    <div className="arp-send-group">
      <span className="arp-enter-hint" aria-hidden="true">
        ↵ Enter
      </span>
      <button
        type="button"
        className="arp-send-btn"
        aria-label={isStreaming ? "Stop active response" : "Send prompt"}
        disabled={disabled}
        onClick={onClick}
      >
        <IconArrowUp className="arp-icon" />
      </button>
    </div>
  );
}
