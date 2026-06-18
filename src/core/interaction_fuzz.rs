//! SPEC-HAL-346 in-process interaction command driver.

use std::collections::BTreeSet;
use std::ops::Range;
use std::time::{Duration, Instant};

use crate::core::event::{
    FusedInputEvent, KeyCode, KeyState, Modifiers, PointerButton, PointerDevice, RawButtonState,
    RawInputEvent, WheelDelta, WindowId,
};
use crate::core::input_fusion::InputFusion;
use crate::core::math::Point;

#[derive(Debug, Clone, Copy)]
pub struct InteractionDriverConfig {
    pub window_id: WindowId,
    pub default_pointer_device: PointerDevice,
    pub tick_step: Duration,
}

impl Default for InteractionDriverConfig {
    fn default() -> Self {
        Self {
            window_id: WindowId::PRIMARY,
            default_pointer_device: PointerDevice::Mouse,
            tick_step: Duration::from_millis(1),
        }
    }
}

#[derive(Debug, Clone)]
pub enum InteractionCommand {
    PointerMove {
        x: f32,
        y: f32,
    },
    PointerDown {
        x: f32,
        y: f32,
        button: PointerButton,
    },
    PointerUp {
        x: f32,
        y: f32,
        button: PointerButton,
    },
    WheelPixels {
        x: f32,
        y: f32,
        delta_x: f32,
        delta_y: f32,
    },
    WheelLines {
        x: f32,
        y: f32,
        delta_x: f32,
        delta_y: f32,
    },
    KeyDown {
        key_code: KeyCode,
        modifiers: Modifiers,
        repeat: bool,
    },
    KeyUp {
        key_code: KeyCode,
        modifiers: Modifiers,
    },
    TextInput {
        text: String,
        modifiers: Modifiers,
    },
    Frame {
        count: u32,
    },
    Reconcile,
    SetWindowSize {
        width: f32,
        height: f32,
    },
    SetScaleFactor {
        scale_factor: f32,
    },
}

impl InteractionCommand {
    pub fn pointer_move(x: f32, y: f32) -> Self {
        Self::PointerMove { x, y }
    }

    pub fn pointer_down(x: f32, y: f32) -> Self {
        Self::PointerDown {
            x,
            y,
            button: PointerButton::Primary,
        }
    }

    pub fn pointer_up(x: f32, y: f32) -> Self {
        Self::PointerUp {
            x,
            y,
            button: PointerButton::Primary,
        }
    }

    pub fn frame() -> Self {
        Self::Frame { count: 1 }
    }
}

#[derive(Debug, Clone)]
pub enum InteractionIntentCommand {
    MovePointerTo {
        target: Point,
        path_policy: PointerPathPolicy,
    },
    DragPointerTo {
        from: Point,
        to: Point,
        button: PointerButton,
        path_policy: PointerPathPolicy,
    },
}

impl InteractionIntentCommand {
    pub fn move_pointer_to(x: f32, y: f32, path_policy: PointerPathPolicy) -> Self {
        Self::MovePointerTo {
            target: Point::new(x, y),
            path_policy,
        }
    }

    pub fn drag_pointer_to(
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        path_policy: PointerPathPolicy,
    ) -> Self {
        Self::DragPointerTo {
            from: Point::new(from_x, from_y),
            to: Point::new(to_x, to_y),
            button: PointerButton::Primary,
            path_policy,
        }
    }

    fn path_policy(&self) -> &PointerPathPolicy {
        match self {
            Self::MovePointerTo { path_policy, .. } | Self::DragPointerTo { path_policy, .. } => {
                path_policy
            }
        }
    }

    fn command_class(&self) -> IntentCommandClass {
        match self {
            Self::MovePointerTo { .. } => IntentCommandClass::MovePointerTo,
            Self::DragPointerTo { .. } => IntentCommandClass::DragPointerTo,
        }
    }
}

