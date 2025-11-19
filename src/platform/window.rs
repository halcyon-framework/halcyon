use crate::core::event::{
    Event, KeyCode as HalcyonKeyCode, KeyEvent, Modifiers, PointerButton, PointerEvent,
    PointerEventKind, WindowEvent,
};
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

/// Convert winit events to Halcyon events (RFC-HAL-009)
pub fn convert_window_event(
    event: &WinitWindowEvent,
    scale_factor: f32,
    last_cursor_pos: (f32, f32),
) -> Option<Event> {
    match event {
        WinitWindowEvent::Resized(size) => {
            let logical_width = (size.width as f32 / scale_factor).round() as u32;
            let logical_height = (size.height as f32 / scale_factor).round() as u32;

            Some(Event::Window(WindowEvent::Resized {
                width: logical_width,
                height: logical_height,
            }))
        }

        WinitWindowEvent::CloseRequested => Some(Event::Window(WindowEvent::CloseRequested)),

        WinitWindowEvent::ScaleFactorChanged { scale_factor, .. } => {
            Some(Event::Window(WindowEvent::ScaleFactorChanged {
                scale_factor: *scale_factor as f32,
            }))
        }

        WinitWindowEvent::CursorMoved { position, .. } => {
            let global_x = position.x as f32 / scale_factor;
            let global_y = position.y as f32 / scale_factor;

            Some(Event::Pointer(PointerEvent {
                global_pos: (global_x, global_y),
                local_pos: (global_x, global_y), // Will be updated by event router
                kind: PointerEventKind::Move,
                button: None,
                modifiers: Modifiers::default(), // TODO: Extract from winit
            }))
        }

        WinitWindowEvent::MouseInput { state, button, .. } => {
            let pointer_button = match button {
                MouseButton::Left => PointerButton::Primary,
                MouseButton::Right => PointerButton::Secondary,
                MouseButton::Middle => PointerButton::Auxiliary,
                _ => return None,
            };

            let kind = match state {
                ElementState::Pressed => PointerEventKind::Down,
                ElementState::Released => PointerEventKind::Up,
            };

            Some(Event::Pointer(PointerEvent {
                global_pos: last_cursor_pos,
                local_pos: last_cursor_pos, // Will be updated by event router
                kind,
                button: Some(pointer_button),
                modifiers: Modifiers::default(),
            }))
        }

        WinitWindowEvent::MouseWheel { delta, .. } => {
            let (delta_x, delta_y) = match delta {
                winit::event::MouseScrollDelta::LineDelta(x, y) => (*x * 20.0, *y * 20.0),
                winit::event::MouseScrollDelta::PixelDelta(pos) => {
                    (pos.x as f32 / scale_factor, pos.y as f32 / scale_factor)
                }
            };

            Some(Event::Pointer(PointerEvent {
                global_pos: last_cursor_pos,
                local_pos: last_cursor_pos,
                kind: PointerEventKind::Scroll { delta_x, delta_y },
                button: None,
                modifiers: Modifiers::default(),
            }))
        }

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

            let is_down = event.state == ElementState::Pressed;
            let text = if is_down {
                event.text.as_ref().map(|s| s.to_string())
            } else {
                None
            };

            Some(Event::Key(KeyEvent {
                key_code,
                is_down,
                is_repeat: event.repeat,
                modifiers: Modifiers::default(), // TODO: Extract from winit
                text,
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
