import type { ProviderId } from "../../types/ipc";

export interface ProvisionalProviderOption {
  id: ProviderId;
  label: string;
  provisionalNote: string;
}

export interface ProvisionalModelOption {
  id: string;
  label: string;
}

/**
 * Provisional provider & preview model list for Slice 2 UI controls.
 * Slice 3 replaces these preview options with real BYOK OS-credential status and hybrid catalogue metadata.
 */
export const PROVISIONAL_PROVIDERS: ProvisionalProviderOption[] = [
  {
    id: "anthropic",
    label: "Anthropic",
    provisionalNote: "Key setup arrives in Slice 3",
  },
  {
    id: "openrouter",
    label: "OpenRouter",
    provisionalNote: "Key setup arrives in Slice 3",
  },
  {
    id: "openai",
    label: "OpenAI",
    provisionalNote: "Key setup arrives in Slice 3",
  },
  {
    id: "google",
    label: "Google",
    provisionalNote: "Key setup arrives in Slice 3",
  },
  {
    id: "fake",
    label: "Fake (Test)",
    provisionalNote: "Offline test adapter (Slice 3/4)",
  },
];

export const PROVISIONAL_MODELS_BY_PROVIDER: Record<ProviderId, ProvisionalModelOption[]> = {
  anthropic: [
    { id: "claude-3.7-sonnet", label: "claude-3.7-sonnet (Preview)" },
    { id: "claude-sonnet-4", label: "claude-sonnet-4 (Preview)" },
  ],
  openrouter: [{ id: "openrouter/auto", label: "openrouter/auto (Preview)" }],
  openai: [{ id: "gpt-4.1", label: "gpt-4.1 (Preview)" }],
  google: [{ id: "gemini-2.5-pro", label: "gemini-2.5-pro (Preview)" }],
  fake: [{ id: "fake-deterministic-v1", label: "fake-deterministic-v1 (Test)" }],
};

export function getDefaultModelForProvider(provider: ProviderId): string {
  return PROVISIONAL_MODELS_BY_PROVIDER[provider]?.[0]?.id ?? "";
}
