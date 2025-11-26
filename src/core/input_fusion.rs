// RFC-HAL-033: Input Fusion Engine
//
// Converts raw platform input events into fused, high-level events suitable for widget routing.
// Handles multi-click detection, drag recognition, scroll normalization, and shortcut matching.

use crate::core::app::{EngineTicker, FrameReason, FrameTime};
use crate::core::event::{
    FusedInputEvent, KeyCode, KeyState, Modifiers, PointerButton, PointerButtonsState,
    PointerDevice, RawButtonState, RawInputEvent, ScrollSource, ShortcutId, ShortcutScope,
    WheelDelta,
};
use crate::utils::math::Point;
use std::collections::HashSet;
use std::time::Instant;

// ============================================================================
// Configuration Constants
// ============================================================================

/// RFC-HAL-036 Phase 5: Fast double-click window (milliseconds)
const DOUBLE_CLICK_THRESHOLD_MS: u128 = 100;

// ============================================================================
// Internal Types
// ============================================================================

/// Internal button state for fusion processing
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ButtonState {
    Pressed,
    Released,
}

impl From<RawButtonState> for ButtonState {
    fn from(state: RawButtonState) -> Self {
        match state {
            RawButtonState::Pressed => ButtonState::Pressed,
            RawButtonState::Released => ButtonState::Released,
        }
    }
}

/// Distance threshold for multi-click detection (logical pixels)
const CLICK_DISTANCE_THRESHOLD: f32 = 4.0;

/// Distance threshold for drag recognition (logical pixels)
const DRAG_DISTANCE_THRESHOLD: f32 = 4.0;

/// RFC-HAL-036 Phase 4: Device-aware scroll normalization constants
/// Mouse wheel uses higher gain for responsive scrolling
const MOUSE_WHEEL_PIXELS_PER_LINE: f32 = 56.0;
/// Touchpad uses raw/minimal gain for fine-grained control
const TOUCHPAD_PIXELS_PER_LINE: f32 = 1.0;

/// Maximum click count before reset
const MAX_CLICK_COUNT: u8 = 3;

/// RFC-HAL-036: Time threshold for scroll burst detection (milliseconds)
const SCROLL_FLUSH_THRESHOLD_MS: u128 = 6;

// ============================================================================
// RFC-HAL-036 Phase 6: Scroll Momentum Constants
// ============================================================================

/// Minimum velocity (px/sec) below which momentum stops
const MOMENTUM_MIN_SPEED: f32 = 5.0;

/// Exponential decay factor per second (0.0 = instant stop, 1.0 = no decay)
/// Lower values = faster deceleration
const MOMENTUM_DECAY_PER_SECOND: f32 = 0.05;

/// Base gain for converting scroll delta to initial velocity
const BASE_MOMENTUM_GAIN: f32 = 8.0;

/// Mouse wheel momentum gain multiplier (shorter, snappier)
const MOUSE_MOMENTUM_GAIN: f32 = 0.8;

/// Touchpad momentum gain multiplier (longer coast)
const TOUCHPAD_MOMENTUM_GAIN: f32 = 2.5;

/// Touchpad flick detection: minimum delta magnitude (pixels)
const TOUCHPAD_FLICK_DELTA_THRESHOLD: f32 = 30.0;

/// Touchpad flick detection: maximum time window (milliseconds)
const TOUCHPAD_FLICK_TIME_THRESHOLD_MS: u128 = 50;

/// Touchpad flick gain multiplier (extra boost for flicks)
const TOUCHPAD_FLICK_GAIN: f32 = 1.8;

/// Minimum time gap (ms) after last physical scroll before starting momentum
const MOMENTUM_BURST_GAP_MS: u128 = 20;

// ============================================================================
// RFC-HAL-036: Input Coalescing Types
// ============================================================================

/// RFC-HAL-036: Pending pointer move for coalescing high-frequency events
#[derive(Debug, Clone)]
struct PendingPointer {
    /// Latest position (replaces old)
    pos: Point,
    /// Accumulated delta (summed)
    delta: (f32, f32),
    /// Most recent timestamp
    time: Instant,
    /// Device type
    device: PointerDevice,
    /// Current button states
    buttons: PointerButtonsState,
}

/// RFC-HAL-036: Pending scroll for coalescing scroll bursts
#[derive(Debug, Clone)]
struct PendingScroll {
    /// Accumulated delta in pixels
    delta: (f32, f32),
    /// Most recent timestamp
    time: Instant,
    /// Pointer position
    pos: Point,
    /// Scroll source (Wheel/Touchpad)
    source: ScrollSource,
}

/// RFC-HAL-036 Phase 3: Pending drag update for coalescing high-frequency drag events
#[derive(Debug, Clone)]
struct PendingDragUpdate {
    /// Drag origin (unchanged throughout drag)
    origin: Point,
    /// Last emitted drag position (for delta calculation if needed)
    last_pos: Point,
    /// Latest position in coalesced batch
    pos: Point,
    /// Accumulated delta since last emitted DragUpdate
    delta: (f32, f32),
    /// Drag button
    button: PointerButton,
    /// Most recent timestamp
    time: Instant,
}

/// RFC-HAL-036 Phase 6: Last physical scroll record for seeding momentum
#[derive(Debug, Clone)]
struct LastPhysicalScroll {
    /// Delta of the last flushed physical scroll
    delta: (f32, f32),
    /// Time when the scroll was flushed
    time: Instant,
    /// Device that produced the scroll
    device: PointerDevice,
    /// Position where the scroll occurred
    pos: Point,
}

/// RFC-HAL-036 Phase 6: Scroll momentum state
#[derive(Debug, Clone)]
struct MomentumState {
    /// Current velocity X (pixels per second)
    vx: f32,
    /// Current velocity Y (pixels per second)
    vy: f32,
    /// Whether momentum is currently active
    active: bool,
    /// Device that originated the momentum
    source_device: PointerDevice,
    /// Position for synthetic scroll events
    pos: Point,
    /// Last time momentum was updated
    last_time: Instant,
}

impl Default for MomentumState {
    fn default() -> Self {
        Self {
            vx: 0.0,
            vy: 0.0,
            active: false,
            source_device: PointerDevice::Mouse,
            pos: Point::zero(),
            last_time: Instant::now(),
        }
    }
}

// ============================================================================
// Pointer Fusion State
// ============================================================================

/// State for tracking active drag operation
#[derive(Debug, Clone)]
struct ActiveDrag {
    button: PointerButton,
    origin: Point,
    last_pos: Point,
}

/// Per-button click tracking state
#[derive(Debug, Clone)]
struct ButtonClickState {
    last_click_time: Option<Instant>,
    last_click_pos: Option<Point>,
    click_count: u8,
}

impl Default for ButtonClickState {
    fn default() -> Self {
        Self {
            last_click_time: None,
            last_click_pos: None,
            click_count: 0,
        }
    }
}

/// Per-button state including potential drag
#[derive(Debug, Clone, Default)]
struct ButtonDragState {
    /// Press position for potential drag start
    press_pos: Option<Point>,
    /// Press time for potential drag start
    press_time: Option<Instant>,
}

/// Pointer fusion state - tracks position, buttons, clicks, and drags
#[derive(Debug)]
pub struct PointerFusionState {
    /// Current pointer position
    current_pos: Point,
    /// Current button states
    buttons: PointerButtonsState,
    /// Click tracking per button
    click_state: [ButtonClickState; 3], // Primary, Secondary, Auxiliary
    /// Drag tracking per button
    drag_state: [ButtonDragState; 3],
    /// Active drag if any
    active_drag: Option<ActiveDrag>,
    /// Current device type
    device: PointerDevice,
}

impl Default for PointerFusionState {
    fn default() -> Self {
        Self::new()
    }
}

