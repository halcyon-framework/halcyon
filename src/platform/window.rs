use crate::core::event::{
    KeyCode as HalcyonKeyCode, KeyState, Modifiers, PointerButton, PointerDevice, RawButtonState,
    RawInputEvent, WheelDelta, WindowEvent, WindowId,
};
use crate::core::math::Point;
use crate::core::signal_bus::SignalEndpoint;
use crate::utils::coords::physical_xy_to_logical_point;
use std::time::Instant;
use winit::event::{ElementState, MouseButton, WindowEvent as WinitWindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window as WinitWindow, WindowAttributes};

/// Application window — OS transport binding only.
///
/// # MWA Authority Boundary (SPEC-HAL-082A, BINDING)
///
/// This struct is **transport-only**. It provides:
/// - OS window handle (winit_window)
/// - Scale factor for coordinate conversion
/// - Cursor position tracking for event conversion
/// - Optional signal endpoint for cross-window communication (SPEC-HAL-161)
///
/// This struct **MUST NOT** own, control, or reference:
/// - Compositor (INV-MW-006)
/// - Renderer (INV-MW-006)
/// - WidgetTree (INV-MW-006)
/// - Layout roots (INV-MW-006)
/// - Focus or capture state (INV-MW-006)
/// - EventRouter (INV-MW-006)
///
/// Any field added here that grants semantic authority violates SPEC-HAL-082A
/// and the MWA closure. Such changes require explicit SPEC amendment.
///
/// # SPEC-HAL-161: SignalEndpoint
///
/// The `signal_endpoint` field is a **pure data handle** for addressing.
/// It does NOT grant authority (INV-XWIN-001). It is used only for:
/// - Identifying this window as a signal target
/// - Private channel subscription at window creation
///
/// See `docs/MWA-AUDIT-REPORT.md` for the binding audit.
pub struct Window {
    pub winit_window: WinitWindow,
    pub scale_factor: f32,
    last_cursor_pos: (f32, f32),
    /// SPEC-HAL-161: Optional signal endpoint for cross-window communication.
    /// Pure data handle; does NOT grant authority (INV-XWIN-001).
    signal_endpoint: Option<SignalEndpoint>,
}

impl Window {
    /// Create a windowed window without a signal endpoint.
    pub fn new(event_loop: &EventLoop<()>, title: &str, width: u32, height: u32) -> Self {
        Self::with_endpoint(event_loop, title, width, height, None)
    }

    /// SPEC-HAL-161: Create a new window with an optional signal endpoint.
    ///
    /// # Arguments
    ///
    /// * `endpoint` - Optional signal endpoint for cross-window communication.
    ///   If provided, this window can receive signals addressed to this endpoint.
    ///   The endpoint is a pure data handle (INV-XWIN-001: no authority).
    pub fn with_endpoint(
        event_loop: &EventLoop<()>,
        title: &str,
        width: u32,
        height: u32,
        endpoint: Option<SignalEndpoint>,
    ) -> Self {
        Self::with_endpoint_and_fullscreen(event_loop, title, width, height, endpoint, false)
    }

    pub(crate) fn with_endpoint_and_fullscreen(
        event_loop: &EventLoop<()>,
        title: &str,
        width: u32,
        height: u32,
        endpoint: Option<SignalEndpoint>,
        fullscreen: bool,
    ) -> Self {
        let window_attributes = Self::creation_attributes(title, width, height, fullscreen);

        #[allow(deprecated)]
        let winit_window = event_loop.create_window(window_attributes).unwrap();

        let scale_factor = winit_window.scale_factor() as f32;

        Self {
            winit_window,
            scale_factor,
            last_cursor_pos: (0.0, 0.0),
            signal_endpoint: endpoint,
        }
    }

