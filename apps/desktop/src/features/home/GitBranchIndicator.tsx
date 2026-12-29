import { IconGitBranch } from "../../components/ui/Icons";
import type { GitStatusSummary } from "../../types/ipc";

interface GitBranchIndicatorProps {
  gitStatus: GitStatusSummary | null;
}

export function GitBranchIndicator({ gitStatus }: GitBranchIndicatorProps) {
  if (!gitStatus || gitStatus.availability !== "repository") {
    return null;
  }

  const label = gitStatus.is_detached
    ? `HEAD (${gitStatus.branch ?? "detached"})`
    : (gitStatus.branch ?? "HEAD");

  return (
    <span className="arp-git-branch" title={gitStatus.is_detached ? "Detached HEAD" : "Git branch"}>
      <IconGitBranch className="arp-icon arp-meta-icon" />
      <span>{label}</span>
    </span>
  );
}
