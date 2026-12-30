import { describe, expect, it, vi } from "vitest";
import contextResolveFixture from "../../../../fixtures/contracts/context_resolve.json";
import commandExecutionFixture from "../../../../fixtures/contracts/command_execution.json";
import contextSearchFixture from "../../../../fixtures/contracts/context_search.json";
import diffGetFixture from "../../../../fixtures/contracts/diff_get.json";
import domainEnumsFixture from "../../../../fixtures/contracts/domain_enums.json";
import errorEnvelopeFixture from "../../../../fixtures/contracts/error_envelope.json";
import eventEnvelopeFixture from "../../../../fixtures/contracts/event_envelope.json";
import patchProposalFixture from "../../../../fixtures/contracts/patch_proposal.json";
import projectOpenFixture from "../../../../fixtures/contracts/project_open.json";
import providerListFixture from "../../../../fixtures/contracts/provider_list.json";
import providerModelsFixture from "../../../../fixtures/contracts/provider_models.json";
import sessionCompactFixture from "../../../../fixtures/contracts/session_compact.json";
import sessionSnapshotFixture from "../../../../fixtures/contracts/session_snapshot.json";
import { isErrorEnvelope, isValidEventEnvelope, subscribeFoundationEvents } from "./client";
import {
  FOUNDATION_EVENT_CHANNEL,
  PLANNED_EVENT_KINDS,
  PLANNED_IPC_COMMANDS,
  SESSION_EVENT_CHANNEL,
  type AgentMode,
  type CommandExecutionRecord,
  type ContextPreviewResponse,
  type ContextSearchResponse,
  type GitDiffResponse,
  type PatchRecord,
  type PatchStatus,
  type ProjectOpenResponse,
  type ProviderCatalogueResponse,
  type ProviderId,
  type ProviderSelectionResponse,
  type SessionCompactResponse,
  type SessionSnapshot,
  type SessionStatus,
  type TurnStatus,
} from "../types/ipc";

let capturedCb: ((event: { payload: unknown }) => void) | null = null;
const mockUnlisten = vi.fn();

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (_channel: string, cb: (event: { payload: unknown }) => void) => {
    capturedCb = cb;
    return mockUnlisten;
  }),
}));