    fn creation_attributes(
        title: &str,
        width: u32,
        height: u32,
        fullscreen: bool,
    ) -> WindowAttributes {
        WinitWindow::default_attributes()
            .with_title(title)
            .with_inner_size(winit::dpi::LogicalSize::new(width, height))
            .with_min_inner_size(winit::dpi::LogicalSize::new(64.0, 64.0))
            .with_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None)))
    }

    /// SPEC-HAL-161: Get this window's signal endpoint, if any.
    pub fn signal_endpoint(&self) -> Option<SignalEndpoint> {
        self.signal_endpoint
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

    /// Set the cursor icon for this window.
    ///
    /// INV-CURSOR-EPHEMERAL: Called after event dispatch to apply cursor changes.
    /// Widgets request cursors via EventContext::request_cursor().
    pub fn set_cursor(&self, cursor: crate::core::event::CursorIcon) {
        use winit::window::CursorIcon as WinitCursor;
        let winit_cursor = match cursor {
            crate::core::event::CursorIcon::Default => WinitCursor::Default,
            crate::core::event::CursorIcon::Text => WinitCursor::Text,
            crate::core::event::CursorIcon::Pointer => WinitCursor::Pointer,
            crate::core::event::CursorIcon::ColResize => WinitCursor::ColResize,
            crate::core::event::CursorIcon::RowResize => WinitCursor::RowResize,
            crate::core::event::CursorIcon::EwResize => WinitCursor::EwResize,
            crate::core::event::CursorIcon::NsResize => WinitCursor::NsResize,
            crate::core::event::CursorIcon::Move => WinitCursor::Move,
            crate::core::event::CursorIcon::NotAllowed => WinitCursor::NotAllowed,
            crate::core::event::CursorIcon::Crosshair => WinitCursor::Crosshair,
            crate::core::event::CursorIcon::Wait => WinitCursor::Wait,
            crate::core::event::CursorIcon::Hidden => WinitCursor::Default, // unreachable in practice
        };
        self.winit_window.set_cursor(winit_cursor);
    }

    /// SPEC-HAL-268: Show or hide the OS cursor.
    pub fn set_cursor_visible(&self, visible: bool) {
        self.winit_window.set_cursor_visible(visible);
    }
}

// ============================================================================
// SPEC-HAL-033: HalcyonEvent - Unified event wrapper for window and raw input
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

/// Update modifier state from a KeyboardInput event.
///
/// Winit sends KeyboardInput BEFORE ModifiersChanged for modifier key releases.
/// This causes stale modifiers when converting pointer events that immediately
/// follow a modifier key release. Call this BEFORE processing the event to ensure
/// current_modifiers is accurate.
///
/// Returns true if the event was a modifier key (and modifiers were updated).
pub fn update_modifiers_from_key_event(
    event: &WinitWindowEvent,
    current_modifiers: &mut Modifiers,
) -> bool {
    if let WinitWindowEvent::KeyboardInput {
        event: key_event, ..
    } = event
    {
        let is_pressed = matches!(key_event.state, ElementState::Pressed);

        match key_event.physical_key {
            PhysicalKey::Code(WinitKeyCode::ShiftLeft | WinitKeyCode::ShiftRight) => {
                current_modifiers.shift = is_pressed;
                return true;
            }
            PhysicalKey::Code(WinitKeyCode::ControlLeft | WinitKeyCode::ControlRight) => {
                current_modifiers.ctrl = is_pressed;
                return true;
            }
            PhysicalKey::Code(WinitKeyCode::AltLeft | WinitKeyCode::AltRight) => {
                current_modifiers.alt = is_pressed;
                return true;
            }
            PhysicalKey::Code(WinitKeyCode::SuperLeft | WinitKeyCode::SuperRight) => {
                current_modifiers.meta = is_pressed;
                return true;
            }
            _ => {}
        }
    }
    false
}

/// Unified event type from platform adapter
#[derive(Debug, Clone)]
pub enum HalcyonEvent {
    /// Window lifecycle events (resize, close, scale factor)
    Window(WindowEvent),
    /// Raw input events for fusion processing
    RawInput(RawInputEvent),
}

