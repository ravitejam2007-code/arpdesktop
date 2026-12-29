import { useState } from "react";
import { IconClose, IconEdit, IconPlus, IconTrash } from "../../components/ui/Icons";
import type { SessionSummary } from "../../types/ipc";

interface SessionHistoryProps {
  open: boolean;
  sessions: SessionSummary[];
  activeSessionId: string | null;
  loading: boolean;
  onClose: () => void;
  onSelectSession: (sessionId: string) => void;
  onNewConversation: () => void;
  onRenameSession: (sessionId: string, title: string) => Promise<boolean>;
  onDeleteSession: (sessionId: string) => Promise<boolean>;
}

function formatUpdatedAt(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";
  return date.toLocaleString([], {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function SessionHistory({
  open,
  sessions,
  activeSessionId,
  loading,
  onClose,
  onSelectSession,
  onNewConversation,
  onRenameSession,
  onDeleteSession,
}: SessionHistoryProps) {
  const [editingId, setEditingId] = useState<string | null>(null);
  const [draftTitle, setDraftTitle] = useState("");
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);

  if (!open) return null;

  const commitRename = async (sessionId: string) => {
    const trimmed = draftTitle.trim();
    if (!trimmed) {
      setEditingId(null);
      return;
    }
    const ok = await onRenameSession(sessionId, trimmed);
    if (ok) {
      setEditingId(null);
      setDraftTitle("");
    }
  };

  return (
    <div
      className="arp-drawer-backdrop"
      role="presentation"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <aside className="arp-history-drawer" role="dialog" aria-label="Session history">
        <div className="arp-history-header">
          <h2 className="arp-history-title">Sessions</h2>
          <div className="arp-history-header-actions">
            <button
              type="button"
              className="arp-mini-btn"
              onClick={() => {
                onNewConversation();
                onClose();
              }}
            >
              <IconPlus className="arp-icon arp-icon--sm" />
              <span>New</span>
            </button>
            <button
              type="button"
              className="arp-icon-close-btn"
              aria-label="Close session history"
              onClick={onClose}
            >
              <IconClose />
            </button>
          </div>
        </div>

        <div className="arp-history-list">
          {loading ? (
            <div className="arp-empty-state">Loading conversations…</div>
          ) : sessions.length === 0 ? (
            <div className="arp-empty-state">
              No saved conversations yet. Start a prompt from Home to create one.
            </div>
          ) : (
            sessions.map((item) => {
              const isActive = item.id === activeSessionId;
              const isEditing = editingId === item.id;
              const isConfirmingDelete = confirmDeleteId === item.id;

              return (
                <div key={item.id} className={`arp-history-item ${isActive ? "is-active" : ""}`}>
                  {isEditing ? (
                    <form
                      className="arp-history-rename-form"
                      onSubmit={(e) => {
                        e.preventDefault();
                        void commitRename(item.id);
                      }}
                    >
                      <input
                        type="text"
                        className="arp-search-input"
                        aria-label="Rename session title"
                        value={draftTitle}
                        autoFocus
                        maxLength={80}
                        onChange={(e) => setDraftTitle(e.target.value)}
                        onKeyDown={(e) => {
                          if (e.key === "Escape") {
                            setEditingId(null);
                          }
                        }}
                      />
                      <button type="submit" className="arp-mini-btn">
                        Save
                      </button>
                    </form>
                  ) : (
                    <>
                      <button
                        type="button"
                        className="arp-history-item-main"
                        aria-current={isActive ? "page" : undefined}
                        onClick={() => {
                          onSelectSession(item.id);
                          onClose();
                        }}
                      >
                        <div className="arp-history-item-title">{item.title}</div>
                        <div className="arp-history-item-meta">
                          <span>{item.project_name}</span>
                          <span>·</span>
                          <span>{item.message_count} msg</span>
                          <span>·</span>
                          <span>{formatUpdatedAt(item.updated_at)}</span>
                        </div>
                        {item.status === "interrupted" && (
                          <span className="arp-turn-pill arp-turn-pill--warn">Interrupted</span>
                        )}
                      </button>

                      <div className="arp-history-item-actions">
                        {isConfirmingDelete ? (
                          <>
                            <button
                              type="button"
                              className="arp-mini-btn arp-mini-btn--danger"
                              aria-label={`Confirm delete ${item.title}`}
                              onClick={() => {
                                setConfirmDeleteId(null);
                                void onDeleteSession(item.id);
                              }}
                            >
                              Confirm delete
                            </button>
                            <button
                              type="button"
                              className="arp-mini-btn"
                              onClick={() => setConfirmDeleteId(null)}
                            >
                              Cancel
                            </button>
                          </>
                        ) : (
                          <>
                            <button
                              type="button"
                              className="arp-row-icon-btn"
                              aria-label={`Rename ${item.title}`}
                              title="Rename session"
                              onClick={() => {
                                setEditingId(item.id);
                                setDraftTitle(item.title);
                                setConfirmDeleteId(null);
                              }}
                            >
                              <IconEdit />
                            </button>
                            <button
                              type="button"
                              className="arp-row-icon-btn arp-row-icon-btn--danger"
                              aria-label={`Delete ${item.title}`}
                              title="Delete session (removes SQLite records only)"
                              onClick={() => setConfirmDeleteId(item.id)}
                            >
                              <IconTrash />
                            </button>
                          </>
                        )}
                      </div>
                    </>
                  )}
                </div>
              );
            })
          )}
        </div>
      </aside>
    </div>
  );
}
