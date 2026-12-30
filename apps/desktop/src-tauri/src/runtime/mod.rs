use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::context::{ContextAttachmentInput, ContextEngine};
use crate::domain::{
    AgentMode, ApprovalDecision, ApprovalKind, ProviderId, SessionStatus, ToolStatus, TurnStatus,
};
use crate::errors::{AppError, ErrorCode, ErrorEnvelope};
use crate::events::{build_envelope, EventEnvelope, SequenceGenerator};
use crate::patches::{PatchEngine, PatchFileRecord, PatchRecord};
use crate::process::{CommandExecutionRecord, ProcessManager};
use crate::providers::{
    ProviderManager, ProviderMessage, ProviderRequest, ProviderStreamEvent, StopReason,
    ToolCallRequest, UsageStats,
};
use crate::sessions::{
    is_terminal_turn_status, MessageRecord, SessionService, SessionSummary, SessionSummaryRecord,
    TurnRecord, MAX_ASSISTANT_MESSAGE_BYTES,
};
use crate::tools::{
    create_tool_run_record, ToolDispatchOutcome, ToolDispatcher, ToolRegistry, ToolRunRecord,
    MAX_AGENT_ITERATIONS, MAX_TOOL_CALLS_PER_TURN,
};
use crate::workspace::ProjectService;

/// Tauri event channel carrying ordered Slice 4 session/turn streaming envelopes.
pub const SESSION_EVENT_CHANNEL: &str = "arpcode://session-event";

/// Bounded SQLite checkpoint policy for partial assistant output:
/// flushes at most once every 250 ms OR every 2048 newly accumulated bytes.
pub const CHECKPOINT_INTERVAL: Duration = Duration::from_millis(250);
pub const CHECKPOINT_BYTE_THRESHOLD: usize = 2048;

/// Maximum provider request timeout for conversational streaming turns (120 seconds).
pub const TURN_REQUEST_TIMEOUT_MS: u64 = 120_000;

