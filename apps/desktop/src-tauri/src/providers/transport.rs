use std::time::Duration;

use reqwest::header::HeaderMap;
use reqwest::{redirect, Client, Response, StatusCode};
use tokio_util::sync::CancellationToken;

use crate::credentials::SecretString;
use crate::domain::ProviderId;
use crate::errors::{AppError, ErrorCode};
use crate::security::redact_sensitive;

use super::ProviderConnectionState;

const CONNECT_TIMEOUT_SECS: u64 = 15;
pub const DEFAULT_HTTP_TIMEOUT_MS: u64 = 30_000;
pub const DEFAULT_STREAM_TIMEOUT_MS: u64 = 120_000;
const MAX_JSON_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
const MAX_ERROR_BODY_BYTES: usize = 16 * 1024;

pub fn require_secret(
    provider: ProviderId,
    secret: Option<&SecretString>,
) -> Result<&SecretString, AppError> {
    secret.ok_or_else(|| {
        AppError::new(
            ErrorCode::MissingCredential,
            format!("{} API key is not configured", provider.as_str()),
            false,
        )
    })
}

/// Normalized HTTP error context keeping connection state distinct without leaking headers or keys.
#[derive(Debug, Clone)]
pub struct ClassifiedProviderError {
    pub error: AppError,
    pub connection_state: ProviderConnectionState,
}

/// Hardened HTTP client wrapper enforcing HTTPS, disabled redirects (prevents auth header
/// forwarding), connect/request timeouts, bounded JSON reads, cancellation, and redacted errors.
#[derive(Clone)]
pub struct ProviderHttpClient {
    client: Client,
    #[cfg(test)]
    allow_http: bool,
}

