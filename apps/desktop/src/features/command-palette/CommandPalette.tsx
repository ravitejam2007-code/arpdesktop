import { Arc } from "loading-dev";
import { useEffect, useMemo, useRef, useState } from "react";
import { IconFolder, IconSearch } from "../../components/ui/Icons";
import type {
  ContextSearchItem,
  ErrorEnvelope,
  GitStatusSummary,
  ProjectSummary,
} from "../../types/ipc";
import {
  filterAndRankCommands,
  type CommandAvailabilityContext,
  type SlashCommandId,
} from "./commandRegistry";

export type PaletteTab = "commands" | "context";

interface CommandPaletteProps {
  open: boolean;
  initialTab?: PaletteTab;
  initialQuery?: string;
  availabilityCtx: CommandAvailabilityContext;
  activeProject: ProjectSummary | null;
  gitStatus: GitStatusSummary | null;
  contextQuery: string;
  contextResults: ContextSearchItem[];
  contextSearching: boolean;
  contextError: ErrorEnvelope | null;
  selectedContextPaths: Set<string>;
  onContextQueryChange: (q: string) => void;
  onSelectContextItem: (item: ContextSearchItem) => void;
  onExecuteCommand: (commandId: SlashCommandId) => void;
  onClose: () => void;
}

export function CommandPalette({
  open,
  initialTab = "commands",
  initialQuery = "",
  availabilityCtx,
  activeProject,
  gitStatus,
  contextQuery,
  contextResults,
  contextSearching,
  contextError,
  selectedContextPaths,
  onContextQueryChange,
  onSelectContextItem,
  onExecuteCommand,
  onClose,
}: CommandPaletteProps) {
  const [tab, setTab] = useState<PaletteTab>(initialTab);
  const [cmdQuery, setCmdQuery] = useState(initialQuery);
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const restoreFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (open) {
      restoreFocusRef.current = document.activeElement as HTMLElement | null;
      setTab(initialTab);
      setCmdQuery(initialQuery);
      setActiveIndex(0);
      window.setTimeout(() => inputRef.current?.focus(), 0);
    } else if (restoreFocusRef.current) {
      restoreFocusRef.current.focus();
      restoreFocusRef.current = null;
    }
  }, [open, initialTab, initialQuery]);

  const rankedCommands = useMemo(
    () => filterAndRankCommands(cmdQuery, availabilityCtx),
    [cmdQuery, availabilityCtx]
  );

  useEffect(() => {
    setActiveIndex(0);
  }, [tab, cmdQuery, contextResults.length]);

  useEffect(() => {
    if (!open) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
        return;
      }

      const count = tab === "commands" ? rankedCommands.length : contextResults.length;
      if (count === 0) return;

      if (event.key === "ArrowDown") {
        event.preventDefault();
        setActiveIndex((prev) => (prev + 1) % count);
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        setActiveIndex((prev) => (prev - 1 + count) % count);
      } else if (event.key === "Enter") {
        if (tab === "commands") {
          const chosen = rankedCommands[activeIndex];
          if (chosen && chosen.availability.enabled) {
            event.preventDefault();
            onExecuteCommand(chosen.command.id);
            onClose();
          }
        } else {
          const chosen = contextResults[activeIndex];
          if (chosen && !chosen.sensitive_blocked) {
            event.preventDefault();
            onSelectContextItem(chosen);
          }
        }
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [
    open,
    tab,
    rankedCommands,
    contextResults,
    activeIndex,
    onExecuteCommand,
    onSelectContextItem,
    onClose,
  ]);

  if (!open) return null;

  const projectFooter = activeProject
    ? `${activeProject.display_name}${gitStatus?.branch ? ` (${gitStatus.branch})` : ""}`
    : "No workspace selected";

  return (
    <div
      className="arp-modal-backdrop arp-palette-backdrop"
      role="presentation"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="arp-palette-dialog"
        role="dialog"
        aria-modal="true"
        aria-label="ARPCODE Command Palette"
      >
        <div className="arp-palette-query-row">
          <span className="arp-palette-prefix" aria-hidden="true">
            {tab === "commands" ? "/" : "@"}
          </span>
          <input
            ref={inputRef}
            type="text"
            className="arp-palette-input"
            aria-label={tab === "commands" ? "Search slash commands" : "Search project context"}
            placeholder={
              tab === "commands"
                ? "Type a slash command (/plan, /build, /model, /diff, /compact)..."
                : "Search files or folders in workspace..."
            }
            value={tab === "commands" ? cmdQuery : contextQuery}
            onChange={(e) => {
              if (tab === "commands") setCmdQuery(e.target.value);
              else onContextQueryChange(e.target.value);
            }}
          />
          <button type="button" className="arp-esc-pill" onClick={onClose}>
            ESC
          </button>
        </div>

        <div className="arp-palette-tabs" role="tablist" aria-label="Command Palette sections">
          <button
            type="button"
            role="tab"
            aria-selected={tab === "commands"}
            className={`arp-palette-tab ${tab === "commands" ? "is-active" : ""}`}
            onClick={() => {
              setTab("commands");
              inputRef.current?.focus();
            }}
          >
            Slash Commands (/)
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === "context"}
            className={`arp-palette-tab ${tab === "context" ? "is-active" : ""}`}
            onClick={() => {
              setTab("context");
              inputRef.current?.focus();
            }}
          >
            Project Context (@)
          </button>
        </div>

        <div className="arp-palette-list" role="listbox" aria-label="Command palette results">
          {tab === "commands" ? (
            rankedCommands.length === 0 ? (
              <div className="arp-empty-state">No commands match "{cmdQuery}".</div>
            ) : (
              rankedCommands.map((entry, idx) => {
                const isActive = idx === activeIndex;
                return (
                  <button
                    key={entry.command.id}
                    type="button"
                    role="option"
                    aria-selected={isActive}
                    disabled={!entry.availability.enabled}
                    className={`arp-palette-row ${isActive ? "is-active" : ""} ${!entry.availability.enabled ? "is-disabled" : ""}`}
                    onClick={() => onExecuteCommand(entry.command.id)}
                  >
                    <div className="arp-palette-row-left">
                      <span className="arp-palette-cmd-icon" aria-hidden="true">
                        <IconSearch className="arp-icon arp-icon--sm" />
                      </span>
                      <div className="arp-palette-row-text">
                        <span className="arp-palette-row-title">{entry.command.slash}</span>
                        <span className="arp-palette-row-desc">
                          {entry.availability.enabled
                            ? entry.command.description
                            : entry.availability.disabledReason}
                        </span>
                      </div>
                    </div>
                    <span className="arp-palette-shortcut">{entry.command.shortcutHint}</span>
                  </button>
                );
              })
            )
          ) : !activeProject ? (
            <div className="arp-empty-state">
              Open a local project folder first to search workspace files.
            </div>
          ) : contextError ? (
            <div className="arp-turn-error" role="alert">
              <span className="arp-turn-error-code">{contextError.code}</span>
              <span>{contextError.message}</span>
            </div>
          ) : contextSearching && contextResults.length === 0 ? (
            <div className="arp-empty-state arp-loading-inline">
              <Arc size={14} />
              <span>Searching workspace…</span>
            </div>
          ) : contextResults.length === 0 ? (
            <div className="arp-empty-state">
              {contextQuery.trim()
                ? `No files match "${contextQuery}".`
                : "No eligible workspace files found."}
            </div>
          ) : (
            contextResults.map((item, idx) => {
              const isActive = idx === activeIndex;
              const isAttached = selectedContextPaths.has(`${item.kind}:${item.relative_path}`);
              return (
                <button
                  key={`${item.kind}:${item.relative_path}`}
                  type="button"
                  role="option"
                  aria-selected={isActive}
                  disabled={item.sensitive_blocked}
                  className={`arp-palette-row ${isActive ? "is-active" : ""} ${item.sensitive_blocked ? "is-disabled" : ""}`}
                  onClick={() => onSelectContextItem(item)}
                >
                  <div className="arp-palette-row-left">
                    <span className="arp-palette-cmd-icon" aria-hidden="true">
                      {item.kind === "folder" ? (
                        <IconFolder className="arp-icon arp-icon--sm" />
                      ) : (
                        <span>@</span>
                      )}
                    </span>
                    <div className="arp-palette-row-text">
                      <span className="arp-palette-row-title">{item.relative_path}</span>
                      <span className="arp-palette-row-desc">
                        {item.sensitive_blocked
                          ? (item.block_reason ?? "Excluded by sensitive-file policy")
                          : item.kind === "folder"
                            ? "Attach folder files"
                            : "Attach file to prompt"}
                      </span>
                    </div>
                  </div>
                  <span className="arp-palette-shortcut">
                    {item.sensitive_blocked ? "Blocked" : isAttached ? "Attached" : item.kind}
                  </span>
                </button>
              );
            })
          )}
        </div>

        <div className="arp-palette-footer">
          <span>↑↓ Navigate · ↵ Execute</span>
          <span className="arp-palette-project">{projectFooter}</span>
        </div>
      </div>
    </div>
  );
}
