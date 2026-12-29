import { invoke } from "@tauri-apps/api/core";
import type {
  AgentMode,
  ContentSearchResponse,
  ContextAttachmentInput,
  ContextEntryKind,
  ContextPreviewResponse,
  ContextSearchResponse,
  DirectoryListingResponse,
  FileReadResponse,
  ProviderId,
} from "../types/ipc";

export async function contextSearch(params: {
  projectId: string;
  query: string;
  kindFilter?: ContextEntryKind;
  limit?: number;
}): Promise<ContextSearchResponse> {
  return invoke<ContextSearchResponse>("context_search", {
    projectId: params.projectId,
    query: params.query,
    ...(params.kindFilter !== undefined ? { kindFilter: params.kindFilter } : {}),
    ...(params.limit !== undefined ? { limit: params.limit } : {}),
  });
}

export async function contextResolve(params: {
  projectId: string;
  refs: ContextAttachmentInput[];
  mode?: AgentMode;
  providerId?: ProviderId;
  modelId?: string;
  sessionId?: string;
  promptText?: string;
}): Promise<ContextPreviewResponse> {
  return invoke<ContextPreviewResponse>("context_resolve", {
    projectId: params.projectId,
    refs: params.refs,
    ...(params.mode !== undefined ? { mode: params.mode } : {}),
    ...(params.providerId !== undefined ? { providerId: params.providerId } : {}),
    ...(params.modelId !== undefined ? { modelId: params.modelId } : {}),
    ...(params.sessionId !== undefined ? { sessionId: params.sessionId } : {}),
    ...(params.promptText !== undefined ? { promptText: params.promptText } : {}),
  });
}

export async function workspaceListDir(params: {
  projectId: string;
  relativePath?: string;
  limit?: number;
}): Promise<DirectoryListingResponse> {
  return invoke<DirectoryListingResponse>("workspace_list_dir", {
    projectId: params.projectId,
    ...(params.relativePath !== undefined ? { relativePath: params.relativePath } : {}),
    ...(params.limit !== undefined ? { limit: params.limit } : {}),
  });
}

export async function workspaceReadFile(params: {
  projectId: string;
  relativePath: string;
  startLine?: number;
  endLine?: number;
}): Promise<FileReadResponse> {
  return invoke<FileReadResponse>("workspace_read_file", {
    projectId: params.projectId,
    relativePath: params.relativePath,
    ...(params.startLine !== undefined ? { startLine: params.startLine } : {}),
    ...(params.endLine !== undefined ? { endLine: params.endLine } : {}),
  });
}

export async function workspaceSearchContent(params: {
  projectId: string;
  query: string;
  caseSensitive?: boolean;
  isRegex?: boolean;
  limit?: number;
}): Promise<ContentSearchResponse> {
  return invoke<ContentSearchResponse>("workspace_search_content", {
    projectId: params.projectId,
    query: params.query,
    ...(params.caseSensitive !== undefined ? { caseSensitive: params.caseSensitive } : {}),
    ...(params.isRegex !== undefined ? { isRegex: params.isRegex } : {}),
    ...(params.limit !== undefined ? { limit: params.limit } : {}),
  });
}
