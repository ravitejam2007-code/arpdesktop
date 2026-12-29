import { IconArrowUp, IconStop } from "../../components/ui/Icons";

interface SendStopButtonProps {
  disabled: boolean;
  isStreaming?: boolean;
  isCancelling?: boolean;
  onClick: () => void;
  onStop?: () => void;
}

export function SendStopButton({
  disabled,
  isStreaming = false,
  isCancelling = false,
  onClick,
  onStop,
}: SendStopButtonProps) {
  if (isStreaming) {
    return (
      <div className="arp-send-group">
        <span className="arp-enter-hint" aria-hidden="true">
          {isCancelling ? "Stopping…" : "Esc / Stop"}
        </span>
        <button
          type="button"
          className="arp-send-btn arp-send-btn--stop"
          aria-label={isCancelling ? "Stopping response" : "Stop generation"}
          disabled={isCancelling}
          onClick={() => onStop?.()}
        >
          <IconStop className="arp-icon" />
        </button>
      </div>
    );
  }

  return (
    <div className="arp-send-group">
      <span className="arp-enter-hint" aria-hidden="true">
        ↵ Enter
      </span>
      <button
        type="button"
        className="arp-send-btn"
        aria-label="Send prompt"
        disabled={disabled}
        onClick={onClick}
      >
        <IconArrowUp className="arp-icon" />
      </button>
    </div>
  );
}
