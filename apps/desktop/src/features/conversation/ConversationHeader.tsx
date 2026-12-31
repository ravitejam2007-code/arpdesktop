import { Arc } from "loading-dev";
import { IconHistory, IconPlus, IconSearch, IconSettings } from "../../components/ui/Icons";
import type { ProviderConnectionState, SessionSummary, TurnRecord } from "../../types/ipc";
import { getConnectionMeta } from "../providers/providerStatusMeta";

interface ConversationHeaderProps {
  session: SessionSummary;
  isStreaming: boolean;
  latestTurn: TurnRecord | null;
  providerStatus: ProviderConnectionState;
  onToggleHistory: () => void;
  onNewConversation: () => void;
  onOpenSettings: () => void;
  onOpenCommandPalette?: () => void;
  patchCount?: number;
  onOpenPatchHistory?: () => void;
  commandCount?: number;
  onOpenCommandHistory?: () => void;
  onGoHome: () => void;
}

function getSessionStatusDisplay(session: SessionSummary, isStreaming: boolean) {
  if (isStreaming || session.status === "working") {
    return { label: "Working", tone: "warning" as const };
  }
  switch (session.status) {
    case "ready":
      return { label: "Ready", tone: "clean" as const };
    case "needs_approval":
      return { label: "Needs approval", tone: "warning" as const };
    case "interrupted":
      return { label: "Interrupted", tone: "warning" as const };
    case "failed":
      return { label: "Error", tone: "danger" as const };
  }
}

function formatTokens(n: number): string {
  return n >= 1000 ? `${(n / 1000).toFixed(1)}k` : String(n);
}

export function ConversationHeader({
  session,
  isStreaming,
  latestTurn,
  providerStatus,
  onToggleHistory,
  onNewConversation,
  onOpenSettings,
  onOpenCommandPalette,
  patchCount = 0,
  onOpenPatchHistory,
  commandCount = 0,
  onOpenCommandHistory,
  onGoHome,
}: ConversationHeaderProps) {
  const status = getSessionStatusDisplay(session, isStreaming);
  const provMeta = getConnectionMeta(providerStatus);
  const hasUsage =
    latestTurn !== null && latestTurn.input_tokens !== null && latestTurn.output_tokens !== null;
  const totalTokens = hasUsage
    ? (latestTurn!.input_tokens ?? 0) + (latestTurn!.output_tokens ?? 0)
    : null;

  return (
    <header className="arp-conv-header">
      <div className="arp-conv-header-left">
        <button
          type="button"
          className="arp-header-icon-btn"
          aria-label="Toggle session history"
          title="Session history"
          onClick={onToggleHistory}
        >
          <IconHistory />
        </button>

        <button
          type="button"
          className="arp-header-brand"
          aria-label="Return to Home"
          onClick={onGoHome}
        >
          ARPCODE
        </button>

        <span className="arp-header-slash" aria-hidden="true">
          /
        </span>

        <h1 className="arp-header-title" title={session.title}>
          {session.title}
        </h1>

        <span className="arp-header-mode-badge">{session.mode === "plan" ? "Plan" : "Build"}</span>
      </div>

      <div className="arp-conv-header-right">
        <span className={`arp-header-status arp-header-status--${status.tone}`} role="status">
          {status.label === "Working" ? (
            <Arc size={12} />
          ) : (
            <span className={`arp-status-dot arp-status-dot--${status.tone}`} aria-hidden="true" />
          )}
          <span>{status.label}</span>
        </span>

        {totalTokens !== null && (
          <span
            className="arp-header-tokens"
            title={`Latest turn usage — Input: ${latestTurn?.input_tokens ?? 0}, Output: ${latestTurn?.output_tokens ?? 0}${latestTurn?.usage_is_estimated ? " (estimate)" : " (provider reported)"}`}
          >
            {latestTurn?.usage_is_estimated ? "~" : ""}
            {formatTokens(totalTokens)} tok
          </span>
        )}

        {patchCount > 0 && onOpenPatchHistory && (
          <button
            type="button"
            className="arp-header-cmd-btn"
            aria-label={`Open patch history (${patchCount})`}
            title="Patch history"
            onClick={onOpenPatchHistory}
          >
            <span>Patches</span>
            <kbd className="arp-header-kbd">{patchCount}</kbd>
          </button>
        )}

        {commandCount > 0 && onOpenCommandHistory && (
          <button
            type="button"
            className="arp-header-cmd-btn"
            aria-label={`Open command history (${commandCount})`}
            title="Command history"
            onClick={onOpenCommandHistory}
          >
            <span>Commands</span>
            <kbd className="arp-header-kbd">{commandCount}</kbd>
          </button>
        )}

        {onOpenCommandPalette && (
          <button
            type="button"
            className="arp-header-cmd-btn"
            aria-label="Open command palette (Ctrl+K)"
            title="Command palette (Ctrl+K)"
            onClick={onOpenCommandPalette}
          >
            <IconSearch className="arp-icon arp-icon--sm" />
            <kbd className="arp-header-kbd">Ctrl K</kbd>
          </button>
        )}

        <button
          type="button"
          className="arp-header-icon-btn"
          aria-label={`Provider settings (${provMeta.shortLabel})`}
          title={`Provider settings · ${provMeta.label}`}
          onClick={onOpenSettings}
        >
          <IconSettings className="arp-icon arp-icon--sm" />
        </button>

        <button
          type="button"
          className="arp-header-icon-btn"
          aria-label="Start new conversation"
          title="New conversation"
          onClick={onNewConversation}
        >
          <IconPlus className="arp-icon arp-icon--sm" />
        </button>
      </div>
    </header>
  );
}