describe("IPC Contract Alignment & Golden Fixtures", () => {
  it("matches golden domain enum fixtures and baseline counts", () => {
    const modes: AgentMode[] = ["plan", "build"];
    expect(modes).toEqual(domainEnumsFixture.agent_modes);

    const sessions: SessionStatus[] = [
      "ready",
      "working",
      "needs_approval",
      "interrupted",
      "failed",
    ];
    expect(sessions).toEqual(domainEnumsFixture.session_statuses);

    const turns: TurnStatus[] = [
      "created",
      "validating",
      "streaming",
      "tool_pending",
      "tool_running",
      "waiting_approval",
      "completed",
      "cancelled",
      "interrupted",
      "failed",
    ];
    expect(turns).toEqual(domainEnumsFixture.turn_statuses);

    const patches: PatchStatus[] = [
      "proposed",
      "awaiting_approval",
      "approved",
      "rejected",
      "applied",
      "reverted",
      "stale",
      "failed",
    ];
    expect(patches).toEqual(domainEnumsFixture.patch_statuses);

    const providers: ProviderId[] = ["fake", "anthropic", "openrouter", "openai", "google"];
    expect(providers).toEqual(domainEnumsFixture.provider_ids);

    expect(PLANNED_IPC_COMMANDS).toHaveLength(29);
    expect(PLANNED_EVENT_KINDS).toHaveLength(22);
  });

  it("validates golden error, event, and project_open fixtures", () => {
    expect(isErrorEnvelope(errorEnvelopeFixture)).toBe(true);
    expect(isErrorEnvelope({ code: "only_code" })).toBe(false);
    expect(isValidEventEnvelope(eventEnvelopeFixture)).toBe(true);
    expect(isValidEventEnvelope({ kind: "missing_fields" })).toBe(false);

    const typedProjectOpen: ProjectOpenResponse = projectOpenFixture as ProjectOpenResponse;
    expect(typedProjectOpen.project.display_name).toBe("fixture-project");
    expect(typedProjectOpen.git_status.availability).toBe("repository");
    expect(typedProjectOpen.git_status.branch).toBe("main");

    const typedProviderList: ProviderSelectionResponse =
      providerListFixture as ProviderSelectionResponse;
    expect(typedProviderList.providers[0]?.provider_id).toBe("anthropic");
    expect(typedProviderList.providers[0]?.validation_status).toBe("validated");
    expect(typedProviderList.credential_store_backend).toBe("Windows Credential Manager");

    const typedModels: ProviderCatalogueResponse =
      providerModelsFixture as ProviderCatalogueResponse;
    expect(typedModels.provider_id).toBe("openrouter");
    expect(typedModels.models[0]?.discovery_source).toBe("hybrid");

    const typedSnapshot: SessionSnapshot = sessionSnapshotFixture as SessionSnapshot;
    expect(typedSnapshot.session.id).toBe("sess-001");
    expect(typedSnapshot.messages).toHaveLength(2);
    expect(typedSnapshot.turns[0]?.status).toBe("completed");
    expect(SESSION_EVENT_CHANNEL).toBe("arpcode://session-event");

    const typedCtxSearch: ContextSearchResponse = contextSearchFixture as ContextSearchResponse;
    expect(typedCtxSearch.items[0]?.relative_path).toBe("src/main.ts");

    const typedCtxResolve: ContextPreviewResponse = contextResolveFixture as ContextPreviewResponse;
    expect(typedCtxResolve.included_files[0]?.estimated_tokens).toBe(43);
    expect(typedCtxResolve.excluded_items[0]?.relative_path).toBe(".env");
    expect(typedCtxResolve.budget.is_estimated).toBe(true);

    const typedDiff: GitDiffResponse = diffGetFixture as GitDiffResponse;
    expect(typedDiff.excluded_sensitive_files).toEqual([".env"]);
    expect(typedDiff.files[0]?.hunks[0]?.lines).toHaveLength(4);

    const typedCompact: SessionCompactResponse = sessionCompactFixture as SessionCompactResponse;
    expect(typedCompact.summary.covered_until_sequence).toBe(4);
    expect(typedCompact.message_count_preserved).toBe(4);

    const typedPatch: PatchRecord = patchProposalFixture as PatchRecord;
    expect(typedPatch.status).toBe("awaiting_approval");
    expect(typedPatch.approval?.action_kind).toBe("apply_patch");
    expect(typedPatch.files[0]?.additions).toBe(1);

    const typedCommand: CommandExecutionRecord = commandExecutionFixture as CommandExecutionRecord;
    expect(typedCommand.status).toBe("succeeded");
    expect(typedCommand.approval?.action_kind).toBe("run_command");
    expect(typedCommand.command.executable).toBe("node");
    expect(typedCommand.exit_code).toBe(0);
  });

  it("deduplicates repeated event_id deliveries and cleans up listener", async () => {
    const received: string[] = [];
    const invalid: unknown[] = [];

    const unlisten = await subscribeFoundationEvents(
      (env) => received.push(env.event_id),
      (bad) => invalid.push(bad)
    );

    expect(FOUNDATION_EVENT_CHANNEL).toBe("arpcode://foundation-event");
    capturedCb?.({ payload: eventEnvelopeFixture });
    capturedCb?.({ payload: eventEnvelopeFixture });
    capturedCb?.({ payload: { broken: true } });

    expect(received).toEqual([eventEnvelopeFixture.event_id]);
    expect(invalid).toHaveLength(1);

    unlisten();
    expect(mockUnlisten).toHaveBeenCalledTimes(1);
  });
});
