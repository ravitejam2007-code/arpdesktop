import { useRef } from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { ContextChipsBar } from "../composer/ContextChipsBar";
import { ContextPicker } from "./ContextPicker";
import { ContextPreviewDialog } from "./ContextPreviewDialog";
import type { ContextPreviewResponse, ContextSearchItem } from "../../types/ipc";

const sampleItems: ContextSearchItem[] = [
  {
    project_id: "p1",
    relative_path: "src/App.tsx",
    display_name: "App.tsx",
    kind: "file",
    size_bytes: 1200,
    classification: "tsx",
    sensitive_blocked: false,
    block_reason: null,
    score: 900,
  },
  {
    project_id: "p1",
    relative_path: "src/components",
    display_name: "components",
    kind: "folder",
    size_bytes: null,
    classification: null,
    sensitive_blocked: false,
    block_reason: null,
    score: 800,
  },
  {
    project_id: "p1",
    relative_path: ".env",
    display_name: ".env",
    kind: "file",
    size_bytes: 48,
    classification: "plain_text",
    sensitive_blocked: true,
    block_reason: "Excluded by sensitive-file policy (.env*).",
    score: 700,
  },
];

function PickerHarness(props: {
  open: boolean;
  items?: ContextSearchItem[];
  onSelect: (item: ContextSearchItem) => void;
  onClose: () => void;
}) {
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  return (
    <div>
      <button ref={triggerRef} type="button">
        Attach
      </button>
      <ContextPicker
        open={props.open}
        triggerRef={triggerRef}
        hasWorkspace={true}
        query=""
        results={props.items ?? sampleItems}
        truncated={false}
        searching={false}
        error={null}
        selectedPaths={new Set()}
        onQueryChange={vi.fn()}
        onSelectItem={props.onSelect}
        onClose={props.onClose}
      />
    </div>
  );
}

describe("Slice 5 Context UI (ContextPicker, ContextChipsBar, ContextPreviewDialog)", () => {
  it("supports keyboard selection, blocks sensitive files, and dismisses with Escape", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    const onClose = vi.fn();

    render(<PickerHarness open={true} onSelect={onSelect} onClose={onClose} />);

    // Sensitive .env item is disabled
    const envBtn = screen.getByRole("option", { name: /\.env/i });
    expect(envBtn).toBeDisabled();

    // ArrowDown -> Enter selects folder item
    const input = screen.getByLabelText("Search workspace files and folders");
    await user.click(input);
    await user.keyboard("{ArrowDown}{Enter}");
    expect(onSelect).toHaveBeenCalledWith(sampleItems[1]);

    // Escape closes picker
    await user.keyboard("{Escape}");
    await waitFor(() => {
      expect(onClose).toHaveBeenCalledTimes(1);
    });
  });

  it("renders context chips, removal action, and ContextPreviewDialog budget/exclusions", async () => {
    const user = userEvent.setup();
    const onRemove = vi.fn();
    const onOpenPreview = vi.fn();

    const preview: ContextPreviewResponse = {
      project_id: "p1",
      included_files: [
        {
          project_id: "p1",
          relative_path: "src/App.tsx",
          source_ref: "src/App.tsx",
          classification: "tsx",
          size_bytes: 1200,
          estimated_tokens: 400,
          content_hash: "abc123",
          truncated: false,
          stale_since_preview: false,
          warning: null,
        },
      ],
      excluded_items: [
        {
          relative_path: ".env",
          reason: "Excluded by sensitive-file policy (.env*).",
        },
      ],
      warnings: ["Selected context exceeds available budget."],
      budget: {
        model_context_window: 16384,
        context_window_is_known: false,
        reserved_output_tokens: 1024,
        available_input_tokens: 15360,
        system_and_history_tokens_est: 200,
        context_tokens_est: 400,
        total_estimated_tokens: 600,
        total_context_bytes: 1200,
        max_context_bytes: 524288,
        max_context_files: 20,
        exceeds_budget: true,
        is_estimated: true,
      },
    };

    render(
      <div>
        <ContextChipsBar
          chips={[{ id: "file:src/App.tsx", label: "src/App.tsx", kind: "file" }]}
          budget={preview.budget}
          onRemove={onRemove}
          onOpenPreview={onOpenPreview}
        />
        <ContextPreviewDialog
          open={true}
          preview={preview}
          providerId="fake"
          modelId="fake-deterministic-v1"
          loading={false}
          onClose={vi.fn()}
          onRemoveSource={onRemove}
        />
      </div>
    );

    expect(screen.getByText("@src/App.tsx")).toBeInTheDocument();
    expect(screen.getByText(/Preview · ~400 tok/i)).toBeInTheDocument();
    expect(screen.getByText(/Excluded Items \(1\)/i)).toBeInTheDocument();
    expect(screen.getByText(/Excluded by sensitive-file policy/i)).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: "Preview attached context and token budget" })
    );
    expect(onOpenPreview).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Remove context src/App.tsx" }));
    expect(onRemove).toHaveBeenCalledWith("file:src/App.tsx");
  });
});