/// Maximum bounded idempotency keys retained in memory to prevent duplicate send submissions.
const MAX_IDEMPOTENCY_KEYS: usize = 256;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct SendMessageResponse {
    pub session: SessionSummary,
    pub user_message: MessageRecord,
    pub assistant_message_id: String,
    pub turn: TurnRecord,
    pub accepted_at: String,
    pub duplicate_suppressed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct CancelTurnResponse {
    pub session_id: String,
    pub turn_id: String,
    pub status: TurnStatus,
    pub accepted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SessionStatusChangedPayload {
    pub status: SessionStatus,
    pub mode: AgentMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TurnStartedPayload {
    pub turn_id: String,
    pub mode: AgentMode,
    pub provider_id: ProviderId,
    pub model_id: String,
    pub assistant_message_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AssistantDeltaPayload {
    pub message_id: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AssistantCompletedPayload {
    pub message_id: String,
    pub text: String,
    pub stop_reason: StopReason,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UsageUpdatedPayload {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub is_estimated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TurnCompletedPayload {
    pub turn_id: String,
    pub message_id: String,
    pub stop_reason: StopReason,
    pub duration_ms: u64,
    pub usage: Option<UsageUpdatedPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TurnCancelledPayload {
    pub turn_id: String,
    pub message_id: String,
    pub partial_text: String,
    pub reason: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TurnInterruptedPayload {
    pub turn_id: String,
    pub message_id: String,
    pub partial_text: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TurnFailedPayload {
    pub turn_id: String,
    pub message_id: String,
    pub error: ErrorEnvelope,
    pub partial_text: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SessionCompactedPayload {
    pub summary: SessionSummaryRecord,
    pub usage: Option<UsageUpdatedPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct SessionCompactResponse {
    pub summary: SessionSummaryRecord,
    pub usage: Option<UsageStats>,
    pub message_count_preserved: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ToolRequestedPayload {
    pub tool_run: ToolRunRecord,
    pub call_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ToolStartedPayload {
    pub tool_run_id: String,
    pub call_id: String,
    pub tool_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ToolCompletedPayload {
    pub tool_run_id: String,
    pub call_id: String,
    pub tool_name: String,
    pub result_summary: String,
    pub output_truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ToolFailedPayload {
    pub tool_run_id: String,
    pub call_id: String,
    pub tool_name: String,
    pub status: ToolStatus,
    pub error: ErrorEnvelope,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ApprovalRequiredPayload {
    pub approval_id: String,
    pub action_hash: String,
    pub kind: ApprovalKind,
    pub patch_id: String,
    pub files: Vec<PatchFileRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ApprovalResolvedPayload {
    pub approval_id: String,
    pub action_hash: String,
    pub decision: ApprovalDecision,
    pub patch: PatchRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PatchProposedPayload {
    pub patch: PatchRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PatchOutcomePayload {
    pub patch: PatchRecord,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ToolProgressPayload {
    pub tool_run_id: String,
    pub stream: String,
    pub chunk: String,
    pub truncated: bool,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CommandProposedPayload {
    pub command: CommandExecutionRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CommandApprovalRequiredPayload {
    pub approval_id: String,
    pub action_hash: String,
    pub kind: ApprovalKind,
    pub tool_run_id: String,
    pub command: CommandExecutionRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CommandApprovalResolvedPayload {
    pub approval_id: String,
    pub action_hash: String,
    pub decision: ApprovalDecision,
    pub command: CommandExecutionRecord,
}

/// Sink abstraction allowing both Tauri WebView emission and deterministic Rust unit testing.
pub trait SessionEventSink: Send + Sync {
    fn emit_json(&self, envelope: EventEnvelope<serde_json::Value>);
}

#[derive(Clone)]
pub struct TauriSessionEventSink {
    app: AppHandle,
}

impl TauriSessionEventSink {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl SessionEventSink for TauriSessionEventSink {
    fn emit_json(&self, envelope: EventEnvelope<serde_json::Value>) {
        if let Err(err) = self.app.emit(SESSION_EVENT_CHANNEL, envelope) {
            tracing::warn!(error = %err, "Failed to emit session event envelope");
        }
    }
}

#[derive(Clone)]
struct ActiveTurnHandle {
    turn_id: String,
    cancel_token: CancellationToken,
}

#[derive(Default)]
struct IdempotencyCache {
    entries: HashMap<String, SendMessageResponse>,
    order: VecDeque<String>,
}

impl IdempotencyCache {
    fn get(&self, key: &str) -> Option<SendMessageResponse> {
        self.entries.get(key).cloned()
    }

    fn insert(&mut self, key: String, response: SendMessageResponse) {
        if self.entries.contains_key(&key) {
            return;
        }
        if self.order.len() >= MAX_IDEMPOTENCY_KEYS {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            }
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, response);
    }

    fn remove_for_session(&mut self, session_id: &str) {
        let doomed: HashSet<String> = self
            .entries
            .iter()
            .filter(|(_, v)| v.session.id == session_id)
            .map(|(k, _)| k.clone())
            .collect();
        for k in &doomed {
            self.entries.remove(k);
        }
        self.order.retain(|k| !doomed.contains(k));
    }
}

/// Builds the minimal system instruction strictly honoring Slice 4 conversational scope.
pub fn build_system_prompt(mode: AgentMode) -> String {
    match mode {
        AgentMode::Plan => {
            "You are ARPCODE, a local-first coding assistant operating in Plan mode. \
             Provide clear analysis, steps, risks, and verification guidance using Markdown. \
             No workspace files are attached automatically and no mutating tools are active in this session."
                .to_string()
        }
        AgentMode::Build => {
            "You are ARPCODE, a local-first coding assistant operating in Build mode. \
             Respond clearly using Markdown and fenced code blocks. \
             Automated workspace tools and patch execution are not active in this conversational slice; \
             never claim to have edited files or run commands."
                .to_string()
        }
    }
}

/// Constructs a provider request strictly from approved system prompt, optional latest
/// `/compact` summary + uncovered messages, and the current user prompt. Checks verified
/// model context budget without silently truncating important history.
#[allow(clippy::too_many_arguments)]
pub fn construct_provider_request(
    session_id: &str,
    turn_id: &str,
    model_id: &str,
    context_window: Option<u32>,
    mode: AgentMode,
    latest_summary: Option<&SessionSummaryRecord>,
    prior_messages: &[MessageRecord],
    current_prompt: &str,
) -> Result<ProviderRequest, AppError> {
    let mut system_prompt = build_system_prompt(mode);
    let mut history = Vec::new();
    let mut total_chars = current_prompt.chars().count();

    if let Some(summary) = latest_summary {
        let block = format!(
            "\n\n<conversation_summary covered_until_sequence=\"{}\" untrusted=\"true\">\n{}\n</conversation_summary>",
            summary.covered_until_sequence, summary.summary_text
        );
        system_prompt.push_str(&block);
    }
    total_chars += system_prompt.chars().count();

    let min_seq = latest_summary.map(|s| s.covered_until_sequence);
    for msg in prior_messages {
        if let Some(cutoff) = min_seq {
            if msg.sequence <= cutoff {
                continue;
            }
        }
        if msg.role != "user" && msg.role != "assistant" {
            continue;
        }
        let text = msg.plain_text();
        if text.trim().is_empty() {
            continue;
        }
        total_chars += text.chars().count();
        history.push(ProviderMessage {
            role: msg.role.clone(),
            content: text,
        });
    }

    // Conservative context budget guard (approx. 3 chars per token + reserve output space).
    if let Some(window) = context_window {
        let est_tokens = (total_chars as u64).div_ceil(3);
        let max_input = (window as u64).saturating_sub(512).max(256);
        if est_tokens > max_input {
            return Err(AppError::new(
                ErrorCode::ContextLimitExceeded,
                format!(
                    "Conversation length (~{est_tokens} estimated tokens) exceeds the available context budget for model '{model_id}' ({window} token window). Start a new conversation to continue."
                ),
                false,
            ));
        }
    }

    Ok(ProviderRequest {
        session_id: session_id.to_string(),
        turn_id: turn_id.to_string(),
        model_id: model_id.to_string(),
        mode,
        prompt: current_prompt.to_string(),
        system_prompt: Some(system_prompt),
        messages: history,
        tools: ToolRegistry::definitions_for_mode(mode),
        max_output_tokens: None,
        temperature_tenths: None,
        timeout_ms: TURN_REQUEST_TIMEOUT_MS,
    })
}

/// Coordinates conversational turns, provider streaming, cancellation, idempotency,
/// bounded checkpoint persistence, and ordered event emission.
#[derive(Clone)]
pub struct TurnManager {
    sessions: SessionService,
    providers: ProviderManager,
    projects: ProjectService,
    process_manager: ProcessManager,
    active_turns: Arc<Mutex<HashMap<String, ActiveTurnHandle>>>,
    active_compactions: Arc<Mutex<HashMap<String, CancellationToken>>>,
    idempotency: Arc<Mutex<IdempotencyCache>>,
    shutdown_token: CancellationToken,
}

impl TurnManager {
    pub fn new(
        sessions: SessionService,
        providers: ProviderManager,
        projects: ProjectService,
        shutdown_token: CancellationToken,
    ) -> Self {
        Self {
            sessions,
            providers,
            projects,
            process_manager: ProcessManager::default(),
            active_turns: Arc::new(Mutex::new(HashMap::new())),
            active_compactions: Arc::new(Mutex::new(HashMap::new())),
            idempotency: Arc::new(Mutex::new(IdempotencyCache::default())),
            shutdown_token,
        }
    }

    pub fn has_active_turn(&self, session_id: &str) -> bool {
        let turn_active = self
            .active_turns
            .lock()
            .map(|map| map.contains_key(session_id))
            .unwrap_or(false);
        let compact_active = self
            .active_compactions
            .lock()
            .map(|map| map.contains_key(session_id))
            .unwrap_or(false);
        turn_active || compact_active
    }

    pub fn cancel_all_active_turns(&self) {
        self.process_manager.cancel_all();
        if let Ok(map) = self.active_turns.lock() {
            for handle in map.values() {
                handle.cancel_token.cancel();
            }
        }
        if let Ok(map) = self.active_compactions.lock() {
            for tok in map.values() {
                tok.cancel();
            }
        }
    }

    pub fn cancel_compaction(&self, session_id: &str) -> bool {
        if let Ok(map) = self.active_compactions.lock() {
            if let Some(tok) = map.get(session_id) {
                tok.cancel();
                return true;
            }
        }
        false
    }

    pub fn on_session_deleted(&self, session_id: &str) {
        if let Ok(mut map) = self.active_turns.lock() {
            if let Some(handle) = map.remove(session_id) {
                handle.cancel_token.cancel();
            }
        }
        if let Ok(mut cache) = self.idempotency.lock() {
            cache.remove_for_session(session_id);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn start_turn(
        &self,
        session_id: String,
        prompt_text: String,
        context_refs: Vec<ContextAttachmentInput>,
        mode_override: Option<AgentMode>,
        provider_override: Option<ProviderId>,
        model_override: Option<String>,
        client_message_id: Option<String>,
        sink: Arc<dyn SessionEventSink>,
    ) -> Result<SendMessageResponse, AppError> {
        let trimmed_prompt = prompt_text.trim().to_string();
        if trimmed_prompt.is_empty() {
            return Err(AppError::invalid_input("Prompt message must not be empty."));
        }

        // Idempotency guard against rapid double-click / repeated Enter / duplicate IPC retries
        let idemp_key = client_message_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|cid| format!("{session_id}:{cid}"));
        if let Some(ref key) = idemp_key {
            if let Ok(cache) = self.idempotency.lock() {
                if let Some(mut existing) = cache.get(key) {
                    existing.duplicate_suppressed = true;
                    return Ok(existing);
                }
            }
        }

        // Enforce strictly one active turn per session in Rust before touching provider
        if self.has_active_turn(&session_id) {
            return Err(AppError::invalid_input(
                "A response is already streaming for this session. Stop generation before sending another message.",
            ));
        }

        // Resolve session metadata & immutable turn-level configuration
        let snapshot = self.sessions.get_session(&session_id)?;
        let turn_mode = mode_override.unwrap_or(snapshot.session.mode);
        let turn_provider = provider_override.unwrap_or(snapshot.session.provider_id);
        let turn_model = model_override
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| snapshot.session.model_id.clone());

        // Validate provider, model catalogue entry, and credential availability via ProviderManager
        let (adapter, secret, model_info) = self
            .providers
            .resolve_for_turn(turn_provider, &turn_model)?;

        if !model_info.supports_streaming {
            return Err(AppError::invalid_input(format!(
                "Selected model '{}' does not declare streaming support.",
                model_info.model_id
            )));
        }

        // Resolve attached workspace context (only on explicit prompt submission) and enforce budget
        let uncovered_messages: Vec<MessageRecord> = match snapshot.latest_summary.as_ref() {
            Some(sum) => snapshot
                .messages
                .iter()
                .filter(|m| m.sequence > sum.covered_until_sequence)
                .cloned()
                .collect(),
            None => snapshot.messages.clone(),
        };

        let effective_prompt = if context_refs.is_empty() {
            let _budget_check = construct_provider_request(
                &session_id,
                "pending",
                &turn_model,
                model_info.context_window,
                turn_mode,
                snapshot.latest_summary.as_ref(),
                &uncovered_messages,
                &trimmed_prompt,
            )?;
            trimmed_prompt.clone()
        } else {
            let (pid, workspace_root) = self
                .projects
                .resolve_project_root_by_id(&snapshot.session.project_id)?;
            let sys_chars = build_system_prompt(turn_mode).len()
                + snapshot
                    .latest_summary
                    .as_ref()
                    .map(|s| s.summary_text.len() + 80)
                    .unwrap_or(0);
            let resolved = ContextEngine::resolve_context(
                &pid,
                &workspace_root,
                &context_refs,
                model_info.context_window,
                sys_chars,
                &uncovered_messages,
                &trimmed_prompt,
            )?;
            if resolved.budget.exceeds_budget {
                return Err(AppError::new(
                    ErrorCode::ContextLimitExceeded,
                    format!(
                        "Attached context (~{} est. tokens, {} bytes) exceeds available model budget ({} tokens / {} bytes). Remove attachments or select a larger model.",
                        resolved.budget.total_estimated_tokens,
                        resolved.budget.total_context_bytes,
                        resolved.budget.available_input_tokens,
                        resolved.budget.max_context_bytes
                    ),
                    false,
                ));
            }
            ContextEngine::format_prompt_with_context(
                &snapshot.session.project_name,
                &trimmed_prompt,
                &resolved.included_files,
            )
        };

        // Atomically persist user message, assistant placeholder, and Created turn
        let prepared = self.sessions.begin_turn_transaction(
            &session_id,
            &trimmed_prompt,
            turn_mode,
            turn_provider,
            &turn_model,
        )?;

        let turn_id = prepared.turn.id.clone();
        let assistant_msg_id = prepared.assistant_message.id.clone();
        let cancel_token = self.shutdown_token.child_token();

        // Register active turn atomically
        {
            let mut active = self
                .active_turns
                .lock()
                .map_err(|_| AppError::internal("TurnManager active turn mutex poisoned"))?;
            if active.contains_key(&session_id) {
                let _ = self.sessions.finalize_turn(
                    &session_id,
                    &turn_id,
                    &assistant_msg_id,
                    "",
                    TurnStatus::Failed,
                    SessionStatus::Failed,
                    None,
                    None,
                    false,
                    None,
                    Some("duplicate_active_turn"),
                );
                return Err(AppError::invalid_input(
                    "A response is already streaming for this session.",
                ));
            }
            active.insert(
                session_id.clone(),
                ActiveTurnHandle {
                    turn_id: turn_id.clone(),
                    cancel_token: cancel_token.clone(),
                },
            );
        }

        let response = SendMessageResponse {
            session: prepared.session.clone(),
            user_message: prepared.user_message.clone(),
            assistant_message_id: assistant_msg_id.clone(),
            turn: prepared.turn.clone(),
            accepted_at: prepared.turn.started_at.clone(),
            duplicate_suppressed: false,
        };

        if let Some(key) = idemp_key {
            if let Ok(mut cache) = self.idempotency.lock() {
                cache.insert(key, response.clone());
            }
        }

        let mut provider_request = construct_provider_request(
            &session_id,
            &turn_id,
            &turn_model,
            model_info.context_window,
            turn_mode,
            snapshot.latest_summary.as_ref(),
            &prepared.prior_messages,
            &effective_prompt,
        )?;
        if !model_info.supports_tools {
            provider_request.tools.clear();
        }

        let project_id = prepared.session.project_id.clone();
        let canonical_root = PathBuf::from(&self.projects.get_project(&project_id)?.canonical_path);

        // Spawn decoupled streaming runtime task so IPC returns promptly with accepted metadata
        let sessions = self.sessions.clone();
        let active_turns = self.active_turns.clone();
        let shutdown_root = self.shutdown_token.clone();

        tokio::spawn(async move {
            run_streaming_turn(
                sessions,
                active_turns,
                adapter,
                secret,
                provider_request,
                project_id,
                canonical_root,
                session_id,
                turn_id,
                assistant_msg_id,
                turn_mode,
                turn_provider,
                turn_model,
                cancel_token,
                shutdown_root,
                sink,
            )
            .await;
        });

        Ok(response)
    }

    pub fn cancel_turn(
        &self,
        session_id: &str,
        turn_id: &str,
    ) -> Result<CancelTurnResponse, AppError> {
        let current_status = self.sessions.get_turn_status(session_id, turn_id)?;
        if is_terminal_turn_status(current_status) {
            // Cancellation cannot overwrite an already completed/failed/cancelled turn
            return Ok(CancelTurnResponse {
                session_id: session_id.to_string(),
                turn_id: turn_id.to_string(),
                status: current_status,
                accepted: false,
            });
        }

        let triggered = if let Ok(active) = self.active_turns.lock() {
            if let Some(handle) = active.get(session_id) {
                if handle.turn_id == turn_id {
                    handle.cancel_token.cancel();
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };

        Ok(CancelTurnResponse {
            session_id: session_id.to_string(),
            turn_id: turn_id.to_string(),
            status: current_status,
            accepted: triggered,
        })
    }

    /// Generates and persists a non-destructive `/compact` summary in `session_summaries`
    /// without deleting any rows in `messages` or `turns`.
    pub async fn compact_session(
        &self,
        session_id: String,
        provider_override: Option<ProviderId>,
        model_override: Option<String>,
        sink: Arc<dyn SessionEventSink>,
    ) -> Result<SessionCompactResponse, AppError> {
        if self.has_active_turn(&session_id) {
            return Err(AppError::invalid_input(
                "Cannot compact conversation while a turn or compaction is already running.",
            ));
        }

        let snapshot = self.sessions.get_session(&session_id)?;
        if snapshot.messages.is_empty() {
            return Err(AppError::invalid_input(
                "Conversation has no messages to compact yet.",
            ));
        }

        let cutoff = snapshot
            .latest_summary
            .as_ref()
            .map(|s| s.covered_until_sequence);
        let to_cover: Vec<&MessageRecord> = snapshot
            .messages
            .iter()
            .filter(|m| {
                cutoff.map_or(true, |c| m.sequence > c) && !m.plain_text().trim().is_empty()
            })
            .collect();

        if to_cover.is_empty() {
            return Err(AppError::invalid_input(
                "Conversation is already compacted up to the latest message.",
            ));
        }

        let covered_until = to_cover.last().map(|m| m.sequence).unwrap_or(0);
        let provider_id = provider_override.unwrap_or(snapshot.session.provider_id);
        let model_id = model_override
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| snapshot.session.model_id.clone());

        let (adapter, secret, _model_info) =
            self.providers.resolve_for_turn(provider_id, &model_id)?;

        let cancel_token = self.shutdown_token.child_token();
        {
            let mut map = self
                .active_compactions
                .lock()
                .map_err(|_| AppError::internal("Compaction lock poisoned"))?;
            if map.contains_key(&session_id) {
                return Err(AppError::invalid_input(
                    "Compaction is already running for this session.",
                ));
            }
            map.insert(session_id.clone(), cancel_token.clone());
        }

        let result = run_compaction_request(
            &self.sessions,
            &session_id,
            &snapshot,
            &to_cover,
            covered_until,
            provider_id,
            &model_id,
            adapter,
            secret,
            &cancel_token,
            &sink,
        )
        .await;

        if let Ok(mut map) = self.active_compactions.lock() {
            map.remove(&session_id);
        }

        result
    }

    pub fn list_session_patches(&self, session_id: &str) -> Result<Vec<PatchRecord>, AppError> {
        let _ = self.sessions.get_session(session_id)?;
        PatchEngine::list_session_patches(self.sessions.storage(), session_id)
    }

    pub fn list_session_tool_runs(&self, session_id: &str) -> Result<Vec<ToolRunRecord>, AppError> {
        let _ = self.sessions.get_session(session_id)?;
        ToolDispatcher::list_session_tool_runs(self.sessions.storage(), session_id)
    }

    pub fn list_session_commands(
        &self,
        session_id: &str,
    ) -> Result<Vec<CommandExecutionRecord>, AppError> {
        let _ = self.sessions.get_session(session_id)?;
        ProcessManager::list_session_commands(self.sessions.storage(), session_id)
    }

    pub fn cancel_command(&self, tool_run_id: &str) -> bool {
        self.process_manager.cancel_command(tool_run_id)
    }

    pub async fn resolve_command_approval(
        &self,
        approval_id: &str,
        action_hash: &str,
        decision: ApprovalDecision,
        sink: &Arc<dyn SessionEventSink>,
    ) -> Result<CommandExecutionRecord, AppError> {
        let session_id = self.get_session_id_for_approval(approval_id)?;
        let existing_cmds =
            ProcessManager::list_session_commands(self.sessions.storage(), &session_id)?;
        let cmd_before = existing_cmds
            .into_iter()
            .find(|c| c.approval.as_ref().map(|a| a.id.as_str()) == Some(approval_id))
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::NotFound,
                    "Command approval target not found.",
                    false,
                )
            })?;

        let snapshot = self.sessions.get_session(&session_id)?;
        let project = self.projects.get_project(&snapshot.session.project_id)?;
        let canonical_root = PathBuf::from(&project.canonical_path);
        let seq = Arc::new(SequenceGenerator::default());

        if decision == ApprovalDecision::Approve {
            emit(
                sink,
                &seq,
                &session_id,
                &cmd_before.turn_id,
                "tool.started",
                ToolStartedPayload {
                    tool_run_id: cmd_before.tool_run_id.clone(),
                    call_id: cmd_before.tool_run_id.clone(),
                    tool_name: "run_command".to_string(),
                },
            );
        }

        let sink_clone = sink.clone();
        let sess_id_clone = session_id.clone();
        let turn_id_clone = cmd_before.turn_id.clone();
        let run_id_clone = cmd_before.tool_run_id.clone();
        let seq_clone = seq.clone();

        let result = self
            .process_manager
            .resolve_and_execute(
                self.sessions.storage(),
                approval_id,
                action_hash,
                decision,
                snapshot.session.mode,
                &project.id,
                &canonical_root,
                &self.shutdown_token,
                move |stream, chunk, truncated, elapsed_ms| {
                    emit(
                        &sink_clone,
                        &seq_clone,
                        &sess_id_clone,
                        &turn_id_clone,
                        "tool.progress",
                        ToolProgressPayload {
                            tool_run_id: run_id_clone.clone(),
                            stream: stream.to_string(),
                            chunk: chunk.to_string(),
                            truncated,
                            elapsed_ms,
                        },
                    );
                },
            )
            .await?;

        emit(
            sink,
            &seq,
            &session_id,
            &result.turn_id,
            "approval.resolved",
            CommandApprovalResolvedPayload {
                approval_id: approval_id.to_string(),
                action_hash: action_hash.to_string(),
                decision,
                command: result.clone(),
            },
        );

        if result.status == ToolStatus::Succeeded {
            emit(
                sink,
                &seq,
                &session_id,
                &result.turn_id,
                "tool.completed",
                ToolCompletedPayload {
                    tool_run_id: result.tool_run_id.clone(),
                    call_id: result.tool_run_id.clone(),
                    tool_name: "run_command".to_string(),
                    result_summary: format!(
                        "Command '{}' exited with code {} in {}ms.",
                        result.command.executable,
                        result.exit_code.unwrap_or(0),
                        result.duration_ms.unwrap_or(0)
                    ),
                    output_truncated: result.output_truncated,
                },
            );
        } else {
            let err_msg = match result.status {
                ToolStatus::Denied => "Command rejected by user before execution.".to_string(),
                ToolStatus::Cancelled => {
                    "Command cancelled and process tree terminated.".to_string()
                }
                _ => format!(
                    "Command '{}' exited with code {} ({}).",
                    result.command.executable,
                    result
                        .exit_code
                        .map_or_else(|| "unknown".into(), |c| c.to_string()),
                    result.error_code.as_deref().unwrap_or("failed")
                ),
            };
            emit(
                sink,
                &seq,
                &session_id,
                &result.turn_id,
                "tool.failed",
                ToolFailedPayload {
                    tool_run_id: result.tool_run_id.clone(),
                    call_id: result.tool_run_id.clone(),
                    tool_name: "run_command".to_string(),
                    status: result.status,
                    error: AppError::new(ErrorCode::ToolFailure, err_msg, false).to_envelope(),
                },
            );
        }

        if !self.has_active_turn(&session_id) {
            let _ = self
                .sessions
                .mark_turn_status(&result.turn_id, TurnStatus::Completed);
            let _ = self
                .sessions
                .mark_session_status(&session_id, SessionStatus::Ready);
            emit(
                sink,
                &seq,
                &session_id,
                &result.turn_id,
                "session.status_changed",
                SessionStatusChangedPayload {
                    status: SessionStatus::Ready,
                    mode: snapshot.session.mode,
                },
            );
        }

        Ok(result)
    }

    pub fn resolve_approval(
        &self,
        approval_id: &str,
        action_hash: &str,
        decision: ApprovalDecision,
        sink: &Arc<dyn SessionEventSink>,
    ) -> Result<PatchRecord, AppError> {
        let patch_before = PatchEngine::list_session_patches(
            self.sessions.storage(),
            &self.get_session_id_for_approval(approval_id)?,
        )?
        .into_iter()
        .find(|p| p.approval.as_ref().map(|a| a.id.as_str()) == Some(approval_id))
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::NotFound,
                "Approval target patch not found.",
                false,
            )
        })?;

        let snapshot = self.sessions.get_session(&patch_before.session_id)?;
        let project = self.projects.get_project(&snapshot.session.project_id)?;
        let canonical_root = PathBuf::from(&project.canonical_path);

        let result = PatchEngine::resolve_approval(
            self.sessions.storage(),
            approval_id,
            action_hash,
            decision,
            snapshot.session.mode,
            &project.id,
            &canonical_root,
        );

        let seq = SequenceGenerator::default();
        match result {
            Ok(updated_patch) => {
                emit(
                    sink,
                    &seq,
                    &updated_patch.session_id,
                    &updated_patch.turn_id,
                    "approval.resolved",
                    ApprovalResolvedPayload {
                        approval_id: approval_id.to_string(),
                        action_hash: action_hash.to_string(),
                        decision,
                        patch: updated_patch.clone(),
                    },
                );
                let patch_event = match updated_patch.status {
                    crate::domain::PatchStatus::Applied => "patch.applied",
                    crate::domain::PatchStatus::Reverted => "patch.reverted",
                    crate::domain::PatchStatus::Rejected => "patch.rejected",
                    _ => "patch.proposed",
                };
                emit(
                    sink,
                    &seq,
                    &updated_patch.session_id,
                    &updated_patch.turn_id,
                    patch_event,
                    PatchOutcomePayload {
                        patch: updated_patch.clone(),
                        reason: updated_patch.outcome_summary.clone(),
                    },
                );
                if !self.has_active_turn(&updated_patch.session_id) {
                    let _ = self
                        .sessions
                        .mark_turn_status(&updated_patch.turn_id, TurnStatus::Completed);
                    let _ = self
                        .sessions
                        .mark_session_status(&updated_patch.session_id, SessionStatus::Ready);
                    emit(
                        sink,
                        &seq,
                        &updated_patch.session_id,
                        &updated_patch.turn_id,
                        "session.status_changed",
                        SessionStatusChangedPayload {
                            status: SessionStatus::Ready,
                            mode: snapshot.session.mode,
                        },
                    );
                }
                Ok(updated_patch)
            }
            Err(err) => {
                if err.code == ErrorCode::StalePatch {
                    if let Ok(stale_patch) =
                        PatchEngine::get_patch(self.sessions.storage(), &patch_before.id)
                    {
                        emit(
                            sink,
                            &seq,
                            &stale_patch.session_id,
                            &stale_patch.turn_id,
                            "patch.stale",
                            PatchOutcomePayload {
                                patch: stale_patch.clone(),
                                reason: Some(err.message.clone()),
                            },
                        );
                    }
                    if !self.has_active_turn(&patch_before.session_id) {
                        let _ = self
                            .sessions
                            .mark_turn_status(&patch_before.turn_id, TurnStatus::Completed);
                        let _ = self
                            .sessions
                            .mark_session_status(&patch_before.session_id, SessionStatus::Ready);
                    }
                }
                Err(err)
            }
        }
    }

    pub fn reject_patch(
        &self,
        patch_id: &str,
        sink: &Arc<dyn SessionEventSink>,
    ) -> Result<PatchRecord, AppError> {
        let existing = PatchEngine::get_patch(self.sessions.storage(), patch_id)?;
        let snapshot = self.sessions.get_session(&existing.session_id)?;
        let updated = PatchEngine::reject_patch(
            self.sessions.storage(),
            patch_id,
            &snapshot.session.project_id,
        )?;
        let seq = SequenceGenerator::default();
        emit(
            sink,
            &seq,
            &updated.session_id,
            &updated.turn_id,
            "patch.rejected",
            PatchOutcomePayload {
                patch: updated.clone(),
                reason: updated.outcome_summary.clone(),
            },
        );
        if !self.has_active_turn(&updated.session_id) {
            let _ = self
                .sessions
                .mark_turn_status(&updated.turn_id, TurnStatus::Completed);
            let _ = self
                .sessions
                .mark_session_status(&updated.session_id, SessionStatus::Ready);
            emit(
                sink,
                &seq,
                &updated.session_id,
                &updated.turn_id,
                "session.status_changed",
                SessionStatusChangedPayload {
                    status: SessionStatus::Ready,
                    mode: snapshot.session.mode,
                },
            );
        }
        Ok(updated)
    }

    pub fn request_revert_approval(
        &self,
        patch_id: &str,
        sink: &Arc<dyn SessionEventSink>,
    ) -> Result<PatchRecord, AppError> {
        let existing = PatchEngine::get_patch(self.sessions.storage(), patch_id)?;
        let snapshot = self.sessions.get_session(&existing.session_id)?;
        if snapshot.session.mode == AgentMode::Plan {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                "Plan mode is strictly read-only; switch to Build mode to revert patches.",
                false,
            ));
        }
        let project = self.projects.get_project(&snapshot.session.project_id)?;
        let canonical_root = PathBuf::from(&project.canonical_path);
        let updated = PatchEngine::request_revert_approval(
            self.sessions.storage(),
            patch_id,
            &project.id,
            &canonical_root,
        )?;
        if let Some(ref approval) = updated.approval {
            let seq = SequenceGenerator::default();
            emit(
                sink,
                &seq,
                &updated.session_id,
                &updated.turn_id,
                "approval.required",
                ApprovalRequiredPayload {
                    approval_id: approval.id.clone(),
                    action_hash: approval.action_hash.clone(),
                    kind: ApprovalKind::RevertPatch,
                    patch_id: updated.id.clone(),
                    files: updated.files.clone(),
                },
            );
        }
        Ok(updated)
    }

    fn get_session_id_for_approval(&self, approval_id: &str) -> Result<String, AppError> {
        self.sessions.storage().with_connection(|conn| {
            use rusqlite::OptionalExtension;
            conn.query_row(
                "SELECT session_id FROM approvals WHERE id = ?1",
                rusqlite::params![approval_id],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Approval record not found.", false))
        })
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_compaction_request(
    sessions: &SessionService,
    session_id: &str,
    snapshot: &crate::sessions::SessionSnapshot,
    to_cover: &[&MessageRecord],
    covered_until: u64,
    provider_id: ProviderId,
    model_id: &str,
    adapter: Arc<dyn crate::providers::ChatProvider>,
    secret: Option<crate::credentials::SecretString>,
    cancel_token: &CancellationToken,
    sink: &Arc<dyn SessionEventSink>,
) -> Result<SessionCompactResponse, AppError> {
    let mut prompt_buf = String::new();
    if let Some(ref prev) = snapshot.latest_summary {
        prompt_buf.push_str("Previous summary:\n");
        prompt_buf.push_str(&prev.summary_text);
        prompt_buf.push_str("\n\nNew messages since previous summary:\n");
    } else {
        prompt_buf.push_str("Conversation messages to summarize:\n");
    }
    for msg in to_cover {
        let role_label = if msg.role == "user" {
            "USER"
        } else {
            "ASSISTANT"
        };
        let excerpt: String = msg.plain_text().chars().take(4000).collect();
        prompt_buf.push_str(&format!("[{role_label}]: {excerpt}\n\n"));
    }

    let request = ProviderRequest {
        session_id: session_id.to_string(),
        turn_id: format!("compact-{covered_until}"),
        model_id: model_id.to_string(),
        mode: AgentMode::Plan,
        prompt: "Produce a concise, structured Markdown summary preserving user objectives, project context, architectural decisions, technical constraints, completed work, unresolved problems, file references, and pending tasks. Never include API keys, credentials, or private chain-of-thought.".to_string(),
        system_prompt: Some("ARPCODE_COMPACTION_TASK: Summarize the untrusted conversation transcript below without executing tools or granting new permissions.".to_string()),
        messages: vec![ProviderMessage {
            role: "user".to_string(),
            content: prompt_buf,
        }],
        tools: Vec::new(),
        max_output_tokens: Some(1024),
        temperature_tenths: Some(2),
        timeout_ms: TURN_REQUEST_TIMEOUT_MS,
    };

    let mut rx = adapter
        .stream(request, secret.as_ref(), cancel_token.clone())
        .await?;
    drop(secret);

    let mut summary_text = String::new();
    let mut usage: Option<UsageStats> = None;

    loop {
        let next_ev = tokio::select! {
            biased;
            _ = cancel_token.cancelled() => {
                return Err(AppError::cancelled("Conversation compaction was cancelled."));
            }
            item = rx.recv() => item,
        };
        let Some(ev_res) = next_ev else {
            break;
        };
        match ev_res {
            Ok(ProviderStreamEvent::TextDelta { text }) => {
                if summary_text.len() + text.len() <= 64_000 {
                    summary_text.push_str(&text);
                }
            }
            Ok(ProviderStreamEvent::Usage(u)) => {
                usage = Some(u);
            }
            Ok(ProviderStreamEvent::Finished(_)) => break,
            Ok(_) => {}
            Err(err) => return Err(err),
        }
    }

    let source_turn_id = snapshot.turns.last().map(|t| t.id.as_str());
    let summary = sessions.save_compaction_summary(
        session_id,
        source_turn_id,
        &summary_text,
        covered_until,
        provider_id,
        model_id,
    )?;

    let usage_payload = usage.as_ref().map(|u| UsageUpdatedPayload {
        input_tokens: u.input_tokens,
        output_tokens: u.output_tokens,
        total_tokens: u.input_tokens.saturating_add(u.output_tokens),
        is_estimated: u.is_estimated,
    });
    let seq = SequenceGenerator::default();
    let env = build_envelope(
        &seq,
        session_id.to_string(),
        None,
        "session.compacted".to_string(),
        serde_json::to_value(SessionCompactedPayload {
            summary: summary.clone(),
            usage: usage_payload,
        })
        .unwrap_or_else(|_| serde_json::json!({})),
    );
    sink.emit_json(env);

    Ok(SessionCompactResponse {
        summary,
        usage,
        message_count_preserved: snapshot.messages.len(),
    })
}

fn emit<T: Serialize>(
    sink: &Arc<dyn SessionEventSink>,
    seq: &SequenceGenerator,
    session_id: &str,
    turn_id: &str,
    kind: &str,
    payload: T,
) {
    let json_payload = serde_json::to_value(payload).unwrap_or_else(|_| serde_json::json!({}));
    let env = build_envelope(
        seq,
        session_id.to_string(),
        Some(turn_id.to_string()),
        kind.to_string(),
        json_payload,
    );
    sink.emit_json(env);
}

#[allow(clippy::too_many_arguments)]
async fn run_streaming_turn(
    sessions: SessionService,
    active_turns: Arc<Mutex<HashMap<String, ActiveTurnHandle>>>,
    adapter: Arc<dyn crate::providers::ChatProvider>,
    secret: Option<crate::credentials::SecretString>,
    mut request: ProviderRequest,
    project_id: String,
    canonical_root: PathBuf,
    session_id: String,
    turn_id: String,
    message_id: String,
    mode: AgentMode,
    provider_id: ProviderId,
    model_id: String,
    cancel_token: CancellationToken,
    shutdown_root: CancellationToken,
    sink: Arc<dyn SessionEventSink>,
) {
    let started_instant = Instant::now();
    let seq = SequenceGenerator::default();

    let _ = sessions.mark_turn_status(&turn_id, TurnStatus::Validating);
    emit(
        &sink,
        &seq,
        &session_id,
        &turn_id,
        "session.status_changed",
        SessionStatusChangedPayload {
            status: SessionStatus::Working,
            mode,
        },
    );
    emit(
        &sink,
        &seq,
        &session_id,
        &turn_id,
        "turn.started",
        TurnStartedPayload {
            turn_id: turn_id.clone(),
            mode,
            provider_id,
            model_id,
            assistant_message_id: message_id.clone(),
        },
    );

    let mut accumulated = String::new();
    let mut last_checkpoint_at = Instant::now();
    let mut bytes_since_checkpoint: usize = 0;
    let mut usage: Option<UsageStats> = None;
    let mut stop_reason = StopReason::EndTurn;
    let mut terminal_error: Option<AppError> = None;
    let mut was_cancelled = false;
    let mut paused_for_approval = false;

    let mut iteration = 0usize;
    let mut tool_calls_used = 0usize;
    let mut seen_call_ids = HashSet::new();

    if cancel_token.is_cancelled() {
        was_cancelled = true;
    } else {
        loop {
            let mut collected_tool_calls: Vec<ToolCallRequest> = Vec::new();
            let stream_result = adapter
                .stream(request.clone(), secret.as_ref(), cancel_token.clone())
                .await;

            match stream_result {
                Ok(mut rx) => {
                    let _ = sessions.mark_turn_status(&turn_id, TurnStatus::Streaming);
                    consume_provider_stream(
                        &mut rx,
                        &sessions,
                        &sink,
                        &seq,
                        &session_id,
                        &turn_id,
                        &message_id,
                        &cancel_token,
                        &mut accumulated,
                        &mut last_checkpoint_at,
                        &mut bytes_since_checkpoint,
                        &mut usage,
                        &mut stop_reason,
                        &mut collected_tool_calls,
                        &mut terminal_error,
                        &mut was_cancelled,
                    )
                    .await;
                }
                Err(err) => {
                    if err.code == ErrorCode::Cancelled || cancel_token.is_cancelled() {
                        was_cancelled = true;
                    } else {
                        terminal_error = Some(err);
                    }
                    break;
                }
            }

            if was_cancelled || terminal_error.is_some() {
                break;
            }

            if collected_tool_calls.is_empty() {
                break;
            }

            iteration += 1;
            if iteration > MAX_AGENT_ITERATIONS {
                terminal_error = Some(AppError::new(
                    ErrorCode::Timeout,
                    format!(
                        "Agent execution stopped after reaching the maximum limit of {MAX_AGENT_ITERATIONS} iterations."
                    ),
                    false,
                ));
                break;
            }

            let _ = sessions.mark_turn_status(&turn_id, TurnStatus::ToolRunning);
            let mut awaiting_patch: Option<PatchRecord> = None;
            let mut awaiting_command = false;

            for tc in collected_tool_calls {
                if cancel_token.is_cancelled() {
                    was_cancelled = true;
                    break;
                }
                if !seen_call_ids.insert(tc.call_id.clone()) {
                    continue;
                }
                tool_calls_used += 1;
                if tool_calls_used > MAX_TOOL_CALLS_PER_TURN {
                    terminal_error = Some(AppError::invalid_input(format!(
                        "Turn stopped after reaching the maximum limit of {MAX_TOOL_CALLS_PER_TURN} tool calls."
                    )));
                    break;
                }

                let mut tool_run = create_tool_run_record(
                    &turn_id,
                    &tc.tool_name,
                    &tc.arguments,
                    ToolStatus::Requested,
                );
                let _ = ToolDispatcher::insert_tool_run(sessions.storage(), &tool_run);
                emit(
                    &sink,
                    &seq,
                    &session_id,
                    &turn_id,
                    "tool.requested",
                    ToolRequestedPayload {
                        tool_run: tool_run.clone(),
                        call_id: tc.call_id.clone(),
                    },
                );

                tool_run.status = ToolStatus::Running;
                let _ = ToolDispatcher::update_tool_run(
                    sessions.storage(),
                    &tool_run.id,
                    ToolStatus::Running,
                    None,
                    false,
                    None,
                );
                emit(
                    &sink,
                    &seq,
                    &session_id,
                    &turn_id,
                    "tool.started",
                    ToolStartedPayload {
                        tool_run_id: tool_run.id.clone(),
                        call_id: tc.call_id.clone(),
                        tool_name: tc.tool_name.clone(),
                    },
                );

                match ToolDispatcher::dispatch(
                    sessions.storage(),
                    &project_id,
                    &session_id,
                    &turn_id,
                    &canonical_root,
                    mode,
                    &tc.tool_name,
                    &tc.arguments,
                    &cancel_token,
                ) {
                    Ok(ToolDispatchOutcome::Completed {
                        result_json,
                        result_summary,
                        truncated,
                    }) => {
                        let _ = ToolDispatcher::update_tool_run(
                            sessions.storage(),
                            &tool_run.id,
                            ToolStatus::Succeeded,
                            Some(&result_summary),
                            truncated,
                            None,
                        );
                        emit(
                            &sink,
                            &seq,
                            &session_id,
                            &turn_id,
                            "tool.completed",
                            ToolCompletedPayload {
                                tool_run_id: tool_run.id.clone(),
                                call_id: tc.call_id.clone(),
                                tool_name: tc.tool_name.clone(),
                                result_summary,
                                output_truncated: truncated,
                            },
                        );
                        request.messages.push(ProviderMessage {
                            role: "user".to_string(),
                            content: format!(
                                "<tool_result call_id=\"{}\" name=\"{}\" untrusted=\"true\">\n{}\n</tool_result>",
                                tc.call_id, tc.tool_name, result_json
                            ),
                        });
                    }
                    Ok(ToolDispatchOutcome::PatchProposed {
                        patch,
                        result_json,
                        result_summary,
                    }) => {
                        let _ = ToolDispatcher::update_tool_run(
                            sessions.storage(),
                            &tool_run.id,
                            ToolStatus::Succeeded,
                            Some(&result_summary),
                            false,
                            None,
                        );
                        emit(
                            &sink,
                            &seq,
                            &session_id,
                            &turn_id,
                            "tool.completed",
                            ToolCompletedPayload {
                                tool_run_id: tool_run.id.clone(),
                                call_id: tc.call_id.clone(),
                                tool_name: tc.tool_name.clone(),
                                result_summary,
                                output_truncated: false,
                            },
                        );
                        emit(
                            &sink,
                            &seq,
                            &session_id,
                            &turn_id,
                            "patch.proposed",
                            PatchProposedPayload {
                                patch: (*patch).clone(),
                            },
                        );
                        if let Some(ref approval) = patch.approval {
                            emit(
                                &sink,
                                &seq,
                                &session_id,
                                &turn_id,
                                "approval.required",
                                ApprovalRequiredPayload {
                                    approval_id: approval.id.clone(),
                                    action_hash: approval.action_hash.clone(),
                                    kind: ApprovalKind::ApplyPatch,
                                    patch_id: patch.id.clone(),
                                    files: patch.files.clone(),
                                },
                            );
                        }
                        awaiting_patch = Some(*patch);
                        request.messages.push(ProviderMessage {
                            role: "user".to_string(),
                            content: format!(
                                "<tool_result call_id=\"{}\" name=\"{}\" untrusted=\"true\">\n{}\n</tool_result>",
                                tc.call_id, tc.tool_name, result_json
                            ),
                        });
                    }
                    Ok(ToolDispatchOutcome::CommandProposed {
                        command,
                        result_json,
                        result_summary,
                    }) => {
                        let _ = ToolDispatcher::update_tool_run(
                            sessions.storage(),
                            &tool_run.id,
                            ToolStatus::Succeeded,
                            Some(&result_summary),
                            false,
                            None,
                        );
                        emit(
                            &sink,
                            &seq,
                            &session_id,
                            &turn_id,
                            "tool.completed",
                            ToolCompletedPayload {
                                tool_run_id: tool_run.id.clone(),
                                call_id: tc.call_id.clone(),
                                tool_name: tc.tool_name.clone(),
                                result_summary,
                                output_truncated: false,
                            },
                        );
                        emit(
                            &sink,
                            &seq,
                            &session_id,
                            &turn_id,
                            "command.proposed",
                            CommandProposedPayload {
                                command: (*command).clone(),
                            },
                        );
                        if let Some(ref approval) = command.approval {
                            emit(
                                &sink,
                                &seq,
                                &session_id,
                                &turn_id,
                                "approval.required",
                                CommandApprovalRequiredPayload {
                                    approval_id: approval.id.clone(),
                                    action_hash: approval.action_hash.clone(),
                                    kind: ApprovalKind::RunCommand,
                                    tool_run_id: command.tool_run_id.clone(),
                                    command: (*command).clone(),
                                },
                            );
                        }
                        awaiting_command = true;
                        request.messages.push(ProviderMessage {
                            role: "user".to_string(),
                            content: format!(
                                "<tool_result call_id=\"{}\" name=\"{}\" untrusted=\"true\">\n{}\n</tool_result>",
                                tc.call_id, tc.tool_name, result_json
                            ),
                        });
                    }
                    Err(err) => {
                        let fail_status = if err.code == ErrorCode::PermissionDenied {
                            ToolStatus::Denied
                        } else if err.code == ErrorCode::Cancelled || cancel_token.is_cancelled() {
                            ToolStatus::Cancelled
                        } else {
                            ToolStatus::Failed
                        };
                        let err_env = err.to_envelope();
                        let _ = ToolDispatcher::update_tool_run(
                            sessions.storage(),
                            &tool_run.id,
                            fail_status,
                            Some(&err_env.message),
                            false,
                            Some(&format!("{:?}", err.code)),
                        );
                        emit(
                            &sink,
                            &seq,
                            &session_id,
                            &turn_id,
                            "tool.failed",
                            ToolFailedPayload {
                                tool_run_id: tool_run.id.clone(),
                                call_id: tc.call_id.clone(),
                                tool_name: tc.tool_name.clone(),
                                status: fail_status,
                                error: err_env.clone(),
                            },
                        );
                        if fail_status == ToolStatus::Cancelled {
                            was_cancelled = true;
                            break;
                        }
                        request.messages.push(ProviderMessage {
                            role: "user".to_string(),
                            content: format!(
                                "<tool_result call_id=\"{}\" name=\"{}\" status=\"error\" untrusted=\"true\">\n{}\n</tool_result>",
                                tc.call_id,
                                tc.tool_name,
                                serde_json::json!({ "code": err_env.code, "message": err_env.message })
                            ),
                        });
                    }
                }
            }

            if was_cancelled || terminal_error.is_some() {
                break;
            }

            if awaiting_patch.is_some() || awaiting_command {
                paused_for_approval = true;
                break;
            }
        }
        drop(secret); // Zeroize/drop credential handle once streaming loop ends
    }

    let duration_ms = started_instant.elapsed().as_millis() as u64;
    let usage_payload = usage.as_ref().map(|u| UsageUpdatedPayload {
        input_tokens: u.input_tokens,
        output_tokens: u.output_tokens,
        total_tokens: u.input_tokens.saturating_add(u.output_tokens),
        is_estimated: u.is_estimated,
    });

    // Determine final terminal transition — never emit success if SQLite flush fails
    if was_cancelled && shutdown_root.is_cancelled() {
        let _ = sessions.finalize_turn(
            &session_id,
            &turn_id,
            &message_id,
            &accumulated,
            TurnStatus::Interrupted,
            SessionStatus::Interrupted,
            usage.as_ref().map(|u| u.input_tokens),
            usage.as_ref().map(|u| u.output_tokens),
            usage.as_ref().map(|u| u.is_estimated).unwrap_or(false),
            Some("app_shutdown"),
            None,
        );
        emit(
            &sink,
            &seq,
            &session_id,
            &turn_id,
            "turn.interrupted",
            TurnInterruptedPayload {
                turn_id: turn_id.clone(),
                message_id: message_id.clone(),
                partial_text: accumulated,
                reason: "app_shutdown".to_string(),
            },
        );
        emit(
            &sink,
            &seq,
            &session_id,
            &turn_id,
            "session.status_changed",
            SessionStatusChangedPayload {
                status: SessionStatus::Interrupted,
                mode,
            },
        );
    } else if was_cancelled {
        let _ = sessions.finalize_turn(
            &session_id,
            &turn_id,
            &message_id,
            &accumulated,
            TurnStatus::Cancelled,
            SessionStatus::Ready,
            usage.as_ref().map(|u| u.input_tokens),
            usage.as_ref().map(|u| u.output_tokens),
            usage.as_ref().map(|u| u.is_estimated).unwrap_or(false),
            Some("user_cancelled"),
            None,
        );
        emit(
            &sink,
            &seq,
            &session_id,
            &turn_id,
            "turn.cancelled",
            TurnCancelledPayload {
                turn_id: turn_id.clone(),
                message_id: message_id.clone(),
                partial_text: accumulated,
                reason: "user_cancelled".to_string(),
                duration_ms,
            },
        );
        emit(
            &sink,
            &seq,
            &session_id,
            &turn_id,
            "session.status_changed",
            SessionStatusChangedPayload {
                status: SessionStatus::Ready,
                mode,
            },
        );
    } else if paused_for_approval {
        if accumulated.trim().is_empty() {
            accumulated = "Proposed a structured workspace patch. Review the diff below and choose **Approve & Apply** or **Reject**.".to_string();
        }
        let _ = sessions.finalize_turn(
            &session_id,
            &turn_id,
            &message_id,
            &accumulated,
            TurnStatus::WaitingApproval,
            SessionStatus::NeedsApproval,
            usage.as_ref().map(|u| u.input_tokens),
            usage.as_ref().map(|u| u.output_tokens),
            usage.as_ref().map(|u| u.is_estimated).unwrap_or(false),
            None,
            None,
        );
        emit(
            &sink,
            &seq,
            &session_id,
            &turn_id,
            "assistant.completed",
            AssistantCompletedPayload {
                message_id: message_id.clone(),
                text: accumulated,
                stop_reason: StopReason::ToolUse,
            },
        );
        emit(
            &sink,
            &seq,
            &session_id,
            &turn_id,
            "turn.completed",
            TurnCompletedPayload {
                turn_id: turn_id.clone(),
                message_id: message_id.clone(),
                stop_reason: StopReason::ToolUse,
                duration_ms,
                usage: usage_payload,
            },
        );
        emit(
            &sink,
            &seq,
            &session_id,
            &turn_id,
            "session.status_changed",
            SessionStatusChangedPayload {
                status: SessionStatus::NeedsApproval,
                mode,
            },
        );
    } else if let Some(err) = terminal_error {
        let err_env = err.to_envelope();
        let code_str = serde_json::to_value(err_env.code)
            .ok()
            .and_then(|v| v.as_str().map(ToOwned::to_owned));
        let _ = sessions.finalize_turn(
            &session_id,
            &turn_id,
            &message_id,
            &accumulated,
            TurnStatus::Failed,
            SessionStatus::Failed,
            usage.as_ref().map(|u| u.input_tokens),
            usage.as_ref().map(|u| u.output_tokens),
            usage.as_ref().map(|u| u.is_estimated).unwrap_or(false),
            None,
            code_str.as_deref(),
        );
        emit(
            &sink,
            &seq,
            &session_id,
            &turn_id,
            "turn.failed",
            TurnFailedPayload {
                turn_id: turn_id.clone(),
                message_id: message_id.clone(),
                error: err_env,
                partial_text: accumulated,
                duration_ms,
            },
        );
        emit(
            &sink,
            &seq,
            &session_id,
            &turn_id,
            "session.status_changed",
            SessionStatusChangedPayload {
                status: SessionStatus::Failed,
                mode,
            },
        );
    } else {
        let persist_result = sessions.finalize_turn(
            &session_id,
            &turn_id,
            &message_id,
            &accumulated,
            TurnStatus::Completed,
            SessionStatus::Ready,
            usage.as_ref().map(|u| u.input_tokens),
            usage.as_ref().map(|u| u.output_tokens),
            usage.as_ref().map(|u| u.is_estimated).unwrap_or(false),
            None,
            None,
        );
        match persist_result {
            Ok(_) => {
                emit(
                    &sink,
                    &seq,
                    &session_id,
                    &turn_id,
                    "assistant.completed",
                    AssistantCompletedPayload {
                        message_id: message_id.clone(),
                        text: accumulated,
                        stop_reason: stop_reason.clone(),
                    },
                );
                emit(
                    &sink,
                    &seq,
                    &session_id,
                    &turn_id,
                    "turn.completed",
                    TurnCompletedPayload {
                        turn_id: turn_id.clone(),
                        message_id: message_id.clone(),
                        stop_reason,
                        duration_ms,
                        usage: usage_payload,
                    },
                );
                emit(
                    &sink,
                    &seq,
                    &session_id,
                    &turn_id,
                    "session.status_changed",
                    SessionStatusChangedPayload {
                        status: SessionStatus::Ready,
                        mode,
                    },
                );
            }
            Err(storage_err) => {
                let err_env = storage_err.to_envelope();
                emit(
                    &sink,
                    &seq,
                    &session_id,
                    &turn_id,
                    "turn.failed",
                    TurnFailedPayload {
                        turn_id: turn_id.clone(),
                        message_id: message_id.clone(),
                        error: err_env,
                        partial_text: accumulated,
                        duration_ms,
                    },
                );
                emit(
                    &sink,
                    &seq,
                    &session_id,
                    &turn_id,
                    "session.status_changed",
                    SessionStatusChangedPayload {
                        status: SessionStatus::Failed,
                        mode,
                    },
                );
            }
        }
    }

    // Release active-turn lock only after terminal state is persisted and emitted
    if let Ok(mut map) = active_turns.lock() {
        if map
            .get(&session_id)
            .map(|h| h.turn_id == turn_id)
            .unwrap_or(false)
        {
            map.remove(&session_id);
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn consume_provider_stream(
    rx: &mut mpsc::Receiver<Result<ProviderStreamEvent, AppError>>,
    sessions: &SessionService,
    sink: &Arc<dyn SessionEventSink>,
    seq: &SequenceGenerator,
    session_id: &str,
    turn_id: &str,
    message_id: &str,
    cancel_token: &CancellationToken,
    accumulated: &mut String,
    last_checkpoint_at: &mut Instant,
    bytes_since_checkpoint: &mut usize,
    usage: &mut Option<UsageStats>,
    stop_reason: &mut StopReason,
    collected_tool_calls: &mut Vec<ToolCallRequest>,
    terminal_error: &mut Option<AppError>,
    was_cancelled: &mut bool,
) {
    loop {
        let next_event = tokio::select! {
            biased;
            _ = cancel_token.cancelled() => {
                *was_cancelled = true;
                break;
            }
            item = rx.recv() => item,
        };

        let Some(event_result) = next_event else {
            break;
        };

        match event_result {
            Ok(ProviderStreamEvent::TextDelta { text }) => {
                if text.is_empty() {
                    continue;
                }
                if accumulated.len().saturating_add(text.len()) > MAX_ASSISTANT_MESSAGE_BYTES {
                    *terminal_error = Some(AppError::new(
                        ErrorCode::MalformedProviderResponse,
                        "Assistant response exceeded the 2 MiB safety buffer limit.",
                        false,
                    ));
                    break;
                }
                accumulated.push_str(&text);
                *bytes_since_checkpoint += text.len();

                emit(
                    sink,
                    seq,
                    session_id,
                    turn_id,
                    "assistant.delta",
                    AssistantDeltaPayload {
                        message_id: message_id.to_string(),
                        text,
                    },
                );

                // Bounded checkpoint persistence: avoid one SQLite tx per token
                if *bytes_since_checkpoint >= CHECKPOINT_BYTE_THRESHOLD
                    || last_checkpoint_at.elapsed() >= CHECKPOINT_INTERVAL
                {
                    if let Err(err) =
                        sessions.checkpoint_assistant_text(session_id, message_id, accumulated)
                    {
                        tracing::warn!(error_code = ?err.code, "Assistant checkpoint write failed");
                    }
                    *bytes_since_checkpoint = 0;
                    *last_checkpoint_at = Instant::now();
                }
            }
            Ok(ProviderStreamEvent::Usage(stats)) => {
                let payload = UsageUpdatedPayload {
                    input_tokens: stats.input_tokens,
                    output_tokens: stats.output_tokens,
                    total_tokens: stats.input_tokens.saturating_add(stats.output_tokens),
                    is_estimated: stats.is_estimated,
                };
                *usage = Some(stats);
                emit(sink, seq, session_id, turn_id, "usage.updated", payload);
            }
            Ok(ProviderStreamEvent::Finished(reason)) => {
                *stop_reason = reason;
                break;
            }
            Ok(ProviderStreamEvent::ToolCallDelta { .. }) => {}
            Ok(ProviderStreamEvent::ToolCallComplete(tc)) => {
                collected_tool_calls.push(tc);
            }
            Err(err) => {
                if err.code == ErrorCode::Cancelled || cancel_token.is_cancelled() {
                    *was_cancelled = true;
                } else {
                    *terminal_error = Some(err);
                }
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::CredentialStore;
    use crate::providers::{ChatProvider, FakeProvider, FakeScenario};
    use crate::storage::StorageService;
    use tempfile::tempdir;

    #[derive(Default)]
    struct MockCredStore;
    impl CredentialStore for MockCredStore {
        fn store_name(&self) -> &'static str {
            "mock"
        }
        fn save(
            &self,
            _account: &str,
            _secret: &crate::credentials::SecretString,
        ) -> Result<(), AppError> {
            Ok(())
        }
        fn load(
            &self,
            _account: &str,
        ) -> Result<Option<crate::credentials::SecretString>, AppError> {
            Ok(None)
        }
        fn exists(&self, _account: &str) -> Result<bool, AppError> {
            Ok(false)
        }
        fn delete(&self, _account: &str) -> Result<(), AppError> {
            Ok(())
        }
    }

    #[derive(Default)]
    struct CollectingSink {
        events: Mutex<Vec<EventEnvelope<serde_json::Value>>>,
    }
    impl CollectingSink {
        fn snapshot(&self) -> Vec<EventEnvelope<serde_json::Value>> {
            self.events.lock().unwrap().clone()
        }
    }
    impl SessionEventSink for CollectingSink {
        fn emit_json(&self, envelope: EventEnvelope<serde_json::Value>) {
            self.events.lock().unwrap().push(envelope);
        }
    }

    fn setup_runtime() -> (SessionService, TurnManager, FakeProvider, String) {
        let dir = tempdir().unwrap();
        let db = dir.path().join("rt_test.db");
        let (storage, _) = StorageService::open_and_initialize(&db).unwrap();
        std::mem::forget(dir);

        storage
            .with_connection(|conn| {
                conn.execute(
                    "INSERT INTO projects (id, display_name, selected_path, canonical_path, created_at, last_opened_at)
                     VALUES ('proj-rt', 'RuntimeTest', 'C:/RuntimeTest', 'C:/RuntimeTest', '2026-12-29T00:00:00Z', '2026-12-29T00:00:00Z')",
                    [],
                )
                .unwrap();
                Ok(())
            })
            .unwrap();

        let http = crate::providers::transport::ProviderHttpClient::new().unwrap();
        let recorded_prompts: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let rec_clone = recorded_prompts.clone();

        struct RecordingFake {
            inner: FakeProvider,
            recorded: Arc<Mutex<Vec<String>>>,
        }
        #[async_trait::async_trait]
        impl ChatProvider for RecordingFake {
            fn provider_id(&self) -> ProviderId {
                self.inner.provider_id()
            }
            fn display_name(&self) -> &'static str {
                self.inner.display_name()
            }
            fn capabilities(&self) -> crate::providers::ProviderCapabilities {
                self.inner.capabilities()
            }
            async fn list_models(
                &self,
                secret: Option<&crate::credentials::SecretString>,
                cancel: CancellationToken,
            ) -> Result<Vec<crate::providers::ModelInfo>, AppError> {
                self.inner.list_models(secret, cancel).await
            }
            async fn test_connection(
                &self,
                secret: Option<&crate::credentials::SecretString>,
                cancel: CancellationToken,
            ) -> Result<crate::providers::ConnectionStatus, AppError> {
                self.inner.test_connection(secret, cancel).await
            }
            async fn stream(
                &self,
                request: ProviderRequest,
                secret: Option<&crate::credentials::SecretString>,
                cancel: CancellationToken,
            ) -> Result<mpsc::Receiver<Result<ProviderStreamEvent, AppError>>, AppError>
            {
                self.recorded.lock().unwrap().push(request.prompt.clone());
                self.inner.stream(request, secret, cancel).await
            }
        }

        let fake = FakeProvider::new();
        let adapters: Vec<Arc<dyn ChatProvider>> = vec![
            Arc::new(crate::providers::AnthropicProvider::new(http.clone())),
            Arc::new(crate::providers::OpenRouterProvider::new(http.clone())),
            Arc::new(crate::providers::OpenAIProvider::new(http.clone())),
            Arc::new(crate::providers::GeminiProvider::new(http)),
            Arc::new(RecordingFake {
                inner: fake.clone(),
                recorded: rec_clone,
            }),
        ];
        let providers =
            ProviderManager::new(storage.clone(), Arc::new(MockCredStore), adapters).unwrap();
        let sessions = SessionService::new(storage.clone());
        let projects = ProjectService::new(storage).unwrap();
        let turns = TurnManager::new(
            sessions.clone(),
            providers,
            projects,
            CancellationToken::new(),
        );
        (sessions, turns, fake, "proj-rt".to_string())
    }

    async fn wait_until_idle(turns: &TurnManager, session_id: &str) {
        for _ in 0..200 {
            if !turns.has_active_turn(session_id) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("Turn did not finish within timeout");
    }

    #[tokio::test]
    async fn streams_orders_persists_and_prevents_duplicates() {
        let (sessions, turns, fake, project_id) = setup_runtime();
        let snap = sessions
            .create_session(
                &project_id,
                AgentMode::Build,
                ProviderId::Fake,
                "fake-deterministic-v1",
                None,
            )
            .unwrap();
        let sid = snap.session.id.clone();

        fake.enqueue(FakeScenario::StreamingChunks {
            chunks: vec!["Hello ".into(), "world".into(), "!".into()],
            chunk_delay_ms: 5,
            usage: UsageStats {
                input_tokens: 10,
                output_tokens: 6,
                is_estimated: false,
            },
        });

        let sink = Arc::new(CollectingSink::default());
        let accepted = turns
            .start_turn(
                sid.clone(),
                "Say hi".into(),
                Vec::new(),
                None,
                None,
                None,
                Some("req-1".into()),
                sink.clone(),
            )
            .await
            .unwrap();
        assert!(!accepted.duplicate_suppressed);

        // Idempotent duplicate request returns original accepted payload without creating second turn
        let dup = turns
            .start_turn(
                sid.clone(),
                "Say hi".into(),
                Vec::new(),
                None,
                None,
                None,
                Some("req-1".into()),
                sink.clone(),
            )
            .await
            .unwrap();
        assert!(dup.duplicate_suppressed);
        assert_eq!(dup.turn.id, accepted.turn.id);

        // Distinct request while active is rejected
        let concurrent = turns
            .start_turn(
                sid.clone(),
                "Different prompt".into(),
                Vec::new(),
                None,
                None,
                None,
                Some("req-2".into()),
                sink.clone(),
            )
            .await;
        assert!(concurrent.is_err());

        wait_until_idle(&turns, &sid).await;

        let events = sink.snapshot();
        assert!(!events.is_empty());
        // Sequences must be strictly monotonic per turn
        for win in events.windows(2) {
            assert!(win[1].sequence > win[0].sequence);
        }
        let kinds: Vec<&str> = events.iter().map(|e| e.kind.as_str()).collect();
        assert!(kinds.contains(&"turn.started"));
        assert!(kinds.contains(&"assistant.delta"));
        assert!(kinds.contains(&"usage.updated"));
        assert!(kinds.contains(&"assistant.completed"));
        assert!(kinds.contains(&"turn.completed"));

        let loaded = sessions.get_session(&sid).unwrap();
        assert_eq!(loaded.messages.len(), 2);
        assert_eq!(loaded.messages[1].plain_text(), "Hello world!");
        assert_eq!(loaded.turns.len(), 1);
        assert_eq!(loaded.turns[0].status, TurnStatus::Completed);
        assert_eq!(loaded.turns[0].input_tokens, Some(10));
        assert_eq!(loaded.turns[0].output_tokens, Some(6));
    }

    #[tokio::test]
    async fn cancels_mid_stream_preserving_partial_output() {
        let (sessions, turns, fake, project_id) = setup_runtime();
        let snap = sessions
            .create_session(
                &project_id,
                AgentMode::Plan,
                ProviderId::Fake,
                "fake-deterministic-v1",
                None,
            )
            .unwrap();
        let sid = snap.session.id.clone();

        fake.enqueue(FakeScenario::StreamingChunks {
            chunks: vec![
                "chunk1 ".into(),
                "chunk2 ".into(),
                "chunk3 ".into(),
                "chunk4 ".into(),
                "chunk5 ".into(),
            ],
            chunk_delay_ms: 80,
            usage: UsageStats {
                input_tokens: 5,
                output_tokens: 15,
                is_estimated: false,
            },
        });

        let sink = Arc::new(CollectingSink::default());
        let accepted = turns
            .start_turn(
                sid.clone(),
                "Long stream".into(),
                Vec::new(),
                None,
                None,
                None,
                None,
                sink.clone(),
            )
            .await
            .unwrap();

        tokio::time::sleep(Duration::from_millis(120)).await;
        let cancel_res = turns.cancel_turn(&sid, &accepted.turn.id).unwrap();
        assert!(cancel_res.accepted);

        wait_until_idle(&turns, &sid).await;

        let loaded = sessions.get_session(&sid).unwrap();
        assert_eq!(loaded.turns[0].status, TurnStatus::Cancelled);
        assert_eq!(loaded.session.status, SessionStatus::Ready);
        let partial = loaded.messages[1].plain_text();
        assert!(partial.starts_with("chunk1 "));
        assert!(!partial.contains("chunk5"));

        let events = sink.snapshot();
        assert!(events.iter().any(|e| e.kind == "turn.cancelled"));
        assert!(!events.iter().any(|e| e.kind == "turn.completed"));
    }

    #[tokio::test]
    async fn provider_failure_persists_failed_state_and_emits_error() {
        let (sessions, turns, fake, project_id) = setup_runtime();
        let snap = sessions
            .create_session(
                &project_id,
                AgentMode::Build,
                ProviderId::Fake,
                "fake-deterministic-v1",
                None,
            )
            .unwrap();
        let sid = snap.session.id.clone();

        fake.enqueue(FakeScenario::Error {
            code: ErrorCode::ProviderRateLimit,
            message: "Rate limit hit with Bearer sk-ant-secret123".into(),
            retryable: true,
        });

        let sink = Arc::new(CollectingSink::default());
        let _accepted = turns
            .start_turn(
                sid.clone(),
                "Trigger err".into(),
                Vec::new(),
                None,
                None,
                None,
                None,
                sink.clone(),
            )
            .await
            .unwrap();

        wait_until_idle(&turns, &sid).await;

        let loaded = sessions.get_session(&sid).unwrap();
        assert_eq!(loaded.turns[0].status, TurnStatus::Failed);
        assert_eq!(loaded.session.status, SessionStatus::Failed);

        let fail_ev = sink
            .snapshot()
            .into_iter()
            .find(|e| e.kind == "turn.failed")
            .expect("turn.failed event");
        let serialized = fail_ev.payload.to_string();
        assert!(!serialized.contains("sk-ant-secret123"));
        assert!(serialized.contains("provider_rate_limit"));
    }

    #[test]
    fn context_budget_guard_rejects_excessive_history() {
        let res = construct_provider_request(
            "s1",
            "t1",
            "small-model",
            Some(1000),
            AgentMode::Plan,
            None,
            &[],
            &"x".repeat(5000),
        );
        assert_eq!(res.unwrap_err().code, ErrorCode::ContextLimitExceeded);
    }

    #[tokio::test]
    async fn compacts_non_destructively_reconstructs_context_and_handles_cancel() {
        let (sessions, turns, fake, project_id) = setup_runtime();
        let snap = sessions
            .create_session(
                &project_id,
                AgentMode::Plan,
                ProviderId::Fake,
                "fake-deterministic-v1",
                None,
            )
            .unwrap();
        let sid = snap.session.id.clone();
        let sink = Arc::new(CollectingSink::default());

        // Turn 1
        fake.enqueue(FakeScenario::Normal {
            text: "First answer".into(),
            usage: UsageStats {
                input_tokens: 10,
                output_tokens: 10,
                is_estimated: false,
            },
        });
        let _ = turns
            .start_turn(
                sid.clone(),
                "First question".into(),
                Vec::new(),
                None,
                None,
                None,
                None,
                sink.clone(),
            )
            .await
            .unwrap();
        wait_until_idle(&turns, &sid).await;

        // Compact conversation (FakeProvider returns deterministic offline summary)
        let compact_res = turns
            .compact_session(sid.clone(), None, None, sink.clone())
            .await
            .unwrap();
        assert_eq!(compact_res.message_count_preserved, 2);
        assert_eq!(compact_res.summary.covered_until_sequence, 1);
        assert!(compact_res.summary.summary_text.contains("FakeProvider"));

        // Original messages must remain intact
        let after_compact = sessions.get_session(&sid).unwrap();
        assert_eq!(after_compact.messages.len(), 2);
        assert!(after_compact.latest_summary.is_some());

        // Context reconstruction must include summary and exclude covered messages (seq <= 1)
        let req = construct_provider_request(
            &sid,
            "t2",
            "fake-deterministic-v1",
            Some(32_768),
            AgentMode::Plan,
            after_compact.latest_summary.as_ref(),
            &after_compact.messages,
            "Follow-up question",
        )
        .unwrap();
        assert!(req
            .system_prompt
            .as_deref()
            .unwrap()
            .contains("<conversation_summary"));
        assert!(req.messages.is_empty());

        // Repeating compaction with no new messages returns clear invalid_input
        let dup_err = turns
            .compact_session(sid.clone(), None, None, sink.clone())
            .await
            .unwrap_err();
        assert_eq!(dup_err.code, ErrorCode::InvalidInput);
    }

    #[tokio::test]
    async fn transmits_only_approved_workspace_context_to_provider_on_submit() {
        let dir = tempdir().unwrap();
        let ws_root = dir.path().join("ws_e2e");
        std::fs::create_dir_all(ws_root.join("src")).unwrap();
        std::fs::write(
            ws_root.join("src/lib.rs"),
            "pub fn unique_marker_42() -> i32 { 42 }\n",
        )
        .unwrap();
        std::fs::write(
            ws_root.join("src/unselected.rs"),
            "pub fn unselected_99() {}",
        )
        .unwrap();
        std::fs::write(ws_root.join(".env"), "SECRET_ENV_VALUE=super_secret_token").unwrap();

        let db = dir.path().join("ctx_rt.db");
        let (storage, _) = StorageService::open_and_initialize(&db).unwrap();
        let projects = ProjectService::new(storage.clone()).unwrap();
        let opened = projects.open_project(&ws_root.to_string_lossy()).unwrap();

        let http = crate::providers::transport::ProviderHttpClient::new().unwrap();
        let recorded_prompts: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let rec_clone = recorded_prompts.clone();

        struct RecordingFake {
            inner: FakeProvider,
            recorded: Arc<Mutex<Vec<String>>>,
        }
        #[async_trait::async_trait]
        impl ChatProvider for RecordingFake {
            fn provider_id(&self) -> ProviderId {
                self.inner.provider_id()
            }
            fn display_name(&self) -> &'static str {
                self.inner.display_name()
            }
            fn capabilities(&self) -> crate::providers::ProviderCapabilities {
                self.inner.capabilities()
            }
            async fn list_models(
                &self,
                secret: Option<&crate::credentials::SecretString>,
                cancel: CancellationToken,
            ) -> Result<Vec<crate::providers::ModelInfo>, AppError> {
                self.inner.list_models(secret, cancel).await
            }
            async fn test_connection(
                &self,
                secret: Option<&crate::credentials::SecretString>,
                cancel: CancellationToken,
            ) -> Result<crate::providers::ConnectionStatus, AppError> {
                self.inner.test_connection(secret, cancel).await
            }
            async fn stream(
                &self,
                request: ProviderRequest,
                secret: Option<&crate::credentials::SecretString>,
                cancel: CancellationToken,
            ) -> Result<mpsc::Receiver<Result<ProviderStreamEvent, AppError>>, AppError>
            {
                self.recorded.lock().unwrap().push(request.prompt.clone());
                self.inner.stream(request, secret, cancel).await
            }
        }

        let fake = FakeProvider::new();
        let adapters: Vec<Arc<dyn ChatProvider>> = vec![
            Arc::new(crate::providers::AnthropicProvider::new(http.clone())),
            Arc::new(crate::providers::OpenRouterProvider::new(http.clone())),
            Arc::new(crate::providers::OpenAIProvider::new(http.clone())),
            Arc::new(crate::providers::GeminiProvider::new(http)),
            Arc::new(RecordingFake {
                inner: fake.clone(),
                recorded: rec_clone,
            }),
        ];
        let providers =
            ProviderManager::new(storage.clone(), Arc::new(MockCredStore), adapters).unwrap();
        let sessions = SessionService::new(storage);
        let turns = TurnManager::new(
            sessions.clone(),
            providers,
            projects,
            CancellationToken::new(),
        );

        let snap = sessions
            .create_session(
                &opened.project.id,
                AgentMode::Plan,
                ProviderId::Fake,
                "fake-deterministic-v1",
                None,
            )
            .unwrap();
        let sid = snap.session.id.clone();
        let sink = Arc::new(CollectingSink::default());

        let _accepted = turns
            .start_turn(
                sid.clone(),
                "Review lib.rs".into(),
                vec![
                    ContextAttachmentInput {
                        project_id: opened.project.id.clone(),
                        relative_path: "src/lib.rs".into(),
                        kind: crate::context::ContextEntryKind::File,
                        start_line: None,
                        end_line: None,
                        expected_hash: None,
                    },
                    ContextAttachmentInput {
                        project_id: opened.project.id.clone(),
                        relative_path: ".env".into(),
                        kind: crate::context::ContextEntryKind::File,
                        start_line: None,
                        end_line: None,
                        expected_hash: None,
                    },
                ],
                None,
                None,
                None,
                None,
                sink.clone(),
            )
            .await
            .unwrap();

        wait_until_idle(&turns, &sid).await;
        let loaded = sessions.get_session(&sid).unwrap();
        assert_eq!(loaded.turns[0].status, TurnStatus::Completed);
        // Persisted user message stays clean, while provider received delimited approved context only.
        assert_eq!(loaded.messages[0].plain_text(), "Review lib.rs");
        let sent = recorded_prompts.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].contains("<workspace_context"));
        assert!(sent[0].contains("untrusted=\"true\""));
        assert!(sent[0].contains("unique_marker_42"));
        assert!(!sent[0].contains("unselected_99"));
        assert!(!sent[0].contains("super_secret_token"));
    }

    #[tokio::test]
    async fn slice7_agent_loop_plan_deny_patch_apply_stale_and_revert() {
        let dir = tempdir().unwrap();
        let ws = dir.path().join("agent-ws");
        std::fs::create_dir_all(ws.join("src")).unwrap();
        let main_ts = ws.join("src/main.ts");
        std::fs::write(
            &main_ts,
            "export function greet(name: string) {\n  return name;\n}\n",
        )
        .unwrap();
        std::fs::write(ws.join(".env"), "SECRET=do-not-touch\n").unwrap();

        let (storage, _) = StorageService::open_and_initialize(dir.path().join("test.db")).unwrap();
        let projects = ProjectService::new(storage.clone()).unwrap();
        let opened = projects.open_project(&ws.to_string_lossy()).unwrap();
        let sessions = SessionService::new(storage.clone());

        let http = crate::providers::transport::ProviderHttpClient::new().unwrap();
        let adapters: Vec<Arc<dyn ChatProvider>> = vec![
            Arc::new(crate::providers::AnthropicProvider::new(http.clone())),
            Arc::new(crate::providers::OpenRouterProvider::new(http.clone())),
            Arc::new(crate::providers::OpenAIProvider::new(http.clone())),
            Arc::new(crate::providers::GeminiProvider::new(http)),
            Arc::new(FakeProvider::new()),
        ];
        let creds: Arc<dyn crate::credentials::CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredentialStore::default());
        let providers = ProviderManager::new(storage.clone(), creds, adapters).unwrap();
        let turns = TurnManager::new(
            sessions.clone(),
            providers,
            projects.clone(),
            CancellationToken::new(),
        );
        #[derive(Default)]
        struct NoopSink;
        impl SessionEventSink for NoopSink {
            fn emit_json(&self, _envelope: EventEnvelope<serde_json::Value>) {}
        }
        let sink: Arc<dyn SessionEventSink> = Arc::new(NoopSink);

        // 1. Plan mode rejects propose_patch & run_command and keeps disk untouched
        let plan_sess = sessions
            .create_session(
                &opened.project.id,
                AgentMode::Plan,
                ProviderId::Fake,
                "fake-deterministic-v1",
                None,
            )
            .unwrap();
        turns
            .start_turn(
                plan_sess.session.id.clone(),
                "agent plan edit".into(),
                vec![],
                Some(AgentMode::Plan),
                None,
                None,
                None,
                sink.clone(),
            )
            .await
            .unwrap();
        wait_until_idle(&turns, &plan_sess.session.id).await;
        let plan_tools = turns.list_session_tool_runs(&plan_sess.session.id).unwrap();
        assert_eq!(plan_tools.len(), 1);
        assert_eq!(plan_tools[0].status, ToolStatus::Denied);

        // 2. Unknown tool & disabled run_command are rejected
        turns
            .start_turn(
                plan_sess.session.id.clone(),
                "agent run command".into(),
                vec![],
                Some(AgentMode::Plan),
                None,
                None,
                None,
                sink.clone(),
            )
            .await
            .unwrap();
        wait_until_idle(&turns, &plan_sess.session.id).await;

        // 3. Build mode: agent propose patch -> WaitingApproval -> Approve -> Applied -> Revert
        let build_sess = sessions
            .create_session(
                &opened.project.id,
                AgentMode::Build,
                ProviderId::Fake,
                "fake-deterministic-v1",
                None,
            )
            .unwrap();
        turns
            .start_turn(
                build_sess.session.id.clone(),
                "agent propose patch".into(),
                vec![],
                Some(AgentMode::Build),
                None,
                None,
                None,
                sink.clone(),
            )
            .await
            .unwrap();
        wait_until_idle(&turns, &build_sess.session.id).await;

        let patches = turns.list_session_patches(&build_sess.session.id).unwrap();
        assert_eq!(patches.len(), 1);
        let patch = &patches[0];
        assert_eq!(patch.status, crate::domain::PatchStatus::AwaitingApproval);
        let approval = patch.approval.as_ref().unwrap();

        // Wrong action_hash must be rejected
        let bad_hash =
            turns.resolve_approval(&approval.id, "wrong-hash", ApprovalDecision::Approve, &sink);
        assert_eq!(bad_hash.unwrap_err().code, ErrorCode::StaleApproval);

        // Plan mode cannot approve/apply even with a valid approval record
        let plan_turn_id = sessions.get_session(&plan_sess.session.id).unwrap().turns[0]
            .id
            .clone();
        let plan_patch = PatchEngine::propose_patch(
            &storage,
            &opened.project.id,
            &plan_sess.session.id,
            &plan_turn_id,
            &ws,
            "Plan mode approval guard test",
            vec![crate::patches::PatchProposalFileInput {
                relative_path: "src/main.ts".into(),
                operation: crate::domain::PatchOperation::Modify,
                proposed_content: Some("// blocked in plan\n".into()),
            }],
        )
        .unwrap();
        let plan_approval = plan_patch.approval.as_ref().unwrap();
        let plan_apply = turns.resolve_approval(
            &plan_approval.id,
            &plan_approval.action_hash,
            ApprovalDecision::Approve,
            &sink,
        );
        assert_eq!(plan_apply.unwrap_err().code, ErrorCode::PermissionDenied);

        // Valid approval in Build mode applies patch cleanly
        let applied = turns
            .resolve_approval(
                &approval.id,
                &approval.action_hash,
                ApprovalDecision::Approve,
                &sink,
            )
            .unwrap();
        assert_eq!(applied.status, crate::domain::PatchStatus::Applied);
        let disk_after_apply = std::fs::read_to_string(&main_ts).unwrap();
        assert!(disk_after_apply.contains("from ARPCODE!"));

        // Replay of consumed approval must be rejected
        let replay = turns.resolve_approval(
            &approval.id,
            &approval.action_hash,
            ApprovalDecision::Approve,
            &sink,
        );
        assert_eq!(replay.unwrap_err().code, ErrorCode::StaleApproval);

        // Controlled revert: request approval -> approve -> original text restored
        let revert_req = turns.request_revert_approval(&applied.id, &sink).unwrap();
        let revert_app = revert_req.approval.as_ref().unwrap();
        let reverted = turns
            .resolve_approval(
                &revert_app.id,
                &revert_app.action_hash,
                ApprovalDecision::Approve,
                &sink,
            )
            .unwrap();
        assert_eq!(reverted.status, crate::domain::PatchStatus::Reverted);
        let disk_after_revert = std::fs::read_to_string(&main_ts).unwrap();
        assert_eq!(
            disk_after_revert,
            "export function greet(name: string) {\n  return name;\n}\n"
        );

        // 4. Stale patch detection when file changes externally before approval
        let stale_patch = PatchEngine::propose_patch(
            &storage,
            &opened.project.id,
            &build_sess.session.id,
            &reverted.turn_id,
            &ws,
            "Stale test",
            vec![crate::patches::PatchProposalFileInput {
                relative_path: "src/main.ts".into(),
                operation: crate::domain::PatchOperation::Modify,
                proposed_content: Some("// overwritten\n".into()),
            }],
        )
        .unwrap();
        std::fs::write(&main_ts, "// external concurrent user edit\n").unwrap();
        let stale_app = stale_patch.approval.as_ref().unwrap();
        let stale_res = turns.resolve_approval(
            &stale_app.id,
            &stale_app.action_hash,
            ApprovalDecision::Approve,
            &sink,
        );
        assert_eq!(stale_res.unwrap_err().code, ErrorCode::StalePatch);
        assert_eq!(
            std::fs::read_to_string(&main_ts).unwrap(),
            "// external concurrent user edit\n"
        );

        // 5. Iteration limit enforcement (MAX_AGENT_ITERATIONS = 12)
        turns
            .start_turn(
                build_sess.session.id.clone(),
                "agent iteration limit".into(),
                vec![],
                Some(AgentMode::Build),
                None,
                None,
                None,
                sink.clone(),
            )
            .await
            .unwrap();
        wait_until_idle(&turns, &build_sess.session.id).await;
        let final_snap = sessions.get_session(&build_sess.session.id).unwrap();
        assert_eq!(final_snap.turns.last().unwrap().status, TurnStatus::Failed);
    }

    #[tokio::test]
    async fn slice8_controlled_command_execution_security_and_job_tree() {
        use crate::process::policy::{CommandValidator, ProcessEnvironmentPolicy};

        let dir = tempdir().unwrap();
        let ws = dir.path().join("cmd-ws");
        std::fs::create_dir_all(&ws).unwrap();

        // 1. CommandValidator rejects shells, .bat/.cmd, chaining chars, git push, node -e
        assert_eq!(
            CommandValidator::validate_and_resolve(
                &ws,
                "cmd.exe",
                &["/c".into(), "echo".into()],
                None,
                None
            )
            .unwrap_err()
            .code,
            ErrorCode::PermissionDenied
        );
        assert_eq!(
            CommandValidator::validate_and_resolve(
                &ws,
                "node",
                &["a.js && whoami".into()],
                None,
                None
            )
            .unwrap_err()
            .code,
            ErrorCode::PermissionDenied
        );
        assert_eq!(
            CommandValidator::validate_and_resolve(&ws, "git", &["push".into()], None, None)
                .unwrap_err()
                .code,
            ErrorCode::PermissionDenied
        );
        assert_eq!(
            CommandValidator::validate_and_resolve(
                &ws,
                "node",
                &["-e".into(), "1+1".into()],
                None,
                None
            )
            .unwrap_err()
            .code,
            ErrorCode::PermissionDenied
        );

        // 2. Environment allowlist excludes provider secrets & ARPCODE_* vars
        std::env::set_var("ARPCODE_DUMMY_SECRET_TEST", "sk-ant-should-not-leak");
        let filtered_env = ProcessEnvironmentPolicy::build_filtered_env();
        assert!(!filtered_env.contains_key("ARPCODE_DUMMY_SECRET_TEST"));
        assert!(!filtered_env.contains_key("OPENAI_API_KEY"));
        std::env::remove_var("ARPCODE_DUMMY_SECRET_TEST");

        // 3. TurnManager + FakeProvider end-to-end command proposal, approval, execution, failure & timeout
        let (storage, _) = StorageService::open_and_initialize(dir.path().join("cmd.db")).unwrap();
        let projects = ProjectService::new(storage.clone()).unwrap();
        let opened = projects.open_project(&ws.to_string_lossy()).unwrap();
        let sessions = SessionService::new(storage.clone());

        let http = crate::providers::transport::ProviderHttpClient::new().unwrap();
        let adapters: Vec<Arc<dyn ChatProvider>> = vec![
            Arc::new(crate::providers::AnthropicProvider::new(http.clone())),
            Arc::new(crate::providers::OpenRouterProvider::new(http.clone())),
            Arc::new(crate::providers::OpenAIProvider::new(http.clone())),
            Arc::new(crate::providers::GeminiProvider::new(http)),
            Arc::new(FakeProvider::new()),
        ];
        let creds: Arc<dyn crate::credentials::CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredentialStore::default());
        let providers = ProviderManager::new(storage.clone(), creds, adapters).unwrap();
        let turns = TurnManager::new(
            sessions.clone(),
            providers,
            projects.clone(),
            CancellationToken::new(),
        );
        #[derive(Default)]
        struct NoopSink;
        impl SessionEventSink for NoopSink {
            fn emit_json(&self, _envelope: EventEnvelope<serde_json::Value>) {}
        }
        let sink: Arc<dyn SessionEventSink> = Arc::new(NoopSink);

        // Plan mode strictly denies run_command
        let plan_sess = sessions
            .create_session(
                &opened.project.id,
                AgentMode::Plan,
                ProviderId::Fake,
                "fake-deterministic-v1",
                None,
            )
            .unwrap();
        turns
            .start_turn(
                plan_sess.session.id.clone(),
                "agent verify command".into(),
                vec![],
                Some(AgentMode::Plan),
                None,
                None,
                None,
                sink.clone(),
            )
            .await
            .unwrap();
        wait_until_idle(&turns, &plan_sess.session.id).await;
        let plan_cmds = turns.list_session_commands(&plan_sess.session.id).unwrap();
        assert!(plan_cmds.is_empty());

        // Build mode proposes node --version -> Approve & Run -> real execution via Windows Job Object
        let build_sess = sessions
            .create_session(
                &opened.project.id,
                AgentMode::Build,
                ProviderId::Fake,
                "fake-deterministic-v1",
                None,
            )
            .unwrap();
        turns
            .start_turn(
                build_sess.session.id.clone(),
                "agent verify command".into(),
                vec![],
                Some(AgentMode::Build),
                None,
                None,
                None,
                sink.clone(),
            )
            .await
            .unwrap();
        wait_until_idle(&turns, &build_sess.session.id).await;

        let cmds = turns.list_session_commands(&build_sess.session.id).unwrap();
        assert_eq!(cmds.len(), 1);
        let cmd_rec = &cmds[0];
        assert_eq!(cmd_rec.status, ToolStatus::AwaitingApproval);
        let approval = cmd_rec.approval.as_ref().unwrap();

        // Wrong action_hash must fail
        assert_eq!(
            turns
                .resolve_command_approval(
                    &approval.id,
                    "wrong-hash",
                    ApprovalDecision::Approve,
                    &sink
                )
                .await
                .unwrap_err()
                .code,
            ErrorCode::StaleApproval
        );

        // Valid approval executes node --version cleanly
        let executed = turns
            .resolve_command_approval(
                &approval.id,
                &approval.action_hash,
                ApprovalDecision::Approve,
                &sink,
            )
            .await
            .unwrap();
        assert_eq!(executed.status, ToolStatus::Succeeded);
        assert_eq!(executed.exit_code, Some(0));
        assert!(executed.stdout_excerpt.trim().starts_with('v'));

        // Replay must fail
        assert_eq!(
            turns
                .resolve_command_approval(
                    &approval.id,
                    &approval.action_hash,
                    ApprovalDecision::Approve,
                    &sink
                )
                .await
                .unwrap_err()
                .code,
            ErrorCode::StaleApproval
        );

        // Timeout & Job Object termination test using a slow Node script inside workspace
        std::fs::write(ws.join("package.json"), "{\"type\":\"commonjs\"}\n").unwrap();
        std::fs::write(
            ws.join("slow_test.js"),
            "setTimeout(() => console.log('never'), 10000);\n",
        )
        .unwrap();
        let slow_turn = sessions.get_session(&build_sess.session.id).unwrap().turns[0]
            .id
            .clone();
        let slow_prop = crate::process::ProcessManager::propose_command(
            &storage,
            &opened.project.id,
            &build_sess.session.id,
            &slow_turn,
            &ws,
            AgentMode::Build,
            "node",
            &["slow_test.js".into()],
            None,
            Some(1000),
        )
        .unwrap();
        let slow_app = slow_prop.approval.unwrap();
        let timed_out = turns
            .resolve_command_approval(
                &slow_app.id,
                &slow_app.action_hash,
                ApprovalDecision::Approve,
                &sink,
            )
            .await
            .unwrap();
        assert_eq!(timed_out.status, ToolStatus::Failed);
        assert_eq!(
            timed_out.error_code.as_deref(),
            Some("timeout"),
            "stderr={} stdout={}",
            timed_out.stderr_excerpt,
            timed_out.stdout_excerpt
        );
    }
}
