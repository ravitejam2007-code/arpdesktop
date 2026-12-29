import { useEffect, useMemo, useRef, useState } from "react";
import { IconCheck, IconChevronDown, IconRefresh, IconSearch } from "../../components/ui/Icons";
import type { ModelInfo, ProviderCatalogueResponse, ProviderId } from "../../types/ipc";
import { formatContextWindow } from "../providers/providerStatusMeta";

interface ModelSelectorProps {
  provider: ProviderId;
  modelId: string;
  models: ModelInfo[];
  catalogueMeta: Omit<ProviderCatalogueResponse, "models"> | null;
  hasCredential: boolean;
  isTestOnly: boolean;
  loading?: boolean;
  refreshing?: boolean;
  disabled?: boolean;
  onSelectModel: (nextModelId: string) => void;
  onRefreshModels: () => void;
  onOpenSettings: () => void;
}

export function ModelSelector({
  provider,
  modelId,
  models,
  catalogueMeta,
  hasCredential,
  isTestOnly,
  loading = false,
  refreshing = false,
  disabled = false,
  onSelectModel,
  onRefreshModels,
  onOpenSettings,
}: ModelSelectorProps) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const containerRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!open) return;

    searchInputRef.current?.focus();

    const handlePointerDown = (event: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(event.target as Node)) {
        setOpen(false);
      }
    };

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        setOpen(false);
        triggerRef.current?.focus();
      }
    };

    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);

  const activeModel = models.find((m) => m.model_id === modelId);
  const triggerText = loading
    ? "Loading models…"
    : (activeModel?.model_id ?? (modelId || "No models cached"));

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return models;
    return models.filter(
      (m) => m.model_id.toLowerCase().includes(q) || m.display_name.toLowerCase().includes(q)
    );
  }, [models, query]);

  const availableModels = filtered.filter((m) => m.is_available && !m.is_deprecated);
  const unavailableModels = filtered.filter((m) => !m.is_available || m.is_deprecated);
  const canRefresh = isTestOnly || hasCredential;

  const renderModelOption = (m: ModelInfo) => {
    const selected = m.model_id === modelId;
    const ctxText = formatContextWindow(m.context_window);

    return (
      <button
        key={m.model_id}
        type="button"
        role="option"
        aria-selected={selected}
        className={`arp-model-option ${selected ? "is-selected" : ""} ${!m.is_available || m.is_deprecated ? "is-unavailable" : ""}`}
        onClick={() => {
          onSelectModel(m.model_id);
          setOpen(false);
          setQuery("");
          triggerRef.current?.focus();
        }}
      >
        <div className="arp-model-option-top">
          <span className="arp-model-option-name">{m.display_name}</span>
          {selected && <IconCheck className="arp-icon arp-icon--sm" />}
        </div>
        <div className="arp-model-option-id">{m.model_id}</div>
        <div className="arp-model-caps">
          {ctxText && <span className="arp-cap-pill">{ctxText}</span>}
          {m.supports_tools && <span className="arp-cap-pill">Tools</span>}
          {m.supports_streaming && <span className="arp-cap-pill">Stream</span>}
          {m.supports_vision === true && <span className="arp-cap-pill">Vision</span>}
          {m.supports_reasoning === true && <span className="arp-cap-pill">Reasoning</span>}
          {m.discovery_source === "hybrid" && <span className="arp-cap-pill">Hybrid</span>}
          {m.is_deprecated && <span className="arp-cap-pill arp-cap-pill--warn">Deprecated</span>}
          {!m.is_available && <span className="arp-cap-pill arp-cap-pill--muted">Unavailable</span>}
        </div>
      </button>
    );
  };

  return (
    <div className="arp-popover-anchor" ref={containerRef}>
      <button
        ref={triggerRef}
        type="button"
        className="arp-pill-trigger arp-pill-trigger--model"
        aria-label={`AI model (${provider}): ${triggerText}`}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-busy={loading || refreshing}
        disabled={disabled}
        onClick={() => setOpen((prev) => !prev)}
      >
        <span className="arp-pill-trigger-label">{triggerText}</span>
        <IconChevronDown className="arp-pill-chevron" />
      </button>

      {open && (
        <div
          className="arp-menu-popover arp-model-popover"
          role="dialog"
          aria-label="Select AI model"
        >
          <div className="arp-model-search-row">
            <div className="arp-search-box">
              <IconSearch className="arp-icon arp-icon--sm arp-search-icon" />
              <input
                ref={searchInputRef}
                type="text"
                className="arp-search-input"
                aria-label="Search models"
                placeholder="Search models..."
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
            </div>

            <button
              type="button"
              className="arp-mini-btn"
              disabled={refreshing || !canRefresh}
              title={
                canRefresh
                  ? "Refresh models from provider endpoint"
                  : "Save an API key in Provider Settings to refresh live models"
              }
              onClick={onRefreshModels}
            >
              <IconRefresh />
              <span>{refreshing ? "Refreshing…" : "Refresh"}</span>
            </button>
          </div>

          <div className="arp-model-meta-banner">
            <span>
              Source:{" "}
              <strong>
                {catalogueMeta?.cache_source === "live_refreshed"
                  ? "Live + Curated"
                  : catalogueMeta?.cache_source === "cached"
                    ? "Cached"
                    : "Curated baseline"}
              </strong>
            </span>
            {!canRefresh && (
              <button
                type="button"
                className="arp-inline-link-btn"
                onClick={() => {
                  setOpen(false);
                  onOpenSettings();
                }}
              >
                Add API key for live discovery
              </button>
            )}
          </div>

          {catalogueMeta?.discovery_note && (
            <div className="arp-model-note">{catalogueMeta.discovery_note}</div>
          )}

          <div className="arp-model-list" role="listbox" aria-label="Available models">
            {loading ? (
              <div className="arp-empty-state">Loading cached models...</div>
            ) : filtered.length === 0 ? (
              <div className="arp-empty-state">
                {models.length === 0
                  ? "No models found in local cache."
                  : `No models match "${query}".`}
              </div>
            ) : (
              <>
                {availableModels.map(renderModelOption)}
                {unavailableModels.length > 0 && (
                  <>
                    <div className="arp-menu-divider" role="separator" />
                    <div className="arp-menu-heading">Deprecated or Unavailable</div>
                    {unavailableModels.map(renderModelOption)}
                  </>
                )}
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
