mod forbidden;
mod guard;
pub(crate) mod native_geometry;

use crate::{
    core::{
        drag_drop::DragDropState,
        focus_authority::{FocusDomainId, FocusDomainRecord, FocusRestorationFrame},
        math::{Point, RectF},
        relative_pointer::{PointerMotionPolicy, RelativeLogicalDelta, RelativePointerLeaseId, RelativePointerNormalizationEpoch},
        widget_tree::{NodeId, WidgetMountToken, WidgetTree},
    },
    utils::id::TreeWidgetId,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::{Rc, Weak},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PhysicalPressState {
    Reserved,
    Routed,
    Completed,
}

#[derive(Debug)]
pub(crate) struct PhysicalGesturePress {
    pub(crate) registry_lifetime: Rc<()>,
    pub(crate) cutoff:            crate::core::widget_tree::GeometryCausalCutoff,
    pub(crate) domain:            InteractionDomainId,
    pub(crate) window:            WindowId,
    pub(crate) pointer:           PointerId,
    pub(crate) pointer_type:      PointerType,
    pub(crate) button:            PointerButton,
    pub(crate) position:          Point,
    pub(crate) session:           GestureSessionId,
    pub(crate) state:             Cell<PhysicalPressState>,
    pub(crate) eligible:          Cell<bool>,
    pub(crate) protected:         Cell<bool>,
    pub(crate) native_geometry:   Cell<bool>,
    pub(crate) native_down:       Option<native_geometry::NativePointerSample>,
    pub(crate) physical_release:  Cell<bool>,
    next_emission:                Cell<u64>,
    delivered:                    Cell<u64>,
}

/// Identity of one native touch press admitted to an interaction domain (HAL-396).
///
/// The input owner supplies all four parts. Copying or constructing this value does
/// not reserve a press, install a session or authorize delivery to another domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchPressIdentity {
    /// Framework pointer identity assigned to this contact.
    pub pointer: PointerId,

    /// Gesture session associated with the original contact press.
    pub session: GestureSessionId,

    /// Native window to which the contact belongs.
    pub window: WindowId,

    /// Interaction domain that admitted the contact press.
    pub domain: InteractionDomainId,
}

impl PhysicalGesturePress {
    pub(crate) fn has_protected_lineage(&self) -> bool {
        self.protected.get() || self.native_geometry.get()
    }

    pub(crate) fn touch_identity(&self) -> TouchPressIdentity {
        debug_assert_eq!(self.pointer_type, PointerType::Touch);
        TouchPressIdentity {
            pointer: self.pointer,
            session: self.session,
            window:  self.window,
            domain:  self.domain,
        }
    }
}

/// Ordered native touch sample with window-logical positions and observation times.
///
/// The press identity and original Down position survive later samples (HAL-396 §2).
/// This record carries input-owner observations; widgets do not reconstruct its
/// lineage or infer a new press from its current position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QualifiedTouchMotion {
    /// Identity of the original admitted contact press.
    pub press: TouchPressIdentity,

    /// Native contact identifier carried by this sample.
    pub native_contact: u64,

    /// Original Down position in window-logical coordinates.
    pub origin: Point,

    /// Previous contact position in window-logical coordinates.
    pub previous: Point,

    /// Current contact position in window-logical coordinates.
    pub position: Point,

    /// Whether this contact started with no other active contact in its window.
    /// This press-level flag is retained across samples; it is not a first-sample flag.
    pub first_contact: bool,

    /// Observation time of the original contact Down.
    pub origin_time: Instant,

    /// Observation time associated with the previous contact position.
    pub previous_time: Instant,

    /// Observation time associated with the current contact position.
    pub time: Instant,
}

/// Motion delivered to the winning touch Scroll candidate.
///
/// The first delivered delta is measured from Down. Later deltas, including release,
/// are incremental from the preceding sample. The original observation remains
/// available in [`Self::sample`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchScrollMotion {
    /// Identity of the contact press that owns this touch-scroll delivery.
    pub press: TouchPressIdentity,

    /// Axis selected for the winning touch-scroll interaction.
    pub axis: GestureAxis,

    /// Window-logical contact displacement for this delivery.
    /// The first displacement is from Down; subsequent displacements are incremental.
    pub delta: Point,

    /// Whether this delivery carries the contact's release sample.
    pub is_release: bool,

    /// Original position, identity and time observations for this routed sample.
    pub sample: QualifiedTouchMotion,
}

/// Semantic part of a control hit by a tentative touch (HAL-397).
///
/// The receiving widget interprets the target within its own current state.
/// Selecting a target does not by itself admit a Tap or commit a Drag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchTarget {
    /// Primary control surface.
    Control,

    /// Editable value or text surface.
    Editor,

    /// Track surface used by a value control.
    Track,

    /// Increment affordance of a value control.
    Increment,

    /// Decrement affordance of a value control.
    Decrement,

    /// Widget-defined item target.
    Item(
        /// Item key supplied and interpreted by the receiving widget.
        u64,
    ),

    /// Popup-dismissal target.
    DismissPopup,
}

/// Current engine-supplied facts for a tentative hit on a touch owner.
///
/// The widget classifies these owner-local facts into a [`TouchTarget`]. The engine
/// retains the routing and popup geometry needed to qualify that classification.
#[derive(Debug, Clone, Copy)]
pub struct TouchHit {
    /// Hit position in the current owner's local logical coordinates.
    pub local_position: Point,

    /// Current hit owner's logical allocation size.
    pub size: crate::core::math::Size,

    // Internal routing facts remain with the engine.
    pub(crate) position: Point,
    pub(crate) origin:   PointerRouteOrigin,
    pub(crate) popup:    Option<crate::core::widget_tree::ComboPopupInputGeometry>,
}

/// One admitted touch Tap delivered to its revalidated semantic target.
///
/// The delivery grants no pointer-down or drag-selection authority (HAL-397).
#[derive(Debug, Clone, Copy)]
pub struct TouchTap {
    /// Original admitted contact press associated with this Tap.
    pub press: TouchPressIdentity,

    /// Revalidated semantic target interpreted by the receiving widget.
    pub target: TouchTarget,

    /// Tap position in the receiving owner's local logical coordinates.
    pub local_position: Point,
}

/// Absolute local position delivered after a declared touch Drag candidate wins.
///
/// Gesture admission and capture stay with the input owner; this value carries the
/// accepted contact's motion or release observation (HAL-397).
#[derive(Debug, Clone, Copy)]
pub struct TouchDragMotion {
    /// Original admitted contact press associated with the winning Drag.
    pub press: TouchPressIdentity,

    /// Current absolute position in the receiving owner's local logical coordinates.
    pub local_position: Point,

    /// Whether this delivery is the contact's release sample.
    pub is_release: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PendingTouchTap {
    pub mount:          WidgetMountToken,
    pub target:         TouchTarget,
    pub origin:         PointerRouteOrigin,
    pub rect:           crate::core::math::RectF,
    pub viewport:       Option<crate::core::math::RectF>,
    pub scroll:         (f32, f32),
    pub popup_revision: Option<u64>,
    pub popup_rows:     Option<crate::core::math::RectF>,
}

/// Fused-input envelope with an immutable payload and optional registry-issued press provenance.
///
/// Cloning retains the shared payload, existing provenance and emission identity;
/// it does not reserve another press or deliver an event. Reading the payload or
/// copying its touch facts does not admit input to another window, domain or widget.
#[derive(Debug, Clone)]
pub struct SessionQualifiedInput {
    event:                      Rc<FusedInputEvent>,
    pub(crate) press:           Option<Rc<PhysicalGesturePress>>,
    ordinal:                    u64,
    registered_global_shortcut: Option<ShortcutId>,
    touch_motion:               Option<QualifiedTouchMotion>,
    pub(crate) native_pointer:  Option<native_geometry::NativePointerBatch>,
}

impl SessionQualifiedInput {
    /// Borrows the stored fused payload without copying, routing or consuming it.
    /// This query does not advance the envelope's delivery state.
    pub fn event(&self) -> &FusedInputEvent {
        &self.event
    }

    /// Copies the original qualified touch facts when this envelope carries them.
    /// `None` means no such facts were stored; they are not reconstructed from a fused
    /// position. Copying them does not reserve another press or advance delivery state.
    pub fn touch_motion(&self) -> Option<QualifiedTouchMotion> {
        self.touch_motion
    }

    pub(crate) fn emitted(event: FusedInputEvent, press: Option<Rc<PhysicalGesturePress>>) -> Self {
        let ordinal = press.as_ref().map_or(0, |press| {
            let next = press.next_emission.get().checked_add(1).expect("INV-ABSOLUTE-PRESS-EMISSION-NONREUSE");
            press.next_emission.set(next);
            next
        });
        Self {
            event: Rc::new(event),
            press,
            ordinal,
            registered_global_shortcut: None,
            touch_motion: None,
            native_pointer: None,
        }
    }

    pub(crate) fn emitted_touch(event: FusedInputEvent, press: Option<Rc<PhysicalGesturePress>>, motion: Option<QualifiedTouchMotion>) -> Self {
        let mut input = Self::emitted(event, press);
        input.touch_motion = motion;
        input
    }

    pub(crate) fn emitted_native(
        event: FusedInputEvent, press: Option<Rc<PhysicalGesturePress>>, sample: Option<native_geometry::NativePointerBatch>,
    ) -> Self {
        let mut input = Self::emitted(event, press);
        input.native_pointer = sample;
        input
    }

    pub(crate) fn emitted_key(event: FusedInputEvent, registered_global_shortcut: Option<ShortcutId>) -> Self {
        let mut input = Self::emitted(event, None);
        input.registered_global_shortcut = registered_global_shortcut;
        input
    }

    pub(crate) fn registered_global_shortcut(&self) -> Option<ShortcutId> {
        self.registered_global_shortcut
    }

    #[cfg(test)]
    pub(crate) fn unqualified(event: FusedInputEvent) -> Self {
        Self::emitted(event, None)
    }

    pub(crate) fn is_replayed(&self) -> bool {
        self.press.as_ref().is_some_and(|press| self.ordinal <= press.delivered.get())
    }

    pub(crate) fn finish_delivery(&self, consumed: bool) {
        if let Some(press) = &self.press {
            if self.ordinal <= press.delivered.get() {
                return;
            }
            press.delivered.set(press.delivered.get().max(self.ordinal));
            if consumed && matches!(self.event(), FusedInputEvent::PointerDown { .. } | FusedInputEvent::TouchDown { .. }) {
                press.eligible.set(false);
            }
        }
    }
}

/// SPEC-HAL-326 §12.x INV-F9: Re-exported for widget-facing directional
/// focus entry. Widgets read this via `EventContext::focus_entry_direction()`.
pub use crate::core::event_router::Direction;

// ============================================================================
// SPEC-HAL-151: Window Identity & Interaction Domains
// ============================================================================

/// Framework window identity carried by input observations and window/domain mappings (HAL-151).
///
/// INV-151-WINDOW-ORIGIN: Input retains the originating window identity.
/// The public integer wrapper does not validate uniqueness, register a window or
/// resolve a native handle; those responsibilities remain with the existing owners.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowId(
    /// Stored framework window number; construction performs no ownership validation.
    pub u64,
);

impl WindowId {
    /// Zero-valued identity of the primary framework window, distinct from additional windows.
    /// Reading this constant does not create, register or activate a window.
    pub const PRIMARY: WindowId = WindowId(0);
}

/// Identity of an isolated input-routing state in the interaction-domain registry (HAL-151).
///
/// INV-151-DOMAIN-ISOLATION keeps focus, capture and gesture state within its domain.
/// Constructing the public integer wrapper does not create a state, establish a
/// window mapping or grant routing admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InteractionDomainId(
    /// Stored interaction-domain number; construction performs no registry lookup.
    pub u64,
);

impl InteractionDomainId {
    /// Zero-valued identity of the primary interaction domain.
    /// The normal registry constructor registers it with the primary window;
    /// the constant itself creates no state or mapping.
    pub const PRIMARY: InteractionDomainId = InteractionDomainId(0);
}

// ============================================================================
// SPEC-HAL-176: Keyboard Authority Mode
// ============================================================================

/// Stored keyboard-authority mode for one interaction domain (HAL-176, qualified by HAL-328).
///
/// INV-176-MODE-1: Exactly one mode is active per interaction domain.
/// INV-176-MODE-2: Explicit mode transitions remain governed by action dispatch;
/// existing lifecycle retirement follows HAL-328. Constructing a mode value does not
/// perform a transition, acquire Capture or deliver lifecycle notifications.
/// The construction-time `UiInteractionPolicy` separately qualifies keyboard delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardAuthorityMode {
    /// Navigation interpretation through the existing binding and structural-navigation owners.
    /// `PointerDriven` still forbids focus-only UI keyboard delivery in this mode;
    /// selecting Navigation does not override the application interaction policy.
    Navigation,

    /// Keyboard authority held by the captured widget under the existing HAL-328 input chain.
    /// Escape releases Capture unconditionally. Tab, modifier-command fallback and native
    /// reservations retain their framework/App priorities; ordinary text keeps its editing meaning.
    Capture,
}

impl Default for KeyboardAuthorityMode {
    /// Returns `Navigation` without dispatching a transition or delivering focus/Capture lifecycle.
    fn default() -> Self {
        // System starts in Navigation mode.
        // INV-176-MODE-3: Default mode is Navigation.
        Self::Navigation
    }
}

/// Construction-time application interaction policy from HAL-328, separate from keyboard mode.
///
/// The default is `NavigationAndCapture`. Policy qualifies UI keyboard delivery and
/// navigation-only framework cues without replacing actual focus or Capture facts.
/// This value is not a third authority mode, a skin choice or a runtime toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UiInteractionPolicy {
    /// Default policy retaining keyboard navigation and explicit Capture through the existing input owners.
    #[default]
    NavigationAndCapture,

    /// Pointer-driven UI policy: ordinary widget keyboard delivery requires actual Capture.
    /// Explicit Screen/App commands, native reservations, Escape and captured editing/IME
    /// retain their existing priorities. Navigation-only cues are suppressed without clearing semantic focus.
    PointerDriven,
}

// ============================================================================
// SPEC-HAL-009: Event Types
// ============================================================================

/// Stored Control, Alt, Shift and Meta flags on an input observation.
/// The default clears all four flags. This record does not read hardware state or
/// establish keyboard Capture; binding matchers decide how supplied flags participate.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    /// Stored Control flag; `Default` is `false`.
    pub ctrl: bool,

    /// Stored Alt flag; `Default` is `false`.
    pub alt: bool,

    /// Stored Shift flag; `Default` is `false`.
    pub shift: bool,

    /// Stored Meta flag; `Default` is `false`.
    pub meta: bool,
}

/// Framework button role supplied by the existing pointer-input owner.
/// These values describe the three supported roles; constructing one does not poll
/// hardware, change stored button state or acquire pointer capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerButton {
    /// Primary role used by the existing left-mouse-button mapping.
    Primary,

    /// Secondary role used by the existing right-mouse-button mapping.
    Secondary,

    /// Auxiliary role used by the existing middle-mouse-button mapping.
    Auxiliary,
}

/// Explicit Mouse, Touch or Pen classification carried by each pointer event.
/// The existing contract requires the input owner to supply this value; do not infer
/// it from another device field or silently default it to Mouse. Static gesture
/// queries remain separate from candidate admission, arbitration and capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerType {
    /// Physical mouse classification for the existing static gesture matrix.
    Mouse,

    /// Touch-contact classification, separate from a raw touchpad source.
    Touch,

    /// Stylus or pen classification for the existing static gesture matrix.
    Pen,
}

impl PointerType {
    /// Tests the existing static pointer-type/gesture matrix.
    /// Mouse admits Drag, Scroll, Resize, Select and Custom; Touch admits Scroll, Drag,
    /// Pinch and Swipe; Pen admits Draw, Drag and Select. This query does not inspect
    /// widget state, focus, capture or axis arbitration, and does not commit a gesture.
    pub fn is_gesture_legal(self, gesture: GestureKind) -> bool {
        match self {
            PointerType::Mouse => matches!(gesture, GestureKind::Drag | GestureKind::Scroll | GestureKind::Resize | GestureKind::Select | GestureKind::Custom),
            PointerType::Touch => matches!(gesture, GestureKind::Scroll | GestureKind::Drag | GestureKind::Pinch | GestureKind::Swipe),
            PointerType::Pen => {
                matches!(gesture, GestureKind::Draw | GestureKind::Drag | GestureKind::Select)
            }
        }
    }

    /// Returns Drag for Mouse, Scroll for Touch and Draw for Pen.
    /// This identifies the existing primary kind without committing it; session arbitration
    /// and lifetime remain with the input owner.
    pub fn primary_gesture(self) -> GestureKind {
        match self {
            PointerType::Mouse => GestureKind::Drag,
            PointerType::Touch => GestureKind::Scroll,
            PointerType::Pen => GestureKind::Draw,
        }
    }

    /// Compares the supplied kind with this pointer type's existing primary kind.
    pub fn is_primary_gesture(self, gesture: GestureKind) -> bool {
        self.primary_gesture() == gesture
    }
}

/// Supplied kind of a pointer observation or qualified higher-level notification.
/// Constructing a variant does not classify clicks, recognize a drag threshold or
/// admit pointer capture; the existing input owners produce and route those events.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerEventKind {
    /// Pointer-button Down notification.
    Down,

    /// Pointer-button Up notification.
    Up,

    /// Pointer-motion notification, separate from qualified drag-start activation.
    Move,

    /// Scroll notification carrying the input owner's supplied deltas.
    Scroll {
        /// Supplied horizontal scroll delta.
        delta_x: f32,

        /// Supplied vertical scroll delta.
        delta_y: f32,
    },

    /// Existing input-owner notification of a classified double click.
    DoubleClick,

    /// Existing input-owner notification of a classified triple click.
    TripleClick,

    /// Drag-start notification after the existing input owner's movement threshold.
    /// The existing ListView resize-activation contract uses this rather than ordinary Move.
    DragStart,
}

/// Owned pointer observation with explicit identity, type and two coordinate spaces.
/// The input owner supplies root/window and current widget-local positions. This record
/// performs no coordinate conversion, hit test, type inference or capture admission.
#[derive(Debug, Clone)]
pub struct PointerEvent {
    /// Supplied pointer-stream identity; ordinary mouse input uses [`PointerId::MOUSE`].
    pub id: PointerId,

    /// Coordinates supplied in root/window space.
    pub global_pos: (f32, f32),

    /// Coordinates supplied in the current widget's local space.
    pub local_pos: (f32, f32),

    /// Supplied observation or higher-level notification kind.
    pub kind: PointerEventKind,

    /// Optional button identity supplied for this notification.
    /// The raw record does not validate consistency between this field and its kind.
    pub button: Option<PointerButton>,

    /// Modifier flags associated with the supplied pointer observation.
    pub modifiers: Modifiers,

    /// Required explicit pointer classification; it is not inferred from other fields.
    pub pointer_type: PointerType,
}

/// Framework logical key identity, separate from a physical keyboard position.
/// A character value is one supplied Unicode scalar, not a committed text/IME event.
/// This raw value performs no case folding or input admission; `Unknown` may coexist
/// with a known physical identity in the same observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum KeyCode {
    /// No logical key identity was supplied; physical identity remains independent.
    Unknown,

    /// A supplied logical Unicode scalar, separate from committed text and IME composition.
    Character(char),

    /// Logical Enter key identity.
    Enter,

    /// Logical Tab key identity.
    Tab,

    /// Logical Backspace key identity.
    Backspace,

    /// Logical Delete key identity.
    Delete,

    /// Logical left-arrow key identity.
    Left,

    /// Logical right-arrow key identity.
    Right,

    /// Logical up-arrow key identity.
    Up,

    /// Logical down-arrow key identity.
    Down,

    /// Logical Home key identity.
    Home,

    /// Logical End key identity.
    End,

    /// Logical Page Up key identity.
    PageUp,

    /// Logical Page Down key identity.
    PageDown,

    /// Logical Escape key identity.
    Escape,

    /// Logical Space key identity.
    Space,

    /// Logical F1 key identity.
    F1,

    /// Logical F2 key identity.
    F2,

    /// Logical F3 key identity.
    F3,

    /// Logical F4 key identity.
    F4,

    /// Logical F5 key identity.
    F5,

    /// Logical F6 key identity.
    F6,

    /// Logical F7 key identity.
    F7,

    /// Logical F8 key identity.
    F8,

    /// Logical F9 key identity.
    F9,

    /// Logical F10 key identity.
    F10,

    /// Logical F11 key identity.
    F11,

    /// Logical F12 key identity.
    F12,

    // Modifier keys - needed so event_router can track modifier state changes
    /// Logical Shift modifier-key identity.
    Shift,

    /// Logical Control modifier-key identity.
    Control,

    /// Logical Alt modifier-key identity.
    Alt,

    /// Logical Meta modifier-key identity.
    Meta,
}

