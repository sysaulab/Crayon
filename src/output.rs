//! Shared output sink for scripts.
//!
//! In terminal mode this behaves like `println!`/`eprintln!`. In window mode it
//! keeps a bounded transcript that the editor's output strip consumes. The sink
//! is thread-safe so startup warnings can use it too.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::config;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Normal,
    Error,
}

#[derive(Clone, Debug)]
pub struct OutputLine {
    pub kind: LineKind,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputMode {
    Terminal,
    Transcript,
}

#[derive(Clone)]
pub struct Output {
    inner: Arc<Mutex<OutputInner>>,
    mode: OutputMode,
}

struct OutputInner {
    lines: VecDeque<OutputLine>,
    version: u64,
}

impl Output {
    pub fn terminal() -> Self {
        Self {
            inner: Arc::new(Mutex::new(OutputInner {
                lines: VecDeque::new(),
                version: 0,
            })),
            mode: OutputMode::Terminal,
        }
    }

    pub fn transcript() -> Self {
        Self {
            inner: Arc::new(Mutex::new(OutputInner {
                lines: VecDeque::new(),
                version: 1,
            })),
            mode: OutputMode::Transcript,
        }
    }

    /// Append normal output or print it to stdout.
    pub fn line(&self, text: impl Into<String>) {
        self.push(LineKind::Normal, text.into());
    }

    /// Append an error or print it to stderr.
    pub fn error(&self, text: impl Into<String>) {
        self.push(LineKind::Error, text.into());
    }

    fn push(&self, kind: LineKind, text: String) {
        match self.mode {
            OutputMode::Terminal => match kind {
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
            },
            OutputMode::Transcript => {
                let mut inner = self.inner.lock().unwrap();
                for line in split_lines(&text) {
                    inner.lines.push_back(OutputLine {
                        kind,
                        text: line.to_string(),
                    });
                }
                while inner.lines.len() > config::OUTPUT_MAX_LINES {
                    inner.lines.pop_front();
                }
                inner.version = inner.version.wrapping_add(1);
            }
        }
    }

    pub fn version(&self) -> u64 {
        self.inner.lock().unwrap().version
    }

    pub fn snapshot(&self) -> Vec<OutputLine> {
        self.inner.lock().unwrap().lines.iter().cloned().collect()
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
    fn transcript_output_is_bounded_and_versioned() {
        let out = Output::transcript();
        let v0 = out.version();
        for i in 0..(config::OUTPUT_MAX_LINES + 10) {
            out.line(format!("line {i}"));
        }
        let snapshot = out.snapshot();
        assert_eq!(snapshot.len(), config::OUTPUT_MAX_LINES);
        assert_eq!(
            snapshot.last().unwrap().text,
            format!("line {}", config::OUTPUT_MAX_LINES + 9)
        );
        assert!(out.version() > v0);
    }

    #[test]
    fn multiline_text_becomes_separate_lines() {
        let out = Output::transcript();
        out.line("one\ntwo\n");
        let texts: Vec<_> = out.snapshot().into_iter().map(|l| l.text).collect();
        assert_eq!(texts, ["one", "two"]);
    }
}
