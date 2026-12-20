//! Active-time one-shot and repeating callbacks for API version 2.
//!
//! Every timer stores its next fire time as [`Duration`] of *active* time on
//! the window's [`crate::clock::RunClock`], never as a wall-clock instant. The
//! clock freezes with the window, so a paused project neither fires overdue
//! timers nor catches up in a burst when it resumes. A repeating timer is
//! rescheduled from the current active time (`now + interval`) rather than from
//! its previous deadline, and each poll yields at most one fire per timer.
//!
//! Callbacks run on the window's main Lua state, like menu callbacks. They may
//! create, cancel, pause, or clear timers; no store borrow is held while one
//! runs.

use std::collections::BTreeMap;
use std::time::Duration;

use mlua::{Function, Lua, RegistryKey};

/// Options accepted by `timers.every`.
#[derive(Clone, Copy, Default)]
pub struct TimerOptions {
    /// Fire immediately instead of after one interval.
    pub immediate: bool,
    /// Stop after this many fires (`None` repeats forever).
    pub count: Option<u32>,
}

struct Timer {
    /// Active-time deadline of the next fire.
    next_active: Duration,
    interval: Duration,
    repeating: bool,
    /// Fires left for a bounded repeating timer (`None` = endless).
    remaining_count: Option<u32>,
    paused: bool,
    /// Active time left when the timer was paused.
    paused_remaining: Option<Duration>,
    callback: RegistryKey,
}

/// All timers owned by one window.
pub struct TimerStore {
    next_id: u64,
    timers: BTreeMap<u64, Timer>,
}

