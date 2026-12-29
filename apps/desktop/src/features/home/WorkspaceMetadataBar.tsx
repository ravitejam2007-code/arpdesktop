import type { GitStatusSummary, ProjectSummary } from "../../types/ipc";
import { GitBranchIndicator } from "./GitBranchIndicator";
import { GitStatusIndicator } from "./GitStatusIndicator";
import { ProjectSelector } from "./ProjectSelector";

interface WorkspaceMetadataBarProps {
  activeProject: ProjectSummary | null;
  gitStatus: GitStatusSummary | null;
  recentProjects: ProjectSummary[];
  loading: boolean;
  gitRefreshing: boolean;
  accessibilityWarning: string | null;
  onOpenFolderPicker: () => void;
  onSelectRecent: (canonicalPath: string) => void;
  onRefreshGit: () => void;
  onCloseProject: () => void;
}

export function WorkspaceMetadataBar({
  activeProject,
  gitStatus,
  recentProjects,
  loading,
  gitRefreshing,
  accessibilityWarning,
  onOpenFolderPicker,
  onSelectRecent,
  onRefreshGit,
  onCloseProject,
}: WorkspaceMetadataBarProps) {
  return (
    <div className="arp-workspace-bar" aria-label="Workspace metadata">
      <div className="arp-workspace-bar-left">
        <ProjectSelector
          activeProject={activeProject}
          recentProjects={recentProjects}
          loading={loading}
          onOpenFolderPicker={onOpenFolderPicker}
          onSelectRecent={onSelectRecent}
          onRefreshGit={onRefreshGit}
          onCloseProject={onCloseProject}
        />

        {activeProject && (
          <>
            <span className="arp-meta-sep" aria-hidden="true">
              /
            </span>
            <GitBranchIndicator gitStatus={gitStatus} />
            <GitStatusIndicator
              hasProject={true}
              gitStatus={gitStatus}
              loading={gitRefreshing}
              accessibilityWarning={accessibilityWarning}
            />
          </>
        )}
      </div>

      <div
        className="arp-workspace-path"
        title={activeProject ? activeProject.canonical_path : "No local workspace selected"}
      >
        {activeProject ? activeProject.canonical_path : "Select a local folder to start"}
      </div>
    </div>
  );
}