/// Framework-owned physical keyboard positions, independent of produced text and layout.
/// The names identify positions rather than logical characters. `Unknown` is the default;
/// constructing or matching a value does not guarantee that an OS delivers that position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub enum PhysicalKeyCode {
    /// No known physical position was supplied; this is the default value.
    #[default]
    Unknown,

    /// Physical `KeyA` position.
    KeyA,

    /// Physical `KeyB` position.
    KeyB,

    /// Physical `KeyC` position.
    KeyC,

    /// Physical `KeyD` position.
    KeyD,

    /// Physical `KeyE` position.
    KeyE,

    /// Physical `KeyF` position.
    KeyF,

    /// Physical `KeyG` position.
    KeyG,

    /// Physical `KeyH` position.
    KeyH,

    /// Physical `KeyI` position.
    KeyI,

    /// Physical `KeyJ` position.
    KeyJ,

    /// Physical `KeyK` position.
    KeyK,

    /// Physical `KeyL` position.
    KeyL,

    /// Physical `KeyM` position.
    KeyM,

    /// Physical `KeyN` position.
    KeyN,

    /// Physical `KeyO` position.
    KeyO,

    /// Physical `KeyP` position.
    KeyP,

    /// Physical `KeyQ` position.
    KeyQ,

    /// Physical `KeyR` position.
    KeyR,

    /// Physical `KeyS` position.
    KeyS,

    /// Physical `KeyT` position.
    KeyT,

    /// Physical `KeyU` position.
    KeyU,

    /// Physical `KeyV` position.
    KeyV,

    /// Physical `KeyW` position.
    KeyW,

    /// Physical `KeyX` position.
    KeyX,

    /// Physical `KeyY` position.
    KeyY,

    /// Physical `KeyZ` position.
    KeyZ,

    /// Physical `Digit0` position.
    Digit0,

    /// Physical `Digit1` position.
    Digit1,

    /// Physical `Digit2` position.
    Digit2,

    /// Physical `Digit3` position.
    Digit3,

    /// Physical `Digit4` position.
    Digit4,

    /// Physical `Digit5` position.
    Digit5,

    /// Physical `Digit6` position.
    Digit6,

    /// Physical `Digit7` position.
    Digit7,

    /// Physical `Digit8` position.
    Digit8,

    /// Physical `Digit9` position.
    Digit9,

    /// Physical `Backquote` position.
    Backquote,

    /// Physical `Backslash` position.
    Backslash,

    /// Physical `BracketLeft` position.
    BracketLeft,

    /// Physical `BracketRight` position.
    BracketRight,

    /// Physical `Comma` position.
    Comma,

    /// Physical `Equal` position.
    Equal,

    /// Physical `Minus` position.
    Minus,

    /// Physical `Period` position.
    Period,

    /// Physical `Quote` position.
    Quote,

    /// Physical `Semicolon` position.
    Semicolon,

    /// Physical `Slash` position.
    Slash,

    /// Physical `IntlBackslash` position.
    IntlBackslash,

    /// Physical `IntlRo` position.
    IntlRo,

    /// Physical `IntlYen` position.
    IntlYen,

    /// Physical `Enter` position.
    Enter,

    /// Physical `Tab` position.
    Tab,

    /// Physical `Backspace` position.
    Backspace,

    /// Physical `Delete` position.
    Delete,

    /// Physical `Space` position.
    Space,

    /// Physical `Escape` position.
    Escape,

    /// Physical `Insert` position.
    Insert,

    /// Physical `Home` position.
    Home,

    /// Physical `End` position.
    End,

    /// Physical `PageUp` position.
    PageUp,

    /// Physical `PageDown` position.
    PageDown,

    /// Physical `ArrowLeft` position.
    ArrowLeft,

    /// Physical `ArrowRight` position.
    ArrowRight,

    /// Physical `ArrowUp` position.
    ArrowUp,

    /// Physical `ArrowDown` position.
    ArrowDown,

    /// Physical `ShiftLeft` position.
    ShiftLeft,

    /// Physical `ShiftRight` position.
    ShiftRight,

    /// Physical `ControlLeft` position.
    ControlLeft,

    /// Physical `ControlRight` position.
    ControlRight,

    /// Physical `AltLeft` position.
    AltLeft,

    /// Physical `AltRight` position.
    AltRight,

    /// Physical `SuperLeft` position.
    SuperLeft,

    /// Physical `SuperRight` position.
    SuperRight,

    /// Physical `CapsLock` position.
    CapsLock,

    /// Physical `NumLock` position.
    NumLock,

    /// Physical `ScrollLock` position.
    ScrollLock,

    /// Physical `ContextMenu` position.
    ContextMenu,

    /// Physical `PrintScreen` position.
    PrintScreen,

    /// Physical `Pause` position.
    Pause,

    /// Physical `Numpad0` position.
    Numpad0,

    /// Physical `Numpad1` position.
    Numpad1,

    /// Physical `Numpad2` position.
    Numpad2,

    /// Physical `Numpad3` position.
    Numpad3,

    /// Physical `Numpad4` position.
    Numpad4,

    /// Physical `Numpad5` position.
    Numpad5,

    /// Physical `Numpad6` position.
    Numpad6,

    /// Physical `Numpad7` position.
    Numpad7,

    /// Physical `Numpad8` position.
    Numpad8,

    /// Physical `Numpad9` position.
    Numpad9,

    /// Physical `NumpadAdd` position.
    NumpadAdd,

    /// Physical `NumpadSubtract` position.
    NumpadSubtract,

    /// Physical `NumpadMultiply` position.
    NumpadMultiply,

    /// Physical `NumpadDivide` position.
    NumpadDivide,

    /// Physical `NumpadDecimal` position.
    NumpadDecimal,

    /// Physical `NumpadEnter` position.
    NumpadEnter,

    /// Physical `NumpadEqual` position.
    NumpadEqual,

    /// Physical `NumpadComma` position.
    NumpadComma,

    /// Physical `NumpadBackspace` position.
    NumpadBackspace,

    /// Physical `NumpadClear` position.
    NumpadClear,

    /// Physical `F1` position.
    F1,

    /// Physical `F2` position.
    F2,

    /// Physical `F3` position.
    F3,

    /// Physical `F4` position.
    F4,

    /// Physical `F5` position.
    F5,

    /// Physical `F6` position.
    F6,

    /// Physical `F7` position.
    F7,

    /// Physical `F8` position.
    F8,

    /// Physical `F9` position.
    F9,

    /// Physical `F10` position.
    F10,

    /// Physical `F11` position.
    F11,

    /// Physical `F12` position.
    F12,

    /// Physical `F13` position.
    F13,

    /// Physical `F14` position.
    F14,

    /// Physical `F15` position.
    F15,

    /// Physical `F16` position.
    F16,

    /// Physical `F17` position.
    F17,

    /// Physical `F18` position.
    F18,

    /// Physical `F19` position.
    F19,

    /// Physical `F20` position.
    F20,

    /// Physical `F21` position.
    F21,

    /// Physical `F22` position.
    F22,

    /// Physical `F23` position.
    F23,

    /// Physical `F24` position.
    F24,
}

impl PhysicalKeyCode {
    /// Recognizes the eight left/right Shift, Control, Alt and Super positions.
    /// Lock keys are not included. This classification does not inspect logical identity,
    /// modifier flags, current Capture or OS reservations.
    pub fn is_modifier(self) -> bool {
        matches!(
            self,
            Self::ShiftLeft | Self::ShiftRight | Self::ControlLeft | Self::ControlRight | Self::AltLeft | Self::AltRight | Self::SuperLeft | Self::SuperRight
        )
    }
}

/// Explicit logical or physical identity used by a key binding.
/// The variants are distinct values, with no fallback or alias between them.
/// [`Self::matches`] rejects Unknown identities; ordinary value equality and construction
/// are separate from input matching and admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum BindingKey {
    /// Matches the supplied logical identity only, without falling back to physical identity.
    Logical(KeyCode),

    /// Matches the supplied physical position only, without falling back to logical identity.
    Physical(PhysicalKeyCode),
}

/// Typed refusal from constructors requiring a known physical key identity.
/// This value describes unavailable identity, not a command execution result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownPhysicalKey;

impl std::fmt::Display for UnknownPhysicalKey {
    /// Formats the existing unknown-physical-identity diagnostic.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("physical key identity is unknown")
    }
}

impl std::error::Error for UnknownPhysicalKey {}

/// Identity of an existing reserved keyboard operation whose owner still executes it.
/// This is observation/admission metadata, not permission to intercept or invoke the
/// clipboard or fullscreen operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardKeyReservation {
    /// Reservation associated with an existing clipboard operation.
    /// Physical response recording does not treat this reservation alone as a hard refusal.
    Clipboard,

    /// Reservation associated with the existing fullscreen operation.
    Fullscreen,
}

impl KeyboardKeyReservation {
    /// Recognizes only the existing Shift+F fullscreen reservation pattern.
    /// Requires an initial non-repeated Down for logical `f` or `F`, Shift held and Control,
    /// Alt and Meta absent. Returns `None` otherwise; it neither executes fullscreen nor
    /// recognizes a clipboard reservation.
    pub fn from_observed_key(key: KeyCode, modifiers: Modifiers, is_down: bool, is_repeat: bool) -> Option<Self> {
        (is_down && !is_repeat && matches!(key, KeyCode::Character('f' | 'F')) && modifiers.shift && !modifiers.ctrl && !modifiers.alt && !modifiers.meta)
            .then_some(Self::Fullscreen)
    }
}

/// Reason carried by keyboard Capture interruption or physical-recording refusal.
/// These facts do not themselves change Capture, focus or command execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardCaptureInterruptionReason {
    /// An existing reserved keyboard operation owns the path.
    Reserved(KeyboardKeyReservation),

    /// An existing application-owned consumption path.
    AppConsumed,

    /// The existing Escape interruption path.
    Escape,

    /// The existing Tab interruption path.
    Tab,

    /// The existing focus-loss interruption path.
    FocusLost,
}

/// Owned interruption facts supplied by the existing keyboard Capture owner.
/// The optional key observation is data; this record does not route or replay it,
/// reacquire Capture or independently change focus.
#[derive(Debug, Clone)]
pub struct KeyboardCaptureInterruption {
    /// Owner-supplied reason for interrupting keyboard Capture.
    pub reason: KeyboardCaptureInterruptionReason,

    /// Optional associated key observation; the reason need not carry a key.
    pub key: Option<KeyEvent>,
}

impl From<KeyCode> for BindingKey {
    /// Wraps a logical key unchanged without normalization or binding registration.
    fn from(key: KeyCode) -> Self {
        Self::Logical(key)
    }
}

impl PartialEq<KeyCode> for BindingKey {
    /// Compares a logical variant to the supplied logical key using ordinary equality.
    /// Physical variants return `false`. Unlike [`Self::matches`], this raw equality permits
    /// the stored logical Unknown value to equal `KeyCode::Unknown`.
    fn eq(&self, key: &KeyCode) -> bool {
        matches!(self, Self::Logical(logical) if logical == key)
    }
}

impl BindingKey {
    /// Compares the corresponding supplied identity and rejects an Unknown stored key.
    /// Logical and physical variants do not cross-match. This checks no modifiers,
    /// Down/repeat state, reservation, binding priority or command availability.
    pub fn matches(self, logical: KeyCode, physical: PhysicalKeyCode) -> bool {
        match self {
            Self::Logical(key) => key != KeyCode::Unknown && key == logical,
            Self::Physical(key) => key != PhysicalKeyCode::Unknown && key == physical,
        }
    }
}

/// Owned logical/physical key observation with supplied state, modifiers and optional text.
/// Public fields are stored data rather than validation or delivery admission. Text/IME
/// processing and keyboard Capture remain with their existing owners.
#[derive(Debug, Clone)]
pub struct KeyEvent {
    /// Supplied logical identity; it may be Unknown independently of the physical position.
    pub key_code: KeyCode,

    /// Supplied physical position; it is not derived from the logical character here.
    pub physical_key: PhysicalKeyCode,

    /// Whether the observation represents a key Down rather than Up.
    pub is_down: bool,

    /// Supplied repeat flag; recording admission separately requires an initial Down.
    pub is_repeat: bool,

    /// Modifier flags associated with the supplied observation.
    pub modifiers: Modifiers,

    /// Optional text associated with the observation, separate from committed IME delivery.
    /// This raw record does not validate that a supplied string is nonempty.
    pub text: Option<String>,
}

/// Typed reason an observed response cannot be recorded as a physical binding.
/// These outcomes describe recording admission, not a wrong trainer answer, action
/// availability or a promise of future OS input delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicalBindingUnavailable {
    /// No actual key observation was supplied.
    Unobserved,

    /// The observation has no known physical position.
    UnknownPhysicalKey,

    /// The observation is an Up or repeated Down rather than an initial Down.
    NotInitialDown,

    /// The physical or logical identity is classified as a modifier key.
    ModifierOnly,

    /// An existing hard-reserved path refuses recording with its supplied interruption reason.
    Reserved(KeyboardCaptureInterruptionReason),
}

/// Checks whether this actual observation is admissible for physical response recording.
/// Checks observation presence, initial Down, hard reservation, known physical identity
/// and non-modifier identity in that order. Existing Escape, Tab, F9 and Shift+F paths
/// remain reserved; an explicit Clipboard reservation alone is not hard here.
///
/// Success does not register a binding, execute a reserved operation or promise future
/// OS delivery or keyboard-layout coverage. Existing input and command owners retain
/// their separate admission and execution responsibilities.
pub fn physical_binding_support(observation: Option<&KeyEvent>, reservation: Option<KeyboardKeyReservation>) -> Result<(), PhysicalBindingUnavailable> {
    let key = observation.ok_or(PhysicalBindingUnavailable::Unobserved)?;

    // Record the initial response, rather than a release or repeat.
    if !key.is_down || key.is_repeat {
        return Err(PhysicalBindingUnavailable::NotInitialDown);
    }

    // Clipboard ownership does not itself make recording hard-reserved.
    let hard = reservation
        .filter(|reservation| *reservation != KeyboardKeyReservation::Clipboard)
        .map(KeyboardCaptureInterruptionReason::Reserved)
        .or_else(|| match key.key_code {
            KeyCode::Escape => Some(KeyboardCaptureInterruptionReason::Escape),
            KeyCode::Tab => Some(KeyboardCaptureInterruptionReason::Tab),
            KeyCode::F9 => Some(KeyboardCaptureInterruptionReason::AppConsumed),
            _ => KeyboardKeyReservation::from_observed_key(key.key_code, key.modifiers, key.is_down, key.is_repeat)
                .map(KeyboardCaptureInterruptionReason::Reserved),
        });

    // Refuse hard reservations before inspecting the physical response.
    if let Some(reason) = hard {
        return Err(PhysicalBindingUnavailable::Reserved(reason));
    }

    // Do not reconstruct a missing physical identity from logical text.
    if key.physical_key == PhysicalKeyCode::Unknown {
        return Err(PhysicalBindingUnavailable::UnknownPhysicalKey);
    }

    // Keep modifier state changes out of the recorded response identity.
    if key.physical_key.is_modifier() || matches!(key.key_code, KeyCode::Control | KeyCode::Alt | KeyCode::Shift | KeyCode::Meta) {
        return Err(PhysicalBindingUnavailable::ModifierOnly);
    }

    Ok(())
}

impl FusedInputEvent {
    /// Copies a key observation from a fused Down or Up; other fused kinds return `None`.
    /// Down retains the supplied repeat flag, while Up reports `false`. Both produce no text
    /// payload. Constructing this record does not route or admit it for widget delivery.
    pub fn key_event(&self) -> Option<KeyEvent> {
        match self {
            Self::KeyDown {
                key_code,
                physical_key,
                modifiers,
                repeat,
                ..
            } => Some(KeyEvent {
                key_code:     *key_code,
                physical_key: *physical_key,
                is_down:      true,
                is_repeat:    *repeat,
                modifiers:    *modifiers,
                text:         None,
            }),
            Self::KeyUp {
                key_code,
                physical_key,
                modifiers,
                ..
            } => Some(KeyEvent {
                key_code:     *key_code,
                physical_key: *physical_key,
                is_down:      false,
                is_repeat:    false,
                modifiers:    *modifiers,
                text:         None,
            }),
            _ => None,
        }
    }
}

/// Focus notification value for window and widget observations.
///
/// This value reports a focus condition; it does not request focus, change the
/// keyboard authority mode or acquire pointer capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusEvent {
    /// Window-focus gain notification.
    FocusGained,

    /// Window-focus loss notification.
    FocusLost,

    /// Keyboard-focus gain notification identifying a widget.
    WidgetFocusGained(
        /// Widget identified by the focus-gain observation.
        TreeWidgetId,
    ),

    /// Keyboard-focus loss notification identifying a widget.
    WidgetFocusLost(
        /// Widget identified by the focus-loss observation.
        TreeWidgetId,
    ),
}

/// Supplied window notification value.
///
/// The window owner interprets the reported extent and scale. Constructing this
/// value does not resize a window, configure a surface or acknowledge a close request.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowEvent {
    /// Resize notification carrying the reported extent.
    Resized {
        /// Reported width carried by this resize notification.
        width: u32,

        /// Reported height carried by this resize notification.
        height: u32,
    },

    /// Notification that closing the window has been requested.
    CloseRequested,

    /// Notification carrying a newly reported scale factor.
    ScaleFactorChanged {
        /// Reported scale factor carried by this notification.
        scale_factor: f32,
    },
}

// ============================================================================
// Cursor Icons (for hover affordances)
// ============================================================================

/// Cursor request value submitted through the current event context.
///
/// [`EventContext::request_cursor`](crate::core::widget::EventContext::request_cursor)
/// records a request; the router owns acceptance, visibility policy and consumption
/// (INV-CURSOR-EPHEMERAL). The value grants no pointer capture or persistent cursor lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CursorIcon {
    /// Default system shape, also this enum's derived default.
    #[default]
    Default,

    /// Text-selection or text-entry affordance.
    Text,

    /// Clickable-element pointer affordance.
    Pointer,

    /// Column-resize affordance.
    ColResize,

    /// Row-resize affordance.
    RowResize,

    /// East-west resize affordance.
    EwResize,

    /// North-south resize affordance.
    NsResize,

    /// Northwest-southeast diagonal resize affordance.
    NwseResize,

    /// Northeast-southwest diagonal resize affordance.
    NeswResize,

    /// Move or drag affordance.
    Move,

    /// Unavailable-operation affordance.
    NotAllowed,

    /// Crosshair affordance.
    Crosshair,

    /// Busy or waiting affordance.
    Wait,

    /// Hidden-cursor request for the existing mouse-capture-qualified router lane.
    /// Visibility is applied separately from `cursor_to_winit`.
    Hidden,
}