impl PointerFusionState {
    pub fn new() -> Self {
        Self {
            current_pos: Point::zero(),
            buttons: PointerButtonsState::default(),
            click_state: Default::default(),
            drag_state: Default::default(),
            active_drag: None,
            device: PointerDevice::Mouse,
        }
    }

    fn button_index(button: PointerButton) -> usize {
        match button {
            PointerButton::Primary => 0,
            PointerButton::Secondary => 1,
            PointerButton::Auxiliary => 2,
        }
    }

    /// Check and update click count, returns click count for this press
    fn check_click(&mut self, button: PointerButton, pos: Point, time: Instant) -> u8 {
        let idx = Self::button_index(button);
        let state = &mut self.click_state[idx];

        let is_multi_click = if let (Some(last_time), Some(last_pos)) =
            (state.last_click_time, state.last_click_pos)
        {
            let time_diff = time.duration_since(last_time).as_millis();
            let distance = pos.distance(last_pos);
            time_diff <= DOUBLE_CLICK_THRESHOLD_MS && distance < CLICK_DISTANCE_THRESHOLD
        } else {
            false
        };

        if is_multi_click {
            state.click_count = (state.click_count % MAX_CLICK_COUNT) + 1;
        } else {
            state.click_count = 1;
        }

        state.last_click_time = Some(time);
        state.last_click_pos = Some(pos);

        state.click_count
    }
}

// ============================================================================
// Keyboard Fusion State
// ============================================================================

/// Keyboard fusion state - tracks pressed keys and modifiers
#[derive(Debug)]
pub struct KeyboardFusionState {
    /// Currently pressed keys
    pressed_keys: HashSet<KeyCode>,
    /// Current modifier state
    modifiers: Modifiers,
}

impl Default for KeyboardFusionState {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyboardFusionState {
    pub fn new() -> Self {
        Self {
            pressed_keys: HashSet::new(),
            modifiers: Modifiers::default(),
        }
    }
}

// ============================================================================
// Scroll Fusion State
// ============================================================================

/// Scroll fusion state - handles wheel delta normalization
#[derive(Debug)]
pub struct ScrollFusionState {
    // Reserved for future accumulation of sub-pixel deltas
    _residual_x: f32,
    _residual_y: f32,
    /// RFC-HAL-033 Phase 2: Device scale factor for proper DPI-aware scroll normalization
    scale_factor: f32,
}

impl Default for ScrollFusionState {
    fn default() -> Self {
        Self {
            _residual_x: 0.0,
            _residual_y: 0.0,
            scale_factor: 1.0,
        }
    }
}

impl ScrollFusionState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the device scale factor for DPI-aware scroll normalization
    pub fn set_scale_factor(&mut self, scale: f32) {
        self.scale_factor = scale;
    }

    /// Normalize wheel delta to logical pixels
    /// RFC-HAL-033 Phase 2: Multiplies by scale_factor for consistent behavior across DPI settings
    /// RFC-HAL-036 Phase 4: Device-aware normalization for responsive scroll
    fn normalize_delta(&self, delta: WheelDelta, device: PointerDevice) -> (f32, f32) {
        match delta {
            WheelDelta::Lines(x, y) => {
                // Use device-appropriate pixels-per-line constant
                let base_px_per_line = match device {
                    PointerDevice::Mouse => MOUSE_WHEEL_PIXELS_PER_LINE,
                    PointerDevice::Touchpad => TOUCHPAD_PIXELS_PER_LINE,
                };
                let px_per_line = base_px_per_line * self.scale_factor;
                (x * px_per_line, y * px_per_line)
            }
            WheelDelta::Pixels(x, y) => (x, y),
        }
    }
}

// ============================================================================
// Shortcut Fusion State
// ============================================================================

/// A key chord (single key + modifiers) for shortcut matching
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyChord {
    pub key: KeyCode,
    pub modifiers: Modifiers,
}

impl KeyChord {
    pub fn new(key: KeyCode, modifiers: Modifiers) -> Self {
        Self { key, modifiers }
    }
}

/// Registered shortcut entry
#[derive(Debug, Clone)]
struct ShortcutEntry {
    id: ShortcutId,
    scope: ShortcutScope,
    chord: KeyChord,
}

/// Shortcut fusion state - manages registered shortcuts
#[derive(Debug)]
pub struct ShortcutFusionState {
    shortcuts: Vec<ShortcutEntry>,
    next_id: u32,
}

impl Default for ShortcutFusionState {
    fn default() -> Self {
        Self::new()
    }
}

impl ShortcutFusionState {
    pub fn new() -> Self {
        Self {
            shortcuts: Vec::new(),
            next_id: 1,
        }
    }

    /// Register a new shortcut, returns its ID
    pub fn register(&mut self, scope: ShortcutScope, chord: KeyChord) -> ShortcutId {
        let id = ShortcutId(self.next_id);
        self.next_id += 1;
        self.shortcuts.push(ShortcutEntry { id, scope, chord });
        id
    }

    /// Unregister a shortcut by ID
    pub fn unregister(&mut self, id: ShortcutId) {
        self.shortcuts.retain(|e| e.id != id);
    }

    /// Find matching shortcut for key + modifiers
    /// Note: Character keys are compared case-insensitively to handle Shift+key combinations
    fn find_match(
        &self,
        key: KeyCode,
        modifiers: Modifiers,
    ) -> Option<(ShortcutId, ShortcutScope)> {
        for entry in &self.shortcuts {
            let keys_match = match (&entry.chord.key, &key) {
                // Compare characters case-insensitively (Shift+p gives 'P', but shortcut may register 'p')
                (KeyCode::Character(a), KeyCode::Character(b)) => {
                    a.to_ascii_lowercase() == b.to_ascii_lowercase()
                }
                // All other keys compare exactly
                (a, b) => a == b,
            };
            if keys_match && entry.chord.modifiers == modifiers {
                return Some((entry.id, entry.scope));
            }
        }
        None
    }
}

// ============================================================================
// Input Fusion Engine
// ============================================================================

// ----------------------------------------------------------------------------
// RFC-HAL-036: Coalescing Flush Boundary Rules
// ----------------------------------------------------------------------------
// These rules define when pending coalesced events must be flushed to maintain
// correct event ordering and responsive interaction.
//
// Flush pending_pointer on:
//   - PointerDown, PointerUp  (click needs final position)
//   - Key, TextInput          (keyboard interaction boundary)
//   - Focus                   (window context change)
//   - Scroll                  (cross-type flush)
//   - DragStart               (transition from move to drag)
//   - Frame-end               (caller calls flush() before render)
//
// Flush pending_scroll on:
//   - PointerMoved            (cross-type flush)
//   - PointerDown, PointerUp  (interaction boundary)
//   - Key, TextInput          (keyboard interaction boundary)
//   - Focus                   (window context change)
//   - Frame-end               (caller calls flush() before render)
//
// Flush pending_drag_update on (Phase 3):
//   - Any non-drag event      (DragEnd, button release, key, etc.)
//   - Frame-end               (caller calls flush() before render)
// ----------------------------------------------------------------------------

/// Main input fusion engine - converts raw events to fused events
#[derive(Debug)]
pub struct InputFusion {
    pointer_state: PointerFusionState,
    keyboard_state: KeyboardFusionState,
    scroll_state: ScrollFusionState,
    shortcut_state: ShortcutFusionState,
    last_time: Instant,

    // RFC-HAL-036: Coalescing state
    /// Pending pointer move to coalesce
    pending_pointer: Option<PendingPointer>,
    /// Pending scroll to coalesce
    pending_scroll: Option<PendingScroll>,
    /// RFC-HAL-036 Phase 3: Pending drag update to coalesce
    pending_drag_update: Option<PendingDragUpdate>,

    // RFC-HAL-036 Phase 6: Scroll momentum state
    /// Last physical scroll for seeding momentum
    last_physical_scroll: Option<LastPhysicalScroll>,
    /// Current momentum state
    momentum: MomentumState,
}