impl TimerStore {
    pub fn new() -> Self {
        Self {
            next_id: 0,
            timers: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.timers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.timers.is_empty()
    }

    fn allocate(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Register a one-shot timer due `delay` active seconds from `now`.
    pub fn after(
        &mut self,
        lua: &Lua,
        now: Duration,
        delay: Duration,
        callback: Function,
    ) -> mlua::Result<u64> {
        self.insert(lua, now + delay, delay, false, None, callback)
    }

    /// Register a repeating timer. `immediate` schedules the first fire at
    /// `now`; otherwise it is one interval away.
    pub fn every(
        &mut self,
        lua: &Lua,
        now: Duration,
        interval: Duration,
        callback: Function,
        options: TimerOptions,
    ) -> mlua::Result<u64> {
        let next_active = if options.immediate {
            now
        } else {
            now + interval
        };
        self.insert(lua, next_active, interval, true, options.count, callback)
    }

    fn insert(
        &mut self,
        lua: &Lua,
        next_active: Duration,
        interval: Duration,
        repeating: bool,
        remaining_count: Option<u32>,
        callback: Function,
    ) -> mlua::Result<u64> {
        let callback = lua.create_registry_value(callback)?;
        let id = self.allocate();
        self.timers.insert(
            id,
            Timer {
                next_active,
                interval,
                repeating,
                remaining_count,
                paused: false,
                paused_remaining: None,
                callback,
            },
        );
        Ok(id)
    }

    /// Remove a timer. Returns false when the id is unknown or already done.
    pub fn cancel(&mut self, lua: &Lua, id: u64) -> bool {
        match self.timers.remove(&id) {
            Some(timer) => {
                let _ = lua.remove_registry_value(timer.callback);
                true
            }
            None => false,
        }
    }

    /// Freeze a timer's remaining active time. Pausing twice is harmless.
    pub fn pause(&mut self, now: Duration, id: u64) -> bool {
        match self.timers.get_mut(&id) {
            Some(timer) => {
                if !timer.paused {
                    timer.paused = true;
                    timer.paused_remaining = Some(timer.next_active.saturating_sub(now));
                }
                true
            }
            None => false,
        }
    }

    /// Restart a paused timer with the active time it had left.
    pub fn resume(&mut self, now: Duration, id: u64) -> bool {
        match self.timers.get_mut(&id) {
            Some(timer) => {
                if timer.paused {
                    timer.paused = false;
                    let remaining = timer.paused_remaining.take().unwrap_or(timer.interval);
                    timer.next_active = now + remaining;
                }
                true
            }
            None => false,
        }
    }

    /// Active seconds until the next fire, or `None` for unknown/finished ids.
    pub fn remaining(&self, now: Duration, id: u64) -> Option<Duration> {
        self.timers.get(&id).map(|timer| {
            if timer.paused {
                timer.paused_remaining.unwrap_or(Duration::ZERO)
            } else {
                timer.next_active.saturating_sub(now)
            }
        })
    }

    /// Drop every timer but keep allocating fresh ids for the rest of the run.
    pub fn clear(&mut self, lua: &Lua) {
        for (_, timer) in std::mem::take(&mut self.timers) {
            let _ = lua.remove_registry_value(timer.callback);
        }
    }

    /// Drop every timer and restart id allocation (a new script run).
    pub fn reset(&mut self, lua: &Lua) {
        self.clear(lua);
        self.next_id = 0;
    }

    /// Earliest deadline among timers that are not paused.
    pub fn next_deadline(&self) -> Option<Duration> {
        self.timers
            .values()
            .filter(|timer| !timer.paused)
            .map(|timer| timer.next_active)
            .min()
    }

    /// Ids due at `now`, ordered by deadline and then id. Paused timers are
    /// skipped; each timer appears at most once even after a long gap.
    pub fn due_ids(&self, now: Duration) -> Vec<u64> {
        let mut due: Vec<(Duration, u64)> = self
            .timers
            .iter()
            .filter(|(_, timer)| !timer.paused && timer.next_active <= now)
            .map(|(id, timer)| (timer.next_active, *id))
            .collect();
        due.sort_unstable();
        due.into_iter().map(|(_, id)| id).collect()
    }

    /// Resolve a timer's callback without removing or rescheduling it.
    pub fn function(&self, lua: &Lua, id: u64) -> Option<Function> {
        let timer = self.timers.get(&id)?;
        lua.registry_value::<Function>(&timer.callback).ok()
    }

    /// Account for one fire before running its callback: one-shots and the last
    /// fire of a counted repeater are removed, other repeaters are rescheduled
    /// from `now` so a paused project cannot produce a backlog.
    pub fn prepare_fire(&mut self, id: u64, now: Duration, lua: &Lua) -> bool {
        let Some(timer) = self.timers.get(&id) else {
            return false;
        };
        let finished = !timer.repeating || timer.remaining_count.is_some_and(|count| count <= 1);
        if finished {
            if let Some(timer) = self.timers.remove(&id) {
                let _ = lua.remove_registry_value(timer.callback);
            }
        } else if let Some(timer) = self.timers.get_mut(&id) {
            timer.next_active = now + timer.interval;
            if let Some(count) = timer.remaining_count.as_mut() {
                *count -= 1;
            }
        }
        true
    }
}

impl Default for TimerStore {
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

    fn callback(lua: &Lua) -> Function {
        lua.create_function(|_, ()| Ok(())).expect("callback")
    }

    #[test]
    fn a_one_shot_fires_once() {
        let lua = Lua::new();
        let mut store = TimerStore::new();
        let now = secs(1.0);
        let id = store
            .after(&lua, now, secs(0.5), callback(&lua))
            .expect("after");
        assert_eq!(store.len(), 1);
        assert!(store.due_ids(secs(1.4)).is_empty());
        assert_eq!(store.due_ids(secs(1.5)), vec![id]);
        assert_eq!(store.remaining(secs(1.5), id), Some(Duration::ZERO));
        assert!(store.prepare_fire(id, secs(1.5), &lua));
        assert!(!store.prepare_fire(id, secs(1.5), &lua));
        assert_eq!(store.len(), 0);
        assert_eq!(store.remaining(secs(1.5), id), None);
        assert!(!store.cancel(&lua, id));
    }

    #[test]
    fn a_counted_repeater_stops_after_its_count() {
        let lua = Lua::new();
        let mut store = TimerStore::new();
        let now = Duration::ZERO;
        let id = store
            .every(
                &lua,
                now,
                secs(1.0),
                callback(&lua),
                TimerOptions {
                    immediate: false,
                    count: Some(3),
                },
            )
            .expect("every");
        for expected in 0..3 {
            let at = secs(1.0 * (expected + 1) as f64);
            assert_eq!(store.due_ids(at), vec![id]);
            assert!(store.prepare_fire(id, at, &lua));
        }
        assert_eq!(store.len(), 0);
        assert!(store.due_ids(secs(100.0)).is_empty());
    }

    #[test]
    fn an_endless_repeater_reschedules_from_now() {
        let lua = Lua::new();
        let mut store = TimerStore::new();
        let id = store
            .every(
                &lua,
                Duration::ZERO,
                secs(1.0),
                callback(&lua),
                TimerOptions::default(),
            )
            .expect("every");
        // A long frozen gap must not produce a backlog: one fire per poll.
        assert_eq!(store.due_ids(secs(10.0)), vec![id]);
        assert!(store.prepare_fire(id, secs(10.0), &lua));
        assert!(store.due_ids(secs(10.0)).is_empty());
        assert_eq!(store.remaining(secs(10.0), id), Some(secs(1.0)));
        assert_eq!(store.due_ids(secs(11.0)), vec![id]);
    }

    #[test]
    fn immediate_repeaters_fire_at_creation_time() {
        let lua = Lua::new();
        let mut store = TimerStore::new();
        let now = secs(4.0);
        let id = store
            .every(
                &lua,
                now,
                secs(2.0),
                callback(&lua),
                TimerOptions {
                    immediate: true,
                    count: None,
                },
            )
            .expect("every");
        assert_eq!(store.due_ids(now), vec![id]);
        assert_eq!(store.remaining(now, id), Some(Duration::ZERO));
    }

    #[test]
    fn pause_and_resume_keep_the_remaining_active_time() {
        let lua = Lua::new();
        let mut store = TimerStore::new();
        let id = store
            .after(&lua, secs(1.0), secs(2.0), callback(&lua))
            .expect("after");
        assert!(store.pause(secs(1.5), id));
        assert_eq!(store.remaining(secs(99.0), id), Some(secs(1.5)));
        assert!(store.due_ids(secs(99.0)).is_empty());
        assert_eq!(store.next_deadline(), None);
        assert!(store.resume(secs(10.0), id));
        assert_eq!(store.remaining(secs(10.0), id), Some(secs(1.5)));
        assert_eq!(store.due_ids(secs(11.5)), vec![id]);
        assert!(!store.pause(secs(0.0), 999));
        assert!(!store.resume(secs(0.0), 999));
    }

    #[test]
    fn due_ids_are_ordered_by_deadline_then_id() {
        let lua = Lua::new();
        let mut store = TimerStore::new();
        let late = store
            .after(&lua, Duration::ZERO, secs(2.0), callback(&lua))
            .expect("late");
        let early_a = store
            .after(&lua, Duration::ZERO, secs(1.0), callback(&lua))
            .expect("early a");
        let early_b = store
            .after(&lua, Duration::ZERO, secs(1.0), callback(&lua))
            .expect("early b");
        assert_eq!(store.due_ids(secs(5.0)), vec![early_a, early_b, late]);
    }

    #[test]
    fn clear_and_reset_release_every_timer() {
        let lua = Lua::new();
        let mut store = TimerStore::new();
        store
            .after(&lua, Duration::ZERO, secs(1.0), callback(&lua))
            .expect("after");
        store
            .every(
                &lua,
                Duration::ZERO,
                secs(1.0),
                callback(&lua),
                TimerOptions::default(),
            )
            .expect("every");
        store.clear(&lua);
        assert!(store.is_empty());
        let next = store
            .after(&lua, Duration::ZERO, secs(1.0), callback(&lua))
            .expect("after");
        assert_eq!(next, 3, "clear keeps allocating fresh ids");

        store.reset(&lua);
        assert!(store.is_empty());
        let restarted = store
            .after(&lua, Duration::ZERO, secs(1.0), callback(&lua))
            .expect("after");
        assert_eq!(restarted, 1, "reset starts a new run");
    }

    #[test]
    fn callbacks_are_resolved_for_due_ids() {
        let lua = Lua::new();
        let mut store = TimerStore::new();
        let id = store
            .after(&lua, Duration::ZERO, secs(1.0), callback(&lua))
            .expect("after");
        assert!(store.function(&lua, id).is_some());
        assert!(store.function(&lua, id + 1).is_none());
        assert!(store.cancel(&lua, id));
        assert!(store.function(&lua, id).is_none());
    }
}