/// Converts a framework cursor request to its existing winit icon mapping.
///
/// Visible variants map to the corresponding winit shape. `CursorIcon::Hidden` maps
/// to winit's default shape; this pure conversion does not hide the cursor. The caller
/// retains responsibility for the separate visibility operation.
pub fn cursor_to_winit(cursor: CursorIcon) -> winit::window::CursorIcon {
    match cursor {
        CursorIcon::Default => winit::window::CursorIcon::Default,
        CursorIcon::Text => winit::window::CursorIcon::Text,
        CursorIcon::Pointer => winit::window::CursorIcon::Pointer,
        CursorIcon::ColResize => winit::window::CursorIcon::ColResize,
        CursorIcon::RowResize => winit::window::CursorIcon::RowResize,
        CursorIcon::EwResize => winit::window::CursorIcon::EwResize,
        CursorIcon::NsResize => winit::window::CursorIcon::NsResize,
        CursorIcon::NwseResize => winit::window::CursorIcon::NwseResize,
        CursorIcon::NeswResize => winit::window::CursorIcon::NeswResize,
        CursorIcon::Move => winit::window::CursorIcon::Move,
        CursorIcon::NotAllowed => winit::window::CursorIcon::NotAllowed,
        CursorIcon::Crosshair => winit::window::CursorIcon::Crosshair,
        CursorIcon::Wait => winit::window::CursorIcon::Wait,
        CursorIcon::Hidden => winit::window::CursorIcon::Default,
    }
}

/// Typed event value supplied to widget event handling.
///
/// Each variant retains its existing payload. The router owns delivery and propagation;
/// constructing a value does not synthesize native input or change focus, capture,
/// text or window geometry.
#[derive(Debug, Clone)]
pub enum Event {
    /// Pointer observation with its existing identity and coordinate spaces.
    Pointer(
        /// Supplied pointer observation.
        PointerEvent,
    ),

    /// Motion payload delivered through the existing relative-pointer owner.
    RelativePointerMotion(
        /// Supplied relative-motion record.
        crate::core::relative_pointer::RelativePointerMotionEvent,
    ),

    /// Keyboard notification carrying the existing key record.
    Key(
        /// Supplied keyboard observation.
        KeyEvent,
    ),

    /// Focus notification preserving its window or widget distinction.
    Focus(
        /// Supplied focus notification.
        FocusEvent,
    ),

    /// Window notification carrying its reported geometry or close request.
    Window(
        /// Supplied window notification.
        WindowEvent,
    ),

    /// Direct text-input payload, separate from a synthetic key notification.
    Text(
        /// Supplied direct text-input record.
        TextInputEvent,
    ),

    /// Input-method composition observation, separate from direct text input.
    Ime(
        /// Supplied composition observation.
        ImeEvent,
    ),
}

/// Direct text-input payload routed independently of key binding lookup.
///
/// The existing router decides whether the focused widget may receive the input.
/// This record carries supplied text and modifiers; it does not translate a key.
#[derive(Debug, Clone)]
pub struct TextInputEvent {
    /// Text supplied by the existing text-input owner.
    pub text: String,

    /// Keyboard modifier snapshot associated with the text input.
    pub modifiers: Modifiers,
}

/// Input-method composition observations carried by the existing event path.
///
/// Pre-edit, commit and cancellation stay distinct. The receiving editor owns how
/// these observations affect its composition, document text and editing history.
#[derive(Debug, Clone)]
pub enum ImeEvent {
    /// Pre-edit composition start or update.
    PreEdit {
        /// Current composition text; it may be empty when composition starts.
        text: String,

        /// Optional supplied byte offset within the composition text.
        /// `None` means that no cursor offset accompanies this observation.
        cursor: Option<usize>,
    },

    /// Final composition text supplied for insertion.
    Commit {
        /// Committed composition text supplied to the editor.
        text: String,
    },

    /// Composition cancellation observation requesting pre-edit disposal.
    Cancel,
}

// ============================================================================
// SPEC-HAL-009: Event Phases
// ============================================================================

/// Propagation position supplied when an event is dispatched.
///
/// The router owns traversal through Capture, Target and Bubble. A phase value alone
/// does not dispatch an event or change the current target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventPhase {
    /// Capture propagation from the root toward the target.
    Capture,

    /// Delivery at the target widget.
    Target,

    /// Bubble propagation from the target toward the root.
    Bubble,
}

// ============================================================================
// SPEC-HAL-079: Input Pipeline Phases
// ============================================================================

/// Phase tag for the router's existing four-phase input traversal.
///
/// The router owns phase entry, exit and completion of remaining phases on early
/// returns. This value does not perform input preparation, hit testing or dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputPipelinePhase {
    /// Input preparation boundary before target discovery; widget dispatch is excluded.
    PreHitTest,

    /// Target-discovery boundary; widget dispatch is excluded.
    HitTest,

    /// Widget-dispatch boundary for Capture, Target and Bubble propagation.
    Routing,

    /// Final router phase boundary after routing.
    PostProcess,
}

// ============================================================================
// SPEC-HAL-079: Capture Modes
// ============================================================================

/// SPEC-HAL-079: Capture mode for pointer events.
///
/// Determines how capture behaves when the pointer moves.
///
/// INV-PC-MODE-EXPLICIT: Capture mode is set explicitly, never implicitly.
/// INV-PC-MODE-HARD-PRIORITY: Hard capture always takes priority over Soft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CaptureMode {
    /// Widget receives all pointer events regardless of position.
    /// Released only on: pointer-up, explicit cancel, widget destruction.
    /// This is the default and existing behavior.
    Hard,
    /// Widget receives events first IF pointer still intersects bounds.
    /// Auto-released when pointer exits widget bounds (uses current layout rect).
    /// Entry is explicit (on PointerDown or activation), never on hover.
    Soft,
}

impl Default for CaptureMode {
    fn default() -> Self {
        CaptureMode::Hard
    }
}

// ============================================================================
// SPEC-HAL-009: Hit-Testing
// ============================================================================

/// Hit test result
#[derive(Debug, Clone)]
pub struct HitTestResult {
    pub widget_id:       TreeWidgetId,
    pub local_pos:       (f32, f32),
    pub absolute_bounds: (f32, f32, f32, f32), // (x, y, width, height)
}

/// Internal provenance for a routed pointer hit.
///
/// Overlay provenance is kept separate from `PointerEvent`: it is resolved by
/// the engine hit-test authority, not supplied by the platform input source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PointerRouteOrigin {
    Regular,
    Overlay,
}

// ============================================================================
// SPEC-HAL-009: Focus Manager
// ============================================================================

/// Focus manager - tracks which widget has keyboard focus
/// SPEC-HAL-038: Extended with request_focus/clear_focus for lifecycle management
/// SPEC-HAL-038 Stage 2: Extended with focus_chain for Tab navigation
/// SPEC-HAL-038 Stage 3: Extended with focus_scope_stack for hybrid scopes
/// SPEC-HAL-038 Stage 10: Extended with last_focused_before_deactivate for auto-restore
#[derive(Debug)]
pub struct FocusManager {
    pub(crate) focused:                     Option<TreeWidgetId>,
    #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
    browser_focus_epoch:                    u64,
    keyboard_focus_cue:                     Option<WidgetMountToken>,
    dismissed_navigation_cue:               Option<WidgetMountToken>,
    pub(crate) interaction_domain_id:       InteractionDomainId,
    pub(crate) focus_domains:               HashMap<FocusDomainId, FocusDomainRecord>,
    pub(crate) active_focus_domain:         Option<FocusDomainId>,
    pub(crate) restoration_stack:           Vec<FocusRestorationFrame>,
    pub(crate) next_restoration_generation: u64,
    /// SPEC-HAL-038 Stage 2: Ordered list of focusable widgets (DFS order)
    focus_chain:                            Vec<TreeWidgetId>,
    /// SPEC-HAL-038 Stage 3: Stack of active focus scope roots (innermost on top)
    focus_scope_stack:                      Vec<NodeId>,
    /// SPEC-HAL-038 Stage 10: Remember focus before window deactivation for auto-restore
    last_focused_before_deactivate:         Option<TreeWidgetId>,
    /// Last widget explicitly focused by user action or programmatic focus request.
    /// Survives clear_focus (ESC, window deactivation clear, etc.).
    /// Used to restore focus position on TAB entry when no widget is currently focused.
    last_user_focused:                      Option<TreeWidgetId>,
    availability_cleared_focus:             Option<Option<NodeId>>,
}

impl FocusManager {
    pub fn new() -> Self {
        Self::new_for_domain(InteractionDomainId::PRIMARY)
    }

    pub(crate) fn new_for_domain(interaction_domain_id: InteractionDomainId) -> Self {
        Self {
            focused: None,
            #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
            browser_focus_epoch: 0,
            keyboard_focus_cue: None,
            dismissed_navigation_cue: None,
            interaction_domain_id,
            focus_domains: HashMap::new(),
            active_focus_domain: None,
            restoration_stack: Vec::new(),
            next_restoration_generation: 1,
            focus_chain: Vec::new(),
            focus_scope_stack: Vec::new(),
            last_focused_before_deactivate: None,
            last_user_focused: None,
            availability_cleared_focus: None,
        }
    }

    pub fn focused(&self) -> Option<TreeWidgetId> {
        self.focused
    }

    pub(crate) fn focused_mount(&self, tree: &WidgetTree) -> Option<WidgetMountToken> {
        tree.concrete_mount(self.focused?)
    }

    pub(crate) fn keyboard_focus_cue(&self, tree: &WidgetTree) -> bool {
        self.keyboard_focus_cue
            .as_ref()
            .is_some_and(|mount| self.is_focused(mount.owner()) && mount.is_live() && tree.owns_mount_tree(mount))
    }

    pub(crate) fn navigation_cue_dismissed(&self, tree: &WidgetTree) -> bool {
        self.dismissed_navigation_cue
            .as_ref()
            .is_some_and(|mount| self.is_focused(mount.owner()) && mount.is_live() && tree.owns_mount_tree(mount))
    }

    pub(crate) fn dismiss_navigation_cue(&mut self, mount: WidgetMountToken) -> bool {
        if !self.is_focused(mount.owner()) || !mount.is_live() || self.dismissed_navigation_cue.as_ref() == Some(&mount) {
            return false;
        }
        self.dismissed_navigation_cue = Some(mount);
        true
    }

    pub(crate) fn restore_navigation_cue(&mut self, mount: Option<WidgetMountToken>) -> bool {
        let Some(mount) = mount.filter(|mount| self.is_focused(mount.owner()) && mount.is_live()) else {
            return false;
        };
        if self.dismissed_navigation_cue.as_ref() != Some(&mount) {
            return false;
        }
        self.dismissed_navigation_cue = None;
        true
    }

    /// Input routing can change the cue without transferring semantic focus.
    pub(crate) fn note_keyboard_focus_cue(&mut self, mount: Option<WidgetMountToken>) -> bool {
        let Some(mount) = mount.filter(|mount| self.is_focused(mount.owner()) && mount.is_live()) else {
            return false;
        };
        let restored = self.restore_navigation_cue(Some(mount.clone()));
        if self.keyboard_focus_cue.as_ref() == Some(&mount) {
            return restored;
        }
        self.keyboard_focus_cue = Some(mount);
        true
    }

    pub(crate) fn clear_keyboard_focus_cue(&mut self) -> bool {
        self.keyboard_focus_cue.take().is_some()
    }

    pub(crate) fn commit_focus_domain(&mut self, domain: Option<FocusDomainId>, owner: Option<TreeWidgetId>) {
        if self.active_focus_domain != domain || self.focused != owner {
            self.keyboard_focus_cue = None;
            self.dismissed_navigation_cue = None;
            #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
            self.advance_browser_focus_epoch();
        }
        self.active_focus_domain = domain;
        self.focused = owner;
    }

    pub fn set_focus(&mut self, new_focus: Option<TreeWidgetId>) {
        #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
        if self.focused != new_focus {
            self.advance_browser_focus_epoch();
        }
        if new_focus.is_some() {
            self.availability_cleared_focus = None;
        }
        self.focused = new_focus;
        self.keyboard_focus_cue = None;
        self.dismissed_navigation_cue = None;
    }

    /// SPEC-HAL-038: Check if a specific widget is currently focused.
    pub fn is_focused(&self, id: TreeWidgetId) -> bool {
        self.focused == Some(id)
    }

    /// SPEC-HAL-038: Request focus for a widget.
    ///
    /// Returns (old_focus, new_focus) tuple for the caller to handle lifecycle.
    /// - If already focused on this widget, returns (None, None) (no change)
    /// - If changing focus, returns (old_id, new_id) so caller can call on_blur/on_focus
    ///
    /// Note: Caller (EventRouter) is responsible for calling on_blur on old widget
    /// and on_focus on new widget, as well as emitting FocusEvent variants.
    pub fn request_focus(&mut self, id: TreeWidgetId) -> (Option<TreeWidgetId>, Option<TreeWidgetId>) {
        self.availability_cleared_focus = None;
        if self.focused == Some(id) {
            (None, None)
        } else {
            let old = self.focused;
            #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
            self.advance_browser_focus_epoch();
            self.focused = Some(id);
            self.keyboard_focus_cue = None;
            self.dismissed_navigation_cue = None;
            self.last_user_focused = Some(id);
            (old, Some(id))
        }
    }

    /// SPEC-HAL-038: Clear focus from the currently focused widget.
    ///
    /// Returns the previously focused widget ID (if any) so caller can handle lifecycle.
    /// Caller (EventRouter) is responsible for calling on_blur on the old widget.
    pub fn clear_focus(&mut self) -> Option<TreeWidgetId> {
        #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
        if self.focused.is_some() {
            self.advance_browser_focus_epoch();
        }
        self.keyboard_focus_cue = None;
        self.dismissed_navigation_cue = None;
        self.focused.take()
    }

    #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
    pub(crate) fn browser_focus_epoch(&self) -> u64 {
        self.browser_focus_epoch
    }

    #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
    fn advance_browser_focus_epoch(&mut self) {
        self.browser_focus_epoch = self.browser_focus_epoch.checked_add(1).expect("HAL-398 focus generation exhausted");
    }

    pub(crate) fn retain_availability_focus_clear(&mut self) {
        self.availability_cleared_focus = Some(self.active_scope());
    }

    pub(crate) fn availability_keeps_focus_empty(&self) -> bool {
        self.availability_cleared_focus == Some(self.active_scope()) && self.focused.is_none()
    }

    // ========================================================================
    // SPEC-HAL-038 Stage 10: Focus Memory for Auto-Restore
    // ========================================================================

    /// SPEC-HAL-038 Stage 10: Remember the focused widget before window deactivation.
    ///
    /// Called when window loses focus to store the currently focused widget
    /// for potential restoration when window regains focus.
    pub fn remember_focus(&mut self, id: TreeWidgetId) {
        self.last_focused_before_deactivate = Some(id);
    }

    /// SPEC-HAL-038 Stage 10: Take the last focused widget for restoration.
    ///
    /// Returns and clears the stored focus memory. Called during window activation
    /// to attempt focus restoration. Returns None if no focus was remembered.
    pub fn take_last_focus(&mut self) -> Option<TreeWidgetId> {
        self.last_focused_before_deactivate.take()
    }

    /// SPEC-HAL-038 Stage 10: Check if there's a remembered focus to restore.
    pub fn has_remembered_focus(&self) -> bool {
        self.last_focused_before_deactivate.is_some()
    }

    // ========================================================================
    // Last User Focus Memory
    // ========================================================================

    pub fn last_user_focused(&self) -> Option<TreeWidgetId> {
        self.last_user_focused
    }

    /// Check whether a specific widget is currently visible within the viewport.
    ///
    /// Uses the same screen-space rect computation as `first_visible_focusable`.
    /// Returns false if the widget is not in the tree, not focusable, or not
    /// intersecting the viewport.
    pub fn is_widget_visible_in_viewport(
        &self,
        tree: &crate::core::widget_tree::WidgetTree,
        widget_id: TreeWidgetId,
        search_root: NodeId,
        viewport: RectF,
    ) -> bool {
        let mut visible: Vec<(TreeWidgetId, RectF, NodeId)> = Vec::new();
        Self::collect_visible_focusables_screen_space(tree, search_root, viewport, &mut visible);
        visible.iter().any(|(id, _, _)| *id == widget_id)
    }

    // ========================================================================
    // SPEC-HAL-038 Stage 3: Focus Scopes
    // ========================================================================

    /// SPEC-HAL-038 Stage 3: Push a new active focus scope.
    ///
    /// When a scope is active, Tab navigation is constrained to focusable
    /// widgets within that scope's subtree. Scopes can be nested; the
    /// innermost (most recently pushed) scope wins.
    ///
    /// Call this when opening a modal, dropdown, or other overlay that
    /// should trap focus.
    pub fn push_scope(&mut self, root: NodeId) {
        self.focus_scope_stack.push(root);
    }

    /// SPEC-HAL-038 Stage 3: Pop the active focus scope.
    ///
    /// Returns the popped scope root (if any). When a scope is popped,
    /// Tab navigation returns to the parent scope (or global if no
    /// scopes remain).
    ///
    /// Call this when closing a modal or overlay.
    pub fn pop_scope(&mut self) -> Option<NodeId> {
        self.focus_scope_stack.pop()
    }

    /// SPEC-HAL-038 Stage 3: Get the currently active focus scope root.
    ///
    /// Returns None if no scope is active (global Tab navigation).
    /// Returns Some(NodeId) for the innermost active scope root.
    pub fn active_scope(&self) -> Option<NodeId> {
        self.focus_scope_stack.last().copied()
    }

    pub(crate) fn retire_split_pane_focus_paths(&mut self, tree: &crate::core::widget_tree::WidgetTree, split: NodeId, auxiliary: NodeId) {
        let excluded = |owner| {
            tree.find_node_by_widget_id(owner)
                .is_some_and(|node| node == split || tree.is_descendant_or_same(node, auxiliary))
        };
        self.focus_scope_stack.retain(|node| !tree.is_descendant_or_same(*node, auxiliary));
        self.focus_chain.retain(|owner| !excluded(*owner));
        if self.last_focused_before_deactivate.is_some_and(excluded) {
            self.last_focused_before_deactivate = None;
        }
        if self.last_user_focused.is_some_and(excluded) {
            self.last_user_focused = None;
        }
    }

    /// SPEC-HAL-038 Stage 4: Get the number of active focus scopes.
    ///
    /// Returns 0 when no scopes are active (global Tab navigation).
    pub fn scope_depth(&self) -> usize {
        self.focus_scope_stack.len()
    }

    /// SPEC-HAL-038 Stage 3: Check if the currently focused widget is inside a scope.
    ///
    /// Used to determine if focus should be cleared when a scope is popped.
    pub fn is_focused_in_scope(&self, tree: &crate::core::widget_tree::WidgetTree, scope_root: NodeId) -> bool {
        if let Some(focused_id) = self.focused {
            // Find the NodeId for the focused widget
            if let Some(focused_node_id) = tree.find_node_by_widget_id(focused_id) {
                // Check if focused_node_id is a descendant of scope_root
                return tree.is_descendant(focused_node_id, scope_root);
            }
        }
        false
    }

    // ========================================================================
    // SPEC-HAL-038 Stage 2: Tab Navigation
    // ========================================================================

    /// SPEC-HAL-038 Stage 2: Rebuild the focus chain from the widget tree.
    ///
    /// Performs a DFS traversal of the tree, collecting all focusable widgets
    /// in traversal order. If the currently focused widget is no longer in
    /// the tree, focus is cleared.
    ///
    /// SPEC-HAL-038 Stage 3: If an active focus scope exists, uses that as
    /// the root instead of the provided root. This constrains Tab navigation
    /// to the scope's subtree.
    ///
    /// Call this before Tab navigation or after tree structure changes.
    pub fn rebuild_focus_chain(&mut self, tree: &crate::core::widget_tree::WidgetTree, root: NodeId) {
        // SPEC-HAL-038 Stage 3: Use active scope as root if present
        let effective_root = self.active_scope().unwrap_or(root);

        self.focus_chain.clear();
        if tree.participates_in_frame(effective_root) {
            Self::collect_focusables_dfs(tree, effective_root, None, &mut self.focus_chain);
        }

        // If current focused widget is no longer in chain, clear focus
        if let Some(focused_id) = self.focused {
            if !self.focus_chain.contains(&focused_id) {
                self.clear_focus();
            }
        }
    }

