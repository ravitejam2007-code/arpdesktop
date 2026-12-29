import { invoke } from "@tauri-apps/api/core";
import type { GitDiffResponse } from "../types/ipc";

export async function diffGet(params: {
  projectId: string;
  sessionId?: string;
  patchId?: string;
}): Promise<GitDiffResponse> {
  return invoke<GitDiffResponse>("diff_get", {
    projectId: params.projectId,
    ...(params.sessionId !== undefined ? { sessionId: params.sessionId } : {}),
    ...(params.patchId !== undefined ? { patchId: params.patchId } : {}),
  });
}
