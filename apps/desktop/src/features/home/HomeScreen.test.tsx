import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HomeScreen } from "./HomeScreen";
import type {
  ActiveProjectResponse,
  ProjectOpenResponse,
  ProviderConfigSummary,
  ProviderId,
  ProviderSelectionResponse,
} from "../../types/ipc";

const mockInvoke = vi.fn();
const mockDialogOpen = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (...args: unknown[]) => mockDialogOpen(...args),
}));

const sampleProviders: ProviderConfigSummary[] = [
  {
    provider_id: "anthropic",
    display_name: "Anthropic",
    has_credential: true,
    keychain_ref: "wincred:ARPCODE/provider:anthropic",
    default_model_id: "claude-sonnet-4-5-20250929",
    enabled: true,
    validation_status: "validated",
    validation_message: "Validated Anthropic API key.",
    validated_at: "2026-12-29T11:00:00Z",
    updated_at: "2026-12-29T11:00:00Z",
    capabilities: {
      supports_live_model_discovery: true,
      supports_tool_calling: true,
      supports_streaming: true,
      requires_credential: true,
      is_test_only: false,
      discovery_note: "GET /v1/models",
      privacy_disclosure: "Direct HTTPS to Anthropic.",
    },
  },
  {
    provider_id: "openrouter",
    display_name: "OpenRouter",
    has_credential: false,
    keychain_ref: null,
    default_model_id: "anthropic/claude-sonnet-4",
    enabled: true,
    validation_status: "not_configured",
    validation_message: null,
    validated_at: null,
    updated_at: "2026-12-29T11:00:00Z",
    capabilities: {
      supports_live_model_discovery: true,
      supports_tool_calling: true,
      supports_streaming: true,
      requires_credential: true,
      is_test_only: false,
      discovery_note: "GET /api/v1/models",
      privacy_disclosure: "Routed via OpenRouter.",
    },
  },
  {
    provider_id: "openai",
    display_name: "OpenAI",
    has_credential: false,
    keychain_ref: null,
    default_model_id: "gpt-4.1",
    enabled: true,
    validation_status: "not_configured",
    validation_message: null,
    validated_at: null,
    updated_at: "2026-12-29T11:00:00Z",
    capabilities: {
      supports_live_model_discovery: true,
      supports_tool_calling: true,
      supports_streaming: true,
      requires_credential: true,
      is_test_only: false,
      discovery_note: "GET /v1/models",
      privacy_disclosure: "Direct HTTPS to OpenAI.",
    },
  },
  {
    provider_id: "fake",
    display_name: "FakeProvider (Offline Test)",
    has_credential: false,
    keychain_ref: null,
    default_model_id: "fake-deterministic-v1",
    enabled: true,
    validation_status: "validated",
    validation_message: "Offline test fixture",
    validated_at: null,
    updated_at: "2026-12-29T11:00:00Z",
    capabilities: {
      supports_live_model_discovery: false,
      supports_tool_calling: true,
      supports_streaming: true,
      requires_credential: false,
      is_test_only: true,
      discovery_note: "Curated offline only",
      privacy_disclosure: "Zero network calls.",
    },
  },
];

function makeProviderListResponse(
  selectedProvider: ProviderId = "anthropic"
): ProviderSelectionResponse {
  return {
    providers: sampleProviders,
    settings: {
      selected_provider: selectedProvider,
      selected_model_id:
        selectedProvider === "openrouter"
          ? "anthropic/claude-sonnet-4"
          : selectedProvider === "openai"
            ? "gpt-4.1"
            : "claude-sonnet-4-5-20250929",
      selected_models_by_provider: {
        anthropic: "claude-sonnet-4-5-20250929",
        openrouter: "anthropic/claude-sonnet-4",
        openai: "gpt-4.1",
        fake: "fake-deterministic-v1",
      },
    },
    credential_store_backend: "Windows Credential Manager",
  };
}

