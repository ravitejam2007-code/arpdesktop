import { Arc } from "loading-dev";
import { useEffect } from "react";
import { IconClose, IconRefresh } from "../../components/ui/Icons";
import type { ErrorEnvelope, GitDiffResponse } from "../../types/ipc";

interface GitDiffDialogProps {
  open: boolean;
  diff: GitDiffResponse | null;
  loading: boolean;
  error: ErrorEnvelope | null;
  onRefresh: () => void;
  onClose: () => void;
}

export function GitDiffDialog({
  open,
  diff,
  loading,
  error,
  onRefresh,
  onClose,
}: GitDiffDialogProps) {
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
        aria-label="Workspace Git diff viewer"
      >
        <div className="arp-settings-header">
          <div>
            <h2 className="arp-settings-title">Workspace Git Diff (Read-Only)</h2>
            <p className="arp-settings-subtitle">
              {diff?.branch ? `Branch: ${diff.branch} · ` : ""}
              Inspects staged and unstaged Git changes locally without modifying workspace files.
            </p>
          </div>
          <div className="arp-history-header-actions">
            <button type="button" className="arp-mini-btn" disabled={loading} onClick={onRefresh}>
              <IconRefresh />
              <span>{loading ? "Refreshing…" : "Refresh"}</span>
            </button>
            <button
              type="button"
              className="arp-icon-close-btn"
              aria-label="Close Git diff viewer"
              onClick={onClose}
            >
              <IconClose />
            </button>
          </div>
        </div>

        {error ? (
          <div className="arp-home-alert arp-home-alert--error" role="alert">
            <span>
              {error.code}: {error.message}
            </span>
          </div>
        ) : loading && !diff ? (
          <div className="arp-empty-state arp-loading-inline">
            <Arc size={16} />
            <span>Inspecting Git working tree…</span>
          </div>
        ) : !diff ? (
          <div className="arp-empty-state">No workspace selected.</div>
        ) : diff.availability !== "repository" ? (
          <div className="arp-empty-state">
            {diff.error_message ?? "Selected folder is not a Git repository."}
          </div>
        ) : (
          <>
            <div className="arp-diff-summary-bar">
              <span>
                Files: <strong>{diff.files.length}</strong>
              </span>
              <span className="arp-diff-count-add">+{diff.total_additions} added</span>
              <span className="arp-diff-count-del">-{diff.total_deletions} removed</span>
              {diff.truncated && <span className="arp-cap-pill arp-cap-pill--warn">Truncated</span>}
            </div>

            {diff.excluded_sensitive_files.length > 0 && (
              <div className="arp-turn-notice" role="status">
                Excluded sensitive files from diff display:{" "}
                <code>{diff.excluded_sensitive_files.join(", ")}</code>
              </div>
            )}

            {diff.is_clean || diff.files.length === 0 ? (
              <div className="arp-empty-state">
                Working tree is clean (no staged or unstaged diffs).
              </div>
            ) : (
              <div className="arp-diff-file-list">
                {diff.files.map((file, idx) => (
                  <section
                    key={`${file.staged ? "staged" : "unstaged"}:${file.relative_path}:${idx}`}
                    className="arp-diff-file-card"
                    aria-label={`Diff for ${file.relative_path}`}
                  >
                    <div className="arp-diff-file-header">
                      <div className="arp-diff-file-title">
                        <span className="arp-preview-path">
                          {file.old_path
                            ? `${file.old_path} → ${file.relative_path}`
                            : file.relative_path}
                        </span>
                        <span className="arp-cap-pill">{file.staged ? "Staged" : "Unstaged"}</span>
                        <span className="arp-cap-pill">{file.change_type}</span>
                      </div>
                      <div className="arp-diff-file-counts">
                        <span className="arp-diff-count-add">+{file.additions}</span>
                        <span className="arp-diff-count-del">-{file.deletions}</span>
                      </div>
                    </div>

                    {file.is_binary ? (
                      <div className="arp-diff-binary-note">
                        Binary file changed (preview omitted).
                      </div>
                    ) : (
                      <div className="arp-diff-hunks">
                        {file.hunks.map((hunk, hIdx) => (
                          <div key={hIdx} className="arp-diff-hunk">
                            <div className="arp-diff-hunk-header">{hunk.header}</div>
                            {hunk.lines.map((line, lIdx) => (
                              <div
                                key={lIdx}
                                className={`arp-diff-line arp-diff-line--${line.kind}`}
                              >
                                <span className="arp-diff-ln">{line.old_line ?? ""}</span>
                                <span className="arp-diff-ln">{line.new_line ?? ""}</span>
                                <span className="arp-diff-prefix" aria-hidden="true">
                                  {line.kind === "add" ? "+" : line.kind === "del" ? "-" : " "}
                                </span>
                                <span className="arp-diff-text">{line.text}</span>
                              </div>
                            ))}
                          </div>
                        ))}
                        {file.truncated && (
                          <div className="arp-diff-binary-note">
                            Diff output truncated at display limit.
                          </div>
                        )}
                      </div>
                    )}
                  </section>
                ))}
              </div>
            )}
          </>
        )}
      </div>
    </div>
  );
}
