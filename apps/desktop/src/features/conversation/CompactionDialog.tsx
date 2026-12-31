import { Arc } from "loading-dev";
import { useEffect } from "react";
import { IconClose } from "../../components/ui/Icons";
import type { ErrorEnvelope, ProviderId, SessionSummaryRecord } from "../../types/ipc";

interface CompactionDialogProps {
  open: boolean;
  messageCount: number;
  providerId: ProviderId;
  providerName: string;
  modelId: string;
  latestSummary: SessionSummaryRecord | null;
  compacting: boolean;
  error: ErrorEnvelope | null;
  onConfirm: () => void;
  onCancel: () => void;
  onClose: () => void;
}

export function CompactionDialog({
  open,
  messageCount,
  providerId,
  providerName,
  modelId,
  latestSummary,
  compacting,
  error,
  onConfirm,
  onCancel,
  onClose,
}: CompactionDialogProps) {
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        if (compacting) onCancel();
        else onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, compacting, onCancel, onClose]);

  if (!open) return null;

  const isFake = providerId === "fake";

  return (
    <div
      className="arp-modal-backdrop"
      role="presentation"
      onClick={(e) => {
        if (e.target === e.currentTarget && !compacting) onClose();
      }}
    >
      <div
        className="arp-settings-dialog arp-compact-dialog"
        role="dialog"
        aria-label="Compact conversation (/compact)"
      >
        <div className="arp-settings-header">
          <div>
            <h2 className="arp-settings-title">Compact Conversation (/compact)</h2>
            <p className="arp-settings-subtitle">
              Generates a non-destructive summary in SQLite while keeping all {messageCount}{" "}
              original messages intact.
            </p>
          </div>
          <button
            type="button"
            className="arp-icon-close-btn"
            aria-label="Close compaction dialog"
            disabled={compacting}
            onClick={onClose}
          >
            <IconClose />
          </button>
        </div>

        <div className="arp-budget-card">
          <div className="arp-budget-row">
            <span>
              Provider: <strong>{providerName}</strong> ({modelId || "default"})
            </span>
            <span>{messageCount} messages preserved</span>
          </div>
          <div className="arp-budget-sub">
            {isFake
              ? "Offline Test Mode: FakeProvider generates a deterministic local summary with zero external network traffic."
              : "Cloud API Notice: Confirming sends conversation history to the selected cloud provider and may consume API credits."}
          </div>
        </div>

        {latestSummary && (
          <div className="arp-preview-section">
            <h3 className="arp-preview-heading">
              Latest Stored Summary (covered through message #{latestSummary.covered_until_sequence}
              )
            </h3>
            <div className="arp-compact-summary-box">{latestSummary.summary_text}</div>
          </div>
        )}

        {error && (
          <div className="arp-home-alert arp-home-alert--error" role="alert">
            <span>
              {error.code}: {error.message}
            </span>
          </div>
        )}

        <div className="arp-actions">
          {compacting ? (
            <button
              type="button"
              className="arp-btn arp-btn--secondary arp-loading-inline"
              onClick={onCancel}
            >
              <Arc size={14} />
              <span>Cancel compaction</span>
            </button>
          ) : (
            <>
              <button
                type="button"
                className="arp-btn arp-btn--primary"
                disabled={messageCount === 0}
                onClick={onConfirm}
              >
                Compact conversation
              </button>
              <button type="button" className="arp-btn arp-btn--secondary" onClick={onClose}>
                Close
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