    pub(crate) fn next_after_availability_change(
        &self,
        tree: &crate::core::widget_tree::WidgetTree,
        root: NodeId,
        previous: TreeWidgetId,
    ) -> Option<TreeWidgetId> {
        let mut chain = Vec::new();
        Self::collect_focusables_dfs(tree, self.active_scope().unwrap_or(root), Some(previous), &mut chain);
        let index = chain.iter().position(|owner| *owner == previous)?;
        chain.get(index + 1).copied()
    }

    /// DFS helper to collect focusable widgets
    fn collect_focusables_dfs(tree: &crate::core::widget_tree::WidgetTree, node_id: NodeId, previous: Option<TreeWidgetId>, chain: &mut Vec<TreeWidgetId>) {
        if tree.is_collapsed_split_child(node_id) {
            return;
        }
        if let Some(node) = tree.node(node_id) {
            // Check if this widget is focusable
            if node.widget.focusable() || previous == Some(node.id) {
                chain.push(node.id);
            }

            // Recurse into children
            let children = tree.children(node_id);
            for child_id in children {
                Self::collect_focusables_dfs(tree, child_id, previous, chain);
            }
        }
    }

    /// SPEC-HAL-038 Stage 2: Get the next focusable widget for Tab navigation.
    ///
    /// Returns the next widget ID in the focus chain, or None if:
    /// - The focus chain is empty
    ///
    /// Behavior:
    /// - If no widget is focused: returns the first focusable widget
    /// - If focused widget is in chain: returns the next widget (with wrap-around)
    /// - If only one focusable widget: returns that widget (no-op but valid)
    pub fn tab_next(&self) -> Option<TreeWidgetId> {
        if self.focus_chain.is_empty() {
            return None;
        }

        match self.focused {
            None => {
                // No focus: return first focusable
                self.focus_chain.first().copied()
            }
            Some(current_id) => {
                // Find current index and compute next with wrap
                if let Some(idx) = self.focus_chain.iter().position(|&id| id == current_id) {
                    let next_idx = (idx + 1) % self.focus_chain.len();
                    Some(self.focus_chain[next_idx])
                } else {
                    // Current not in chain (shouldn't happen after rebuild), return first
                    self.focus_chain.first().copied()
                }
            }
        }
    }

    /// SPEC-HAL-038 Stage 2: Get the previous focusable widget for Shift+Tab navigation.
    ///
    /// Returns the previous widget ID in the focus chain, or None if:
    /// - The focus chain is empty
    ///
    /// Behavior:
    /// - If no widget is focused: returns the last focusable widget
    /// - If focused widget is in chain: returns the previous widget (with wrap-around)
    /// - If only one focusable widget: returns that widget (no-op but valid)
    pub fn tab_prev(&self) -> Option<TreeWidgetId> {
        if self.focus_chain.is_empty() {
            return None;
        }

        match self.focused {
            None => {
                // No focus: return last focusable
                self.focus_chain.last().copied()
            }
            Some(current_id) => {
                // Find current index and compute prev with wrap
                if let Some(idx) = self.focus_chain.iter().position(|&id| id == current_id) {
                    let prev_idx = if idx == 0 { self.focus_chain.len() - 1 } else { idx - 1 };
                    Some(self.focus_chain[prev_idx])
                } else {
                    // Current not in chain, return last
                    self.focus_chain.last().copied()
                }
            }
        }
    }

    /// Get the index of a widget in the current focus chain.
    pub fn focus_chain_index(&self, widget_id: TreeWidgetId) -> Option<usize> {
        self.focus_chain.iter().position(|&id| id == widget_id)
    }

    /// Get the widget at a given focus chain index (after rebuild).
    pub fn focus_chain_at(&self, index: usize) -> Option<TreeWidgetId> {
        self.focus_chain.get(index).copied()
    }

    /// SPEC-HAL-038 Stage 2: Get the current focus chain (for testing/debugging).
    pub fn focus_chain(&self) -> &[TreeWidgetId] {
        &self.focus_chain
    }

    // ========================================================================
    // INV-FOCUS-VIEWPORT-ENTRY: Viewport-Aware TAB Focus Entry
    // ========================================================================
    //
    // When focus is entered via TAB (no widget currently focused), the target
    // MUST be the first *visible* focusable widget in the active viewport.
    // Tree order MUST NOT be used for initial TAB focus.
    //
    // INV-FOCUS-COORDSPACE: Visibility checks MUST use screen-space rectangles.
    // - Viewport = window bounds (root's absolute_paint_rect)
    // - Candidate screen_rect = absolute_paint_rect - cumulative_scroll_offset
    //
    // Visual order = sort by y (top-to-bottom), then x (left-to-right).
    // ========================================================================

    /// INV-FOCUS-VIEWPORT-ENTRY: Get the first visible focusable widget for TAB entry.
    ///
    /// Collects focusable widgets whose **screen-space rect** intersects the viewport.
    /// Screen-space rect = absolute_paint_rect translated by cumulative scroll offset.
    ///
    /// Sorts them by visual order (y then x), and returns the first (or last for reverse).
    ///
    /// Returns None if no visible focusable widgets exist.
    pub fn first_visible_focusable(
        &self,
        tree: &crate::core::widget_tree::WidgetTree,
        search_root: NodeId,
        viewport: RectF,
        reverse: bool,
    ) -> Option<TreeWidgetId> {
        let mut visible_focusables: Vec<(TreeWidgetId, RectF, NodeId)> = Vec::new();

        // Collect focusable widgets that intersect the viewport (in screen space)
        Self::collect_visible_focusables_screen_space(tree, search_root, viewport, &mut visible_focusables);

        if visible_focusables.is_empty() {
            return None;
        }

        // Sort by visual order: primary y (top-to-bottom), secondary x (left-to-right)
        // Use screen_rect for sorting (already in screen space)
        visible_focusables.sort_by(|a, b| {
            let y_cmp = a.1.y.partial_cmp(&b.1.y).unwrap_or(std::cmp::Ordering::Equal);
            if y_cmp == std::cmp::Ordering::Equal {
                a.1.x.partial_cmp(&b.1.x).unwrap_or(std::cmp::Ordering::Equal)
            } else {
                y_cmp
            }
        });

        if reverse {
            visible_focusables.last().map(|(id, _, _)| *id)
        } else {
            visible_focusables.first().map(|(id, _, _)| *id)
        }
    }

    /// DFS helper to collect focusable widgets that intersect the viewport in SCREEN SPACE.
    ///
    /// INV-FOCUS-COORDSPACE: Computes screen_rect = absolute_paint_rect - scroll_offset
    /// so that visibility check compares rects in the same coordinate space.
    pub(crate) fn collect_visible_focusables_screen_space(
        tree: &crate::core::widget_tree::WidgetTree,
        node_id: NodeId,
        viewport: RectF,
        result: &mut Vec<(TreeWidgetId, RectF, NodeId)>,
    ) {
        if tree.is_collapsed_split_child(node_id) {
            return;
        }
        if let Some(node) = tree.node(node_id) {
            // Get content-space rect (SPEC-HAL-141: use getter for private geometry field)
            let content_rect = tree.get_absolute_paint_rect(node_id).unwrap_or(RectF::zero());

            // Compute screen-space rect by subtracting cumulative scroll offset
            // Screen position = content position - scroll offset
            let (scroll_x, scroll_y) = tree.cumulative_scroll_offset(node_id);
            let screen_rect = RectF::new(content_rect.x - scroll_x, content_rect.y - scroll_y, content_rect.width, content_rect.height);

            // Check if this widget is focusable AND visible in viewport (screen space)
            if node.widget.focusable() && rects_intersect(screen_rect, viewport) {
                result.push((node.id, screen_rect, node_id));
            }

            // Recurse into children
            let children = tree.children(node_id);
            for child_id in children {
                Self::collect_visible_focusables_screen_space(tree, child_id, viewport, result);
            }
        }
    }
}

/// Check if two rectangles intersect.
fn rects_intersect(a: RectF, b: RectF) -> bool {
    a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y
}

impl Default for FocusManager {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// SPEC-HAL-009: Pointer Capture
// ============================================================================

/// Pointer capture - for drag operations
pub struct PointerCapture {
    pub captured_widget: Option<TreeWidgetId>,
    pub button:          Option<PointerButton>,
}

impl PointerCapture {
    pub fn new() -> Self {
        Self {
            captured_widget: None,
            button:          None,
        }
    }

    pub fn capture(&mut self, widget_id: TreeWidgetId, button: PointerButton) {
        self.captured_widget = Some(widget_id);
        self.button = Some(button);
    }

    pub fn release(&mut self) {
        self.captured_widget = None;
        self.button = None;
    }

    pub fn is_captured_by(&self, widget_id: TreeWidgetId) -> bool {
        self.captured_widget == Some(widget_id)
    }

    pub fn is_captured(&self) -> bool {
        self.captured_widget.is_some()
    }
}

impl Default for PointerCapture {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// SPEC-HAL-128: Pointer Capture Manager
// ============================================================================

/// Raw pointer-stream identity supplied by the existing input owner.
/// The mouse constant and `Default` use value `0`. Constructing this value does not
/// allocate a contact, validate its lifetime or independently grant capture ownership.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PointerId(
    /// Raw owner-supplied stream value; construction does not allocate or validate a contact.
    pub u64,
);

impl PointerId {
    /// Conventional primary mouse stream identity with raw value `0`.
    pub const MOUSE: PointerId = PointerId(0);
}

/// SPEC-HAL-128: Error returned when capture request fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureError {
    /// Another widget already holds capture for this pointer (INV-PC2).
    AlreadyCaptured { by: TreeWidgetId },
}

/// SPEC-HAL-128: Pointer Capture Manager
///
/// Provides global, per-pointer capture tracking with the following invariants:
///
/// INV-PC1 — Explicit Capture Only
///   Pointer capture occurs ONLY via explicit request.
///   PointerDown alone MUST NOT capture.
///
/// INV-PC2 — Per-Pointer Exclusivity
///   At most one widget may capture a PointerId.
///
/// INV-PC3 — Capture Lifetime
///   Capture ends ONLY on:
///     - pointer up
///     - explicit cancel
///     - widget destruction
///     - SPEC-HAL-079: soft capture auto-releases when pointer exits bounds
///
/// INV-PC6 — Guaranteed Pointer-Up Delivery
///   If a widget captures a pointer, it MUST receive pointer-up,
///   even if pointer leaves window bounds.
///
/// SPEC-HAL-079: CaptureMode support (Soft vs Hard).
/// INV-PC-MODE-EXPLICIT: Capture mode is set explicitly, never implicitly.
/// INV-PC-MODE-HARD-PRIORITY: Hard capture always takes priority over Soft.
///
pub struct PointerCaptureManager {
    /// Per-pointer capture state: PointerId -> (capturing widget, mode)
    captures: std::collections::HashMap<PointerId, CaptureEntry>,
}

/// SPEC-HAL-079: Internal capture entry storing widget and mode.
#[derive(Debug)]
struct CaptureEntry {
    widget_id:   TreeWidgetId,
    mode:        CaptureMode,
    touch_press: Option<(TouchPressIdentity, WidgetMountToken)>,
}

impl PointerCaptureManager {
    pub fn new() -> Self {
        Self {
            captures: std::collections::HashMap::new(),
        }
    }

    /// Request capture for a pointer by a widget.
    ///
    /// INV-PC1: Capture is explicit only - this is the sole entry point.
    /// INV-PC2: Returns error if another widget already has capture.
    /// SPEC-HAL-079: Mode defaults to Hard for backward compatibility.
    ///
    /// Returns `Ok(())` on success, `Err(CaptureError::AlreadyCaptured)` if
    /// another widget holds capture for this pointer.
    pub fn request_capture(&mut self, pointer_id: PointerId, widget_id: TreeWidgetId) -> Result<(), CaptureError> {
        self.request_capture_with_mode(pointer_id, widget_id, CaptureMode::Hard)
    }

    /// SPEC-HAL-079: Request capture with explicit mode.
    ///
    /// INV-PC1: Capture is explicit only - this is the sole entry point.
    /// INV-PC2: Returns error if another widget already has capture.
    /// INV-PC-MODE-EXPLICIT: Mode is explicitly specified.
    ///
    /// Returns `Ok(())` on success, `Err(CaptureError::AlreadyCaptured)` if
    /// another widget holds capture for this pointer.
    pub fn request_capture_with_mode(&mut self, pointer_id: PointerId, widget_id: TreeWidgetId, mode: CaptureMode) -> Result<(), CaptureError> {
        // INV-PC2: Check if already captured by another widget
        if let Some(existing) = self.captures.get(&pointer_id) {
            if existing.widget_id != widget_id {
                return Err(CaptureError::AlreadyCaptured { by: existing.widget_id });
            }
            // Already captured by same widget - no-op success
            return Ok(());
        }

        // INV-PC1: Explicit capture granted
        self.captures.insert(
            pointer_id,
            CaptureEntry {
                widget_id,
                mode,
                touch_press: None,
            },
        );
        tracing::debug!("SPEC-HAL-128: Widget {:?} captured pointer {:?} (mode={:?})", widget_id.0, pointer_id.0, mode);
        Ok(())
    }

    pub(crate) fn qualify_touch_capture(&mut self, press: TouchPressIdentity, mount: WidgetMountToken) {
        if let Some(entry) = self.captures.get_mut(&press.pointer)
            && entry.widget_id == mount.owner()
        {
            entry.touch_press = Some((press, mount));
        }
    }

    pub(crate) fn owns_touch_press(&self, press: TouchPressIdentity, mount: &WidgetMountToken) -> bool {
        self.captures.get(&press.pointer).is_some_and(|entry| {
            entry.widget_id == mount.owner()
                && entry.mode == CaptureMode::Hard
                && entry
                    .touch_press
                    .as_ref()
                    .is_some_and(|(identity, former_mount)| *identity == press && former_mount == mount && former_mount.is_live())
        })
    }

    /// HAL-396 §5: publish a previously validated touch-scroll capture.
    pub(crate) fn capture_touch_scroll(&mut self, press: TouchPressIdentity, former_mount: Option<&WidgetMountToken>, winner: WidgetMountToken) {
        assert!(
            self.current_capture(press.pointer)
                .is_none_or(|owner| { owner == winner.owner() || former_mount.is_some_and(|mount| self.owns_touch_press(press, mount)) })
        );
        self.captures.insert(
            press.pointer,
            CaptureEntry {
                widget_id:   winner.owner(),
                mode:        CaptureMode::Hard,
                touch_press: Some((press, winner)),
            },
        );
    }

    /// Release capture for a pointer by the owning widget.
    ///
    /// INV-PC3: Explicit release is one way capture ends.
    ///
    /// Only succeeds if the widget currently holds the capture.
    /// If another widget holds capture, or no capture exists, this is a no-op.
    pub fn release_capture(&mut self, pointer_id: PointerId, widget_id: TreeWidgetId) {
        if let Some(existing) = self.captures.get(&pointer_id) {
            if existing.widget_id == widget_id {
                self.captures.remove(&pointer_id);
                tracing::debug!("SPEC-HAL-128: Widget {:?} released pointer {:?}", widget_id.0, pointer_id.0);
            }
        }
    }

    /// Cancel capture for a pointer unconditionally.
    ///
    /// INV-PC3: Explicit cancel is one way capture ends.
    ///
    /// Used for:
    /// - Pointer up events (automatic release)
    /// - ESC cancellation
    /// - Widget destruction
    pub fn cancel_capture(&mut self, pointer_id: PointerId) {
        if let Some(entry) = self.captures.remove(&pointer_id) {
            tracing::debug!("SPEC-HAL-128: Cancelled capture for pointer {:?} (was {:?})", pointer_id.0, entry.widget_id.0);
        }
    }

    /// Query which widget currently captures a pointer.
    ///
    /// Returns `None` if the pointer is not captured.
    pub fn current_capture(&self, pointer_id: PointerId) -> Option<TreeWidgetId> {
        self.captures.get(&pointer_id).map(|e| e.widget_id)
    }

    /// SPEC-HAL-079: Query capture with mode info.
    ///
    /// Returns `None` if the pointer is not captured.
    pub fn current_capture_with_mode(&self, pointer_id: PointerId) -> Option<(TreeWidgetId, CaptureMode)> {
        self.captures.get(&pointer_id).map(|e| (e.widget_id, e.mode))
    }

    /// Check if a pointer is currently captured.
    pub fn is_captured(&self, pointer_id: PointerId) -> bool {
        self.captures.contains_key(&pointer_id)
    }

    /// Check if a specific widget holds capture for a pointer.
    pub fn is_captured_by(&self, pointer_id: PointerId, widget_id: TreeWidgetId) -> bool {
        self.captures.get(&pointer_id).map(|e| e.widget_id == widget_id).unwrap_or(false)
    }

    /// SPEC-HAL-145 / SPEC-HAL-078A: Whether any pointer is currently captured
    /// in this domain.
    ///
    /// Used by the frame pipeline to suppress layout-transition binding while
    /// the user is direct-manipulating (drag, drag-scroll, drag-select, etc.).
    /// During direct manipulation, layout transitions would introduce a
    /// 300ms-eased lag between input and visual response — the wrong contract.
    /// Layout transitions exist for non-user-driven layout changes only.
    ///
    /// Allocation-free (unlike `active_pointers()` which returns a `Vec`).
    pub fn is_any_captured(&self) -> bool {
        !self.captures.is_empty()
    }

    /// Release all captures held by a specific widget.
    ///
    /// INV-PC3: Widget destruction releases captures.
    ///
    /// Called when a widget is removed from the tree.
    pub fn release_all_for_widget(&mut self, widget_id: TreeWidgetId) {
        self.captures.retain(|pointer_id, entry| {
            if entry.widget_id == widget_id {
                tracing::debug!("SPEC-HAL-128: Widget {:?} destruction released pointer {:?}", widget_id.0, pointer_id.0);
                false
            } else {
                true
            }
        });
    }

    /// SPEC-HAL-128 Stage 6: Get all currently active (captured) pointer IDs.
    ///
    /// Used by `cancel_all_pointer_sessions` and other multi-pointer operations
    /// to iterate over all active pointers without hardcoding PointerId::MOUSE.
    pub fn active_pointers(&self) -> Vec<PointerId> {
        self.captures.keys().copied().collect()
    }

    /// SPEC-HAL-151: Cancel all captures unconditionally.
    ///
    /// Used for domain teardown on focus loss.
    /// INV-151-FOCUS-TEARDOWN: All captures must be released when window loses focus.
    pub fn cancel_all_captures(&mut self) {
        let count = self.captures.len();
        self.captures.clear();
        if count > 0 {
            tracing::debug!("SPEC-HAL-151: Cancelled all {} captures on focus loss", count);
        }
    }

    /// SPEC-HAL-079: Check and auto-release soft captures that pointer has exited.
    ///
    /// Called during PointerMove processing.
    ///
    /// CRITICAL: Queries CURRENT layout rect from tree, never uses cached bounds.
    /// This ensures correctness after layout rebuilds.
    ///
    /// Returns true if a soft capture was released.
    pub fn check_soft_capture_exit(&mut self, pointer_id: PointerId, pointer_pos: (f32, f32), tree: &crate::core::widget_tree::WidgetTree) -> bool {
        // Check if there's a soft capture for this pointer
        let should_release = if let Some(entry) = self.captures.get(&pointer_id) {
            if entry.mode == CaptureMode::Soft {
                // Query CURRENT layout rect from tree (not cached)
                if let Some(node_id) = tree.find_node_by_widget_id(entry.widget_id) {
                    if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                        // Check if pointer is outside widget bounds
                        let (px, py) = pointer_pos;
                        let inside = px >= abs_rect.x && px < abs_rect.x + abs_rect.width && py >= abs_rect.y && py < abs_rect.y + abs_rect.height;
                        !inside
                    } else {
                        // Widget has no bounds - release
                        true
                    }
                } else {
                    // Widget not in tree anymore - release
                    true
                }
            } else {
                // Hard capture - don't auto-release
                false
            }
        } else {
            // No capture
            false
        };

