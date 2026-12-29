import { useEffect, useRef, useState } from "react";
import { IconChevronDown, IconFolder, IconRefresh } from "../../components/ui/Icons";
import type { ProjectSummary } from "../../types/ipc";

interface ProjectSelectorProps {
  activeProject: ProjectSummary | null;
  recentProjects: ProjectSummary[];
  loading: boolean;
  onOpenFolderPicker: () => void;
  onSelectRecent: (canonicalPath: string) => void;
  onRefreshGit: () => void;
  onCloseProject: () => void;
}

export function ProjectSelector({
  activeProject,
  recentProjects,
  loading,
  onOpenFolderPicker,
  onSelectRecent,
  onRefreshGit,
  onCloseProject,
}: ProjectSelectorProps) {
  const [menuOpen, setMenuOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!menuOpen) return;

    const handlePointerDown = (event: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(event.target as Node)) {
        setMenuOpen(false);
      }
    };

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setMenuOpen(false);
      }
    };

    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [menuOpen]);

  const otherRecent = recentProjects.filter((p) => p.id !== activeProject?.id);
  const hasMenuChoices = Boolean(activeProject) || otherRecent.length > 0;

  const handlePrimaryClick = () => {
    if (!hasMenuChoices) {
      onOpenFolderPicker();
      return;
    }
    setMenuOpen((prev) => !prev);
  };

  return (
    <div className="arp-project-selector" ref={containerRef}>
      <button
        type="button"
        className="arp-meta-trigger"
        aria-haspopup={hasMenuChoices ? "menu" : undefined}
        aria-expanded={hasMenuChoices ? menuOpen : undefined}
        aria-busy={loading}
        aria-label={
          activeProject ? `Workspace: ${activeProject.display_name}` : "Open local project folder"
        }
        onClick={handlePrimaryClick}
      >
        <IconFolder className="arp-icon arp-meta-icon" />
        <span className="arp-project-name">
          {loading
            ? "Loading workspace..."
            : activeProject
              ? activeProject.display_name
              : "Open project folder"}
        </span>
        <IconChevronDown className="arp-icon arp-icon--sm arp-meta-chevron" />
      </button>

      {menuOpen && (
        <div className="arp-menu-popover" role="menu" aria-label="Workspace actions">
          <button
            type="button"
            role="menuitem"
            className="arp-menu-item"
            onClick={() => {
              setMenuOpen(false);
              onOpenFolderPicker();
            }}
          >
            <span>Open folder…</span>
          </button>

          {activeProject && (
            <>
              <button
                type="button"
                role="menuitem"
                className="arp-menu-item"
                onClick={() => {
                  setMenuOpen(false);
                  onRefreshGit();
                }}
              >
                <span>Refresh Git status</span>
                <IconRefresh />
              </button>

              <button
                type="button"
                role="menuitem"
                className="arp-menu-item arp-menu-item--danger"
                onClick={() => {
                  setMenuOpen(false);
                  onCloseProject();
                }}
              >
                <span>Close workspace</span>
              </button>
            </>
          )}

          {otherRecent.length > 0 && (
            <>
              <div className="arp-menu-divider" role="separator" />
              <div className="arp-menu-heading">Recent workspaces</div>
              {otherRecent.map((proj) => (
                <button
                  key={proj.id}
                  type="button"
                  role="menuitem"
                  className="arp-menu-item arp-menu-item--recent"
                  title={proj.canonical_path}
                  onClick={() => {
                    setMenuOpen(false);
                    onSelectRecent(proj.canonical_path);
                  }}
                >
                  <span className="arp-menu-item-title">{proj.display_name}</span>
                  <span className="arp-menu-item-path">{proj.canonical_path}</span>
                </button>
              ))}
            </>
          )}
        </div>
      )}
    </div>
  );
}
