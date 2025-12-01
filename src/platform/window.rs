use crate::core::event::{
    KeyCode as HalcyonKeyCode, KeyState, Modifiers, PointerButton, PointerDevice, RawButtonState,
    RawInputEvent, WheelDelta, WindowEvent,
};
use crate::utils::coords::physical_xy_to_logical_point;
use crate::utils::math::Point;
use std::time::Instant;
use winit::event::{ElementState, MouseButton, WindowEvent as WinitWindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};
use winit::window::Window as WinitWindow;

/// Application window
pub struct Window {
    pub winit_window: WinitWindow,
    pub scale_factor: f32,
    last_cursor_pos: (f32, f32),
}

impl Window {
    pub fn new(event_loop: &EventLoop<()>, title: &str, width: u32, height: u32) -> Self {
        let window_attributes = WinitWindow::default_attributes()
            .with_title(title)
            .with_inner_size(winit::dpi::LogicalSize::new(width, height));

        let winit_window = event_loop.create_window(window_attributes).unwrap();

        let scale_factor = winit_window.scale_factor() as f32;

        Self {
            winit_window,
            scale_factor,
            last_cursor_pos: (0.0, 0.0),
        }
    }

    pub fn request_redraw(&self) {
        self.winit_window.request_redraw();
    }

    pub fn inner_size(&self) -> (f32, f32) {
        let size = self.winit_window.inner_size(); // PhysicalSize
        (
            size.width as f32 / self.scale_factor,
            size.height as f32 / self.scale_factor,
        )
    }

    pub fn update_cursor_pos(&mut self, x: f32, y: f32) {
        self.last_cursor_pos = (x, y);
    }

    pub fn last_cursor_pos(&self) -> (f32, f32) {
        self.last_cursor_pos
    }

    pub fn update_scale_factor(&mut self, scale_factor: f32) {
        self.scale_factor = scale_factor;
    }
}

// ============================================================================
// RFC-HAL-033: HalcyonEvent - Unified event wrapper for window and raw input
// ============================================================================

/// Convert winit ModifiersState to Halcyon Modifiers
pub fn convert_modifiers(modifiers: &winit::keyboard::ModifiersState) -> Modifiers {
    Modifiers {
        ctrl: modifiers.control_key(),
        alt: modifiers.alt_key(),
        shift: modifiers.shift_key(),
        meta: modifiers.super_key(),
    }
}

/// Unified event type from platform adapter
#[derive(Debug, Clone)]
pub enum HalcyonEvent {
    /// Window lifecycle events (resize, close, scale factor)
    Window(WindowEvent),
    /// Raw input events for fusion processing
    RawInput(RawInputEvent),
}

