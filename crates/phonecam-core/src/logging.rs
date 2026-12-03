use serde::Serialize;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use time::OffsetDateTime;

const MAX_LOG_ENTRIES: usize = 300;

#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: String,
    pub source: String,
    pub message: String,
}

/// Thread-safe diagnostic log ring buffer.
/// By design, callers must NEVER log SDP payloads, session tokens, pairing codes, or private keys.
#[derive(Clone, Default)]
pub struct LogRing {
    inner: Arc<Mutex<VecDeque<LogEntry>>>,
}

impl LogRing {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_LOG_ENTRIES))),
        }
    }

    pub fn push(&self, level: &str, source: &str, message: impl Into<String>) {
        let now = OffsetDateTime::now_utc();
        let ts = format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            now.year(),
            now.month() as u8,
            now.day(),
            now.hour(),
            now.minute(),
            now.second()
        );
        let entry = LogEntry {
            timestamp: ts,
            level: level.to_string(),
            source: source.to_string(),
            message: message.into(),
        };
        if let Ok(mut guard) = self.inner.lock() {
            if guard.len() >= MAX_LOG_ENTRIES {
                guard.pop_front();
            }
            guard.push_back(entry);
        }
    }

    pub fn info(&self, source: &str, msg: impl Into<String>) {
        self.push("INFO", source, msg);
    }

    pub fn warn(&self, source: &str, msg: impl Into<String>) {
        self.push("WARN", source, msg);
    }

    pub fn error(&self, source: &str, msg: impl Into<String>) {
        self.push("ERROR", source, msg);
    }

    pub fn snapshot(&self) -> Vec<LogEntry> {
        self.inner
            .lock()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn export_text(&self) -> String {
        self.snapshot()
            .into_iter()
            .map(|e| format!("[{}] [{}] [{}] {}", e.timestamp, e.level, e.source, e.message))
            .collect::<Vec<_>>()
            .join("\n")
    }
}
