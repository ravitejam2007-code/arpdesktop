import { useCallback, useEffect, useState } from "react";
import { Button, Card, Pill, StatusIndicator } from "../../components/ui";
import {
  getFoundationHealth,
  normalizeIpcError,
  subscribeFoundationEvents,
  triggerRoundtripEvent,
} from "../../ipc";
import type {
  ErrorEnvelope,
  EventEnvelope,
  FoundationHealthReport,
  FoundationRoundtripPayload,
} from "../../types/ipc";

interface FoundationDiagnosticsModalProps {
  open: boolean;
  onClose: () => void;
}

export function FoundationDiagnosticsModal({ open, onClose }: FoundationDiagnosticsModalProps) {
  const [health, setHealth] = useState<FoundationHealthReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ErrorEnvelope | null>(null);
  const [lastEvent, setLastEvent] = useState<EventEnvelope<
    "foundation.roundtrip",
    FoundationRoundtripPayload
  > | null>(null);

  const loadHealth = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setHealth(await getFoundationHealth());
    } catch (err) {
      setError(normalizeIpcError(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (!open) return;
    let active = true;
    let unlisten: (() => void) | undefined;

    void (async () => {
      try {
        const stop = await subscribeFoundationEvents((env) => {
          if (active) setLastEvent(env);
        });
        if (active) unlisten = stop;
        else stop();
      } catch (err) {
        if (active) setError(normalizeIpcError(err));
      }
    })();

    void loadHealth();

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    document.addEventListener("keydown", onKeyDown);

    return () => {
      active = false;
      unlisten?.();
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open, loadHealth, onClose]);

  if (!open) {
    return null;
  }

  return (
    <div
      className="arp-modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Backend foundation diagnostics"
    >
      <Card>
        <div className="arp-card-header">
          <h2 className="arp-card-title">Foundation Diagnostics</h2>
          <div className="arp-actions">
            <StatusIndicator
              state={error ? "error" : loading ? "working" : "ready"}
              label={error ? error.code : loading ? "Checking..." : "Ready"}
            />
            <Button variant="secondary" onClick={onClose}>
              Close
            </Button>
          </div>
        </div>

        {health && (
          <div className="arp-grid">
            <div className="arp-kv">
              <div className="arp-kv-label">SQLite</div>
              <div className="arp-kv-value">
                v{health.sqlite.migration_version} · {health.sqlite.table_count} tables ·{" "}
                {health.sqlite.index_count} indexes · {health.sqlite.journal_mode.toUpperCase()}
              </div>
            </div>
            <div className="arp-kv">
              <div className="arp-kv-label">FakeProvider</div>
              <div className="arp-kv-value">{health.fake_provider_message}</div>
            </div>
          </div>
        )}

        <div className="arp-actions">
          <Button
            onClick={() => {
              void triggerRoundtripEvent("diagnostics-smoke").catch((err) =>
                setError(normalizeIpcError(err))
              );
            }}
          >
            Trigger Round-Trip Event
          </Button>
          <Pill muted>Ctrl+Shift+D</Pill>
        </div>

        {lastEvent && (
          <div className="arp-event-box">
            Event #{lastEvent.sequence} · {lastEvent.kind} · {lastEvent.payload.message}
          </div>
        )}
        {error && (
          <div className="arp-error-banner" role="alert">
            {error.code}: {error.message}
          </div>
        )}
      </Card>
    </div>
  );
}
