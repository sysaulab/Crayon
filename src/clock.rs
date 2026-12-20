//! Per-window active-time clock for API version 2.
//!
//! `time()` and the Lua `timers.*` namespace measure *active* runtime: the
//! clock advances only while the window is actually being ticked. Crayon
//! freezes a window by leaving it out of `App::about_to_wait`'s target list, so
//! the same rule that stops a script also stops this clock. When a window
//! becomes ticked again the first `advance` only establishes a new baseline,
//! which keeps `time()` from jumping forward after an unfocused pause.
//!
//! Deadlines (waits and timers) are stored as [`Duration`] values of active
//! time, never as wall-clock [`Instant`]s. Converting one back to a wake-up
//! instant therefore yields "now + remaining active time", which naturally
//! defers overdue work instead of firing a catch-up burst after a pause.

use std::cell::Cell;
use std::time::{Duration, Instant};

/// Active-time clock for one window's script run.
pub struct RunClock {
    elapsed: Cell<Duration>,
    /// Wall-clock instant of the last tick while running. `None` after a freeze,
    /// a reset, or before the first tick, so the frozen wall time is not counted.
    last: Cell<Option<Instant>>,
    running: Cell<bool>,
    /// Active-time target of a suspended `wait()`, if any.
    wait_until: Cell<Option<Duration>>,
}

impl RunClock {
    pub fn new() -> Self {
        Self {
            elapsed: Cell::new(Duration::ZERO),
            last: Cell::new(None),
            running: Cell::new(true),
            wait_until: Cell::new(None),
        }
    }

    /// Active time accumulated since the current script run started.
    pub fn active(&self) -> Duration {
        self.elapsed.get()
    }

    pub fn is_running(&self) -> bool {
        self.running.get()
    }

    /// Mark the window as ticked (running) or frozen. Only a transition drops the
    /// previous tick instant, so a window that stays ticked keeps accumulating.
    pub fn set_running(&self, running: bool) {
        if self.running.get() != running {
            self.running.set(running);
            self.last.set(None);
        }
    }

    /// Add the wall time since the previous tick. The first tick after a reset or
    /// a freeze only sets the baseline, contributing zero active time.
    pub fn advance(&self, now: Instant) {
        if !self.running.get() {
            self.last.set(None);
            return;
        }
        if let Some(last) = self.last.get() {
            if let Some(delta) = now.checked_duration_since(last) {
                self.elapsed.set(self.elapsed.get() + delta);
            }
        }
        self.last.set(Some(now));
    }

    /// Start a new script run: elapsed time and any pending wait are cleared.
    pub fn reset(&self) {
        self.elapsed.set(Duration::ZERO);
        self.last.set(None);
        self.wait_until.set(None);
    }

    /// Suspend the script for `seconds` of active time.
    pub fn begin_wait(&self, seconds: Duration) {
        self.wait_until
            .set(Some(self.elapsed.get().saturating_add(seconds)));
    }

    /// True when no wait is pending or the active clock has reached its target.
    pub fn wait_ready(&self) -> bool {
        match self.wait_until.get() {
            None => true,
            Some(target) => self.elapsed.get() >= target,
        }
    }

    /// Active time left in the pending wait, if any.
    pub fn wait_remaining(&self) -> Option<Duration> {
        self.wait_until
            .get()
            .map(|target| target.saturating_sub(self.elapsed.get()))
    }

    pub fn clear_wait(&self) {
        self.wait_until.set(None);
    }

    /// Wall-clock instant at which `active_deadline` is reached, or `None` while
    /// the clock is frozen. A deadline already reached maps to `now`.
    pub fn wall_deadline(&self, now: Instant, active_deadline: Duration) -> Option<Instant> {
        if !self.running.get() {
            return None;
        }
        Some(now + active_deadline.saturating_sub(self.elapsed.get()))
    }

    /// Wake-up instant for a pending `wait()`. A target that is already reached
    /// only needs an immediate wake when pacing has nothing scheduled; otherwise
    /// the pacing deadline is the wake-up and returning `None` avoids a spin.
    pub fn wait_wall_deadline(&self, now: Instant, pacing_ready: bool) -> Option<Instant> {
        let remaining = self.wait_remaining()?;
        if !self.running.get() {
            return None;
        }
        if remaining.is_zero() {
            pacing_ready.then_some(now)
        } else {
            Some(now + remaining)
        }
    }
}

