import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import type {
  EventEnvelope,
  FoundationHealthReport,
  FoundationRoundtripPayload,
} from "./types/ipc";

const mockInvoke = vi.fn();
let listenerCallback: ((event: { payload: unknown }) => void) | null = null;
const mockUnlisten = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (_channel: string, cb: (event: { payload: unknown }) => void) => {
    listenerCallback = cb;
    return mockUnlisten;
  }),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
}));

const sampleHealth: FoundationHealthReport = {
  app_name: "ARPCODE",
  app_version: "0.1.0",
  target_os: "windows",
  backend_ready: true,
  sqlite: {
    db_path: "C:/Users/test/AppData/Roaming/ARPCODE/arpcode.db",
    migration_version: 1,
    table_count: 13,
    index_count: 8,
    foreign_keys_enabled: true,
    journal_mode: "wal",
    integrity_ok: true,
    recovered_orphaned_turns: 0,
  },
  fake_provider_ready: true,
  fake_provider_message: "FakeProvider ready offline",
  implemented_commands: [
    "foundation_health_check",
    "foundation_trigger_roundtrip_event",
    "project_open",
    "project_get_active",
    "project_close",
    "project_get_git_status",
  ],
  planned_command_count: 29,
  planned_event_count: 22,
  security: {
    least_privilege_capabilities: true,
    csp_configured: true,
    redacted_logging_enabled: true,
    credential_architecture: "Windows Credential Manager (Slice 3 integration pending)",
  },
};

describe("App Root & Isolated Foundation Diagnostics", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    listenerCallback = null;
  });

  it("boots directly to ARPCODE Home screen and isolates diagnostics behind Ctrl+Shift+D", async () => {
    const sampleEnvelope: EventEnvelope<"foundation.roundtrip", FoundationRoundtripPayload> = {
      schema_version: 1,
      event_id: "evt-100",
      session_id: "foundation-session",
      turn_id: "foundation-turn",
      sequence: 1,
      occurred_at: "2026-12-29T10:30:00Z",
      kind: "foundation.roundtrip",
      payload: {
        label: "diagnostics-smoke",
        message: "Rust emitted sequenced round-trip event",
        backend_component: "arpcode_desktop_lib::commands::foundation",
      },
    };

    mockInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "project_get_active") {
        return {
          active_project: null,
          git_status: null,
          accessibility_error: null,
          recent_projects: [],
        };
      }
      if (cmd === "provider_list") {
        return {
          providers: [
            {
              provider_id: "anthropic",
              display_name: "Anthropic",
              has_credential: false,
              keychain_ref: null,
              default_model_id: "claude-sonnet-4-5-20250929",
              enabled: true,
              validation_status: "not_configured",
              validation_message: null,
              validated_at: null,
              updated_at: "2026-12-29T10:30:00Z",
              capabilities: {
                supports_live_model_discovery: true,
                supports_tool_calling: true,
                supports_streaming: true,
                requires_credential: true,
                is_test_only: false,
                discovery_note: "Curated + /v1/models",
                privacy_disclosure: "Direct HTTPS to Anthropic",
              },
            },
          ],
          settings: {
            selected_provider: "anthropic",
            selected_model_id: "claude-sonnet-4-5-20250929",
            selected_models_by_provider: { anthropic: "claude-sonnet-4-5-20250929" },
          },
          credential_store_backend: "Windows Credential Manager",
        };
      }
      if (cmd === "provider_list_models") {
        return {
          provider_id: "anthropic",
          models: [],
          cache_source: "curated",
          last_fetched_at: null,
          discovery_note: "Curated + /v1/models",
        };
      }
      if (cmd === "foundation_health_check") return sampleHealth;
      if (cmd === "foundation_trigger_roundtrip_event") {
        listenerCallback?.({ payload: sampleEnvelope });
        return sampleEnvelope;
      }
      throw new Error(`Unexpected command: ${cmd}`);
    });

    render(<App />);
    expect(screen.getByRole("heading", { name: "ARPCODE" })).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    const user = userEvent.setup();
    await user.keyboard("{Control>}{Shift>}d{/Shift}{/Control}");

    await waitFor(() => {
      expect(
        screen.getByRole("dialog", { name: /Backend foundation diagnostics/i })
      ).toBeInTheDocument();
      expect(screen.getByText(/13 tables/i)).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: /Trigger Round-Trip Event/i }));
    await waitFor(() => {
      expect(screen.getByText(/Event #1 · foundation.roundtrip/i)).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(mockUnlisten).toHaveBeenCalledTimes(1);
  });
});