impl ProviderHttpClient {
    pub fn new() -> Result<Self, AppError> {
        let client = Client::builder()
            .https_only(true)
            .redirect(redirect::Policy::none())
            .connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS))
            .user_agent("ARPCODE-Desktop/0.1.0")
            .build()
            .map_err(|e| {
                AppError::new(
                    ErrorCode::InternalError,
                    format!(
                        "Failed to initialize HTTPS client: {}",
                        redact_sensitive(&e.to_string())
                    ),
                    false,
                )
            })?;
        Ok(Self {
            client,
            #[cfg(test)]
            allow_http: false,
        })
    }

    /// Test-only constructor targeting local `127.0.0.1` mock HTTP servers while preserving strict
    /// redirect-denial, timeouts, size caps, and cancellation behavior.
    #[cfg(test)]
    pub fn new_for_test_http() -> Result<Self, AppError> {
        let client = Client::builder()
            .redirect(redirect::Policy::none())
            .connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS))
            .user_agent("ARPCODE-Desktop-Test/0.1.0")
            .build()
            .map_err(|e| {
                AppError::new(
                    ErrorCode::InternalError,
                    format!("Failed to initialize test HTTP client: {e}"),
                    false,
                )
            })?;
        Ok(Self {
            client,
            allow_http: true,
        })
    }

    fn validate_url(&self, url: &str) -> Result<(), AppError> {
        #[cfg(test)]
        if self.allow_http && url.starts_with("http://127.0.0.1:") {
            return Ok(());
        }
        if !url.starts_with("https://") {
            return Err(AppError::invalid_input(
                "Provider transport requires an HTTPS endpoint URL",
            ));
        }
        Ok(())
    }

    pub async fn get_json(
        &self,
        provider: ProviderId,
        url: &str,
        headers: HeaderMap,
        timeout_ms: u64,
        cancel: &CancellationToken,
    ) -> Result<serde_json::Value, ClassifiedProviderError> {
        let resp = self
            .send_get(provider, url, headers, timeout_ms, cancel)
            .await?;
        let bytes = read_bounded_bytes(resp, MAX_JSON_RESPONSE_BYTES, timeout_ms, cancel)
            .await
            .map_err(|err| classify_transport_error(provider, err))?;
        serde_json::from_slice(&bytes).map_err(|e| ClassifiedProviderError {
            error: AppError::new(
                ErrorCode::MalformedProviderResponse,
                format!(
                    "{} returned invalid JSON payload: {}",
                    provider.as_str(),
                    redact_sensitive(&e.to_string())
                ),
                false,
            ),
            connection_state: ProviderConnectionState::ProviderUnavailable,
        })
    }

    pub async fn send_get(
        &self,
        provider: ProviderId,
        url: &str,
        headers: HeaderMap,
        timeout_ms: u64,
        cancel: &CancellationToken,
    ) -> Result<Response, ClassifiedProviderError> {
        if let Err(err) = self.validate_url(url) {
            return Err(ClassifiedProviderError {
                error: err,
                connection_state: ProviderConnectionState::UnknownError,
            });
        }
        let req = self
            .client
            .get(url)
            .headers(headers)
            .timeout(Duration::from_millis(timeout_ms));
        self.execute_request(provider, req, cancel).await
    }

    pub async fn post_json_stream(
        &self,
        provider: ProviderId,
        url: &str,
        headers: HeaderMap,
        body: &serde_json::Value,
        timeout_ms: u64,
        cancel: &CancellationToken,
    ) -> Result<Response, ClassifiedProviderError> {
        if let Err(err) = self.validate_url(url) {
            return Err(ClassifiedProviderError {
                error: err,
                connection_state: ProviderConnectionState::UnknownError,
            });
        }
        let req = self
            .client
            .post(url)
            .headers(headers)
            .json(body)
            .timeout(Duration::from_millis(timeout_ms));
        self.execute_request(provider, req, cancel).await
    }

    async fn execute_request(
        &self,
        provider: ProviderId,
        req: reqwest::RequestBuilder,
        cancel: &CancellationToken,
    ) -> Result<Response, ClassifiedProviderError> {
        if cancel.is_cancelled() {
            return Err(ClassifiedProviderError {
                error: AppError::cancelled("Provider request cancelled before dispatch"),
                connection_state: ProviderConnectionState::UnknownError,
            });
        }

        let response = tokio::select! {
            _ = cancel.cancelled() => {
                return Err(ClassifiedProviderError {
                    error: AppError::cancelled("Provider request cancelled"),
                    connection_state: ProviderConnectionState::UnknownError,
                });
            }
            res = req.send() => {
                res.map_err(|e| classify_reqwest_error(provider, e))?
            }
        };

        let status = response.status();
        if status.is_redirection() {
            return Err(ClassifiedProviderError {
                error: AppError::new(
                    ErrorCode::ProviderUnavailable,
                    format!(
                        "{} attempted an HTTP redirect (status {}); redirects are blocked to protect API credentials",
                        provider.as_str(),
                        status.as_u16()
                    ),
                    false,
                ),
                connection_state: ProviderConnectionState::ProviderUnavailable,
            });
        }

        if !status.is_success() {
            let err_bytes = tokio::select! {
                _ = cancel.cancelled() => {
                    return Err(ClassifiedProviderError {
                        error: AppError::cancelled("Provider request cancelled"),
                        connection_state: ProviderConnectionState::UnknownError,
                    });
                }
                res = read_bounded_bytes(response, MAX_ERROR_BODY_BYTES, DEFAULT_HTTP_TIMEOUT_MS, cancel) => {
                    res.unwrap_or_default()
                }
            };
            let body_text = String::from_utf8_lossy(&err_bytes);
            return Err(classify_http_status(provider, status, &body_text));
        }

        Ok(response)
    }
}

