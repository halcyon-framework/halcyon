// SPEC-HAL-046: Fixed-step scheduler driven by supplied frame timestamps.

use crate::core::app::{FrameReason, FrameTime};
use web_time::Instant;

/// A copyable virtual-time value.
///
/// The scheduler advances its stored value by the fixed duration of each
/// executed step.
#[derive(Debug, Clone, Copy, Default)]
pub struct VirtualTime(
    /// Virtual time in seconds.
    pub f64,
);

/// Identifier assigned to a job by its scheduler instance.
pub type SchedulerJobId = u64;

/// Counters and fixed-step settings exposed to jobs.
///
/// Each executed step updates the step count before jobs receive these
/// signals through [`HFContext`].
#[derive(Debug, Clone, Copy)]
pub struct SchedulerSignals {
    /// Sum of the pending steps above the per-run cap.
    ///
    /// The corresponding time stays in the accumulator, so later calls can
    /// count some of the same excess again.
    pub dropped_steps: u64,

    /// Total steps executed since scheduler creation
    pub total_steps: u64,

    /// Configured scheduler frequency in Hz
    pub sched_hz: f32,

    /// Fixed time step in seconds
    pub fixed_dt: f32,
}

/// An insertion-ordered buffer for scheduler events.
///
/// Jobs can add events through [`HFContext`]. The buffer can grow as
/// events are pushed and retains them across steps and runs until drained.
#[derive(Debug, Default)]
pub struct EventBus {
    events: Vec<SchedulerEvent>,
}

impl EventBus {
    /// Create a new empty event bus.
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    /// Push an event onto the bus.
    pub fn push(&mut self, event: SchedulerEvent) {
        self.events.push(event);
    }

    /// Removes all buffered events and yields them in insertion order.
    ///
    /// The returned iterator borrows the bus. Dropping it discards any
    /// removed events that have yet to be yielded.
    pub fn drain(&mut self) -> impl Iterator<Item = SchedulerEvent> + '_ {
        self.events.drain(..)
    }

    /// Returns `true` when the buffer contains no events.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

/// An event value carried by the scheduler's [`EventBus`].
#[derive(Debug, Clone)]
pub enum SchedulerEvent {
    /// Custom event with a static string identifier (for testing/debugging)
    Custom(
        /// Static string identifier carried by the event.
        &'static str,
    ),
}

/// Context passed to high-frequency jobs each fixed step.
pub struct HFContext<'a> {
    /// Fixed time step in seconds (always the same value)
    pub dt: f32,

    /// Current virtual time in seconds
    pub virtual_time: f64,

    /// Event bus for emitting events
    pub events: &'a mut EventBus,

    /// Scheduler signals (counters, config)
    pub signals: &'a SchedulerSignals,

    /// Actual frame dt from ticker (informational only)
    pub frame_tick_dt: f32,

    /// Why this frame was triggered
    pub frame_reason: FrameReason,

    /// UI frame counter
    pub frame_index: u64,

    /// ID of the job being run
    pub job_id: SchedulerJobId,
}

/// Fixed-step frequency and per-run catch-up limit.
#[derive(Debug, Clone, Copy)]
pub struct HighFreqSchedulerConfig {
    /// Target frequency in Hz (default 120.0)
    pub sched_hz: f32,

    /// Maximum fixed steps executed per call to [`HighFreqScheduler::run`].
    ///
    /// Excess pending steps contribute to [`SchedulerSignals::dropped_steps`]
    /// with their time still in the accumulator.
    pub max_catchup_steps: u32,
}

impl HighFreqSchedulerConfig {
    /// Default configuration: 120Hz with max 4 catchup steps.
    pub fn default_120hz() -> Self {
        Self {
            sched_hz:          120.0,
            max_catchup_steps: 4,
        }
    }
}

impl Default for HighFreqSchedulerConfig {
    fn default() -> Self {
        Self::default_120hz()
    }
}

