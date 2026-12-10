//! Shared output sink for the REPL.
//!
//! In terminal mode this behaves like the old `println!`/`eprintln!` paths.
//! In console mode it appends bounded transcript lines that the console window
//! consumes. The sink is thread-safe so startup warnings can use it too.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::config;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Normal,
    Error,
    Echo,
}

#[derive(Clone, Debug)]
pub struct OutputLine {
    pub kind: LineKind,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputMode {
    Terminal,
    Console,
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

    pub fn console() -> Self {
        Self {
            inner: Arc::new(Mutex::new(OutputInner {
                lines: VecDeque::new(),
                version: 1,
            })),
            mode: OutputMode::Console,
        }
    }

    pub fn is_console(&self) -> bool {
        self.mode == OutputMode::Console
    }

    /// Append normal output or print it to stdout.
    pub fn line(&self, text: impl Into<String>) {
        self.push(LineKind::Normal, text.into());
    }

    /// Append an error or print it to stderr.
    pub fn error(&self, text: impl Into<String>) {
        self.push(LineKind::Error, text.into());
    }

    /// Echo a submitted console command. This is console-only.
    pub fn echo(&self, text: impl Into<String>) {
        if self.mode == OutputMode::Console {
            self.push(LineKind::Echo, text.into());
        }
    }

    fn push(&self, kind: LineKind, text: String) {
        match self.mode {
            OutputMode::Terminal => match kind {
                LineKind::Error => {
                    for line in split_lines(&text) {
                        eprintln!("{line}");
                    }
                }
                LineKind::Normal | LineKind::Echo => {
                    for line in split_lines(&text) {
                        println!("{line}");
                    }
                }
            },
            OutputMode::Console => {
                let mut inner = self.inner.lock().unwrap();
                for line in split_lines(&text) {
                    inner.lines.push_back(OutputLine {
                        kind,
                        text: line.to_string(),
                    });
                }
                while inner.lines.len() > config::CONSOLE_MAX_LINES {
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

    /// Drop all transcript lines (console mode only).
    pub fn clear(&self) {
        if self.mode == OutputMode::Console {
            let mut inner = self.inner.lock().unwrap();
            inner.lines.clear();
            inner.version = inner.version.wrapping_add(1);
        }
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
    fn console_output_is_bounded_and_versioned() {
        let out = Output::console();
        let v0 = out.version();
        for i in 0..(config::CONSOLE_MAX_LINES + 10) {
            out.line(format!("line {i}"));
        }
        let snapshot = out.snapshot();
        assert_eq!(snapshot.len(), config::CONSOLE_MAX_LINES);
        assert_eq!(
            snapshot.last().unwrap().text,
            format!("line {}", config::CONSOLE_MAX_LINES + 9)
        );
        assert!(out.version() > v0);
    }

    #[test]
    fn clear_empties_the_transcript() {
        let out = Output::console();
        out.line("a");
        out.error("b");
        out.clear();
        assert!(out.snapshot().is_empty());
    }

    #[test]
    fn multiline_text_becomes_separate_lines() {
        let out = Output::console();
        out.line("one\ntwo\n");
        let texts: Vec<_> = out.snapshot().into_iter().map(|l| l.text).collect();
        assert_eq!(texts, ["one", "two"]);
    }
}