async fn read_bounded_bytes(
    mut response: Response,
    max_bytes: usize,
    timeout_ms: u64,
    cancel: &CancellationToken,
) -> Result<Vec<u8>, AppError> {
    let mut out = Vec::new();
    let deadline = tokio::time::sleep(Duration::from_millis(timeout_ms));
    tokio::pin!(deadline);

    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                return Err(AppError::cancelled("Response read cancelled"));
            }
            _ = &mut deadline => {
                return Err(AppError::timeout("Provider response body timed out"));
            }
            chunk_res = response.chunk() => {
                let maybe_chunk = chunk_res.map_err(|e| {
                    let msg = redact_sensitive(&e.to_string());
                    if e.is_timeout() {
                        AppError::timeout(format!("Provider stream read timed out: {msg}"))
                    } else {
                        AppError::new(
                            ErrorCode::ProviderUnavailable,
                            format!("Interrupted provider stream: {msg}"),
                            true,
                        )
                    }
                })?;

                match maybe_chunk {
                    Some(bytes) => {
                        if out.len().saturating_add(bytes.len()) > max_bytes {
                            return Err(AppError::new(
                                ErrorCode::MalformedProviderResponse,
                                format!("Provider response exceeded {max_bytes} byte safety limit"),
                                false,
                            ));
                        }
                        out.extend_from_slice(&bytes);
                    }
                    None => break,
                }
            }
        }
    }

    Ok(out)
}

fn classify_reqwest_error(provider: ProviderId, err: reqwest::Error) -> ClassifiedProviderError {
    let safe_msg = redact_sensitive(&err.to_string());
    if err.is_timeout() {
        return ClassifiedProviderError {
            error: AppError::timeout(format!(
                "{} request timed out: {safe_msg}",
                provider.as_str()
            )),
            connection_state: ProviderConnectionState::NetworkUnavailable,
        };
    }
    if err.is_connect() {
        return ClassifiedProviderError {
            error: AppError::new(
                ErrorCode::ProviderUnavailable,
                format!(
                    "Unable to connect to {} endpoint: {safe_msg}",
                    provider.as_str()
                ),
                true,
            ),
            connection_state: ProviderConnectionState::NetworkUnavailable,
        };
    }
    ClassifiedProviderError {
        error: AppError::new(
            ErrorCode::ProviderUnavailable,
            format!("{} transport error: {safe_msg}", provider.as_str()),
            true,
        ),
        connection_state: ProviderConnectionState::NetworkUnavailable,
    }
}

fn classify_transport_error(provider: ProviderId, error: AppError) -> ClassifiedProviderError {
    let state = match error.code {
        ErrorCode::Timeout | ErrorCode::ProviderUnavailable => {
            ProviderConnectionState::NetworkUnavailable
        }
        ErrorCode::MalformedProviderResponse => ProviderConnectionState::ProviderUnavailable,
        _ => ProviderConnectionState::UnknownError,
    };
    let _ = provider;
    ClassifiedProviderError {
        error,
        connection_state: state,
    }
}

