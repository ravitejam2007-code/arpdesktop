import { useCallback, useEffect, useRef, useState } from "react";
import { contextResolve, contextSearch, normalizeIpcError } from "../ipc";
import type {
  AgentMode,
  ContextAttachmentInput,
  ContextPreviewResponse,
  ContextSearchItem,
  ErrorEnvelope,
  ProviderId,
} from "../types/ipc";

export interface SelectedContextChip {
  id: string;
  projectId: string;
  relativePath: string;
  displayName: string;
  kind: "file" | "folder";
  expectedHash?: string;
  warning?: string;
  excludedReason?: string;
}

export function useContextState(params: {
  activeProjectId: string | null;
  mode: AgentMode;
  providerId: ProviderId;
  modelId: string;
  sessionId: string | null;
  promptText: string;
}) {
  const { activeProjectId, mode, providerId, modelId, sessionId, promptText } = params;

  const [pickerOpen, setPickerOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<ContextSearchItem[]>([]);
  const [truncatedResults, setTruncatedResults] = useState(false);
  const [searching, setSearching] = useState(false);
  const [searchError, setSearchError] = useState<ErrorEnvelope | null>(null);

  const [attachments, setAttachments] = useState<SelectedContextChip[]>([]);
  const [preview, setPreview] = useState<ContextPreviewResponse | null>(null);
  const [previewOpen, setPreviewOpen] = useState(false);
  const [resolving, setResolving] = useState(false);
  const [resolveError, setResolveError] = useState<ErrorEnvelope | null>(null);

  const searchSeqRef = useRef(0);
  const resolveSeqRef = useRef(0);
  const attachmentsRef = useRef<SelectedContextChip[]>([]);
  attachmentsRef.current = attachments;

  // Invalidate attachments & preview when switching or closing workspaces so context never leaks across projects.
  useEffect(() => {
    setAttachments([]);
    setPreview(null);
    setPreviewOpen(false);
    setPickerOpen(false);
    setQuery("");
    setResults([]);
    setSearchError(null);
    setResolveError(null);
  }, [activeProjectId]);

  const runSearch = useCallback(
    async (searchQuery: string) => {
      if (!activeProjectId) {
        setResults([]);
        setTruncatedResults(false);
        return;
      }
      const seq = ++searchSeqRef.current;
      setSearching(true);
      setSearchError(null);
      try {
        const res = await contextSearch({
          projectId: activeProjectId,
          query: searchQuery,
          limit: 50,
        });
        if (seq !== searchSeqRef.current) return;
        setResults(res.items);
        setTruncatedResults(res.truncated);
      } catch (err) {
        if (seq !== searchSeqRef.current) return;
        setSearchError(normalizeIpcError(err));
        setResults([]);
      } finally {
        if (seq === searchSeqRef.current) {
          setSearching(false);
        }
      }
    },
    [activeProjectId]
  );

  // Debounced search whenever picker is open and query changes
  useEffect(() => {
    if (!pickerOpen) return;
    const handle = window.setTimeout(() => {
      void runSearch(query);
    }, 120);
    return () => window.clearTimeout(handle);
  }, [pickerOpen, query, runSearch]);

  const resolveAttachments = useCallback(
    async (targetAttachments: SelectedContextChip[]): Promise<ContextPreviewResponse | null> => {
      if (!activeProjectId || targetAttachments.length === 0) {
        setPreview(null);
        setResolveError(null);
        return null;
      }
      const seq = ++resolveSeqRef.current;
      setResolving(true);
      setResolveError(null);
      try {
        const refs: ContextAttachmentInput[] = targetAttachments.map((a) => ({
          project_id: a.projectId,
          relative_path: a.relativePath,
          kind: a.kind,
          ...(a.expectedHash ? { expected_hash: a.expectedHash } : {}),
        }));
        const res = await contextResolve({
          projectId: activeProjectId,
          refs,
          mode,
          providerId,
          modelId,
          ...(sessionId ? { sessionId } : {}),
          promptText,
        });
        if (seq !== resolveSeqRef.current) return null;
        setPreview(res);

        // Annotate chips with resolved hashes & exclusions
        setAttachments((prev) =>
          prev.map((chip) => {
            const matchedFile = res.included_files.find(
              (f) => f.source_ref === chip.relativePath || f.relative_path === chip.relativePath
            );
            const excluded = res.excluded_items.find((e) => e.relative_path === chip.relativePath);
            return {
              ...chip,
              ...(matchedFile ? { expectedHash: matchedFile.content_hash } : {}),
              ...(matchedFile?.warning ? { warning: matchedFile.warning } : {}),
              ...(excluded ? { excludedReason: excluded.reason } : {}),
            };
          })
        );
        return res;
      } catch (err) {
        if (seq !== resolveSeqRef.current) return null;
        setResolveError(normalizeIpcError(err));
        return null;
      } finally {
        if (seq === resolveSeqRef.current) {
          setResolving(false);
        }
      }
    },
    [activeProjectId, mode, providerId, modelId, sessionId, promptText]
  );

  const addAttachment = useCallback(
    (item: ContextSearchItem): boolean => {
      if (!activeProjectId || item.project_id !== activeProjectId) return false;
      if (item.sensitive_blocked) {
        setSearchError({
          code: "permission_denied",
          message: item.block_reason ?? "Excluded by sensitive-file policy.",
          correlation_id: "local-policy",
          retryable: false,
        });
        return false;
      }
      const id = `${item.kind}:${item.relative_path}`;
      if (attachmentsRef.current.some((c) => c.id === id)) {
        return false;
      }
      const next: SelectedContextChip[] = [
        ...attachmentsRef.current,
        {
          id,
          projectId: item.project_id,
          relativePath: item.relative_path,
          displayName: item.display_name,
          kind: item.kind,
        },
      ];
      attachmentsRef.current = next;
      setAttachments(next);
      void resolveAttachments(next);
      return true;
    },
    [activeProjectId, resolveAttachments]
  );

  const removeAttachment = useCallback(
    (chipId: string) => {
      setAttachments((prev) => {
        const next = prev.filter((c) => c.id !== chipId);
        void resolveAttachments(next);
        return next;
      });
    },
    [resolveAttachments]
  );

  const clearAttachments = useCallback(() => {
    setAttachments([]);
    setPreview(null);
    setPreviewOpen(false);
    setResolveError(null);
  }, []);

  const toAttachmentInputs = useCallback((): ContextAttachmentInput[] => {
    return attachments.map((a) => ({
      project_id: a.projectId,
      relative_path: a.relativePath,
      kind: a.kind,
      ...(a.expectedHash ? { expected_hash: a.expectedHash } : {}),
    }));
  }, [attachments]);

  return {
    pickerOpen,
    setPickerOpen,
    query,
    setQuery,
    results,
    truncatedResults,
    searching,
    searchError,
    attachments,
    preview,
    previewOpen,
    setPreviewOpen,
    resolving,
    resolveError,
    addAttachment,
    removeAttachment,
    clearAttachments,
    resolveAttachments,
    toAttachmentInputs,
    clearErrors: () => {
      setSearchError(null);
      setResolveError(null);
    },
  };
}
