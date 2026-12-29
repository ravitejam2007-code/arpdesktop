import { useEffect, useRef, type KeyboardEvent } from "react";

interface ComposerTextareaProps {
  value: string;
  onChange: (nextValue: string) => void;
  onSubmit: () => void;
  onTriggerShortcutHint?: (trigger: "/" | "@") => void;
  disabled?: boolean;
  placeholder?: string;
}

const MAX_TEXTAREA_HEIGHT_PX = 180;

export function ComposerTextarea({
  value,
  onChange,
  onSubmit,
  onTriggerShortcutHint,
  disabled = false,
  placeholder = "Ask anything, / for commands, @ for context...",
}: ComposerTextareaProps) {
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);

  useEffect(() => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = "auto";
    const nextHeight = Math.min(el.scrollHeight, MAX_TEXTAREA_HEIGHT_PX);
    el.style.height = `${nextHeight}px`;
    el.style.overflowY = el.scrollHeight > MAX_TEXTAREA_HEIGHT_PX ? "auto" : "hidden";
  }, [value]);

  const handleKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.nativeEvent.isComposing) {
      return;
    }

    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      onSubmit();
      return;
    }

    if (event.key === "/" && value.trim().length === 0) {
      onTriggerShortcutHint?.("/");
    } else if (event.key === "@") {
      onTriggerShortcutHint?.("@");
    }
  };

  return (
    <textarea
      ref={textareaRef}
      className="arp-composer-textarea"
      aria-label="Prompt input"
      rows={2}
      value={value}
      disabled={disabled}
      placeholder={placeholder}
      onChange={(e) => onChange(e.target.value)}
      onKeyDown={handleKeyDown}
    />
  );
}
