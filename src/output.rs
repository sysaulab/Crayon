//! Shared output sink for scripts.
//!
//! In terminal mode this behaves like `println!`/`eprintln!`. In windowed mode
//! normal output is discarded and only errors are recorded, in a bounded,
//! sequenced log that the editor consumes for its bottom error panel. The sink
//! is thread-safe so startup warnings can use it too.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::config;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Normal,
    Error,
}

/// One recorded error, with the whole unsplit message so it can be compared
/// with the editor's inline error text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputError {
    pub seq: u64,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputMode {
    Terminal,
    Windowed,
}

#[derive(Clone)]
pub struct Output {
    inner: Arc<Mutex<OutputInner>>,
    mode: OutputMode,
}

struct OutputInner {
    errors: VecDeque<OutputError>,
    next_error_seq: u64,
}

impl Output {
    pub fn terminal() -> Self {
        Self {
            inner: Arc::new(Mutex::new(OutputInner {
                errors: VecDeque::new(),
                next_error_seq: 1,
            })),
            mode: OutputMode::Terminal,
        }
    }

    /// Windowed output is not displayed; only errors are retained for the
    /// editor's bottom panel.
    pub fn windowed() -> Self {
        Self {
            inner: Arc::new(Mutex::new(OutputInner {
                errors: VecDeque::new(),
                next_error_seq: 1,
            })),
            mode: OutputMode::Windowed,
        }
    }

    /// Print normal output to stdout in terminal mode; discard it in windowed
    /// mode.
    pub fn line(&self, text: impl Into<String>) {
        self.push(LineKind::Normal, text.into());
    }

    /// Print an error to stderr in terminal mode and always record it for the
    /// editor's bottom panel.
    pub fn error(&self, text: impl Into<String>) {
        self.push(LineKind::Error, text.into());
    }

    fn push(&self, kind: LineKind, text: String) {
        if self.mode == OutputMode::Terminal {
            match kind {
                LineKind::Error => {
                    for line in split_lines(&text) {
                        eprintln!("{line}");
                    }
                }
                LineKind::Normal => {
                    for line in split_lines(&text) {
                        println!("{line}");
                    }
                }
            }
        }
        if kind == LineKind::Error {
            self.record_error(text);
        }
    }

    fn record_error(&self, text: String) {
        let mut inner = self.inner.lock().unwrap();
        let seq = inner.next_error_seq;
        inner.next_error_seq = inner.next_error_seq.saturating_add(1);
        inner.errors.push_back(OutputError { seq, text });
        while inner.errors.len() > config::OUTPUT_MAX_ERRORS {
            inner.errors.pop_front();
        }
    }

    /// Errors recorded after `seen` (exclusive sequence cursor).
    pub fn errors_since(&self, seen: u64) -> Vec<OutputError> {
        self.inner
            .lock()
            .unwrap()
            .errors
            .iter()
            .filter(|error| error.seq > seen)
            .cloned()
            .collect()
    }

    /// Highest error sequence allocated so far (0 when there are none).
    pub fn error_watermark(&self) -> u64 {
        self.inner.lock().unwrap().next_error_seq.saturating_sub(1)
    }
}

fn split_lines(text: &str) -> impl Iterator<Item = &str> {
    let mut parts: Vec<&str> = text.split('\n').collect();
    if text.ends_with('\n') && parts.last().is_some_and(|line| line.is_empty()) {
        parts.pop();
    }
    if parts.is_empty() {
        parts.push("");
    }
    parts.into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windowed_output_discards_normal_lines_and_records_errors() {
        let out = Output::windowed();
        out.line("hello");
        out.line("one\ntwo");
        assert!(out.errors_since(0).is_empty());
        out.error("boom");
        let errors = out.errors_since(0);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].text, "boom");
        assert_eq!(out.error_watermark(), 1);
    }

    #[test]
    fn errors_are_sequenced_and_bounded() {
        let out = Output::windowed();
        for i in 0..(config::OUTPUT_MAX_ERRORS + 5) {
            out.error(format!("error {i}"));
        }
        let errors = out.errors_since(0);
        assert_eq!(errors.len(), config::OUTPUT_MAX_ERRORS);
        assert_eq!(
            errors.last().unwrap().text,
            format!("error {}", config::OUTPUT_MAX_ERRORS + 4)
        );
        assert!(errors.windows(2).all(|pair| pair[0].seq < pair[1].seq));
        assert_eq!(out.error_watermark(), errors.last().unwrap().seq);
    }

    #[test]
    fn error_messages_are_stored_unsplit() {
        let out = Output::windowed();
        out.error("first\nsecond");
        let errors = out.errors_since(0);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].text, "first\nsecond");
    }

    #[test]
    fn terminal_mode_records_errors() {
        let out = Output::terminal();
        out.error("boom");
        let errors = out.errors_since(0);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].text, "boom");
    }

    #[test]
    fn errors_since_respects_the_cursor() {
        let out = Output::windowed();
        out.error("first");
        let first = out.errors_since(0);
        out.error("second");
        let next = out.errors_since(first[0].seq);
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].text, "second");
    }
}
