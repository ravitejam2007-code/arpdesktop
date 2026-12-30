import { useEffect } from "react";
import type { AgentMode, PatchRecord } from "../../types/ipc";
import { PatchReviewCard } from "./PatchReviewCard";

interface PatchHistoryDialogProps {
  open: boolean;
  patches: PatchRecord[];
  mode: AgentMode;
  resolving: boolean;
  onApprove: (approvalId: string, actionHash: string) => void;
  onReject: (patchId: string, approvalId?: string, actionHash?: string) => void;
  onRequestRevert: (patchId: string) => void;
  onClose: () => void;
}

export function PatchHistoryDialog({
  open,
  patches,
  mode,
  resolving,
  onApprove,
  onReject,
  onRequestRevert,
  onClose,
}: PatchHistoryDialogProps) {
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
        aria-label="Patch history"
      >
        <div className="arp-settings-header">
          <div>
            <h2 className="arp-settings-title">Patch History</h2>
            <p className="arp-settings-subtitle">
              All AI-proposed, applied, rejected, stale, and reverted patches for this session.
            </p>
          </div>
          <button type="button" className="arp-settings-close" aria-label="Close" onClick={onClose}>
            ×
          </button>
        </div>

        <div className="arp-diff-body">
          {patches.length === 0 ? (
            <div className="arp-empty-state">
              No patches have been proposed in this session yet.
            </div>
          ) : (
            patches.map((patch) => (
              <PatchReviewCard
                key={patch.id}
                patch={patch}
                mode={mode}
                resolving={resolving}
                onApprove={onApprove}
                onReject={onReject}
                onRequestRevert={onRequestRevert}
              />
            ))
          )}
        </div>
      </div>
    </div>
  );
}
