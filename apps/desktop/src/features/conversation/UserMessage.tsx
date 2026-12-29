import type { MessageRecord } from "../../types/ipc";
import { CopyButton } from "./CopyButton";

interface UserMessageProps {
  message: MessageRecord;
}

function formatClock(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";
  return date.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false,
  });
}

export function UserMessage({ message }: UserMessageProps) {
  const text = message.parts.map((p) => p.text).join("");
  const clock = formatClock(message.occurred_at);

  return (
    <article className="arp-msg arp-msg--user" aria-label="User message">
      <div className="arp-msg-meta">
        <div className="arp-msg-meta-left">
          <span className="arp-msg-author">YOU</span>
          {clock && <span className="arp-msg-time">{clock}</span>}
        </div>
        <CopyButton text={text} label="Copy" copiedLabel="Copied" className="arp-msg-copy" />
      </div>
      <div className="arp-user-bubble">
        <p className="arp-user-text">{text}</p>
      </div>
    </article>
  );
}
