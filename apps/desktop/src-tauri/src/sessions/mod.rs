use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::{AgentMode, ProviderId, SessionStatus, TurnStatus};
use crate::errors::{AppError, ErrorCode};
use crate::events::now_rfc3339;
use crate::security::validate_non_empty_trimmed;
use crate::storage::StorageService;

/// Maximum characters allowed in a derived or user-renamed session title.
pub const MAX_SESSION_TITLE_LEN: usize = 80;
/// Maximum characters accepted in a single user prompt message.
pub const MAX_PROMPT_LEN: usize = 64_000;
/// Maximum persisted assistant message bytes per turn (2 MiB safety bound).
pub const MAX_ASSISTANT_MESSAGE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MessagePart {
    Text { text: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct MessageRecord {
    pub id: String,
    pub session_id: String,
    pub turn_id: Option<String>,
    pub role: String,
    pub sequence: u64,
    pub parts: Vec<MessagePart>,
    pub occurred_at: String,
}

impl MessageRecord {
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                MessagePart::Text { text } => out.push_str(text),
            }
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct TurnRecord {
    pub id: String,
    pub session_id: String,
    pub mode: AgentMode,
    pub provider_id: ProviderId,
    pub model_id: String,
    pub status: TurnStatus,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub cancel_reason: Option<String>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub usage_is_estimated: bool,
    pub error_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct SessionSummary {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub title: String,
    pub mode: AgentMode,
    pub provider_id: ProviderId,
    pub model_id: String,
    pub status: SessionStatus,
    pub message_count: u64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct SessionSummaryRecord {
    pub id: String,
    pub session_id: String,
    pub source_turn_id: Option<String>,
    pub summary_text: String,
    pub covered_until_sequence: u64,
    pub provider_id: Option<ProviderId>,
    pub model_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct SessionSnapshot {
    pub session: SessionSummary,
    pub messages: Vec<MessageRecord>,
    pub turns: Vec<TurnRecord>,
    pub latest_summary: Option<SessionSummaryRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct SessionListResponse {
    pub sessions: Vec<SessionSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct SessionDeleteResponse {
    pub session_id: String,
    pub deleted: bool,
}

#[derive(Debug, Clone)]
pub struct PreparedTurnPersistence {
    pub session: SessionSummary,
    pub user_message: MessageRecord,
    pub assistant_message: MessageRecord,
    pub turn: TurnRecord,
    pub prior_messages: Vec<MessageRecord>,
}

pub fn agent_mode_to_db(mode: AgentMode) -> &'static str {
    match mode {
        AgentMode::Plan => "plan",
        AgentMode::Build => "build",
    }
}

pub fn agent_mode_from_db(raw: &str) -> Result<AgentMode, AppError> {
    match raw {
        "plan" => Ok(AgentMode::Plan),
        "build" => Ok(AgentMode::Build),
        other => Err(AppError::storage(format!(
            "Invalid agent mode in DB: {other}"
        ))),
    }
}

pub fn session_status_to_db(status: SessionStatus) -> &'static str {
    match status {
        SessionStatus::Ready => "ready",
        SessionStatus::Working => "working",
        SessionStatus::NeedsApproval => "needs_approval",
        SessionStatus::Interrupted => "interrupted",
        SessionStatus::Failed => "failed",
    }
}

pub fn session_status_from_db(raw: &str) -> Result<SessionStatus, AppError> {
    match raw {
        "ready" => Ok(SessionStatus::Ready),
        "working" => Ok(SessionStatus::Working),
        "needs_approval" => Ok(SessionStatus::NeedsApproval),
        "interrupted" => Ok(SessionStatus::Interrupted),
        "failed" => Ok(SessionStatus::Failed),
        other => Err(AppError::storage(format!(
            "Invalid session status in DB: {other}"
        ))),
    }
}

pub fn turn_status_to_db(status: TurnStatus) -> &'static str {
    match status {
        TurnStatus::Created => "created",
        TurnStatus::Validating => "validating",
        TurnStatus::Streaming => "streaming",
        TurnStatus::ToolPending => "tool_pending",
        TurnStatus::ToolRunning => "tool_running",
        TurnStatus::WaitingApproval => "waiting_approval",
        TurnStatus::Completed => "completed",
        TurnStatus::Cancelled => "cancelled",
        TurnStatus::Interrupted => "interrupted",
        TurnStatus::Failed => "failed",
    }
}

pub fn turn_status_from_db(raw: &str) -> Result<TurnStatus, AppError> {
    match raw {
        "created" => Ok(TurnStatus::Created),
        "validating" => Ok(TurnStatus::Validating),
        "streaming" => Ok(TurnStatus::Streaming),
        "tool_pending" => Ok(TurnStatus::ToolPending),
        "tool_running" => Ok(TurnStatus::ToolRunning),
        "waiting_approval" => Ok(TurnStatus::WaitingApproval),
        "completed" => Ok(TurnStatus::Completed),
        "cancelled" => Ok(TurnStatus::Cancelled),
        "interrupted" => Ok(TurnStatus::Interrupted),
        "failed" => Ok(TurnStatus::Failed),
        other => Err(AppError::storage(format!(
            "Invalid turn status in DB: {other}"
        ))),
    }
}

pub fn provider_id_from_db(raw: &str) -> Result<ProviderId, AppError> {
    match raw {
        "fake" => Ok(ProviderId::Fake),
        "anthropic" => Ok(ProviderId::Anthropic),
        "openrouter" => Ok(ProviderId::Openrouter),
        "openai" => Ok(ProviderId::Openai),
        "google" => Ok(ProviderId::Google),
        other => Err(AppError::storage(format!(
            "Invalid provider_id in DB: {other}"
        ))),
    }
}

pub fn is_terminal_turn_status(status: TurnStatus) -> bool {
    matches!(
        status,
        TurnStatus::Completed
            | TurnStatus::Cancelled
            | TurnStatus::Interrupted
            | TurnStatus::Failed
    )
}

/// Derives a deterministic, clean, bounded session title from the first user prompt without
/// making any external AI request.
pub fn derive_session_title(prompt: &str) -> String {
    let single_line = prompt
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("New conversation");
    let collapsed: String = single_line.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return "New conversation".to_string();
    }
    let char_count = collapsed.chars().count();
    if char_count <= MAX_SESSION_TITLE_LEN {
        collapsed
    } else {
        let truncated: String = collapsed.chars().take(MAX_SESSION_TITLE_LEN - 1).collect();
        format!("{}…", truncated.trim_end())
    }
}

/// Manages session metadata, history persistence, workspace consistency, and message ordering
/// in SQLite. Never stores credentials and never calls provider APIs directly.
#[derive(Clone)]
pub struct SessionService {
    storage: StorageService,
}

impl SessionService {
    pub fn new(storage: StorageService) -> Self {
        Self { storage }
    }

    pub fn storage(&self) -> &StorageService {
        &self.storage
    }

    pub fn mark_session_status(
        &self,
        session_id: &str,
        status: SessionStatus,
    ) -> Result<(), AppError> {
        let now = now_rfc3339();
        self.storage.with_connection(|conn| {
            conn.execute(
                "UPDATE sessions SET status = ?1, updated_at = ?2 WHERE id = ?3",
                params![session_status_to_db(status), now, session_id],
            )?;
            Ok(())
        })
    }

    pub fn create_session(
        &self,
        project_id: &str,
        mode: AgentMode,
        provider_id: ProviderId,
        model_id: &str,
        optional_title: Option<&str>,
    ) -> Result<SessionSnapshot, AppError> {
        let valid_project_id = validate_non_empty_trimmed("project_id", project_id, 128)?;
        let valid_model_id = validate_non_empty_trimmed("model_id", model_id, 256)?;
        let title = match optional_title {
            Some(raw) if !raw.trim().is_empty() => derive_session_title(
                &validate_non_empty_trimmed("title", raw, MAX_SESSION_TITLE_LEN * 2)?,
            ),
            _ => "New conversation".to_string(),
        };

        let session_id = Uuid::new_v4().to_string();
        let now = now_rfc3339();

        let project_name = self.storage.with_connection(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| AppError::storage(format!("Failed to begin session create tx: {e}")))?;

            let project_name: String = tx
                .query_row(
                    "SELECT display_name FROM projects WHERE id = ?1",
                    params![valid_project_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| AppError::storage(format!("Failed to verify project: {e}")))?
                .ok_or_else(|| {
                    AppError::new(
                        ErrorCode::NotFound,
                        "Selected workspace project was not found. Reopen the folder and try again.",
                        false,
                    )
                })?;

            tx.execute(
                "INSERT INTO sessions (
                    id, project_id, title, mode, provider_id, model_id,
                    status, context_refs_json, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'ready', '[]', ?7, ?7)",
                params![
                    session_id,
                    valid_project_id,
                    title,
                    agent_mode_to_db(mode),
                    provider_id.as_str(),
                    valid_model_id,
                    now,
                ],
            )
            .map_err(|e| AppError::storage(format!("Failed to insert session: {e}")))?;

            tx.commit()
                .map_err(|e| AppError::storage(format!("Failed to commit session create tx: {e}")))?;

            Ok(project_name)
        })?;

        Ok(SessionSnapshot {
            session: SessionSummary {
                id: session_id,
                project_id: valid_project_id,
                project_name,
                title,
                mode,
                provider_id,
                model_id: valid_model_id,
                status: SessionStatus::Ready,
                message_count: 0,
                created_at: now.clone(),
                updated_at: now,
            },
            messages: Vec::new(),
            turns: Vec::new(),
            latest_summary: None,
        })
    }

    pub fn list_sessions(
        &self,
        project_id: Option<&str>,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> Result<Vec<SessionSummary>, AppError> {
        let effective_limit = limit.unwrap_or(100).clamp(1, 500) as i64;
        let effective_offset = offset.unwrap_or(0) as i64;
        let project_filter = project_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        self.storage.with_connection(|conn| {
            let mut sql = String::from(
                "SELECT s.id, s.project_id, p.display_name, s.title, s.mode, s.provider_id,
                        s.model_id, s.status,
                        (SELECT COUNT(*) FROM messages m WHERE m.session_id = s.id) AS msg_count,
                        s.created_at, s.updated_at
                 FROM sessions s
                 INNER JOIN projects p ON p.id = s.project_id",
            );
            if project_filter.is_some() {
                sql.push_str(" WHERE s.project_id = ?1");
                sql.push_str(" ORDER BY s.updated_at DESC, s.id DESC LIMIT ?2 OFFSET ?3");
            } else {
                sql.push_str(" ORDER BY s.updated_at DESC, s.id DESC LIMIT ?1 OFFSET ?2");
            }

            let mut stmt = conn.prepare(&sql).map_err(|e| {
                AppError::storage(format!("Failed to prepare session list query: {e}"))
            })?;

            type RawSessionRow = (
                String,
                String,
                String,
                String,
                String,
                String,
                String,
                String,
                i64,
                String,
                String,
            );
            let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<RawSessionRow> {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                ))
            };

            let raw_rows = if let Some(pid) = project_filter {
                stmt.query_map(params![pid, effective_limit, effective_offset], map_row)
                    .map_err(|e| AppError::storage(format!("Failed to list sessions: {e}")))?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| AppError::storage(format!("Failed to decode session row: {e}")))?
            } else {
                stmt.query_map(params![effective_limit, effective_offset], map_row)
                    .map_err(|e| AppError::storage(format!("Failed to list sessions: {e}")))?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| AppError::storage(format!("Failed to decode session row: {e}")))?
            };

            let mut out = Vec::with_capacity(raw_rows.len());
            for row in raw_rows {
                out.push(SessionSummary {
                    id: row.0,
                    project_id: row.1,
                    project_name: row.2,
                    title: row.3,
                    mode: agent_mode_from_db(&row.4)?,
                    provider_id: provider_id_from_db(&row.5)?,
                    model_id: row.6,
                    status: session_status_from_db(&row.7)?,
                    message_count: row.8.max(0) as u64,
                    created_at: row.9,
                    updated_at: row.10,
                });
            }
            Ok(out)
        })
    }

    pub fn get_session(&self, session_id: &str) -> Result<SessionSnapshot, AppError> {
        let valid_id = validate_non_empty_trimmed("session_id", session_id, 128)?;
        self.storage.with_connection(|conn| {
            let session = load_session_summary_conn(conn, &valid_id)?;
            let messages = load_messages_conn(conn, &valid_id)?;
            let turns = load_turns_conn(conn, &valid_id)?;
            let latest_summary = load_latest_summary_conn(conn, &valid_id)?;
            Ok(SessionSnapshot {
                session,
                messages,
                turns,
                latest_summary,
            })
        })
    }

    pub fn rename_session(
        &self,
        session_id: &str,
        title: &str,
    ) -> Result<SessionSummary, AppError> {
        let valid_id = validate_non_empty_trimmed("session_id", session_id, 128)?;
        let valid_title = validate_non_empty_trimmed("title", title, MAX_SESSION_TITLE_LEN)?;
        let now = now_rfc3339();

        self.storage.with_connection(|conn| {
            let changed = conn
                .execute(
                    "UPDATE sessions SET title = ?2, updated_at = ?3 WHERE id = ?1",
                    params![valid_id, valid_title, now],
                )
                .map_err(|e| AppError::storage(format!("Failed to rename session: {e}")))?;
            if changed == 0 {
                return Err(AppError::new(
                    ErrorCode::NotFound,
                    "Session was not found.",
                    false,
                ));
            }
            load_session_summary_conn(conn, &valid_id)
        })
    }

    pub fn delete_session(&self, session_id: &str) -> Result<SessionDeleteResponse, AppError> {
        let valid_id = validate_non_empty_trimmed("session_id", session_id, 128)?;
        self.storage.with_connection(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| {
                    AppError::storage(format!("Failed to begin session delete tx: {e}"))
                })?;
            let deleted = tx
                .execute("DELETE FROM sessions WHERE id = ?1", params![valid_id])
                .map_err(|e| AppError::storage(format!("Failed to delete session: {e}")))?;
            if deleted == 0 {
                return Err(AppError::new(
                    ErrorCode::NotFound,
                    "Session was not found.",
                    false,
                ));
            }
            tx.commit().map_err(|e| {
                AppError::storage(format!("Failed to commit session delete tx: {e}"))
            })?;
            Ok(SessionDeleteResponse {
                session_id: valid_id,
                deleted: true,
            })
        })
    }

    pub fn set_mode(&self, session_id: &str, mode: AgentMode) -> Result<SessionSummary, AppError> {
        let valid_id = validate_non_empty_trimmed("session_id", session_id, 128)?;
        let now = now_rfc3339();
        self.storage.with_connection(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| AppError::storage(format!("Failed to begin set_mode tx: {e}")))?;

            let active_turns: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM turns
                     WHERE session_id = ?1
                       AND status IN ('created', 'validating', 'streaming', 'tool_pending', 'tool_running', 'waiting_approval')",
                    params![valid_id],
                    |r| r.get(0),
                )
                .map_err(|e| AppError::storage(format!("Failed to check active turns: {e}")))?;

            if active_turns > 0 {
                return Err(AppError::new(
                    ErrorCode::PermissionDenied,
                    "Cannot change session mode while a turn is active. Stop generation first.",
                    false,
                ));
            }

            let changed = tx
                .execute(
                    "UPDATE sessions SET mode = ?2, updated_at = ?3 WHERE id = ?1",
                    params![valid_id, agent_mode_to_db(mode), now],
                )
                .map_err(|e| AppError::storage(format!("Failed to update session mode: {e}")))?;
            if changed == 0 {
                return Err(AppError::new(
                    ErrorCode::NotFound,
                    "Session was not found.",
                    false,
                ));
            }
            tx.commit()
                .map_err(|e| AppError::storage(format!("Failed to commit set_mode tx: {e}")))?;
            load_session_summary_conn(conn, &valid_id)
        })
    }

    pub fn set_model(
        &self,
        session_id: &str,
        provider_id: ProviderId,
        model_id: &str,
    ) -> Result<SessionSummary, AppError> {
        let valid_id = validate_non_empty_trimmed("session_id", session_id, 128)?;
        let valid_model = validate_non_empty_trimmed("model_id", model_id, 256)?;
        let now = now_rfc3339();
        self.storage.with_connection(|conn| {
            let changed = conn
                .execute(
                    "UPDATE sessions SET provider_id = ?2, model_id = ?3, updated_at = ?4 WHERE id = ?1",
                    params![valid_id, provider_id.as_str(), valid_model, now],
                )
                .map_err(|e| AppError::storage(format!("Failed to update session model: {e}")))?;
            if changed == 0 {
                return Err(AppError::new(
                    ErrorCode::NotFound,
                    "Session was not found.",
                    false,
                ));
            }
            load_session_summary_conn(conn, &valid_id)
        })
    }

    /// Atomically validates the session has no active turn, auto-derives a title if this is the
    /// first message, persists the user message, placeholder assistant message, and turn record.
    pub fn begin_turn_transaction(
        &self,
        session_id: &str,
        prompt_text: &str,
        mode: AgentMode,
        provider_id: ProviderId,
        model_id: &str,
    ) -> Result<PreparedTurnPersistence, AppError> {
        let valid_id = validate_non_empty_trimmed("session_id", session_id, 128)?;
        let valid_prompt = validate_non_empty_trimmed("text", prompt_text, MAX_PROMPT_LEN)?;
        let valid_model = validate_non_empty_trimmed("model_id", model_id, 256)?;

        let turn_id = Uuid::new_v4().to_string();
        let user_msg_id = Uuid::new_v4().to_string();
        let assistant_msg_id = Uuid::new_v4().to_string();
        let now = now_rfc3339();

        self.storage.with_connection(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| AppError::storage(format!("Failed to begin turn tx: {e}")))?;

            let current_session = load_session_summary_conn(&tx, &valid_id)?;

            let active_turns: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM turns
                     WHERE session_id = ?1
                       AND status IN ('created', 'validating', 'streaming', 'tool_pending', 'tool_running', 'waiting_approval')",
                    params![valid_id],
                    |r| r.get(0),
                )
                .map_err(|e| AppError::storage(format!("Failed to check active turn state: {e}")))?;

            if active_turns > 0 {
                return Err(AppError::invalid_input(
                    "A response is already running for this session. Stop it before sending another message.",
                ));
            }

            let prior_messages = load_messages_conn(&tx, &valid_id)?;
            let next_seq: u64 = prior_messages
                .last()
                .map(|m| m.sequence + 1)
                .unwrap_or(0);

            let should_auto_title = prior_messages.is_empty()
                && (current_session.title.is_empty() || current_session.title == "New conversation");
            let updated_title = if should_auto_title {
                derive_session_title(&valid_prompt)
            } else {
                current_session.title.clone()
            };

            tx.execute(
                "UPDATE sessions
                 SET title = ?2,
                     mode = ?3,
                     provider_id = ?4,
                     model_id = ?5,
                     status = 'working',
                     updated_at = ?6
                 WHERE id = ?1",
                params![
                    valid_id,
                    updated_title,
                    agent_mode_to_db(mode),
                    provider_id.as_str(),
                    valid_model,
                    now,
                ],
            )
            .map_err(|e| AppError::storage(format!("Failed to update session on turn start: {e}")))?;

            tx.execute(
                "INSERT INTO turns (
                    id, session_id, mode, provider_id, model_id, status, started_at, usage_is_estimated
                ) VALUES (?1, ?2, ?3, ?4, ?5, 'created', ?6, 0)",
                params![
                    turn_id,
                    valid_id,
                    agent_mode_to_db(mode),
                    provider_id.as_str(),
                    valid_model,
                    now,
                ],
            )
            .map_err(|e| AppError::storage(format!("Failed to insert turn: {e}")))?;

            let user_parts = vec![MessagePart::Text {
                text: valid_prompt.clone(),
            }];
            let user_parts_json = serde_json::to_string(&user_parts).map_err(|e| {
                AppError::internal(format!("Failed to serialize user message parts: {e}"))
            })?;
            tx.execute(
                "INSERT INTO messages (id, session_id, turn_id, role, sequence, parts_json, occurred_at)
                 VALUES (?1, ?2, ?3, 'user', ?4, ?5, ?6)",
                params![
                    user_msg_id,
                    valid_id,
                    turn_id,
                    next_seq as i64,
                    user_parts_json,
                    now,
                ],
            )
            .map_err(|e| AppError::storage(format!("Failed to persist user message: {e}")))?;

            let assistant_parts = vec![MessagePart::Text {
                text: String::new(),
            }];
            let assistant_parts_json = serde_json::to_string(&assistant_parts).map_err(|e| {
                AppError::internal(format!("Failed to serialize assistant placeholder: {e}"))
            })?;
            tx.execute(
                "INSERT INTO messages (id, session_id, turn_id, role, sequence, parts_json, occurred_at)
                 VALUES (?1, ?2, ?3, 'assistant', ?4, ?5, ?6)",
                params![
                    assistant_msg_id,
                    valid_id,
                    turn_id,
                    (next_seq + 1) as i64,
                    assistant_parts_json,
                    now,
                ],
            )
            .map_err(|e| AppError::storage(format!("Failed to persist assistant message placeholder: {e}")))?;

            let session = load_session_summary_conn(&tx, &valid_id)?;

            tx.commit()
                .map_err(|e| AppError::storage(format!("Failed to commit turn start tx: {e}")))?;

            Ok(PreparedTurnPersistence {
                session,
                user_message: MessageRecord {
                    id: user_msg_id,
                    session_id: valid_id.clone(),
                    turn_id: Some(turn_id.clone()),
                    role: "user".to_string(),
                    sequence: next_seq,
                    parts: user_parts,
                    occurred_at: now.clone(),
                },
                assistant_message: MessageRecord {
                    id: assistant_msg_id,
                    session_id: valid_id.clone(),
                    turn_id: Some(turn_id.clone()),
                    role: "assistant".to_string(),
                    sequence: next_seq + 1,
                    parts: assistant_parts,
                    occurred_at: now.clone(),
                },
                turn: TurnRecord {
                    id: turn_id,
                    session_id: valid_id,
                    mode,
                    provider_id,
                    model_id: valid_model,
                    status: TurnStatus::Created,
                    started_at: now,
                    ended_at: None,
                    cancel_reason: None,
                    input_tokens: None,
                    output_tokens: None,
                    usage_is_estimated: false,
                    error_code: None,
                },
                prior_messages,
            })
        })
    }

    /// Updates a non-terminal turn status (e.g. `validating` -> `streaming`).
    pub fn mark_turn_status(&self, turn_id: &str, status: TurnStatus) -> Result<(), AppError> {
        self.storage.with_connection(|conn| {
            conn.execute(
                "UPDATE turns SET status = ?2
                 WHERE id = ?1 AND status NOT IN ('completed', 'cancelled', 'interrupted', 'failed')",
                params![turn_id, turn_status_to_db(status)],
            )
            .map_err(|e| AppError::storage(format!("Failed to update turn status: {e}")))?;
            Ok(())
        })
    }

    /// Bounded checkpoint write updating partial assistant output in SQLite without per-token transactions.
    pub fn checkpoint_assistant_text(
        &self,
        session_id: &str,
        message_id: &str,
        text: &str,
    ) -> Result<(), AppError> {
        let parts_json = serde_json::to_string(&vec![MessagePart::Text {
            text: text.to_string(),
        }])
        .map_err(|e| {
            AppError::internal(format!("Failed to serialize assistant checkpoint: {e}"))
        })?;
        let now = now_rfc3339();

        self.storage.with_connection(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| AppError::storage(format!("Failed to begin checkpoint tx: {e}")))?;
            tx.execute(
                "UPDATE messages SET parts_json = ?2 WHERE id = ?1 AND session_id = ?3",
                params![message_id, parts_json, session_id],
            )
            .map_err(|e| {
                AppError::storage(format!("Failed to checkpoint assistant message: {e}"))
            })?;
            tx.execute(
                "UPDATE sessions SET updated_at = ?2 WHERE id = ?1",
                params![session_id, now],
            )
            .map_err(|e| AppError::storage(format!("Failed to touch session updated_at: {e}")))?;
            tx.commit()
                .map_err(|e| AppError::storage(format!("Failed to commit checkpoint tx: {e}")))?;
            Ok(())
        })
    }

    /// Atomically flushes final assistant text, usage metadata, turn terminal status, and session status.
    /// Terminal transitions are idempotent: once terminal, subsequent attempts return `Ok(false)`.
    #[allow(clippy::too_many_arguments)]
    pub fn finalize_turn(
        &self,
        session_id: &str,
        turn_id: &str,
        message_id: &str,
        final_text: &str,
        turn_status: TurnStatus,
        session_status: SessionStatus,
        input_tokens: Option<u64>,
        output_tokens: Option<u64>,
        usage_is_estimated: bool,
        cancel_reason: Option<&str>,
        error_code: Option<&str>,
    ) -> Result<bool, AppError> {
        if !is_terminal_turn_status(turn_status) {
            return Err(AppError::internal(
                "finalize_turn called with non-terminal TurnStatus",
            ));
        }

        let parts_json = serde_json::to_string(&vec![MessagePart::Text {
            text: final_text.to_string(),
        }])
        .map_err(|e| AppError::internal(format!("Failed to serialize final message parts: {e}")))?;
        let now = now_rfc3339();

        self.storage.with_connection(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| AppError::storage(format!("Failed to begin finalize_turn tx: {e}")))?;

            let current_status: Option<String> = tx
                .query_row(
                    "SELECT status FROM turns WHERE id = ?1 AND session_id = ?2",
                    params![turn_id, session_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| AppError::storage(format!("Failed to read turn status: {e}")))?;

            let Some(status_raw) = current_status else {
                return Ok(false);
            };
            if is_terminal_turn_status(turn_status_from_db(&status_raw)?) {
                return Ok(false);
            }

            tx.execute(
                "UPDATE messages SET parts_json = ?2 WHERE id = ?1 AND session_id = ?3",
                params![message_id, parts_json, session_id],
            )
            .map_err(|e| AppError::storage(format!("Failed to flush final assistant text: {e}")))?;

            tx.execute(
                "UPDATE turns
                 SET status = ?2,
                     ended_at = ?3,
                     cancel_reason = ?4,
                     input_tokens = ?5,
                     output_tokens = ?6,
                     usage_is_estimated = ?7,
                     error_code = ?8
                 WHERE id = ?1",
                params![
                    turn_id,
                    turn_status_to_db(turn_status),
                    now,
                    cancel_reason,
                    input_tokens.map(|n| n as i64),
                    output_tokens.map(|n| n as i64),
                    if usage_is_estimated { 1 } else { 0 },
                    error_code,
                ],
            )
            .map_err(|e| AppError::storage(format!("Failed to finalize turn row: {e}")))?;

            tx.execute(
                "UPDATE sessions SET status = ?2, updated_at = ?3 WHERE id = ?1",
                params![session_id, session_status_to_db(session_status), now],
            )
            .map_err(|e| AppError::storage(format!("Failed to update session status: {e}")))?;

            tx.commit().map_err(|e| {
                AppError::storage(format!("Failed to commit finalize_turn tx: {e}"))
            })?;

            Ok(true)
        })
    }

    pub fn get_turn_status(&self, session_id: &str, turn_id: &str) -> Result<TurnStatus, AppError> {
        self.storage.with_connection(|conn| {
            let raw: Option<String> = conn
                .query_row(
                    "SELECT status FROM turns WHERE id = ?1 AND session_id = ?2",
                    params![turn_id, session_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| AppError::storage(format!("Failed to query turn status: {e}")))?;
            match raw {
                Some(s) => turn_status_from_db(&s),
                None => Err(AppError::new(
                    ErrorCode::NotFound,
                    "Turn was not found for this session.",
                    false,
                )),
            }
        })
    }

    /// Non-destructively persists a `/compact` summary record into `session_summaries`
    /// without deleting or modifying any rows in `messages` or `turns`.
    pub fn save_compaction_summary(
        &self,
        session_id: &str,
        source_turn_id: Option<&str>,
        summary_text: &str,
        covered_until_sequence: u64,
        provider_id: ProviderId,
        model_id: &str,
    ) -> Result<SessionSummaryRecord, AppError> {
        let valid_id = validate_non_empty_trimmed("session_id", session_id, 128)?;
        let valid_summary = validate_non_empty_trimmed("summary_text", summary_text, 64_000)?;
        let valid_model = validate_non_empty_trimmed("model_id", model_id, 256)?;
        let summary_id = Uuid::new_v4().to_string();
        let now = now_rfc3339();

        self.storage.with_connection(|conn| {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| AppError::storage(format!("Failed to begin compact tx: {e}")))?;

            let _ = load_session_summary_conn(&tx, &valid_id)?;

            tx.execute(
                "INSERT INTO session_summaries (
                    id, session_id, source_turn_id, summary_text, covered_until_sequence,
                    provider_id, model_id, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    summary_id,
                    valid_id,
                    source_turn_id,
                    valid_summary,
                    covered_until_sequence as i64,
                    provider_id.as_str(),
                    valid_model,
                    now,
                ],
            )
            .map_err(|e| AppError::storage(format!("Failed to persist session summary: {e}")))?;

            tx.execute(
                "UPDATE sessions SET updated_at = ?2 WHERE id = ?1",
                params![valid_id, now],
            )
            .map_err(|e| AppError::storage(format!("Failed to touch session updated_at: {e}")))?;

            tx.commit()
                .map_err(|e| AppError::storage(format!("Failed to commit compact tx: {e}")))?;

            Ok(SessionSummaryRecord {
                id: summary_id,
                session_id: valid_id,
                source_turn_id: source_turn_id.map(ToOwned::to_owned),
                summary_text: valid_summary,
                covered_until_sequence,
                provider_id: Some(provider_id),
                model_id: Some(valid_model),
                created_at: now,
            })
        })
    }
}

