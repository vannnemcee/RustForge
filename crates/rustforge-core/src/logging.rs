//! Structured logging initialization powered by `tracing` and `tracing-subscriber`,
//! paired with an in-memory ring buffer so the native editor Console panel displays
//! live engine logs alongside terminal output.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock};

use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};
use tracing_subscriber::util::SubscriberInitExt;

use crate::config::LogLevel;
use crate::error::{CoreError, CoreResult};

const MAX_CONSOLE_LOGS: usize = 512;

/// Severity level for a captured editor console log entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleLogLevel {
    /// Unrecoverable or operation-failing error.
    Error,
    /// Recoverable warning.
    Warn,
    /// Informational engine event.
    Info,
    /// Verbose debug trace.
    Debug,
    /// Ultra-verbose trace message.
    Trace,
}

impl ConsoleLogLevel {
    /// Converts a `tracing::Level` into a [`ConsoleLogLevel`].
    #[must_use]
    pub const fn from_tracing(level: &Level) -> Self {
        match *level {
            Level::ERROR => Self::Error,
            Level::WARN => Self::Warn,
            Level::INFO => Self::Info,
            Level::DEBUG => Self::Debug,
            Level::TRACE => Self::Trace,
        }
    }

    /// Short uppercase tag displayed in the editor Console panel.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warn => "WARN",
            Self::Info => "INFO",
            Self::Debug => "DEBUG",
            Self::Trace => "TRACE",
        }
    }
}

/// A single structured log record captured for the editor Console panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleLogEntry {
    /// Monotonically increasing sequence number.
    pub seq: u64,
    /// Log severity level.
    pub level: ConsoleLogLevel,
    /// Module target (e.g., `rustforge_editor::app`).
    pub target: String,
    /// Formatted log message and structured fields.
    pub message: String,
}

struct ConsoleLogStore {
    next_seq: u64,
    entries: VecDeque<ConsoleLogEntry>,
}

impl ConsoleLogStore {
    fn new() -> Self {
        Self {
            next_seq: 1,
            entries: VecDeque::with_capacity(MAX_CONSOLE_LOGS),
        }
    }

    fn push(&mut self, level: ConsoleLogLevel, target: String, message: String) {
        if self.entries.len() >= MAX_CONSOLE_LOGS {
            self.entries.pop_front();
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.entries.push_back(ConsoleLogEntry {
            seq,
            level,
            target,
            message,
        });
    }
}

fn global_log_store() -> &'static Mutex<ConsoleLogStore> {
    static STORE: OnceLock<Mutex<ConsoleLogStore>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(ConsoleLogStore::new()))
}

/// Pushes a log entry directly into the editor Console ring buffer.
pub fn push_console_log(level: ConsoleLogLevel, target: impl Into<String>, message: impl Into<String>) {
    if let Ok(mut store) = global_log_store().lock() {
        store.push(level, target.into(), message.into());
    }
}

/// Returns a snapshot of all currently buffered Console log entries in chronological order.
#[must_use]
pub fn console_logs() -> Vec<ConsoleLogEntry> {
    global_log_store()
        .lock()
        .map(|store| store.entries.iter().cloned().collect())
        .unwrap_or_default()
}

/// Clears all entries currently stored in the editor Console log buffer.
pub fn clear_console_logs() {
    if let Ok(mut store) = global_log_store().lock() {
        store.entries.clear();
    }
}

#[derive(Default)]
struct MessageVisitor {
    message: Option<String>,
    fields: String,
}

impl Visit for MessageVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.message = Some(format!("{value:?}"));
        } else {
            if !self.fields.is_empty() {
                self.fields.push(' ');
            }
            let _ = write!(self.fields, "{}={value:?}", field.name());
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message = Some(value.to_owned());
        } else {
            if !self.fields.is_empty() {
                self.fields.push(' ');
            }
            let _ = write!(self.fields, "{}={value}", field.name());
        }
    }
}

/// Custom `tracing_subscriber::Layer` that mirrors filtered events into the
/// in-memory editor Console log ring buffer.
struct ConsoleLogLayer;

impl<S: Subscriber> Layer<S> for ConsoleLogLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let meta = event.metadata();
        let mut visitor = MessageVisitor::default();
        event.record(&mut visitor);

        let full_message = match (visitor.message, visitor.fields.is_empty()) {
            (Some(msg), true) => msg,
            (Some(msg), false) => format!("{msg} ({})", visitor.fields),
            (None, false) => visitor.fields,
            (None, true) => String::new(),
        };

        push_console_log(
            ConsoleLogLevel::from_tracing(meta.level()),
            meta.target().to_owned(),
            full_message,
        );
    }
}

/// Builds a [`tracing_subscriber::EnvFilter`] from `RUST_LOG` if present,
/// falling back to the provided [`LogLevel`].
///
/// # Errors
///
/// Returns [`CoreError::LoggingFilter`] if `RUST_LOG` is set to an invalid directive.
pub fn build_env_filter(default_level: LogLevel) -> CoreResult<EnvFilter> {
    match std::env::var("RUST_LOG") {
        Ok(raw_filter) if !raw_filter.trim().is_empty() => {
            EnvFilter::try_new(&raw_filter).map_err(|err| CoreError::LoggingFilter(err.to_string()))
        }
        _ => EnvFilter::try_new(default_level.as_filter_str())
            .map_err(|err| CoreError::LoggingFilter(err.to_string())),
    }
}

/// Initializes the global `tracing` subscriber for RustForge Engine, writing compact
/// formatted logs to stderr and mirroring them into the editor Console buffer.
///
/// Respects the `RUST_LOG` environment variable when set; otherwise uses `default_level`.
///
/// Returns `Ok(true)` if this call installed the global subscriber, or `Ok(false)` if a
/// global subscriber was already installed (for example, during parallel test runs).
///
/// # Errors
///
/// Returns [`CoreError::LoggingFilter`] if the filter expression in `RUST_LOG` is invalid.
pub fn init_logging(default_level: LogLevel) -> CoreResult<bool> {
    let filter = build_env_filter(default_level)?;

    let fmt_layer = tracing_subscriber::fmt::layer()
        .with_target(true)
        .with_level(true)
        .compact();

    let init_result = tracing_subscriber::registry()
        .with(filter)
        .with(fmt_layer)
        .with(ConsoleLogLayer)
        .try_init();

    Ok(init_result.is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_default_filter_for_every_log_level() {
        for level in [
            LogLevel::Error,
            LogLevel::Warn,
            LogLevel::Info,
            LogLevel::Debug,
            LogLevel::Trace,
        ] {
            let filter = EnvFilter::try_new(level.as_filter_str());
            assert!(filter.is_ok(), "expected valid filter for {level}");
        }
    }

    #[test]
    fn init_logging_is_idempotent() {
        let first = init_logging(LogLevel::Info);
        assert!(first.is_ok());

        let second = init_logging(LogLevel::Debug);
        assert_eq!(second, Ok(false));
    }

    #[test]
    fn console_log_buffer_records_and_clears_entries() {
        clear_console_logs();
        push_console_log(ConsoleLogLevel::Info, "test::target", "hello console");
        push_console_log(ConsoleLogLevel::Warn, "test::target", "watch out");
        let entries = console_logs();
        assert!(entries.len() >= 2);
        assert!(entries.iter().any(|e| e.message == "hello console"));
        assert!(entries.iter().any(|e| e.level == ConsoleLogLevel::Warn));
        clear_console_logs();
        assert!(console_logs().is_empty());
    }
}
