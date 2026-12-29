import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { normalizeIpcError } from "./client";
import type { ActiveProjectResponse, GitStatusSummary, ProjectOpenResponse } from "../types/ipc";

/**
 * Opens the native OS directory picker via `tauri-plugin-dialog` (`dialog:allow-open`).
 * Returns `null` when the user cancels selection.
 */
export async function pickWorkspaceDirectory(): Promise<string | null> {
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "Select ARPCODE Project Folder",
    });
    if (typeof selected === "string" && selected.trim().length > 0) {
      return selected;
    }
    return null;
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

export async function openProject(selectedPath: string): Promise<ProjectOpenResponse> {
  try {
    return await invoke<ProjectOpenResponse>("project_open", {
      selectedPath,
    });
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

export async function getActiveProject(): Promise<ActiveProjectResponse> {
  try {
    return await invoke<ActiveProjectResponse>("project_get_active");
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

export async function closeProject(projectId: string): Promise<ActiveProjectResponse> {
  try {
    return await invoke<ActiveProjectResponse>("project_close", {
      projectId,
    });
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

export async function getProjectGitStatus(projectId: string): Promise<GitStatusSummary> {
  try {
    return await invoke<GitStatusSummary>("project_get_git_status", {
      projectId,
    });
  } catch (err) {
    throw normalizeIpcError(err);
  }
}
