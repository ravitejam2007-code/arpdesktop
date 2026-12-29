import { useState } from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ProviderConfigSummary, ProviderId } from "../../types/ipc";
import { ProviderSettingsDialog } from "./ProviderSettingsDialog";

function makeProviders(): ProviderConfigSummary[] {
  return [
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
      updated_at: "2026-12-29T12:00:00Z",
      capabilities: {
        supports_live_model_discovery: true,
        supports_tool_calling: true,
        supports_streaming: true,
        requires_credential: true,
        is_test_only: false,
        discovery_note: "GET /v1/models",
        privacy_disclosure: "Prompts sent directly to Anthropic Messages API.",
      },
    },
    {
      provider_id: "openrouter",
      display_name: "OpenRouter",
      has_credential: true,
      keychain_ref: "wincred:ARPCODE/provider:openrouter",
      default_model_id: "anthropic/claude-sonnet-4",
      enabled: true,
      validation_status: "authentication_failed",
      validation_message: "OpenRouter rejected API key (401)",
      validated_at: null,
      updated_at: "2026-12-29T12:00:00Z",
      capabilities: {
        supports_live_model_discovery: true,
        supports_tool_calling: true,
        supports_streaming: true,
        requires_credential: true,
        is_test_only: false,
        discovery_note: "GET /api/v1/models",
        privacy_disclosure: "Routed via OpenRouter to downstream providers.",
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
      updated_at: "2026-12-29T12:00:00Z",
      capabilities: {
        supports_live_model_discovery: false,
        supports_tool_calling: true,
        supports_streaming: true,
        requires_credential: false,
        is_test_only: true,
        discovery_note: "Offline only",
        privacy_disclosure: "Zero network traffic.",
      },
    },
  ];
}

