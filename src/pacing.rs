use std::cell::Cell;
use std::time::{Duration, Instant};

use crate::config;

pub struct PacingState {
    pub speed: Cell<u8>,
    pub fast: Cell<bool>,
    pub stamps: Cell<u32>,
    /// Drawing work units processed this frame (for the telemetry overlay).
    pub ops: Cell<u64>,
    pub frame_start: Cell<Instant>,
    // ── Flipbook frame clock ──
    pub interval: Cell<Duration>,
    pub next_frame: Cell<Option<Instant>>,
}

impl PacingState {
    pub fn new() -> Self {
        Self {
            speed: Cell::new(config::DEFAULT_SPEED),
            fast: Cell::new(false),
            stamps: Cell::new(0),
            ops: Cell::new(0),
            frame_start: Cell::new(Instant::now()),
            interval: Cell::new(Duration::from_secs_f64(1.0 / config::DEFAULT_FPS as f64)),
            next_frame: Cell::new(None),
        }
    }

    pub fn set_fps(&self, fps: u32) {
        let fps = fps.clamp(config::MIN_FPS, config::MAX_FPS);
        self.interval.set(Duration::from_secs_f64(1.0 / fps as f64));
    }

    /// True when the pending deadline has elapsed (or there is none).
    /// Clears the deadline on the way through so it fires exactly once.
    pub fn ready(&self) -> bool {
        match self.next_frame.get() {
            None => true,
            Some(t) => {
                if Instant::now() >= t {
                    self.next_frame.set(None);
                    true
                } else {
                    false
                }
            }
        }
    }

    /// Schedule the next frame one interval from now.
    /// Deliberately not `prev_deadline + interval`: a slow frame drops
    /// instead of causing a catch-up burst.
    pub fn schedule_next(&self) {
        self.next_frame
            .set(Some(Instant::now() + self.interval.get()));
    }

    pub fn wait_until(&self) -> Option<Instant> {
        self.next_frame.get()
    }

    pub fn tick(&self) -> bool {
        self.ops.set(self.ops.get() + 1);
        if self.fast.get() {
            return true;
        }
        let s = self.speed.get();
        if s == 0 {
            if self.frame_start.get().elapsed()
                >= Duration::from_millis(config::INSTANT_FRAME_BUDGET_MS)
            {
                return true;
            }
        } else {
            let index = (s as usize - 1).min(config::SPEED_BUDGETS.len() - 1);
            if self.stamps.get() >= config::SPEED_BUDGETS[index] {
                return true;
            }
        }
        self.stamps.set(self.stamps.get() + 1);
        false
    }

    pub fn reset_frame(&self) {
        self.stamps.set(0);
        self.ops.set(0);
        self.frame_start.set(Instant::now());
    }
}