/// Convert winit events to HalcyonEvent (SPEC-HAL-033)
/// Returns HalcyonEvent::Window for window lifecycle events,
/// and HalcyonEvent::RawInput for pointer/keyboard/focus events.
///
/// SPEC-HAL-151: All raw input events now carry window_id for multi-window support.
///
/// The `current_modifiers` parameter should be updated by tracking
/// `WindowEvent::ModifiersChanged` events in your event loop.
pub fn convert_window_event(
    event: &WinitWindowEvent,
    window_id: WindowId,
    scale_factor: f32,
    last_cursor_pos: (f32, f32),
    current_modifiers: Modifiers,
) -> Vec<HalcyonEvent> {
    let time = Instant::now();

    match event {
        // Window lifecycle events -> HalcyonEvent::Window
        // SPEC-HAL-024 Stage 5: Use coords helper for Physical → Logical conversion
        WinitWindowEvent::Resized(size) => {
            let logical = physical_xy_to_logical_point(
                size.width as f64,
                size.height as f64,
                scale_factor as f64,
            );

            vec![HalcyonEvent::Window(WindowEvent::Resized {
                width: logical.x.round() as u32,
                height: logical.y.round() as u32,
            })]
        }

        WinitWindowEvent::CloseRequested => vec![HalcyonEvent::Window(WindowEvent::CloseRequested)],

        WinitWindowEvent::ScaleFactorChanged { scale_factor, .. } => {
            vec![HalcyonEvent::Window(WindowEvent::ScaleFactorChanged {
                scale_factor: *scale_factor as f32,
            })]
        }

        // Pointer events -> HalcyonEvent::RawInput
        // SPEC-HAL-024 Stage 5: Use coords helper for Physical → Logical conversion
        WinitWindowEvent::CursorMoved { position, .. } => {
            let logical_pos =
                physical_xy_to_logical_point(position.x, position.y, scale_factor as f64);

            // Compute delta from last position (both in logical space)
            let delta = (
                logical_pos.x - last_cursor_pos.0,
                logical_pos.y - last_cursor_pos.1,
            );

            vec![HalcyonEvent::RawInput(RawInputEvent::PointerMoved {
                window_id,
                time,
                device: PointerDevice::Mouse,
                position: logical_pos,
                delta,
            })]
        }

        WinitWindowEvent::MouseInput { state, button, .. } => {
            let pointer_button = match button {
                MouseButton::Left => PointerButton::Primary,
                MouseButton::Right => PointerButton::Secondary,
                MouseButton::Middle => PointerButton::Auxiliary,
                _ => return vec![],
            };

            let button_state = match state {
                ElementState::Pressed => RawButtonState::Pressed,
                ElementState::Released => RawButtonState::Released,
            };

            vec![HalcyonEvent::RawInput(RawInputEvent::PointerButton {
                window_id,
                time,
                device: PointerDevice::Mouse,
                button: pointer_button,
                state: button_state,
                position: Point::new(last_cursor_pos.0, last_cursor_pos.1),
            })]
        }

        // SPEC-HAL-024 Stage 5: Use coords helper for Physical → Logical conversion
        WinitWindowEvent::MouseWheel { delta, .. } => {
            let wheel_delta = match delta {
                winit::event::MouseScrollDelta::LineDelta(x, y) => WheelDelta::Lines(*x, *y),
                winit::event::MouseScrollDelta::PixelDelta(pos) => {
                    let logical = physical_xy_to_logical_point(pos.x, pos.y, scale_factor as f64);
                    WheelDelta::Pixels(logical.x, logical.y)
                }
            };

            vec![HalcyonEvent::RawInput(RawInputEvent::PointerWheel {
                window_id,
                time,
                device: PointerDevice::Mouse,
                delta: wheel_delta,
                position: Point::new(last_cursor_pos.0, last_cursor_pos.1),
            })]
        }

        WinitWindowEvent::KeyboardInput { event, .. } => {
            // SPEC-HAL-038 Stage 6 / SPEC-HAL-176: Foundational keyboard
            // emission. Every keyboard event becomes a paired Key event
            // (Down/Up) with HalcyonKeyCode. On Press, if the event has
            // composed text, a SECONDARY TextInput event is emitted.
            //
            // Key events are the canonical stream — bindings dispatch
            // through them. TextInput is for typing into focused input
            // controls only; it never triggers framework bindings.
            //
            // Carve-out: clipboard combos (Cmd/Ctrl + A/C/V/X/Z/Y) emit
            // TextInput only, no Key event — TextField's Text-event
            // clipboard handler is the sole consumer for those, and
            // emitting Key alongside would create a parallel consumer
            // path with no clear authority.

            // Step 1: Map physical_key to a HalcyonKeyCode.
            let control_key = match event.physical_key {
                PhysicalKey::Code(WinitKeyCode::Enter) => Some(HalcyonKeyCode::Enter),
                PhysicalKey::Code(WinitKeyCode::Tab) => Some(HalcyonKeyCode::Tab),
                PhysicalKey::Code(WinitKeyCode::Backspace) => Some(HalcyonKeyCode::Backspace),
                PhysicalKey::Code(WinitKeyCode::Delete) => Some(HalcyonKeyCode::Delete),
                PhysicalKey::Code(WinitKeyCode::ArrowLeft) => Some(HalcyonKeyCode::Left),
                PhysicalKey::Code(WinitKeyCode::ArrowRight) => Some(HalcyonKeyCode::Right),
                PhysicalKey::Code(WinitKeyCode::ArrowUp) => Some(HalcyonKeyCode::Up),
                PhysicalKey::Code(WinitKeyCode::ArrowDown) => Some(HalcyonKeyCode::Down),
                PhysicalKey::Code(WinitKeyCode::Home) => Some(HalcyonKeyCode::Home),
                PhysicalKey::Code(WinitKeyCode::End) => Some(HalcyonKeyCode::End),
                PhysicalKey::Code(WinitKeyCode::PageUp) => Some(HalcyonKeyCode::PageUp),
                PhysicalKey::Code(WinitKeyCode::PageDown) => Some(HalcyonKeyCode::PageDown),
                PhysicalKey::Code(WinitKeyCode::Escape) => Some(HalcyonKeyCode::Escape),
                PhysicalKey::Code(WinitKeyCode::Space) => Some(HalcyonKeyCode::Space),
                PhysicalKey::Code(WinitKeyCode::F1) => Some(HalcyonKeyCode::F1),
                PhysicalKey::Code(WinitKeyCode::F2) => Some(HalcyonKeyCode::F2),
                PhysicalKey::Code(WinitKeyCode::F3) => Some(HalcyonKeyCode::F3),
                PhysicalKey::Code(WinitKeyCode::F4) => Some(HalcyonKeyCode::F4),
                PhysicalKey::Code(WinitKeyCode::F5) => Some(HalcyonKeyCode::F5),
                PhysicalKey::Code(WinitKeyCode::F6) => Some(HalcyonKeyCode::F6),
                PhysicalKey::Code(WinitKeyCode::F7) => Some(HalcyonKeyCode::F7),
                PhysicalKey::Code(WinitKeyCode::F8) => Some(HalcyonKeyCode::F8),
                PhysicalKey::Code(WinitKeyCode::F9) => Some(HalcyonKeyCode::F9),
                PhysicalKey::Code(WinitKeyCode::F10) => Some(HalcyonKeyCode::F10),
                PhysicalKey::Code(WinitKeyCode::F11) => Some(HalcyonKeyCode::F11),
                PhysicalKey::Code(WinitKeyCode::F12) => Some(HalcyonKeyCode::F12),
                PhysicalKey::Code(WinitKeyCode::ShiftLeft | WinitKeyCode::ShiftRight) => {
                    Some(HalcyonKeyCode::Shift)
                }
                PhysicalKey::Code(WinitKeyCode::ControlLeft | WinitKeyCode::ControlRight) => {
                    Some(HalcyonKeyCode::Control)
                }
                PhysicalKey::Code(WinitKeyCode::AltLeft | WinitKeyCode::AltRight) => {
                    Some(HalcyonKeyCode::Alt)
                }
                PhysicalKey::Code(WinitKeyCode::SuperLeft | WinitKeyCode::SuperRight) => {
                    Some(HalcyonKeyCode::Meta)
                }
                _ => None,
            };

            let halcyon_key_code: Option<HalcyonKeyCode> = if let Some(ck) = control_key {
                Some(ck)
            } else {
                // Character key: extract char from logical_key, fall back
                // to physical_key mapping if logical_key is non-character
                // (e.g., dead keys on some platforms).
                let ch = match &event.logical_key {
                    winit::keyboard::Key::Character(s) => {
                        s.chars().next().map(|c| c.to_ascii_lowercase())
                    }
                    _ => None,
                };
                ch.filter(|c| c.is_ascii_alphanumeric() || "->=[]\\',./ ".contains(*c))
                    .or_else(|| match event.physical_key {
                        PhysicalKey::Code(code) => physical_key_to_char(code),
                        _ => None,
                    })
                    .map(HalcyonKeyCode::Character)
            };

            // Step 2: Determine if this is a clipboard shortcut combo —
            // those emit TextInput only (existing carve-out, preserved
            // verbatim so TextField clipboard behavior is unchanged).
            let is_clipboard_shortcut = if current_modifiers.ctrl
                || current_modifiers.alt
                || current_modifiers.meta
            {
                let ch = match &event.logical_key {
                    winit::keyboard::Key::Character(s) => s.chars().next(),
                    _ => None,
                };
                let is_cmd = if cfg!(target_os = "macos") {
                    current_modifiers.meta
                } else {
                    current_modifiers.ctrl
                };
                is_cmd
                    && matches!(
                        ch,
                        Some('a' | 'c' | 'v' | 'x' | 'z' | 'y' | 'A' | 'C' | 'V' | 'X' | 'Z' | 'Y')
                    )
            } else {
                false
            };

            let mut events: Vec<HalcyonEvent> = Vec::new();

            // Step 3: Emit paired Key event (Down on Press, Up on Release),
            // unless this is a clipboard shortcut (suppressed).
            if !is_clipboard_shortcut {
                if let Some(key_code) = halcyon_key_code {
                    let key_state = match event.state {
                        ElementState::Pressed => KeyState::Down,
                        ElementState::Released => KeyState::Up,
                    };
                    events.push(HalcyonEvent::RawInput(RawInputEvent::Key {
                        window_id,
                        time,
                        key_code,
                        state: key_state,
                        repeat: event.repeat,
                        modifiers: current_modifiers,
                    }));
                }
            }

            // Step 4: On Press with non-empty composed text, emit
            // secondary TextInput event. For Capture mode this drives
            // text insertion in TextField/TextArea. For Navigation mode
            // it's a no-op (widgets don't consume Text events in
            // Navigation), but emitting it preserves IME-composition
            // semantics and the clipboard-shortcut path.
            //
            // SPEC-HAL-038 §6 / SPEC-HAL-176: TextInput carries TYPABLE
            // text only. winit's `event.text` field is non-empty for
            // control keys on some platforms — Backspace ("\u{8}"),
            // Delete ("\u{7f}"), Enter ("\r"/"\n"), Tab ("\t"), Escape
            // ("\u{1b}"). These keys are dispatched as Key events via
            // Step 3; emitting them as TextInput too would cause
            // TextField/TextArea to insert the Cc character as literal
            // text, corrupting the buffer's grapheme bookkeeping.
            //
            // Filter: drop any string containing ANY Cc (General_Category
            // =Control) character. Space (U+0020, category Zs) passes —
            // typing spaces is unaffected. Letters, digits, symbols,
            // combining marks, IME composed text all pass.
            if event.state == ElementState::Pressed {
                if let Some(text) = &event.text {
                    if !text.is_empty() && text.chars().all(|c| !c.is_control()) {
                        events.push(HalcyonEvent::RawInput(RawInputEvent::TextInput {
                            window_id,
                            time,
                            text: text.to_string(),
                            modifiers: current_modifiers,
                        }));
                    }
                }
            }

            events
        }

        WinitWindowEvent::Focused(focused) => {
            vec![HalcyonEvent::RawInput(RawInputEvent::FocusChanged {
                window_id,
                time,
                focused: *focused,
            })]
        }

        _ => vec![],
    }
}