        if should_release {
            if let Some(entry) = self.captures.remove(&pointer_id) {
                tracing::debug!("SPEC-HAL-079: Soft capture auto-released for widget {:?} (pointer {:?} exited bounds)", entry.widget_id.0, pointer_id.0);
            }
            true
        } else {
            false
        }
    }
}

impl Default for PointerCaptureManager {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// SPEC-HAL-128 Stage 2: Gesture Candidate Registration
// SPEC-HAL-128 Stage 2.1: Session-scoped gesture identity
// ============================================================================

/// Raw identity of one registry-owned gesture session (HAL-128).
///
/// A session spans PointerDown through PointerUp or cancellation. Candidates within
/// the session share this identity; constructing the value does not begin a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureSessionId(
    /// Raw session value supplied by the registry; construction does not allocate a session.
    pub u64,
);

/// Session-scoped candidate key allocated by the gesture registry (HAL-128).
///
/// The registry combines its session identity with a non-reused local counter.
/// Constructing a key directly does not register a candidate or validate its lifetime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureCandidateId {
    /// Registry session to which the candidate belongs.
    pub session: GestureSessionId,

    /// Registry-assigned counter within that session.
    pub local: u32,
}

/// Declared kind of a gesture candidate (HAL-128, INV-GA1).
///
/// Registration checks the static [`PointerType`] legality matrix. A kind describes
/// a request; the value does not recognize input, arbitrate a winner or acquire capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GestureKind {
    /// Drag candidate, such as content dragging or row reordering.
    Drag,

    /// Resize candidate, legal only for Mouse input.
    Resize,

    /// Scroll or pan candidate.
    Scroll,

    /// Widget-specific candidate, legal only for Mouse input.
    Custom,

    /// Selection candidate, legal for Mouse or Pen input.
    Select,

    /// Pinch candidate, legal only for Touch input.
    Pinch,

    /// Swipe candidate, legal only for Touch input.
    Swipe,

    /// Drawing candidate, legal only for Pen input.
    Draw,
}

/// Declared movement-axis constraint carried by a gesture candidate.
///
/// This value expresses a constraint; the input owner decides eligibility and commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GestureAxis {
    /// Horizontal movement constraint.
    Horizontal,

    /// Vertical movement constraint.
    Vertical,

    /// Movement in either direction.
    Any,
}

/// Gesture request record used by the registry and arbiter (HAL-128).
///
/// Registration is non-exclusive and occurs on pointer-down (INV-GA1). Registration
/// alone grants neither capture nor gesture effects (INV-GA2). The constructors only
/// build this record; they do not register or commit it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GestureCandidate {
    /// Session-scoped key assigned to this candidate.
    pub candidate_id: GestureCandidateId,

    /// Widget requesting this gesture.
    pub widget_id: TreeWidgetId,

    /// Declared gesture kind checked against the session's pointer type.
    pub kind: GestureKind,

    /// Static motion representation requested by this candidate.
    pub motion_policy: PointerMotionPolicy,

    /// Optional movement-axis constraint supplied with the request.
    pub axis: Option<GestureAxis>,

    /// Stored compatibility hint initialized to `0` by both constructors.
    /// The current arbiter selects by pointer type and gesture kind; it does not read
    /// this field.
    pub priority_hint: u8,
}

impl GestureCandidate {
    /// Builds a candidate with the supplied key, widget and gesture kind.
    ///
    /// The result uses absolute motion, no axis constraint and priority hint `0`.
    /// The registry owns ID allocation, legality checks and registration.
    pub fn new_with_id(id: GestureCandidateId, widget_id: TreeWidgetId, kind: GestureKind) -> Self {
        Self {
            candidate_id: id,
            widget_id,
            kind,
            motion_policy: PointerMotionPolicy::Absolute,
            axis: None,
            priority_hint: 0,
        }
    }

    /// Builds a candidate with the supplied key, widget, kind and axis constraint.
    ///
    /// The result uses absolute motion, the supplied axis and priority hint `0`.
    /// The registry owns ID allocation, legality checks and registration.
    pub fn with_axis_with_id(id: GestureCandidateId, widget_id: TreeWidgetId, kind: GestureKind, axis: GestureAxis) -> Self {
        Self {
            candidate_id: id,
            widget_id,
            kind,
            motion_policy: PointerMotionPolicy::Absolute,
            axis: Some(axis),
            priority_hint: 0,
        }
    }
}

/// SPEC-HAL-128 Stage 2.1: Internal session state for gesture tracking.
/// SPEC-HAL-128 Stage 3: Extended with committed field for arbitration.
/// SPEC-HAL-128 Stage 7: Extended with pointer_type for semantic binding.
struct GestureSession {
    press:               Option<Rc<PhysicalGesturePress>>,
    geometry_watches:    HashMap<TreeWidgetId, crate::core::widget_tree::AbsoluteDragGeometryWatch>,
    touch_scroll_mounts: Vec<(GestureCandidateId, WidgetMountToken)>,
    touch_tap:           Option<PendingTouchTap>,
    touch_drag:          Option<(GestureCandidateId, WidgetMountToken, GestureAxis)>,
    id:                  GestureSessionId,
    down_facts:          Option<(PointerButton, Point)>,
    /// SPEC-HAL-128 Stage 7: The pointer type for this session (INV-S7-P6 isolation).
    pointer_type:        PointerType,
    next_local:          u32,
    candidates:          Vec<GestureCandidate>,
    /// SPEC-HAL-128 Stage 3: The committed gesture (if any).
    /// INV-GA3: At most one gesture may commit per session.
    committed:           Option<GestureCandidateId>,
    /// SPEC-HAL-128 Stage 3 Fix: Frame-scoped commit queue.
    /// Commit requests are collected during dispatch and resolved once per pointer.
    pending_commits:     Vec<GestureCandidateId>,
}

/// SPEC-HAL-128 Stage 2.1: Registry for gesture candidates with session-scoped IDs.
///
/// Provides per-pointer storage of registered candidates with session management.
/// A session begins on pointer-down and ends on pointer-up or cancel.
///
/// INV-GA1: Registration on pointer-down, no capture occurs.
pub struct GestureRegistry {
    lifetime:         Rc<()>,
    latest_installed: u64,
    sessions:         std::collections::HashMap<PointerId, GestureSession>,
    next_session_id:  u64,
}

impl GestureRegistry {
    fn allocate_session_id(&mut self) -> GestureSessionId {
        let id = GestureSessionId(self.next_session_id);
        self.next_session_id = self.next_session_id.checked_add(1).expect("INV-GESTURE-SESSION-NONREUSE");
        id
    }

    pub(crate) fn reserve_physical_press(
        &mut self,
        domain: InteractionDomainId,
        window: WindowId,
        pointer: PointerId,
        pointer_type: PointerType,
        button: PointerButton,
        position: Point,
        cutoff: crate::core::widget_tree::GeometryCausalCutoff,
    ) -> Rc<PhysicalGesturePress> {
        self.reserve_physical_press_with_native(domain, window, pointer, pointer_type, button, position, cutoff, None)
    }

    pub(crate) fn reserve_physical_press_with_native(
        &mut self,
        domain: InteractionDomainId,
        window: WindowId,
        pointer: PointerId,
        pointer_type: PointerType,
        button: PointerButton,
        position: Point,
        cutoff: crate::core::widget_tree::GeometryCausalCutoff,
        native_down: Option<native_geometry::NativePointerSample>,
    ) -> Rc<PhysicalGesturePress> {
        Rc::new(PhysicalGesturePress {
            registry_lifetime: self.lifetime.clone(),
            cutoff,
            domain,
            window,
            pointer,
            pointer_type,
            button,
            position,
            session: self.allocate_session_id(),
            state: Cell::new(PhysicalPressState::Reserved),
            eligible: Cell::new(true),
            protected: Cell::new(false),
            native_geometry: Cell::new(false),
            native_down,
            physical_release: Cell::new(false),
            next_emission: Cell::new(0),
            delivered: Cell::new(0),
        })
    }

    pub(crate) fn owns_press(&self, press: &PhysicalGesturePress) -> bool {
        Rc::ptr_eq(&self.lifetime, &press.registry_lifetime)
    }

    pub(crate) fn can_install_press(&self, press: &PhysicalGesturePress) -> bool {
        self.owns_press(press) && press.eligible.get() && press.state.get() == PhysicalPressState::Reserved && press.session.0 > self.latest_installed
    }

    pub(crate) fn install_physical_press(&mut self, press: Rc<PhysicalGesturePress>) -> bool {
        if !self.can_install_press(&press) {
            return false;
        }
        assert!(!self.sessions.contains_key(&press.pointer), "INV-ABSOLUTE-PRESS-INSTALL: cancel current session before install");
        self.latest_installed = press.session.0;
        press.state.set(PhysicalPressState::Routed);
        self.sessions.insert(
            press.pointer,
            GestureSession {
                id:                  press.session,
                down_facts:          Some((press.button, press.position)),
                pointer_type:        press.pointer_type,
                next_local:          0,
                candidates:          Vec::new(),
                committed:           None,
                pending_commits:     Vec::new(),
                press:               Some(press),
                geometry_watches:    HashMap::new(),
                touch_scroll_mounts: Vec::new(),
                touch_tap:           None,
                touch_drag:          None,
            },
        );
        true
    }

    pub(crate) fn physical_press(&self, pointer: PointerId) -> Option<Rc<PhysicalGesturePress>> {
        self.sessions.get(&pointer)?.press.clone()
    }

    pub(crate) fn register_touch_tap(&mut self, press: TouchPressIdentity, tap: PendingTouchTap) {
        if let Some(session) = self.sessions.get_mut(&press.pointer)
            && session.id == press.session
            && session.pointer_type == PointerType::Touch
        {
            session.touch_tap = Some(tap);
        }
    }

    pub(crate) fn take_touch_tap(&mut self, press: TouchPressIdentity) -> Option<PendingTouchTap> {
        self.sessions
            .get_mut(&press.pointer)
            .filter(|session| session.id == press.session)?
            .touch_tap
            .take()
    }

    pub(crate) fn register_touch_drag(&mut self, press: TouchPressIdentity, mount: WidgetMountToken, axis: GestureAxis) {
        if self.session_id(press.pointer) == Some(press.session) && self.register_candidate_request(press.pointer, mount.owner(), GestureKind::Drag, Some(axis))
        {
            let session = self.sessions.get_mut(&press.pointer).expect("live touch press");
            let candidate = session.candidates.last().expect("registered touch Drag");
            session.touch_drag = Some((candidate.candidate_id, mount, axis));
        }
    }

    pub(crate) fn touch_drag(&self, press: TouchPressIdentity) -> Option<&(GestureCandidateId, WidgetMountToken, GestureAxis)> {
        self.sessions
            .get(&press.pointer)
            .filter(|session| session.id == press.session)?
            .touch_drag
            .as_ref()
    }

    pub(crate) fn watch_absolute_geometry(&mut self, pointer: PointerId, watch: crate::core::widget_tree::AbsoluteDragGeometryWatch) {
        let session = self.sessions.get_mut(&pointer).expect("INV-ABSOLUTE-GEOMETRY-QUALIFIED-HOST");
        let press = session.press.as_ref().expect("INV-ABSOLUTE-GEOMETRY-QUALIFIED-HOST");
        assert!(press.eligible.get() && press.button == PointerButton::Primary, "INV-ABSOLUTE-GEOMETRY-ADMISSION: primary physical press required");
        press.protected.set(true);
        session.geometry_watches.insert(watch.owner, watch);
    }

    pub(crate) fn geometry_watches(&self) -> Vec<(PointerId, Rc<PhysicalGesturePress>, crate::core::widget_tree::AbsoluteDragGeometryWatch)> {
        self.sessions
            .iter()
            .flat_map(|(pointer, session)| {
                session
                    .geometry_watches
                    .values()
                    .filter_map(|watch| session.press.as_ref().map(|press| (*pointer, press.clone(), watch.clone())))
            })
            .collect()
    }

    pub fn new() -> Self {
        Self {
            lifetime:         Rc::new(()),
            latest_installed: 0,
            sessions:         std::collections::HashMap::new(),
            next_session_id:  1,
        }
    }

    /// SPEC-HAL-128 Stage 2.1: Create/replace the active session for this pointer.
    /// SPEC-HAL-128 Stage 7: Now requires pointer_type for semantic binding (INV-S7-P1).
    ///
    /// Must be called on PointerDown before any registrations.
    pub fn begin_session(&mut self, pointer_id: PointerId, pointer_type: PointerType) -> GestureSessionId {
        self.begin_session_with_down_facts(pointer_id, pointer_type, None)
    }

    pub fn begin_session_with_down_facts(
        &mut self,
        pointer_id: PointerId,
        pointer_type: PointerType,
        down_facts: Option<(PointerButton, Point)>,
    ) -> GestureSessionId {
        // If a session already exists (e.g., lost PointerUp or rapid clicks), clear it first.
        // This is more robust than asserting - real-world scenarios can have orphaned sessions.
        if self.sessions.contains_key(&pointer_id) {
            self.clear_candidates(pointer_id);
        }

        let sid = self.allocate_session_id();
        self.latest_installed = sid.0;

        self.sessions.insert(
            pointer_id,
            GestureSession {
                press: None,
                geometry_watches: HashMap::new(),
                touch_scroll_mounts: Vec::new(),
                touch_tap: None,
                touch_drag: None,
                id: sid,
                down_facts,
                pointer_type, // SPEC-HAL-128 Stage 7: Store pointer type for legality checks
                next_local: 0,
                candidates: Vec::new(),
                committed: None,             // SPEC-HAL-128 Stage 3: No committed gesture initially
                pending_commits: Vec::new(), // SPEC-HAL-128 Stage 3 Fix: Empty commit queue
            },
        );

        tracing::debug!("SPEC-HAL-128 Stage 7: Began gesture session {:?} for pointer {:?} (type {:?})", sid.0, pointer_id.0, pointer_type);

        sid
    }

    pub fn session_down_facts(&self, pointer_id: PointerId) -> Option<(PointerButton, Point)> {
        self.sessions.get(&pointer_id)?.down_facts
    }

    /// Clear all candidates for a pointer (ends the session).
    ///
    /// Called on pointer-up or cancel.
    pub fn clear_candidates(&mut self, pointer_id: PointerId) {
        if let Some(press) = self.sessions.get(&pointer_id).and_then(|session| session.press.as_ref()) {
            press.state.set(PhysicalPressState::Completed);
        }
        if let Some(session) = self.sessions.remove(&pointer_id) {
            tracing::debug!(
                "SPEC-HAL-128 Stage 2.1: Cleared session {:?} with {} candidates for pointer {:?}",
                session.id.0,
                session.candidates.len(),
                pointer_id.0
            );
        }
    }

    /// Check if any candidates are registered for a pointer.
    pub fn has_candidates(&self, pointer_id: PointerId) -> bool {
        self.sessions.get(&pointer_id).map(|s| !s.candidates.is_empty()).unwrap_or(false)
    }

    /// Get all candidates for a pointer.
    pub fn candidates(&self, pointer_id: PointerId) -> &[GestureCandidate] {
        self.sessions.get(&pointer_id).map(|s| s.candidates.as_slice()).unwrap_or(&[])
    }

    /// SPEC-HAL-128 Stage 2.1: Get the session ID for a pointer.
    pub fn session_id(&self, pointer_id: PointerId) -> Option<GestureSessionId> {
        self.sessions.get(&pointer_id).map(|s| s.id)
    }

    /// SPEC-HAL-128 Stage 2.1: Register a candidate request, generating the ID.
    /// SPEC-HAL-128 Stage 7 INV-PT3: Reject on Registration.
    ///
    /// INV-GA1: Registration is non-exclusive; multiple widgets may register.
    /// INV-GA2: No capture or side-effects occur from registration.
    /// INV-PT2: Legality is static (PointerType, GestureKind).
    /// INV-PT3: Illegal gestures rejected at registration. No panics. No side effects.
    /// INV-PT4: Arbiter sees only legal candidates.
    ///
    /// Panics if called without an active session (enforces INV-GA1 structurally).
    /// Returns false and does NOT register if gesture is illegal for the pointer type.
    pub fn register_candidate_request(&mut self, pointer_id: PointerId, widget_id: TreeWidgetId, kind: GestureKind, axis: Option<GestureAxis>) -> bool {
        self.register_candidate_request_with_motion_policy(pointer_id, widget_id, kind, axis, PointerMotionPolicy::Absolute)
    }

    /// Register a candidate with its static motion policy.
    pub fn register_candidate_request_with_motion_policy(
        &mut self,
        pointer_id: PointerId,
        widget_id: TreeWidgetId,
        kind: GestureKind,
        axis: Option<GestureAxis>,
        motion_policy: PointerMotionPolicy,
    ) -> bool {
        let session = self
            .sessions
            .get_mut(&pointer_id)
            .expect("GestureRegistry: register_candidate_request without active session");

        // SPEC-HAL-128 Stage 7 INV-PT3: Reject on Registration
        // Illegal gestures rejected silently. No panics. Session remains valid.
        if !session.pointer_type.is_gesture_legal(kind) {
            tracing::warn!(
                "SPEC-HAL-128 Stage 7 INV-PT3: REJECTED illegal gesture {:?} for pointer type {:?} (widget {:?})",
                kind,
                session.pointer_type,
                widget_id.0
            );
            return false;
        }

        let id = GestureCandidateId {
            session: session.id,
            local:   session.next_local,
        };
        session.next_local += 1;

        let mut candidate = match axis {
            Some(a) => GestureCandidate::with_axis_with_id(id, widget_id, kind, a),
            None => GestureCandidate::new_with_id(id, widget_id, kind),
        };
        candidate.motion_policy = motion_policy;

        tracing::debug!(
            "SPEC-HAL-128 Stage 7: Registered gesture candidate session={:?} local={} for pointer {:?} (type {:?}, widget {:?}, kind {:?})",
            id.session.0,
            id.local,
            pointer_id.0,
            session.pointer_type,
            widget_id.0,
            kind
        );

        session.candidates.push(candidate);
        true
    }

    pub(crate) fn register_touch_scroll_candidate(&mut self, pointer: PointerId, mount: WidgetMountToken) {
        if self.register_candidate_request(pointer, mount.owner(), GestureKind::Scroll, None) {
            let session = self.sessions.get_mut(&pointer).expect("live touch session");
            let candidate = session.candidates.last().expect("registered Scroll candidate");
            session.touch_scroll_mounts.push((candidate.candidate_id, mount));
        }
    }

    pub(crate) fn touch_scroll_mounts(&self, pointer: PointerId) -> &[(GestureCandidateId, WidgetMountToken)] {
        self.sessions.get(&pointer).map_or(&[], |s| s.touch_scroll_mounts.as_slice())
    }

    pub(crate) fn candidate_mount_is_live(&self, pointer: PointerId, candidate: GestureCandidateId) -> bool {
        self.touch_scroll_mounts(pointer)
            .iter()
            .find(|(id, _)| *id == candidate)
            .is_none_or(|(_, mount)| mount.is_live())
    }

    /// Retire only the invalidated tentative native-region contender.
    pub(crate) fn retire_native_candidate(&mut self, pointer: PointerId, candidate: GestureCandidateId) {
        if let Some(session) = self.sessions.get_mut(&pointer) {
            if session.committed == Some(candidate) {
                return;
            }
            session.candidates.retain(|entry| entry.candidate_id != candidate);
            session.pending_commits.retain(|id| *id != candidate);
        }
    }

    /// SPEC-HAL-128 Stage 7: Get the pointer type for an active session.
    ///
    /// Returns None if no session exists for this pointer.
    pub fn session_pointer_type(&self, pointer_id: PointerId) -> Option<PointerType> {
        self.sessions.get(&pointer_id).map(|s| s.pointer_type)
    }