struct HighFreqJob {
    id:       SchedulerJobId,
    active:   bool,
    callback: Box<dyn FnMut(&mut HFContext<'_>)>,
}

/// A fixed-step scheduler advanced by calls to [`Self::run`].
///
/// Jobs receive the fixed step duration, virtual time, and access to the
/// scheduler's event buffer.
pub struct HighFreqScheduler {
    config:       HighFreqSchedulerConfig,
    fixed_dt:     f32,
    virtual_time: VirtualTime,
    last_tick:    Option<Instant>,
    accumulator:  f32,
    next_job_id:  SchedulerJobId,
    jobs:         Vec<HighFreqJob>,
    signals:      SchedulerSignals,
    event_bus:    EventBus,
}

impl HighFreqScheduler {
    /// Creates an empty scheduler with the supplied configuration.
    ///
    /// Computes the step duration directly as `1.0 / config.sched_hz`.
    /// Virtual time and counters start at zero.
    pub fn new(config: HighFreqSchedulerConfig) -> Self {
        let fixed_dt = 1.0 / config.sched_hz;
        Self {
            config,
            fixed_dt,
            virtual_time: VirtualTime(0.0),
            last_tick: None,
            accumulator: 0.0,
            next_job_id: 1,
            jobs: Vec::new(),
            signals: SchedulerSignals {
                dropped_steps: 0,
                total_steps: 0,
                sched_hz: config.sched_hz,
                fixed_dt,
            },
            event_bus: EventBus::new(),
        }
    }

    /// Create a scheduler with default 120Hz configuration.
    pub fn default_120hz() -> Self {
        Self::new(HighFreqSchedulerConfig::default_120hz())
    }