function defaultModelsFor(providerId: ProviderId) {
  if (providerId === "openrouter") {
    return [
      {
        provider_id: "openrouter",
        model_id: "anthropic/claude-sonnet-4",
        display_name: "Anthropic: Claude Sonnet 4 (OpenRouter)",
        context_window: 200000,
        supports_tools: true,
        supports_streaming: true,
        supports_vision: true,
        supports_structured_outputs: null,
        supports_reasoning: null,
        discovery_source: "curated",
        is_deprecated: false,
        is_available: true,
      },
    ];
  }
  if (providerId === "openai") {
    return [
      {
        provider_id: "openai",
        model_id: "gpt-4.1",
        display_name: "GPT-4.1",
        context_window: 1047576,
        supports_tools: true,
        supports_streaming: true,
        supports_vision: true,
        supports_structured_outputs: true,
        supports_reasoning: false,
        discovery_source: "curated",
        is_deprecated: false,
        is_available: true,
      },
    ];
  }
  return [
    {
      provider_id: "anthropic",
      model_id: "claude-sonnet-4-5-20250929",
      display_name: "Claude Sonnet 4.5",
      context_window: 200000,
      supports_tools: true,
      supports_streaming: true,
      supports_vision: true,
      supports_structured_outputs: false,
      supports_reasoning: true,
      discovery_source: "hybrid",
      is_deprecated: false,
      is_available: true,
    },
  ];
}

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

  it("renders wordmark, composer, live selectors, and empty workspace prompt", async () => {
    const emptyActive: ActiveProjectResponse = {
      active_project: null,
      git_status: null,
      accessibility_error: null,
      recent_projects: [],
    };
    mockInvoke.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "project_get_active") return emptyActive;
      if (cmd === "provider_list") return makeProviderListResponse("anthropic");
      if (cmd === "provider_list_models") {
        return {
          provider_id: (args?.providerId as ProviderId) ?? "anthropic",
          models: defaultModelsFor((args?.providerId as ProviderId) ?? "anthropic"),
          cache_source: "cached",
          last_fetched_at: "2026-12-29T11:00:00Z",
          discovery_note: "GET /v1/models",
        };
      }
      throw new Error(`Unexpected ${cmd}`);
    });

    render(<HomeScreen />);

    expect(screen.getByRole("heading", { name: "ARPCODE" })).toBeInTheDocument();
    expect(
      screen.getByPlaceholderText("Ask anything, / for commands, @ for context...")
    ).toBeInTheDocument();

    await waitFor(() => {
      expect(
        screen.getByRole("button", { name: /Open local project folder/i })
      ).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /AI provider: Anthropic/i })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /AI model \(anthropic\):/i })).toBeInTheDocument();
    });
    expect(screen.getByRole("radio", { name: "Build" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("button", { name: "Send prompt" })).toBeDisabled();
  });

  it("switches Build/Plan modes via click and arrow keys without submitting", async () => {
    mockInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "project_get_active") {
        return {
          active_project: cleanProject.project,
          git_status: cleanProject.git_status,
          accessibility_error: null,
          recent_projects: [cleanProject.project],
        };
      }
      if (cmd === "provider_list") return makeProviderListResponse("anthropic");
      if (cmd === "provider_list_models") {
        return {
          provider_id: "anthropic",
          models: defaultModelsFor("anthropic"),
          cache_source: "curated",
          last_fetched_at: null,
          discovery_note: "GET /v1/models",
        };
      }
      throw new Error(`Unexpected ${cmd}`);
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

  it("supports multiline Shift+Enter, live provider switching, and honest unconfigured notice", async () => {
    mockInvoke.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "project_get_active") {
        return {
          active_project: cleanProject.project,
          git_status: cleanProject.git_status,
          accessibility_error: null,
          recent_projects: [cleanProject.project],
        };
      }
      if (cmd === "provider_list") return makeProviderListResponse("anthropic");
      if (cmd === "settings_update") {
        const patch = args?.patch as { selected_provider?: ProviderId; selected_model_id?: string };
        const prov = patch.selected_provider ?? "anthropic";
        return {
          ...makeProviderListResponse(prov).settings,
          ...(patch.selected_model_id ? { selected_model_id: patch.selected_model_id } : {}),
        };
      }
      if (cmd === "provider_list_models") {
        const prov = (args?.providerId as ProviderId) ?? "anthropic";
        return {
          provider_id: prov,
          models: defaultModelsFor(prov),
          cache_source: "curated",
          last_fetched_at: null,
          discovery_note: "Note",
        };
      }
      throw new Error(`Unexpected ${cmd}`);
    });

    render(<HomeScreen />);
    await waitFor(() => expect(screen.getByText("clean")).toBeInTheDocument());

    const user = userEvent.setup();
    const textarea = screen.getByLabelText("Prompt input");
    await user.type(textarea, "Line 1{Shift>}{Enter}{/Shift}Line 2");
    expect(textarea).toHaveValue("Line 1\nLine 2");

    await user.click(screen.getByRole("button", { name: /AI provider: Anthropic/i }));
    await user.click(screen.getByRole("menuitemradio", { name: /OpenRouter/i }));

    await waitFor(() =>
      expect(screen.getByRole("button", { name: /AI provider: OpenRouter/i })).toBeInTheDocument()
    );

    await user.click(screen.getByRole("button", { name: "Send prompt" }));
    expect(screen.getByRole("status")).toHaveTextContent(/No API key configured for OpenRouter/i);
  });

  it("opens native folder picker, handles cancellation cleanly, and displays Git states", async () => {
    let openCalls = 0;
    mockInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "project_get_active") {
        return {
          active_project: null,
          git_status: null,
          accessibility_error: null,
          recent_projects: [],
        };
      }
      if (cmd === "project_open") {
        openCalls += 1;
        return {
          ...cleanProject,
          recent_projects: [cleanProject.project],
        };
      }
      if (cmd === "provider_list") return makeProviderListResponse("anthropic");
      if (cmd === "provider_list_models") {
        return {
          provider_id: "anthropic",
          models: defaultModelsFor("anthropic"),
          cache_source: "curated",
          last_fetched_at: null,
          discovery_note: "GET /v1/models",
        };
      }
      throw new Error(`Unexpected ${cmd}`);
    });

    mockDialogOpen
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce(cleanProject.project.canonical_path);

    render(<HomeScreen />);
    const user = userEvent.setup();

    await waitFor(() =>
      expect(screen.getByRole("button", { name: /Open local project folder/i })).toBeInTheDocument()
    );

    await user.click(screen.getByRole("button", { name: /Open local project folder/i }));
    await waitFor(() => expect(mockDialogOpen).toHaveBeenCalledTimes(1));
    expect(openCalls).toBe(0);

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
      if (cmd === "provider_list") return makeProviderListResponse("anthropic");
      if (cmd === "provider_list_models") {
        return {
          provider_id: "anthropic",
          models: defaultModelsFor("anthropic"),
          cache_source: "curated",
          last_fetched_at: null,
          discovery_note: "GET /v1/models",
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
      if (cmd === "project_open" && args?.selectedPath === "C:\\slow") return slowOpen.promise;
      if (cmd === "project_open" && args?.selectedPath === "C:\\fast") return fastOpen.promise;
      if (cmd === "provider_list") return Promise.resolve(makeProviderListResponse("anthropic"));
      if (cmd === "provider_list_models") {
        return Promise.resolve({
          provider_id: "anthropic",
          models: defaultModelsFor("anthropic"),
          cache_source: "curated",
          last_fetched_at: null,
          discovery_note: "GET /v1/models",
        });
      }
      return Promise.reject(new Error("Unexpected IPC"));
    });

    mockDialogOpen.mockResolvedValueOnce("C:\\slow").mockResolvedValueOnce("C:\\fast");

    render(<HomeScreen />);
    await waitFor(() => expect(screen.getByText("ARP-TUI")).toBeInTheDocument());

    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: /Workspace: ARP-TUI/i }));
    await user.click(screen.getByRole("menuitem", { name: /Open folder/i }));

    await user.click(screen.getByRole("button", { name: /Workspace:/i }));
    await user.click(screen.getByRole("menuitem", { name: /Open folder/i }));

    fastOpen.resolve({
      ...nonGitProject,
      project: { ...nonGitProject.project, display_name: "fast-winner" },
    });

    await waitFor(() => expect(screen.getByText("fast-winner")).toBeInTheDocument());

    slowOpen.resolve({
      ...cleanProject,
      project: { ...cleanProject.project, display_name: "stale-loser" },
    });

    await waitFor(() => {
      expect(screen.getByText("fast-winner")).toBeInTheDocument();
      expect(screen.queryByText("stale-loser")).not.toBeInTheDocument();
    });
  });

  it("prevents stale async model lists from overwriting newer provider selection and supports live model search/refresh", async () => {
    const slowModels = deferred<unknown>();
    const fastModels = deferred<unknown>();

    mockInvoke.mockImplementation((cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "project_get_active") {
        return Promise.resolve({
          active_project: cleanProject.project,
          git_status: cleanProject.git_status,
          accessibility_error: null,
          recent_projects: [],
        });
      }
      if (cmd === "provider_list") return Promise.resolve(makeProviderListResponse("anthropic"));
      if (cmd === "settings_update") {
        const patch = args?.patch as { selected_provider?: ProviderId; selected_model_id?: string };
        const prov = patch.selected_provider ?? "anthropic";
        return Promise.resolve({
          ...makeProviderListResponse(prov).settings,
          ...(patch.selected_model_id ? { selected_model_id: patch.selected_model_id } : {}),
        });
      }
      if (cmd === "provider_list_models") {
        const prov = args?.providerId as ProviderId;
        if (prov === "openrouter" && !args?.refresh) return slowModels.promise;
        if (prov === "openai") return fastModels.promise;
        if (prov === "anthropic" && args?.refresh) {
          return Promise.resolve({
            provider_id: "anthropic",
            models: [
              ...defaultModelsFor("anthropic"),
              {
                provider_id: "anthropic",
                model_id: "claude-live-extra",
                display_name: "Claude Live Extra",
                context_window: 200000,
                supports_tools: true,
                supports_streaming: true,
                supports_vision: true,
                supports_structured_outputs: false,
                supports_reasoning: true,
                discovery_source: "live",
                is_deprecated: false,
                is_available: true,
              },
            ],
            cache_source: "live_refreshed",
            last_fetched_at: "2026-12-29T12:00:00Z",
            discovery_note: "GET /v1/models",
          });
        }
        return Promise.resolve({
          provider_id: prov,
          models: defaultModelsFor(prov),
          cache_source: "curated",
          last_fetched_at: null,
          discovery_note: "GET /v1/models",
        });
      }
      return Promise.reject(new Error(`Unexpected ${cmd}`));
    });

    render(<HomeScreen />);
    await waitFor(() =>
      expect(screen.getByRole("button", { name: /AI model \(anthropic\):/i })).toBeInTheDocument()
    );

    const user = userEvent.setup();
    // Search & Refresh models on Anthropic
    await user.click(screen.getByRole("button", { name: /AI model \(anthropic\):/i }));
    await user.click(screen.getByRole("button", { name: /Refresh/i }));
    await waitFor(() => expect(screen.getByText("Claude Live Extra")).toBeInTheDocument());

    await user.type(screen.getByLabelText("Search models"), "Extra");
    expect(screen.getByText("Claude Live Extra")).toBeInTheDocument();
    expect(screen.queryByText("Claude Sonnet 4.5")).not.toBeInTheDocument();

    await user.keyboard("{Escape}");

    // Rapid switch: OpenRouter (slow) -> OpenAI (fast)
    await user.click(screen.getByRole("button", { name: /AI provider: Anthropic/i }));
    await user.click(screen.getByRole("menuitemradio", { name: /OpenRouter/i }));
    await user.click(screen.getByRole("button", { name: /AI provider: OpenRouter/i }));
    await user.click(screen.getByRole("menuitemradio", { name: /OpenAI/i }));

    fastModels.resolve({
      provider_id: "openai",
      models: defaultModelsFor("openai"),
      cache_source: "curated",
      last_fetched_at: null,
      discovery_note: "GET /v1/models",
    });

    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: /AI model \(openai\): gpt-4.1/i })
      ).toBeInTheDocument()
    );

    slowModels.resolve({
      provider_id: "openrouter",
      models: defaultModelsFor("openrouter"),
      cache_source: "cached",
      last_fetched_at: null,
      discovery_note: "GET /api/v1/models",
    });

    await waitFor(() => {
      expect(
        screen.getByRole("button", { name: /AI model \(openai\): gpt-4.1/i })
      ).toBeInTheDocument();
    });
  });

  it("renders workspace accessibility errors cleanly", async () => {
    mockInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "project_get_active") {
        return {
          active_project: cleanProject.project,
          git_status: null,
          accessibility_error: "Selected folder does not exist: C:\\missing",
          recent_projects: [cleanProject.project],
        };
      }
      if (cmd === "provider_list") return makeProviderListResponse("anthropic");
      if (cmd === "provider_list_models") {
        return {
          provider_id: "anthropic",
          models: [],
          cache_source: "curated",
          last_fetched_at: null,
          discovery_note: "",
        };
      }
      throw new Error(`Unexpected ${cmd}`);
    });

    render(<HomeScreen />);
    await waitFor(() => {
      expect(screen.getByText("Directory unavailable")).toBeInTheDocument();
      expect(screen.getByRole("alert")).toHaveTextContent(/Selected folder does not exist/i);
    });
  });
});
