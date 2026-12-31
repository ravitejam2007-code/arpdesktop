import { useCallback, useEffect, useRef, useState } from "react";
import {
  deleteProviderCredential,
  listProviderFreeModels,
  listProviderModels,
  listProviders,
  normalizeIpcError,
  saveProviderCredential,
  testProviderConnection,
  updateAppSettings,
} from "../ipc";
import type {
  ErrorEnvelope,
  ModelInfo,
  ProviderCatalogueResponse,
  ProviderConfigSummary,
  ProviderId,
} from "../types/ipc";

export interface ProviderState {
  providers: ProviderConfigSummary[];
  selectedProvider: ProviderId;
  selectedModelId: string;
  selectedModelsByProvider: Record<string, string>;
  models: ModelInfo[];
  catalogueMeta: Omit<ProviderCatalogueResponse, "models"> | null;
  credentialStoreBackend: string;
  loadingProviders: boolean;
  loadingModels: boolean;
  refreshingModels: boolean;
  savingProvider: ProviderId | null;
  testingProvider: ProviderId | null;
  deletingProvider: ProviderId | null;
  error: ErrorEnvelope | null;
}

export interface ProviderActions {
  selectProvider: (providerId: ProviderId) => Promise<void>;
  selectModel: (modelId: string) => Promise<void>;
  refreshModels: (providerId?: ProviderId) => Promise<void>;
  fetchFreeModels: (providerId?: ProviderId) => Promise<ModelInfo[]>;
  saveCredential: (providerId: ProviderId, apiKey: string) => Promise<boolean>;
  deleteCredential: (providerId: ProviderId) => Promise<boolean>;
  testConnection: (providerId: ProviderId) => Promise<void>;
  clearError: () => void;
}

/**
 * Coordinates BYOK provider configs, hybrid SQLite/live model catalogues, and persisted selections
 * with monotonic request IDs to reject stale async updates across rapid provider switches.
 */
