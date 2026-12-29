import { useEffect, useRef, useState } from "react";
import { IconClose, IconEye, IconEyeOff, IconKey, IconRefresh } from "../../components/ui/Icons";
import type {
  ErrorEnvelope,
  ModelInfo,
  ProviderCatalogueResponse,
  ProviderConfigSummary,
  ProviderId,
} from "../../types/ipc";
import { getConnectionMeta } from "./providerStatusMeta";

interface ProviderSettingsDialogProps {
  open: boolean;
  initialProvider: ProviderId;
  providers: ProviderConfigSummary[];
  credentialStoreBackend: string;
  selectedModelByProvider: Record<string, string>;
  activeProviderModels: ModelInfo[];
  activeCatalogueMeta: Omit<ProviderCatalogueResponse, "models"> | null;
  savingProvider: ProviderId | null;
  testingProvider: ProviderId | null;
  deletingProvider: ProviderId | null;
  refreshingModels: boolean;
  error: ErrorEnvelope | null;
  onClose: () => void;
  onSelectProvider: (providerId: ProviderId) => void;
  onSaveCredential: (providerId: ProviderId, apiKey: string) => Promise<boolean>;
  onDeleteCredential: (providerId: ProviderId) => Promise<boolean>;
  onTestConnection: (providerId: ProviderId) => Promise<void>;
  onRefreshModels: (providerId: ProviderId) => Promise<void>;
  onClearError: () => void;
}

