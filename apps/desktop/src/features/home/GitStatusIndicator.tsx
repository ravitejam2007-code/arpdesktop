import type { GitStatusSummary } from "../../types/ipc";

interface GitStatusIndicatorProps {
  hasProject: boolean;
  gitStatus: GitStatusSummary | null;
  loading: boolean;
  accessibilityWarning: string | null;
}

export function GitStatusIndicator({
  hasProject,
  gitStatus,
  loading,
  accessibilityWarning,
}: GitStatusIndicatorProps) {
  if (!hasProject) {
    return null;
  }

  if (accessibilityWarning) {
    return (
      <span className="arp-git-status arp-git-status--error" title={accessibilityWarning}>
        <span className="arp-status-dot" aria-hidden="true" />
        <span>Directory unavailable</span>
      </span>
    );
  }

  if (loading) {
    return <span className="arp-git-status arp-git-status--muted">Checking Git…</span>;
  }

  if (!gitStatus) {
    return null;
  }

  if (gitStatus.availability === "git_unavailable") {
    return (
      <span
        className="arp-git-status arp-git-status--warning"
        title={gitStatus.error_message ?? "Git executable unavailable"}
      >
        <span className="arp-status-dot" aria-hidden="true" />
        <span>Git unavailable</span>
      </span>
    );
  }

  if (gitStatus.availability === "not_a_git_repository") {
    return <span className="arp-git-status arp-git-status--muted">Not a Git repository</span>;
  }

  if (gitStatus.is_clean) {
    return (
      <span className="arp-git-status arp-git-status--clean">
        <span className="arp-status-dot" aria-hidden="true" />
        <span>clean</span>
      </span>
    );
  }

  const breakdown = [
    gitStatus.staged_count > 0 ? `${gitStatus.staged_count} staged` : null,
    gitStatus.unstaged_count > 0 ? `${gitStatus.unstaged_count} unstaged` : null,
    gitStatus.untracked_count > 0 ? `${gitStatus.untracked_count} untracked` : null,
    gitStatus.conflicted_count > 0 ? `${gitStatus.conflicted_count} conflicted` : null,
  ]
    .filter(Boolean)
    .join(", ");

  return (
    <span className="arp-git-status arp-git-status--modified" title={breakdown || "Modified"}>
      <span className="arp-status-dot" aria-hidden="true" />
      <span>{gitStatus.changed_count} modified</span>
    </span>
  );
}