/// Map physical key codes to lowercase ASCII characters.
/// Used when logical_key produces a control character
/// (e.g., Ctrl+S → "\x13") and we need the actual letter.
fn physical_key_to_char(code: WinitKeyCode) -> Option<char> {
    match code {
        WinitKeyCode::KeyA => Some('a'),
        WinitKeyCode::KeyB => Some('b'),
        WinitKeyCode::KeyC => Some('c'),
        WinitKeyCode::KeyD => Some('d'),
        WinitKeyCode::KeyE => Some('e'),
        WinitKeyCode::KeyF => Some('f'),
        WinitKeyCode::KeyG => Some('g'),
        WinitKeyCode::KeyH => Some('h'),
        WinitKeyCode::KeyI => Some('i'),
        WinitKeyCode::KeyJ => Some('j'),
        WinitKeyCode::KeyK => Some('k'),
        WinitKeyCode::KeyL => Some('l'),
        WinitKeyCode::KeyM => Some('m'),
        WinitKeyCode::KeyN => Some('n'),
        WinitKeyCode::KeyO => Some('o'),
        WinitKeyCode::KeyP => Some('p'),
        WinitKeyCode::KeyQ => Some('q'),
        WinitKeyCode::KeyR => Some('r'),
        WinitKeyCode::KeyS => Some('s'),
        WinitKeyCode::KeyT => Some('t'),
        WinitKeyCode::KeyU => Some('u'),
        WinitKeyCode::KeyV => Some('v'),
        WinitKeyCode::KeyW => Some('w'),
        WinitKeyCode::KeyX => Some('x'),
        WinitKeyCode::KeyY => Some('y'),
        WinitKeyCode::KeyZ => Some('z'),
        WinitKeyCode::Digit0 => Some('0'),
        WinitKeyCode::Digit1 => Some('1'),
        WinitKeyCode::Digit2 => Some('2'),
        WinitKeyCode::Digit3 => Some('3'),
        WinitKeyCode::Digit4 => Some('4'),
        WinitKeyCode::Digit5 => Some('5'),
        WinitKeyCode::Digit6 => Some('6'),
        WinitKeyCode::Digit7 => Some('7'),
        WinitKeyCode::Digit8 => Some('8'),
        WinitKeyCode::Digit9 => Some('9'),
        WinitKeyCode::Minus => Some('-'),
        WinitKeyCode::Equal => Some('='),
        WinitKeyCode::BracketLeft => Some('['),
        WinitKeyCode::BracketRight => Some(']'),
        WinitKeyCode::Backslash => Some('\\'),
        WinitKeyCode::Semicolon => Some(';'),
        WinitKeyCode::Quote => Some('\''),
        WinitKeyCode::Comma => Some(','),
        WinitKeyCode::Period => Some('.'),
        WinitKeyCode::Slash => Some('/'),
        WinitKeyCode::Backquote => Some('`'),
        _ => None,
    }
}