pub fn classify_http_status(
    provider: ProviderId,
    status: StatusCode,
    body: &str,
) -> ClassifiedProviderError {
    let extracted = extract_provider_error_summary(body);
    let safe_summary = redact_sensitive(&extracted);
    let lower = safe_summary.to_lowercase();

    // Insufficient credits reported cleanly (OpenRouter HTTP 402 or explicit vendor billing strings)
    if status.as_u16() == 402
        || lower.contains("insufficient_quota")
        || lower.contains("credit balance is too low")
        || lower.contains("insufficient credits")
        || lower.contains("out of credits")
    {
        return ClassifiedProviderError {
            error: AppError::new(
                ErrorCode::ProviderRateLimit,
                format!(
                    "{} reports insufficient credits or quota: {safe_summary}",
                    provider.as_str()
                ),
                false,
            )
            .with_details(serde_json::json!({
                "status": status.as_u16(),
                "connection_state": "insufficient_credits"
            })),
            connection_state: ProviderConnectionState::InsufficientCredits,
        };
    }

    // Google returns 400 with API_KEY_INVALID for invalid API keys
    if status == StatusCode::UNAUTHORIZED
        || status == StatusCode::FORBIDDEN
        || lower.contains("api_key_invalid")
        || lower.contains("invalid api key")
        || lower.contains("invalid x-api-key")
        || lower.contains("authentication_error")
    {
        return ClassifiedProviderError {
            error: AppError::new(
                ErrorCode::ProviderAuth,
                format!(
                    "{} authentication failed ({}): {safe_summary}",
                    provider.as_str(),
                    status.as_u16()
                ),
                false,
            )
            .with_details(serde_json::json!({
                "status": status.as_u16(),
                "connection_state": "authentication_failed"
            })),
            connection_state: ProviderConnectionState::AuthenticationFailed,
        };
    }

    if status == StatusCode::TOO_MANY_REQUESTS {
        return ClassifiedProviderError {
            error: AppError::new(
                ErrorCode::ProviderRateLimit,
                format!("{} rate limit reached: {safe_summary}", provider.as_str()),
                true,
            )
            .with_details(serde_json::json!({
                "status": status.as_u16(),
                "connection_state": "rate_limited"
            })),
            connection_state: ProviderConnectionState::RateLimited,
        };
    }

    if lower.contains("context_length_exceeded")
        || lower.contains("maximum context length")
        || lower.contains("prompt is too long")
        || lower.contains("token limit")
    {
        return ClassifiedProviderError {
            error: AppError::new(
                ErrorCode::ContextLimitExceeded,
                format!(
                    "{} context length exceeded: {safe_summary}",
                    provider.as_str()
                ),
                false,
            ),
            connection_state: ProviderConnectionState::Validated,
        };
    }

    if status == StatusCode::NOT_FOUND
        || status == StatusCode::BAD_REQUEST
        || status == StatusCode::UNPROCESSABLE_ENTITY
    {
        return ClassifiedProviderError {
            error: AppError::new(
                ErrorCode::InvalidInput,
                format!(
                    "{} rejected request ({}): {safe_summary}",
                    provider.as_str(),
                    status.as_u16()
                ),
                false,
            ),
            connection_state: ProviderConnectionState::UnknownError,
        };
    }

    if status.is_server_error() {
        return ClassifiedProviderError {
            error: AppError::new(
                ErrorCode::ProviderUnavailable,
                format!(
                    "{} service unavailable ({}): {safe_summary}",
                    provider.as_str(),
                    status.as_u16()
                ),
                true,
            ),
            connection_state: ProviderConnectionState::ProviderUnavailable,
        };
    }

    ClassifiedProviderError {
        error: AppError::new(
            ErrorCode::ProviderUnavailable,
            format!(
                "{} returned unexpected status {}: {safe_summary}",
                provider.as_str(),
                status.as_u16()
            ),
            false,
        ),
        connection_state: ProviderConnectionState::UnknownError,
    }
}

fn extract_provider_error_summary(body: &str) -> String {
    if let Ok(json) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(msg) = json
            .pointer("/error/message")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
        {
            if let Some(err_type) = json.pointer("/error/type").and_then(|v| v.as_str()) {
                return format!("{err_type}: {msg}");
            }
            if let Some(err_status) = json.pointer("/error/status").and_then(|v| v.as_str()) {
                return format!("{err_status}: {msg}");
            }
            return msg.to_string();
        }
        if let Some(msg) = json.get("message").and_then(|v| v.as_str()) {
            return msg.to_string();
        }
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        "Empty error response body".to_string()
    } else {
        trimmed.chars().take(280).collect()
    }
}

#[cfg(test)]
pub(crate) mod test_http {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[derive(Debug, Clone)]
    pub struct CapturedRequest {
        pub method: String,
        pub target: String,
        pub headers: HashMap<String, String>,
        pub body: String,
    }

    #[derive(Clone)]
    pub struct MockHttpResponse {
        pub status_line: String,
        pub headers: Vec<(String, String)>,
        pub chunks: Vec<(Vec<u8>, u64)>,
    }

    impl MockHttpResponse {
        pub fn json(status_code: u16, body: &str) -> Self {
            Self {
                status_line: format!("HTTP/1.1 {status_code} OK"),
                headers: vec![("content-type".into(), "application/json".into())],
                chunks: vec![(body.as_bytes().to_vec(), 0)],
            }
        }