impl Default for InputFusion {
    fn default() -> Self {
        Self::new()
    }
}

impl InputFusion {
    pub fn new() -> Self {
        Self {
            pointer_state: PointerFusionState::new(),
            keyboard_state: KeyboardFusionState::new(),
            scroll_state: ScrollFusionState::new(),
            shortcut_state: ShortcutFusionState::new(),
            last_time: Instant::now(),
            // RFC-HAL-036: Initialize coalescing state
            pending_pointer: None,
            pending_scroll: None,
            pending_drag_update: None,
            // RFC-HAL-036 Phase 6: Initialize momentum state
            last_physical_scroll: None,
            momentum: MomentumState::default(),
        }
    }

    /// Register a keyboard shortcut
    pub fn register_shortcut(&mut self, scope: ShortcutScope, chord: KeyChord) -> ShortcutId {
        self.shortcut_state.register(scope, chord)
    }

    /// Unregister a keyboard shortcut
    pub fn unregister_shortcut(&mut self, id: ShortcutId) {
        self.shortcut_state.unregister(id);
    }

    /// RFC-HAL-033 Phase 2: Set device scale factor for DPI-aware scroll normalization
    /// Call this when scale factor changes (e.g., window moved to different display)
    pub fn set_scale_factor(&mut self, scale: f32) {
        self.scroll_state.set_scale_factor(scale);
    }

    // ========================================================================
    // RFC-HAL-036: Coalescing API
    // ========================================================================

    /// RFC-HAL-036: Flush any pending coalesced events
    ///
    /// Emits pending pointer move and scroll events. Called automatically
    /// before non-coalescable events (button press/release, keys, etc.)
    pub fn flush(&mut self, out: &mut Vec<FusedInputEvent>) {
        // Flush pending pointer move
        if let Some(pending) = self.pending_pointer.take() {
            out.push(FusedInputEvent::PointerMove {
                time: pending.time,
                pos: pending.pos,
                delta: pending.delta,
                device: pending.device,
                buttons: pending.buttons,
            });
        }

        // Flush pending scroll
        if let Some(pending) = self.pending_scroll.take() {
            // RFC-HAL-036 Phase 6: Record for momentum seeding
            let device = match pending.source {
                ScrollSource::Wheel => PointerDevice::Mouse,
                ScrollSource::Touchpad => PointerDevice::Touchpad,
            };
            self.last_physical_scroll = Some(LastPhysicalScroll {
                delta: pending.delta,
                time: pending.time,
                device,
                pos: pending.pos,
            });

            out.push(FusedInputEvent::Scroll {
                time: pending.time,
                pos: pending.pos,
                delta: pending.delta,
                source: pending.source,
            });
        }

        // RFC-HAL-036 Phase 3: Flush pending drag update
        if let Some(pending) = self.pending_drag_update.take() {
            out.push(FusedInputEvent::DragUpdate {
                time: pending.time,
                origin: pending.origin,
                current: pending.pos,
                delta: pending.delta,
                button: pending.button,
            });
        }
    }

    /// RFC-HAL-042: Called once per frame, before layout/render.
    /// - Advances momentum at `frame_time.now`.
    /// - Flushes all coalesced batches (pointer, scroll, drag, momentum).
    /// - Pushes fused events into `out` in correct order.
    /// RFC-HAL-043: Takes ticker to notify Animation reason when momentum is active.
    pub fn process_frame(
        &mut self,
        frame_time: &FrameTime,
        ticker: &mut EngineTicker,
        out: &mut Vec<FusedInputEvent>,
    ) {
        self.update_momentum(frame_time.now, ticker, out);
        self.flush(out);
    }

    /// RFC-HAL-036 Phase 6: Update scroll momentum and emit synthetic scroll events
    ///
    /// Call this once per frame, before `flush()`, to advance momentum simulation.
    /// Synthetic scroll events are pushed to `out` and should be routed like physical scrolls.
    /// RFC-HAL-043: Notifies ticker with Animation reason when momentum is active.
    pub fn update_momentum(
        &mut self,
        now: Instant,
        ticker: &mut EngineTicker,
        out: &mut Vec<FusedInputEvent>,
    ) {
        // Try to start momentum if we have a recent physical scroll and no new scroll is pending
        if !self.momentum.active {
            if let Some(ref last) = self.last_physical_scroll {
                // Check if enough time has passed (burst gap) and no new scroll pending
                let gap = now.duration_since(last.time).as_millis();
                if gap >= MOMENTUM_BURST_GAP_MS && self.pending_scroll.is_none() {
                    // Check if delta is significant enough
                    let delta_mag =
                        (last.delta.0 * last.delta.0 + last.delta.1 * last.delta.1).sqrt();
                    if delta_mag > 1.0 {
                        // Start momentum
                        self.start_momentum(last.delta, last.device, last.pos, last.time, now);
                    }
                }
            }
        }

        // If momentum not active, nothing to do
        if !self.momentum.active {
            return;
        }

        // RFC-HAL-043: Momentum is an animation - prevent throttling while active
        ticker.notify_reason(FrameReason::Animation);

        // Compute time delta
        let dt = now.duration_since(self.momentum.last_time).as_secs_f32();
        if dt <= 0.0 {
            return;
        }

        // Compute scroll delta for this frame
        let delta_x = self.momentum.vx * dt;
        let delta_y = self.momentum.vy * dt;

        // Check if velocity is below threshold
        let speed =
            (self.momentum.vx * self.momentum.vx + self.momentum.vy * self.momentum.vy).sqrt();
        if speed < MOMENTUM_MIN_SPEED {
            self.stop_momentum();
            return;
        }

        // Emit synthetic scroll event
        let source = match self.momentum.source_device {
            PointerDevice::Mouse => ScrollSource::Wheel,
            PointerDevice::Touchpad => ScrollSource::Touchpad,
        };
        out.push(FusedInputEvent::Scroll {
            time: now,
            pos: self.momentum.pos,
            delta: (delta_x, delta_y),
            source,
        });

        // Apply deceleration (exponential decay)
        let decay = MOMENTUM_DECAY_PER_SECOND.powf(dt);
        self.momentum.vx *= decay;
        self.momentum.vy *= decay;

        // Update last time
        self.momentum.last_time = now;
    }

    /// RFC-HAL-036 Phase 6: Start momentum from physical scroll
    fn start_momentum(
        &mut self,
        delta: (f32, f32),
        device: PointerDevice,
        pos: Point,
        scroll_time: Instant,
        now: Instant,
    ) {
        // Compute time since scroll for flick detection
        let dt_ms = now.duration_since(scroll_time).as_millis();

        // Base velocity from delta
        let mut vx = delta.0 * BASE_MOMENTUM_GAIN;
        let mut vy = delta.1 * BASE_MOMENTUM_GAIN;

        // Apply device-specific gain
        match device {
            PointerDevice::Mouse => {
                vx *= MOUSE_MOMENTUM_GAIN;
                vy *= MOUSE_MOMENTUM_GAIN;
            }
            PointerDevice::Touchpad => {
                // Check for flick (large delta in short time)
                let delta_mag = (delta.0 * delta.0 + delta.1 * delta.1).sqrt();
                if delta_mag > TOUCHPAD_FLICK_DELTA_THRESHOLD
                    && dt_ms < TOUCHPAD_FLICK_TIME_THRESHOLD_MS
                {
                    // Flick detected - extra boost
                    vx *= TOUCHPAD_MOMENTUM_GAIN * TOUCHPAD_FLICK_GAIN;
                    vy *= TOUCHPAD_MOMENTUM_GAIN * TOUCHPAD_FLICK_GAIN;
                } else {
                    vx *= TOUCHPAD_MOMENTUM_GAIN;
                    vy *= TOUCHPAD_MOMENTUM_GAIN;
                }
            }
        }

        self.momentum.vx = vx;
        self.momentum.vy = vy;
        self.momentum.active = true;
        self.momentum.source_device = device;
        self.momentum.pos = pos;
        // Use scroll_time as base, not now, so first update_momentum call has a real dt
        self.momentum.last_time = scroll_time;

        // Clear last physical scroll so we don't re-trigger
        self.last_physical_scroll = None;
    }

