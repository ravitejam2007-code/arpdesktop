import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { MarkdownRenderer } from "./MarkdownRenderer";
import { safeUrlTransform } from "./urlSafety";
import { ConversationScreen } from "./ConversationScreen";
import { SessionHistory } from "./SessionHistory";
import type {
  GitStatusSummary,
  MessageRecord,
  ModelInfo,
  ProjectSummary,
  ProviderConfigSummary,
  SessionSummary,
  TurnRecord,
} from "../../types/ipc";

const sampleProject: ProjectSummary = {
  id: "proj-1",
  display_name: "ARPCODE",
  selected_path: "C:/ARPCODE",
  canonical_path: "C:/ARPCODE",
  git_root: "C:/ARPCODE",
  created_at: "2026-12-29T08:00:00Z",
  last_opened_at: "2026-12-29T08:00:00Z",
};

const sampleGit: GitStatusSummary = {
  availability: "repository",
  git_root: "C:/ARPCODE",
  branch: "main",
  is_detached: false,
  is_clean: true,
  staged_count: 0,
  unstaged_count: 0,
  untracked_count: 0,
  conflicted_count: 0,
  changed_count: 0,
  error_message: null,
};

const sampleProviders: ProviderConfigSummary[] = [
  {
    provider_id: "fake",
    display_name: "FakeProvider (Offline Test)",
    has_credential: false,
    keychain_ref: null,
    default_model_id: "fake-deterministic-v1",
    enabled: true,
    validation_status: "validated",
    validation_message: "Ready offline",
    validated_at: null,
    updated_at: "2026-12-29T08:00:00Z",
    capabilities: {
      supports_live_model_discovery: false,
      supports_tool_calling: true,
      supports_streaming: true,
      requires_credential: false,
      is_test_only: true,
      discovery_note: "Offline test provider",
      privacy_disclosure: "No external network traffic",
    },
  },
];

const sampleModels: ModelInfo[] = [
  {
    provider_id: "fake",
    model_id: "fake-deterministic-v1",
    display_name: "Fake Deterministic v1",
    context_window: 32768,
    supports_tools: true,
    supports_streaming: true,
    supports_vision: false,
    supports_structured_outputs: true,
    supports_reasoning: false,
    discovery_source: "curated",
    is_deprecated: false,
    is_available: true,
  },
];

const sampleSession: SessionSummary = {
  id: "sess-1",
  project_id: "proj-1",
  project_name: "ARPCODE",
  title: "Explain Rust ownership",
  mode: "build",
  provider_id: "fake",
  model_id: "fake-deterministic-v1",
  status: "ready",
  message_count: 2,
  created_at: "2026-12-29T08:00:00Z",
  updated_at: "2026-12-29T08:00:02Z",
};

const sampleMessages: MessageRecord[] = [
  {
    id: "m1",
    session_id: "sess-1",
    turn_id: "t1",
    role: "user",
    sequence: 0,
    parts: [{ kind: "text", text: "Explain Rust ownership" }],
    occurred_at: "2026-12-29T08:00:00Z",
  },
  {
    id: "m2",
    session_id: "sess-1",
    turn_id: "t1",
    role: "assistant",
    sequence: 1,
    parts: [
      {
        kind: "text",
        text: '### Ownership\n\n```rust\nlet x = String::from("hello");\n```\n',
      },
    ],
    occurred_at: "2026-12-29T08:00:01Z",
  },
];

const sampleTurns: TurnRecord[] = [
  {
    id: "t1",
    session_id: "sess-1",
    mode: "build",
    provider_id: "fake",
    model_id: "fake-deterministic-v1",
    status: "completed",
    started_at: "2026-12-29T08:00:00Z",
    ended_at: "2026-12-29T08:00:02Z",
    cancel_reason: null,
    input_tokens: 20,
    output_tokens: 45,
    usage_is_estimated: false,
    error_code: null,
  },
];

describe("MarkdownRenderer security and code blocks", () => {
  it("strips raw HTML, blocks javascript: URLs, and blocks automatic remote images", () => {
    expect(safeUrlTransform("javascript:alert(1)")).toBe("");
    expect(safeUrlTransform("data:text/html,<script>alert(1)</script>")).toBe("");
    expect(safeUrlTransform("https://example.com/docs")).toBe("https://example.com/docs");

    const md = [
      "# Heading",
      "",
      "<script>window.__xss = true;</script>",
      "",
      "[Unsafe](javascript:alert(1))",
      "",
      "![External chart](https://evil.example/tracker.png)",
      "",
      "```ts",
      "const count = 42;",
      "```",
    ].join("\n");

    const { container } = render(<MarkdownRenderer content={md} />);
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("img")).toBeNull();
    expect(
      screen.getByText(/External image blocked for privacy: External chart/i)
    ).toBeInTheDocument();
    expect(screen.getByText("ts")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy code" })).toBeInTheDocument();
  });
});

