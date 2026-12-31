//! Passive accounting of actual Screen updates, independent of sample telemetry.

use web_time::Instant;

pub(super) struct ScreenRate {
    window_start: Instant,
    count:        u64,
    rounded:      u64,
    caption:      String,
}

impl ScreenRate {
    pub fn new() -> Self {
        Self {
            window_start: Instant::now(),
            count:        0,
            rounded:      0,
            caption:      "  0 screen updates/s".into(),
        }
    }

    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Called once by Screen::update. Sampling never requests another update.
    pub fn record_update(&mut self) -> bool {
        self.count += 1;
        let now = Instant::now();
        let elapsed = now.duration_since(self.window_start).as_secs_f64();
        if elapsed < 0.5 {
            return false;
        }
        let rounded = (self.count as f64 / elapsed).round_ties_even() as u64;
        self.count = 0;
        self.window_start = now;
        if rounded == self.rounded {
            return false;
        }
        self.rounded = rounded;
        self.caption = format!("{rounded:>3} screen updates/s");
        true
    }
}