    /// RFC-HAL-036 Phase 6: Stop momentum
    fn stop_momentum(&mut self) {
        self.momentum.active = false;
        self.momentum.vx = 0.0;
        self.momentum.vy = 0.0;
    }

    /// RFC-HAL-036 Phase 6: Check if momentum is currently active
    pub fn is_momentum_active(&self) -> bool {
        self.momentum.active
    }

    /// RFC-HAL-036: Check if scroll should be flushed due to time threshold
    fn should_flush_scroll(&self, now: Instant) -> bool {
        if let Some(ref pending) = self.pending_scroll {
            let elapsed = now.duration_since(pending.time).as_millis();
            elapsed >= SCROLL_FLUSH_THRESHOLD_MS
        } else {
            false
        }
    }

    /// RFC-HAL-036: Flush only pending pointer move
    fn flush_pending_pointer(&mut self, out: &mut Vec<FusedInputEvent>) {
        if let Some(pending) = self.pending_pointer.take() {
            out.push(FusedInputEvent::PointerMove {
                time: pending.time,
                pos: pending.pos,
                delta: pending.delta,
                device: pending.device,
                buttons: pending.buttons,
            });
        }
    }

    /// RFC-HAL-036: Flush only pending scroll
    fn flush_pending_scroll(&mut self, out: &mut Vec<FusedInputEvent>) {
        if let Some(pending) = self.pending_scroll.take() {
            // RFC-HAL-036 Phase 6: Record for momentum seeding
            let device = match pending.source {
                ScrollSource::Wheel => PointerDevice::Mouse,
                ScrollSource::Touchpad => PointerDevice::Touchpad,
            };
            self.last_physical_scroll = Some(LastPhysicalScroll {
                delta: pending.delta,
                time: pending.time,
                device,
                pos: pending.pos,
            });

            out.push(FusedInputEvent::Scroll {
                time: pending.time,
                pos: pending.pos,
                delta: pending.delta,
                source: pending.source,
            });
        }
    }

    /// RFC-HAL-036 Phase 3: Flush only pending drag update
    fn flush_pending_drag_update(&mut self, out: &mut Vec<FusedInputEvent>) {
        if let Some(pending) = self.pending_drag_update.take() {
            out.push(FusedInputEvent::DragUpdate {
                time: pending.time,
                origin: pending.origin,
                current: pending.pos,
                delta: pending.delta,
                button: pending.button,
            });
        }
    }

    /// Process a raw input event, producing zero or more fused events
    pub fn process_raw(&mut self, raw: RawInputEvent, out: &mut Vec<FusedInputEvent>) {
        match raw {
            RawInputEvent::PointerMoved {
                time,
                device,
                position,
                delta,
            } => {
                // RFC-HAL-036: Flush pending scroll (cross-type flush)
                self.flush_pending_scroll(out);
                self.process_pointer_moved(time, device, position, delta, out);
            }
            RawInputEvent::PointerButton {
                time,
                device,
                button,
                state,
                position,
            } => {
                // RFC-HAL-036: Flush all pending events before button press/release
                self.flush(out);
                self.process_pointer_button(time, device, button, state.into(), position, out);
            }
            RawInputEvent::PointerWheel {
                time,
                device,
                delta,
                position,
            } => {
                // RFC-HAL-036: Flush pending pointer (cross-type flush)
                self.flush_pending_pointer(out);
                self.process_pointer_wheel(time, device, delta, position, out);
            }
            RawInputEvent::Key {
                time,
                key_code,
                state,
                repeat,
                modifiers,
            } => {
                // RFC-HAL-036: Flush all pending events before key events
                self.flush(out);
                self.process_key(time, key_code, state, repeat, modifiers, out);
            }
            RawInputEvent::TextInput {
                time,
                text,
                modifiers,
            } => {
                // RFC-HAL-036: Flush all pending events before text input
                self.flush(out);
                out.push(FusedInputEvent::TextInput {
                    time,
                    text,
                    modifiers,
                });
            }
            RawInputEvent::FocusChanged { time, focused } => {
                // RFC-HAL-036: Flush all pending events before focus change
                self.flush(out);
                // Cancel any active drag and momentum on focus loss
                if !focused {
                    self.cancel_active_drag(time, out);
                    // RFC-HAL-036 Phase 6: Stop momentum on focus loss
                    self.stop_momentum();
                }
                out.push(FusedInputEvent::FocusChanged { time, focused });
            }
            RawInputEvent::Resize { .. } => {
                // RFC-HAL-044: Resize events are handled by the UI thread directly
                // for constraint updates - no fusion processing needed
            }
        }
        self.last_time = Instant::now();
    }

    fn process_pointer_moved(
        &mut self,
        time: Instant,
        device: PointerDevice,
        position: Point,
        delta: (f32, f32),
        out: &mut Vec<FusedInputEvent>,
    ) {
        self.pointer_state.current_pos = position;
        self.pointer_state.device = device;

        // Check for drag start/update
        if let Some(ref drag) = self.pointer_state.active_drag {
            // RFC-HAL-036 Phase 3: Coalesce drag updates instead of immediate emit
            // Extract values before calling method to avoid borrow conflict
            let origin = drag.origin;
            let button = drag.button;
            self.coalesce_drag_update(time, origin, position, delta, button);
            // Update last_pos after coalescing
            if let Some(ref mut drag) = self.pointer_state.active_drag {
                drag.last_pos = position;
            }
        } else {
            // Check if any button press should start a drag
            let mut drag_started = false;
            for (idx, drag_state) in self.pointer_state.drag_state.iter().enumerate() {
                if let (Some(press_pos), Some(_press_time)) =
                    (drag_state.press_pos, drag_state.press_time)
                {
                    let distance = position.distance(press_pos);
                    if distance >= DRAG_DISTANCE_THRESHOLD {
                        // RFC-HAL-036: Flush pending pointer before drag start
                        self.flush_pending_pointer(out);

                        // Start drag
                        let button = match idx {
                            0 => PointerButton::Primary,
                            1 => PointerButton::Secondary,
                            _ => PointerButton::Auxiliary,
                        };

                        out.push(FusedInputEvent::DragStart {
                            time,
                            origin: press_pos,
                            button,
                        });

                        out.push(FusedInputEvent::DragUpdate {
                            time,
                            origin: press_pos,
                            current: position,
                            delta,
                            button,
                        });

                        self.pointer_state.active_drag = Some(ActiveDrag {
                            button,
                            origin: press_pos,
                            last_pos: position,
                        });

                        // Clear drag state for this button
                        self.pointer_state.drag_state[idx] = ButtonDragState::default();
                        drag_started = true;
                        break;
                    }
                }
            }

            // RFC-HAL-036 Phase 2: Coalesce pointer moves when not dragging
            // Events are flushed by caller before render (frame-end flush pattern)
            if !drag_started {
                self.coalesce_pointer_move(time, device, position, delta);
            }
        }
    }

    /// RFC-HAL-036: Coalesce pointer move event
    fn coalesce_pointer_move(
        &mut self,
        time: Instant,
        device: PointerDevice,
        position: Point,
        delta: (f32, f32),
    ) {
        if let Some(ref mut pending) = self.pending_pointer {
            // Merge with existing pending: pos replaces, delta accumulates, time updates
            pending.pos = position;
            pending.delta.0 += delta.0;
            pending.delta.1 += delta.1;
            pending.time = time;
            pending.device = device;
            pending.buttons = self.pointer_state.buttons;
        } else {
            // Store new pending
            self.pending_pointer = Some(PendingPointer {
                pos: position,
                delta,
                time,
                device,
                buttons: self.pointer_state.buttons,
            });
        }
    }