fn load_session_summary_conn(
    conn: &rusqlite::Connection,
    session_id: &str,
) -> Result<SessionSummary, AppError> {
    let row = conn
        .query_row(
            "SELECT s.id, s.project_id, p.display_name, s.title, s.mode, s.provider_id,
                    s.model_id, s.status,
                    (SELECT COUNT(*) FROM messages m WHERE m.session_id = s.id) AS msg_count,
                    s.created_at, s.updated_at
             FROM sessions s
             INNER JOIN projects p ON p.id = s.project_id
             WHERE s.id = ?1",
            params![session_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, i64>(8)?,
                    r.get::<_, String>(9)?,
                    r.get::<_, String>(10)?,
                ))
            },
        )
        .optional()
        .map_err(|e| AppError::storage(format!("Failed to load session summary: {e}")))?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Session was not found.", false))?;

    Ok(SessionSummary {
        id: row.0,
        project_id: row.1,
        project_name: row.2,
        title: row.3,
        mode: agent_mode_from_db(&row.4)?,
        provider_id: provider_id_from_db(&row.5)?,
        model_id: row.6,
        status: session_status_from_db(&row.7)?,
        message_count: row.8.max(0) as u64,
        created_at: row.9,
        updated_at: row.10,
    })
}

fn load_messages_conn(
    conn: &rusqlite::Connection,
    session_id: &str,
) -> Result<Vec<MessageRecord>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, turn_id, role, sequence, parts_json, occurred_at
             FROM messages
             WHERE session_id = ?1
             ORDER BY sequence ASC",
        )
        .map_err(|e| AppError::storage(format!("Failed to prepare message query: {e}")))?;

    let raw = stmt
        .query_map(params![session_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
            ))
        })
        .map_err(|e| AppError::storage(format!("Failed to load messages: {e}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| AppError::storage(format!("Failed to decode message row: {e}")))?;

    let mut out = Vec::with_capacity(raw.len());
    for row in raw {
        let parts: Vec<MessagePart> = serde_json::from_str(&row.5)
            .map_err(|e| AppError::storage(format!("Failed to parse message parts JSON: {e}")))?;
        out.push(MessageRecord {
            id: row.0,
            session_id: row.1,
            turn_id: row.2,
            role: row.3,
            sequence: row.4.max(0) as u64,
            parts,
            occurred_at: row.6,
        });
    }
    Ok(out)
}

fn load_turns_conn(
    conn: &rusqlite::Connection,
    session_id: &str,
) -> Result<Vec<TurnRecord>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, session_id, mode, provider_id, model_id, status, started_at, ended_at,
                    cancel_reason, input_tokens, output_tokens, usage_is_estimated, error_code
             FROM turns
             WHERE session_id = ?1
             ORDER BY started_at ASC, id ASC",
        )
        .map_err(|e| AppError::storage(format!("Failed to prepare turn query: {e}")))?;

    let raw = stmt
        .query_map(params![session_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, Option<i64>>(9)?,
                r.get::<_, Option<i64>>(10)?,
                r.get::<_, i64>(11)? != 0,
                r.get::<_, Option<String>>(12)?,
            ))
        })
        .map_err(|e| AppError::storage(format!("Failed to load turns: {e}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| AppError::storage(format!("Failed to decode turn row: {e}")))?;

    let mut out = Vec::with_capacity(raw.len());
    for row in raw {
        out.push(TurnRecord {
            id: row.0,
            session_id: row.1,
            mode: agent_mode_from_db(&row.2)?,
            provider_id: provider_id_from_db(&row.3)?,
            model_id: row.4,
            status: turn_status_from_db(&row.5)?,
            started_at: row.6,
            ended_at: row.7,
            cancel_reason: row.8,
            input_tokens: row.9.and_then(|n| u64::try_from(n).ok()),
            output_tokens: row.10.and_then(|n| u64::try_from(n).ok()),
            usage_is_estimated: row.11,
            error_code: row.12,
        });
    }
    Ok(out)
}

fn load_latest_summary_conn(
    conn: &rusqlite::Connection,
    session_id: &str,
) -> Result<Option<SessionSummaryRecord>, AppError> {
    let row = conn
        .query_row(
            "SELECT id, session_id, source_turn_id, summary_text, covered_until_sequence,
                    provider_id, model_id, created_at
             FROM session_summaries
             WHERE session_id = ?1
             ORDER BY created_at DESC
             LIMIT 1",
            params![session_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, String>(7)?,
                ))
            },
        )
        .optional()
        .map_err(|e| AppError::storage(format!("Failed to load latest summary: {e}")))?;

    match row {
        Some(r) => {
            let pid = match r.5 {
                Some(ref s) => Some(provider_id_from_db(s)?),
                None => None,
            };
            Ok(Some(SessionSummaryRecord {
                id: r.0,
                session_id: r.1,
                source_turn_id: r.2,
                summary_text: r.3,
                covered_until_sequence: r.4.max(0) as u64,
                provider_id: pid,
                model_id: r.6,
                created_at: r.7,
            }))
        }
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn setup_storage_and_project() -> (StorageService, SessionService, String) {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("sessions_test.db");
        let (storage, _) = StorageService::open_and_initialize(&db_path).unwrap();
        std::mem::forget(dir);
        storage
            .with_connection(|conn| {
                conn.execute(
                    "INSERT INTO projects (id, display_name, selected_path, canonical_path, created_at, last_opened_at)
                     VALUES ('proj-1', 'DemoRepo', 'C:/DemoRepo', 'C:/DemoRepo', '2026-12-29T00:00:00Z', '2026-12-29T00:00:00Z')",
                    [],
                )
                .unwrap();
                Ok(())
            })
            .unwrap();
        let service = SessionService::new(storage.clone());
        (storage, service, "proj-1".to_string())
    }

    #[test]
    fn derives_deterministic_bounded_titles() {
        assert_eq!(derive_session_title("   \n  "), "New conversation");
        assert_eq!(
            derive_session_title("  Fix   login bug\nmore details"),
            "Fix login bug"
        );
        let long = "word ".repeat(40);
        let title = derive_session_title(&long);
        assert!(title.chars().count() <= MAX_SESSION_TITLE_LEN);
        assert!(title.ends_with('…'));
    }

    #[test]
    fn session_crud_ordering_and_cascade_delete() {
        let (_storage, svc, project_id) = setup_storage_and_project();

        let s1 = svc
            .create_session(
                &project_id,
                AgentMode::Build,
                ProviderId::Fake,
                "fake-deterministic-v1",
                None,
            )
            .unwrap();
        assert_eq!(s1.session.title, "New conversation");
        assert_eq!(s1.session.status, SessionStatus::Ready);

        // Missing project rejected
        let missing_proj = svc.create_session(
            "missing",
            AgentMode::Plan,
            ProviderId::Fake,
            "fake-deterministic-v1",
            None,
        );
        assert_eq!(missing_proj.unwrap_err().code, ErrorCode::NotFound);

        let prepared = svc
            .begin_turn_transaction(
                &s1.session.id,
                "Explain Rust ownership briefly",
                AgentMode::Build,
                ProviderId::Fake,
                "fake-deterministic-v1",
            )
            .unwrap();
        assert_eq!(prepared.session.title, "Explain Rust ownership briefly");
        assert_eq!(prepared.user_message.sequence, 0);
        assert_eq!(prepared.assistant_message.sequence, 1);

        // Duplicate active turn blocked in backend
        let dup = svc.begin_turn_transaction(
            &s1.session.id,
            "Second concurrent prompt",
            AgentMode::Build,
            ProviderId::Fake,
            "fake-deterministic-v1",
        );
        assert!(dup.is_err());

        // Mode switch blocked while turn is active
        let mode_err = svc.set_mode(&s1.session.id, AgentMode::Plan);
        assert_eq!(mode_err.unwrap_err().code, ErrorCode::PermissionDenied);

        // Checkpoint partial response and finalize
        svc.checkpoint_assistant_text(&s1.session.id, &prepared.assistant_message.id, "Partial...")
            .unwrap();
        let finalized = svc
            .finalize_turn(
                &s1.session.id,
                &prepared.turn.id,
                &prepared.assistant_message.id,
                "Ownership ensures memory safety.",
                TurnStatus::Completed,
                SessionStatus::Ready,
                Some(12),
                Some(18),
                false,
                None,
                None,
            )
            .unwrap();
        assert!(finalized);

        // Duplicate finalize ignored safely (terminal state is final)
        let dup_finalize = svc
            .finalize_turn(
                &s1.session.id,
                &prepared.turn.id,
                &prepared.assistant_message.id,
                "Should not overwrite",
                TurnStatus::Cancelled,
                SessionStatus::Ready,
                None,
                None,
                false,
                Some("user_stop"),
                None,
            )
            .unwrap();
        assert!(!dup_finalize);

        let loaded = svc.get_session(&s1.session.id).unwrap();
        assert_eq!(loaded.messages.len(), 2);
        assert_eq!(
            loaded.messages[1].plain_text(),
            "Ownership ensures memory safety."
        );
        assert_eq!(loaded.turns[0].status, TurnStatus::Completed);
        assert_eq!(loaded.turns[0].input_tokens, Some(12));
        assert_eq!(loaded.turns[0].output_tokens, Some(18));

        // Rename & list
        let renamed = svc
            .rename_session(&s1.session.id, "Rust Ownership Notes")
            .unwrap();
        assert_eq!(renamed.title, "Rust Ownership Notes");
        let list = svc.list_sessions(Some(&project_id), None, None).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].message_count, 2);

        // Mode switch now permitted
        let updated_mode = svc.set_mode(&s1.session.id, AgentMode::Plan).unwrap();
        assert_eq!(updated_mode.mode, AgentMode::Plan);

        // Delete cascades cleanly
        let deleted = svc.delete_session(&s1.session.id).unwrap();
        assert!(deleted.deleted);
        assert_eq!(svc.list_sessions(None, None, None).unwrap().len(), 0);
        assert_eq!(
            svc.get_session(&s1.session.id).unwrap_err().code,
            ErrorCode::NotFound
        );
    }

    #[test]
    fn session_snapshot_matches_golden_fixture() {
        let golden = include_str!("../../../../../fixtures/contracts/session_snapshot.json");
        let parsed: SessionSnapshot =
            serde_json::from_str(golden).expect("valid session snapshot fixture");
        assert_eq!(parsed.session.id, "sess-001");
        assert_eq!(parsed.messages.len(), 2);
        assert_eq!(parsed.turns.len(), 1);
        assert_eq!(parsed.turns[0].status, TurnStatus::Completed);
        assert_eq!(parsed.turns[0].input_tokens, Some(24));
    }
}
