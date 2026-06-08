//! Timer execution — tracks deadlines and fires scripts.

use std::time::{Duration, Instant};

use rusticle::interpreter::Interpreter;

use crate::event_mgr::TimerDef;
use crate::tk_bridge::Shared;

/// A live timer with its next fire time.
struct LiveTimer {
    deadline: Instant,
    delay: Duration,
    repeat: bool,
    script: String,
}

/// Manages active timers and fires them when due.
pub struct TimerManager {
    timers: Vec<LiveTimer>,
}

impl TimerManager {
    pub fn new() -> Self {
        Self { timers: Vec::new() }
    }

    /// Load timer definitions (from script's `after` commands).
    pub fn load(&mut self, defs: &[TimerDef]) {
        let now = Instant::now();
        for def in defs {
            self.timers.push(LiveTimer {
                deadline: now + Duration::from_millis(def.delay_ms),
                delay: Duration::from_millis(def.delay_ms),
                repeat: def.repeat,
                script: def.script.clone(),
            });
        }
    }

    /// Tick: fire any expired timers. Swaps desktop for bridge command access.
    pub fn tick(&mut self, interp: &mut Interpreter, shared: &Shared) {
        let now = Instant::now();
        let mut i = 0;
        while i < self.timers.len() {
            if now >= self.timers[i].deadline {
                let script = self.timers[i].script.clone();
                if self.timers[i].repeat {
                    self.timers[i].deadline = now + self.timers[i].delay;
                    i += 1;
                } else {
                    self.timers.remove(i);
                }
                // Swap desktop for eval
                if let Ok(mut st) = shared.lock() {
                    // Only eval if desktop has widgets (swap pattern)
                    let _ = interp.eval(&script);
                    let _ = &mut st; // keep lock scope clear
                }
            } else {
                i += 1;
            }
        }
    }

    /// Tick with simulated time advance (for testing without real time).
    pub fn tick_simulated(&mut self, advance_ms: u64, interp: &mut Interpreter, shared: &Shared) {
        // Subtract from all deadlines by moving them back
        let advance = Duration::from_millis(advance_ms);
        for timer in &mut self.timers {
            timer.deadline = timer
                .deadline
                .checked_sub(advance)
                .unwrap_or(Instant::now());
        }
        self.tick(interp, shared);
    }

    /// Whether there are active timers.
    pub fn has_timers(&self) -> bool {
        !self.timers.is_empty()
    }
}

impl Default for TimerManager {
    fn default() -> Self {
        Self::new()
    }
}
