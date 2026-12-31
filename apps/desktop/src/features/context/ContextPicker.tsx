import { Arc } from "loading-dev";
import { useEffect, useRef, useState, type RefObject } from "react";
import { IconClose, IconFolder, IconSearch } from "../../components/ui/Icons";
import { usePopoverPosition } from "../../hooks/usePopoverPosition";
import type { ContextSearchItem, ErrorEnvelope } from "../../types/ipc";

interface ContextPickerProps {
  open: boolean;
  triggerRef: RefObject<HTMLElement | null>;
  hasWorkspace: boolean;
  query: string;
  results: ContextSearchItem[];
  truncated: boolean;
  searching: boolean;
  error: ErrorEnvelope | null;
  selectedPaths: Set<string>;
  onQueryChange: (nextQuery: string) => void;
  onSelectItem: (item: ContextSearchItem) => void;
  onClose: () => void;
}

function formatBytes(bytes: number | null): string {
  if (bytes === null) return "";
  if (bytes < 1024) return `${bytes} B`;
  return `${(bytes / 1024).toFixed(1)} KB`;
}

export function ContextPicker({
  open,
  triggerRef,
  hasWorkspace,
  query,
  results,
  truncated,
  searching,
  error,
  selectedPaths,
  onQueryChange,
  onSelectItem,
  onClose,
}: ContextPickerProps) {
  const popoverRef = useRef<HTMLDivElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const [activeIndex, setActiveIndex] = useState(0);

  const { placement, style } = usePopoverPosition({
    open,
    triggerRef,
    popoverRef,
    preferredHeight: 360,
    preferredWidth: 420,
  });

  useEffect(() => {
    setActiveIndex(0);
  }, [results, query]);

  useEffect(() => {
    if (!open) return;
    inputRef.current?.focus();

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
      if (results.length === 0) return;

      if (event.key === "ArrowDown") {
        event.preventDefault();
        setActiveIndex((prev) => (prev + 1) % results.length);
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        setActiveIndex((prev) => (prev - 1 + results.length) % results.length);
      } else if (event.key === "Enter" && document.activeElement === inputRef.current) {
        const chosen = results[activeIndex];
        if (chosen && !chosen.sensitive_blocked) {
          event.preventDefault();
          onSelectItem(chosen);
        }
      }
    };

    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [open, results, activeIndex, onSelectItem, onClose, triggerRef]);

  if (!open) return null;

  return (
    <div
      ref={popoverRef}
      className={`arp-menu-popover arp-context-popover arp-popover--${placement}`}
      data-placement={placement}
      role="dialog"
      aria-label="Attach workspace context (@)"
      style={style}
    >
      <div className="arp-popover-header">
        <div className="arp-model-search-row">
          <div className="arp-search-box">
            <IconSearch className="arp-icon arp-icon--sm arp-search-icon" />
            <input
              ref={inputRef}
              type="text"
              className="arp-search-input"
              aria-label="Search workspace files and folders"
              placeholder="Search files or folders..."
              value={query}
              onChange={(e) => onQueryChange(e.target.value)}
            />
          </div>
          <button
            type="button"
            className="arp-icon-close-btn"
            aria-label="Close context picker"
            onClick={onClose}
          >
            <IconClose />
          </button>
        </div>
      </div>

      <div
        className="arp-popover-scroll arp-context-results"
        role="listbox"
        aria-label="Workspace context matches"
      >
        {!hasWorkspace ? (
          <div className="arp-empty-state">
            Select a local project folder first to attach workspace files or folders.
          </div>
        ) : error ? (
          <div className="arp-turn-error" role="alert">
            <span className="arp-turn-error-code">{error.code}</span>
            <span>{error.message}</span>
          </div>
        ) : searching && results.length === 0 ? (
          <div className="arp-empty-state arp-loading-inline">
            <Arc size={14} />
            <span>Searching workspace…</span>
          </div>
        ) : results.length === 0 ? (
          <div className="arp-empty-state">
            {query.trim()
              ? `No eligible workspace files match "${query}".`
              : "No eligible workspace files found."}
          </div>
        ) : (
          results.map((item, idx) => {
            const isSelected = selectedPaths.has(`${item.kind}:${item.relative_path}`);
            const isActive = idx === activeIndex;
            return (
              <button
                key={`${item.kind}:${item.relative_path}`}
                type="button"
                role="option"
                aria-selected={isSelected}
                disabled={item.sensitive_blocked}
                className={`arp-context-item ${isActive ? "is-active" : ""} ${isSelected ? "is-selected" : ""} ${item.sensitive_blocked ? "is-blocked" : ""}`}
                onClick={() => onSelectItem(item)}
              >
                <span className="arp-context-item-main">
                  {item.kind === "folder" ? (
                    <IconFolder className="arp-icon arp-icon--sm arp-meta-icon" />
                  ) : (
                    <span className="arp-file-badge" aria-hidden="true">
                      @
                    </span>
                  )}
                  <span className="arp-context-item-path">{item.relative_path}</span>
                </span>
                <span className="arp-context-item-right">
                  {item.sensitive_blocked ? (
                    <span className="arp-cap-pill arp-cap-pill--warn">Blocked</span>
                  ) : isSelected ? (
                    <span className="arp-cap-pill">Attached</span>
                  ) : item.kind === "folder" ? (
                    <span className="arp-cap-pill">Folder</span>
                  ) : (
                    <span className="arp-context-item-size">{formatBytes(item.size_bytes)}</span>
                  )}
                </span>
              </button>
            );
          })
        )}
      </div>

      {truncated && (
        <div className="arp-popover-footer arp-context-footer">
          Showing top {results.length} matches. Refine your query to narrow results.
        </div>
      )}
    </div>
  );
}
