import type { ModelInfo, ProviderConnectionState } from "../../types/ipc";

export type StatusTone = "clean" | "warning" | "danger" | "muted";

export interface ConnectionStateMeta {
  label: string;
  shortLabel: string;
  tone: StatusTone;
  description: string;
}

export const CONNECTION_STATE_META: Record<ProviderConnectionState, ConnectionStateMeta> = {
  not_configured: {
    label: "Not configured",
    shortLabel: "No key",
    tone: "muted",
    description: "No API key stored in Windows Credential Manager.",
  },
  credential_saved: {
    label: "Credential saved",
    shortLabel: "Saved",
    tone: "warning",
    description: "Key saved securely; validation has not completed yet.",
  },
  not_yet_validated: {
    label: "Not yet validated",
    shortLabel: "Unverified",
    tone: "warning",
    description: "Key stored in OS vault; run Test connection to verify with provider.",
  },
  validating: {
    label: "Validating...",
    shortLabel: "Checking...",
    tone: "warning",
    description: "Verifying API key over HTTPS.",
  },
  validated: {
    label: "Validated",
    shortLabel: "Validated",
    tone: "clean",
    description: "Provider API key verified by an authenticated HTTPS check.",
  },
  authentication_failed: {
    label: "Authentication failed",
    shortLabel: "Auth failed",
    tone: "danger",
    description: "Provider rejected the stored API key.",
  },
  rate_limited: {
    label: "Rate limited",
    shortLabel: "Rate limit",
    tone: "warning",
    description: "Provider reported HTTP 429 rate limiting.",
  },
  insufficient_credits: {
    label: "Insufficient credits",
    shortLabel: "No credits",
    tone: "danger",
    description: "Provider reported insufficient credit balance or quota.",
  },
  network_unavailable: {
    label: "Network unavailable",
    shortLabel: "Offline",
    tone: "warning",
    description: "Could not reach provider HTTPS endpoint.",
  },
  provider_unavailable: {
    label: "Provider unavailable",
    shortLabel: "Unavailable",
    tone: "danger",
    description: "Provider service returned an error or temporary outage.",
  },
  unknown_error: {
    label: "Unknown error",
    shortLabel: "Error",
    tone: "danger",
    description: "Unexpected error during provider verification.",
  },
};

export function getConnectionMeta(state: ProviderConnectionState): ConnectionStateMeta {
  return CONNECTION_STATE_META[state] ?? CONNECTION_STATE_META.unknown_error;
}

export function isFreeModel(model: ModelInfo): boolean {
  const idLower = model.model_id.toLowerCase();
  const nameLower = model.display_name.toLowerCase();
  if (idLower.endsWith(":free") || nameLower.includes("(free)")) {
    return true;
  }
  if (
    model.provider_id === "google" &&
    (idLower.startsWith("gemini-2.5-flash") ||
      idLower.startsWith("gemini-2.0-flash") ||
      idLower.startsWith("gemma-"))
  ) {
    return true;
  }
  return false;
}

export function formatContextWindow(tokens: number | null): string | null {
  if (tokens === null || tokens <= 0) return null;
  if (tokens >= 1_000_000) {
    const m = tokens / 1_000_000;
    return Number.isInteger(m) ? `${m}M ctx` : `${m.toFixed(1)}M ctx`;
  }
  if (tokens >= 1_000) {
    return `${Math.round(tokens / 1_000)}K ctx`;
  }
  return `${tokens} ctx`;
}
