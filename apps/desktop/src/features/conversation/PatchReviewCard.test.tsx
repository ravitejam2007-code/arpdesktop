import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { PatchRecord, ToolRunRecord } from "../../types/ipc";
import { PatchReviewCard } from "./PatchReviewCard";
import { ToolActivityCard } from "./ToolActivityCard";

const samplePatch: PatchRecord = {
  id: "patch-1",
  turn_id: "turn-1",
  session_id: "sess-1",
  project_id: "proj-1",
  description: "Update greet() in src/main.ts",
  status: "awaiting_approval",
  patch_hash: "hash-abc",
  outcome_summary: null,
  created_at: "2026-12-30T12:00:00Z",
  applied_at: null,
  reverted_at: null,
  files: [
    {
      id: "pf-1",
      patch_id: "patch-1",
      relative_path: "src/main.ts",
      operation: "modify",
      unified_diff: "--- a/src/main.ts\n+++ b/src/main.ts\n@@ -1,1 +1,1 @@\n-old\n+new",
      preimage_hash: "pre-1",
      postimage_hash: "post-1",
      additions: 1,
      deletions: 1,
    },
  ],
  approval: {
    id: "app-1",
    session_id: "sess-1",
    turn_id: "turn-1",
    action_kind: "apply_patch",
    target_id: "patch-1",
    action_hash: "hash-abc",
    status: "pending",
    created_at: "2026-12-30T12:00:00Z",
    decided_at: null,
  },
};

describe("Slice 7 ToolActivityCard & PatchReviewCard", () => {
  it("renders tool status, arguments, and truncation badge", () => {
    const run: ToolRunRecord = {
      id: "tr-1",
      turn_id: "turn-1",
      tool_name: "read_file",
      input_summary: "src/main.ts",
      status: "succeeded",
      started_at: "2026-12-30T12:00:00Z",
      ended_at: "2026-12-30T12:00:01Z",
      result_summary: "Read 12 lines from 'src/main.ts'.",
      output_truncated: true,
      exit_code: null,
      error_code: null,
    };

    render(<ToolActivityCard toolRun={run} />);
    expect(screen.getByText("read_file")).toBeInTheDocument();
    expect(screen.getByText("Completed")).toBeInTheDocument();
    expect(screen.getByText("Truncated")).toBeInTheDocument();
  });

  it("blocks Approve & Apply in Plan mode and enables it in Build mode", () => {
    const onApprove = vi.fn();
    const onReject = vi.fn();
    const onRevert = vi.fn();

    const { rerender } = render(
      <PatchReviewCard
        patch={samplePatch}
        mode="plan"
        onApprove={onApprove}
        onReject={onReject}
        onRequestRevert={onRevert}
      />
    );

    expect(screen.getByRole("button", { name: "Approve & Apply" })).toBeDisabled();
    expect(screen.getByText(/Plan mode is read-only/)).toBeInTheDocument();

    rerender(
      <PatchReviewCard
        patch={samplePatch}
        mode="build"
        onApprove={onApprove}
        onReject={onReject}
        onRequestRevert={onRevert}
      />
    );

    const approveBtn = screen.getByRole("button", { name: "Approve & Apply" });
    expect(approveBtn).toBeEnabled();
    fireEvent.click(approveBtn);
    expect(onApprove).toHaveBeenCalledWith("app-1", "hash-abc");

    fireEvent.click(screen.getByRole("button", { name: "Reject" }));
    expect(onReject).toHaveBeenCalledWith("patch-1", "app-1", "hash-abc");
  });

  it("exposes Request Revert on applied patches and alert on stale conflict", () => {
    const onRevert = vi.fn();
    const appliedPatch: PatchRecord = {
      ...samplePatch,
      status: "applied",
      approval: { ...samplePatch.approval!, status: "approved" },
    };

    const { rerender } = render(
      <PatchReviewCard
        patch={appliedPatch}
        mode="build"
        onApprove={vi.fn()}
        onReject={vi.fn()}
        onRequestRevert={onRevert}
      />
    );

    fireEvent.click(screen.getByRole("button", { name: "Request Revert" }));
    expect(onRevert).toHaveBeenCalledWith("patch-1");

    const stalePatch: PatchRecord = {
      ...samplePatch,
      status: "stale",
      outcome_summary: "Stale patch: 'src/main.ts' changed on disk since proposal.",
      approval: { ...samplePatch.approval!, status: "stale" },
    };

    rerender(
      <PatchReviewCard
        patch={stalePatch}
        mode="build"
        onApprove={vi.fn()}
        onReject={vi.fn()}
        onRequestRevert={onRevert}
      />
    );

    expect(screen.getByRole("alert")).toHaveTextContent("changed on disk");
  });
});
