//! Script execution watchdog.
//!
//! Lua runs synchronously on the event-loop thread, and the only way a script
//! hands control back is `flip()` (which yields its coroutine). A loop that
//! never yields would otherwise freeze the whole app, so a debug hook (on
//! instructions and on calls) checks a per-entry deadline and aborts the
//! running code with an error.
//!
//! The hook is installed globally on the Lua state, so mlua-created threads
//! (the script coroutines) inherit it and menu callbacks on the main state are
//! covered too. The deadline is armed only around an entry into Lua and is
//! disarmed by [`Armed`] on the way out, so the idle time between frames is
//! never counted.
//!
//! This guards against accidental hangs, not hostile code: `.lua` scripts are
//! arbitrary code and can bypass it (for example with `debug.sethook`, a loop
//! that catches every error, or a blocking C call). Lua-created coroutines
//! (`coroutine.create` from a script) do not inherit the hook either; the
//! `.crayon` sandbox does not expose the `coroutine` library.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use mlua::{Debug, HookTriggers, Lua, VmState};

/// Message carried by the hook error. It is never shown to the user: timeouts
/// are recognized through the trip flag and reported with a localized message.
/// The text only lets a leaked error be recognized by [`is_timeout_error`].
const TIMEOUT_MESSAGE: &str = "crayon: script execution limit exceeded";

/// Where and when a script exceeded its per-entry budget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timeout {
    /// `debug.source().short_src` when the hook fired.
    pub source: Option<String>,
    /// `debug.current_line()` when the hook fired.
    pub line: Option<usize>,
    /// The configured per-entry limit.
    pub limit: Duration,
}

/// Shared deadline state for the hook. Create one per Lua state.
pub struct Watchdog {
    limit: Duration,
    instructions: u32,
    /// `Some` only while an entry into Lua is running.
    deadline: Cell<Option<Instant>>,
    /// Set by the hook, consumed by [`Watchdog::take_timeout`].
    tripped: Cell<bool>,
    /// Captured once per entry, the first time the deadline expires.
    location: RefCell<Option<(Option<String>, Option<usize>)>>,
}

/// Arms the watchdog for one entry into Lua and disarms it on drop.
pub struct Armed<'a> {
    watchdog: &'a Watchdog,
    previous: Option<Instant>,
}

impl Drop for Armed<'_> {
    fn drop(&mut self) {
        self.watchdog.deadline.set(self.previous);
    }
}

impl Watchdog {
    pub fn new(limit: Duration, instructions: u32) -> Rc<Self> {
        Rc::new(Self {
            limit,
            instructions: instructions.max(1),
            deadline: Cell::new(None),
            tripped: Cell::new(false),
            location: RefCell::new(None),
        })
    }

    pub fn limit(&self) -> Duration {
        self.limit
    }

    /// Install the global hook. Call once, after `Lua::new()` and before any
    /// `create_thread`.
    ///
    /// Call events are as important as instruction counts: a loop whose body
    /// is mostly a Rust drawing call (`while true do circle(...) end`) hardly
    /// advances the VM between calls, so a count-only hook would fire far too
    /// late. Calls cover that; the count covers loops with no calls at all.
    pub fn install(self: &Rc<Self>, lua: &Lua) -> mlua::Result<()> {
        let watchdog = Rc::clone(self);
        let triggers = HookTriggers::new()
            .on_calls()
            .every_nth_instruction(self.instructions);
        lua.set_global_hook(triggers, move |_lua, debug| watchdog.check(debug))
    }

    /// Start a fresh per-entry budget, clearing any previous timeout.
    pub fn arm(&self) -> Armed<'_> {
        self.tripped.set(false);
        *self.location.borrow_mut() = None;
        let previous = self.deadline.replace(Some(Instant::now() + self.limit));
        Armed {
            watchdog: self,
            previous,
        }
    }

    /// Clear the deadline and any recorded timeout. Used when a script is
    /// stopped or restarted.
    pub fn reset(&self) {
        self.deadline.set(None);
        self.tripped.set(false);
        *self.location.borrow_mut() = None;
    }

    pub fn timed_out(&self) -> bool {
        self.tripped.get()
    }

    /// Consume the timeout recorded during the last entry, if any.
    pub fn take_timeout(&self) -> Option<Timeout> {
        if !self.tripped.replace(false) {
            return None;
        }
        let (source, line) = self.location.borrow_mut().take().unwrap_or((None, None));
        Some(Timeout {
            source,
            line,
            limit: self.limit,
        })
    }

    fn check(&self, debug: &Debug) -> mlua::Result<VmState> {
        let Some(deadline) = self.deadline.get() else {
            return Ok(VmState::Continue);
        };
        if Instant::now() < deadline {
            return Ok(VmState::Continue);
        }
        // Record the location only on the first trip. Every later hook call
        // keeps erroring, so a script that catches the error with `pcall`
        // cannot make progress; the flag still makes the app abort the script
        // as soon as control returns.
        if !self.tripped.replace(true) {
            let source = debug.source().short_src.map(|src| src.into_owned());
            *self.location.borrow_mut() = Some((source, debug.current_line()));
        }
        Err(mlua::Error::runtime(TIMEOUT_MESSAGE))
    }
}

