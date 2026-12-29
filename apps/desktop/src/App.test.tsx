import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import type {
  FoundationHealthReport,
  FoundationRoundtripPayload,
  EventEnvelope,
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
  implemented_commands: ["foundation_health_check", "foundation_trigger_roundtrip_event"],
  planned_command_count: 29,
  planned_event_count: 22,
  security: {
    least_privilege_capabilities: true,
    csp_configured: true,
    redacted_logging_enabled: true,
    credential_architecture: "Windows Credential Manager (Slice 3 integration pending)",
  },
};

describe("App Foundation Shell", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    listenerCallback = null;
  });

  it("renders ARPCODE foundation health report and handles IPC event round-trip", async () => {
    const sampleEnvelope: EventEnvelope<"foundation.roundtrip", FoundationRoundtripPayload> = {
      schema_version: 1,
      event_id: "evt-100",
      session_id: "foundation-session",
      turn_id: "foundation-turn",
      sequence: 1,
      occurred_at: "2026-12-29T10:30:00Z",
      kind: "foundation.roundtrip",
      payload: {
        label: "foundation-smoke",
        message: "Rust emitted sequenced round-trip event for 'foundation-smoke'",
        backend_component: "arpcode_desktop_lib::commands::foundation",
      },
    };

    mockInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "foundation_health_check") return sampleHealth;
      if (cmd === "foundation_trigger_roundtrip_event") {
        listenerCallback?.({ payload: sampleEnvelope });
        return sampleEnvelope;
      }
      throw new Error(`Unexpected command: ${cmd}`);
    });

    const { unmount } = render(<App />);

    expect(screen.getByRole("heading", { name: "ARPCODE" })).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByText(/13 tables/i)).toBeInTheDocument();
      expect(screen.getByText("Foundation Ready")).toBeInTheDocument();
    });

    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: /Verify IPC & Event Round-Trip/i }));

    await waitFor(() => {
      expect(screen.getByTestId("roundtrip-event-box")).toHaveTextContent("Event #1");
      expect(screen.getByTestId("roundtrip-event-box")).toHaveTextContent("evt-100");
    });

    unmount();
    expect(mockUnlisten).toHaveBeenCalledTimes(1);
  });

  it("displays sanitized backend ErrorEnvelope when IPC command rejects", async () => {
    mockInvoke.mockResolvedValueOnce(sampleHealth).mockRejectedValueOnce({
      code: "invalid_input",
      message: "label must not be empty",
      correlation_id: "corr-123",
      retryable: false,
    });

    render(<App />);
    await waitFor(() => expect(screen.getByText("Foundation Ready")).toBeInTheDocument());

    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: /Test Error Envelope/i }));

    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent("invalid_input:");
      expect(screen.getByRole("alert")).toHaveTextContent("corr-123");
    });
  });
});
