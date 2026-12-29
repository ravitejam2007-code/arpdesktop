export type SlashCommandId = "plan" | "build" | "model" | "diff" | "compact";

export interface CommandAvailabilityContext {
  hasProject: boolean;
  hasSession: boolean;
  messageCount: number;
  isStreaming: boolean;
  compacting: boolean;
}

export interface CommandAvailability {
  enabled: boolean;
  disabledReason?: string;
}

export interface CommandDefinition {
  id: SlashCommandId;
  slash: `/${SlashCommandId}`;
  label: string;
  description: string;
  keywords: string[];
  shortcutHint: string;
  checkAvailability: (ctx: CommandAvailabilityContext) => CommandAvailability;
}

export interface RankedCommand {
  command: CommandDefinition;
  availability: CommandAvailability;
  score: number;
}

export const COMMAND_REGISTRY: readonly CommandDefinition[] = [
  {
    id: "plan",
    slash: "/plan",
    label: "Plan mode",
    description: "Switch to read-only Plan mode and outline steps before editing",
    keywords: ["plan", "readonly", "read-only", "mode", "steps"],
    shortcutHint: "Tab",
    checkAvailability: (ctx) =>
      ctx.isStreaming
        ? { enabled: false, disabledReason: "Stop active generation before switching mode." }
        : { enabled: true },
  },
  {
    id: "build",
    slash: "/build",
    label: "Build mode",
    description: "Switch to Build mode (workspace tools remain approval-controlled)",
    keywords: ["build", "mode", "edit", "code"],
    shortcutHint: "Ctrl+B",
    checkAvailability: (ctx) =>
      ctx.isStreaming
        ? { enabled: false, disabledReason: "Stop active generation before switching mode." }
        : { enabled: true },
  },
  {
    id: "model",
    slash: "/model",
    label: "Switch model",
    description: "Choose AI provider or model without losing your draft or session",
    keywords: ["model", "provider", "anthropic", "openai", "openrouter", "gemini", "fake"],
    shortcutHint: "Ctrl+M",
    checkAvailability: () => ({ enabled: true }),
  },
  {
    id: "diff",
    slash: "/diff",
    label: "Inspect Git diff",
    description: "Inspect staged and unstaged Git changes in the active workspace",
    keywords: ["diff", "git", "changes", "status", "review"],
    shortcutHint: "Ctrl+D",
    checkAvailability: (ctx) =>
      !ctx.hasProject
        ? { enabled: false, disabledReason: "Open a local project folder first." }
        : { enabled: true },
  },
  {
    id: "compact",
    slash: "/compact",
    label: "Compact conversation",
    description: "Summarize older conversation context while preserving original messages",
    keywords: ["compact", "summarize", "summary", "tokens", "budget"],
    shortcutHint: "Ctrl+L",
    checkAvailability: (ctx) => {
      if (!ctx.hasSession) {
        return { enabled: false, disabledReason: "Start or open a conversation first." };
      }
      if (ctx.messageCount === 0) {
        return { enabled: false, disabledReason: "Conversation has no messages to compact." };
      }
      if (ctx.isStreaming || ctx.compacting) {
        return { enabled: false, disabledReason: "Wait for active generation to finish." };
      }
      return { enabled: true };
    },
  },
];

export function filterAndRankCommands(
  query: string,
  ctx: CommandAvailabilityContext
): RankedCommand[] {
  const raw = query.trim().toLowerCase().replace(/^\//, "");

  const ranked: RankedCommand[] = [];
  for (let i = 0; i < COMMAND_REGISTRY.length; i++) {
    const command = COMMAND_REGISTRY[i]!;
    const availability = command.checkAvailability(ctx);
    let score = 0;

    if (!raw) {
      score = 100 - i;
    } else if (command.id === raw) {
      score = 1000;
    } else if (command.id.startsWith(raw)) {
      score = 800;
    } else if (command.label.toLowerCase().includes(raw)) {
      score = 600;
    } else if (command.keywords.some((kw) => kw.startsWith(raw))) {
      score = 500;
    } else if (
      command.description.toLowerCase().includes(raw) ||
      command.keywords.some((kw) => kw.includes(raw))
    ) {
      score = 300;
    } else {
      continue;
    }

    ranked.push({ command, availability, score });
  }

  return ranked.sort((a, b) => b.score - a.score);
}

/**
 * Extracts a slash-command query ONLY when `/` is typed at an explicit command position
 * (at the very start of the composer draft with no whitespace, never for paths or URLs).
 */
export function extractSlashCommandQuery(draft: string): string | null {
  if (!draft.startsWith("/")) return null;
  if (draft.includes("\n") || draft.includes(" ")) return null;
  // Reject path-like multi-slash inputs (e.g. /Users/foo or //comment)
  if (draft.slice(1).includes("/")) return null;
  return draft.slice(1);
}
