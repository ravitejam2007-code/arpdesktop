import { useEffect } from "react";
import type { AgentMode, CommandExecutionRecord } from "../../types/ipc";
import { CommandExecutionCard } from "./CommandExecutionCard";

interface CommandHistoryDialogProps {
  open: boolean;
  commands: CommandExecutionRecord[];
  mode: AgentMode;
  resolving: boolean;
  onApprove: (approvalId: string, actionHash: string) => void;
  onReject: (approvalId: string, actionHash: string) => void;
  onCancel: (toolRunId: string) => void;
  onClose: () => void;
}

export function CommandHistoryDialog({
  open,
  commands,
  mode,
  resolving,
  onApprove,
  onReject,
  onCancel,
  onClose,
}: CommandHistoryDialogProps) {
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      className="arp-modal-backdrop"
      role="presentation"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="arp-settings-dialog arp-diff-dialog"
        role="dialog"
        aria-modal="true"
        aria-label="Command execution history"
      >
        <div className="arp-settings-header">
          <div>
            <h2 className="arp-settings-title">Command Execution History</h2>
            <p className="arp-settings-subtitle">
              All shell-free verification commands proposed, approved, rejected, or executed in this
              session.
            </p>
          </div>
          <button type="button" className="arp-settings-close" aria-label="Close" onClick={onClose}>
            ×
          </button>
        </div>

        <div className="arp-diff-body">
          {commands.length === 0 ? (
            <div className="arp-empty-state">
              No verification commands have been proposed in this session yet.
            </div>
          ) : (
            commands.map((cmd) => (
              <CommandExecutionCard
                key={cmd.tool_run_id}
                record={cmd}
                mode={mode}
                resolving={resolving}
                onApprove={onApprove}
                onReject={onReject}
                onCancel={onCancel}
              />
            ))
          )}
        </div>
      </div>
    </div>
  );
}