    /// RFC-HAL-036 Phase 3: Coalesce drag update event
    fn coalesce_drag_update(
        &mut self,
        time: Instant,
        origin: Point,
        pos: Point,
        delta: (f32, f32),
        button: PointerButton,
    ) {
        if let Some(ref mut pending) = self.pending_drag_update {
            // Merge with existing pending: pos replaces, delta accumulates, time updates
            pending.pos = pos;
            pending.delta.0 += delta.0;
            pending.delta.1 += delta.1;
            pending.time = time;
        } else {
            // Store new pending
            self.pending_drag_update = Some(PendingDragUpdate {
                origin,
                last_pos: origin,
                pos,
                delta,
                button,
                time,
            });
        }
    }

    fn process_pointer_button(
        &mut self,
        time: Instant,
        device: PointerDevice,
        button: PointerButton,
        state: ButtonState,
        position: Point,
        out: &mut Vec<FusedInputEvent>,
    ) {
        // RFC-HAL-036 Phase 4: Hard-flush all coalesced batches before any button event
        // This ensures crisp click/double-click detection without delay
        self.flush_pending_pointer(out);
        self.flush_pending_scroll(out);
        self.flush_pending_drag_update(out);

        self.pointer_state.current_pos = position;
        self.pointer_state.device = device;
        let idx = PointerFusionState::button_index(button);

        match state {
            ButtonState::Pressed => {
                self.pointer_state.buttons.set(button, true);

                // Record for potential drag
                self.pointer_state.drag_state[idx] = ButtonDragState {
                    press_pos: Some(position),
                    press_time: Some(time),
                };

                // Check click count
                let click_count = self.pointer_state.check_click(button, position, time);

                out.push(FusedInputEvent::PointerDown {
                    time,
                    pos: position,
                    device,
                    button,
                    click_count,
                });
            }
            ButtonState::Released => {
                self.pointer_state.buttons.set(button, false);

                // Clear drag state for this button
                self.pointer_state.drag_state[idx] = ButtonDragState::default();

                // If active drag exists for this button, end it
                if let Some(ref drag) = self.pointer_state.active_drag {
                    if drag.button == button {
                        out.push(FusedInputEvent::DragEnd {
                            time,
                            origin: drag.origin,
                            current: position,
                            button,
                            cancelled: false,
                        });
                        self.pointer_state.active_drag = None;
                    }
                }

                out.push(FusedInputEvent::PointerUp {
                    time,
                    pos: position,
                    device,
                    button,
                });
            }
        }
    }

    fn process_pointer_wheel(
        &mut self,
        time: Instant,
        device: PointerDevice,
        delta: WheelDelta,
        position: Point,
        out: &mut Vec<FusedInputEvent>,
    ) {
        // RFC-HAL-036 Phase 6: Cancel any active momentum on new physical scroll
        if self.momentum.active {
            self.stop_momentum();
        }

        // RFC-HAL-036 Phase 4: Pass device for device-aware normalization
        let (dx, dy) = self.scroll_state.normalize_delta(delta, device);
        let source = match device {
            PointerDevice::Mouse => ScrollSource::Wheel,
            PointerDevice::Touchpad => ScrollSource::Touchpad,
        };

        // RFC-HAL-036 Phase 2: Coalesce scroll events within time threshold
        // Events are flushed by caller before render (frame-end flush pattern)
        self.coalesce_scroll(time, position, (dx, dy), source, out);
    }

    /// RFC-HAL-036: Coalesce scroll event
    fn coalesce_scroll(
        &mut self,
        time: Instant,
        pos: Point,
        delta: (f32, f32),
        source: ScrollSource,
        out: &mut Vec<FusedInputEvent>,
    ) {
        // Check if we should flush due to time threshold before merging
        if self.should_flush_scroll(time) {
            self.flush_pending_scroll(out);
        }

        if let Some(ref mut pending) = self.pending_scroll {
            // Only merge if same source type
            if pending.source == source {
                // Merge: accumulate delta, update time and position
                pending.delta.0 += delta.0;
                pending.delta.1 += delta.1;
                pending.time = time;
                pending.pos = pos;
            } else {
                // Different source - flush pending and store new
                self.flush_pending_scroll(out);
                self.pending_scroll = Some(PendingScroll {
                    delta,
                    time,
                    pos,
                    source,
                });
            }
        } else {
            // Store new pending
            self.pending_scroll = Some(PendingScroll {
                delta,
                time,
                pos,
                source,
            });
        }
    }

    fn process_key(
        &mut self,
        time: Instant,
        key_code: KeyCode,
        state: KeyState,
        repeat: bool,
        modifiers: Modifiers,
        out: &mut Vec<FusedInputEvent>,
    ) {
        self.keyboard_state.modifiers = modifiers;

        match state {
            KeyState::Down => {
                self.keyboard_state.pressed_keys.insert(key_code);

                out.push(FusedInputEvent::KeyDown {
                    time,
                    key_code,
                    modifiers,
                    repeat,
                });

                // Check for shortcut match (only on non-repeat)
                if !repeat {
                    if let Some((id, scope)) = self.shortcut_state.find_match(key_code, modifiers) {
                        out.push(FusedInputEvent::Shortcut { time, id, scope });
                    }
                }
            }
            KeyState::Up => {
                self.keyboard_state.pressed_keys.remove(&key_code);

                out.push(FusedInputEvent::KeyUp {
                    time,
                    key_code,
                    modifiers,
                });
            }
        }
    }

    fn cancel_active_drag(&mut self, time: Instant, out: &mut Vec<FusedInputEvent>) {
        if let Some(drag) = self.pointer_state.active_drag.take() {
            out.push(FusedInputEvent::DragEnd {
                time,
                origin: drag.origin,
                current: drag.last_pos,
                button: drag.button,
                cancelled: true,
            });
        }
    }

    /// Cancel any active drag operation (e.g., on ESC or capture loss)
    pub fn cancel_drag(&mut self, out: &mut Vec<FusedInputEvent>) {
        self.cancel_active_drag(Instant::now(), out);
    }

    /// Get current pointer position
    pub fn pointer_position(&self) -> Point {
        self.pointer_state.current_pos
    }

    /// Get current button state
    pub fn button_state(&self) -> PointerButtonsState {
        self.pointer_state.buttons
    }

    /// Check if a drag is currently active
    pub fn is_dragging(&self) -> bool {
        self.pointer_state.active_drag.is_some()
    }