    // ========================================================================
    // SPEC-HAL-128 Stage 3 Fix: Frame-scoped commit queue methods
    // ========================================================================

    /// SPEC-HAL-128 Stage 3 Fix: Queue a commit request for later resolution.
    ///
    /// Commit requests are collected during event dispatch and resolved once
    /// per pointer after all widgets have processed the event.
    pub fn push_commit_request(&mut self, pointer_id: PointerId, candidate_id: GestureCandidateId) {
        let session = self.sessions.get_mut(&pointer_id);
        debug_assert!(session.is_some(), "push_commit_request: no active session for pointer");
        if let Some(session) = session {
            session.pending_commits.push(candidate_id);
        }
    }

    /// SPEC-HAL-128 Stage 3 Fix: Take and clear all pending commit requests.
    ///
    /// Called once per pointer after event dispatch to resolve commits.
    pub fn take_commit_requests(&mut self, pointer_id: PointerId) -> Vec<GestureCandidateId> {
        self.sessions
            .get_mut(&pointer_id)
            .map(|s| std::mem::take(&mut s.pending_commits))
            .unwrap_or_default()
    }

    /// SPEC-HAL-128 Stage 3 Fix: Retain only the winning candidate.
    ///
    /// INV-GA7: Losers are structurally removed from the registry.
    /// After this call, candidates(pointer_id) returns exactly one candidate.
    pub fn retain_only_winner(&mut self, pointer_id: PointerId, winner: GestureCandidateId) {
        if let Some(session) = self.sessions.get_mut(&pointer_id) {
            debug_assert!(session.candidates.iter().any(|c| c.candidate_id == winner), "retain_only_winner: winner not found in candidates");
            session.candidates.retain(|c| c.candidate_id == winner);
            session.touch_scroll_mounts.retain(|(id, _)| *id == winner);
            session.touch_tap = None;
            if session.touch_drag.as_ref().is_some_and(|(id, _, _)| *id != winner) {
                session.touch_drag = None;
            }
            let owner = session.candidates[0].widget_id;
            session.geometry_watches.retain(|id, _| *id == owner);
        }
    }
}

impl Default for GestureRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// SPEC-HAL-128 Stage 4: Cancellation Reasons
// ============================================================================

/// SPEC-HAL-128 Stage 4: Reason for gesture/capture cancellation.
///
/// Used by `cancel_pointer_session` to track why a session was cancelled.
/// INV-PC4, INV-PC5, INV-PC7, INV-GA-CANCEL apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancellationReason {
    /// User pressed Escape key (INV-PC4)
    Escape,
    /// Overlay took over input (INV-PC7 - SPEC-HAL-127)
    OverlayTakeover,
    /// Widget was destroyed while holding capture/gesture
    WidgetDestroyed,
    /// System-initiated cancel (e.g., window lost focus)
    SystemCancel,
}

// ============================================================================
// SPEC-HAL-128 Stage 3: Gesture Arbitration & Commit
// ============================================================================

/// SPEC-HAL-128 Stage 3: Error returned when gesture commit fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureCommitError {
    /// INV-GA3: Another gesture already committed for this pointer.
    AlreadyCommitted { winner: GestureCandidateId },
    /// Candidate not found in registry (stale or invalid ID).
    CandidateNotFound,
    /// No active session for this pointer.
    NoActiveSession,
}

/// SPEC-HAL-128 Stage 3: Result of a successful gesture commit.
#[derive(Debug, Clone)]
pub struct GestureCommitResult {
    /// The winning candidate that committed.
    pub winner:        GestureCandidateId,
    /// Widget that owns the winning gesture.
    pub winner_widget: TreeWidgetId,
    /// Candidates that were cancelled as a result of this commit.
    pub cancelled:     Vec<GestureCandidateId>,
}

/// SPEC-HAL-128 Stage 3: Gesture Arbiter
/// SPEC-HAL-128 Stage 7: Updated with pointer-type-aware arbitration.
///
/// Provides deterministic gesture arbitration with the following invariants:
///
/// INV-GA3 — Single Winner Rule
///   For a given PointerId, at most one gesture may commit.
///
/// INV-GA4 — Deterministic Priority Resolution (Stage 7 update)
///   SPEC-HAL-128 Stage 7 INV-S7-P4: If multiple candidates request commit, order is:
///   1. PointerType (implicit - all candidates in session share same type)
///   2. Primary Gesture (the primary gesture for this PointerType wins)
///   3. Axis Compatibility (not yet implemented)
///   4. Movement Distance / Threshold (not yet implemented)
///   5. Time (only if strictly needed) (not yet implemented)
///
/// INV-GA5 — Explicit Commit Only
///   A gesture commits only if candidate explicitly requests commit.
///   Implicit commit is FORBIDDEN.
///
/// INV-GA6 — Commit Causes Capture
///   On commit, pointer is captured exactly once by the committing widget.
///
/// INV-GA7 — Losers Are Cancelled
///   On commit, all non-winning candidates are cancelled and can never revive.
///
/// INV-S7-P7 — No Semantic Fallbacks
///   If a gesture cannot be legally committed, the session resolves to no commit.
///   Auto-downgrade, guessing intent, and "best effort" commits are FORBIDDEN.
pub struct GestureArbiter;

impl GestureArbiter {
    /// SPEC-HAL-128 Stage 3: Create a new arbiter (stateless).
    pub fn new() -> Self {
        Self
    }

    /// SPEC-HAL-128 Stage 7 INV-S7-P4: Get priority for a gesture kind relative to pointer type.
    ///
    /// Lower number = higher priority.
    /// Primary gesture for the pointer type gets priority 0.
    /// Secondary gestures get priority 1+.
    ///
    /// INV-S7-P3: Only one primary gesture may commit per session.
    fn kind_priority_for_pointer(pointer_type: PointerType, kind: GestureKind) -> u8 {
        // Primary gesture always wins (priority 0)
        if pointer_type.is_primary_gesture(kind) {
            return 0;
        }
        // Secondary gestures: assign stable priority based on kind
        match kind {
            GestureKind::Resize => 1,
            GestureKind::Drag => 2,
            GestureKind::Scroll => 3,
            GestureKind::Select => 4,
            GestureKind::Pinch => 5,
            GestureKind::Swipe => 6,
            GestureKind::Draw => 7,
            GestureKind::Custom => 8,
        }
    }

    /// SPEC-HAL-128 Stage 3: Attempt to commit a gesture.
    ///
    /// INV-GA5: Commit only happens when explicitly requested.
    /// INV-GA3: If another gesture already committed, returns error.
    /// INV-GA4: If multiple requests in same frame, highest priority wins.
    /// INV-GA7: Losing candidates are cancelled.
    ///
    /// On success, returns GestureCommitResult with winner and cancelled candidates.
    /// Caller (EventRouter) is responsible for:
    /// - INV-GA6: Capturing pointer for the winning widget
    /// - Removing cancelled candidates from registry
    pub fn try_commit(
        &self,
        registry: &mut GestureRegistry,
        pointer_id: PointerId,
        candidate_id: GestureCandidateId,
    ) -> Result<GestureCommitResult, GestureCommitError> {
        // INV-GA3: Check if already committed
        if let Some(winner) = registry.committed_gesture(pointer_id) {
            return Err(GestureCommitError::AlreadyCommitted { winner });
        }

        // Check session exists
        let session = registry.sessions.get(&pointer_id).ok_or(GestureCommitError::NoActiveSession)?;

        // Find the requesting candidate
        let requesting_candidate = session
            .candidates
            .iter()
            .find(|c| c.candidate_id == candidate_id)
            .ok_or(GestureCommitError::CandidateNotFound)?;

        let winner_widget = requesting_candidate.widget_id;
        let winner_kind = requesting_candidate.kind;

        // Collect all other candidates to cancel (INV-GA7)
        let cancelled: Vec<GestureCandidateId> = session
            .candidates
            .iter()
            .filter(|c| c.candidate_id != candidate_id)
            .map(|c| c.candidate_id)
            .collect();

        tracing::debug!(
            "SPEC-HAL-128 Stage 3: Gesture commit - winner={:?}/{} (kind={:?}), cancelled={}",
            candidate_id.session.0,
            candidate_id.local,
            winner_kind,
            cancelled.len()
        );

        // Mark as committed in registry
        registry.mark_committed(pointer_id, candidate_id);

        Ok(GestureCommitResult {
            winner: candidate_id,
            winner_widget,
            cancelled,
        })
    }

    /// SPEC-HAL-128 Stage 7 INV-S7-P4: Resolve multiple simultaneous commit requests.
    ///
    /// Given a list of candidates requesting commit and the pointer type, returns
    /// the highest priority one using deterministic arbitration order:
    /// 1. Primary gesture for pointer type wins
    /// 2. Then secondary gestures by stable kind order
    ///
    /// INV-S7-P4: Same input → same committed gesture, ALWAYS.
    ///
    /// Returns None if the list is empty.
    pub fn resolve_priority<'a>(&self, candidates: &'a [&GestureCandidate], pointer_type: PointerType) -> Option<&'a GestureCandidate> {
        candidates.iter().copied().min_by_key(|c| Self::kind_priority_for_pointer(pointer_type, c.kind))
    }
}

impl Default for GestureArbiter {
    fn default() -> Self {
        Self::new()
    }
}

impl GestureRegistry {
    /// SPEC-HAL-128 Stage 3: Check if a gesture has committed for this pointer.
    pub fn committed_gesture(&self, pointer_id: PointerId) -> Option<GestureCandidateId> {
        self.sessions.get(&pointer_id).and_then(|s| s.committed)
    }

    /// Return the committed winner with its immutable declaration metadata.
    pub fn committed_candidate(&self, pointer_id: PointerId) -> Option<&GestureCandidate> {
        let candidate_id = self.committed_gesture(pointer_id)?;
        self.get_candidate(pointer_id, candidate_id)
    }

    /// SPEC-HAL-128 Stage 3: Check if pointer has an active committed gesture.
    pub fn is_committed(&self, pointer_id: PointerId) -> bool {
        self.sessions.get(&pointer_id).map(|s| s.committed.is_some()).unwrap_or(false)
    }

    /// SPEC-HAL-128 Stage 3: Mark a candidate as committed.
    ///
    /// Called by GestureArbiter after successful commit.
    /// INV-GA3: Only one gesture may commit per session.
    fn mark_committed(&mut self, pointer_id: PointerId, candidate_id: GestureCandidateId) {
        if let Some(session) = self.sessions.get_mut(&pointer_id) {
            debug_assert!(session.committed.is_none(), "GestureRegistry: mark_committed called but session already has committed gesture");
            session.committed = Some(candidate_id);
        }
    }

    /// SPEC-HAL-128 Stage 3: Get a candidate by ID.
    pub fn get_candidate(&self, pointer_id: PointerId, candidate_id: GestureCandidateId) -> Option<&GestureCandidate> {
        self.sessions
            .get(&pointer_id)
            .and_then(|s| s.candidates.iter().find(|c| c.candidate_id == candidate_id))
    }

    /// SPEC-HAL-128 Stage 3: Get candidate by widget ID (for commit request lookup).
    pub fn get_candidate_for_widget(&self, pointer_id: PointerId, widget_id: TreeWidgetId) -> Option<&GestureCandidate> {
        self.sessions
            .get(&pointer_id)
            .and_then(|s| s.candidates.iter().find(|c| c.widget_id == widget_id))
    }

    /// SPEC-HAL-128 Stage 4: Check if a session exists for this pointer.
    ///
    /// Used to verify INV-PC4 (Escape cancels everything) post-conditions.
    pub fn has_session(&self, pointer_id: PointerId) -> bool {
        self.sessions.contains_key(&pointer_id)
    }

    // ========================================================================
    // SPEC-HAL-128 Stage 5: Widget Lifecycle Safety
    // ========================================================================

    pub(crate) fn retire_dead_geometry_owner(&mut self, widget_id: TreeWidgetId) {
        let retired: Vec<_> = self
            .sessions
            .iter()
            .filter_map(|(&pointer, session)| {
                (session.geometry_watches.contains_key(&widget_id) && session.candidates.iter().all(|candidate| candidate.widget_id == widget_id))
                    .then_some(pointer)
            })
            .collect();
        for pointer in retired {
            self.clear_candidates(pointer);
        }
    }

    /// SPEC-HAL-128 Stage 5 INV-WL1: Remove all candidates for a specific widget.
    ///
    /// Called when a widget is destroyed while holding gesture candidates.
    /// Returns true if any candidates were removed.
    ///
    /// ORDERING: We must clear committed and pending_commits BEFORE removing
    /// candidates, because those lookups need the candidate list intact.
    pub fn remove_candidates_for_widget(&mut self, widget_id: TreeWidgetId) -> bool {
        let mut any_removed = false;
        for session in self.sessions.values_mut() {
            if session.touch_tap.as_ref().is_some_and(|tap| tap.mount.owner() == widget_id) {
                session.touch_tap = None;
                any_removed = true;
            }
            if session.touch_drag.as_ref().is_some_and(|(_, mount, _)| mount.owner() == widget_id) {
                session.touch_drag = None;
            }
            // Step 1: Collect candidate IDs for this widget BEFORE removal
            let widget_candidate_ids: Vec<GestureCandidateId> =
                session.candidates.iter().filter(|c| c.widget_id == widget_id).map(|c| c.candidate_id).collect();

            if widget_candidate_ids.is_empty() {
                continue;
            }

            any_removed = true;

            // Step 2: Clear committed if it belonged to this widget
            if let Some(committed_id) = session.committed {
                if widget_candidate_ids.contains(&committed_id) {
                    session.committed = None;
                    tracing::debug!("SPEC-HAL-128 Stage 5: Cleared committed gesture for destroyed widget {:?}", widget_id.0);
                }
            }

            // Step 3: Clear pending commits for this widget
            let pending_before = session.pending_commits.len();
            session.pending_commits.retain(|id| !widget_candidate_ids.contains(id));
            if session.pending_commits.len() < pending_before {
                tracing::debug!(
                    "SPEC-HAL-128 Stage 5: Cleared {} pending commits for destroyed widget {:?}",
                    pending_before - session.pending_commits.len(),
                    widget_id.0
                );
            }

            // Step 4: NOW remove the candidates
            let before = session.candidates.len();
            session.candidates.retain(|c| c.widget_id != widget_id);
            session.touch_scroll_mounts.retain(|(_, mount)| mount.owner() != widget_id);
            tracing::debug!("SPEC-HAL-128 Stage 5: Removed {} candidates for destroyed widget {:?}", before - session.candidates.len(), widget_id.0);
        }
        any_removed
    }

    /// SPEC-HAL-128 Stage 5 INV-WL2: Check if any session has candidates for a widget.
    ///
    /// Used to verify no dangling widget IDs after destruction.
    pub fn has_candidate_for_widget(&self, widget_id: TreeWidgetId) -> bool {
        self.sessions.values().any(|s| s.candidates.iter().any(|c| c.widget_id == widget_id))
    }

    /// SPEC-HAL-128 Stage 5: Get all pointers with sessions for a specific widget.
    ///
    /// Returns PointerIds that have gesture candidates or committed gestures for the widget.
    pub fn pointers_for_widget(&self, widget_id: TreeWidgetId) -> Vec<PointerId> {
        self.sessions
            .iter()
            .filter_map(|(pid, session)| if session.candidates.iter().any(|c| c.widget_id == widget_id) { Some(*pid) } else { None })
            .collect()
    }

    /// SPEC-HAL-128 Stage 6: Get all currently active pointer IDs with sessions.
    ///
    /// Used by `cancel_all_pointer_sessions` and other multi-pointer operations
    /// to iterate over all active pointers without hardcoding PointerId::MOUSE.
    pub fn active_pointers(&self) -> Vec<PointerId> {
        self.sessions.keys().copied().collect()
    }

    /// SPEC-HAL-151: Clear all gesture sessions unconditionally.
    ///
    /// Used for domain teardown on focus loss.
    /// INV-151-FOCUS-TEARDOWN: All gesture sessions must be cleared when window loses focus.
    pub fn clear_all(&mut self) {
        let count = self.sessions.len();
        self.sessions.clear();
        if count > 0 {
            tracing::debug!("SPEC-HAL-151: Cleared all {} gesture sessions on focus loss", count);
        }
    }
}

// ============================================================================
// SPEC-HAL-009: Double-Click Detection
// ============================================================================

use web_time::Instant;

/// Click tracker for double-click detection
pub struct ClickTracker {
    last_click_time:    Option<Instant>,
    last_click_pos:     Option<(f32, f32)>,
    last_button:        Option<PointerButton>,
    threshold_time_ms:  u128,
    threshold_distance: f32,
}

impl ClickTracker {
    pub fn new() -> Self {
        Self {
            last_click_time:    None,
            last_click_pos:     None,
            last_button:        None,
            threshold_time_ms:  250,
            threshold_distance: 4.0,
        }
    }

    /// Check if a Down event should be classified as DoubleClick
    pub fn check_double_click(&mut self, button: PointerButton, pos: (f32, f32)) -> bool {
        let now = Instant::now();

        if let (Some(last_time), Some(last_pos), Some(last_btn)) = (self.last_click_time, self.last_click_pos, self.last_button) {
            if last_btn == button {
                let time_diff = now.duration_since(last_time).as_millis();
                let dx = pos.0 - last_pos.0;
                let dy = pos.1 - last_pos.1;
                let distance = (dx * dx + dy * dy).sqrt();

                if time_diff < self.threshold_time_ms && distance < self.threshold_distance {
                    // Reset tracker after double-click
                    self.last_click_time = None;
                    self.last_click_pos = None;
                    self.last_button = None;
                    return true;
                }
            }
        }

        // Record this click
        self.last_click_time = Some(now);
        self.last_click_pos = Some(pos);
        self.last_button = Some(button);
        false
    }
}

impl Default for ClickTracker {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// SPEC-HAL-033: Raw Input Types
// ============================================================================

/// Existing raw mouse/touchpad source classification, distinct from [`PointerType`].
/// This enum does not classify Touch or Pen contacts or decide gesture legality.
/// The compatibility default is Mouse; explicit pointer-type admission remains separate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerDevice {
    /// Raw mouse source classification.
    Mouse,

    /// Raw touchpad source classification, separate from a Touch-contact pointer type.
    Touchpad,
}

impl Default for PointerDevice {
    /// Returns the existing Mouse compatibility default.
    fn default() -> Self {
        Self::Mouse
    }
}

/// Supplied pressed/released state on a raw button observation.
/// The value does not mutate [`PointerButtonsState`] or classify a click by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawButtonState {
    /// Raw pressed-state observation.
    Pressed,

    /// Raw released-state observation.
    Released,
}

/// Down or Up observation carried by a raw keyboard event.
///
/// This tag does not maintain the pressed-key set, infer repetition or execute a binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyState {
    /// Raw key-down observation.
    Down,

    /// Raw key-up observation.
    Up,
}

/// Horizontal and vertical wheel displacement before scroll fusion.
///
/// Line counts and logical pixel deltas stay distinct. The platform path supplies
/// logical pixel values; scroll fusion applies its existing device-aware conversion
/// only to line counts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WheelDelta {
    /// Wheel displacement expressed as horizontal and vertical line counts.
    Lines(
        /// Horizontal line-count component.
        f32,

        /// Vertical line-count component.
        f32,
    ),

    /// Wheel displacement expressed as horizontal and vertical logical pixel deltas.
    Pixels(
        /// Horizontal logical pixel component.
        f32,

        /// Vertical logical pixel component.
        f32,
    ),
}

/// Identifier returned by one shortcut-fusion registry.
/// The public integer wrapper does not validate registration or provide cross-registry uniqueness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShortcutId(
    /// Stored registry-local shortcut number.
    pub u32,
);

