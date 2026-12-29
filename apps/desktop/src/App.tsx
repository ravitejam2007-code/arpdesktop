import { useCallback, useEffect, useState } from "react";
import { Button, Card, ErrorBoundary, Pill, StatusIndicator } from "./components/ui";
import {
  getFoundationHealth,
  normalizeIpcError,
  subscribeFoundationEvents,
  triggerRoundtripEvent,
} from "./ipc";
import type {
  ErrorEnvelope,
  EventEnvelope,
  FoundationHealthReport,
  FoundationRoundtripPayload,
} from "./types/ipc";

function FoundationShell() {
  const [health, setHealth] = useState<FoundationHealthReport | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<ErrorEnvelope | null>(null);
  const [lastEvent, setLastEvent] = useState<EventEnvelope<
    "foundation.roundtrip",
    FoundationRoundtripPayload
  > | null>(null);
  const [eventCount, setEventCount] = useState(0);

  const loadHealth = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const report = await getFoundationHealth();
      setHealth(report);
    } catch (err) {
      setError(normalizeIpcError(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    void (async () => {
      try {
        const stop = await subscribeFoundationEvents((envelope) => {
          if (!active) return;
          setLastEvent(envelope);
          setEventCount((n) => n + 1);
        });
        if (active) {
          unlisten = stop;
        } else {
          stop();
        }
      } catch (err) {
        if (active) {
          setError(normalizeIpcError(err));
        }
      }
    })();

    void loadHealth();

    return () => {
      active = false;
      unlisten?.();
    };
  }, [loadHealth]);

  const handleRoundtrip = async () => {
    setBusy(true);
    setError(null);
    try {
      const envelope = await triggerRoundtripEvent("foundation-smoke");
      setLastEvent((prev) => prev ?? envelope);
    } catch (err) {
      setError(normalizeIpcError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleValidationCheck = async () => {
    setBusy(true);
    setError(null);
    try {
      await triggerRoundtripEvent("   ");
    } catch (err) {
      setError(normalizeIpcError(err));
    } finally {
      setBusy(false);
    }
  };

  const statusState: "ready" | "working" | "error" = error
    ? "error"
    : loading || busy
      ? "working"
      : "ready";

  const statusLabel = error
    ? `Error (${error.code})`
    : loading
      ? "Checking backend..."
      : busy
        ? "Running IPC check..."
        : "Foundation Ready";

  return (
    <div className="arp-shell">
      <header className="arp-header">
        <Pill muted>Stage 3 Foundation · Slice 1</Pill>
        <StatusIndicator state={statusState} label={statusLabel} />
      </header>

      <main className="arp-main">
        <h1 className="arp-wordmark">ARPCODE</h1>

        <Card>
          <div className="arp-card-header">
            <h2 className="arp-card-title">Desktop Foundation Verification</h2>
            <Pill>{health ? `v${health.app_version} · ${health.target_os}` : "Connecting..."}</Pill>
          </div>

          {health ? (
            <div className="arp-grid">
              <div className="arp-kv">
                <div className="arp-kv-label">SQLite Schema</div>
                <div className="arp-kv-value">
                  v{health.sqlite.migration_version} · {health.sqlite.table_count} tables ·{" "}
                  {health.sqlite.index_count} indexes · {health.sqlite.journal_mode.toUpperCase()} ·
                  FK {health.sqlite.foreign_keys_enabled ? "ON" : "OFF"}
                </div>
              </div>
              <div className="arp-kv">
                <div className="arp-kv-label">AI Provider Baseline</div>
                <div className="arp-kv-value">
                  {health.fake_provider_ready ? "FakeProvider Ready" : "Unavailable"} —{" "}
                  {health.fake_provider_message}
                </div>
              </div>
              <div className="arp-kv">
                <div className="arp-kv-label">IPC Contracts</div>
                <div className="arp-kv-value">
                  {health.implemented_commands.length} foundation commands active ·{" "}
                  {health.planned_command_count} commands / {health.planned_event_count} events
                  defined
                </div>
              </div>
              <div className="arp-kv">
                <div className="arp-kv-label">Security &amp; Secrets</div>
                <div className="arp-kv-value">
                  CSP + Least-Privilege Capabilities · {health.security.credential_architecture}
                </div>
              </div>
            </div>
          ) : (
            <p className="arp-kv-value">
              {loading
                ? "Initializing Rust backend health check..."
                : "Health check unavailable outside Tauri runtime."}
            </p>
          )}

          <div className="arp-actions">
            <Button onClick={() => void handleRoundtrip()} disabled={busy || loading}>
              Verify IPC &amp; Event Round-Trip
            </Button>
            <Button
              variant="secondary"
              onClick={() => void loadHealth()}
              disabled={busy || loading}
            >
              Refresh Health
            </Button>
            <Button
              variant="secondary"
              onClick={() => void handleValidationCheck()}
              disabled={busy || loading}
            >
              Test Error Envelope
            </Button>
          </div>

          {lastEvent && (
            <div className="arp-event-box" data-testid="roundtrip-event-box">
              <div>
                Event #{lastEvent.sequence} · {lastEvent.kind} (received {eventCount})
              </div>
              <div>id: {lastEvent.event_id}</div>
              <div>{lastEvent.payload.message}</div>
            </div>
          )}

          {error && (
            <div className="arp-error-banner" role="alert">
              <strong>{error.code}:</strong> {error.message} (correlation:{" "}
              <code>{error.correlation_id}</code>)
            </div>
          )}
        </Card>
      </main>

      <footer className="arp-footnote">
        Home, Conversation, and Command Palette surfaces are implemented in subsequent vertical
        slices (Slices 2–8).
      </footer>
    </div>
  );
}

export function App() {
  return (
    <ErrorBoundary>
      <FoundationShell />
    </ErrorBoundary>
  );
}

export default App;
