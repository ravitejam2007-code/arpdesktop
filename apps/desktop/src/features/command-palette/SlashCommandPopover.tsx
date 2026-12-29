import { useEffect, useMemo, useRef, useState, type RefObject } from "react";
import { usePopoverPosition } from "../../hooks/usePopoverPosition";
import {
  filterAndRankCommands,
  type CommandAvailabilityContext,
  type SlashCommandId,
} from "./commandRegistry";

interface SlashCommandPopoverProps {
  open: boolean;
  triggerRef: RefObject<HTMLElement | null>;
  query: string;
  availabilityCtx: CommandAvailabilityContext;
  onSelectCommand: (id: SlashCommandId) => void;
  onClose: () => void;
}

export function SlashCommandPopover({
  open,
  triggerRef,
  query,
  availabilityCtx,
  onSelectCommand,
  onClose,
}: SlashCommandPopoverProps) {
  const popoverRef = useRef<HTMLDivElement | null>(null);
  const [activeIndex, setActiveIndex] = useState(0);

  const { placement, style } = usePopoverPosition({
    open,
    triggerRef,
    popoverRef,
    preferredHeight: 280,
    preferredWidth: 380,
  });

  const ranked = useMemo(
    () => filterAndRankCommands(query, availabilityCtx),
    [query, availabilityCtx]
  );

  useEffect(() => {
    setActiveIndex(0);
  }, [query, ranked.length]);

  useEffect(() => {
    if (!open) return;

    const handlePointerDown = (event: MouseEvent) => {
      const target = event.target as Node;
      if (
        popoverRef.current &&
        !popoverRef.current.contains(target) &&
        triggerRef.current &&
        !triggerRef.current.contains(target)
      ) {
        onClose();
      }
    };

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
        return;
      }
      if (ranked.length === 0) return;

      if (event.key === "ArrowDown") {
        event.preventDefault();
        setActiveIndex((prev) => (prev + 1) % ranked.length);
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        setActiveIndex((prev) => (prev - 1 + ranked.length) % ranked.length);
      } else if (event.key === "Enter" && !event.shiftKey) {
        const chosen = ranked[activeIndex];
        if (chosen) {
          event.preventDefault();
          event.stopPropagation();
          if (chosen.availability.enabled) {
            onSelectCommand(chosen.command.id);
          }
        }
      }
    };

    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown, true);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown, true);
    };
  }, [open, ranked, activeIndex, onSelectCommand, onClose, triggerRef]);

  if (!open) return null;

  return (
    <div
      ref={popoverRef}
      className={`arp-menu-popover arp-slash-popover arp-popover--${placement}`}
      data-placement={placement}
      role="listbox"
      aria-label="Slash command suggestions"
      style={style}
    >
      <div className="arp-menu-heading">Slash Commands (/)</div>
      <div className="arp-popover-scroll">
        {ranked.length === 0 ? (
          <div className="arp-empty-state">Unknown command "/{query}".</div>
        ) : (
          ranked.map((entry, idx) => {
            const isActive = idx === activeIndex;
            return (
              <button
                key={entry.command.id}
                type="button"
                role="option"
                aria-selected={isActive}
                disabled={!entry.availability.enabled}
                className={`arp-palette-row ${isActive ? "is-active" : ""} ${!entry.availability.enabled ? "is-disabled" : ""}`}
                onClick={() => onSelectCommand(entry.command.id)}
              >
                <div className="arp-palette-row-text">
                  <span className="arp-palette-row-title">{entry.command.slash}</span>
                  <span className="arp-palette-row-desc">
                    {entry.availability.enabled
                      ? entry.command.description
                      : entry.availability.disabledReason}
                  </span>
                </div>
                <span className="arp-palette-shortcut">{entry.command.shortcutHint}</span>
              </button>
            );
          })
        )}
      </div>
    </div>
  );
}
