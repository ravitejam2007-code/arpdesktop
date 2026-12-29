import { useEffect, useRef, useState } from "react";
import { IconCheck, IconChevronDown, IconKey, IconSettings } from "../../components/ui/Icons";
import { usePopoverPosition } from "../../hooks/usePopoverPosition";
import type { ProviderConfigSummary, ProviderId } from "../../types/ipc";
import { getConnectionMeta } from "../providers/providerStatusMeta";

interface ProviderSelectorProps {
  providers: ProviderConfigSummary[];
  selectedProvider: ProviderId;
  onSelectProvider: (nextProvider: ProviderId) => void;
  onOpenSettings: (providerId: ProviderId) => void;
  disabled?: boolean;
  loading?: boolean;
}

const COMPACT_PROVIDER_LABELS: Record<ProviderId, string> = {
  anthropic: "Anthropic",
  openrouter: "OpenRouter",
  openai: "OpenAI",
  google: "Google",
  fake: "Fake (Test)",
};

export function ProviderSelector({
  providers,
  selectedProvider,
  onSelectProvider,
  onOpenSettings,
  disabled = false,
  loading = false,
}: ProviderSelectorProps) {
  const [open, setOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const popoverRef = useRef<HTMLDivElement | null>(null);

  const { placement, style } = usePopoverPosition({
    open,
    triggerRef,
    popoverRef,
    preferredHeight: 340,
    minWidth: 280,
    preferredWidth: 310,
  });

  useEffect(() => {
    if (!open) return;

    const getMenuItems = (): HTMLButtonElement[] => {
      if (!popoverRef.current) return [];
      return Array.from(
        popoverRef.current.querySelectorAll<HTMLButtonElement>(
          '[role="menuitemradio"], [role="menuitem"]'
        )
      ).filter((el) => !el.disabled);
    };

    const handlePointerDown = (event: MouseEvent) => {
      const target = event.target as Node;
      if (
        containerRef.current &&
        !containerRef.current.contains(target) &&
        popoverRef.current &&
        !popoverRef.current.contains(target)
      ) {
        setOpen(false);
      }
    };

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        setOpen(false);
        triggerRef.current?.focus();
        return;
      }

      if (
        event.key === "ArrowDown" ||
        event.key === "ArrowUp" ||
        event.key === "Home" ||
        event.key === "End"
      ) {
        const items = getMenuItems();
        if (items.length === 0) return;
        event.preventDefault();
        const activeIndex = items.indexOf(document.activeElement as HTMLButtonElement);
        let nextIndex = 0;
        if (event.key === "ArrowDown") {
          nextIndex = activeIndex < 0 ? 0 : (activeIndex + 1) % items.length;
        } else if (event.key === "ArrowUp") {
          nextIndex = activeIndex <= 0 ? items.length - 1 : activeIndex - 1;
        } else if (event.key === "End") {
          nextIndex = items.length - 1;
        }
        items[nextIndex]?.focus();
      }
    };

    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);

  const activeConfig = providers.find((p) => p.provider_id === selectedProvider);
  const statusMeta = activeConfig ? getConnectionMeta(activeConfig.validation_status) : null;
  const triggerLabel = COMPACT_PROVIDER_LABELS[selectedProvider] ?? selectedProvider;

  const productionProviders = providers.filter((p) => !p.capabilities.is_test_only);
  const testProviders = providers.filter((p) => p.capabilities.is_test_only);

  const renderItem = (item: ProviderConfigSummary) => {
    const meta = getConnectionMeta(item.validation_status);
    const isSelected = item.provider_id === selectedProvider;
    return (
      <button
        key={item.provider_id}
        type="button"
        role="menuitemradio"
        aria-checked={isSelected}
        className={`arp-menu-item arp-provider-item ${isSelected ? "is-selected" : ""}`}
        onClick={() => {
          setOpen(false);
          onSelectProvider(item.provider_id);
          triggerRef.current?.focus();
        }}
      >
        <span className="arp-provider-item-main">
          <span className={`arp-status-dot arp-status-dot--${meta.tone}`} aria-hidden="true" />
          <span className="arp-menu-item-title">{item.display_name}</span>
        </span>
        <span className="arp-provider-item-right">
          <span className={`arp-inline-badge arp-inline-badge--${meta.tone}`}>
            {meta.shortLabel}
          </span>
          {isSelected && <IconCheck className="arp-icon arp-icon--sm" />}
        </span>
      </button>
    );
  };

  return (
    <div className="arp-popover-anchor" ref={containerRef}>
      <button
        ref={triggerRef}
        type="button"
        className="arp-pill-trigger"
        aria-label={`AI provider: ${triggerLabel}`}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-busy={loading}
        disabled={disabled}
        onClick={() => setOpen((prev) => !prev)}
      >
        {statusMeta && (
          <span
            className={`arp-status-dot arp-status-dot--${statusMeta.tone}`}
            aria-hidden="true"
          />
        )}
        <span className="arp-pill-trigger-label">{triggerLabel}</span>
        <IconChevronDown className="arp-pill-chevron" />
      </button>

      {open && (
        <div
          ref={popoverRef}
          className={`arp-menu-popover arp-provider-popover arp-popover--${placement}`}
          data-placement={placement}
          role="menu"
          aria-label="Select AI provider"
          style={style}
        >
          <div className="arp-popover-scroll">
            <div className="arp-menu-heading">BYOK Cloud Providers</div>
            {productionProviders.map(renderItem)}

            {testProviders.length > 0 && (
              <>
                <div className="arp-menu-divider" role="separator" />
                <div className="arp-menu-heading">Offline Development &amp; Testing</div>
                {testProviders.map(renderItem)}
              </>
            )}
          </div>

          <div className="arp-popover-footer">
            <div className="arp-menu-divider" role="separator" />
            <button
              type="button"
              role="menuitem"
              className="arp-menu-item arp-menu-item--action"
              onClick={() => {
                setOpen(false);
                onOpenSettings(selectedProvider);
                triggerRef.current?.focus();
              }}
            >
              <span className="arp-provider-item-main">
                <IconKey />
                <span>Configure API keys &amp; settings…</span>
              </span>
              <IconSettings className="arp-icon arp-icon--sm" />
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
