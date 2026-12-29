import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { CommandPalette } from "./CommandPalette";
import {
  COMMAND_REGISTRY,
  extractSlashCommandQuery,
  filterAndRankCommands,
  type CommandAvailabilityContext,
} from "./commandRegistry";

const baseCtx: CommandAvailabilityContext = {
  hasProject: true,
  hasSession: true,
  messageCount: 4,
  isStreaming: false,
  compacting: false,
};

describe("commandRegistry & CommandPalette", () => {
  it("detects valid slash command queries and ignores filesystem paths", () => {
    expect(extractSlashCommandQuery("/")).toBe("");
    expect(extractSlashCommandQuery("/pl")).toBe("pl");
    expect(extractSlashCommandQuery("/diff")).toBe("diff");
    expect(extractSlashCommandQuery("/plan extra")).toBeNull();
    expect(extractSlashCommandQuery("/Users/foo")).toBeNull();
    expect(extractSlashCommandQuery("//comment")).toBeNull();
    expect(extractSlashCommandQuery("src/main.ts")).toBeNull();
    expect(extractSlashCommandQuery("https://example.com/a")).toBeNull();
  });

  it("ranks exact and prefix command matches deterministically", () => {
    const exactPlan = filterAndRankCommands("plan", baseCtx);
    expect(exactPlan[0]?.command.id).toBe("plan");

    const prefixM = filterAndRankCommands("m", baseCtx);
    expect(prefixM[0]?.command.id).toBe("model");

    const keywordGit = filterAndRankCommands("git", baseCtx);
    expect(keywordGit.some((c) => c.command.id === "diff")).toBe(true);
  });

  it("enforces command availability rules and explains disabled reasons", () => {
    const diffCmd = COMMAND_REGISTRY.find((c) => c.id === "diff")!;
    const planCmd = COMMAND_REGISTRY.find((c) => c.id === "plan")!;
    const compactCmd = COMMAND_REGISTRY.find((c) => c.id === "compact")!;

    const noProjectAvail = diffCmd.checkAvailability({
      ...baseCtx,
      hasProject: false,
    });
    expect(noProjectAvail.enabled).toBe(false);
    expect(noProjectAvail.disabledReason).toContain("Open a local project");

    const streamingPlanAvail = planCmd.checkAvailability({
      ...baseCtx,
      isStreaming: true,
    });
    expect(streamingPlanAvail.enabled).toBe(false);
    expect(streamingPlanAvail.disabledReason).toContain("Stop active generation");

    const emptyCompactAvail = compactCmd.checkAvailability({
      ...baseCtx,
      messageCount: 0,
    });
    expect(emptyCompactAvail.enabled).toBe(false);
  });

  it("supports search, keyboard navigation, Enter execution, and Escape focus restoration", () => {
    const trigger = document.createElement("button");
    trigger.textContent = "Launcher";
    document.body.appendChild(trigger);
    trigger.focus();

    const onExecuteCommand = vi.fn();
    const onClose = vi.fn();

    const { rerender } = render(
      <CommandPalette
        open={true}
        availabilityCtx={baseCtx}
        activeProject={{
          id: "proj-1",
          display_name: "arpcode",
          selected_path: "C:\\repo\\arpcode",
          canonical_path: "C:\\repo\\arpcode",
          git_root: "C:\\repo\\arpcode",
          created_at: "2026-12-29T00:00:00Z",
          last_opened_at: "2026-12-29T00:00:00Z",
        }}
        gitStatus={null}
        contextQuery=""
        contextResults={[]}
        contextSearching={false}
        contextError={null}
        selectedContextPaths={new Set()}
        onContextQueryChange={vi.fn()}
        onSelectContextItem={vi.fn()}
        onExecuteCommand={onExecuteCommand}
        onClose={onClose}
      />
    );

    const input = screen.getByLabelText("Search slash commands");
    fireEvent.change(input, { target: { value: "diff" } });
    fireEvent.keyDown(input, { key: "Enter" });

    expect(onExecuteCommand).toHaveBeenCalledWith("diff");
    expect(onClose).toHaveBeenCalled();

    fireEvent.keyDown(input, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(2);

    rerender(
      <CommandPalette
        open={false}
        availabilityCtx={baseCtx}
        activeProject={null}
        gitStatus={null}
        contextQuery=""
        contextResults={[]}
        contextSearching={false}
        contextError={null}
        selectedContextPaths={new Set()}
        onContextQueryChange={vi.fn()}
        onSelectContextItem={vi.fn()}
        onExecuteCommand={onExecuteCommand}
        onClose={onClose}
      />
    );

    expect(document.activeElement).toBe(trigger);
    trigger.remove();
  });
});