    /// Appends a job and returns its assigned ID.
    ///
    /// Active jobs are called in registration order once per executed step.
    /// Use the ID with [`Self::remove`] to remove the job.
    pub fn register_hfj<F>(&mut self, f: F) -> SchedulerJobId
    where
        F: FnMut(&mut HFContext<'_>) + 'static,
    {
        let id = self.next_job_id;
        self.next_job_id += 1;
        self.jobs.push(HighFreqJob {
            id,
            active: true,
            callback: Box::new(f),
        });
        id
    }

    /// Removes jobs matching the supplied ID.
    ///
    /// If the job list is empty afterward, clears the last timestamp and
    /// accumulator. Keeps virtual time, counters, buffered events, and the
    /// next job ID.
    pub fn remove(&mut self, id: SchedulerJobId) {
        self.jobs.retain(|j| j.id != id);
        if self.jobs.is_empty() {
            self.last_tick = None;
            self.accumulator = 0.0;
        }
    }

    /// Returns true when at least one high-frequency job is registered.
    pub fn has_jobs(&self) -> bool {
        !self.jobs.is_empty()
    }

    /// Get the current virtual time.
    pub fn virtual_time(&self) -> VirtualTime {
        self.virtual_time
    }

    /// Get the current scheduler signals.
    pub fn signals(&self) -> &SchedulerSignals {
        &self.signals
    }

    /// Get access to the event bus (for draining events).
    pub fn event_bus(&self) -> &EventBus {
        &self.event_bus
    }

    /// Get mutable access to the event bus.
    pub fn event_bus_mut(&mut self) -> &mut EventBus {
        &mut self.event_bus
    }

    /// Runs the fixed steps due at the supplied frame timestamp, up to the cap.
    ///
    /// With no jobs, clears the last timestamp and accumulator. The first
    /// call with jobs after initialization or reset records the timestamp
    /// and runs zero steps. Subsequent calls accumulate the nonnegative
    /// timestamp difference, capped at `0.25` seconds per call.
    /// `frame_time.dt` is passed to jobs for information.
    ///
    /// The scheduler counts whole pending steps from the accumulator.
    /// Steps above the cap contribute to [`SchedulerSignals::dropped_steps`].
    /// Each executed step consumes one fixed duration, leaving any excess
    /// accumulated so a later call can count it again.
    ///
    /// Each step updates virtual time and `total_steps` before invoking
    /// active jobs in registration order.
    pub fn run(&mut self, frame_time: &FrameTime) {
        if self.jobs.is_empty() {
            self.last_tick = None;
            self.accumulator = 0.0;
            return;
        }

        // Establish the timestamp baseline when jobs first become available.
        let Some(last_tick) = self.last_tick else {
            self.last_tick = Some(frame_time.now);
            return;
        };

        // Limit the contribution of one elapsed interval to the accumulator.
        let frame_dt_sec = frame_time.now.saturating_duration_since(last_tick).as_secs_f32();
        let frame_dt_clamped = frame_dt_sec.min(0.25);
        self.last_tick = Some(frame_time.now);
        self.accumulator += frame_dt_clamped;

        // Count whole pending steps before applying the execution cap.
        let mut steps = (self.accumulator / self.fixed_dt).floor() as u32;
        if steps == 0 {
            return;
        }

        // Count the excess and retain its accumulated time.
        if steps > self.config.max_catchup_steps {
            self.signals.dropped_steps += (steps - self.config.max_catchup_steps) as u64;
            steps = self.config.max_catchup_steps;
        }

        // Advance step time and counters before handing the context to jobs.
        for _ in 0..steps {
            self.accumulator -= self.fixed_dt;
            self.virtual_time.0 += self.fixed_dt as f64;
            self.signals.total_steps += 1;

            for job in &mut self.jobs {
                if job.active {
                    let mut cx = HFContext {
                        dt:            self.fixed_dt,
                        virtual_time:  self.virtual_time.0,
                        events:        &mut self.event_bus,
                        signals:       &self.signals,
                        frame_tick_dt: frame_time.dt.as_secs_f32(),
                        frame_reason:  frame_time.reason,
                        frame_index:   frame_time.frame_index,
                        job_id:        job.id,
                    };
                    (job.callback)(&mut cx);
                }
            }
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};
    use web_time::Duration;

    /// Create a synthetic FrameTime for testing.
    fn make_frame_time(now: Instant, dt_ms: u64, frame_index: u64) -> FrameTime {
        FrameTime {
            now,
            dt: Duration::from_millis(dt_ms),
            frame_index,
            reason: FrameReason::Tick,
        }
    }

    #[test]
    fn test_scheduler_creation() {
        let scheduler = HighFreqScheduler::default_120hz();
        assert!((scheduler.fixed_dt - 1.0 / 120.0).abs() < 0.0001);
        assert_eq!(scheduler.virtual_time().0, 0.0);
        assert_eq!(scheduler.signals().total_steps, 0);
        assert_eq!(scheduler.signals().dropped_steps, 0);
    }

    #[test]
    fn test_scheduler_fixed_step() {
        let mut scheduler = HighFreqScheduler::default_120hz();

        // Track virtual times
        let times = Rc::new(RefCell::new(Vec::new()));
        let times_clone = times.clone();

        scheduler.register_hfj(move |cx| {
            times_clone.borrow_mut().push(cx.virtual_time);
        });

        let start = Instant::now();

        // First frame: initializes, no steps
        scheduler.run(&make_frame_time(start, 0, 0));
        assert!(times.borrow().is_empty());

        // Second frame: 16ms later (~2 steps at 120Hz)
        let frame2 = start + Duration::from_millis(16);
        scheduler.run(&make_frame_time(frame2, 16, 1));

        // At 120Hz, fixed_dt = 8.33ms, so 16ms = 1 step (floor)
        // Actually 16 / 8.33 = 1.92, floor = 1
        let recorded = times.borrow();
        assert_eq!(recorded.len(), 1);

        // Third frame: another 16ms
        drop(recorded);
        let frame3 = frame2 + Duration::from_millis(16);
        scheduler.run(&make_frame_time(frame3, 16, 2));

        // Accumulator had ~0.67 * 8.33ms leftover, plus 16ms = ~2.59 steps = 2
        let recorded = times.borrow();
        assert_eq!(recorded.len(), 3); // 1 + 2

        // Verify steps are exactly fixed_dt apart
        let dt = recorded[1] - recorded[0];
        assert!((dt - scheduler.fixed_dt as f64).abs() < 0.0001);
    }

    #[test]
    fn test_scheduler_catchup_cap() {
        let config = HighFreqSchedulerConfig {
            sched_hz:          120.0,
            max_catchup_steps: 4,
        };
        let mut scheduler = HighFreqScheduler::new(config);

        let step_count = Rc::new(RefCell::new(0u32));
        let step_clone = step_count.clone();

        scheduler.register_hfj(move |_cx| {
            *step_clone.borrow_mut() += 1;
        });

        let start = Instant::now();

        // First frame: init
        scheduler.run(&make_frame_time(start, 0, 0));

        // Simulate 80ms stall (would be ~9-10 steps at 120Hz)
        let frame2 = start + Duration::from_millis(80);
        scheduler.run(&make_frame_time(frame2, 80, 1));

        // Should be capped to max_catchup_steps (4)
        assert_eq!(*step_count.borrow(), 4);

        // Check dropped_steps incremented
        assert!(scheduler.signals().dropped_steps > 0);
    }

    #[test]
    fn test_scheduler_virtual_time_monotonic() {
        let mut scheduler = HighFreqScheduler::default_120hz();

        let times = Rc::new(RefCell::new(Vec::new()));
        let times_clone = times.clone();

        scheduler.register_hfj(move |cx| {
            times_clone.borrow_mut().push(cx.virtual_time);
        });

        let start = Instant::now();
        scheduler.run(&make_frame_time(start, 0, 0));

        // Run several frames
        for i in 1..10 {
            let frame = start + Duration::from_millis(i * 10);
            scheduler.run(&make_frame_time(frame, 10, i));
        }

        // Verify monotonic
        let recorded = times.borrow();
        for i in 1..recorded.len() {
            assert!(recorded[i] > recorded[i - 1]);
            // Verify exact fixed_dt increments
            let diff = recorded[i] - recorded[i - 1];
            assert!((diff - scheduler.fixed_dt as f64).abs() < 0.0001);
        }
    }

    #[test]
    fn test_scheduler_job_removal() {
        let mut scheduler = HighFreqScheduler::default_120hz();

        let count1 = Rc::new(RefCell::new(0u32));
        let count2 = Rc::new(RefCell::new(0u32));
        let c1 = count1.clone();
        let c2 = count2.clone();

        let id1 = scheduler.register_hfj(move |_| {
            *c1.borrow_mut() += 1;
        });
        let _id2 = scheduler.register_hfj(move |_| {
            *c2.borrow_mut() += 1;
        });

        let start = Instant::now();
        scheduler.run(&make_frame_time(start, 0, 0));

        let frame2 = start + Duration::from_millis(10);
        scheduler.run(&make_frame_time(frame2, 10, 1));

        let before1 = *count1.borrow();
        let before2 = *count2.borrow();
        assert!(before1 > 0);
        assert!(before2 > 0);

        // Remove first job
        scheduler.remove(id1);

        let frame3 = frame2 + Duration::from_millis(10);
        scheduler.run(&make_frame_time(frame3, 10, 2));

        // First job should not increment, second should
        assert_eq!(*count1.borrow(), before1);
        assert!(*count2.borrow() > before2);
    }

    #[test]
    fn test_scheduler_no_jobs_is_noop() {
        let mut scheduler = HighFreqScheduler::default_120hz();

        let start = Instant::now();
        scheduler.run(&make_frame_time(start, 0, 0));

        let frame2 = start + Duration::from_millis(16);
        scheduler.run(&make_frame_time(frame2, 16, 1));

        assert!(!scheduler.has_jobs());
        assert_eq!(scheduler.virtual_time().0, 0.0);
        assert_eq!(scheduler.signals().total_steps, 0);
        assert_eq!(scheduler.signals().dropped_steps, 0);
        assert_eq!(scheduler.accumulator, 0.0);
        assert!(scheduler.last_tick.is_none());
    }
}