export function ProviderSettingsDialog({
  open,
  initialProvider,
  providers,
  credentialStoreBackend,
  selectedModelByProvider,
  activeProviderModels,
  activeCatalogueMeta,
  savingProvider,
  testingProvider,
  deletingProvider,
  refreshingModels,
  error,
  onClose,
  onSelectProvider,
  onSaveCredential,
  onDeleteCredential,
  onTestConnection,
  onRefreshModels,
  onClearError,
}: ProviderSettingsDialogProps) {
  const [viewedProvider, setViewedProvider] = useState<ProviderId>(initialProvider);
  const [apiKeyDraft, setApiKeyDraft] = useState("");
  const [showKey, setShowKey] = useState(false);
  const [confirmingRemove, setConfirmingRemove] = useState(false);
  const [localHint, setLocalHint] = useState<string | null>(null);

  const dialogRef = useRef<HTMLDivElement | null>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const closeButtonRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (!open) return;

    previousFocusRef.current = document.activeElement as HTMLElement | null;
    setViewedProvider(initialProvider);
    setApiKeyDraft("");
    setShowKey(false);
    setConfirmingRemove(false);
    setLocalHint(null);

    const timer = window.setTimeout(() => {
      closeButtonRef.current?.focus();
    }, 0);

    return () => {
      window.clearTimeout(timer);
      // Clear transient secret input immediately on dialog unmount/close
      setApiKeyDraft("");
      setShowKey(false);
      setConfirmingRemove(false);
      previousFocusRef.current?.focus();
    };
  }, [open, initialProvider]);

  useEffect(() => {
    if (!open) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        if (confirmingRemove) {
          setConfirmingRemove(false);
          return;
        }
        onClose();
        return;
      }

      if (event.key === "Tab" && dialogRef.current) {
        const focusables = Array.from(
          dialogRef.current.querySelectorAll<HTMLElement>(
            'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'
          )
        );
        if (focusables.length === 0) return;
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        if (!first || !last) return;

        if (event.shiftKey && document.activeElement === first) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault();
          first.focus();
        }
      }
    };

    document.addEventListener("keydown", handleKeyDown);
    return () => document.removeEventListener("keydown", handleKeyDown);
  }, [open, confirmingRemove, onClose]);

  if (!open) return null;

  const activeConfig =
    providers.find((p) => p.provider_id === viewedProvider) ?? providers[0] ?? null;

  if (!activeConfig) {
    return null;
  }

  const meta = getConnectionMeta(activeConfig.validation_status);
  const isBusy =
    savingProvider === activeConfig.provider_id ||
    testingProvider === activeConfig.provider_id ||
    deletingProvider === activeConfig.provider_id;
  const isTestOnly = activeConfig.capabilities.is_test_only;
  const configuredModel =
    selectedModelByProvider[activeConfig.provider_id] ??
    activeConfig.default_model_id ??
    "Default model";

  const handleSwitchTab = (pid: ProviderId) => {
    setViewedProvider(pid);
    setApiKeyDraft("");
    setShowKey(false);
    setConfirmingRemove(false);
    setLocalHint(null);
    onClearError();
    onSelectProvider(pid);
  };

  const handleSubmitKey = async (e: React.FormEvent) => {
    e.preventDefault();
    const candidate = apiKeyDraft.trim();
    if (!candidate) {
      setLocalHint("Enter an API key before saving.");
      return;
    }
    setLocalHint(null);
    const ok = await onSaveCredential(activeConfig.provider_id, candidate);
    // Clear transient input immediately after submission
    setApiKeyDraft("");
    setShowKey(false);
    if (ok) {
      setLocalHint(
        "Credential stored in OS vault. Click Test connection to validate with provider."
      );
    }
  };

  const handleConfirmedDelete = async () => {
    const ok = await onDeleteCredential(activeConfig.provider_id);
    setConfirmingRemove(false);
    setApiKeyDraft("");
    setShowKey(false);
    if (ok) {
      setLocalHint("Credential removed from OS vault.");
    }
  };

  return (
    <div
      className="arp-modal-backdrop"
      role="presentation"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) {
          onClose();
        }
      }}
    >
      <div
        ref={dialogRef}
        className="arp-settings-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="arp-provider-settings-title"
      >
        <div className="arp-settings-header">
          <div>
            <h2 id="arp-provider-settings-title" className="arp-settings-title">
              AI Provider &amp; BYOK Settings
            </h2>
            <p className="arp-settings-subtitle">
              Store keys natively in {credentialStoreBackend}. Keys are never persisted in SQLite,
              browser storage, or logs.
            </p>
          </div>
          <button
            ref={closeButtonRef}
            type="button"
            className="arp-icon-close-btn"
            aria-label="Close provider settings"
            onClick={onClose}
          >
            <IconClose />
          </button>
        </div>

        <div className="arp-settings-body">
          <nav className="arp-settings-rail" aria-label="AI providers">
            {providers.map((item) => {
              const itemMeta = getConnectionMeta(item.validation_status);
              const isSelected = item.provider_id === activeConfig.provider_id;
              return (
                <button
                  key={item.provider_id}
                  type="button"
                  className={`arp-rail-item ${isSelected ? "is-active" : ""}`}
                  aria-current={isSelected ? "page" : undefined}
                  onClick={() => handleSwitchTab(item.provider_id)}
                >
                  <div className="arp-rail-item-top">
                    <span className="arp-rail-item-name">{item.display_name}</span>
                    <span
                      className={`arp-status-dot arp-status-dot--${itemMeta.tone}`}
                      aria-hidden="true"
                    />
                  </div>
                  <span className="arp-rail-item-sub">{itemMeta.shortLabel}</span>
                </button>
              );
            })}
          </nav>

          <div className="arp-settings-detail">
            <div className="arp-detail-head">
              <div>
                <h3 className="arp-detail-title">{activeConfig.display_name}</h3>
                <div className="arp-detail-meta">
                  Active model: <code>{configuredModel}</code>
                </div>
              </div>
              <span className={`arp-status-pill arp-status-pill--${meta.tone}`}>
                <span className="arp-status-dot" aria-hidden="true" />
                <span>{meta.label}</span>
              </span>
            </div>

            {activeConfig.validation_message && (
              <div className="arp-status-message" role="status">
                {activeConfig.validation_message}
                {activeConfig.validated_at && (
                  <span className="arp-validated-ts">
                    {" "}
                    (Verified: {new Date(activeConfig.validated_at).toLocaleString()})
                  </span>
                )}
              </div>
            )}

            {isTestOnly ? (
              <div className="arp-byok-box">
                <strong>Offline Test Adapter</strong>
                <p>
                  FakeProvider executes offline deterministic test scenarios and requires no API key
                  or external HTTPS traffic. It is reserved for automated testing and offline UI
                  verification.
                </p>
              </div>
            ) : (
              <form className="arp-cred-form" onSubmit={(e) => void handleSubmitKey(e)}>
                <div className="arp-cred-stored-row">
                  <span className="arp-cred-label">
                    <IconKey /> Stored credential status:
                  </span>
                  {activeConfig.has_credential ? (
                    <span className="arp-cred-masked">
                      •••••••••••• ({activeConfig.keychain_ref ?? "OS Credential Store"})
                    </span>
                  ) : (
                    <span className="arp-cred-missing">No API key stored</span>
                  )}
                </div>

                <label htmlFor="arp-api-key-input" className="arp-input-label">
                  {activeConfig.has_credential
                    ? `Replace ${activeConfig.display_name} API key`
                    : `Enter ${activeConfig.display_name} API key`}
                </label>

                <div className="arp-key-input-row">
                  <input
                    id="arp-api-key-input"
                    type={showKey ? "text" : "password"}
                    className="arp-text-input"
                    autoComplete="off"
                    spellCheck={false}
                    placeholder="Paste your API key (cleared after submit)..."
                    value={apiKeyDraft}
                    disabled={isBusy}
                    onChange={(e) => setApiKeyDraft(e.target.value)}
                  />
                  <button
                    type="button"
                    className="arp-secondary-btn"
                    aria-label={showKey ? "Hide API key" : "Show API key"}
                    disabled={isBusy}
                    onClick={() => setShowKey((prev) => !prev)}
                  >
                    {showKey ? <IconEyeOff /> : <IconEye />}
                    <span>{showKey ? "Hide" : "Show"}</span>
                  </button>
                </div>

                <div className="arp-cred-actions">
                  <button
                    type="submit"
                    className="arp-primary-btn"
                    disabled={isBusy || apiKeyDraft.trim().length === 0}
                  >
                    {savingProvider === activeConfig.provider_id
                      ? "Saving…"
                      : activeConfig.has_credential
                        ? "Update key"
                        : "Save key"}
                  </button>

                  <button
                    type="button"
                    className="arp-secondary-btn"
                    disabled={isBusy || !activeConfig.has_credential}
                    onClick={() => {
                      setLocalHint(null);
                      void onTestConnection(activeConfig.provider_id);
                    }}
                  >
                    {testingProvider === activeConfig.provider_id ? "Testing…" : "Test connection"}
                  </button>

                  {activeConfig.has_credential && !confirmingRemove && (
                    <button
                      type="button"
                      className="arp-danger-btn"
                      disabled={isBusy}
                      onClick={() => setConfirmingRemove(true)}
                    >
                      Remove key
                    </button>
                  )}
                </div>

                {confirmingRemove && (
                  <div
                    className="arp-confirm-remove"
                    role="alertdialog"
                    aria-label="Confirm key removal"
                  >
                    <span>
                      Remove the stored {activeConfig.display_name} API key from Windows Credential
                      Manager?
                    </span>
                    <div className="arp-confirm-actions">
                      <button
                        type="button"
                        className="arp-danger-btn"
                        disabled={deletingProvider === activeConfig.provider_id}
                        onClick={() => void handleConfirmedDelete()}
                      >
                        {deletingProvider === activeConfig.provider_id
                          ? "Removing…"
                          : "Confirm remove"}
                      </button>
                      <button
                        type="button"
                        className="arp-secondary-btn"
                        disabled={deletingProvider === activeConfig.provider_id}
                        onClick={() => setConfirmingRemove(false)}
                      >
                        Cancel
                      </button>
                    </div>
                  </div>
                )}
              </form>
            )}

            <div className="arp-discovery-row">
              <div>
                <div className="arp-discovery-title">Model Catalogue</div>
                <div className="arp-discovery-note">
                  {activeConfig.capabilities.discovery_note}
                  {activeCatalogueMeta?.provider_id === activeConfig.provider_id && (
                    <span> ({activeProviderModels.length} models cached)</span>
                  )}
                </div>
              </div>
              <button
                type="button"
                className="arp-secondary-btn"
                disabled={
                  refreshingModels || isBusy || (!isTestOnly && !activeConfig.has_credential)
                }
                onClick={() => void onRefreshModels(activeConfig.provider_id)}
              >
                <IconRefresh />
                <span>{refreshingModels ? "Refreshing…" : "Refresh models"}</span>
              </button>
            </div>

            {localHint && (
              <div className="arp-settings-notice" role="status">
                {localHint}
              </div>
            )}

            {error && (
              <div className="arp-home-alert arp-home-alert--error" role="alert">
                <span>
                  {error.code}: {error.message}
                </span>
                <button type="button" className="arp-alert-dismiss" onClick={onClearError}>
                  Dismiss
                </button>
              </div>
            )}

            <div className="arp-byok-box">
              <strong>Privacy &amp; BYOK Billing Transparency</strong>
              <p>{activeConfig.capabilities.privacy_disclosure}</p>
              <p>
                You provide your own API credentials and are responsible for provider usage charges
                and rate limits. Launching ARPCODE or switching providers never sends prompts or
                project files automatically.
              </p>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