    /// Get current modifier state
    pub fn modifiers(&self) -> Modifiers {
        self.keyboard_state.modifiers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_click() {
        let mut fusion = InputFusion::new();
        let mut out = Vec::new();

        let time = Instant::now();
        fusion.process_raw(
            RawInputEvent::PointerButton {
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: RawButtonState::Pressed,
                position: Point::new(100.0, 100.0),
            },
            &mut out,
        );

        assert_eq!(out.len(), 1);
        if let FusedInputEvent::PointerDown { click_count, .. } = &out[0] {
            assert_eq!(*click_count, 1);
        } else {
            panic!("Expected PointerDown event");
        }
    }

    #[test]
    fn test_double_click() {
        let mut fusion = InputFusion::new();
        let mut out = Vec::new();

        let time = Instant::now();

        // First click
        fusion.process_raw(
            RawInputEvent::PointerButton {
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: RawButtonState::Pressed,
                position: Point::new(100.0, 100.0),
            },
            &mut out,
        );
        fusion.process_raw(
            RawInputEvent::PointerButton {
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: RawButtonState::Released,
                position: Point::new(100.0, 100.0),
            },
            &mut out,
        );

        out.clear();

        // Second click (same position, immediately after)
        fusion.process_raw(
            RawInputEvent::PointerButton {
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: RawButtonState::Pressed,
                position: Point::new(101.0, 101.0),
            },
            &mut out,
        );

        assert!(!out.is_empty());
        if let FusedInputEvent::PointerDown { click_count, .. } = &out[0] {
            assert_eq!(*click_count, 2);
        } else {
            panic!("Expected PointerDown event");
        }
    }

    #[test]
    fn test_drag_detection() {
        let mut fusion = InputFusion::new();
        let mut out = Vec::new();

        let time = Instant::now();

        // Press
        fusion.process_raw(
            RawInputEvent::PointerButton {
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: RawButtonState::Pressed,
                position: Point::new(100.0, 100.0),
            },
            &mut out,
        );
        out.clear();

        // Move beyond threshold
        fusion.process_raw(
            RawInputEvent::PointerMoved {
                time,
                device: PointerDevice::Mouse,
                position: Point::new(110.0, 110.0),
                delta: (10.0, 10.0),
            },
            &mut out,
        );

        // Should have DragStart, DragUpdate, and PointerMove
        assert!(
            out.iter()
                .any(|e| matches!(e, FusedInputEvent::DragStart { .. }))
        );
        assert!(
            out.iter()
                .any(|e| matches!(e, FusedInputEvent::DragUpdate { .. }))
        );
    }

    #[test]
    fn test_scroll_normalization() {
        let mut fusion = InputFusion::new();
        let mut out = Vec::new();

        let time = Instant::now();

        // Line-based scroll
        fusion.process_raw(
            RawInputEvent::PointerWheel {
                time,
                device: PointerDevice::Mouse,
                delta: WheelDelta::Lines(0.0, 1.0),
                position: Point::new(100.0, 100.0),
            },
            &mut out,
        );

        // Scroll is coalesced - flush to emit
        fusion.flush(&mut out);
        assert_eq!(out.len(), 1);
        if let FusedInputEvent::Scroll { delta, .. } = &out[0] {
            // RFC-HAL-036 Phase 4: Mouse wheel uses 56.0 px/line for responsive scroll
            assert_eq!(delta.1, 56.0); // 1 line * 56 pixels/line (mouse wheel)
        } else {
            panic!("Expected Scroll event");
        }
    }

    // ========================================================================
    // RFC-HAL-036: Input Coalescing Tests (Phase 2)
    // Tests for the coalescing behavior with frame-synchronized flush pattern.
    // ========================================================================

    #[test]
    fn test_pointer_move_coalescing() {
        // RFC-HAL-036: Feed 10 PointerMoved, expect 1 FusedInputEvent::PointerMove
        let mut fusion = InputFusion::new();
        let mut out = Vec::new();

        let time = Instant::now();

        // Feed 10 pointer move events
        for i in 0..10 {
            fusion.process_raw(
                RawInputEvent::PointerMoved {
                    time,
                    device: PointerDevice::Mouse,
                    position: Point::new(100.0 + i as f32, 100.0 + i as f32),
                    delta: (1.0, 1.0),
                },
                &mut out,
            );
        }

        // No events emitted yet (all coalesced)
        assert_eq!(
            out.len(),
            0,
            "Events should be coalesced, not emitted immediately"
        );

        // Flush to emit coalesced event
        fusion.flush(&mut out);

        // Expect exactly 1 PointerMove
        assert_eq!(out.len(), 1, "Expected exactly 1 coalesced PointerMove");
        if let FusedInputEvent::PointerMove { pos, delta, .. } = &out[0] {
            // Position should be last (109, 109)
            assert_eq!(pos.x, 109.0);
            assert_eq!(pos.y, 109.0);
            // Delta should be sum (10, 10)
            assert_eq!(delta.0, 10.0);
            assert_eq!(delta.1, 10.0);
        } else {
            panic!("Expected PointerMove event");
        }
    }

    #[test]
    fn test_scroll_coalescing() {
        // RFC-HAL-036: Feed 5 scroll events, expect 1 Scroll with summed delta
        let mut fusion = InputFusion::new();
        let mut out = Vec::new();

        let time = Instant::now();

        // Feed 5 scroll events
        for _ in 0..5 {
            fusion.process_raw(
                RawInputEvent::PointerWheel {
                    time,
                    device: PointerDevice::Mouse,
                    delta: WheelDelta::Pixels(0.0, 10.0),
                    position: Point::new(100.0, 100.0),
                },
                &mut out,
            );
        }

        // No events emitted yet (all coalesced)
        assert_eq!(out.len(), 0, "Scroll events should be coalesced");

        // Flush to emit coalesced event
        fusion.flush(&mut out);

        // Expect exactly 1 Scroll
        assert_eq!(out.len(), 1, "Expected exactly 1 coalesced Scroll");
        if let FusedInputEvent::Scroll { delta, .. } = &out[0] {
            // Delta should be sum: 5 * 10 = 50
            assert_eq!(delta.1, 50.0);
        } else {
            panic!("Expected Scroll event");
        }
    }

    #[test]
    fn test_flush_on_interaction() {
        // RFC-HAL-036: Moves → Down should flush coalesced move before Down
        let mut fusion = InputFusion::new();
        let mut out = Vec::new();

        let time = Instant::now();

        // Feed some pointer moves
        for i in 0..3 {
            fusion.process_raw(
                RawInputEvent::PointerMoved {
                    time,
                    device: PointerDevice::Mouse,
                    position: Point::new(100.0 + i as f32, 100.0),
                    delta: (1.0, 0.0),
                },
                &mut out,
            );
        }

        // No events yet (coalesced)
        assert_eq!(out.len(), 0);

        // Now button down - should flush pending moves first
        fusion.process_raw(
            RawInputEvent::PointerButton {
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: RawButtonState::Pressed,
                position: Point::new(102.0, 100.0),
            },
            &mut out,
        );

        // Should have: 1 coalesced PointerMove + 1 PointerDown
        assert_eq!(out.len(), 2, "Expected PointerMove then PointerDown");
        assert!(matches!(out[0], FusedInputEvent::PointerMove { .. }));
        assert!(matches!(out[1], FusedInputEvent::PointerDown { .. }));

        // Verify coalesced move has correct delta
        if let FusedInputEvent::PointerMove { delta, .. } = &out[0] {
            assert_eq!(delta.0, 3.0); // Sum of 3 moves with delta 1.0 each
        }
    }

    #[test]
    fn test_drag_boundary_coalescing() {
        // RFC-HAL-036: Moves before DragStart must coalesce
        let mut fusion = InputFusion::new();
        let mut out = Vec::new();

        let time = Instant::now();

        // Press button
        fusion.process_raw(
            RawInputEvent::PointerButton {
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: RawButtonState::Pressed,
                position: Point::new(100.0, 100.0),
            },
            &mut out,
        );
        out.clear();

        // Small moves that don't trigger drag
        for i in 0..2 {
            fusion.process_raw(
                RawInputEvent::PointerMoved {
                    time,
                    device: PointerDevice::Mouse,
                    position: Point::new(101.0 + i as f32, 100.0),
                    delta: (1.0, 0.0),
                },
                &mut out,
            );
        }

        // No events yet (moves coalesced, drag threshold not reached)
        assert_eq!(out.len(), 0, "Small moves should be coalesced");

        // Move beyond drag threshold (>4px from press)
        fusion.process_raw(
            RawInputEvent::PointerMoved {
                time,
                device: PointerDevice::Mouse,
                position: Point::new(110.0, 100.0),
                delta: (8.0, 0.0),
            },
            &mut out,
        );

        // Should have: coalesced PointerMove (from before threshold), DragStart, DragUpdate
        let has_pointer_move = out
            .iter()
            .any(|e| matches!(e, FusedInputEvent::PointerMove { .. }));
        let has_drag_start = out
            .iter()
            .any(|e| matches!(e, FusedInputEvent::DragStart { .. }));
        let has_drag_update = out
            .iter()
            .any(|e| matches!(e, FusedInputEvent::DragUpdate { .. }));

        assert!(
            has_pointer_move,
            "Should flush coalesced moves before drag start"
        );
        assert!(has_drag_start, "Should emit DragStart");
        assert!(has_drag_update, "Should emit DragUpdate");
    }

    #[test]
    fn test_shortcut_matching() {
        let mut fusion = InputFusion::new();
        let mut out = Vec::new();

        // Register Ctrl+S shortcut
        let shortcut_id = fusion.register_shortcut(
            ShortcutScope::Global,
            KeyChord::new(
                KeyCode::Character('s'),
                Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            ),
        );

        let time = Instant::now();

        // Press Ctrl+S
        fusion.process_raw(
            RawInputEvent::Key {
                time,
                key_code: KeyCode::Character('s'),
                state: KeyState::Down,
                repeat: false,
                modifiers: Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            },
            &mut out,
        );

        // Should have KeyDown and Shortcut events
        assert!(
            out.iter()
                .any(|e| matches!(e, FusedInputEvent::KeyDown { .. }))
        );
        assert!(out.iter().any(|e| {
            if let FusedInputEvent::Shortcut { id, .. } = e {
                *id == shortcut_id
            } else {
                false
            }
        }));
    }

    // ========================================================================
    // RFC-HAL-036 Phase 3: Drag Update Coalescing Tests
    // ========================================================================

    #[test]
    fn test_drag_update_coalescing_basic() {
        // RFC-HAL-036 Phase 3: Feed drag updates, expect coalescing
        let mut fusion = InputFusion::new();
        let mut out = Vec::new();

        let time = Instant::now();

        // Press button at (100, 100)
        fusion.process_raw(
            RawInputEvent::PointerButton {
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: RawButtonState::Pressed,
                position: Point::new(100.0, 100.0),
            },
            &mut out,
        );
        out.clear();

        // Move beyond threshold to start drag
        fusion.process_raw(
            RawInputEvent::PointerMoved {
                time,
                device: PointerDevice::Mouse,
                position: Point::new(110.0, 100.0),
                delta: (10.0, 0.0),
            },
            &mut out,
        );

        // Should have DragStart + first DragUpdate (immediate, not coalesced)
        assert!(
            out.iter()
                .any(|e| matches!(e, FusedInputEvent::DragStart { .. })),
            "Expected DragStart"
        );
        assert!(
            out.iter()
                .any(|e| matches!(e, FusedInputEvent::DragUpdate { .. })),
            "Expected initial DragUpdate"
        );
        out.clear();

        // Send 10 small drag moves while drag is active
        for i in 0..10 {
            fusion.process_raw(
                RawInputEvent::PointerMoved {
                    time,
                    device: PointerDevice::Mouse,
                    position: Point::new(111.0 + i as f32, 100.0),
                    delta: (1.0, 0.0),
                },
                &mut out,
            );
        }

        // No DragUpdate events yet (all coalesced)
        assert_eq!(
            out.len(),
            0,
            "DragUpdate events should be coalesced, not emitted immediately"
        );

        // Flush to emit coalesced event
        fusion.flush(&mut out);

        // Expect exactly 1 coalesced DragUpdate
        assert_eq!(out.len(), 1, "Expected exactly 1 coalesced DragUpdate");
        if let FusedInputEvent::DragUpdate { current, delta, .. } = &out[0] {
            // Position should be last (120, 100)
            assert_eq!(current.x, 120.0);
            assert_eq!(current.y, 100.0);
            // Delta should be sum (10, 0)
            assert_eq!(delta.0, 10.0);
            assert_eq!(delta.1, 0.0);
        } else {
            panic!("Expected DragUpdate event");
        }
    }

    #[test]
    fn test_drag_flush_on_button_up() {
        // RFC-HAL-036 Phase 3: Button release must flush pending drag then emit DragEnd
        let mut fusion = InputFusion::new();
        let mut out = Vec::new();

        let time = Instant::now();

        // Start drag
        fusion.process_raw(
            RawInputEvent::PointerButton {
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: RawButtonState::Pressed,
                position: Point::new(100.0, 100.0),
            },
            &mut out,
        );

        fusion.process_raw(
            RawInputEvent::PointerMoved {
                time,
                device: PointerDevice::Mouse,
                position: Point::new(110.0, 100.0),
                delta: (10.0, 0.0),
            },
            &mut out,
        );
        out.clear();

        // Send some drag moves (coalesced)
        for i in 0..5 {
            fusion.process_raw(
                RawInputEvent::PointerMoved {
                    time,
                    device: PointerDevice::Mouse,
                    position: Point::new(111.0 + i as f32, 100.0),
                    delta: (1.0, 0.0),
                },
                &mut out,
            );
        }

        // No events yet
        assert_eq!(out.len(), 0, "Drag updates should be coalesced");

        // Release button
        fusion.process_raw(
            RawInputEvent::PointerButton {
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: RawButtonState::Released,
                position: Point::new(115.0, 100.0),
            },
            &mut out,
        );

        // Should have: coalesced DragUpdate, DragEnd, PointerUp
        let drag_update_count = out
            .iter()
            .filter(|e| matches!(e, FusedInputEvent::DragUpdate { .. }))
            .count();
        let has_drag_end = out
            .iter()
            .any(|e| matches!(e, FusedInputEvent::DragEnd { .. }));
        let has_pointer_up = out
            .iter()
            .any(|e| matches!(e, FusedInputEvent::PointerUp { .. }));

        assert_eq!(
            drag_update_count, 1,
            "Should have exactly 1 coalesced DragUpdate before DragEnd"
        );
        assert!(has_drag_end, "Should have DragEnd");
        assert!(has_pointer_up, "Should have PointerUp");

        // Verify ordering: DragUpdate should come before DragEnd
        let drag_update_idx = out
            .iter()
            .position(|e| matches!(e, FusedInputEvent::DragUpdate { .. }))
            .unwrap();
        let drag_end_idx = out
            .iter()
            .position(|e| matches!(e, FusedInputEvent::DragEnd { .. }))
            .unwrap();
        assert!(
            drag_update_idx < drag_end_idx,
            "DragUpdate must come before DragEnd"
        );

        // No pending drag state after
        assert!(
            fusion.pending_drag_update.is_none(),
            "No pending drag should remain"
        );
    }

    #[test]
    fn test_drag_start_order_preserved() {
        // RFC-HAL-036 Phase 3: Regression - DragStart before DragUpdate order must be preserved
        let mut fusion = InputFusion::new();
        let mut out = Vec::new();

        let time = Instant::now();

        // Press button
        fusion.process_raw(
            RawInputEvent::PointerButton {
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: RawButtonState::Pressed,
                position: Point::new(100.0, 100.0),
            },
            &mut out,
        );
        out.clear();

        // Move beyond threshold
        fusion.process_raw(
            RawInputEvent::PointerMoved {
                time,
                device: PointerDevice::Mouse,
                position: Point::new(110.0, 110.0),
                delta: (10.0, 10.0),
            },
            &mut out,
        );

        // Find positions
        let drag_start_idx = out
            .iter()
            .position(|e| matches!(e, FusedInputEvent::DragStart { .. }));
        let drag_update_idx = out
            .iter()
            .position(|e| matches!(e, FusedInputEvent::DragUpdate { .. }));

        assert!(drag_start_idx.is_some(), "Must have DragStart");
        assert!(drag_update_idx.is_some(), "Must have DragUpdate");
        assert!(
            drag_start_idx.unwrap() < drag_update_idx.unwrap(),
            "DragStart must come before DragUpdate"
        );
    }

    // ========================================================================
    // RFC-HAL-036 Phase 6: Scroll Momentum Tests
    // ========================================================================

    #[test]
    fn test_scroll_momentum_basic() {
        // RFC-HAL-036 Phase 6: Momentum emits synthetic scrolls over time
        use crate::core::app::EngineTicker;

        let mut fusion = InputFusion::new();
        let mut out = Vec::new();
        let mut ticker = EngineTicker::new(Instant::now());

        let start = Instant::now();

        // Feed a scroll event
        fusion.process_raw(
            RawInputEvent::PointerWheel {
                time: start,
                device: PointerDevice::Mouse,
                delta: WheelDelta::Pixels(0.0, 50.0),
                position: Point::new(100.0, 100.0),
            },
            &mut out,
        );

        // Flush to seed last_physical_scroll
        fusion.flush(&mut out);
        out.clear();

        // Advance time past burst gap and call update_momentum
        let t1 = start + std::time::Duration::from_millis(30);
        fusion.update_momentum(t1, &mut ticker, &mut out);

        // Should have started momentum and emitted a scroll
        assert!(fusion.is_momentum_active(), "Momentum should be active");
        assert!(!out.is_empty(), "Should emit synthetic scroll");

        // Verify it's a scroll event
        assert!(matches!(out[0], FusedInputEvent::Scroll { .. }));

        // Continue advancing and collecting events
        out.clear();
        let mut total_events = 0;
        let mut t = t1;
        for _ in 0..20 {
            t += std::time::Duration::from_millis(16); // ~60fps
            fusion.update_momentum(t, &mut ticker, &mut out);
            total_events += out.len();
            out.clear();
        }

        // Should have emitted multiple events before stopping
        assert!(total_events > 0, "Should emit multiple momentum scrolls");

        // Eventually momentum should stop
        for _ in 0..100 {
            t += std::time::Duration::from_millis(16);
            fusion.update_momentum(t, &mut ticker, &mut out);
        }
        assert!(
            !fusion.is_momentum_active(),
            "Momentum should stop eventually"
        );
    }

    #[test]
    fn test_scroll_momentum_cancel_on_new_scroll() {
        // RFC-HAL-036 Phase 6: New physical scroll cancels momentum
        use crate::core::app::EngineTicker;

        let mut fusion = InputFusion::new();
        let mut out = Vec::new();
        let mut ticker = EngineTicker::new(Instant::now());

        let start = Instant::now();

        // Start momentum
        fusion.process_raw(
            RawInputEvent::PointerWheel {
                time: start,
                device: PointerDevice::Mouse,
                delta: WheelDelta::Pixels(0.0, 50.0),
                position: Point::new(100.0, 100.0),
            },
            &mut out,
        );
        fusion.flush(&mut out);
        out.clear();

        let t1 = start + std::time::Duration::from_millis(30);
        fusion.update_momentum(t1, &mut ticker, &mut out);
        assert!(fusion.is_momentum_active(), "Momentum should be active");
        out.clear();

        // New scroll arrives - should cancel momentum
        let t2 = t1 + std::time::Duration::from_millis(50);
        fusion.process_raw(
            RawInputEvent::PointerWheel {
                time: t2,
                device: PointerDevice::Mouse,
                delta: WheelDelta::Pixels(0.0, 10.0),
                position: Point::new(100.0, 100.0),
            },
            &mut out,
        );

        assert!(
            !fusion.is_momentum_active(),
            "Momentum should be cancelled on new scroll"
        );

        // Subsequent momentum updates should produce nothing (until new momentum starts)
        out.clear();
        let t3 = t2 + std::time::Duration::from_millis(16);
        fusion.update_momentum(t3, &mut ticker, &mut out);

        // May or may not start new momentum depending on burst gap
        // Key assertion: old momentum was cancelled
    }

    #[test]
    fn test_momentum_stops_on_focus_loss() {
        // RFC-HAL-036 Phase 6: Focus loss cancels momentum
        use crate::core::app::EngineTicker;

        let mut fusion = InputFusion::new();
        let mut out = Vec::new();
        let mut ticker = EngineTicker::new(Instant::now());

        let start = Instant::now();

        // Start momentum
        fusion.process_raw(
            RawInputEvent::PointerWheel {
                time: start,
                device: PointerDevice::Mouse,
                delta: WheelDelta::Pixels(0.0, 50.0),
                position: Point::new(100.0, 100.0),
            },
            &mut out,
        );
        fusion.flush(&mut out);
        out.clear();

        let t1 = start + std::time::Duration::from_millis(30);
        fusion.update_momentum(t1, &mut ticker, &mut out);
        assert!(fusion.is_momentum_active(), "Momentum should be active");
        out.clear();

        // Focus loss
        let t2 = t1 + std::time::Duration::from_millis(50);
        fusion.process_raw(
            RawInputEvent::FocusChanged {
                time: t2,
                focused: false,
            },
            &mut out,
        );

        assert!(
            !fusion.is_momentum_active(),
            "Momentum should stop on focus loss"
        );

        // Subsequent momentum updates should produce nothing
        out.clear();
        let t3 = t2 + std::time::Duration::from_millis(16);
        fusion.update_momentum(t3, &mut ticker, &mut out);
        assert!(out.is_empty(), "No synthetic scrolls after focus loss");
    }

    #[test]
    fn test_touchpad_momentum_gain() {
        // RFC-HAL-036 Phase 6: Touchpad should have different gain than mouse
        use crate::core::app::EngineTicker;

        let mut mouse_fusion = InputFusion::new();
        let mut touchpad_fusion = InputFusion::new();
        let mut mouse_out = Vec::new();
        let mut touchpad_out = Vec::new();
        let mut mouse_ticker = EngineTicker::new(Instant::now());
        let mut touchpad_ticker = EngineTicker::new(Instant::now());

        let start = Instant::now();
        let delta = WheelDelta::Pixels(0.0, 50.0);

        // Mouse scroll
        mouse_fusion.process_raw(
            RawInputEvent::PointerWheel {
                time: start,
                device: PointerDevice::Mouse,
                delta,
                position: Point::new(100.0, 100.0),
            },
            &mut mouse_out,
        );
        mouse_fusion.flush(&mut mouse_out);
        mouse_out.clear();

        // Touchpad scroll (same delta)
        touchpad_fusion.process_raw(
            RawInputEvent::PointerWheel {
                time: start,
                device: PointerDevice::Touchpad,
                delta,
                position: Point::new(100.0, 100.0),
            },
            &mut touchpad_out,
        );
        touchpad_fusion.flush(&mut touchpad_out);
        touchpad_out.clear();

        // Start momentum for both
        let t1 = start + std::time::Duration::from_millis(30);
        mouse_fusion.update_momentum(t1, &mut mouse_ticker, &mut mouse_out);
        touchpad_fusion.update_momentum(t1, &mut touchpad_ticker, &mut touchpad_out);

        // Both should be active
        assert!(mouse_fusion.is_momentum_active());
        assert!(touchpad_fusion.is_momentum_active());

        // Collect total scroll over time
        let mut mouse_total = 0.0f32;
        let mut touchpad_total = 0.0f32;
        let mut t = t1;

        for _ in 0..50 {
            t += std::time::Duration::from_millis(16);

            mouse_out.clear();
            touchpad_out.clear();

            mouse_fusion.update_momentum(t, &mut mouse_ticker, &mut mouse_out);
            touchpad_fusion.update_momentum(t, &mut touchpad_ticker, &mut touchpad_out);

            for e in &mouse_out {
                if let FusedInputEvent::Scroll { delta, .. } = e {
                    mouse_total += delta.1.abs();
                }
            }
            for e in &touchpad_out {
                if let FusedInputEvent::Scroll { delta, .. } = e {
                    touchpad_total += delta.1.abs();
                }
            }
        }

        // Touchpad should have scrolled more (higher gain)
        assert!(
            touchpad_total > mouse_total,
            "Touchpad momentum should produce more scroll than mouse: touchpad={}, mouse={}",
            touchpad_total,
            mouse_total
        );
    }
}
