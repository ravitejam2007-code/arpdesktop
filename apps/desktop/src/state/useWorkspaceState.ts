import { useCallback, useEffect, useRef, useState } from "react";
import {
  closeProject,
  getActiveProject,
  getProjectGitStatus,
  normalizeIpcError,
  openProject,
  pickWorkspaceDirectory,
} from "../ipc";
import type { ErrorEnvelope, GitStatusSummary, ProjectSummary } from "../types/ipc";

export interface WorkspaceState {
  activeProject: ProjectSummary | null;
  gitStatus: GitStatusSummary | null;
  recentProjects: ProjectSummary[];
  loading: boolean;
  gitRefreshing: boolean;
  error: ErrorEnvelope | null;
  accessibilityWarning: string | null;
}

export interface WorkspaceActions {
  openViaPicker: () => Promise<void>;
  openPath: (selectedPath: string) => Promise<void>;
  closeActiveProject: () => Promise<void>;
  refreshGitStatus: () => Promise<void>;
  clearError: () => void;
}

export function useWorkspaceState(): WorkspaceState & WorkspaceActions {
  const [activeProject, setActiveProject] = useState<ProjectSummary | null>(null);
  const [gitStatus, setGitStatus] = useState<GitStatusSummary | null>(null);
  const [recentProjects, setRecentProjects] = useState<ProjectSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [gitRefreshing, setGitRefreshing] = useState(false);
  const [error, setError] = useState<ErrorEnvelope | null>(null);
  const [accessibilityWarning, setAccessibilityWarning] = useState<string | null>(null);

  // Monotonic request ID guards against stale async responses overwriting newer workspace selections.
  const requestSeqRef = useRef(0);
  const gitSeqRef = useRef(0);
  const activeProjectIdRef = useRef<string | null>(null);

  useEffect(() => {
    activeProjectIdRef.current = activeProject?.id ?? null;
  }, [activeProject]);

  useEffect(() => {
    const reqId = ++requestSeqRef.current;
    let mounted = true;

    void (async () => {
      try {
        const res = await getActiveProject();
        if (!mounted || reqId !== requestSeqRef.current) return;
        setActiveProject(res.active_project);
        setGitStatus(res.git_status);
        setRecentProjects(res.recent_projects);
        setAccessibilityWarning(res.accessibility_error);
        setError(null);
      } catch (err) {
        if (!mounted || reqId !== requestSeqRef.current) return;
        setError(normalizeIpcError(err));
      } finally {
        if (mounted && reqId === requestSeqRef.current) {
          setLoading(false);
        }
      }
    })();

    return () => {
      mounted = false;
    };
  }, []);

  const openPath = useCallback(async (selectedPath: string) => {
    const reqId = ++requestSeqRef.current;
    setLoading(true);
    setError(null);
    setAccessibilityWarning(null);
    try {
      const res = await openProject(selectedPath);
      if (reqId !== requestSeqRef.current) return;
      setActiveProject(res.project);
      setGitStatus(res.git_status);
      setRecentProjects(res.recent_projects);
    } catch (err) {
      if (reqId !== requestSeqRef.current) return;
      setError(normalizeIpcError(err));
    } finally {
      if (reqId === requestSeqRef.current) {
        setLoading(false);
      }
    }
  }, []);

  const openViaPicker = useCallback(async () => {
    setError(null);
    try {
      const picked = await pickWorkspaceDirectory();
      if (picked === null) {
        // User cancelled native picker; preserve existing workspace state cleanly.
        return;
      }
      await openPath(picked);
    } catch (err) {
      setError(normalizeIpcError(err));
    }
  }, [openPath]);

  const closeActiveProject = useCallback(async () => {
    const currentId = activeProjectIdRef.current;
    if (!currentId) return;

    const reqId = ++requestSeqRef.current;
    setLoading(true);
    setError(null);
    setAccessibilityWarning(null);
    try {
      const res = await closeProject(currentId);
      if (reqId !== requestSeqRef.current) return;
      setActiveProject(res.active_project);
      setGitStatus(res.git_status);
      setRecentProjects(res.recent_projects);
    } catch (err) {
      if (reqId !== requestSeqRef.current) return;
      setError(normalizeIpcError(err));
    } finally {
      if (reqId === requestSeqRef.current) {
        setLoading(false);
      }
    }
  }, []);

  const refreshGitStatus = useCallback(async () => {
    const currentId = activeProjectIdRef.current;
    if (!currentId) return;

    const gitReqId = ++gitSeqRef.current;
    const workspaceReqSnapshot = requestSeqRef.current;
    setGitRefreshing(true);
    setError(null);
    try {
      const summary = await getProjectGitStatus(currentId);
      if (
        gitReqId !== gitSeqRef.current ||
        workspaceReqSnapshot !== requestSeqRef.current ||
        activeProjectIdRef.current !== currentId
      ) {
        return;
      }
      setGitStatus(summary);
      setAccessibilityWarning(null);
    } catch (err) {
      if (gitReqId !== gitSeqRef.current || workspaceReqSnapshot !== requestSeqRef.current) {
        return;
      }
      setError(normalizeIpcError(err));
    } finally {
      if (gitReqId === gitSeqRef.current) {
        setGitRefreshing(false);
      }
    }
  }, []);

  const clearError = useCallback(() => {
    setError(null);
    setAccessibilityWarning(null);
  }, []);

  return {
    activeProject,
    gitStatus,
    recentProjects,
    loading,
    gitRefreshing,
    error,
    accessibilityWarning,
    openViaPicker,
    openPath,
    closeActiveProject,
    refreshGitStatus,
    clearError,
  };
}