        pub fn sse_chunks(chunks: Vec<(Vec<u8>, u64)>) -> Self {
            Self {
                status_line: "HTTP/1.1 200 OK".to_string(),
                headers: vec![
                    ("content-type".into(), "text/event-stream".into()),
                    ("cache-control".into(), "no-cache".into()),
                ],
                chunks,
            }
        }

        pub fn redirect(location: &str) -> Self {
            Self {
                status_line: "HTTP/1.1 302 Found".to_string(),
                headers: vec![("location".into(), location.to_string())],
                chunks: vec![(Vec::new(), 0)],
            }
        }
    }

    /// Spawns a deterministic local HTTP mock server capturing exact requests and writing scripted
    /// responses (supports fragmented chunks, delays, redirects, and multiple sequential hits).
    pub async fn spawn_mock_server(
        responses: Vec<MockHttpResponse>,
    ) -> (String, Arc<Mutex<Vec<CapturedRequest>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind mock");
        let addr = listener.local_addr().unwrap();
        let captured = Arc::new(Mutex::new(Vec::new()));
        let captured_clone = Arc::clone(&captured);
        let queue = Arc::new(Mutex::new(
            responses
                .into_iter()
                .collect::<std::collections::VecDeque<_>>(),
        ));

        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let captured_inner = Arc::clone(&captured_clone);
                let queue_inner = Arc::clone(&queue);
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut temp = [0u8; 4096];
                    let header_end;
                    loop {
                        let n = match stream.read(&mut temp).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => n,
                        };
                        buf.extend_from_slice(&temp[..n]);
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            header_end = pos + 4;
                            break;
                        }
                    }

                    let header_str = String::from_utf8_lossy(&buf[..header_end]);
                    let mut lines = header_str.split("\r\n");
                    let req_line = lines.next().unwrap_or("");
                    let mut parts = req_line.split_whitespace();
                    let method = parts.next().unwrap_or("").to_string();
                    let target = parts.next().unwrap_or("").to_string();

                    let mut headers = HashMap::new();
                    let mut content_len = 0usize;
                    for line in lines {
                        if let Some((k, v)) = line.split_once(':') {
                            let kl = k.trim().to_ascii_lowercase();
                            let vv = v.trim().to_string();
                            if kl == "content-length" {
                                content_len = vv.parse::<usize>().unwrap_or(0);
                            }
                            headers.insert(kl, vv);
                        }
                    }

                    while buf.len() < header_end + content_len {
                        let n = match stream.read(&mut temp).await {
                            Ok(0) | Err(_) => break,
                            Ok(n) => n,
                        };
                        buf.extend_from_slice(&temp[..n]);
                    }
                    let body = String::from_utf8_lossy(
                        &buf[header_end..buf.len().min(header_end + content_len)],
                    )
                    .to_string();

                    captured_inner.lock().unwrap().push(CapturedRequest {
                        method,
                        target,
                        headers,
                        body,
                    });

                    let next_resp = queue_inner.lock().unwrap().pop_front().unwrap_or_else(|| {
                        MockHttpResponse::json(500, "{\"error\":{\"message\":\"exhausted\"}}")
                    });

                    let mut head = format!("{}\r\nConnection: close\r\n", next_resp.status_line);
                    for (k, v) in &next_resp.headers {
                        head.push_str(&format!("{k}: {v}\r\n"));
                    }
                    head.push_str("\r\n");
                    if stream.write_all(head.as_bytes()).await.is_err() {
                        return;
                    }
                    for (chunk, delay_ms) in next_resp.chunks {
                        if delay_ms > 0 {
                            tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
                        }
                        if stream.write_all(&chunk).await.is_err() {
                            return;
                        }
                        let _ = stream.flush().await;
                    }
                    let _ = stream.shutdown().await;
                });
            }
        });

        (format!("http://127.0.0.1:{}", addr.port()), captured)
    }
}
