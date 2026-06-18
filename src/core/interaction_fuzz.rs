//! SPEC-HAL-346 in-process interaction command driver.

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
pub struct PrimitiveTraceStep {
    pub primitive_step_index: usize,
    pub command: InteractionCommand,
    pub fused_events: Vec<FusedInputEvent>,
}

#[derive(Debug)]
pub struct InteractionDriver {
    config: InteractionDriverConfig,
    fusion: InputFusion,
    base_time: Instant,
    tick: u64,
    pointer_pos: Point,
    fused_events: Vec<FusedInputEvent>,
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

    pub fn drain_fused(&mut self) -> Vec<FusedInputEvent> {
        std::mem::take(&mut self.fused_events)
    }

    pub fn flush(&mut self) {
        self.fusion.flush(&mut self.fused_events);
    }

    pub fn fused_events(&self) -> &[FusedInputEvent] {
        &self.fused_events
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
}
