export {
  getFoundationHealth,
  isErrorEnvelope,
  isValidEventEnvelope,
  normalizeIpcError,
  subscribeFoundationEvents,
  triggerRoundtripEvent,
} from "./client";

export {
  closeProject,
  getActiveProject,
  getProjectGitStatus,
  openProject,
  pickWorkspaceDirectory,
} from "./project";

export {
  deleteProviderCredential,
  getAppSettings,
  listProviderFreeModels,
  listProviderModels,
  listProviders,
  saveProviderCredential,
  testProviderConnection,
  updateAppSettings,
} from "./provider";

export {
  contextResolve,
  contextSearch,
  workspaceListDir,
  workspaceReadFile,
  workspaceSearchContent,
} from "./context";

export { diffGet } from "./diff";

export {
  sessionCancelTurn,
  sessionCompact,
  sessionCompactCancel,
  sessionCreate,
  sessionDelete,
  sessionGet,
  sessionList,
  sessionRename,
  sessionSendMessage,
  sessionSetMode,
  sessionSetModel,
  subscribeSessionEvents,
} from "./session";
export * from "./agent";
