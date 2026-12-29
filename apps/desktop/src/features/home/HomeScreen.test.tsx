import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HomeScreen } from "./HomeScreen";
import type { ActiveProjectResponse, ProjectOpenResponse } from "../../types/ipc";

const mockInvoke = vi.fn();
const mockDialogOpen = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (...args: unknown[]) => mockDialogOpen(...args),
}));

const cleanProject: ProjectOpenResponse = {
  project: {
    id: "proj-1",
    display_name: "ARP-TUI",
    selected_path: "C:\\Users\\ravit\\Desktop\\ARP-TUI",
    canonical_path: "C:\\Users\\ravit\\Desktop\\ARP-TUI",
    git_root: "C:\\Users\\ravit\\Desktop\\ARP-TUI",
    created_at: "2026-12-29T11:00:00Z",
    last_opened_at: "2026-12-29T11:00:00Z",
  },
  git_status: {
    availability: "repository",
    git_root: "C:\\Users\\ravit\\Desktop\\ARP-TUI",
    branch: "main",
    is_detached: false,
    is_clean: true,
    staged_count: 0,
    unstaged_count: 0,
    untracked_count: 0,
    conflicted_count: 0,
    changed_count: 0,
    error_message: null,
  },
  recent_projects: [],
};

const nonGitProject: ProjectOpenResponse = {
  project: {
    id: "proj-2",
    display_name: "notes-folder",
    selected_path: "C:\\Users\\ravit\\notes-folder",
    canonical_path: "C:\\Users\\ravit\\notes-folder",
    git_root: null,
    created_at: "2026-12-29T11:01:00Z",
    last_opened_at: "2026-12-29T11:01:00Z",
  },
  git_status: {
    availability: "not_a_git_repository",
    git_root: null,
    branch: null,
    is_detached: false,
    is_clean: false,
    staged_count: 0,
    unstaged_count: 0,
    untracked_count: 0,
    conflicted_count: 0,
    changed_count: 0,
    error_message: null,
  },
  recent_projects: [cleanProject.project],
};

