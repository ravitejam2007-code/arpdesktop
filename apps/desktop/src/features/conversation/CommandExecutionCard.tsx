import { Arc } from "loading-dev";
import { useState } from "react";
import type { AgentMode, CommandExecutionRecord } from "../../types/ipc";
import { CopyButton } from "./CopyButton";

interface CommandExecutionCardProps {
  record: CommandExecutionRecord;
  mode: AgentMode;
  resolving?: boolean;
  onApprove: (approvalId: string, actionHash: string) => void;
  onReject: (approvalId: string, actionHash: string) => void;
  onCancel: (toolRunId: string) => void;
}

function getCommandBadge(record: CommandExecutionRecord): {
  label: string;
  tone: "clean" | "warning" | "danger" | "muted";
} {
  if (record.status === "awaiting_approval") {
    return { label: "Needs approval", tone: "warning" };
  }
  if (record.status === "running" || record.status === "approved") {
    return { label: "Running", tone: "warning" };
  }
  if (record.status === "succeeded") {
    return { label: `Exit ${record.exit_code ?? 0}`, tone: "clean" };
  }
  if (record.status === "denied") {
    return { label: "Rejected", tone: "muted" };
  }
  if (record.status === "cancelled") {
    return { label: "Cancelled", tone: "muted" };
  }
  if (record.error_code === "timeout") {
    return { label: "Timed out", tone: "danger" };
  }
  return {
    label: record.exit_code !== null ? `Exit ${record.exit_code}` : "Failed",
    tone: "danger",
  };
}

export function CommandExecutionCard({
  record,
  mode,
  resolving = false,
  onApprove,
  onReject,
  onCancel,
}: CommandExecutionCardProps) {
  const [expanded, setExpanded] = useState(true);
  const badge = getCommandBadge(record);
  const pendingApproval =
    record.status === "awaiting_approval" && record.approval && record.approval.status === "pending"
      ? record.approval
      : null;
  const isPlanBlocked = mode === "plan";
  const isRunning = record.status === "running";
  const cmdLine =
    record.command.args.length > 0
      ? `${record.command.executable} ${record.command.args.join(" ")}`
      : record.command.executable;
  const combinedOutput = [record.stdout_excerpt, record.stderr_excerpt].filter(Boolean).join("\n");

  return (
    <section className="arp-cmd-card" aria-label={`Command: ${cmdLine}`}>
      <div className="arp-patch-header">
        <div className="arp-patch-title-row">
          <span className="arp-patch-kind-label">Verification Command</span>
          <span className={`arp-tool-status arp-tool-status--${badge.tone}`}>{badge.label}</span>
          {record.output_truncated && <span className="arp-diff-badge">64 KiB cap</span>}
        </div>
        <div className="arp-patch-stats">
          {record.duration_ms !== null && (
            <span className="arp-msg-time">{record.duration_ms}ms</span>
          )}
          {combinedOutput.length > 0 && <CopyButton text={combinedOutput} label="Copy output" />}
          <button
            type="button"
            className="arp-inline-link-btn"
            onClick={() => setExpanded((prev) => !prev)}
          >
            {expanded ? "Hide details" : "Show details"}
          </button>
        </div>
      </div>

      <div className="arp-cmd-line">
        <code>{cmdLine}</code>
      </div>

      {expanded && (
        <div className="arp-cmd-details">
          <div className="arp-cmd-meta-row">
            <span className="arp-cmd-meta-label">Executable:</span>
            <code className="arp-cmd-meta-val" title={record.command.resolved_executable}>
              {record.command.resolved_executable}
            </code>
          </div>
          <div className="arp-cmd-meta-row">
            <span className="arp-cmd-meta-label">Directory:</span>
            <code className="arp-cmd-meta-val" title={record.command.cwd}>
              {record.command.relative_cwd}
            </code>
            <span className="arp-cmd-meta-label">Timeout:</span>
            <span className="arp-cmd-meta-val">
              {Math.round(record.command.timeout_ms / 1000)}s
            </span>
          </div>

          {record.stdout_excerpt.length > 0 && (
            <div className="arp-cmd-output-block">
              <div className="arp-cmd-stream-label">stdout</div>
              <pre className="arp-cmd-pre">{record.stdout_excerpt}</pre>
            </div>
          )}

          {record.stderr_excerpt.length > 0 && (
            <div className="arp-cmd-output-block arp-cmd-output-block--err">
              <div className="arp-cmd-stream-label">stderr</div>
              <pre className="arp-cmd-pre">{record.stderr_excerpt}</pre>
            </div>
          )}
        </div>
      )}

      {pendingApproval && (
        <div className="arp-patch-actions">
          <span className="arp-patch-plan-note">
            {isPlanBlocked
              ? "Plan mode is read-only. Switch to Build mode to execute commands."
              : "Executes locally under your OS user permissions (project code may run)."}
          </span>
          <div className="arp-patch-action-btns">
            <button
              type="button"
              className="arp-btn arp-btn--ghost"
              disabled={resolving}
              onClick={() => onReject(pendingApproval.id, pendingApproval.action_hash)}
            >
              Reject
            </button>
            <button
              type="button"
              className="arp-btn arp-btn--primary"
              disabled={resolving || isPlanBlocked}
              onClick={() => onApprove(pendingApproval.id, pendingApproval.action_hash)}
            >
              {resolving ? "Running…" : "Approve & Run"}
            </button>
          </div>
        </div>
      )}

      {isRunning && (
        <div className="arp-patch-actions">
          <span className="arp-patch-applied-note arp-loading-inline">
            <Arc size={13} />
            <span>Process running inside Windows Job Object…</span>
          </span>
          <button
            type="button"
            className="arp-btn arp-btn--ghost"
            onClick={() => onCancel(record.tool_run_id)}
          >
            Stop command
          </button>
        </div>
      )}
    </section>
  );
}