describe("ConversationScreen & SessionHistory", () => {
  it("renders conversation messages, usage metadata, copy action, and Stop generation", async () => {
    const user = userEvent.setup();
    const writeTextSpy = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
    const onStop = vi.fn();
    const onSend = vi.fn().mockResolvedValue(true);

    const { rerender } = render(
      <ConversationScreen
        session={sampleSession}
        messages={sampleMessages}
        turns={sampleTurns}
        turnMeta={{ t1: { durationMs: 420 } }}
        streamingMessageId={null}
        isStreaming={false}
        isCancelling={false}
        loadingSnapshot={false}
        error={null}
        activeProject={sampleProject}
        gitStatus={sampleGit}
        recentProjects={[sampleProject]}
        workspaceLoading={false}
        gitRefreshing={false}
        accessibilityWarning={null}
        providers={sampleProviders}
        selectedProvider="fake"
        selectedModelId="fake-deterministic-v1"
        models={sampleModels}
        catalogueMeta={null}
        loadingProviders={false}
        loadingModels={false}
        refreshingModels={false}
        onModeChange={vi.fn()}
        onProviderChange={vi.fn()}
        onModelChange={vi.fn()}
        onRefreshModels={vi.fn()}
        onOpenSettings={vi.fn()}
        onOpenFolderPicker={vi.fn()}
        onSelectRecentProject={vi.fn()}
        onRefreshGit={vi.fn()}
        onCloseProject={vi.fn()}
        onToggleHistory={vi.fn()}
        onNewConversation={vi.fn()}
        onGoHome={vi.fn()}
        onSendMessage={onSend}
        onStopGeneration={onStop}
        onClearError={vi.fn()}
      />
    );

    expect(screen.getByRole("heading", { name: "Explain Rust ownership" })).toBeInTheDocument();
    expect(screen.getByText("Offline Test")).toBeInTheDocument();
    expect(screen.getAllByText("65 tok").length).toBeGreaterThanOrEqual(1);

    await user.click(screen.getByRole("button", { name: "Copy code" }));
    await waitFor(() => {
      expect(writeTextSpy).toHaveBeenCalledWith('let x = String::from("hello");');
    });

    // Switch into streaming state and verify Stop generation button
    rerender(
      <ConversationScreen
        session={{ ...sampleSession, status: "working" }}
        messages={sampleMessages}
        turns={sampleTurns}
        turnMeta={{}}
        streamingMessageId="m2"
        isStreaming={true}
        isCancelling={false}
        loadingSnapshot={false}
        error={null}
        activeProject={sampleProject}
        gitStatus={sampleGit}
        recentProjects={[sampleProject]}
        workspaceLoading={false}
        gitRefreshing={false}
        accessibilityWarning={null}
        providers={sampleProviders}
        selectedProvider="fake"
        selectedModelId="fake-deterministic-v1"
        models={sampleModels}
        catalogueMeta={null}
        loadingProviders={false}
        loadingModels={false}
        refreshingModels={false}
        onModeChange={vi.fn()}
        onProviderChange={vi.fn()}
        onModelChange={vi.fn()}
        onRefreshModels={vi.fn()}
        onOpenSettings={vi.fn()}
        onOpenFolderPicker={vi.fn()}
        onSelectRecentProject={vi.fn()}
        onRefreshGit={vi.fn()}
        onCloseProject={vi.fn()}
        onToggleHistory={vi.fn()}
        onNewConversation={vi.fn()}
        onGoHome={vi.fn()}
        onSendMessage={onSend}
        onStopGeneration={onStop}
        onClearError={vi.fn()}
      />
    );

    const stopBtn = screen.getByRole("button", { name: "Stop generation" });
    await user.click(stopBtn);
    expect(onStop).toHaveBeenCalledTimes(1);
  });

  it("supports session switching, renaming, and confirmed deletion in SessionHistory", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    const onRename = vi.fn().mockResolvedValue(true);
    const onDelete = vi.fn().mockResolvedValue(true);

    render(
      <SessionHistory
        open={true}
        sessions={[sampleSession]}
        activeSessionId="sess-1"
        loading={false}
        onClose={vi.fn()}
        onSelectSession={onSelect}
        onNewConversation={vi.fn()}
        onRenameSession={onRename}
        onDeleteSession={onDelete}
      />
    );

    await user.click(screen.getByRole("button", { name: "Rename Explain Rust ownership" }));
    const input = screen.getByLabelText("Rename session title");
    await user.clear(input);
    await user.type(input, "Renamed Session");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(onRename).toHaveBeenCalledWith("sess-1", "Renamed Session");

    await user.click(screen.getByRole("button", { name: "Delete Explain Rust ownership" }));
    await user.click(screen.getByRole("button", { name: "Confirm delete Explain Rust ownership" }));
    expect(onDelete).toHaveBeenCalledWith("sess-1");
  });
});
