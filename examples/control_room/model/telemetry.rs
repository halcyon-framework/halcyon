use halcyon::widgets::sparkline::LineSeries;
use std::{collections::VecDeque, sync::Arc};

const HISTORY_SECONDS: f64 = 7200.0;
const ARCHIVE_STEP: f64 = 20.0;
const ARCHIVE_INTERVALS: usize = 360;
const START: f64 = 12.0 * 3600.0 + 55.0 * 60.0;
pub(super) const CAPACITY: usize = ARCHIVE_INTERVALS + 2;
pub(crate) const DISPLAY_DOMAINS: [(f64, f64); 4] = [(78.3, 87.5), (62.6, 65.75), (404.4, 410.6), (1.65, 4.9)];
pub(crate) const CHANNEL_POINTS: [super::PointId; 4] = [super::PointId(4), super::PointId(2), super::PointId(6), super::PointId(8)];

// A stable, correlated sample path, independent of display cadence and window.
// Each stream has its own integer identity; interpolation joins archived knots.
pub(super) fn irregular(seconds: f64, stream: u64) -> f64 {
    let position = seconds / ARCHIVE_STEP;
    let index = position.floor() as i64;
    let knot = |index: i64| {
        let hash = |step: i64| {
            let mut value = (step as u64).wrapping_add(stream.wrapping_mul(0x9e3779b97f4a7c15));
            value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
            ((value ^ (value >> 31)) >> 11) as f64 / ((1_u64 << 53) - 1) as f64 * 2.0 - 1.0
        };
        (hash(index - 1) + 2.0 * hash(index) + hash(index + 1)) * 0.25
    };
    let t = position - position.floor();
    let smooth = t * t * (3.0 - 2.0 * t);
    knot(index) + (knot(index + 1) - knot(index)) * smooth
}

// Irregular, time-aligned local paths ending at the board's initial readings.
// The last 30 minutes contain the rise, gentle oscillation, steady flow and
// vibration dip/recovery visible on the console. These are sample data, not a feed.
const PATH: [(f64, [f64; 4]); 18] = [
    (-7200.0, [77.8, 63.9, 406.5, 2.92]),
    (-6300.0, [78.5, 64.4, 407.2, 2.87]),
    (-5400.0, [78.1, 64.1, 407.8, 2.96]),
    (-4500.0, [79.7, 64.5, 408.2, 2.90]),
    (-3600.0, [80.8, 63.8, 407.5, 3.02]),
    (-2700.0, [80.3, 64.2, 408.0, 3.05]),
    (-2100.0, [81.2, 64.0, 407.7, 3.00]),
    (-1800.0, [81.6, 63.9, 407.4, 2.96]),
    (-1560.0, [82.0, 64.3, 407.8, 2.88]),
    (-1280.0, [82.7, 64.0, 407.9, 2.62]),
    (-1060.0, [82.5, 64.5, 408.3, 2.50]),
    (-880.0, [83.3, 64.15, 408.4, 2.47]),
    (-650.0, [84.3, 64.4, 407.9, 2.52]),
    (-440.0, [84.8, 64.1, 408.2, 2.63]),
    (-230.0, [85.6, 64.4, 408.1, 2.76]),
    (-90.0, [86.0, 64.15, 407.9, 2.81]),
    (-30.0, [86.3, 64.22, 408.05, 2.83]),
    (0.0, [86.4, 64.3, 408.0, 2.84]),
];