function deferred<T>() {
  let resolve!: (val: T) => void;
  let reject!: (err: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

describe("HomeScreen & Shared PromptComposer (Slice 2)", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("renders wordmark, composer, provisional selectors, and empty workspace prompt", async () => {
    const emptyActive: ActiveProjectResponse = {
      active_project: null,
      git_status: null,
      accessibility_error: null,
      recent_projects: [],
    };
    mockInvoke.mockResolvedValueOnce(emptyActive);

    render(<HomeScreen />);

    expect(screen.getByRole("heading", { name: "ARPCODE" })).toBeInTheDocument();
    expect(
      screen.getByPlaceholderText("Ask anything, / for commands, @ for context...")
    ).toBeInTheDocument();

    await waitFor(() => {
      expect(
        screen.getByRole("button", { name: /Open local project folder/i })
      ).toBeInTheDocument();
    });
    expect(screen.getByRole("radio", { name: "Build" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("button", { name: "Send prompt" })).toBeDisabled();
  });

  it("switches Build/Plan modes via click and arrow keys without submitting", async () => {
    mockInvoke.mockResolvedValueOnce({
      active_project: cleanProject.project,
      git_status: cleanProject.git_status,
      accessibility_error: null,
      recent_projects: [cleanProject.project],
    });

    render(<HomeScreen />);
    await waitFor(() => expect(screen.getByText("ARP-TUI")).toBeInTheDocument());

    const user = userEvent.setup();
    const textarea = screen.getByLabelText("Prompt input");
    await user.type(textarea, "Draft prompt");

    const planBtn = screen.getByRole("radio", { name: "Plan" });
    await user.click(planBtn);
    expect(planBtn).toHaveAttribute("aria-checked", "true");
    expect(textarea).toHaveValue("Draft prompt");

    planBtn.focus();
    await user.keyboard("{ArrowLeft}");
    expect(screen.getByRole("radio", { name: "Build" })).toHaveAttribute("aria-checked", "true");
  });

  it("supports multiline Shift+Enter, provider selection, and honest Slice 2 submit notice", async () => {
    mockInvoke.mockResolvedValueOnce({
      active_project: cleanProject.project,
      git_status: cleanProject.git_status,
      accessibility_error: null,
      recent_projects: [cleanProject.project],
    });

    render(<HomeScreen />);
    await waitFor(() => expect(screen.getByText("clean")).toBeInTheDocument());

    const user = userEvent.setup();
    const textarea = screen.getByLabelText("Prompt input");
    await user.type(textarea, "Line 1{Shift>}{Enter}{/Shift}Line 2");
    expect(textarea).toHaveValue("Line 1\nLine 2");

    await user.selectOptions(screen.getByLabelText(/AI provider/i), "openrouter");
    expect(screen.getByRole("status")).toHaveTextContent(/OpenRouter selected/i);

    await user.click(screen.getByRole("button", { name: "Send prompt" }));
    expect(screen.getByRole("status")).toHaveTextContent(/Conversation streaming \(Slice 4\)/i);
  });

  it("opens native folder picker, handles cancellation cleanly, and displays Git states", async () => {
    mockInvoke
      .mockResolvedValueOnce({
        active_project: null,
        git_status: null,
        accessibility_error: null,
        recent_projects: [],
      })
      .mockResolvedValueOnce({
        ...cleanProject,
        recent_projects: [cleanProject.project],
      });

    // First click cancelled -> returns null
    mockDialogOpen
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce(cleanProject.project.canonical_path);

    render(<HomeScreen />);
    const user = userEvent.setup();

    await waitFor(() =>
      expect(screen.getByRole("button", { name: /Open local project folder/i })).toBeInTheDocument()
    );

    // Cancel picker
    await user.click(screen.getByRole("button", { name: /Open local project folder/i }));
    await waitFor(() => expect(mockDialogOpen).toHaveBeenCalledTimes(1));
    expect(mockInvoke).toHaveBeenCalledTimes(1); // Only initial project_get_active

    // Select repository
    await user.click(screen.getByRole("button", { name: /Open local project folder/i }));
    await waitFor(() => {
      expect(screen.getByText("ARP-TUI")).toBeInTheDocument();
      expect(screen.getByText("main")).toBeInTheDocument();
      expect(screen.getByText("clean")).toBeInTheDocument();
    });
  });

  it("switches to non-Git folder, closes workspace, and renders backend errors", async () => {
    mockInvoke.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "project_get_active") {
        return {
          active_project: cleanProject.project,
          git_status: {
            ...cleanProject.git_status,
            is_clean: false,
            changed_count: 3,
          },
          accessibility_error: null,
          recent_projects: [cleanProject.project, nonGitProject.project],
        };
      }
      if (cmd === "project_open" && args?.selectedPath === nonGitProject.project.canonical_path) {
        return {
          ...nonGitProject,
          recent_projects: [nonGitProject.project, cleanProject.project],
        };
      }
      if (cmd === "project_close") {
        return {
          active_project: null,
          git_status: null,
          accessibility_error: null,
          recent_projects: [nonGitProject.project, cleanProject.project],
        };
      }
      throw {
        code: "not_found",
        message: "Selected folder does not exist",
        correlation_id: "c1",
        retryable: false,
      };
    });

    render(<HomeScreen />);
    await waitFor(() => expect(screen.getByText("3 modified")).toBeInTheDocument());

    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: /Workspace: ARP-TUI/i }));
    await user.click(screen.getByRole("menuitem", { name: /notes-folder/i }));

    await waitFor(() => {
      expect(screen.getByText("notes-folder")).toBeInTheDocument();
      expect(screen.getByText("Not a Git repository")).toBeInTheDocument();
    });

    // Close workspace
    await user.click(screen.getByRole("button", { name: /Workspace: notes-folder/i }));
    await user.click(screen.getByRole("menuitem", { name: /Close workspace/i }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: /Open local project folder/i })).toBeInTheDocument()
    );
  });

  it("ignores stale async workspace responses when switching projects rapidly", async () => {
    const slowOpen = deferred<ProjectOpenResponse>();
    const fastOpen = deferred<ProjectOpenResponse>();

    mockInvoke.mockImplementation((cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "project_get_active") {
        return Promise.resolve({
          active_project: cleanProject.project,
          git_status: cleanProject.git_status,
          accessibility_error: null,
          recent_projects: [cleanProject.project, nonGitProject.project],
        });
      }
      if (cmd === "project_open" && args?.selectedPath === "C:\\slow") {
        return slowOpen.promise;
      }
      if (cmd === "project_open" && args?.selectedPath === "C:\\fast") {
        return fastOpen.promise;
      }
      return Promise.reject(new Error("Unexpected IPC"));
    });

    mockDialogOpen.mockResolvedValueOnce("C:\\slow").mockResolvedValueOnce("C:\\fast");

    render(<HomeScreen />);
    await waitFor(() => expect(screen.getByText("ARP-TUI")).toBeInTheDocument());

    const user = userEvent.setup();

    // Trigger slow open via picker
    await user.click(screen.getByRole("button", { name: /Workspace: ARP-TUI/i }));
    await user.click(screen.getByRole("menuitem", { name: /Open folder/i }));

    // Trigger fast open immediately before slow resolves
    await user.click(screen.getByRole("button", { name: /Workspace:/i }));
    await user.click(screen.getByRole("menuitem", { name: /Open folder/i }));

    fastOpen.resolve({
      ...nonGitProject,
      project: { ...nonGitProject.project, display_name: "fast-winner" },
    });

    await waitFor(() => expect(screen.getByText("fast-winner")).toBeInTheDocument());

    // Now stale slow response resolves — must NOT overwrite fast-winner
    slowOpen.resolve({
      ...cleanProject,
      project: { ...cleanProject.project, display_name: "stale-loser" },
    });

    await waitFor(() => {
      expect(screen.getByText("fast-winner")).toBeInTheDocument();
      expect(screen.queryByText("stale-loser")).not.toBeInTheDocument();
    });
  });

  it("renders workspace accessibility errors cleanly", async () => {
    mockInvoke.mockResolvedValueOnce({
      active_project: cleanProject.project,
      git_status: null,
      accessibility_error: "Selected folder does not exist: C:\\missing",
      recent_projects: [cleanProject.project],
    });

    render(<HomeScreen />);
    await waitFor(() => {
      expect(screen.getByText("Directory unavailable")).toBeInTheDocument();
      expect(screen.getByRole("alert")).toHaveTextContent(/Selected folder does not exist/i);
    });
  });
});
