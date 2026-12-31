import { invoke } from "@tauri-apps/api/core";
import { normalizeIpcError } from "./client";
import type {
  AppSettings,
  ProviderCatalogueResponse,
  ProviderConfigSummary,
  ProviderId,
  ProviderSelectionResponse,
  ProviderTestResponse,
  SettingsUpdatePatch,
} from "../types/ipc";

export async function listProviders(): Promise<ProviderSelectionResponse> {
  try {
    return await invoke<ProviderSelectionResponse>("provider_list");
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

export async function saveProviderCredential(
  providerId: ProviderId,
  apiKey: string
): Promise<ProviderConfigSummary> {
  try {
    return await invoke<ProviderConfigSummary>("provider_save_credential", {
      providerId,
      apiKey,
    });
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

export async function deleteProviderCredential(
  providerId: ProviderId
): Promise<ProviderConfigSummary> {
  try {
    return await invoke<ProviderConfigSummary>("provider_delete_credential", {
      providerId,
    });
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

export async function testProviderConnection(
  providerId: ProviderId
): Promise<ProviderTestResponse> {
  try {
    return await invoke<ProviderTestResponse>("provider_test_connection", {
      providerId,
    });
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

export async function listProviderModels(
  providerId: ProviderId,
  refresh = false
): Promise<ProviderCatalogueResponse> {
  try {
    return await invoke<ProviderCatalogueResponse>("provider_list_models", {
      providerId,
      refresh,
    });
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

export async function listProviderFreeModels(
  providerId: ProviderId,
  refresh = true
): Promise<ProviderCatalogueResponse> {
  try {
    return await invoke<ProviderCatalogueResponse>("provider_list_free_models", {
      providerId,
      refresh,
    });
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

export async function getAppSettings(): Promise<AppSettings> {
  try {
    return await invoke<AppSettings>("settings_get");
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

export async function updateAppSettings(patch: SettingsUpdatePatch): Promise<AppSettings> {
  try {
    return await invoke<AppSettings>("settings_update", {
      patch,
    });
  } catch (err) {
    throw normalizeIpcError(err);
  }
}