fn values_at(relative: f64) -> [f64; 4] {
    if relative <= 0.0 {
        let upper = PATH.partition_point(|(time, _)| *time < relative);
        if upper == 0 {
            return PATH[0].1;
        }

        if upper == PATH.len() || PATH[upper].0 == relative {
            return PATH[upper.min(PATH.len() - 1)].1;
        }

        let (before, after) = (PATH[upper - 1], PATH[upper]);
        let t = (relative - before.0) / (after.0 - before.0);
        return std::array::from_fn(|channel| {
            let base = before.1[channel] + (after.1[channel] - before.1[channel]) * t;
            let variation = irregular(relative, channel as u64 + 1) * [0.65, 0.9, 0.32, 1.6][channel];
            base + variation * (std::f64::consts::PI * t).sin()
        });
    }

    // Independent deterministic knot streams continue from the exact initial
    // values. Sampling cadence changes storage, never the underlying path.
    let initial = PATH[PATH.len() - 1].1;
    std::array::from_fn(|channel| {
        let stream = channel as u64 + 1;
        let variation = (irregular(relative, stream) - irregular(0.0, stream)) * [0.45, 0.5, 1.2, 0.4][channel];
        initial[channel] + variation
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sample {
    pub seconds: f64,
    pub values:  [f64; 4],
}

#[derive(Debug, Clone)]
pub(crate) struct Telemetry {
    pub samples:        Arc<VecDeque<Sample>>,
    pub series:         [LineSeries; 4],
    pub revision:       u64,
    pub paused:         bool,
    pub window_seconds: f64,
    pub elapsed:        f64,
    live_tail:          bool,
}

impl Default for Telemetry {
    fn default() -> Self {
        let samples: VecDeque<Sample> = (0..=ARCHIVE_INTERVALS)
            .map(|i| {
                let relative = -((ARCHIVE_INTERVALS - i) as f64) * ARCHIVE_STEP;
                Sample {
                    seconds: START + relative,
                    values:  values_at(relative),
                }
            })
            .collect();
        let series = std::array::from_fn(|channel| {
            LineSeries::new(samples.iter().map(|sample| (sample.seconds, sample.values[channel])).collect::<Vec<_>>()).expect("finite ordered local samples")
        });
        Self {
            samples: Arc::new(samples),
            series,
            revision: 1,
            paused: false,
            window_seconds: 1800.0,
            elapsed: 0.0,
            live_tail: false,
        }
    }
}

impl Telemetry {
    pub fn relative_seconds(&self, seconds: f64) -> f64 {
        seconds - START
    }

    pub fn tick(&mut self, elapsed: f64) -> bool {
        if self.paused || !elapsed.is_finite() || elapsed <= 0.0 {
            return false;
        }

        let next = self.elapsed + elapsed;
        let seconds = START + next;
        if !seconds.is_finite() || seconds <= self.samples.back().expect("seeded history").seconds {
            return false;
        }

        let samples = Arc::make_mut(&mut self.samples);
        if self.live_tail {
            samples.pop_back();
        }

        let last_bucket = (next / ARCHIVE_STEP).floor();
        let first_bucket = ((self.elapsed / ARCHIVE_STEP).floor() + 1.0).max(last_bucket - ARCHIVE_INTERVALS as f64);
        if first_bucket <= last_bucket {
            let count = ((last_bucket - first_bucket) as usize).min(ARCHIVE_INTERVALS);
            for index in 0..=count {
                let relative = (first_bucket + index as f64) * ARCHIVE_STEP;
                samples.push_back(Sample {
                    seconds: START + relative,
                    values:  values_at(relative),
                });
            }
        }

        self.elapsed = next;
        self.live_tail = samples.back().expect("archive history").seconds < seconds;
        if self.live_tail {
            samples.push_back(Sample {
                seconds,
                values: values_at(next),
            });
        }

        // Keep the sample on or just before the rolling left boundary, so all
        // three views can interpolate it. Fast ticks replace only the live tail.
        let start = seconds - HISTORY_SECONDS;
        while samples.len() > 1 && samples[1].seconds <= start {
            samples.pop_front();
        }

        debug_assert!(samples.len() <= CAPACITY);
        self.series = std::array::from_fn(|channel| {
            LineSeries::new(samples.iter().map(|sample| (sample.seconds, sample.values[channel])).collect::<Vec<_>>()).expect("finite ordered local history")
        });
        self.revision += 1;
        true
    }

    pub fn visible(&self) -> Vec<Sample> {
        self.window(self.window_seconds)
    }

    pub fn window(&self, window_seconds: f64) -> Vec<Sample> {
        let end = self.samples.back().expect("seeded history").seconds;
        let start = end - window_seconds;
        let first = self
            .samples
            .iter()
            .position(|sample| sample.seconds >= start)
            .expect("the latest value belongs to the window");
        let mut visible = Vec::with_capacity(self.samples.len() - first + 1);
        if first > 0 && self.samples[first].seconds > start {
            let (before, after) = (self.samples[first - 1], self.samples[first]);
            let t = (start - before.seconds) / (after.seconds - before.seconds);
            visible.push(Sample {
                seconds: start,
                values:  std::array::from_fn(|channel| before.values[channel] + (after.values[channel] - before.values[channel]) * t),
            });
        }

        visible.extend(self.samples.iter().skip(first).copied());
        visible
    }
}