/// Create event loop
pub fn create_event_loop() -> EventLoop<()> {
    let mut builder = EventLoop::<()>::with_user_event();
    #[cfg(target_os = "windows")]
    {
        use winit::platform::windows::EventLoopBuilderExtWindows;
        builder.with_any_thread(true);
    }
    builder.build().unwrap()
}

/// Set control flow for event loop
pub fn set_control_flow(control_flow: &mut ControlFlow) {
    *control_flow = ControlFlow::Wait;
}

#[cfg(test)]
mod tests {
    use super::{EventLoop, Fullscreen, SignalEndpoint, Window};
    use winit::dpi::LogicalSize;

    #[test]
    fn startup_fullscreen_legacy_creation_attributes_are_windowed() {
        let _: fn(&EventLoop<()>, &str, u32, u32) -> Window = Window::new;
        let _: fn(&EventLoop<()>, &str, u32, u32, Option<SignalEndpoint>) -> Window =
            Window::with_endpoint;
        let attributes = Window::creation_attributes("Home", 720, 480, false);
        assert_eq!(attributes.fullscreen, None);
        assert_eq!(attributes.title, "Home");
        assert_eq!(
            attributes.inner_size,
            Some(LogicalSize::new(720, 480).into())
        );
        assert_eq!(
            attributes.min_inner_size,
            Some(LogicalSize::new(64.0, 64.0).into()),
        );
        assert!(!attributes.maximized);
        assert!(attributes.decorations);
    }

    #[test]
    fn startup_fullscreen_creation_attributes_request_borderless() {
        let attributes = Window::creation_attributes("Home", 720, 480, true);
        assert_eq!(attributes.fullscreen, Some(Fullscreen::Borderless(None)));
        assert_eq!(attributes.title, "Home");
        assert_eq!(
            attributes.inner_size,
            Some(LogicalSize::new(720, 480).into())
        );
        assert_eq!(
            attributes.min_inner_size,
            Some(LogicalSize::new(64.0, 64.0).into()),
        );
        assert!(!attributes.maximized);
        assert!(attributes.decorations);
    }
}
