import { useState } from "react";
import type { AgentMode, PatchRecord } from "../../types/ipc";

interface PatchReviewCardProps {
  patch: PatchRecord;
  mode: AgentMode;
  resolving?: boolean;
  onApprove: (approvalId: string, actionHash: string) => void;
  onReject: (patchId: string, approvalId?: string, actionHash?: string) => void;
  onRequestRevert: (patchId: string) => void;
}

function getPatchStatusBadge(status: PatchRecord["status"]): {
  label: string;
  tone: "clean" | "warning" | "danger" | "muted";
} {
  switch (status) {
    case "awaiting_approval":
    case "proposed":
      return { label: "Needs approval", tone: "warning" };
    case "approved":
      return { label: "Approved", tone: "warning" };
    case "applied":
      return { label: "Applied", tone: "clean" };
    case "reverted":
      return { label: "Reverted", tone: "muted" };
    case "rejected":
      return { label: "Rejected", tone: "muted" };
    case "stale":
      return { label: "Stale conflict", tone: "danger" };
    case "failed":
      return { label: "Failed", tone: "danger" };
  }
}

export function PatchReviewCard({
  patch,
  mode,
  resolving = false,
  onApprove,
  onReject,
  onRequestRevert,
}: PatchReviewCardProps) {
  const [expanded, setExpanded] = useState(true);
  const badge = getPatchStatusBadge(patch.status);
  const pendingApproval =
    patch.approval && patch.approval.status === "pending" ? patch.approval : null;
  const isPendingRevert = pendingApproval?.action_kind === "revert_patch";
  const isPlanBlocked = mode === "plan";

  const totalAdd = patch.files.reduce((acc, f) => acc + f.additions, 0);
  const totalDel = patch.files.reduce((acc, f) => acc + f.deletions, 0);

  return (
    <section
      className="arp-patch-card"
      aria-label={`Patch review: ${patch.description || patch.id}`}
    >
      <div className="arp-patch-header">
        <div className="arp-patch-title-row">
          <span className="arp-patch-kind-label">
            {isPendingRevert ? "Revert Approval Request" : "AI Patch Proposal"}
          </span>
          <span className={`arp-tool-status arp-tool-status--${badge.tone}`}>
            {isPendingRevert ? "Revert pending" : badge.label}
          </span>
        </div>
        <div className="arp-patch-stats">
          <span className="arp-diff-stat-add">+{totalAdd}</span>
          <span className="arp-diff-stat-del">-{totalDel}</span>
          <button
            type="button"
            className="arp-inline-link-btn"
            onClick={() => setExpanded((prev) => !prev)}
          >
            {expanded ? "Hide diff" : "Show diff"}
          </button>
        </div>
      </div>

      {patch.description && <p className="arp-patch-desc">{patch.description}</p>}

      {expanded && (
        <div className="arp-patch-files">
          {patch.files.map((file) => (
            <div key={file.id} className="arp-diff-file">
              <div className="arp-diff-file-header">
                <div className="arp-diff-file-left">
                  <span className="arp-diff-change-badge">{file.operation}</span>
                  <span className="arp-diff-file-path">{file.relative_path}</span>
                </div>
                <div className="arp-diff-file-stats">
                  <span className="arp-diff-stat-add">+{file.additions}</span>
                  <span className="arp-diff-stat-del">-{file.deletions}</span>
                </div>
              </div>
              <div className="arp-diff-hunks">
                <div className="arp-diff-lines">
                  {file.unified_diff.split("\n").map((line, idx) => {
                    const isAdd = line.startsWith("+") && !line.startsWith("+++");
                    const isDel = line.startsWith("-") && !line.startsWith("---");
                    const isHeader =
                      line.startsWith("@@") || line.startsWith("---") || line.startsWith("+++");
                    return (
                      <div
                        key={idx}
                        className={`arp-diff-line ${isAdd ? "arp-diff-line--add" : isDel ? "arp-diff-line--del" : isHeader ? "arp-diff-hunk-header" : ""}`}
                      >
                        <span className="arp-diff-ln" />
                        <span className="arp-diff-ln" />
                        <span className="arp-diff-sigil" aria-hidden="true">
                          {isAdd ? "+" : isDel ? "-" : " "}
                        </span>
                        <span>{isAdd || isDel ? line.slice(1) : line}</span>
                      </div>
                    );
                  })}
                </div>
              </div>
            </div>
          ))}
        </div>
      )}

      {patch.outcome_summary && (
        <div
          className={`arp-patch-outcome ${patch.status === "stale" || patch.status === "failed" ? "arp-patch-outcome--warn" : ""}`}
          role={patch.status === "stale" || patch.status === "failed" ? "alert" : "status"}
        >
          {patch.outcome_summary}
        </div>
      )}

      {pendingApproval && (
        <div className="arp-patch-actions">
          {isPlanBlocked && (
            <span className="arp-patch-plan-note">
              Plan mode is read-only. Switch to Build mode to apply or revert.
            </span>
          )}
          <div className="arp-patch-action-btns">
            <button
              type="button"
              className="arp-btn arp-btn--ghost"
              disabled={resolving}
              onClick={() => onReject(patch.id, pendingApproval.id, pendingApproval.action_hash)}
            >
              Reject
            </button>
            <button
              type="button"
              className="arp-btn arp-btn--primary"
              disabled={resolving || isPlanBlocked}
              onClick={() => onApprove(pendingApproval.id, pendingApproval.action_hash)}
            >
              {resolving ? "Working…" : isPendingRevert ? "Approve & Revert" : "Approve & Apply"}
            </button>
          </div>
        </div>
      )}

      {!pendingApproval && patch.status === "applied" && (
        <div className="arp-patch-actions">
          <span className="arp-patch-applied-note">
            Postimage verified · Tracked for controlled revert
          </span>
          <button
            type="button"
            className="arp-btn arp-btn--ghost"
            disabled={resolving || isPlanBlocked}
            onClick={() => onRequestRevert(patch.id)}
          >
            Request Revert
          </button>
        </div>
      )}
    </section>
  );
}