/// True when `error` is the watchdog's own abort. mlua does not attach a
/// traceback to hook errors, but an error raised while inside a Rust callback
/// can be wrapped, so unwrap the usual causes first.
pub fn is_timeout_error(error: &mlua::Error) -> bool {
    let mut current = error;
    loop {
        match current {
            mlua::Error::CallbackError { cause, .. } => current = cause.as_ref(),
            mlua::Error::WithContext { cause, .. } => current = cause.as_ref(),
            other => {
                return matches!(
                    other,
                    mlua::Error::RuntimeError(message) if message == TIMEOUT_MESSAGE
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::thread;

    type Outcome = (Duration, bool, bool, Option<usize>);

    /// Run `body` on a fresh Lua state in a separate thread, so a broken
    /// watchdog fails the test instead of hanging the suite.
    fn run_guarded(
        limit: Duration,
        body: impl FnOnce(&Lua, &Watchdog) -> Outcome + Send + 'static,
    ) -> Outcome {
        run_guarded_with(limit, 1_000, body)
    }

    fn run_guarded_with(
        limit: Duration,
        instructions: u32,
        body: impl FnOnce(&Lua, &Watchdog) -> Outcome + Send + 'static,
    ) -> Outcome {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let lua = Lua::new();
            let watchdog = Watchdog::new(limit, instructions);
            watchdog.install(&lua).expect("watchdog hook");
            tx.send(body(&lua, &watchdog)).expect("send outcome");
        });
        rx.recv_timeout(Duration::from_secs(10))
            .expect("watchdog did not stop the script")
    }

    /// Resume `source` as a thread and report what the watchdog did.
    fn resume_source(lua: &Lua, watchdog: &Watchdog, source: &str) -> Outcome {
        let function = lua.load(source).into_function().expect("compiles");
        let coroutine = lua.create_thread(function).expect("thread");
        let start = Instant::now();
        let result = {
            let _armed = watchdog.arm();
            coroutine.resume::<()>(())
        };
        let elapsed = start.elapsed();
        let is_err = result.is_err();
        let is_timeout = result.as_ref().err().is_some_and(is_timeout_error);
        let line = watchdog.take_timeout().and_then(|timeout| timeout.line);
        (elapsed, is_err, is_timeout, line)
    }

    #[test]
    fn infinite_loop_in_a_script_thread_times_out() {
        let (elapsed, is_err, is_timeout, line) =
            run_guarded(Duration::from_millis(30), |lua, watchdog| {
                resume_source(lua, watchdog, "local x = 0\nwhile true do x = x + 1 end")
            });
        assert!(is_err, "the resume should fail");
        assert!(is_timeout, "the error should be the watchdog abort");
        assert_eq!(line, Some(2), "the loop line should be captured");
        assert!(elapsed < Duration::from_secs(5), "took {elapsed:?}");
    }

    /// A loop whose body is mostly a Rust API call advances the VM very
    /// little between calls, so the call trigger must do the stopping.
    #[test]
    fn call_heavy_loops_are_stopped() {
        let (elapsed, is_err, is_timeout, line) =
            run_guarded_with(Duration::from_millis(30), u32::MAX, |lua, watchdog| {
                resume_source(
                    lua,
                    watchdog,
                    "local function f() end\nwhile true do f() end",
                )
            });
        assert!(is_err, "the resume should fail");
        assert!(is_timeout, "the error should be the watchdog abort");
        assert!(line.is_some(), "a line should be captured");
        assert!(elapsed < Duration::from_secs(5), "took {elapsed:?}");
    }

    #[test]
    fn infinite_loop_on_the_main_state_times_out() {
        let (_elapsed, is_err, is_timeout, _line) =
            run_guarded(Duration::from_millis(30), |lua, watchdog| {
                let start = Instant::now();
                let result = {
                    let _armed = watchdog.arm();
                    lua.load("while true do end").exec()
                };
                (
                    start.elapsed(),
                    result.is_err(),
                    result.as_ref().err().is_some_and(is_timeout_error),
                    watchdog.take_timeout().and_then(|timeout| timeout.line),
                )
            });
        assert!(is_err, "the exec should fail");
        assert!(is_timeout, "the error should be the watchdog abort");
    }

    #[test]
    fn normal_scripts_are_unaffected() {
        let (elapsed, is_err, _is_timeout, line) =
            run_guarded(Duration::from_millis(100), |lua, watchdog| {
                let start = Instant::now();
                let result = {
                    let _armed = watchdog.arm();
                    lua.load("local x = 0\nfor i = 1, 1000 do x = x + i end\nreturn x")
                        .exec()
                };
                (
                    start.elapsed(),
                    result.is_err(),
                    watchdog.timed_out(),
                    watchdog.take_timeout().and_then(|timeout| timeout.line),
                )
            });
        assert!(!is_err, "a short script must complete");
        assert_eq!(line, None);
        assert!(elapsed < Duration::from_secs(5), "took {elapsed:?}");
    }

    #[test]
    fn repeated_yields_get_a_fresh_budget() {
        let (_elapsed, is_err, is_timeout, line) =
            run_guarded(Duration::from_millis(25), |lua, watchdog| {
                let function = lua
                    .load("for i = 1, 3 do coroutine.yield() end")
                    .into_function()
                    .expect("compiles");
                let coroutine = lua.create_thread(function).expect("thread");
                let start = Instant::now();
                for _ in 0..3 {
                    {
                        let _armed = watchdog.arm();
                        coroutine.resume::<()>(()).expect("yield");
                    }
                    assert!(!watchdog.timed_out(), "a yield is not a timeout");
                    // Idle longer than the budget: only armed time counts.
                    thread::sleep(Duration::from_millis(40));
                }
                (
                    start.elapsed(),
                    false,
                    watchdog.timed_out(),
                    watchdog.take_timeout().and_then(|timeout| timeout.line),
                )
            });
        assert!(!is_err);
        assert!(!is_timeout);
        assert_eq!(line, None);
    }

    #[test]
    fn unarmed_scripts_are_not_interrupted() {
        let (elapsed, is_err, is_timeout, line) =
            run_guarded(Duration::from_millis(1), |lua, watchdog| {
                let start = Instant::now();
                let result = lua
                    .load("local x = 0\nfor i = 1, 2000000 do x = x + i end")
                    .exec();
                (
                    start.elapsed(),
                    result.is_err(),
                    watchdog.timed_out(),
                    watchdog.take_timeout().and_then(|timeout| timeout.line),
                )
            });
        assert!(!is_err, "an unarmed script must run to completion");
        assert!(!is_timeout);
        assert_eq!(line, None);
        assert!(elapsed < Duration::from_secs(5));
    }

    #[test]
    fn timeout_is_consumed_once() {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let lua = Lua::new();
            let watchdog = Watchdog::new(Duration::from_millis(20), 1_000);
            watchdog.install(&lua).expect("watchdog hook");
            let function = lua
                .load("while true do end")
                .into_function()
                .expect("compiles");
            let thread = lua.create_thread(function).expect("thread");
            {
                let _armed = watchdog.arm();
                let _ = thread.resume::<()>(());
            }
            assert!(watchdog.timed_out());
            let first = watchdog.take_timeout();
            let second = watchdog.take_timeout();
            tx.send((first.is_some(), second.is_some(), watchdog.timed_out()))
                .expect("send");
        });
        let (first, second, still_tripped) = rx
            .recv_timeout(Duration::from_secs(10))
            .expect("watchdog did not stop the script");
        assert!(first, "the first take should report the timeout");
        assert!(!second, "the timeout must be consumed once");
        assert!(!still_tripped);
    }

    #[test]
    #[allow(clippy::arc_with_non_send_sync)] // mlua's CallbackError stores an Arc.
    fn wrapped_timeout_errors_are_recognized() {
        let inner = mlua::Error::runtime(TIMEOUT_MESSAGE);
        let wrapped = mlua::Error::CallbackError {
            traceback: "stack traceback:".into(),
            cause: std::sync::Arc::new(inner),
        };
        assert!(is_timeout_error(&wrapped));
        assert!(!is_timeout_error(&mlua::Error::runtime("something else")));
    }
}
