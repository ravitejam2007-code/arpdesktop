import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { CommandExecutionRecord } from "../../types/ipc";
import { CommandExecutionCard } from "./CommandExecutionCard";

const pendingCmd: CommandExecutionRecord = {
  tool_run_id: "cmd-1",
  turn_id: "turn-1",
  session_id: "sess-1",
  command: {
    project_id: "proj-1",
    tool_run_id: "cmd-1",
    executable: "node",
    resolved_executable: "C:\\Program Files\\nodejs\\node.exe",
    args: ["--version"],
    cwd: "C:\\repo\\sample",
    relative_cwd: ".",
    timeout_ms: 15000,
  },
  approval: {
    id: "app-cmd-1",
    session_id: "sess-1",
    turn_id: "turn-1",
    action_kind: "run_command",
    target_id: "cmd-1",
    action_hash: "hash-cmd-1",
    status: "pending",
    created_at: "2026-12-30T12:00:00Z",
    decided_at: null,
  },
  status: "awaiting_approval",
  exit_code: null,
  stdout_excerpt: "",
  stderr_excerpt: "",
  output_truncated: false,
  duration_ms: null,
  error_code: null,
  started_at: "2026-12-30T12:00:00Z",
  ended_at: null,
};

describe("Slice 8 CommandExecutionCard", () => {
  it("disables Approve & Run in Plan mode and enables it in Build mode", () => {
    const onApprove = vi.fn();
    const onReject = vi.fn();
    const onCancel = vi.fn();

    const { rerender } = render(
      <CommandExecutionCard
        record={pendingCmd}
        mode="plan"
        onApprove={onApprove}
        onReject={onReject}
        onCancel={onCancel}
      />
    );

    expect(screen.getByText("node --version")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Approve & Run" })).toBeDisabled();

    rerender(
      <CommandExecutionCard
        record={pendingCmd}
        mode="build"
        onApprove={onApprove}
        onReject={onReject}
        onCancel={onCancel}
      />
    );

    const approveBtn = screen.getByRole("button", { name: "Approve & Run" });
    expect(approveBtn).toBeEnabled();
    fireEvent.click(approveBtn);
    expect(onApprove).toHaveBeenCalledWith("app-cmd-1", "hash-cmd-1");

    fireEvent.click(screen.getByRole("button", { name: "Reject" }));
    expect(onReject).toHaveBeenCalledWith("app-cmd-1", "hash-cmd-1");
  });

  it("renders running Stop control, stdout/stderr, exit code, and 64 KiB truncation badge", () => {
    const onCancel = vi.fn();
    const runningCmd: CommandExecutionRecord = {
      ...pendingCmd,
      status: "running",
      approval: { ...pendingCmd.approval!, status: "approved" },
      stdout_excerpt: "v24.24.0\n",
    };

    const { rerender } = render(
      <CommandExecutionCard
        record={runningCmd}
        mode="build"
        onApprove={vi.fn()}
        onReject={vi.fn()}
        onCancel={onCancel}
      />
    );

    fireEvent.click(screen.getByRole("button", { name: "Stop command" }));
    expect(onCancel).toHaveBeenCalledWith("cmd-1");

    const timedOutCmd: CommandExecutionRecord = {
      ...runningCmd,
      status: "failed",
      error_code: "timeout",
      stderr_excerpt: "Timed out",
      output_truncated: true,
      duration_ms: 1500,
    };

    rerender(
      <CommandExecutionCard
        record={timedOutCmd}
        mode="build"
        onApprove={vi.fn()}
        onReject={vi.fn()}
        onCancel={onCancel}
      />
    );

    expect(screen.getByText("Timed out", { selector: "span" })).toBeInTheDocument();
    expect(screen.getByText("64 KiB cap")).toBeInTheDocument();
    expect(screen.getByText("1500ms")).toBeInTheDocument();
  });
});