/// Scope designation stored with a registered shortcut match.
/// These tags describe the registration; constructing one does not resolve focus,
/// validate tree membership or invoke an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutScope {
    /// Registration designated for global shortcut matching.
    Global,

    /// Registration designated for the focused widget.
    FocusedWidget,

    /// Registration designated for a widget subtree.
    WidgetTree(
        /// Stored subtree root identity, without mount or membership validation.
        TreeWidgetId,
    ),
}

/// Native contact-lifetime observation transported without desktop click interpretation.
///
/// The input owner associates these observations with framework pointer and press
/// identities; the phase value does not create that lineage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchPhase {
    /// Start observation for a native contact lifetime.
    Started,

    /// Motion observation within a native contact lifetime.
    Moved,

    /// Normal end observation for a native contact lifetime.
    Ended,

    /// Cancellation observation for a native contact lifetime.
    Cancelled,
}

/// Platform observations supplied to the existing fusion and UI-intake owners.
///
/// Every variant retains its originating window identity (HAL-151,
/// INV-151-WINDOW-ORIGIN). This record does not activate a window, select a domain,
/// validate a lease or apply geometry. Scale-factor observations have their existing
/// direct UI-intake path rather than being forwarded by non-relative fusion.
#[derive(Debug, Clone)]
pub enum RawInputEvent {
    /// Native touch-contact observation before framework press qualification.
    Touch {
        /// Originating window supplied by the platform path.
        window_id: WindowId,

        /// Observation time supplied for this contact sample.
        time: Instant,

        /// Native contact identifier; this is not a framework PointerId or gesture session.
        contact_id: u64,

        /// Reported phase of the native contact lifetime.
        phase: TouchPhase,

        /// Reported contact position in the window's logical coordinate space.
        pos: Point,
    },

    /// Relative-motion sample carrying its issuing lease and normalization epoch.
    /// Fusion validates the supplied identities and delta before producing routed motion.
    RelativePointerMotion {
        /// Identity of the lease supplied by the native ingress gate.
        lease_id: RelativePointerLeaseId,

        /// Normalization-state epoch associated with the issuing lease.
        normalization_epoch: RelativePointerNormalizationEpoch,

        /// Window bound to the supplied lease.
        window_id: WindowId,

        /// Pointer identity bound to the supplied lease.
        pointer_id: PointerId,

        /// Observation time supplied for this relative-motion sample.
        time: Instant,

        /// Supplied logical x/y displacement in the lease's normalization epoch.
        /// The raw pair does not itself enforce finiteness or lease admission.
        delta: (f32, f32),
    },

    /// Raw absolute pointer-motion observation supplied to pointer fusion.
    PointerMoved {
        /// Originating window supplied by the platform path.
        window_id: WindowId,

        /// Observation time supplied for this motion sample.
        time: Instant,

        /// Supplied raw mouse or touchpad source classification.
        device: PointerDevice,

        /// Reported pointer position in window-logical coordinates.
        position: Point,

        /// Supplied horizontal and vertical logical motion deltas.
        delta: (f32, f32),
    },

    /// Raw button observation with its associated pointer position.
    PointerButton {
        /// Originating window supplied by the platform path.
        window_id: WindowId,

        /// Observation time supplied for this button sample.
        time: Instant,

        /// Supplied raw mouse or touchpad source classification.
        device: PointerDevice,

        /// Framework button role reported by the platform mapping.
        button: PointerButton,

        /// Reported pressed or released state.
        state: RawButtonState,

        /// Reported pointer position in window-logical coordinates.
        position: Point,
    },

    /// Raw wheel observation supplied to the existing scroll-fusion owner.
    PointerWheel {
        /// Originating window supplied by the platform path.
        window_id: WindowId,

        /// Observation time supplied for this wheel sample.
        time: Instant,

        /// Source classification used by the existing device-aware line conversion.
        device: PointerDevice,

        /// Line-based or logical pixel displacement supplied for this sample.
        delta: WheelDelta,

        /// Reported pointer position in window-logical coordinates.
        position: Point,
    },

    /// Raw keyboard observation with explicit logical and physical identities.
    Key {
        /// Originating window supplied by the platform path.
        window_id: WindowId,

        /// Observation time supplied for this key sample.
        time: Instant,

        /// Logical key identity supplied by the platform mapping.
        key_code: KeyCode,

        /// Explicit physical key identity; it is not inferred from the logical key.
        physical_key: PhysicalKeyCode,

        /// Optional observed-key reservation supplied by the existing input owner.
        reservation: Option<KeyboardKeyReservation>,

        /// Reported key-down or key-up state.
        state: KeyState,

        /// Repeat flag supplied for this key observation.
        repeat: bool,

        /// Keyboard modifier snapshot associated with the key observation.
        modifiers: Modifiers,
    },

    /// Direct text-input observation supplied independently of key binding lookup.
    TextInput {
        /// Originating window supplied by the platform path.
        window_id: WindowId,

        /// Observation time supplied for this text input.
        time: Instant,

        /// Text supplied by the existing text-input owner.
        text: String,

        /// Keyboard modifier snapshot associated with the text input.
        modifiers: Modifiers,
    },

    /// Window-focus observation supplied to the existing domain-lifecycle owner.
    FocusChanged {
        /// Window identified by the focus observation.
        window_id: WindowId,

        /// Observation time supplied for the focus change.
        time: Instant,

        /// Reported window-focus state; the raw flag does not activate a domain.
        focused: bool,
    },

    /// Logical size observation supplied for UI constraint updates.
    Resize {
        /// Window identified by the resize observation.
        window_id: WindowId,

        /// Logical width supplied for UI constraints.
        width: f32,

        /// Logical height supplied for UI constraints.
        height: f32,
    },

    /// Platform scale-factor observation handled by the existing UI intake.
    /// The App owner retains effective-density admission and composition (HAL-266).
    ScaleFactorChanged {
        /// Window identified by the scale-factor observation.
        window_id: WindowId,

        /// Reported platform scale-factor input; this record does not compose App UI Scale.
        scale_factor: f32,
    },
}

impl RawInputEvent {
    /// Returns the window identity stored in any of the ten existing variants.
    ///
    /// This query performs no registry lookup, window activation or domain selection.
    pub fn window_id(&self) -> WindowId {
        match self {
            RawInputEvent::Touch { window_id, .. } => *window_id,
            RawInputEvent::RelativePointerMotion { window_id, .. } => *window_id,
            RawInputEvent::PointerMoved { window_id, .. } => *window_id,
            RawInputEvent::PointerButton { window_id, .. } => *window_id,
            RawInputEvent::PointerWheel { window_id, .. } => *window_id,
            RawInputEvent::Key { window_id, .. } => *window_id,
            RawInputEvent::TextInput { window_id, .. } => *window_id,
            RawInputEvent::FocusChanged { window_id, .. } => *window_id,
            RawInputEvent::Resize { window_id, .. } => *window_id,
            RawInputEvent::ScaleFactorChanged { window_id, .. } => *window_id,
        }
    }
}

// ============================================================================
// SPEC-HAL-033: Fused Event Types
// ============================================================================

/// Device category carried by a fused wheel-scroll observation.
/// The displacement has already passed through fusion's existing normalization;
/// this tag does not select a scroll owner or apply another conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollSource {
    /// Scroll observation originating from the Mouse device category.
    Wheel,

    /// Scroll observation originating from the Touchpad device category.
    Touchpad,
}

/// Stored state of the three supported framework button roles.
/// The default clears every flag. This value does not poll hardware, validate input
/// ordering or acquire capture; its methods only read or update the stored flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PointerButtonsState {
    /// Stored pressed flag for the Primary role.
    pub primary: bool,

    /// Stored pressed flag for the Secondary role.
    pub secondary: bool,

    /// Stored pressed flag for the Auxiliary role.
    pub auxiliary: bool,
}

impl PointerButtonsState {
    /// Constructs the default state with all three stored flags cleared.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces only the selected button role's stored flag.
    /// This does not route an input event, classify a gesture or change capture.
    pub fn set(&mut self, button: PointerButton, pressed: bool) {
        match button {
            PointerButton::Primary => self.primary = pressed,
            PointerButton::Secondary => self.secondary = pressed,
            PointerButton::Auxiliary => self.auxiliary = pressed,
        }
    }

    /// Reads the selected button role's stored pressed flag.
    pub fn is_pressed(&self, button: PointerButton) -> bool {
        match button {
            PointerButton::Primary => self.primary,
            PointerButton::Secondary => self.secondary,
            PointerButton::Auxiliary => self.auxiliary,
        }
    }

    /// Returns whether any of the three stored button flags is set.
    pub fn any_pressed(&self) -> bool {
        self.primary || self.secondary || self.auxiliary
    }
}

/// Window-qualified input values produced by fusion, including synthetic lifecycle records.
///
/// INV-151-WINDOW-ORIGIN: Every fused event carries its originating WindowId.
/// The value retains input facts; domain admission, press provenance and widget
/// routing remain with their existing owners and delivery envelope.
#[derive(Debug, Clone)]
pub enum FusedInputEvent {
    /// Beginning of a native touch contact, distinct from desktop pointer click classification.
    TouchDown {
        /// Originating window for this contact.
        window_id: WindowId,

        /// Timestamp of the contact-start observation.
        time: Instant,

        /// Framework identity assigned to this contact, distinct from its native contact number.
        pointer_id: PointerId,

        /// Contact position in window logical coordinates.
        pos: Point,

        /// Framework button role carried for the contact; native touch fusion supplies Primary.
        button: PointerButton,

        /// Compatibility click count; native touch fusion supplies one without desktop multi-click classification.
        click_count: u8,
    },

    /// Movement of an existing native touch contact.
    TouchMove {
        /// Originating window for this contact.
        window_id: WindowId,

        /// Timestamp of the contact-movement observation.
        time: Instant,

        /// Framework identity of the continuing contact.
        pointer_id: PointerId,

        /// Current contact position in window logical coordinates.
        pos: Point,

        /// Logical displacement from the previous accepted contact position.
        delta: (f32, f32),

        /// Button-role snapshot carried for the contact; native touch fusion sets Primary.
        buttons: PointerButtonsState,
    },

    /// Normal end of a native touch contact.
    TouchUp {
        /// Originating window for this contact.
        window_id: WindowId,

        /// Timestamp of the contact-end observation.
        time: Instant,

        /// Framework identity of the ending contact.
        pointer_id: PointerId,

        /// Final contact position in window logical coordinates.
        pos: Point,

        /// Framework button role carried for the contact; native touch fusion supplies Primary.
        button: PointerButton,
    },

    /// Cancellation of a native touch contact, including cancellation synthesized by fusion.
    TouchCancel {
        /// Originating window for this contact.
        window_id: WindowId,

        /// Timestamp carried by the cancellation observation.
        time: Instant,

        /// Framework identity of the cancelled contact.
        pointer_id: PointerId,

        /// Cancellation position in window logical coordinates, using the last accepted position when needed.
        pos: Point,
    },

    /// Lease-qualified relative logical motion after ingress normalization.
    /// The router still validates the current lease and delivery owner; this value grants neither.
    RelativePointerMotion {
        /// Lease identity supplied by the admitted relative-motion stream.
        lease_id: RelativePointerLeaseId,

        /// Window bound to the relative-motion stream.
        window_id: WindowId,

        /// Pointer identity bound to the relative-motion stream.
        pointer_id: PointerId,

        /// Timestamp of the latest sample represented by this motion.
        time: Instant,

        /// Validated logical displacement, including any permitted coalescing.
        delta: RelativeLogicalDelta,
    },

    /// Absolute pointer movement, including a coalesced movement batch.
    PointerMove {
        /// Originating window for this pointer observation.
        window_id: WindowId,

        /// Timestamp of the latest sample represented by this movement.
        time: Instant,

        /// Latest pointer position in window logical coordinates.
        pos: Point,

        /// Logical displacement accumulated by the represented movement samples.
        delta: (f32, f32),

        /// Pointer device category carried by the latest represented sample.
        device: PointerDevice,

        /// Stored button-role snapshot carried with this movement.
        buttons: PointerButtonsState,
    },

    /// Pointer-button press with fusion's existing click-count classification.
    PointerDown {
        /// Originating window for this pointer press.
        window_id: WindowId,

        /// Timestamp of the pointer press.
        time: Instant,

        /// Press position in window logical coordinates.
        pos: Point,

        /// Originating pointer device category.
        device: PointerDevice,

        /// Framework button role that was pressed.
        button: PointerButton,

        /// Click count classified by fusion; carrying the count does not activate a widget.
        click_count: u8,
    },

    /// Pointer-button release.
    PointerUp {
        /// Originating window for this pointer release.
        window_id: WindowId,

        /// Timestamp of the pointer release.
        time: Instant,

        /// Release position in window logical coordinates.
        pos: Point,

        /// Originating pointer device category.
        device: PointerDevice,

        /// Framework button role that was released.
        button: PointerButton,
    },

    /// Beginning of fusion's existing threshold-classified pointer drag.
    /// This observation does not itself grant gesture ownership or pointer capture.
    DragStart {
        /// Originating window for the drag.
        window_id: WindowId,

        /// Timestamp of the movement that started the classified drag.
        time: Instant,

        /// Original press position in window logical coordinates.
        origin: Point,

        /// Framework button role associated with the drag.
        button: PointerButton,
    },

    /// Movement of fusion's classified pointer drag, including a coalesced batch.
    DragUpdate {
        /// Originating window for the drag.
        window_id: WindowId,

        /// Timestamp of the latest sample represented by this update.
        time: Instant,

        /// Original press position in window logical coordinates.
        origin: Point,

        /// Latest drag position in window logical coordinates.
        current: Point,

        /// Logical displacement accumulated by the represented update samples.
        delta: (f32, f32),

        /// Framework button role associated with the drag.
        button: PointerButton,
    },

    /// End of fusion's classified pointer drag, by release or cancellation.
    DragEnd {
        /// Originating window for the drag.
        window_id: WindowId,

        /// Timestamp carried by the drag-end observation.
        time: Instant,

        /// Original press position in window logical coordinates.
        origin: Point,

        /// Final or last retained drag position in window logical coordinates.
        current: Point,

        /// Framework button role associated with the drag.
        button: PointerButton,

        /// Whether this end represents cancellation rather than normal release.
        cancelled: bool,
    },

    /// Normalized wheel-scroll displacement, including a coalesced batch.
    /// Native touch-contact scrolling uses the separate touch arbitration path.
    Scroll {
        /// Originating window for this scroll observation.
        window_id: WindowId,

        /// Timestamp of the latest sample represented by this scroll.
        time: Instant,

        /// Latest pointer position in window logical coordinates.
        pos: Point,

        /// Normalized logical displacement accumulated by the represented scroll samples.
        delta: (f32, f32),

        /// Originating wheel or touchpad device category.
        source: ScrollSource,
    },

    /// Key press retaining logical and physical identities as supplied by ingress.
    KeyDown {
        /// Originating window for this key press.
        window_id: WindowId,

        /// Timestamp of the key press.
        time: Instant,

        /// Layout-dependent logical key identity.
        key_code: KeyCode,

        /// Physical key identity; Unknown remains distinct from logical identity.
        physical_key: PhysicalKeyCode,

        /// Optional native keyboard reservation observation retained for admission checks.
        reservation: Option<KeyboardKeyReservation>,

        /// Modifier snapshot carried with the key press.
        modifiers: Modifiers,

        /// Repeat flag supplied for this key press.
        repeat: bool,
    },

    /// Key release retaining logical and physical identities as supplied by ingress.
    KeyUp {
        /// Originating window for this key release.
        window_id: WindowId,

        /// Timestamp of the key release.
        time: Instant,

        /// Layout-dependent logical key identity.
        key_code: KeyCode,

        /// Physical key identity; Unknown remains distinct from logical identity.
        physical_key: PhysicalKeyCode,

        /// Optional native keyboard reservation observation retained for admission checks.
        reservation: Option<KeyboardKeyReservation>,

        /// Modifier snapshot carried with the key release.
        modifiers: Modifiers,
    },

    /// Text payload carried independently of key-binding interpretation.
    TextInput {
        /// Originating window for the text observation.
        window_id: WindowId,

        /// Timestamp of the text observation.
        time: Instant,

        /// Supplied text payload; this value does not perform binding lookup.
        text: String,

        /// Modifier snapshot carried with the text observation.
        modifiers: Modifiers,
    },

    /// Legacy registered-chord match produced alongside KeyDown.
    /// The current widget router logs this variant without widget dispatch;
    /// carrying this record does not invoke an application action.
    Shortcut {
        /// Originating window for the matching key observation.
        window_id: WindowId,

        /// Timestamp of the matching key observation.
        time: Instant,

        /// Identifier returned by the shortcut-fusion registry.
        id: ShortcutId,

        /// Scope designation stored with the matching registration.
        scope: ShortcutScope,
    },

    /// Window-focus observation retained for the existing interaction-domain lifecycle.
    FocusChanged {
        /// Window whose focus condition was observed.
        window_id: WindowId,

        /// Timestamp of the window-focus observation.
        time: Instant,

        /// Whether the window was observed to have focus.
        focused: bool,
    },

    /// Synthetic timing value; the current widget router does not dispatch this variant.
    Tick {
        /// Window associated with the synthetic timing value.
        window_id: WindowId,

        /// Timestamp carried by the synthetic timing value.
        time: Instant,

        /// Elapsed duration carried by the producer, without a scheduling-frequency guarantee.
        dt: std::time::Duration,
    },

    /// SPEC-HAL-044: Window resize event for viewport updates.
    /// INV-RESIZE-SIGNAL-1: Every resize must be delivered to active Screen.
    /// The dimensions are logical; the widget router does not dispatch this value.
    Resize {
        /// Window whose logical viewport dimensions changed.
        window_id: WindowId,

        /// Supplied logical viewport width.
        width: f32,

        /// Supplied logical viewport height.
        height: f32,
    },
}

impl FusedInputEvent {
    /// Returns the originating window stored in any of the nineteen variants.
    /// INV-151-WINDOW-ORIGIN: This reads the payload without domain lookup,
    /// active-window selection or routing admission.
    pub fn window_id(&self) -> WindowId {
        match self {
            FusedInputEvent::TouchDown { window_id, .. }
            | FusedInputEvent::TouchMove { window_id, .. }
            | FusedInputEvent::TouchUp { window_id, .. }
            | FusedInputEvent::TouchCancel { window_id, .. } => *window_id,
            FusedInputEvent::RelativePointerMotion { window_id, .. } => *window_id,
            FusedInputEvent::PointerMove { window_id, .. } => *window_id,
            FusedInputEvent::PointerDown { window_id, .. } => *window_id,
            FusedInputEvent::PointerUp { window_id, .. } => *window_id,
            FusedInputEvent::DragStart { window_id, .. } => *window_id,
            FusedInputEvent::DragUpdate { window_id, .. } => *window_id,
            FusedInputEvent::DragEnd { window_id, .. } => *window_id,
            FusedInputEvent::Scroll { window_id, .. } => *window_id,
            FusedInputEvent::KeyDown { window_id, .. } => *window_id,
            FusedInputEvent::KeyUp { window_id, .. } => *window_id,
            FusedInputEvent::TextInput { window_id, .. } => *window_id,
            FusedInputEvent::Shortcut { window_id, .. } => *window_id,
            FusedInputEvent::FocusChanged { window_id, .. } => *window_id,
            FusedInputEvent::Tick { window_id, .. } => *window_id,
            FusedInputEvent::Resize { window_id, .. } => *window_id,
        }
    }
}

// ============================================================================
// Scroll Intent Pipeline
// ============================================================================

/// Requested alignment for revealing an item or content rectangle.
///
/// The existing scroll owner interprets the value under its admission, supported-axis
/// and range constraints. Choosing an alignment does not itself queue a request or
/// change an offset. The default is `Nearest`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollAlign {
    /// Requests the nearer viewport edge only when the target is outside the visible span.
    /// ScrollArea's existing resolver uses its four-logical-unit margin and leaves an
    /// already visible target unchanged, subject to its empty/oversized-target refusal.
    Nearest,

    /// Requests alignment of the target's leading edge to the visible span's start,
    /// subject to the scroll owner's admission and final range clamp.
    Start,

    /// Requests alignment of the target's trailing edge to the visible span's end,
    /// subject to the scroll owner's admission and final range clamp.
    End,

    /// Requests centering of the target in the visible span,
    /// subject to the scroll owner's admission and final range clamp.
    Center,
}