#[derive(Debug, Clone)]
pub enum PointerPathPolicy {
    Instant,
    Linear {
        steps: u32,
    },
    Jittered {
        steps: u32,
        amplitude: f32,
        seed: u64,
    },
    EdgeAware {
        approach: PointerApproach,
        steps: u32,
    },
    OvershootCorrect {
        overshoot: f32,
        correction_steps: u32,
    },
    HoverPause {
        steps: u32,
        hover_frames: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PointerApproach {
    HorizontalFirst,
    VerticalFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PointerFramePolicy {
    SameFrameCoalesced,
    FrameSeparated,
    ThresholdCrossing,
    HoverSettled { frames: u32 },
    ReconcileSeparated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PointerPathSegment {
    Approach,
    Move,
    PreDownHover,
    Press,
    PreThresholdDrag,
    ThresholdCrossing,
    PostThresholdDrag,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IntentCommandClass {
    MovePointerTo,
    DragPointerTo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PointerPathPolicyClass {
    Instant,
    Linear,
    Jittered,
    EdgeAware,
    OvershootCorrect,
    HoverPause,
}

impl From<&PointerPathPolicy> for PointerPathPolicyClass {
    fn from(value: &PointerPathPolicy) -> Self {
        match value {
            PointerPathPolicy::Instant => Self::Instant,
            PointerPathPolicy::Linear { .. } => Self::Linear,
            PointerPathPolicy::Jittered { .. } => Self::Jittered,
            PointerPathPolicy::EdgeAware { .. } => Self::EdgeAware,
            PointerPathPolicy::OvershootCorrect { .. } => Self::OvershootCorrect,
            PointerPathPolicy::HoverPause { .. } => Self::HoverPause,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EndpointTeleportationMode {
    EndpointTeleportation,
    SampledPath,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoverageKey {
    IntentCommandClass(IntentCommandClass),
    PointerPathPolicyClass(PointerPathPolicyClass),
    PointerFramePolicy(PointerFramePolicy),
    PointerPathSegment(PointerPathSegment),
    ThresholdCrossing,
    EndpointTeleportationMode(EndpointTeleportationMode),
}

#[derive(Debug, Clone, Default)]
pub struct InteractionCoverage {
    keys: BTreeSet<CoverageKey>,
}

impl InteractionCoverage {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_intent_trace(&mut self, trace: &IntentTraceStep) {
        self.keys.insert(CoverageKey::IntentCommandClass(
            trace.intent_command.command_class(),
        ));
        self.keys.insert(CoverageKey::PointerPathPolicyClass(
            PointerPathPolicyClass::from(&trace.path_policy),
        ));

        let movement_samples = trace
            .expansion_steps
            .iter()
            .filter(|step| matches!(step.command, InteractionCommand::PointerMove { .. }))
            .count();
        let teleportation_mode =
            if movement_samples <= 1 && matches!(trace.path_policy, PointerPathPolicy::Instant) {
                EndpointTeleportationMode::EndpointTeleportation
            } else {
                EndpointTeleportationMode::SampledPath
            };
        self.keys
            .insert(CoverageKey::EndpointTeleportationMode(teleportation_mode));

        for step in trace.expansion_steps.iter() {
            self.keys
                .insert(CoverageKey::PointerFramePolicy(step.frame_policy));
            self.keys
                .insert(CoverageKey::PointerPathSegment(step.segment));
            if step.segment == PointerPathSegment::ThresholdCrossing {
                self.keys.insert(CoverageKey::ThresholdCrossing);
            }
        }
    }

    pub fn contains(&self, key: &CoverageKey) -> bool {
        self.keys.contains(key)
    }

    pub fn total_keys(&self) -> usize {
        self.keys.len()
    }

    pub fn keys(&self) -> impl Iterator<Item = &CoverageKey> {
        self.keys.iter()
    }
}

#[derive(Debug, Clone)]
pub struct PrimitiveTraceStep {
    pub primitive_step_index: usize,
    pub command: InteractionCommand,
    pub fused_events: Vec<FusedInputEvent>,
}

#[derive(Debug, Clone)]
pub struct IntentExpansionStep {
    pub primitive_offset: usize,
    pub command: InteractionCommand,
    pub segment: PointerPathSegment,
    pub frame_policy: PointerFramePolicy,
}

#[derive(Debug, Clone)]
pub struct IntentTraceStep {
    pub intent_index: usize,
    pub intent_command: InteractionIntentCommand,
    pub path_policy: PointerPathPolicy,
    pub primitive_command_range: Range<usize>,
    pub expansion_steps: Vec<IntentExpansionStep>,
}

#[derive(Debug)]
pub struct InteractionDriver {
    config: InteractionDriverConfig,
    fusion: InputFusion,
    base_time: Instant,
    tick: u64,
    pointer_pos: Point,
    fused_events: Vec<FusedInputEvent>,
    next_intent_index: usize,
    intent_trace: Vec<IntentTraceStep>,
    coverage: InteractionCoverage,
    next_primitive_step_index: usize,
    primitive_trace: Vec<PrimitiveTraceStep>,
}

impl InteractionDriver {
    pub fn new() -> Self {
        Self::with_config(InteractionDriverConfig::default())
    }

    pub fn with_config(config: InteractionDriverConfig) -> Self {
        Self {
            config,
            fusion: InputFusion::new(),
            base_time: Instant::now(),
            tick: 0,
            pointer_pos: Point::zero(),
            fused_events: Vec::new(),
            next_intent_index: 0,
            intent_trace: Vec::new(),
            coverage: InteractionCoverage::new(),
            next_primitive_step_index: 0,
            primitive_trace: Vec::new(),
        }
    }

    pub fn execute(&mut self, command: InteractionCommand) -> Vec<FusedInputEvent> {
        self.execute_traced(command)
    }

    pub fn execute_all<I>(&mut self, commands: I) -> Vec<FusedInputEvent>
    where
        I: IntoIterator<Item = InteractionCommand>,
    {
        let start = self.fused_events.len();
        for command in commands {
            self.execute_traced(command);
        }
        self.fused_events[start..].to_vec()
    }

    pub fn execute_intent(
        &mut self,
        intent_command: InteractionIntentCommand,
    ) -> Vec<FusedInputEvent> {
        let fused_start = self.fused_events.len();
        let intent_index = self.next_intent_index;
        self.next_intent_index += 1;

        let primitive_start = self.next_primitive_step_index;
        let path_policy = intent_command.path_policy().clone();
        let expansion_steps = self.expand_intent(&intent_command);

        for step in expansion_steps.iter() {
            self.execute_traced(step.command.clone());
        }

        let primitive_end = self.next_primitive_step_index;
        let trace_step = IntentTraceStep {
            intent_index,
            intent_command,
            path_policy,
            primitive_command_range: primitive_start..primitive_end,
            expansion_steps,
        };
        self.coverage.record_intent_trace(&trace_step);
        self.intent_trace.push(trace_step);

        self.fused_events[fused_start..].to_vec()
    }

    pub fn drain_fused(&mut self) -> Vec<FusedInputEvent> {
        std::mem::take(&mut self.fused_events)
    }

    pub fn flush(&mut self) {
        self.fusion.flush(&mut self.fused_events);
    }

    pub fn fused_events(&self) -> &[FusedInputEvent] {
        &self.fused_events
    }

    pub fn intent_trace(&self) -> &[IntentTraceStep] {
        &self.intent_trace
    }

    pub fn drain_intent_trace(&mut self) -> Vec<IntentTraceStep> {
        std::mem::take(&mut self.intent_trace)
    }

    pub fn coverage(&self) -> &InteractionCoverage {
        &self.coverage
    }

    pub fn primitive_trace(&self) -> &[PrimitiveTraceStep] {
        &self.primitive_trace
    }

    pub fn drain_primitive_trace(&mut self) -> Vec<PrimitiveTraceStep> {
        std::mem::take(&mut self.primitive_trace)
    }

    pub fn pointer_position(&self) -> Point {
        self.pointer_pos
    }

    fn execute_traced(&mut self, command: InteractionCommand) -> Vec<FusedInputEvent> {
        let fused_start = self.fused_events.len();
        let primitive_step_index = self.next_primitive_step_index;
        self.next_primitive_step_index += 1;

        self.apply(command.clone());

        let fused_events = self.fused_events[fused_start..].to_vec();
        self.primitive_trace.push(PrimitiveTraceStep {
            primitive_step_index,
            command,
            fused_events: fused_events.clone(),
        });
        fused_events
    }

    fn apply(&mut self, command: InteractionCommand) {
        match command {
            InteractionCommand::PointerMove { x, y } => {
                let next = Point::new(x, y);
                let delta = (next.x - self.pointer_pos.x, next.y - self.pointer_pos.y);
                let time = self.next_time();
                self.pointer_pos = next;
                self.push_raw(RawInputEvent::PointerMoved {
                    window_id: self.config.window_id,
                    time,
                    device: self.config.default_pointer_device,
                    position: next,
                    delta,
                });
            }
            InteractionCommand::PointerDown { x, y, button } => {
                let position = Point::new(x, y);
                let time = self.next_time();
                self.pointer_pos = position;
                self.push_raw(RawInputEvent::PointerButton {
                    window_id: self.config.window_id,
                    time,
                    device: self.config.default_pointer_device,
                    button,
                    state: RawButtonState::Pressed,
                    position,
                });
            }
            InteractionCommand::PointerUp { x, y, button } => {
                let position = Point::new(x, y);
                let time = self.next_time();
                self.pointer_pos = position;
                self.push_raw(RawInputEvent::PointerButton {
                    window_id: self.config.window_id,
                    time,
                    device: self.config.default_pointer_device,
                    button,
                    state: RawButtonState::Released,
                    position,
                });
            }
            InteractionCommand::WheelPixels {
                x,
                y,
                delta_x,
                delta_y,
            } => {
                self.push_wheel(x, y, WheelDelta::Pixels(delta_x, delta_y));
            }
            InteractionCommand::WheelLines {
                x,
                y,
                delta_x,
                delta_y,
            } => {
                self.push_wheel(x, y, WheelDelta::Lines(delta_x, delta_y));
            }
            InteractionCommand::KeyDown {
                key_code,
                modifiers,
                repeat,
            } => {
                let time = self.next_time();
                self.push_raw(RawInputEvent::Key {
                    window_id: self.config.window_id,
                    time,
                    key_code,
                    state: KeyState::Down,
                    repeat,
                    modifiers,
                });
            }
            InteractionCommand::KeyUp {
                key_code,
                modifiers,
            } => {
                let time = self.next_time();
                self.push_raw(RawInputEvent::Key {
                    window_id: self.config.window_id,
                    time,
                    key_code,
                    state: KeyState::Up,
                    repeat: false,
                    modifiers,
                });
            }
            InteractionCommand::TextInput { text, modifiers } => {
                let time = self.next_time();
                self.push_raw(RawInputEvent::TextInput {
                    window_id: self.config.window_id,
                    time,
                    text,
                    modifiers,
                });
            }
            InteractionCommand::Frame { count } => {
                for _ in 0..count {
                    self.flush();
                    self.advance_tick();
                }
            }
            InteractionCommand::Reconcile => {
                self.flush();
                self.advance_tick();
            }
            InteractionCommand::SetWindowSize { width, height } => {
                self.push_raw(RawInputEvent::Resize {
                    window_id: self.config.window_id,
                    width,
                    height,
                });
            }
            InteractionCommand::SetScaleFactor { scale_factor } => {
                self.fusion.set_scale_factor(scale_factor);
                self.advance_tick();
            }
        }
    }

    fn expand_intent(&self, intent_command: &InteractionIntentCommand) -> Vec<IntentExpansionStep> {
        match intent_command {
            InteractionIntentCommand::MovePointerTo {
                target,
                path_policy,
            } => {
                let mut steps = Vec::new();
                self.expand_pointer_path(
                    self.pointer_pos,
                    *target,
                    path_policy,
                    PointerPathSegment::Move,
                    &mut steps,
                );
                steps
            }
            InteractionIntentCommand::DragPointerTo {
                from,
                to,
                button,
                path_policy,
            } => {
                let mut steps = Vec::new();
                self.expand_pointer_path(
                    self.pointer_pos,
                    *from,
                    path_policy,
                    PointerPathSegment::Approach,
                    &mut steps,
                );
                push_expansion_step(
                    &mut steps,
                    InteractionCommand::PointerDown {
                        x: from.x,
                        y: from.y,
                        button: *button,
                    },
                    PointerPathSegment::Press,
                    PointerFramePolicy::FrameSeparated,
                );
                push_frame_policy_boundary(
                    &mut steps,
                    PointerPathSegment::Press,
                    PointerFramePolicy::FrameSeparated,
                );
                self.expand_drag_path(*from, *to, path_policy, &mut steps);
                push_expansion_step(
                    &mut steps,
                    InteractionCommand::PointerUp {
                        x: to.x,
                        y: to.y,
                        button: *button,
                    },
                    PointerPathSegment::Release,
                    PointerFramePolicy::FrameSeparated,
                );
                steps
            }
        }
    }

    fn expand_drag_path(
        &self,
        from: Point,
        to: Point,
        path_policy: &PointerPathPolicy,
        out: &mut Vec<IntentExpansionStep>,
    ) {
        let samples = pointer_path_samples(from, to, path_policy);
        let mut threshold_crossed = false;
        for (sample, mut frame_policy) in samples {
            let distance = sample.distance(from);
            let segment = if !threshold_crossed && distance >= FUSION_DRAG_DISTANCE_THRESHOLD {
                threshold_crossed = true;
                frame_policy = PointerFramePolicy::ThresholdCrossing;
                PointerPathSegment::ThresholdCrossing
            } else if threshold_crossed {
                PointerPathSegment::PostThresholdDrag
            } else {
                PointerPathSegment::PreThresholdDrag
            };
            push_pointer_sample(out, sample, segment, frame_policy);
        }
    }

    fn expand_pointer_path(
        &self,
        from: Point,
        to: Point,
        path_policy: &PointerPathPolicy,
        segment: PointerPathSegment,
        out: &mut Vec<IntentExpansionStep>,
    ) {
        for (sample, frame_policy) in pointer_path_samples(from, to, path_policy) {
            push_pointer_sample(out, sample, segment, frame_policy);
        }
    }

    fn push_wheel(&mut self, x: f32, y: f32, delta: WheelDelta) {
        let position = Point::new(x, y);
        let time = self.next_time();
        self.pointer_pos = position;
        self.push_raw(RawInputEvent::PointerWheel {
            window_id: self.config.window_id,
            time,
            device: self.config.default_pointer_device,
            delta,
            position,
        });
    }

    fn push_raw(&mut self, raw: RawInputEvent) {
        self.fusion.process_raw(raw, &mut self.fused_events);
    }

    fn next_time(&mut self) -> Instant {
        let time = self.base_time + self.config.tick_step.mul_f64(self.tick as f64);
        self.tick += 1;
        time
    }

    fn advance_tick(&mut self) {
        self.tick += 1;
    }
}

const FUSION_DRAG_DISTANCE_THRESHOLD: f32 = 4.0;

fn push_pointer_sample(
    out: &mut Vec<IntentExpansionStep>,
    sample: Point,
    segment: PointerPathSegment,
    frame_policy: PointerFramePolicy,
) {
    push_expansion_step(
        out,
        InteractionCommand::PointerMove {
            x: sample.x,
            y: sample.y,
        },
        segment,
        frame_policy,
    );
    push_frame_policy_boundary(out, segment, frame_policy);
}

fn push_frame_policy_boundary(
    out: &mut Vec<IntentExpansionStep>,
    segment: PointerPathSegment,
    frame_policy: PointerFramePolicy,
) {
    match frame_policy {
        PointerFramePolicy::SameFrameCoalesced => {}
        PointerFramePolicy::FrameSeparated | PointerFramePolicy::ThresholdCrossing => {
            push_expansion_step(out, InteractionCommand::frame(), segment, frame_policy);
        }
        PointerFramePolicy::HoverSettled { frames } => {
            if frames > 0 {
                push_expansion_step(
                    out,
                    InteractionCommand::Frame { count: frames },
                    segment,
                    frame_policy,
                );
            }
        }
        PointerFramePolicy::ReconcileSeparated => {
            push_expansion_step(out, InteractionCommand::Reconcile, segment, frame_policy);
        }
    }
}

fn push_expansion_step(
    out: &mut Vec<IntentExpansionStep>,
    command: InteractionCommand,
    segment: PointerPathSegment,
    frame_policy: PointerFramePolicy,
) {
    let primitive_offset = out.len();
    out.push(IntentExpansionStep {
        primitive_offset,
        command,
        segment,
        frame_policy,
    });
}

fn pointer_path_samples(
    from: Point,
    to: Point,
    path_policy: &PointerPathPolicy,
) -> Vec<(Point, PointerFramePolicy)> {
    match path_policy {
        PointerPathPolicy::Instant => {
            vec![(to, PointerFramePolicy::SameFrameCoalesced)]
        }
        PointerPathPolicy::Linear { steps } => linear_samples(
            from,
            to,
            (*steps).max(1),
            PointerFramePolicy::FrameSeparated,
        ),
        PointerPathPolicy::Jittered {
            steps,
            amplitude,
            seed,
        } => jittered_samples(from, to, (*steps).max(1), *amplitude, *seed),
        PointerPathPolicy::EdgeAware { approach, steps } => {
            edge_aware_samples(from, to, *approach, (*steps).max(2))
        }
        PointerPathPolicy::OvershootCorrect {
            overshoot,
            correction_steps,
        } => overshoot_samples(from, to, *overshoot, (*correction_steps).max(1)),
        PointerPathPolicy::HoverPause {
            steps,
            hover_frames,
        } => {
            let mut samples = linear_samples(
                from,
                to,
                (*steps).max(1),
                PointerFramePolicy::FrameSeparated,
            );
            if let Some(last) = samples.last_mut() {
                last.1 = PointerFramePolicy::HoverSettled {
                    frames: *hover_frames,
                };
            }
            samples
        }
    }
}

fn linear_samples(
    from: Point,
    to: Point,
    steps: u32,
    frame_policy: PointerFramePolicy,
) -> Vec<(Point, PointerFramePolicy)> {
    (1..=steps)
        .map(|step| {
            let t = step as f32 / steps as f32;
            (interpolate_point(from, to, t), frame_policy)
        })
        .collect()
}

fn jittered_samples(
    from: Point,
    to: Point,
    steps: u32,
    amplitude: f32,
    seed: u64,
) -> Vec<(Point, PointerFramePolicy)> {
    (1..=steps)
        .map(|step| {
            let t = step as f32 / steps as f32;
            let mut point = interpolate_point(from, to, t);
            if step != steps {
                let jitter = deterministic_jitter(seed, step);
                point.x += jitter.0 * amplitude;
                point.y += jitter.1 * amplitude;
            }
            (point, PointerFramePolicy::FrameSeparated)
        })
        .collect()
}

fn edge_aware_samples(
    from: Point,
    to: Point,
    approach: PointerApproach,
    steps: u32,
) -> Vec<(Point, PointerFramePolicy)> {
    let corner = match approach {
        PointerApproach::HorizontalFirst => Point::new(to.x, from.y),
        PointerApproach::VerticalFirst => Point::new(from.x, to.y),
    };
    let first_steps = steps / 2;
    let second_steps = steps - first_steps;
    let mut samples = linear_samples(
        from,
        corner,
        first_steps.max(1),
        PointerFramePolicy::FrameSeparated,
    );
    samples.extend(linear_samples(
        corner,
        to,
        second_steps.max(1),
        PointerFramePolicy::FrameSeparated,
    ));
    samples
}

fn overshoot_samples(
    from: Point,
    to: Point,
    overshoot: f32,
    correction_steps: u32,
) -> Vec<(Point, PointerFramePolicy)> {
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let length = (dx * dx + dy * dy).sqrt();
    if length == 0.0 {
        return vec![(to, PointerFramePolicy::FrameSeparated)];
    }
    let overshoot_target = Point::new(
        to.x + dx / length * overshoot,
        to.y + dy / length * overshoot,
    );
    let mut samples = linear_samples(
        from,
        overshoot_target,
        correction_steps,
        PointerFramePolicy::FrameSeparated,
    );
    samples.extend(linear_samples(
        overshoot_target,
        to,
        correction_steps,
        PointerFramePolicy::ReconcileSeparated,
    ));
    samples
}

fn interpolate_point(from: Point, to: Point, t: f32) -> Point {
    Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t)
}

fn deterministic_jitter(seed: u64, step: u32) -> (f32, f32) {
    let mut state = seed ^ ((step as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    state ^= state >> 30;
    state = state.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    state ^= state >> 27;
    state = state.wrapping_mul(0x94D0_49BB_1331_11EB);
    state ^= state >> 31;

    let x = (((state & 0xffff) as f32) / 32767.5) - 1.0;
    let y = ((((state >> 16) & 0xffff) as f32) / 32767.5) - 1.0;
    (x, y)
}

impl Default for InteractionDriver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_move_is_coalesced_until_frame() {
        let mut driver = InteractionDriver::new();

        let immediate = driver.execute(InteractionCommand::pointer_move(10.0, 20.0));
        assert!(immediate.is_empty());

        let flushed = driver.execute(InteractionCommand::frame());
        assert_eq!(flushed.len(), 1);
        match &flushed[0] {
            FusedInputEvent::PointerMove {
                pos,
                delta,
                buttons,
                ..
            } => {
                assert_eq!((pos.x, pos.y), (10.0, 20.0));
                assert_eq!(*delta, (10.0, 20.0));
                assert!(!buttons.any_pressed());
            }
            other => panic!("expected PointerMove, got {other:?}"),
        }
    }

    #[test]
    fn pointer_down_flushes_pending_move_before_press() {
        let mut driver = InteractionDriver::new();

        let events = driver.execute_all([
            InteractionCommand::pointer_move(10.0, 20.0),
            InteractionCommand::pointer_down(10.0, 20.0),
        ]);

        assert_eq!(events.len(), 2);
        assert!(matches!(events[0], FusedInputEvent::PointerMove { .. }));
        assert!(matches!(events[1], FusedInputEvent::PointerDown { .. }));
    }

    #[test]
    fn drag_trace_uses_input_fusion_lifecycle() {
        let mut driver = InteractionDriver::new();

        let events = driver.execute_all([
            InteractionCommand::pointer_move(10.0, 10.0),
            InteractionCommand::frame(),
            InteractionCommand::pointer_down(10.0, 10.0),
            InteractionCommand::pointer_move(15.0, 10.0),
            InteractionCommand::pointer_move(25.0, 10.0),
            InteractionCommand::pointer_up(25.0, 10.0),
        ]);

        assert_eq!(events.len(), 7);
        assert!(matches!(events[0], FusedInputEvent::PointerMove { .. }));
        assert!(matches!(events[1], FusedInputEvent::PointerDown { .. }));
        assert!(matches!(events[2], FusedInputEvent::DragStart { .. }));
        assert!(matches!(events[3], FusedInputEvent::DragUpdate { .. }));
        assert!(matches!(events[4], FusedInputEvent::DragUpdate { .. }));
        assert!(matches!(events[5], FusedInputEvent::DragEnd { .. }));
        assert!(matches!(events[6], FusedInputEvent::PointerUp { .. }));

        match &events[2] {
            FusedInputEvent::DragStart { origin, .. } => {
                assert_eq!((origin.x, origin.y), (10.0, 10.0));
            }
            other => panic!("expected DragStart, got {other:?}"),
        }

        match &events[4] {
            FusedInputEvent::DragUpdate {
                origin,
                current,
                delta,
                ..
            } => {
                assert_eq!((origin.x, origin.y), (10.0, 10.0));
                assert_eq!((current.x, current.y), (25.0, 10.0));
                assert_eq!(*delta, (10.0, 0.0));
            }
            other => panic!("expected coalesced DragUpdate, got {other:?}"),
        }
    }

    #[test]
    fn primitive_trace_records_command_steps_and_emitted_events() {
        let mut driver = InteractionDriver::new();

        let immediate = driver.execute(InteractionCommand::pointer_move(10.0, 20.0));
        assert!(immediate.is_empty());

        let flushed = driver.execute(InteractionCommand::frame());
        assert_eq!(flushed.len(), 1);

        let trace = driver.primitive_trace();
        assert_eq!(trace.len(), 2);
        assert_eq!(trace[0].primitive_step_index, 0);
        assert_eq!(trace[1].primitive_step_index, 1);

        match &trace[0].command {
            InteractionCommand::PointerMove { x, y } => {
                assert_eq!((*x, *y), (10.0, 20.0));
            }
            other => panic!("expected PointerMove command, got {other:?}"),
        }
        assert!(trace[0].fused_events.is_empty());

        assert!(matches!(
            trace[1].command,
            InteractionCommand::Frame { count: 1 }
        ));
        assert_eq!(trace[1].fused_events.len(), 1);
        assert!(matches!(
            trace[1].fused_events[0],
            FusedInputEvent::PointerMove { .. }
        ));
    }

    #[test]
    fn primitive_trace_drain_does_not_reset_step_index() {
        let mut driver = InteractionDriver::new();

        driver.execute(InteractionCommand::pointer_down(5.0, 6.0));
        let drained = driver.drain_primitive_trace();
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].primitive_step_index, 0);
        assert!(driver.primitive_trace().is_empty());

        driver.execute(InteractionCommand::pointer_up(5.0, 6.0));
        let trace = driver.primitive_trace();
        assert_eq!(trace.len(), 1);
        assert_eq!(trace[0].primitive_step_index, 1);
        assert!(matches!(
            trace[0].command,
            InteractionCommand::PointerUp { .. }
        ));
    }

    #[test]
    fn linear_pointer_intent_records_frame_separated_expansion() {
        let mut driver = InteractionDriver::new();

        let events = driver.execute_intent(InteractionIntentCommand::move_pointer_to(
            30.0,
            0.0,
            PointerPathPolicy::Linear { steps: 3 },
        ));

        assert_eq!(events.len(), 3);
        assert_eq!(driver.primitive_trace().len(), 6);

        let intent_trace = driver.intent_trace();
        assert_eq!(intent_trace.len(), 1);
        assert_eq!(intent_trace[0].intent_index, 0);
        assert_eq!(intent_trace[0].primitive_command_range, 0..6);
        assert_eq!(intent_trace[0].expansion_steps.len(), 6);

        for pair in intent_trace[0].expansion_steps.chunks_exact(2) {
            assert!(matches!(
                pair[0].command,
                InteractionCommand::PointerMove { .. }
            ));
            assert!(matches!(
                pair[1].command,
                InteractionCommand::Frame { count: 1 }
            ));
            assert_eq!(pair[0].segment, PointerPathSegment::Move);
            assert_eq!(pair[0].frame_policy, PointerFramePolicy::FrameSeparated);
        }

        match &events[2] {
            FusedInputEvent::PointerMove { pos, delta, .. } => {
                assert_eq!((pos.x, pos.y), (30.0, 0.0));
                assert_eq!(*delta, (10.0, 0.0));
            }
            other => panic!("expected PointerMove, got {other:?}"),
        }
    }

    #[test]
    fn drag_intent_records_threshold_crossing_segment() {
        let mut driver = InteractionDriver::new();

        driver.execute_intent(InteractionIntentCommand::drag_pointer_to(
            0.0,
            0.0,
            10.0,
            0.0,
            PointerPathPolicy::Linear { steps: 5 },
        ));

        let intent_trace = driver.intent_trace();
        assert_eq!(intent_trace.len(), 1);
        assert!(
            intent_trace[0]
                .expansion_steps
                .iter()
                .any(|step| step.segment == PointerPathSegment::Press
                    && matches!(step.command, InteractionCommand::PointerDown { .. }))
        );
        assert!(intent_trace[0].expansion_steps.iter().any(|step| {
            step.segment == PointerPathSegment::ThresholdCrossing
                && step.frame_policy == PointerFramePolicy::ThresholdCrossing
        }));
        assert!(
            intent_trace[0]
                .expansion_steps
                .iter()
                .any(|step| step.segment == PointerPathSegment::Release
                    && matches!(step.command, InteractionCommand::PointerUp { .. }))
        );
    }

    #[test]
    fn pointer_intent_records_sampled_path_coverage() {
        let mut driver = InteractionDriver::new();

        driver.execute_intent(InteractionIntentCommand::move_pointer_to(
            30.0,
            0.0,
            PointerPathPolicy::Linear { steps: 3 },
        ));

        let coverage = driver.coverage();
        assert!(coverage.contains(&CoverageKey::IntentCommandClass(
            IntentCommandClass::MovePointerTo
        )));
        assert!(coverage.contains(&CoverageKey::PointerPathPolicyClass(
            PointerPathPolicyClass::Linear
        )));
        assert!(coverage.contains(&CoverageKey::PointerFramePolicy(
            PointerFramePolicy::FrameSeparated
        )));
        assert!(coverage.contains(&CoverageKey::PointerPathSegment(PointerPathSegment::Move)));
        assert!(coverage.contains(&CoverageKey::EndpointTeleportationMode(
            EndpointTeleportationMode::SampledPath
        )));
    }

    #[test]
    fn instant_pointer_intent_records_endpoint_teleportation_coverage() {
        let mut driver = InteractionDriver::new();

        driver.execute_intent(InteractionIntentCommand::move_pointer_to(
            30.0,
            0.0,
            PointerPathPolicy::Instant,
        ));

        let coverage = driver.coverage();
        assert!(coverage.contains(&CoverageKey::PointerPathPolicyClass(
            PointerPathPolicyClass::Instant
        )));
        assert!(coverage.contains(&CoverageKey::PointerFramePolicy(
            PointerFramePolicy::SameFrameCoalesced
        )));
        assert!(coverage.contains(&CoverageKey::EndpointTeleportationMode(
            EndpointTeleportationMode::EndpointTeleportation
        )));
    }

    #[test]
    fn drag_intent_records_threshold_crossing_coverage() {
        let mut driver = InteractionDriver::new();

        driver.execute_intent(InteractionIntentCommand::drag_pointer_to(
            0.0,
            0.0,
            10.0,
            0.0,
            PointerPathPolicy::Linear { steps: 5 },
        ));

        let coverage = driver.coverage();
        assert!(coverage.contains(&CoverageKey::IntentCommandClass(
            IntentCommandClass::DragPointerTo
        )));
        assert!(coverage.contains(&CoverageKey::PointerPathSegment(
            PointerPathSegment::ThresholdCrossing
        )));
        assert!(coverage.contains(&CoverageKey::ThresholdCrossing));
    }
}
