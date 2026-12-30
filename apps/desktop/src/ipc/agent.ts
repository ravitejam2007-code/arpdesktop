import { invoke } from "@tauri-apps/api/core";
import type {
  ApprovalDecision,
  CommandExecutionRecord,
  PatchRecord,
  ToolRunRecord,
} from "../types/ipc";

export async function approvalResolve(params: {
  approvalId: string;
  actionHash: string;
  decision: ApprovalDecision;
}): Promise<PatchRecord> {
  return invoke<PatchRecord>("approval_resolve", {
    approvalId: params.approvalId,
    actionHash: params.actionHash,
    decision: params.decision,
  });
}

export async function patchApply(params: {
  approvalId: string;
  actionHash: string;
}): Promise<PatchRecord> {
  return invoke<PatchRecord>("patch_apply", {
    approvalId: params.approvalId,
    actionHash: params.actionHash,
  });
}

export async function patchReject(patchId: string): Promise<PatchRecord> {
  return invoke<PatchRecord>("patch_reject", { patchId });
}

export async function patchRevert(params: {
  patchId: string;
  approvalId?: string;
  actionHash?: string;
}): Promise<PatchRecord> {
  return invoke<PatchRecord>("patch_revert", {
    patchId: params.patchId,
    ...(params.approvalId !== undefined ? { approvalId: params.approvalId } : {}),
    ...(params.actionHash !== undefined ? { actionHash: params.actionHash } : {}),
  });
}

export async function patchList(sessionId: string): Promise<PatchRecord[]> {
  return invoke<PatchRecord[]>("patch_list", { sessionId });
}

export async function toolRunsList(sessionId: string): Promise<ToolRunRecord[]> {
  return invoke<ToolRunRecord[]>("tool_runs_list", { sessionId });
}

export async function commandResolveApproval(params: {
  approvalId: string;
  actionHash: string;
  decision: ApprovalDecision;
}): Promise<CommandExecutionRecord> {
  return invoke<CommandExecutionRecord>("command_resolve_approval", {
    approvalId: params.approvalId,
    actionHash: params.actionHash,
    decision: params.decision,
  });
}

export async function commandCancel(toolRunId: string): Promise<boolean> {
  return invoke<boolean>("command_cancel", { toolRunId });
}

export async function commandList(sessionId: string): Promise<CommandExecutionRecord[]> {
  return invoke<CommandExecutionRecord[]>("command_list", { sessionId });
}
