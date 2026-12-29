interface StatusIndicatorProps {
  state: "ready" | "working" | "error";
  label: string;
}

export function StatusIndicator({ state, label }: StatusIndicatorProps) {
  return (
    <span className={`arp-status arp-status--${state}`} role="status" aria-live="polite">
      <span className="arp-status-dot" aria-hidden="true" />
      <span>{label}</span>
    </span>
  );
}