export function useProviderState(): ProviderState & ProviderActions {
  const [providers, setProviders] = useState<ProviderConfigSummary[]>([]);
  const [selectedProvider, setSelectedProvider] = useState<ProviderId>("anthropic");
  const [selectedModelId, setSelectedModelId] = useState<string>("");
  const [selectedModelsByProvider, setSelectedModelsByProvider] = useState<Record<string, string>>(
    {}
  );
  const [models, setModels] = useState<ModelInfo[]>([]);
  const [catalogueMeta, setCatalogueMeta] = useState<Omit<
    ProviderCatalogueResponse,
    "models"
  > | null>(null);
  const [credentialStoreBackend, setCredentialStoreBackend] = useState<string>(
    "Windows Credential Manager"
  );

  const [loadingProviders, setLoadingProviders] = useState<boolean>(true);
  const [loadingModels, setLoadingModels] = useState<boolean>(false);
  const [refreshingModels, setRefreshingModels] = useState<boolean>(false);
  const [savingProvider, setSavingProvider] = useState<ProviderId | null>(null);
  const [testingProvider, setTestingProvider] = useState<ProviderId | null>(null);
  const [deletingProvider, setDeletingProvider] = useState<ProviderId | null>(null);
  const [error, setError] = useState<ErrorEnvelope | null>(null);

  const providerReqSeq = useRef(0);
  const modelsReqSeq = useRef(0);
  const selectedProviderRef = useRef<ProviderId>("anthropic");
  const selectedModelsMapRef = useRef<Record<string, string>>({});

  useEffect(() => {
    selectedProviderRef.current = selectedProvider;
  }, [selectedProvider]);

  useEffect(() => {
    selectedModelsMapRef.current = selectedModelsByProvider;
  }, [selectedModelsByProvider]);

  const loadModelsForProvider = useCallback(
    async (providerId: ProviderId, refresh: boolean, currentModelsMap?: Record<string, string>) => {
      const reqId = ++modelsReqSeq.current;
      if (refresh) {
        setRefreshingModels(true);
      } else {
        setLoadingModels(true);
      }

      try {
        const res = await listProviderModels(providerId, refresh);
        if (reqId !== modelsReqSeq.current || selectedProviderRef.current !== providerId) {
          return;
        }
        setModels(res.models);
        setCatalogueMeta({
          provider_id: res.provider_id,
          cache_source: res.cache_source,
          last_fetched_at: res.last_fetched_at,
          discovery_note: res.discovery_note,
        });

        const mapToUse = currentModelsMap ?? selectedModelsMapRef.current;
        const preferred = mapToUse[providerId];
        const firstAvailable =
          res.models.find((m) => m.is_available && !m.is_deprecated)?.model_id ??
          res.models[0]?.model_id ??
          "";
        const resolvedModel =
          preferred && res.models.some((m) => m.model_id === preferred)
            ? preferred
            : firstAvailable;

        setSelectedModelId(resolvedModel);
        if (resolvedModel && resolvedModel !== preferred) {
          void updateAppSettings({
            selected_provider: providerId,
            selected_model_id: resolvedModel,
          }).catch(() => undefined);
        }
      } catch (err) {
        if (reqId !== modelsReqSeq.current || selectedProviderRef.current !== providerId) {
          return;
        }
        setError(normalizeIpcError(err));
      } finally {
        if (reqId === modelsReqSeq.current) {
          setLoadingModels(false);
          setRefreshingModels(false);
        }
      }
    },
    []
  );

  // Initial offline hydration (zero automatic external API calls on launch)
  useEffect(() => {
    const reqId = ++providerReqSeq.current;
    let mounted = true;

    void (async () => {
      try {
        const res = await listProviders();
        if (!mounted || reqId !== providerReqSeq.current) return;

        setProviders(res.providers);
        setCredentialStoreBackend(res.credential_store_backend);
        setSelectedProvider(res.settings.selected_provider);
        selectedProviderRef.current = res.settings.selected_provider;
        setSelectedModelId(res.settings.selected_model_id);
        setSelectedModelsByProvider(res.settings.selected_models_by_provider);
        selectedModelsMapRef.current = res.settings.selected_models_by_provider;
        setError(null);

        await loadModelsForProvider(
          res.settings.selected_provider,
          false,
          res.settings.selected_models_by_provider
        );
      } catch (err) {
        if (!mounted || reqId !== providerReqSeq.current) return;
        setError(normalizeIpcError(err));
      } finally {
        if (mounted && reqId === providerReqSeq.current) {
          setLoadingProviders(false);
        }
      }
    })();

    return () => {
      mounted = false;
    };
  }, [loadModelsForProvider]);

  const upsertProviderRow = useCallback((updated: ProviderConfigSummary) => {
    setProviders((prev) =>
      prev.map((item) => (item.provider_id === updated.provider_id ? updated : item))
    );
  }, []);

  const selectProvider = useCallback(
    async (providerId: ProviderId) => {
      const switchId = ++providerReqSeq.current;
      selectedProviderRef.current = providerId;
      setSelectedProvider(providerId);
      setError(null);

      try {
        const updatedSettings = await updateAppSettings({ selected_provider: providerId });
        if (switchId !== providerReqSeq.current) return;

        setSelectedModelsByProvider(updatedSettings.selected_models_by_provider);
        selectedModelsMapRef.current = updatedSettings.selected_models_by_provider;
        setSelectedModelId(updatedSettings.selected_model_id);

        await loadModelsForProvider(providerId, false, updatedSettings.selected_models_by_provider);
      } catch (err) {
        if (switchId !== providerReqSeq.current) return;
        setError(normalizeIpcError(err));
      }
    },
    [loadModelsForProvider]
  );

  const selectModel = useCallback(async (modelId: string) => {
    const targetProvider = selectedProviderRef.current;
    setSelectedModelId(modelId);
    setSelectedModelsByProvider((prev) => ({ ...prev, [targetProvider]: modelId }));
    setError(null);
    try {
      const updated = await updateAppSettings({
        selected_provider: targetProvider,
        selected_model_id: modelId,
      });
      setSelectedModelsByProvider(updated.selected_models_by_provider);
      setSelectedModelId(updated.selected_model_id);
    } catch (err) {
      setError(normalizeIpcError(err));
    }
  }, []);

  const refreshModels = useCallback(
    async (providerOverride?: ProviderId) => {
      const target = providerOverride ?? selectedProviderRef.current;
      setError(null);
      if (target === selectedProviderRef.current) {
        await loadModelsForProvider(target, true);
        return;
      }

      setRefreshingModels(true);
      try {
        await listProviderModels(target, true);
      } catch (err) {
        setError(normalizeIpcError(err));
      } finally {
        setRefreshingModels(false);
      }
    },
    [loadModelsForProvider]
  );

  const fetchFreeModels = useCallback(
    async (providerOverride?: ProviderId): Promise<ModelInfo[]> => {
      const target = providerOverride ?? selectedProviderRef.current;
      setError(null);
      setRefreshingModels(true);
      try {
        const res = await listProviderFreeModels(target, true);
        if (target === selectedProviderRef.current && res.models.length > 0) {
          setModels((prev) => {
            const byId = new Map(prev.map((m) => [m.model_id, m]));
            for (const fm of res.models) byId.set(fm.model_id, fm);
            return Array.from(byId.values());
          });
        }
        return res.models;
      } catch (err) {
        setError(normalizeIpcError(err));
        return [];
      } finally {
        setRefreshingModels(false);
      }
    },
    []
  );

  const saveCredential = useCallback(
    async (providerId: ProviderId, apiKey: string): Promise<boolean> => {
      setSavingProvider(providerId);
      setError(null);
      try {
        const updated = await saveProviderCredential(providerId, apiKey);
        upsertProviderRow(updated);
        return true;
      } catch (err) {
        setError(normalizeIpcError(err));
        return false;
      } finally {
        setSavingProvider(null);
      }
    },
    [upsertProviderRow]
  );

  const deleteCredential = useCallback(
    async (providerId: ProviderId): Promise<boolean> => {
      setDeletingProvider(providerId);
      setError(null);
      try {
        const updated = await deleteProviderCredential(providerId);
        upsertProviderRow(updated);
        return true;
      } catch (err) {
        setError(normalizeIpcError(err));
        return false;
      } finally {
        setDeletingProvider(null);
      }
    },
    [upsertProviderRow]
  );

  const testConnection = useCallback(
    async (providerId: ProviderId): Promise<void> => {
      setTestingProvider(providerId);
      setError(null);
      // Mark validating state visually while awaiting backend response
      setProviders((prev) =>
        prev.map((p) =>
          p.provider_id === providerId
            ? {
                ...p,
                validation_status: "validating",
                validation_message: "Testing credential over HTTPS...",
              }
            : p
        )
      );
      try {
        const res = await testProviderConnection(providerId);
        upsertProviderRow(res.provider);
      } catch (err) {
        setError(normalizeIpcError(err));
      } finally {
        setTestingProvider(null);
      }
    },
    [upsertProviderRow]
  );

  const clearError = useCallback(() => {
    setError(null);
  }, []);

  return {
    providers,
    selectedProvider,
    selectedModelId,
    selectedModelsByProvider,
    models,
    catalogueMeta,
    credentialStoreBackend,
    loadingProviders,
    loadingModels,
    refreshingModels,
    savingProvider,
    testingProvider,
    deletingProvider,
    error,
    selectProvider,
    selectModel,
    refreshModels,
    fetchFreeModels,
    saveCredential,
    deleteCredential,
    testConnection,
    clearError,
  };
}
