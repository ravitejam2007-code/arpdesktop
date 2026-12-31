import { Arc } from "loading-dev";
import type { ToolRunRecord } from "../../types/ipc";

interface ToolActivityCardProps {
  toolRun: ToolRunRecord;
}

function getToolStatusLabel(status: ToolRunRecord["status"]): {
  label: string;
  tone: "clean" | "warning" | "danger" | "muted";
} {
  switch (status) {
    case "succeeded":
      return { label: "Completed", tone: "clean" };
    case "running":
    case "approved":
      return { label: "Running", tone: "warning" };
    case "requested":
    case "schema_validated":
    case "awaiting_approval":
      return { label: "Pending", tone: "warning" };
    case "denied":
      return { label: "Denied", tone: "danger" };
    case "failed":
      return { label: "Failed", tone: "danger" };
    case "cancelled":
      return { label: "Cancelled", tone: "muted" };
  }
}

export function ToolActivityCard({ toolRun }: ToolActivityCardProps) {
  const statusMeta = getToolStatusLabel(toolRun.status);

  return (
    <div className="arp-tool-card" role="region" aria-label={`Tool ${toolRun.tool_name}`}>
      <div className="arp-tool-card-header">
        <div className="arp-tool-card-left">
          <span className="arp-tool-name">{toolRun.tool_name}</span>
          {toolRun.input_summary && (
            <span className="arp-tool-arg" title={toolRun.input_summary}>
              {toolRun.input_summary}
            </span>
          )}
        </div>
        <div className="arp-tool-card-right">
          {toolRun.output_truncated && <span className="arp-diff-badge">Truncated</span>}
          <span
            className={`arp-tool-status arp-tool-status--${statusMeta.tone} arp-loading-inline`}
          >
            {(toolRun.status === "running" || toolRun.status === "approved") && <Arc size={11} />}
            <span>{statusMeta.label}</span>
          </span>
        </div>
      </div>
      {toolRun.result_summary && (
        <div className="arp-tool-result">
          {toolRun.error_code && <span className="arp-turn-error-code">{toolRun.error_code} </span>}
          <span>{toolRun.result_summary}</span>
        </div>
      )}
    </div>
  );
}