describe("ProviderSettingsDialog (BYOK & Security Controls)", () => {
  it("handles transient key entry, show/hide toggle, clearing after save, validation, and confirmed deletion", async () => {
    const onSaveCredential = vi.fn(async () => true);
    const onDeleteCredential = vi.fn(async () => true);
    const onTestConnection = vi.fn(async () => undefined);
    const onSelectProvider = vi.fn();
    const onClose = vi.fn();

    const { rerender } = render(
      <ProviderSettingsDialog
        open={true}
        initialProvider="anthropic"
        providers={makeProviders()}
        credentialStoreBackend="Windows Credential Manager"
        selectedModelByProvider={{ anthropic: "claude-sonnet-4-5-20250929" }}
        activeProviderModels={[]}
        activeCatalogueMeta={null}
        savingProvider={null}
        testingProvider={null}
        deletingProvider={null}
        refreshingModels={false}
        error={null}
        onClose={onClose}
        onSelectProvider={onSelectProvider}
        onSaveCredential={onSaveCredential}
        onDeleteCredential={onDeleteCredential}
        onTestConnection={onTestConnection}
        onRefreshModels={vi.fn(async () => undefined)}
        onClearError={vi.fn()}
      />
    );

    const user = userEvent.setup();
    expect(
      screen.getByRole("dialog", { name: /AI Provider & BYOK Settings/i })
    ).toBeInTheDocument();
    expect(screen.getByText("No API key stored")).toBeInTheDocument();

    const keyInput = screen.getByLabelText(/Enter Anthropic API key/i) as HTMLInputElement;
    expect(keyInput.type).toBe("password");

    await user.type(keyInput, "sk-ant-test-fixture-value");
    await user.click(screen.getByRole("button", { name: "Show API key" }));
    expect(keyInput.type).toBe("text");
    await user.click(screen.getByRole("button", { name: "Hide API key" }));
    expect(keyInput.type).toBe("password");

    await user.click(screen.getByRole("button", { name: "Save key" }));
    expect(onSaveCredential).toHaveBeenCalledWith("anthropic", "sk-ant-test-fixture-value");

    // Transient input cleared immediately & nothing leaked to browser storage
    await waitFor(() => expect(keyInput.value).toBe(""));
    expect(window.localStorage.length).toBe(0);
    expect(window.sessionStorage.length).toBe(0);

    // Rerender with OpenRouter (has_credential = true, masked reference, auth failure message)
    const updatedProviders = makeProviders();
    rerender(
      <ProviderSettingsDialog
        open={true}
        initialProvider="openrouter"
        providers={updatedProviders}
        credentialStoreBackend="Windows Credential Manager"
        selectedModelByProvider={{ openrouter: "anthropic/claude-sonnet-4" }}
        activeProviderModels={[]}
        activeCatalogueMeta={null}
        savingProvider={null}
        testingProvider={null}
        deletingProvider={null}
        refreshingModels={false}
        error={null}
        onClose={onClose}
        onSelectProvider={onSelectProvider}
        onSaveCredential={onSaveCredential}
        onDeleteCredential={onDeleteCredential}
        onTestConnection={onTestConnection}
        onRefreshModels={vi.fn(async () => undefined)}
        onClearError={vi.fn()}
      />
    );

    await user.click(screen.getByRole("button", { name: /OpenRouter/i }));
    expect(screen.getByText(/wincred:ARPCODE\/provider:openrouter/i)).toBeInTheDocument();
    expect(screen.getByText("OpenRouter rejected API key (401)")).toBeInTheDocument();

    // Update & Test connection buttons
    await user.click(screen.getByRole("button", { name: "Test connection" }));
    expect(onTestConnection).toHaveBeenCalledWith("openrouter");

    // Removal requires explicit confirmation first
    await user.click(screen.getByRole("button", { name: "Remove key" }));
    expect(screen.getByRole("alertdialog", { name: /Confirm key removal/i })).toBeInTheDocument();
    expect(onDeleteCredential).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Confirm remove" }));
    expect(onDeleteCredential).toHaveBeenCalledWith("openrouter");

    // Escape closes dialog cleanly
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("renders network/error states cleanly and isolates FakeProvider disclosure", async () => {
    const onSelectProvider = vi.fn();
    render(
      <ProviderSettingsDialog
        open={true}
        initialProvider={"fake" as ProviderId}
        providers={makeProviders()}
        credentialStoreBackend="Windows Credential Manager"
        selectedModelByProvider={{ fake: "fake-deterministic-v1" }}
        activeProviderModels={[]}
        activeCatalogueMeta={null}
        savingProvider={null}
        testingProvider={null}
        deletingProvider={null}
        refreshingModels={false}
        error={{
          code: "provider_unavailable",
          message: "Unable to connect to endpoint",
          correlation_id: "cid-1",
          retryable: true,
        }}
        onClose={vi.fn()}
        onSelectProvider={onSelectProvider}
        onSaveCredential={vi.fn(async () => true)}
        onDeleteCredential={vi.fn(async () => true)}
        onTestConnection={vi.fn(async () => undefined)}
        onRefreshModels={vi.fn(async () => undefined)}
        onClearError={vi.fn()}
      />
    );

    expect(screen.getByText("Offline Test Adapter")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent(/Unable to connect to endpoint/i);
  });

  it("traps keyboard focus inside dialog and restores opener focus on Escape", async () => {
    function Harness() {
      const [open, setOpen] = useState(false);
      return (
        <div>
          <button type="button" onClick={() => setOpen(true)}>
            Open Settings Harness
          </button>
          <ProviderSettingsDialog
            open={open}
            initialProvider="anthropic"
            providers={makeProviders()}
            credentialStoreBackend="Windows Credential Manager"
            selectedModelByProvider={{ anthropic: "claude-sonnet-4-5-20250929" }}
            activeProviderModels={[]}
            activeCatalogueMeta={null}
            savingProvider={null}
            testingProvider={null}
            deletingProvider={null}
            refreshingModels={false}
            error={null}
            onClose={() => setOpen(false)}
            onSelectProvider={vi.fn()}
            onSaveCredential={vi.fn(async () => true)}
            onDeleteCredential={vi.fn(async () => true)}
            onTestConnection={vi.fn(async () => undefined)}
            onRefreshModels={vi.fn(async () => undefined)}
            onClearError={vi.fn()}
          />
        </div>
      );
    }

    render(<Harness />);
    const opener = screen.getByRole("button", { name: "Open Settings Harness" });
    opener.focus();

    const user = userEvent.setup();
    await user.click(opener);

    const closeBtn = await screen.findByRole("button", { name: "Close provider settings" });
    await waitFor(() => expect(document.activeElement).toBe(closeBtn));

    // Shift+Tab from first focusable wraps to last enabled focusable inside modal (stays inside dialog)
    await user.keyboard("{Shift>}{Tab}{/Shift}");
    const dialog = screen.getByRole("dialog", { name: /AI Provider & BYOK Settings/i });
    expect(dialog.contains(document.activeElement)).toBe(true);

    // Escape closes dialog cleanly and restores focus back to opener
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await waitFor(() => expect(document.activeElement).toBe(opener));
  });
});