impl Default for ScrollAlign {
    /// Returns `Nearest` without resolving a target or changing scroll state.
    fn default() -> Self {
        Self::Nearest
    }
}

/// Programmatic reveal-request value for a logical item index or content rectangle.
///
/// This is the event-module payload, distinct from `core::scroll_link::ScrollIntent`.
/// It stores the supplied target and alignment without queuing a request, realizing
/// an item, computing viewport geometry or changing an offset. Scroll ownership,
/// admission and later resolution remain with their existing owners (HAL-131A).
/// Creating this record does not establish scroll capture or preempt a user gesture.
#[derive(Debug, Clone)]
pub enum ScrollIntent {
    /// Requests reveal of a supplied logical item index.
    /// The payload does not resolve or validate that index against a dataset.
    RevealIndex {
        /// Caller-supplied logical index, without realization or dataset validation.
        logical_index: usize,

        /// Requested alignment, interpreted by the reveal owner.
        align: ScrollAlign,
    },

    /// Requests reveal of a supplied rectangle in scroll-content logical coordinates.
    /// The payload does not transform the rectangle or validate it against a viewport.
    RevealRect {
        /// Caller-supplied rectangle in scroll-content logical coordinates.
        rect: crate::core::math::RectF,

        /// Requested alignment, interpreted by the reveal owner.
        align: ScrollAlign,
    },
}

// ============================================================================
// SPEC-HAL-151: Interaction Domain State & Registry
// ============================================================================

/// Provenance of the domain's scroll capture when it belongs to a touch pan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TouchScrollSource {
    pub press: TouchPressIdentity,
    pub axis:  GestureAxis,
}

enum TouchScrollAuthority {
    Direct(TouchScrollSource),
    Kinetic { source: TouchScrollSource, owner: WidgetMountToken },
}

/// The existing domain's admission for mounted ScrollAreas. Only the router
/// can grant a pan or its successor lease. Competing admitted intents may
/// terminate a kinetic lease before they change the offset.
#[derive(Debug, Clone, Default)]
pub(crate) struct ScrollIntentAdmission(Weak<RefCell<Option<TouchScrollAuthority>>>);

impl ScrollIntentAdmission {
    pub(crate) fn blocks_competing_scroll(&self) -> bool {
        self.0
            .upgrade()
            .is_some_and(|source| matches!(*source.borrow(), Some(TouchScrollAuthority::Direct(_))))
    }

    pub(crate) fn admit_scroll_intent(&self) -> bool {
        let Some(authority) = self.0.upgrade() else {
            return true;
        };
        let mut authority = authority.borrow_mut();
        if matches!(*authority, Some(TouchScrollAuthority::Direct(_))) {
            return false;
        }
        *authority = None;
        true
    }

    pub(crate) fn owns_kinetic_scroll(&self, press: TouchPressIdentity) -> bool {
        self.0.upgrade().is_some_and(|authority| {
            matches!(authority.borrow().as_ref(), Some(TouchScrollAuthority::Kinetic { source, owner })
                if source.press == press && owner.is_live())
        })
    }

    pub(crate) fn has_kinetic_scroll(&self) -> bool {
        self.0.upgrade().is_some_and(|authority| {
            matches!(authority.borrow().as_ref(), Some(TouchScrollAuthority::Kinetic { owner, .. })
                if owner.is_live())
        })
    }

    pub(crate) fn kinetic_scroll_mount(&self) -> Option<WidgetMountToken> {
        let authority = self.0.upgrade()?;
        let authority = authority.borrow();
        match authority.as_ref() {
            Some(TouchScrollAuthority::Kinetic { owner, .. }) if owner.is_live() => Some(owner.clone()),
            _ => None,
        }
    }

    pub(crate) fn finish_kinetic_scroll(&self, press: TouchPressIdentity) {
        if let Some(authority) = self.0.upgrade() {
            let mut authority = authority.borrow_mut();
            if matches!(authority.as_ref(), Some(TouchScrollAuthority::Kinetic { source, .. })
                if source.press == press)
            {
                *authority = None;
            }
        }
    }

    pub(crate) fn same_domain(&self, other: &Self) -> bool {
        Weak::ptr_eq(&self.0, &other.0)
    }
}

/// Interaction state owned by one window/domain under HAL-151.
///
/// The registry associates each state with its domain. Focus, pointer capture,
/// gesture arbitration, scrolling and keyboard authority retain their existing owners
/// and domain boundaries (INV-151-DOMAIN-ISOLATION).
/// INV-151-SINGLE-DOMAIN-PER-EVENT: Each event routes to exactly one domain.
/// Constructing this state alone does not register a window or admit an event for routing.
pub struct InteractionDomainState {
    ui_interaction_policy: UiInteractionPolicy,

    /// Focus state and traversal manager belonging to this interaction domain.
    pub focus_manager: FocusManager,

    /// Existing compatibility pointer-capture state for this domain.
    pub pointer_capture: PointerCapture,

    /// Per-pointer capture manager for this domain (HAL-128).
    pub pointer_capture_manager: PointerCaptureManager,

    /// Gesture-candidate registry used by this domain's existing arbitration owner (HAL-128).
    pub gesture_registry: GestureRegistry,

    pub(crate) relative_pointer_authority: Option<Box<dyn crate::core::relative_pointer_authority::RelativePointerLeaseControl>>,
    pub(crate) native_geometry:            Option<Box<native_geometry::NativeGeometryOwner>>,

    /// Stored hovered-widget identity for this domain, or `None` when no widget is recorded.
    pub hovered_widget: Option<TreeWidgetId>,

    /// Drag-and-drop state retained by this interaction domain (HAL-241).
    pub drag_drop: DragDropState,

    /// Stored scroll-capture owner, distinct from pointer capture.
    /// An absent touch source retains the existing wheel-routing interpretation.
    pub scroll_capture_owner: Option<TreeWidgetId>,

    scroll_touch_source: Rc<RefCell<Option<TouchScrollAuthority>>>,

    /// Current keyboard-authority mode retained for this domain (HAL-328).
    /// Reading or storing the mode does not itself deliver focus or capture lifecycle events.
    pub keyboard_mode: KeyboardAuthorityMode,

    /// Timestamp used by existing App/router paths to suppress an exact paired `TextInput`.
    /// Command consumption and applicable native-key reservations can store this marker.
    /// Each subsequent text observation takes and clears it; only a matching timestamp
    /// suppresses that observation. A later consuming key can replace the marker.
    pub swallow_text_at: Option<web_time::Instant>,
}

impl InteractionDomainState {
    /// Constructs a standalone PRIMARY-domain state with the default interaction policy.
    /// This does not register or activate a window.
    pub fn new() -> Self {
        Self::with_ui_interaction_policy(UiInteractionPolicy::default())
    }

    /// Constructs a standalone PRIMARY-domain state with the supplied interaction policy.
    /// The normal per-domain owners keep their existing initial values; no window is registered or activated.
    pub fn with_ui_interaction_policy(policy: UiInteractionPolicy) -> Self {
        Self::new_for_domain(InteractionDomainId::PRIMARY, policy)
    }

    /// Copies the interaction policy stored for this domain without changing it.
    pub fn ui_interaction_policy(&self) -> UiInteractionPolicy {
        self.ui_interaction_policy
    }

    pub(crate) fn scroll_intent_admission(&self) -> ScrollIntentAdmission {
        ScrollIntentAdmission(Rc::downgrade(&self.scroll_touch_source))
    }

    pub(crate) fn touch_scroll_source(&self) -> Option<TouchScrollSource> {
        if let Some(TouchScrollAuthority::Direct(source)) = *self.scroll_touch_source.borrow() {
            Some(source)
        } else {
            None
        }
    }

    pub(crate) fn begin_touch_scroll(&mut self, owner: TreeWidgetId, source: TouchScrollSource) {
        debug_assert!(self.scroll_touch_source.borrow().is_none());
        self.scroll_capture_owner = Some(owner);
        self.scroll_touch_source.replace(Some(TouchScrollAuthority::Direct(source)));
    }

    pub(crate) fn admit_kinetic_scroll(&mut self, source: TouchScrollSource, owner: WidgetMountToken) {
        if self.touch_scroll_source() != Some(source)
            || self.scroll_capture_owner != Some(owner.owner())
            || !owner.is_live()
            || self.relative_pointer_authority.is_some()
            || self
                .pointer_capture_manager
                .active_pointers()
                .iter()
                .any(|pointer| *pointer != source.press.pointer)
        {
            return;
        }
        self.scroll_capture_owner = None;
        self.scroll_touch_source.replace(Some(TouchScrollAuthority::Kinetic { source, owner }));
    }

    pub(crate) fn kinetic_scroll_mount(&self) -> Option<WidgetMountToken> {
        match self.scroll_touch_source.borrow().as_ref() {
            Some(TouchScrollAuthority::Kinetic { owner, .. }) => Some(owner.clone()),
            _ => None,
        }
    }

    pub(crate) fn interrupt_kinetic_scroll(&mut self) {
        let mut authority = self.scroll_touch_source.borrow_mut();
        if matches!(*authority, Some(TouchScrollAuthority::Kinetic { .. })) {
            *authority = None;
        }
    }

    pub(crate) fn end_touch_scroll(&mut self, pointer: PointerId) {
        if self.touch_scroll_source().is_some_and(|source| source.press.pointer == pointer) {
            self.clear_scroll_capture();
        }
    }

    pub(crate) fn clear_wheel_scroll_capture(&mut self) {
        if self.touch_scroll_source().is_none() {
            self.scroll_capture_owner = None;
        }
    }

    pub(crate) fn clear_scroll_capture(&mut self) {
        self.scroll_capture_owner = None;
        self.scroll_touch_source.replace(None);
    }

    pub(crate) fn new_for_domain(interaction_domain_id: InteractionDomainId, ui_interaction_policy: UiInteractionPolicy) -> Self {
        Self {
            ui_interaction_policy,
            focus_manager: FocusManager::new_for_domain(interaction_domain_id),
            pointer_capture: PointerCapture::new(),
            pointer_capture_manager: PointerCaptureManager::new(),
            gesture_registry: GestureRegistry::new(),
            relative_pointer_authority: None,
            native_geometry: None,
            hovered_widget: None,
            drag_drop: DragDropState::new(),
            scroll_capture_owner: None,
            scroll_touch_source: Rc::new(RefCell::new(None)),
            keyboard_mode: KeyboardAuthorityMode::default(),
            swallow_text_at: None,
        }
    }
}

impl Default for InteractionDomainState {
    /// Constructs the same standalone default-policy state as `Self::new`.
    fn default() -> Self {
        Self::new()
    }
}

/// HAL-151 registry of window/domain mappings and their owned interaction states.
///
/// Lookup, stored active-window selection and routing admission are distinct operations.
/// INV-151-DOMAIN-RESOLVE and INV-151-NO-DEFAULT-DOMAIN keep unknown-window lookup
/// from falling back to PRIMARY. The active-window predicate alone does not establish
/// that a mapping or state exists.
pub struct InteractionDomains {
    ui_interaction_policy: UiInteractionPolicy,
    primary_by_window:     HashMap<WindowId, InteractionDomainId>,
    state_by_domain:       HashMap<InteractionDomainId, InteractionDomainState>,
    active_window:         Option<WindowId>,
    next_domain_id:        u64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PreparedInteractionDomainUnregistration {
    interaction_domain_id: InteractionDomainId,
    window_id:             WindowId,
}

impl InteractionDomains {
    /// Constructs the registry with the default interaction policy and PRIMARY registered and active.
    pub fn new() -> Self {
        Self::with_ui_interaction_policy(UiInteractionPolicy::default())
    }

    /// Constructs the registry with the supplied policy, PRIMARY registered and active,
    /// and the next domain number initialized to one. Later registrations receive the stored policy.
    pub fn with_ui_interaction_policy(ui_interaction_policy: UiInteractionPolicy) -> Self {
        let mut domains = Self {
            ui_interaction_policy,
            primary_by_window: HashMap::new(),
            state_by_domain: HashMap::new(),
            active_window: Some(WindowId::PRIMARY),
            next_domain_id: 1, // 0 is reserved for PRIMARY
        };

        // Pre-register the primary window and domain
        domains.primary_by_window.insert(WindowId::PRIMARY, InteractionDomainId::PRIMARY);
        domains
            .state_by_domain
            .insert(InteractionDomainId::PRIMARY, InteractionDomainState::new_for_domain(InteractionDomainId::PRIMARY, ui_interaction_policy));

        domains
    }

    /// Copies the domain ID mapped to the supplied window, or `None` when it is unregistered.
    /// No domain is created and there is no PRIMARY fallback.
    pub fn domain_for_window(&self, window_id: WindowId) -> Option<InteractionDomainId> {
        self.primary_by_window.get(&window_id).copied()
    }

    /// Borrows the state stored for a domain ID, or returns `None` when it is absent.
    /// INV-151-DOMAIN-RESOLVE: This lookup does not create replacement state.
    pub fn state_mut(&mut self, domain_id: InteractionDomainId) -> Option<&mut InteractionDomainState> {
        self.state_by_domain.get_mut(&domain_id)
    }

    /// Borrows the state stored for a domain ID, or returns `None` when it is absent.
    pub fn state(&self, domain_id: InteractionDomainId) -> Option<&InteractionDomainState> {
        self.state_by_domain.get(&domain_id)
    }

    /// Resolves a window mapping and borrows its domain state.
    /// Returns `None` when either entry is absent, without registration, activation or PRIMARY fallback.
    pub fn resolve_window_mut(&mut self, window_id: WindowId) -> Option<&mut InteractionDomainState> {
        let domain_id = self.primary_by_window.get(&window_id).copied()?;
        self.state_by_domain.get_mut(&domain_id)
    }

    /// Copies the currently stored active-window selection; `None` means no window is selected.
    pub fn active_window(&self) -> Option<WindowId> {
        self.active_window
    }

    /// Replaces only the stored active-window selection.
    /// This setter does not validate registration or deliver focus/capture teardown.
    pub fn set_active_window(&mut self, window_id: Option<WindowId>) {
        self.active_window = window_id;
    }

    /// Compares the supplied window with the stored active selection without checking registration.
    pub fn is_active_window(&self, window_id: WindowId) -> bool {
        self.active_window == Some(window_id)
    }

    /// Allocates the next domain ID, maps the supplied window to it and stores fresh state
    /// using this registry's interaction policy. This does not select the active window.
    /// An existing window mapping is replaced without removing its previous domain-state entry;
    /// this method does not perform duplicate-registration validation.
    pub fn register_window(&mut self, window_id: WindowId) -> InteractionDomainId {
        let domain_id = InteractionDomainId(self.next_domain_id);
        self.next_domain_id += 1;

        self.primary_by_window.insert(window_id, domain_id);
        self.state_by_domain
            .insert(domain_id, InteractionDomainState::new_for_domain(domain_id, self.ui_interaction_policy));

        domain_id
    }

    pub(crate) fn prepare_domain_unregistration(&self, interaction_domain_id: InteractionDomainId) -> Option<PreparedInteractionDomainUnregistration> {
        self.state_by_domain.get(&interaction_domain_id)?;
        let mut matching_windows = self
            .primary_by_window
            .iter()
            .filter_map(|(window_id, domain_id)| (*domain_id == interaction_domain_id).then_some(*window_id));
        let window_id = matching_windows.next()?;
        if matching_windows.next().is_some() {
            return None;
        }
        Some(PreparedInteractionDomainUnregistration {
            interaction_domain_id,
            window_id,
        })
    }

    pub(crate) fn commit_domain_unregistration(&mut self, prepared: PreparedInteractionDomainUnregistration) {
        assert_eq!(
            self.primary_by_window.get(&prepared.window_id),
            Some(&prepared.interaction_domain_id),
            "interaction-domain window mapping changed after unregistration preparation"
        );
        assert!(self.state_by_domain.contains_key(&prepared.interaction_domain_id), "interaction-domain state changed after unregistration preparation");
        self.primary_by_window.remove(&prepared.window_id);
        self.state_by_domain.remove(&prepared.interaction_domain_id);
        if self.active_window == Some(prepared.window_id) {
            self.active_window = None;
        }
    }

    /// Borrows the stored PRIMARY-domain state without selecting or registering a window.
    ///
    /// # Panics
    /// Panics if the PRIMARY-domain state is absent.
    pub fn primary_state_mut(&mut self) -> &mut InteractionDomainState {
        self.state_by_domain
            .get_mut(&InteractionDomainId::PRIMARY)
            .expect("Primary domain must always exist")
    }

    /// Borrows the stored PRIMARY-domain state without selecting or registering a window.
    ///
    /// # Panics
    /// Panics if the PRIMARY-domain state is absent.
    pub fn primary_state(&self) -> &InteractionDomainState {
        self.state_by_domain
            .get(&InteractionDomainId::PRIMARY)
            .expect("Primary domain must always exist")
    }

    /// Evaluates the active-window predicate from HAL-151 (INV-151-ACTIVE-WINDOW-GATE).
    ///
    /// `FocusChanged`, `Resize` and `Tick` pass this predicate regardless of active selection.
    /// Every other variant passes only when its originating window equals the stored active
    /// window. This query does not resolve a domain, validate registration or dispatch input.
    pub fn should_route_event(&self, event: &FusedInputEvent) -> bool {
        // Lifecycle exemptions do not replace the separate domain lookup.
        match event {
            FusedInputEvent::FocusChanged { .. } | FusedInputEvent::Resize { .. } | FusedInputEvent::Tick { .. } => return true,
            _ => {}
        }

        // Retain the origin check separately from the lifecycle exemptions.
        let event_window_id = event.window_id();

        match self.active_window {
            Some(active) => active == event_window_id,
            None => false, // No active window, drop all non-exempt events
        }
    }

    /// Updates stored window activation and performs this helper's local focus-loss teardown.
    ///
    /// Gain stores the supplied window without registration validation. Loss of the stored
    /// active window clears that selection and, when its state exists, releases the stored
    /// captures, gesture candidates, hover, scroll capture and focus. Loss of another window
    /// does not perform that teardown. The result is the supplied window's registered state,
    /// or `None` when lookup fails.
    ///
    /// The existing App/router focus path performs lifecycle delivery before this helper;
    /// this method alone does not replace that complete HAL-151 focus transition.
    pub fn handle_focus_changed(&mut self, window_id: WindowId, focused: bool) -> Option<&mut InteractionDomainState> {
        if focused {
            // Window gained focus - make it active
            self.active_window = Some(window_id);
            tracing::debug!("SPEC-HAL-151: Window {:?} gained focus, now active", window_id.0);
        } else {
            // Window lost focus
            if self.active_window == Some(window_id) {
                // This was the active window - clear active and teardown
                self.active_window = None;
                tracing::debug!("SPEC-HAL-151: Window {:?} lost focus, clearing active", window_id.0);

                // Perform teardown on the domain state
                if let Some(domain_state) = self.resolve_window_mut(window_id) {
                    // Release this helper's stored capture, gesture, hover, scroll and focus state.
                    domain_state.pointer_capture_manager.cancel_all_captures();
                    domain_state.pointer_capture.release();
                    domain_state.gesture_registry.clear_all();
                    domain_state.hovered_widget = None;
                    domain_state.clear_scroll_capture();
                    domain_state.focus_manager.clear_focus();
                    tracing::debug!("SPEC-HAL-151: Teardown complete for window {:?}", window_id.0);
                }
            }
        }

        // Resolve the supplied window after this helper's local state update.
        self.resolve_window_mut(window_id)
    }
}

impl Default for InteractionDomains {
    /// Constructs the same default-policy PRIMARY registry as `Self::new`.
    fn default() -> Self {
        Self::new()
    }
}
