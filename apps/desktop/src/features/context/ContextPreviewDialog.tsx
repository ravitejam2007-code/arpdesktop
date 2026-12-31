import { Arc } from "loading-dev";
import { useEffect } from "react";
import { IconClose, IconTrash } from "../../components/ui/Icons";
import type { ContextPreviewResponse, ProviderId } from "../../types/ipc";

interface ContextPreviewDialogProps {
  open: boolean;
  preview: ContextPreviewResponse | null;
  providerId: ProviderId;
  modelId: string;
  loading: boolean;
  onClose: () => void;
  onRemoveSource: (sourceRef: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  return `${(bytes / 1024).toFixed(1)} KB`;
}

export function ContextPreviewDialog({
  open,
  preview,
  providerId,
  modelId,
  loading,
  onClose,
  onRemoveSource,
}: ContextPreviewDialogProps) {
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

  const budget = preview?.budget;

  return (
    <div
      className="arp-modal-backdrop"
      role="presentation"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="arp-settings-dialog arp-context-preview-dialog"
        role="dialog"
        aria-label="Context preview and budget"
      >
        <div className="arp-settings-header">
          <div>
            <h2 className="arp-settings-title">Attached Context Preview</h2>
            <p className="arp-settings-subtitle">
              Local preview only — nothing is transmitted to <strong>{providerId}</strong> (
              {modelId || "default"}) until you send your prompt.
            </p>
          </div>
          <button
            type="button"
            className="arp-icon-close-btn"
            aria-label="Close context preview"
            onClick={onClose}
          >
            <IconClose />
          </button>
        </div>

        {loading && !preview ? (
          <div className="arp-empty-state arp-loading-inline">
            <Arc size={16} />
            <span>Resolving attached workspace files…</span>
          </div>
        ) : !preview ? (
          <div className="arp-empty-state">No context attachments selected.</div>
        ) : (
          <>
            {budget && (
              <div
                className={`arp-budget-card ${budget.exceeds_budget ? "is-over-budget" : ""}`}
                role="status"
              >
                <div className="arp-budget-row">
                  <span>
                    Estimated total:{" "}
                    <strong>~{budget.total_estimated_tokens.toLocaleString()}</strong> /{" "}
                    {budget.available_input_tokens.toLocaleString()} input tokens{" "}
                    {!budget.context_window_is_known && "(conservative fallback window)"}
                  </span>
                  <span>
                    {formatBytes(budget.total_context_bytes)} /{" "}
                    {formatBytes(budget.max_context_bytes)}
                  </span>
                </div>
                <div className="arp-budget-sub">
                  Attached files: {preview.included_files.length} / {budget.max_context_files} ·{" "}
                  Context est.: ~{budget.context_tokens_est.toLocaleString()} tok · History/System
                  est.: ~{budget.system_and_history_tokens_est.toLocaleString()} tok
                </div>
              </div>
            )}

            {preview.warnings.length > 0 && (
              <div className="arp-home-alert arp-home-alert--error" role="alert">
                <span>{preview.warnings.join(" ")}</span>
              </div>
            )}

            <div className="arp-preview-section">
              <h3 className="arp-preview-heading">
                Included Files ({preview.included_files.length})
              </h3>
              {preview.included_files.length === 0 ? (
                <div className="arp-empty-state">No eligible files included.</div>
              ) : (
                <div className="arp-preview-list">
                  {preview.included_files.map((file) => (
                    <div key={file.relative_path} className="arp-preview-row">
                      <div className="arp-preview-row-main">
                        <span className="arp-preview-path">{file.relative_path}</span>
                        <span className="arp-preview-meta">
                          {formatBytes(file.size_bytes)} · ~{file.estimated_tokens} tok
                          {file.truncated ? " · Truncated" : ""}
                          {file.stale_since_preview ? " · Changed on disk" : ""}
                        </span>
                      </div>
                      <button
                        type="button"
                        className="arp-row-icon-btn arp-row-icon-btn--danger"
                        aria-label={`Remove ${file.source_ref} from context`}
                        onClick={() => onRemoveSource(file.source_ref)}
                      >
                        <IconTrash />
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>

            {preview.excluded_items.length > 0 && (
              <div className="arp-preview-section">
                <h3 className="arp-preview-heading">
                  Excluded Items ({preview.excluded_items.length})
                </h3>
                <div className="arp-preview-list">
                  {preview.excluded_items.map((ex) => (
                    <div key={ex.relative_path} className="arp-preview-row is-excluded">
                      <div className="arp-preview-row-main">
                        <span className="arp-preview-path">{ex.relative_path}</span>
                        <span className="arp-preview-reason">{ex.reason}</span>
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </>
        )}
      </div>
    </div>
  );
}
