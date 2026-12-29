use std::pin::Pin;

use reqwest::Response;
use tokio::time::Sleep;
use tokio_util::sync::CancellationToken;

use crate::domain::ProviderId;
use crate::errors::{AppError, ErrorCode};
use crate::security::redact_sensitive;

const MAX_SSE_LINE_BYTES: usize = 512 * 1024;
const MAX_SSE_DATA_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseFrame {
    pub event: Option<String>,
    pub data: String,
}

/// Outcome of reading the next network chunk from a streaming SSE HTTP response.
pub enum SseBatch {
    Frames(Vec<SseFrame>),
    Eof(Vec<SseFrame>),
}

/// Reads the next bounded HTTP chunk while racing cancellation and timeout deadlines cleanly.
pub async fn read_next_sse_batch(
    provider: ProviderId,
    response: &mut Response,
    parser: &mut SseFrameParser,
    deadline: &mut Pin<&mut Sleep>,
    cancel: &CancellationToken,
) -> Result<SseBatch, AppError> {
    let chunk_opt = tokio::select! {
        _ = cancel.cancelled() => {
            return Err(AppError::cancelled("Provider stream cancelled"));
        }
        _ = deadline.as_mut() => {
            return Err(AppError::timeout("Provider stream timed out"));
        }
        chunk_res = response.chunk() => {
            chunk_res.map_err(|e| {
                let msg = redact_sensitive(&e.to_string());
                if e.is_timeout() {
                    AppError::timeout(format!("{} stream timed out: {msg}", provider.as_str()))
                } else {
                    AppError::new(
                        ErrorCode::ProviderUnavailable,
                        format!("{} stream interrupted: {msg}", provider.as_str()),
                        true,
                    )
                }
            })?
        }
    };

    match chunk_opt {
        Some(bytes) => Ok(SseBatch::Frames(parser.feed_bytes(&bytes)?)),
        None => Ok(SseBatch::Eof(parser.finish()?)),
    }
}

/// Incremental UTF-8 & SSE frame parser resilient to arbitrary TCP chunk splits, `\r\n`/`\n`
/// line breaks, multi-line `data:` blocks, and multi-byte UTF-8 characters spanning chunks.
#[derive(Default)]
pub struct SseFrameParser {
    byte_buf: Vec<u8>,
    current_event: Option<String>,
    current_data_lines: Vec<String>,
    current_data_bytes: usize,
}

impl SseFrameParser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed_bytes(&mut self, chunk: &[u8]) -> Result<Vec<SseFrame>, AppError> {
        self.byte_buf.extend_from_slice(chunk);
        if self.byte_buf.len() > MAX_SSE_LINE_BYTES {
            return Err(AppError::new(
                ErrorCode::MalformedProviderResponse,
                "Provider stream line exceeded maximum bounded buffer",
                false,
            ));
        }

        let mut frames = Vec::new();
        while let Some(newline_pos) = self.byte_buf.iter().position(|&b| b == b'\n') {
            let mut raw_line = self.byte_buf.drain(..=newline_pos).collect::<Vec<u8>>();
            // Trim trailing `\n` and optional `\r`
            if raw_line.last() == Some(&b'\n') {
                raw_line.pop();
            }
            if raw_line.last() == Some(&b'\r') {
                raw_line.pop();
            }

            let line = std::str::from_utf8(&raw_line).map_err(|_| {
                AppError::new(
                    ErrorCode::MalformedProviderResponse,
                    "Provider stream contained invalid UTF-8 bytes",
                    false,
                )
            })?;

            if let Some(frame) = self.process_line(line)? {
                frames.push(frame);
            }
        }
        Ok(frames)
    }

    pub fn finish(&mut self) -> Result<Vec<SseFrame>, AppError> {
        let mut frames = Vec::new();
        if !self.byte_buf.is_empty() {
            let mut raw_line = std::mem::take(&mut self.byte_buf);
            if raw_line.last() == Some(&b'\r') {
                raw_line.pop();
            }
            let line = std::str::from_utf8(&raw_line).map_err(|_| {
                AppError::new(
                    ErrorCode::MalformedProviderResponse,
                    "Provider stream ended with truncated or invalid UTF-8 sequence",
                    false,
                )
            })?;
            if let Some(frame) = self.process_line(line)? {
                frames.push(frame);
            }
        }
        if let Some(frame) = self.flush_frame() {
            frames.push(frame);
        }
        Ok(frames)
    }

    fn process_line(&mut self, line: &str) -> Result<Option<SseFrame>, AppError> {
        if line.is_empty() {
            return Ok(self.flush_frame());
        }

        if line.starts_with(':') {
            // SSE comment/keep-alive line
            return Ok(None);
        }

        let (field, raw_val) = match line.split_once(':') {
            Some((k, v)) => (k, v.strip_prefix(' ').unwrap_or(v)),
            None => (line, ""),
        };

        match field {
            "event" => {
                self.current_event = Some(raw_val.to_string());
            }
            "data" => {
                self.current_data_bytes = self.current_data_bytes.saturating_add(raw_val.len());
                if self.current_data_bytes > MAX_SSE_DATA_BYTES {
                    return Err(AppError::new(
                        ErrorCode::MalformedProviderResponse,
                        "Provider SSE payload exceeded 1 MiB event cap",
                        false,
                    ));
                }
                self.current_data_lines.push(raw_val.to_string());
            }
            _ => {
                // Ignore `id` / `retry` or unrecognized non-fatal SSE directives cleanly
            }
        }

        Ok(None)
    }

    fn flush_frame(&mut self) -> Option<SseFrame> {
        let event = self.current_event.take();
        if self.current_data_lines.is_empty() {
            self.current_data_bytes = 0;
            return None;
        }
        let data = self.current_data_lines.join("\n");
        self.current_data_lines.clear();
        self.current_data_bytes = 0;
        Some(SseFrame { event, data })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_split_utf8_and_crlf_and_multi_events() {
        let mut parser = SseFrameParser::new();
        // Multi-byte UTF-8 rocket "🚀" (F0 9F 9A 80) split cleanly across two network chunks
        let full = b"event: content_block_delta\r\ndata: {\"text\":\"hello \xF0\x9F\x9A\x80\"}\r\n\r\n: keepalive\ndata: {\"done\":true}\n\n";
        let split_at = "event: content_block_delta\r\ndata: {\"text\":\"hello ".len() + 2;

        let f1 = parser.feed_bytes(&full[..split_at]).unwrap();
        assert!(f1.is_empty());

        let mut f2 = parser.feed_bytes(&full[split_at..]).unwrap();
        f2.extend(parser.finish().unwrap());
        assert_eq!(f2.len(), 2);
        assert_eq!(f2[0].event.as_deref(), Some("content_block_delta"));
        assert_eq!(f2[0].data, "{\"text\":\"hello 🚀\"}");
        assert_eq!(f2[1].event, None);
        assert_eq!(f2[1].data, "{\"done\":true}");
    }
}