impl Default for RunClock {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(value: f64) -> Duration {
        Duration::from_secs_f64(value)
    }

    #[test]
    fn first_tick_only_establishes_a_baseline() {
        let clock = RunClock::new();
        let start = Instant::now();
        clock.advance(start);
        assert_eq!(clock.active(), Duration::ZERO);
        clock.advance(start + secs(0.25));
        assert_eq!(clock.active(), secs(0.25));
        clock.advance(start + secs(1.0));
        assert_eq!(clock.active(), secs(1.0));
    }

    #[test]
    fn freezing_does_not_count_the_pause() {
        let clock = RunClock::new();
        let start = Instant::now();
        clock.advance(start);
        clock.advance(start + secs(0.5));
        clock.set_running(false);
        clock.advance(start + secs(10.0));
        assert_eq!(clock.active(), secs(0.5));
        clock.set_running(true);
        clock.advance(start + secs(10.5));
        assert_eq!(clock.active(), secs(0.5));
        clock.advance(start + secs(11.0));
        assert_eq!(clock.active(), secs(1.0));
    }

    #[test]
    fn a_window_that_stays_ticked_keeps_accumulating() {
        let clock = RunClock::new();
        let start = Instant::now();
        clock.advance(start);
        clock.set_running(true);
        clock.advance(start + secs(0.5));
        clock.set_running(true);
        clock.advance(start + secs(1.0));
        assert_eq!(clock.active(), secs(1.0));
    }

    #[test]
    fn reset_starts_a_new_run() {
        let clock = RunClock::new();
        let start = Instant::now();
        clock.advance(start);
        clock.advance(start + secs(2.0));
        clock.begin_wait(secs(5.0));
        clock.reset();
        assert_eq!(clock.active(), Duration::ZERO);
        assert!(clock.wait_ready());
        assert_eq!(clock.wait_remaining(), None);
        clock.advance(start + secs(30.0));
        assert_eq!(clock.active(), Duration::ZERO);
    }

    #[test]
    fn wait_until_an_active_target() {
        let clock = RunClock::new();
        let start = Instant::now();
        clock.advance(start);
        clock.begin_wait(secs(0.5));
        assert!(!clock.wait_ready());
        assert_eq!(clock.wait_remaining(), Some(secs(0.5)));
        clock.advance(start + secs(0.25));
        assert!(!clock.wait_ready());
        assert_eq!(clock.wait_remaining(), Some(secs(0.25)));
        clock.advance(start + secs(0.75));
        assert!(clock.wait_ready());
        assert_eq!(clock.wait_remaining(), Some(Duration::ZERO));
        clock.clear_wait();
        assert!(clock.wait_ready());
        assert_eq!(clock.wait_remaining(), None);
    }

    #[test]
    fn wait_wall_deadline_rules() {
        let clock = RunClock::new();
        let start = Instant::now();
        clock.advance(start);
        assert_eq!(clock.wait_wall_deadline(start, true), None);

        clock.begin_wait(secs(0.5));
        assert_eq!(
            clock.wait_wall_deadline(start, true),
            Some(start + secs(0.5))
        );

        // A due wait wakes immediately only when pacing is not the wake source.
        clock.begin_wait(Duration::ZERO);
        assert_eq!(clock.wait_wall_deadline(start, true), Some(start));
        assert_eq!(clock.wait_wall_deadline(start, false), None);

        // A frozen clock never sets a deadline.
        clock.set_running(false);
        clock.begin_wait(secs(1.0));
        assert_eq!(clock.wait_wall_deadline(start, true), None);
    }

    #[test]
    fn timer_deadlines_convert_to_wall_time() {
        let clock = RunClock::new();
        let start = Instant::now();
        clock.advance(start);
        clock.advance(start + secs(2.0));
        assert_eq!(
            clock.wall_deadline(start + secs(2.0), secs(3.0)),
            Some(start + secs(3.0))
        );
        assert_eq!(
            clock.wall_deadline(start + secs(2.0), secs(1.0)),
            Some(start + secs(2.0))
        );
        clock.set_running(false);
        assert_eq!(clock.wall_deadline(start + secs(2.0), secs(3.0)), None);
    }
}