/// Convert winit events to HalcyonEvent (RFC-HAL-033)
/// Returns HalcyonEvent::Window for window lifecycle events,
/// and HalcyonEvent::RawInput for pointer/keyboard/focus events.
///
/// The `current_modifiers` parameter should be updated by tracking
/// `WindowEvent::ModifiersChanged` events in your event loop.
pub fn convert_window_event(
    event: &WinitWindowEvent,
    scale_factor: f32,
    last_cursor_pos: (f32, f32),
    current_modifiers: Modifiers,
) -> Option<HalcyonEvent> {
    let time = Instant::now();

    match event {
        // Window lifecycle events -> HalcyonEvent::Window
        // RFC-HAL-024 Stage 5: Use coords helper for Physical → Logical conversion
        WinitWindowEvent::Resized(size) => {
            let logical = physical_xy_to_logical_point(
                size.width as f64,
                size.height as f64,
                scale_factor as f64,
            );

            Some(HalcyonEvent::Window(WindowEvent::Resized {
                width: logical.x.round() as u32,
                height: logical.y.round() as u32,
            }))
        }

        WinitWindowEvent::CloseRequested => Some(HalcyonEvent::Window(WindowEvent::CloseRequested)),

        WinitWindowEvent::ScaleFactorChanged { scale_factor, .. } => {
            Some(HalcyonEvent::Window(WindowEvent::ScaleFactorChanged {
                scale_factor: *scale_factor as f32,
            }))
        }

        // Pointer events -> HalcyonEvent::RawInput
        // RFC-HAL-024 Stage 5: Use coords helper for Physical → Logical conversion
        WinitWindowEvent::CursorMoved { position, .. } => {
            let logical_pos =
                physical_xy_to_logical_point(position.x, position.y, scale_factor as f64);

            // Compute delta from last position (both in logical space)
            let delta = (
                logical_pos.x - last_cursor_pos.0,
                logical_pos.y - last_cursor_pos.1,
            );

            Some(HalcyonEvent::RawInput(RawInputEvent::PointerMoved {
                time,
                device: PointerDevice::Mouse,
                position: logical_pos,
                delta,
            }))
        }

        WinitWindowEvent::MouseInput { state, button, .. } => {
            let pointer_button = match button {
                MouseButton::Left => PointerButton::Primary,
                MouseButton::Right => PointerButton::Secondary,
                MouseButton::Middle => PointerButton::Auxiliary,
                _ => return None,
            };

            let button_state = match state {
                ElementState::Pressed => RawButtonState::Pressed,
                ElementState::Released => RawButtonState::Released,
            };

            Some(HalcyonEvent::RawInput(RawInputEvent::PointerButton {
                time,
                device: PointerDevice::Mouse,
                button: pointer_button,
                state: button_state,
                position: Point::new(last_cursor_pos.0, last_cursor_pos.1),
            }))
        }

        // RFC-HAL-024 Stage 5: Use coords helper for Physical → Logical conversion
        WinitWindowEvent::MouseWheel { delta, .. } => {
            let wheel_delta = match delta {
                winit::event::MouseScrollDelta::LineDelta(x, y) => WheelDelta::Lines(*x, *y),
                winit::event::MouseScrollDelta::PixelDelta(pos) => {
                    let logical = physical_xy_to_logical_point(pos.x, pos.y, scale_factor as f64);
                    WheelDelta::Pixels(logical.x, logical.y)
                }
            };

            Some(HalcyonEvent::RawInput(RawInputEvent::PointerWheel {
                time,
                device: PointerDevice::Mouse,
                delta: wheel_delta,
                position: Point::new(last_cursor_pos.0, last_cursor_pos.1),
            }))
        }

        // Keyboard events -> HalcyonEvent::RawInput
        WinitWindowEvent::KeyboardInput { event, .. } => {
            let key_code = match event.physical_key {
                PhysicalKey::Code(WinitKeyCode::Enter) => HalcyonKeyCode::Enter,
                PhysicalKey::Code(WinitKeyCode::Tab) => HalcyonKeyCode::Tab,
                PhysicalKey::Code(WinitKeyCode::Backspace) => HalcyonKeyCode::Backspace,
                PhysicalKey::Code(WinitKeyCode::Delete) => HalcyonKeyCode::Delete,
                PhysicalKey::Code(WinitKeyCode::ArrowLeft) => HalcyonKeyCode::Left,
                PhysicalKey::Code(WinitKeyCode::ArrowRight) => HalcyonKeyCode::Right,
                PhysicalKey::Code(WinitKeyCode::ArrowUp) => HalcyonKeyCode::Up,
                PhysicalKey::Code(WinitKeyCode::ArrowDown) => HalcyonKeyCode::Down,
                PhysicalKey::Code(WinitKeyCode::Home) => HalcyonKeyCode::Home,
                PhysicalKey::Code(WinitKeyCode::End) => HalcyonKeyCode::End,
                PhysicalKey::Code(WinitKeyCode::PageUp) => HalcyonKeyCode::PageUp,
                PhysicalKey::Code(WinitKeyCode::PageDown) => HalcyonKeyCode::PageDown,
                PhysicalKey::Code(WinitKeyCode::Escape) => HalcyonKeyCode::Escape,
                PhysicalKey::Code(WinitKeyCode::Space) => HalcyonKeyCode::Space,
                PhysicalKey::Code(WinitKeyCode::F1) => HalcyonKeyCode::F1,
                PhysicalKey::Code(WinitKeyCode::F2) => HalcyonKeyCode::F2,
                PhysicalKey::Code(WinitKeyCode::F3) => HalcyonKeyCode::F3,
                PhysicalKey::Code(WinitKeyCode::F4) => HalcyonKeyCode::F4,
                PhysicalKey::Code(WinitKeyCode::F5) => HalcyonKeyCode::F5,
                PhysicalKey::Code(WinitKeyCode::F6) => HalcyonKeyCode::F6,
                PhysicalKey::Code(WinitKeyCode::F7) => HalcyonKeyCode::F7,
                PhysicalKey::Code(WinitKeyCode::F8) => HalcyonKeyCode::F8,
                PhysicalKey::Code(WinitKeyCode::F9) => HalcyonKeyCode::F9,
                PhysicalKey::Code(WinitKeyCode::F10) => HalcyonKeyCode::F10,
                PhysicalKey::Code(WinitKeyCode::F11) => HalcyonKeyCode::F11,
                PhysicalKey::Code(WinitKeyCode::F12) => HalcyonKeyCode::F12,
                _ => {
                    // Try to get text input
                    if let Some(text) = &event.text {
                        if let Some(first_char) = text.chars().next() {
                            HalcyonKeyCode::Character(first_char)
                        } else {
                            return None;
                        }
                    } else {
                        return None;
                    }
                }
            };

            let key_state = match event.state {
                ElementState::Pressed => KeyState::Down,
                ElementState::Released => KeyState::Up,
            };

            Some(HalcyonEvent::RawInput(RawInputEvent::Key {
                time,
                key_code,
                state: key_state,
                repeat: event.repeat,
                modifiers: current_modifiers,
            }))
        }

        WinitWindowEvent::Focused(focused) => {
            Some(HalcyonEvent::RawInput(RawInputEvent::FocusChanged {
                time,
                focused: *focused,
            }))
        }

        _ => None,
    }
}

/// Create event loop
pub fn create_event_loop() -> EventLoop<()> {
    EventLoop::new().unwrap()
}

/// Set control flow for event loop
pub fn set_control_flow(control_flow: &mut ControlFlow) {
    *control_flow = ControlFlow::Wait;
}
