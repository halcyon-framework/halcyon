//! Single-stroke shortcut recording under SPEC-HAL-329 and HAL-328 Category K.
//!
//! [`KeybindEditor`] produces [`Shortcut`] values during framework-owned keyboard
//! Capture. It records a logical key by default or an explicitly selected physical
//! key, using the delivered event's modifier snapshot. Escape and Tab remain with
//! the framework; bare Backspace clears the value.
//!
//! The caller owns action assignment, binding registration and conflict policy.
//! Callbacks report recorded values or unavailable input; they do not install a
//! binding. Local recording flags and focus animation do not grant Capture.

use std::cell::Cell;

use crate::{
    core::{
        animation::{Animation, Easing, TransitionHandle},
        event::{Event, EventPhase, KeyCode, KeyEvent, KeyboardAuthorityMode, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::LAYER_CONTENT,
        text_engine::compute_control_text_baseline_y,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    runtime::actions::Shortcut,
    utils::id::WidgetInternalId,
};

/// Caller-supplied conflict text for a recorded shortcut.
///
/// The editor displays this message below its allocated control while idle,
/// without reserving additional layout height. It is advisory: returning a
/// conflict neither rejects the value nor resolves a binding conflict.
#[derive(Clone, Debug)]
pub struct ConflictInfo {
    /// Message drawn as supplied, using the theme's warning text color.
    pub message: String,
}

/// Stateless classification of logical modifier keys; no held-key state is stored.
struct ModifierTracker;

impl ModifierTracker {
    fn is_modifier(key: KeyCode) -> bool {
        matches!(key, KeyCode::Control | KeyCode::Alt | KeyCode::Shift | KeyCode::Meta)
    }
}

/// Result of processing a key without an EventContext.
///
/// The transition may mutate the value and invoke callbacks. The context-facing
/// adapter translates release outcomes into a framework Capture-release request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyOutcome {
    /// Leave the event unconsumed for its existing framework owner.
    NotConsumed,

    /// Consume the event without changing the recorded value.
    Consumed,

    /// A shortcut was stored and its callbacks completed; request Capture release.
    CommitAndRelease,

    /// Bare Backspace cleared the value and notified the caller; request release.
    ClearAndRelease,

    /// Recording failed and its optional notification completed; request release.
    UnavailableAndRelease,
}

/// Reason an input could not produce a recorded shortcut.
///
/// Reported through [`KeybindEditor::on_unavailable`] without changing the value
/// or firing its change callback. The ordinary Capture leave may subsequently
/// notify [`KeybindEditor::on_cancel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRecordingUnavailable {
    /// Physical recording was selected, but the event has no usable physical key.
    UnknownPhysicalKey,

    /// Logical recording was selected, but the logical key is unknown.
    UnknownLogicalKey,

    /// The shared physical-response admission rejected the input with this reason.
    PhysicalBinding(crate::core::event::PhysicalBindingUnavailable),
}

/// A single-stroke shortcut value editor with framework-owned keyboard Capture.
///
/// [`Self::new`] starts empty and records logical keys. During Capture, the first
/// eligible nonrepeat, nonmodifier Down records a shortcut; bare Backspace instead
/// clears it. Key Up, modifier-only input and repeated Down do not commit. Escape
/// and Tab are left to their framework owners.
///
/// An accepted shortcut is stored before the optional conflict check and
/// [`Self::on_change`] callback. Only then does the event adapter request Capture
/// release. Conflict information is advisory; the caller owns registration,
/// displacement and any application conflict policy.
///
/// The current prompt, canonical shortcut display and idle conflict message are
/// painted directly with the text engine. The conflict line adds no layout height.
/// [`Self::cancel`] changes only local recording state, not framework authority.
pub struct KeybindEditor {
    /// Stable widget identity used by the retained tree.
    id: WidgetInternalId,

    /// Current caller-supplied or recorded shortcut; None is an empty binding.
    value: Option<Shortcut>,

    /// Idle text when no shortcut is stored.
    placeholder: String,

    /// Text displayed while the local recording session is active.
    capture_prompt: String,

    /// Caller-owned advisory check, run after storing a newly recorded shortcut.
    conflict_check: Option<Box<dyn Fn(Shortcut) -> Option<ConflictInfo>>>,

    /// Notification for user-driven shortcut commits and bare Backspace clears.
    on_change: Option<Box<dyn Fn(Option<Shortcut>)>>,

    /// Once-only notification when an active local session leaves uncommitted.
    on_cancel: Option<Box<dyn Fn()>>,

    /// Typed notification for an unavailable key or observed physical interruption.
    on_unavailable: Option<Box<dyn Fn(KeyRecordingUnavailable)>>,

    /// Construction choice between logical and checked physical recording.
    record_physical: bool,

    /// Local session flag updated by Capture notifications; not keyboard authority.
    in_capture: bool,

    /// Advisory text from the last recorded shortcut, hidden during recording.
    last_conflict: Option<ConflictInfo>,

    /// One-shot guard set before the change callback and reset on Capture entry.
    committed_in_session: bool,

    /// Last allocation size produced by layout.
    layout_bounds: Size,

    /// Last measured display width including horizontal field padding.
    cached_content_width: f32,

    /// Sampled focus-ring interpolation value; independent of Capture ownership.
    focus_t: Cell<f32>,

    /// Optional focus animation handle queried during paint.
    focus_anim: Cell<Option<TransitionHandle>>,
}

impl KeybindEditor {
    /// Creates an empty logical-key editor with no callbacks or conflict check.
    ///
    /// The idle placeholder is empty, the recording prompt is "Press shortcut…",
    /// and no local recording session or focus animation is active. Construction
    /// does not acquire focus or keyboard Capture.
    pub fn new() -> Self {
        Self {
            id:                   WidgetInternalId::new(),
            value:                None,
            placeholder:          String::new(),
            capture_prompt:       "Press shortcut…".into(),
            conflict_check:       None,
            on_change:            None,
            on_cancel:            None,
            on_unavailable:       None,
            record_physical:      false,
            in_capture:           false,
            last_conflict:        None,
            committed_in_session: false,
            layout_bounds:        Size::zero(),
            cached_content_width: 0.0,
            focus_t:              Cell::new(0.0),
            focus_anim:           Cell::new(None),
        }
    }

    /// Stores an initial shortcut without invoking callbacks or a conflict check.
    ///
    /// This builder only replaces the value; it does not clear an existing conflict
    /// message or reset recording state. Use [`Self::set_value`] to also clear the
    /// last conflict on a mutable editor.
    pub fn with_value(mut self, value: Option<Shortcut>) -> Self {
        self.value = value;
        self
    }

    /// Selects physical-key recording when true; the default is logical recording.
    ///
    /// Physical recording uses checked physical-response admission and the event's
    /// authoritative modifiers. An unavailable physical identity is reported through
    /// [`Self::on_unavailable`], with no fallback to a logical key. Escape, Tab and
    /// bare Backspace retain their existing handling.
    pub fn with_physical_keys(mut self, physical: bool) -> Self {
        self.record_physical = physical;
        self
    }

    /// Replaces the callback for typed recording failures.
    ///
    /// Failure leaves the current value and conflict unchanged and emits no change
    /// callback. The event adapter then requests Capture release; an uncommitted
    /// leave may also invoke [`Self::on_cancel`]. Observed physical interruptions
    /// other than focus loss notify this callback before the existing release path.
    pub fn on_unavailable<F: Fn(KeyRecordingUnavailable) + 'static>(mut self, callback: F) -> Self {
        self.on_unavailable = Some(Box::new(callback));
        self
    }

    /// Replaces the idle text shown when the value is None.
    ///
    /// The default is empty. This builder stores text without requesting layout.
    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Replaces the text shown during a local recording session.
    ///
    /// The default is "Press shortcut…". This builder does not start Capture or
    /// request layout.
    pub fn with_capture_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.capture_prompt = prompt.into();
        self
    }

    /// Replaces the advisory check for a newly recorded shortcut.
    ///
    /// The editor stores the shortcut, runs this check and saves its result before
    /// invoking [`Self::on_change`]. A conflict does not veto the commit. The callback
    /// may inspect caller-owned bindings; the editor itself does not access a registry.
    /// Programmatic value changes and bare Backspace do not run the check.
    pub fn with_conflict_check(mut self, check: impl Fn(Shortcut) -> Option<ConflictInfo> + 'static) -> Self {
        self.conflict_check = Some(Box::new(check));
        self
    }

    /// Replaces the callback for user-driven value changes.
    ///
    /// Receives Some(shortcut) after successful recording and its advisory conflict
    /// check, or None after bare Backspace clears the value and conflict, even if the
    /// value was already empty. The session is marked committed before this callback,
    /// and the adapter requests Capture release after it returns. Programmatic
    /// setters and recording failures do not invoke it.
    pub fn on_change(mut self, callback: impl Fn(Option<Shortcut>) + 'static) -> Self {
        self.on_change = Some(Box::new(callback));
        self
    }

    /// Replaces the notification for leaving an active session without a commit.
    ///
    /// Framework Capture leave or blur invokes this at most once for that local
    /// session, leaving the value unchanged. A successful shortcut commit or clear
    /// suppresses it; an unavailable-key notification does not. Calling
    /// [`Self::cancel`] directly does not invoke this callback.
    pub fn on_cancel(mut self, callback: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Box::new(callback));
        self
    }

    /// Returns a copy of the current shortcut, or None for an empty binding.
    pub fn value(&self) -> Option<Shortcut> {
        self.value
    }

    /// Silently replaces the value and clears the last conflict message.
    ///
    /// Does not run the conflict check or any callback, reset recording or one-shot
    /// state, request layout, or release framework Capture.
    pub fn set_value(&mut self, value: Option<Shortcut>) {
        self.value = value;
        self.last_conflict = None;
    }

    /// Clears only the editor's local recording flag.
    ///
    /// Preserves the value, conflict and committed-session flag. It does not request
    /// framework Capture release, invoke any callback or invalidate layout. Framework
    /// focus, Capture and mount lifetime remain with their existing owners.
    pub fn cancel(&mut self) {
        self.in_capture = false;
    }

    // Local recording transitions; EventContext requests stay in the adapter.

    /// Starts a local one-shot session, preserving the value and conflict.
    fn enter_capture_core(&mut self) {
        self.in_capture = true;
        self.committed_in_session = false;
    }

    /// Ends a local session and notifies an uncommitted leave once.
    ///
    /// Returns whether the local flag changed. Context-facing callers use that
    /// transition to request layout after any host callback effects.
    fn leave_capture_core(&mut self) -> bool {
        let was_in_capture = self.in_capture;
        self.in_capture = false;

        // INV-KBE-ONE-SHOT: notify only an actual uncommitted leave; a commit
        // or clear already delivered its value through on_change.
        if was_in_capture && !self.committed_in_session {
            if let Some(cb) = &self.on_cancel {
                cb();
            }
        }

        was_in_capture
    }

    /// Processes a delivered key using the current framework keyboard mode.
    ///
    /// Mutates local state and invokes callbacks without changing framework Capture.
    /// Release outcomes are handled by the EventContext adapter.
    fn process_key(&mut self, mode: KeyboardAuthorityMode, key: &KeyEvent) -> KeyOutcome {
        // HAL-328 Category K: Navigation keys stay with the framework.
        if mode != KeyboardAuthorityMode::Capture {
            return KeyOutcome::NotConsumed;
        }

        // FORBID-KBE-ESCAPE-OVERRIDE / FORBID-KBE-TAB-OVERRIDE:
        // neither reserved key becomes a recorded value.
        // SPEC-HAL-329 INV-KBE-NO-OVERRIDE-ESCAPE and INV-KBE-NO-OVERRIDE-TAB leave these keys to the framework.
        if matches!(key.key_code, KeyCode::Escape | KeyCode::Tab) {
            return KeyOutcome::NotConsumed;
        }

        // INV-KBE-ONE-SHOT: ignore input outside an active uncommitted session.
        if !self.in_capture || self.committed_in_session {
            return KeyOutcome::Consumed;
        }

        // FORBID-KBE-MODIFIER-ONLY-COMMIT: logical or physical modifier identity
        // cannot commit. The later key's event supplies the modifier snapshot.
        if ModifierTracker::is_modifier(key.key_code) || key.physical_key.is_modifier() {
            return KeyOutcome::Consumed;
        }

        // Repeated Down cannot become a fresh recording intent.
        if key.is_down && key.is_repeat {
            return KeyOutcome::Consumed;
        }

        // INV-KBE-BACKSPACE-CLEARS: only an unmodified Down clears the value.
        // Modified Backspace continues through ordinary shortcut recording.
        if key.key_code == KeyCode::Backspace && key.is_down {
            let no_modifiers_held = key.modifiers == crate::core::event::Modifiers::default();
            if no_modifiers_held {
                // Retain the local-session guard before the clear effects.
                if !self.in_capture {
                    return KeyOutcome::NotConsumed;
                }

                self.value = None;
                self.last_conflict = None;

                // Mark the session before notifying, so ordinary leave cannot
                // also report an uncommitted cancellation.
                self.committed_in_session = true;
                if let Some(cb) = &self.on_change {
                    cb(None);
                }

                return KeyOutcome::ClearAndRelease;
            }
            // Modified Backspace continues to the standard commit path.
        }

        // Up is consumed without recording a shortcut.
        if !key.is_down {
            return KeyOutcome::Consumed;
        }

        // FORBID-KBE-MULTI-COMMIT: retain the active-session check at commit.
        if !self.in_capture {
            return KeyOutcome::NotConsumed;
        }

        // INV-KBE-VERBATIM-COMMIT: use the selected key identity and the
        // authoritative modifier snapshot carried by this event.
        let shortcut = if self.record_physical {
            Shortcut::from_physical_response(Some(key), None).map_err(|reason| match reason {
                crate::core::event::PhysicalBindingUnavailable::UnknownPhysicalKey => KeyRecordingUnavailable::UnknownPhysicalKey,
                other => KeyRecordingUnavailable::PhysicalBinding(other),
            })
        } else if key.key_code == KeyCode::Unknown {
            Err(KeyRecordingUnavailable::UnknownLogicalKey)
        } else {
            Ok(Shortcut::from_key_and_modifiers(key.key_code, key.modifiers))
        };

        let shortcut = match shortcut {
            Ok(shortcut) => shortcut,
            Err(reason) => {
                if let Some(callback) = &self.on_unavailable {
                    callback(reason);
                }

                return KeyOutcome::UnavailableAndRelease;
            }
        };

        // Store the value before the caller-owned advisory conflict check.
        self.value = Some(shortcut);

        // FORBID-KBE-REGISTRY-ACCESS: only the supplied check may inspect a
        // caller's registry; its result cannot veto the recorded value.
        // SPEC-HAL-329 INV-KBE-NO-REGISTRY leaves registry access with the caller-supplied conflict check.
        self.last_conflict = self.conflict_check.as_ref().and_then(|f| f(shortcut));

        // INV-KBE-ONE-SHOT: mark completion before the change callback, so
        // the subsequent framework leave does not also invoke on_cancel.
        self.committed_in_session = true;

        // Notify the caller before the adapter requests Capture release.
        if let Some(cb) = &self.on_change {
            cb(self.value);
        }

        // Framework release is requested by the adapter after callbacks finish.
        KeyOutcome::CommitAndRelease
    }

    /// Runs local key processing, then requests Capture release for terminal outcomes.
    fn handle_key(&mut self, cx: &mut EventContext, key: &KeyEvent) -> bool {
        match self.process_key(cx.keyboard_mode, key) {
            KeyOutcome::NotConsumed => false,
            KeyOutcome::Consumed => true,
            KeyOutcome::CommitAndRelease | KeyOutcome::ClearAndRelease | KeyOutcome::UnavailableAndRelease => {
                cx.release_keyboard_capture();
                true
            }
        }
    }

    /// Chooses the prompt, canonical shortcut display or idle placeholder.
    fn current_display(&self) -> String {
        if self.in_capture {
            self.capture_prompt.clone()
        } else if let Some(shortcut) = self.value {
            // SPEC-HAL-329 INV-KBE-DISPLAY-CANONICAL uses the shared shortcut formatter verbatim.
            shortcut.to_display_string()
        } else {
            self.placeholder.clone()
        }
    }
}

impl Default for KeybindEditor {
    /// Creates the same empty logical-key editor as [`KeybindEditor::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for KeybindEditor {
    /// Exposes this concrete editor for immutable widget downcasting.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Exposes this concrete editor for mutable widget downcasting.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for KeybindEditor {
    /// Measures the active display and uses the theme's text-field height.
    ///
    /// Fills a finite maximum width, otherwise uses measured text plus horizontal
    /// padding, then clamps both dimensions to the supplied constraints. The idle
    /// conflict line does not increase this allocation.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        // Measure the prompt, value or placeholder used by the current local state.
        let font_size = cx.theme.typography.font_size;
        let display = self.current_display();
        let (text_width, _) = cx.theme.ui_body(font_size).measure(cx.text_engine, &display);

        let geom = cx.theme.geometry.text_field;
        let content_width = text_width + 2.0 * geom.padding_x;
        self.cached_content_width = content_width;

        // Prefer the max constraint (field fills its slot); fall back to
        // the content width when the max is unbounded.
        let width = if constraints.max_width.is_finite() { constraints.max_width } else { content_width };
        let width = width.clamp(constraints.min_width, constraints.max_width);
        let height = geom.height.clamp(constraints.min_height, constraints.max_height);
        self.layout_bounds = Size::new(width, height);

        LayoutResult::fit(self.layout_bounds)
    }

    /// Paints the field, direct text, idle conflict and animated focus cue.
    ///
    /// Samples the existing focus animation, snaps each allocated edge, and uses the
    /// current theme's field metrics and border projection. Conflict text is drawn
    /// below the allocation without reserving additional height.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Sample visual animation only; this does not change Capture authority.
        {
            let _allow = crate::core::rect_authority::AllowPaintMutationGuard::enter();

            if let Some(handle) = self.focus_anim.get() {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    self.focus_t.set(value);
                } else {
                    self.focus_anim.set(None);
                }
            }
        }

        let t = cx.theme;
        let geom = t.geometry.text_field;

        // Snap each allocated edge independently to the current physical grid.
        let scale = cx.scale_factor;
        let one_px = cx.one_px();
        let bx = crate::core::math::snap_to_physical(rect.x, scale);
        let by = crate::core::math::snap_to_physical(rect.y, scale);
        let br = crate::core::math::snap_to_physical(rect.x + rect.width, scale);
        let bb = crate::core::math::snap_to_physical(rect.y + rect.height, scale);
        let bw = br - bx;
        let bh = bb - by;
        let snapped = RectF::new(bx, by, bw, bh);

        // Background fill.
        let chrome = t.input_chrome(crate::core::theme::ControlChromeState::Idle);
        cx.scene
            .push_rect(snapped, chrome.chrome.fill.unwrap_or(t.colors.surfaces.content), 2, cx.scene_key);

        // Project focus/Capture onto the same flat field perimeter.
        let (border_color, border_w_logical) = t.control_border(cx.has_focus_cue(), cx.has_capture(), false);
        let edge_thick = if cx.has_focus_cue() { border_w_logical } else { one_px };
        let (top_color, bottom_color) = if cx.has_focus_cue() {
            (border_color, border_color)
        } else {
            (chrome.chrome.border_color, chrome.chrome.border_color)
        };

        cx.scene.push_rect(RectF::new(bx, by, bw, edge_thick), top_color, 3, None);
        cx.scene
            .push_rect(RectF::new(bx, by + edge_thick, edge_thick, bh - 2.0 * edge_thick), top_color, 3, None);
        cx.scene.push_rect(RectF::new(bx, bb - edge_thick, bw, edge_thick), bottom_color, 3, None);
        cx.scene
            .push_rect(RectF::new(br - edge_thick, by + edge_thick, edge_thick, bh - 2.0 * edge_thick), bottom_color, 3, None);

        // Draw the current display directly using the normal baseline policy.
        let display = self.current_display();
        if !display.is_empty() {
            let font_size = t.typography.font_size;
            let font = t.ui_body(font_size);
            let metrics = font.metrics(cx.text_engine);
            let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, t.typography.baseline_offset);
            let text_top_y = baseline_y - metrics.ascent;
            let text_x = rect.x + geom.padding_x;
            let text_color = if self.in_capture { t.colors.typography.muted } else { t.colors.typography.primary };
            let run = font.shape(cx.text_engine, &display);

            cx.text_engine.draw(&run, text_x, text_top_y, text_color, LAYER_CONTENT + 2, cx.scene);
        }

        // Idle advisory text uses a separate line; layout reserves no extra height.
        if !self.in_capture {
            if let Some(conflict) = &self.last_conflict {
                let font_size = t.typography.font_size;
                let font = t.ui_body(font_size);
                let metrics = font.metrics(cx.text_engine);
                let line_y = rect.y + rect.height + metrics.ascent;
                let run = font.shape(cx.text_engine, &conflict.message);

                cx.text_engine
                    .draw(&run, rect.x + geom.padding_x, line_y, t.colors.semantic.warning, LAYER_CONTENT + 2, cx.scene);
            }
        }

        cx.paint_focus_ring(rect, self.focus_t.get(), geom.radius);
    }

    /// Returns the editor's stable retained-widget identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Declares the editor focusable; routing still applies ordinary availability.
    fn focusable(&self) -> bool {
        true
    }

    /// Reports animation demand only while a focus animation handle is retained.
    fn needs_animation(&self) -> bool {
        self.focus_anim.get().is_some()
    }

    /// Handles target-phase keys and primary pointer Down.
    ///
    /// Keys use the current framework keyboard mode. A primary press requests
    /// keyboard Capture through the normal owner; it does not set the local session
    /// directly. Other phases and events remain unconsumed.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // INV-KBE-ONE-SHOT: accept only the routed Target occurrence.
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Key(key_event) => self.handle_key(cx, key_event),
            Event::Pointer(p) if p.kind == PointerEventKind::Down && p.button == Some(PointerButton::Primary) => {
                // HAL-328 pointer entry: request the ordinary Capture transition;
                // on_capture_enter establishes local recording after admission.
                cx.request_keyboard_capture();
                true
            }
            _ => false,
        }
    }

    /// Starts the visual focus transition toward one without changing the value.
    fn on_focus(&mut self, cx: &mut EventContext) {
        // Prepare the focus animation, with the current sample as its starting value.
        let anim = Animation {
            from:     self.focus_t.get(),
            to:       1.0,
            duration: 0.08,
            easing:   Easing::EaseOut,
        };

        if let Some(handle) = cx.start_animation(anim) {
            self.focus_anim.set(Some(handle));
        } else {
            self.focus_t.set(1.0);
            self.focus_anim.set(None);
        }
    }

    /// Ends any local uncommitted session and animates the focus cue toward zero.
    ///
    /// An actual local leave requests layout after its optional cancellation callback.
    /// This notification does not commit a value or request keyboard Capture.
    fn on_blur(&mut self, cx: &mut EventContext) {
        // INV-KBE-EXPLICIT-COMMIT: blur ends local recording without committing.
        // Layout observes the display transition and any host cancellation effect.
        if self.leave_capture_core() {
            cx.invalidate_layout();
        }

        let anim = Animation {
            from:     self.focus_t.get(),
            to:       0.0,
            duration: 0.08,
            easing:   Easing::EaseIn,
        };

        if let Some(handle) = cx.start_animation(anim) {
            self.focus_anim.set(Some(handle));
        } else {
            self.focus_t.set(0.0);
            self.focus_anim.set(None);
        }
    }

    /// Declares ordinary keyboard Capture eligibility.
    fn capture_eligible(&self) -> bool {
        true
    }

    /// Returns the configured logical-versus-physical Capture choice.
    fn physical_keyboard_capture(&self) -> bool {
        self.record_physical
    }

    /// Reports an observed interruption of active, uncommitted physical recording.
    ///
    /// Focus loss is excluded from this notification branch. The callback receives the
    /// reserved-input reason without changing the value or requesting release here;
    /// the existing interruption owner retains its release operation.
    fn on_keyboard_capture_interrupted(&mut self, interruption: &crate::core::event::KeyboardCaptureInterruption, _cx: &mut EventContext) {
        // Notify only the live physical session; focus loss follows normal teardown.
        if self.record_physical
            && self.in_capture
            && !self.committed_in_session
            && interruption.reason != crate::core::event::KeyboardCaptureInterruptionReason::FocusLost
        {
            if let Some(callback) = &self.on_unavailable {
                callback(KeyRecordingUnavailable::PhysicalBinding(crate::core::event::PhysicalBindingUnavailable::Reserved(interruption.reason)));
            }
        }
    }

    /// Declares that the editor does not introduce a focus scope.
    fn defines_focus_scope(&self) -> bool {
        false
    }

    /// Declares Capture entry rather than Button-style keyboard activation.
    fn accepts_keyboard_activation(&self) -> bool {
        false
    }

    /// Starts local recording after framework Capture entry, preserving the value.
    fn on_capture_enter(&mut self, _cx: &mut EventContext) {
        // Reset the one-shot guard and select the prompt without tracking held keys.
        // SPEC-HAL-329 INV-KBE-SOVEREIGNTY begins key recording on the framework's Capture notification.
        self.enter_capture_core();
    }

    /// Ends local recording after Capture leave and requests layout if it changed.
    ///
    /// An uncommitted leave may notify the caller once; completed commits do not
    /// produce a cancellation notification.
    fn on_capture_leave(&mut self, cx: &mut EventContext) {
        // Observe an actual local leave before requesting the host's layout work.
        if self.leave_capture_core() {
            cx.invalidate_layout();
        }
    }

    /// Returns the diagnostic widget type name.
    fn debug_type_name(&self) -> &'static str {
        "KeybindEditor"
    }
}

#[cfg(test)]
mod tests {
    //! SPEC-HAL-329 §5 / §9 / §10 conformance.
    //!
    //! The binding behavioral requirements (§9 invariants, §10 forbidden
    //! behaviors) are verified against the cx-independent state-machine
    //! core (`process_key` / `enter_capture_core` / `leave_capture_core`)
    //! plus the public API (`set_value` / `cancel` / `value` / builders).
    //! `handle_key` is a thin adapter whose only added effect over the
    //! core is `cx.release_keyboard_capture()`, surfaced verbatim as
    //! `KeyOutcome::CommitAndRelease`.

    use super::*;
    use crate::{
        core::event::{KeyCode, KeyEvent, KeyboardAuthorityMode, Modifiers},
        runtime::actions::Shortcut,
    };
    use std::{cell::RefCell, rc::Rc};

    const CAP: KeyboardAuthorityMode = KeyboardAuthorityMode::Capture;
    const NAV: KeyboardAuthorityMode = KeyboardAuthorityMode::Navigation;

    fn kd(code: KeyCode) -> KeyEvent {
        KeyEvent {
            key_code: code,

            physical_key: crate::core::event::PhysicalKeyCode::Unknown,
            is_down:      true,
            is_repeat:    false,
            modifiers:    Modifiers::default(),
            text:         None,
        }
    }

    fn ku(code: KeyCode) -> KeyEvent {
        KeyEvent {
            key_code: code,

            physical_key: crate::core::event::PhysicalKeyCode::Unknown,
            is_down:      false,
            is_repeat:    false,
            modifiers:    Modifiers::default(),
            text:         None,
        }
    }

    fn sc(key: KeyCode, ctrl: bool, alt: bool, shift: bool, meta: bool) -> Shortcut {
        Shortcut {
            key: key.into(),
            ctrl,
            alt,
            shift,
            meta,
        }
    }

    #[test]
    fn physical_keyboard_editor_reports_reserved_without_committing() {
        use crate::{
            core::{
                app::{AppContext, AppRoot, dispatch_session_input_to_app_root},
                event::{
                    InteractionDomainId, InteractionDomainState, KeyState, KeyboardCaptureInterruptionReason, PhysicalBindingUnavailable, PhysicalKeyCode,
                    RawInputEvent, WindowId,
                },
                event_router::EventRouter,
                input_fusion::InputFusion,
                theme::Theme,
                widget_tree::WidgetTree,
            },
            platform::font_manager_text_engine::FontManagerTextEngine,
        };
        use std::cell::Cell;
        let unavailable = Rc::new(RefCell::new(Vec::new()));
        let report = Rc::clone(&unavailable);
        let cancelled = Rc::new(Cell::new(0));
        let cancellations = Rc::clone(&cancelled);
        let (editor, log) = editor_with_log();
        let original = Shortcut::key_only(KeyCode::Character('p'));
        let editor = editor
            .with_value(Some(original))
            .with_physical_keys(true)
            .on_unavailable(move |reason| report.borrow_mut().push(reason))
            .on_cancel(move || cancellations.set(cancellations.get() + 1));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(editor), None, 0);
        let owner = tree.widget_id_for_node(root).unwrap();
        let mut app = AppRoot::new(AppContext::new(Theme::dark()), root);
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        let mut text = FontManagerTextEngine::new();
        router.request_focus_for_widget(&mut tree, owner, &mut state);
        assert!(router.handle_engine_action(&mut tree, crate::runtime::actions::ActionId::ENTER_WIDGET, Some(root), &mut state, &mut text, None,));
        let mut fusion = InputFusion::new();
        let mut events = Vec::new();
        fusion.process_raw_with_gesture_sessions(
            RawInputEvent::Key {
                window_id:    WindowId::PRIMARY,
                time:         std::time::Instant::now(),
                key_code:     KeyCode::F12,
                physical_key: PhysicalKeyCode::F12,
                reservation:  None,
                state:        KeyState::Down,
                repeat:       false,
                modifiers:    Modifiers::default(),
            },
            InteractionDomainId::PRIMARY,
            &mut state.gesture_registry,
            &tree,
            None,
            &mut events,
        );
        fusion.flush_with_gesture_sessions(&mut events);
        assert_eq!(events.len(), 1);
        assert!(dispatch_session_input_to_app_root(&mut app, &mut tree, &mut router, &mut state, &events[0], &mut text,));
        assert_eq!(state.keyboard_mode, NAV);
        assert!(EventRouter::physical_keyboard_capture_owner(&tree, &state).is_none());
        assert_eq!(state.focus_manager.focused(), Some(owner));
        assert_eq!(
            unavailable.borrow().as_slice(),
            &[KeyRecordingUnavailable::PhysicalBinding(PhysicalBindingUnavailable::Reserved(
                KeyboardCaptureInterruptionReason::AppConsumed,
            )),]
        );
        assert_eq!(cancelled.get(), 1);
        assert!(log.borrow().is_empty());
        assert_eq!(tree.node(root).unwrap().widget.as_any().downcast_ref::<KeybindEditor>().unwrap().value(), Some(original));
        assert!(router.handle_engine_action(&mut tree, crate::runtime::actions::ActionId::ENTER_WIDGET, Some(root), &mut state, &mut text, None,));
        events.clear();
        fusion.process_raw_with_gesture_sessions(
            RawInputEvent::Key {
                window_id:    WindowId::PRIMARY,
                time:         std::time::Instant::now(),
                key_code:     KeyCode::F9,
                physical_key: PhysicalKeyCode::F9,
                reservation:  None,
                state:        KeyState::Down,
                repeat:       false,
                modifiers:    Modifiers::default(),
            },
            InteractionDomainId::PRIMARY,
            &mut state.gesture_registry,
            &tree,
            None,
            &mut events,
        );
        fusion.flush_with_gesture_sessions(&mut events);
        assert_eq!(events.len(), 1);
        assert!(!dispatch_session_input_to_app_root(&mut app, &mut tree, &mut router, &mut state, &events[0], &mut text,));
        router.route_session_input_event(&mut tree, events.remove(0), Some(root), &mut text, None, &mut state, &mut app.context.registry.binding_registry);
        assert_eq!(state.keyboard_mode, NAV);
        assert!(EventRouter::physical_keyboard_capture_owner(&tree, &state).is_none());
        assert_eq!(state.focus_manager.focused(), Some(owner));
        assert_eq!(unavailable.borrow().len(), 2);
        assert_eq!(
            unavailable.borrow()[1],
            KeyRecordingUnavailable::PhysicalBinding(PhysicalBindingUnavailable::Reserved(KeyboardCaptureInterruptionReason::AppConsumed,)),
        );
        assert_eq!(cancelled.get(), 2);
        assert!(log.borrow().is_empty());
        assert_eq!(tree.node(root).unwrap().widget.as_any().downcast_ref::<KeybindEditor>().unwrap().value(), Some(original),);
    }

    #[test]
    fn physical_keyboard_editor_records_position_and_authoritative_snapshot() {
        use crate::core::event::{BindingKey, PhysicalKeyCode};
        let (editor, log) = editor_with_log();
        let mut editor = editor.with_physical_keys(true);
        editor.enter_capture_core();
        let event = KeyEvent {
            key_code: KeyCode::Character('ф'),
            physical_key: PhysicalKeyCode::KeyA,
            modifiers: Modifiers {
                ctrl:  true,
                meta:  true,
                shift: true,
                alt:   false,
            },
            ..kd(KeyCode::Character('ф'))
        };
        assert_eq!(editor.process_key(CAP, &event), KeyOutcome::CommitAndRelease);
        let recorded = editor.value().unwrap();
        assert_eq!(recorded.key, BindingKey::Physical(PhysicalKeyCode::KeyA));
        assert!(recorded.ctrl && recorded.meta && recorded.shift && !recorded.alt);
        assert_eq!(log.borrow().as_slice(), &[Some(recorded)]);
        // A deferred mode transition cannot permit a second commit.
        assert_eq!(editor.process_key(CAP, &event), KeyOutcome::Consumed);
        assert_eq!(log.borrow().len(), 1);
        editor.leave_capture_core();
        assert_eq!(editor.value(), Some(recorded));
    }

    #[test]
    fn physical_keyboard_editor_rejects_unknown_and_repeat_without_a_value() {
        use crate::core::event::PhysicalKeyCode;
        let unavailable = Rc::new(RefCell::new(Vec::new()));
        let report = Rc::clone(&unavailable);
        let (editor, log) = editor_with_log();
        let mut editor = editor.with_physical_keys(true).on_unavailable(move |reason| report.borrow_mut().push(reason));
        editor.enter_capture_core();
        let mut event = kd(KeyCode::Character('a'));
        event.physical_key = PhysicalKeyCode::KeyA;
        event.is_repeat = true;
        assert_eq!(editor.process_key(CAP, &event), KeyOutcome::Consumed);
        event.is_repeat = false;
        event.physical_key = PhysicalKeyCode::ShiftRight;
        assert_eq!(editor.process_key(CAP, &event), KeyOutcome::Consumed);
        event.physical_key = PhysicalKeyCode::Unknown;
        assert_eq!(editor.process_key(CAP, &event), KeyOutcome::UnavailableAndRelease);
        assert_eq!(unavailable.borrow().as_slice(), &[KeyRecordingUnavailable::UnknownPhysicalKey]);
        assert!(editor.value().is_none());
        assert!(log.borrow().is_empty());
    }

    type Log = Rc<RefCell<Vec<Option<Shortcut>>>>;

    fn editor_with_log() -> (KeybindEditor, Log) {
        let log: Log = Rc::new(RefCell::new(Vec::new()));
        let l = log.clone();
        let e = KeybindEditor::new().on_change(move |v| l.borrow_mut().push(v));
        (e, log)
    }

    // 1. INV-KBE-ONE-SHOT: exactly one commit per capture session.
    #[test]
    fn inv_kbe_one_shot_single_commit_per_session() {
        let (mut e, log) = editor_with_log();
        e.enter_capture_core();
        let out = e.process_key(CAP, &kd(KeyCode::Character('s')));
        assert_eq!(out, KeyOutcome::CommitAndRelease);
        assert_eq!(e.value(), Some(sc(KeyCode::Character('s'), false, false, false, false)));
        assert_eq!(log.borrow().len(), 1);
        assert_eq!(log.borrow()[0], Some(sc(KeyCode::Character('s'), false, false, false, false)));

        // Framework releases capture after CommitAndRelease; the next key
        // arrives in Navigation mode and must not re-commit.
        e.leave_capture_core();
        let out2 = e.process_key(NAV, &kd(KeyCode::Character('x')));
        assert_eq!(out2, KeyOutcome::NotConsumed);
        assert_eq!(log.borrow().len(), 1);
        assert_eq!(e.value(), Some(sc(KeyCode::Character('s'), false, false, false, false)));
    }

    // 2. INV-KBE-NO-OVERRIDE-ESCAPE: Escape does not commit; value intact.
    #[test]
    fn inv_kbe_no_override_escape_does_not_commit() {
        let initial = sc(KeyCode::F1, false, false, false, false);
        let (mut e, log) = editor_with_log();
        e.set_value(Some(initial));
        e.enter_capture_core();
        let out = e.process_key(CAP, &kd(KeyCode::Escape));
        assert_eq!(out, KeyOutcome::NotConsumed);
        // Framework unconditionally releases on Escape (SPEC-HAL-328 §3.2).
        e.leave_capture_core();
        assert_eq!(e.value(), Some(initial));
        assert_eq!(log.borrow().len(), 0);
    }

    // 3. INV-KBE-NO-OVERRIDE-TAB: Tab does not commit; value intact.
    #[test]
    fn inv_kbe_no_override_tab_does_not_commit() {
        let initial = sc(KeyCode::F1, false, false, false, false);
        let (mut e, log) = editor_with_log();
        e.set_value(Some(initial));
        e.enter_capture_core();
        let out = e.process_key(CAP, &kd(KeyCode::Tab));
        assert_eq!(out, KeyOutcome::NotConsumed);
        // Framework's release_and_next runs (SPEC-HAL-328 §3.7).
        e.leave_capture_core();
        assert_eq!(e.value(), Some(initial));
        assert_eq!(log.borrow().len(), 0);
    }

    // 4. INV-KBE-VERBATIM-COMMIT: key + authoritative modifiers, verbatim.
    #[test]
    fn inv_kbe_verbatim_commit_modifier_combination() {
        let (mut e, _log) = editor_with_log();
        e.enter_capture_core();
        assert_eq!(e.process_key(CAP, &kd(KeyCode::Control)), KeyOutcome::Consumed);
        assert_eq!(e.process_key(CAP, &kd(KeyCode::Shift)), KeyOutcome::Consumed);
        assert_eq!(
            e.process_key(
                CAP,
                &KeyEvent {
                    modifiers: Modifiers {
                        ctrl: true,
                        shift: true,
                        ..Modifiers::default()
                    },
                    ..kd(KeyCode::Character('s'))
                }
            ),
            KeyOutcome::CommitAndRelease
        );
        assert_eq!(e.value(), Some(sc(KeyCode::Character('s'), true, false, true, false)));
    }

    // 5. INV-KBE-EXPLICIT-COMMIT: set_value does not fire on_change.
    #[test]
    fn inv_kbe_explicit_commit_set_value_does_not_fire_on_change() {
        let (mut e, log) = editor_with_log();
        let s = sc(KeyCode::Character('q'), true, false, false, false);
        e.set_value(Some(s));
        assert_eq!(e.value(), Some(s));
        assert_eq!(log.borrow().len(), 0);
    }

    // 6. INV-KBE-EXPLICIT-COMMIT: cancel does not fire on_change.
    #[test]
    fn inv_kbe_explicit_commit_cancel_does_not_fire_on_change() {
        let initial = sc(KeyCode::Enter, false, false, false, false);
        let (mut e, log) = editor_with_log();
        e.set_value(Some(initial));
        e.enter_capture_core();
        e.cancel();
        assert!(!e.in_capture);
        assert_eq!(e.value(), Some(initial));
        assert_eq!(log.borrow().len(), 0);
    }

    // 7. FORBID-KBE-MODIFIER-ONLY-COMMIT: modifier down/up never commits.
    #[test]
    fn forbid_kbe_modifier_only_commit() {
        let (mut e, log) = editor_with_log();
        e.enter_capture_core();
        assert_eq!(e.process_key(CAP, &kd(KeyCode::Control)), KeyOutcome::Consumed);
        assert_eq!(e.process_key(CAP, &ku(KeyCode::Control)), KeyOutcome::Consumed);
        assert_eq!(e.value(), None);
        assert_eq!(log.borrow().len(), 0);
        assert!(e.in_capture);
    }

    // 8. FORBID-KBE-NORMALIZATION: letter case preserved, no aliasing.
    #[test]
    fn forbid_kbe_normalization_letter_case_preserved() {
        let (mut e, _log) = editor_with_log();
        e.enter_capture_core();
        assert_eq!(e.process_key(CAP, &kd(KeyCode::Shift)), KeyOutcome::Consumed);
        let out = e.process_key(
            CAP,
            &KeyEvent {
                modifiers: Modifiers {
                    shift: true,
                    ..Modifiers::default()
                },
                ..kd(KeyCode::Character('A'))
            },
        );
        assert_eq!(out, KeyOutcome::CommitAndRelease);
        assert_eq!(e.value(), Some(sc(KeyCode::Character('A'), false, false, true, false)));
        match e.value().unwrap().key {
            crate::core::event::BindingKey::Logical(KeyCode::Character(c)) => assert_eq!(c, 'A'),
            other => panic!("expected verbatim Character('A'), got {:?}", other),
        }
    }

    // 9. INV-KBE-DISPLAY-CANONICAL: display via to_display_string().
    #[test]
    fn display_canonical_uses_shortcut_to_display_string() {
        let shortcut = Shortcut::ctrl_shift(KeyCode::Character('s'));
        let e = KeybindEditor::new().with_value(Some(shortcut));
        assert_eq!(e.current_display(), shortcut.to_display_string());
    }

    // 10. SPEC-HAL-329 §6.4: conflict_check invoked after commit.
    #[test]
    fn conflict_check_invoked_after_commit() {
        let mut e =
            KeybindEditor::new().with_conflict_check(|s| if s.key == KeyCode::Character('s') { Some(ConflictInfo { message: "X".into() }) } else { None });
        e.enter_capture_core();
        let out = e.process_key(CAP, &kd(KeyCode::Character('s')));
        assert_eq!(out, KeyOutcome::CommitAndRelease);
        assert_eq!(e.last_conflict.as_ref().map(|c| c.message.as_str()), Some("X"));
        // set_value clears the conflict (value changed programmatically).
        e.set_value(None);
        assert!(e.last_conflict.is_none());
    }

    // 11. INV-KBE-BACKSPACE-CLEARS: Backspace alone (no modifiers held)
    // clears value to None and fires on_change(None).
    #[test]
    fn inv_kbe_backspace_clears_no_modifiers() {
        let initial = sc(KeyCode::F1, false, false, false, false);
        let (mut e, log) = editor_with_log();
        e.set_value(Some(initial));
        // Pre-set a conflict to verify it is cleared.
        e.last_conflict = Some(ConflictInfo { message: "stale".into() });
        e.enter_capture_core();
        let out = e.process_key(CAP, &kd(KeyCode::Backspace));
        assert_eq!(out, KeyOutcome::ClearAndRelease);
        assert_eq!(e.value(), None);
        assert!(e.last_conflict.is_none());
        assert_eq!(log.borrow().len(), 1);
        assert_eq!(log.borrow()[0], None);
    }

    // 12. Backspace with at least one modifier held is captured as a normal
    // binding (commit path, not clear path).
    #[test]
    fn backspace_with_modifier_commits_normally() {
        let (mut e, log) = editor_with_log();
        e.enter_capture_core();
        assert_eq!(e.process_key(CAP, &kd(KeyCode::Control)), KeyOutcome::Consumed);
        let out = e.process_key(
            CAP,
            &KeyEvent {
                modifiers: Modifiers {
                    ctrl: true,
                    ..Modifiers::default()
                },
                ..kd(KeyCode::Backspace)
            },
        );
        assert_eq!(out, KeyOutcome::CommitAndRelease);
        assert_eq!(e.value(), Some(sc(KeyCode::Backspace, true, false, false, false)));
        assert_eq!(log.borrow().len(), 1);
        assert_eq!(log.borrow()[0], Some(sc(KeyCode::Backspace, true, false, false, false)));
    }

    // 13. Backspace Key Up alone (no Key Down precedent in this capture)
    // is observed but ignored — clear fires on Key Down only.
    #[test]
    fn backspace_keyup_alone_ignored() {
        let (mut e, log) = editor_with_log();
        e.enter_capture_core();
        let out = e.process_key(CAP, &ku(KeyCode::Backspace));
        assert_eq!(out, KeyOutcome::Consumed);
        assert_eq!(e.value(), None);
        assert_eq!(log.borrow().len(), 0);
        assert!(e.in_capture);
    }

    #[test]
    fn on_cancel_fires_on_capture_leave_without_commit() {
        // Escape path: framework released capture without a commit. The
        // widget's leave_capture_core must fire on_cancel.
        let count = Rc::new(RefCell::new(0u32));
        let count_clone = count.clone();
        let mut editor = KeybindEditor::new().on_cancel(move || {
            *count_clone.borrow_mut() += 1;
        });
        editor.enter_capture_core();
        let did_transition = editor.leave_capture_core();
        assert!(did_transition, "leave_capture_core must report transition true");
        assert_eq!(*count.borrow(), 1);
    }

    #[test]
    fn on_cancel_does_not_fire_after_key_commit() {
        // Commit path: process_key set committed_in_session=true before
        // firing on_change. Subsequent leave_capture_core must suppress
        // on_cancel. on_change and on_cancel are mutually exclusive
        // per session.
        let count = Rc::new(RefCell::new(0u32));
        let count_clone = count.clone();
        let mut editor = KeybindEditor::new().on_cancel(move || {
            *count_clone.borrow_mut() += 1;
        });
        editor.enter_capture_core();
        let _outcome = editor.process_key(CAP, &kd(KeyCode::Character('a')));
        let did_transition = editor.leave_capture_core();
        assert!(did_transition, "leave_capture_core must report transition true after commit");
        assert_eq!(*count.borrow(), 0);
    }

    #[test]
    fn on_cancel_does_not_fire_after_backspace_clear() {
        // Backspace-clear path also sets committed_in_session=true. The
        // host received on_change(None); on_cancel must not also fire.
        let count = Rc::new(RefCell::new(0u32));
        let count_clone = count.clone();
        let mut editor = KeybindEditor::new()
            .with_value(Some(sc(KeyCode::Character('q'), true, false, false, false)))
            .on_cancel(move || {
                *count_clone.borrow_mut() += 1;
            });
        editor.enter_capture_core();
        let _outcome = editor.process_key(CAP, &kd(KeyCode::Backspace));
        let did_transition = editor.leave_capture_core();
        assert!(did_transition, "leave_capture_core must report transition true after clear");
        assert_eq!(*count.borrow(), 0);
    }

    #[test]
    fn on_cancel_does_not_fire_without_prior_enter() {
        // Idempotent guard: leave_capture_core called when in_capture is
        // already false (no prior enter, or already left) is a no-op.
        let count = Rc::new(RefCell::new(0u32));
        let count_clone = count.clone();
        let mut editor = KeybindEditor::new().on_cancel(move || {
            *count_clone.borrow_mut() += 1;
        });
        // No prior enter — in_capture is false. No transition.
        assert!(!editor.leave_capture_core(), "no prior enter: no transition");
        assert_eq!(*count.borrow(), 0);
        // Real transition: enter then leave.
        editor.enter_capture_core();
        assert!(
            editor.leave_capture_core(),
            "real enter→leave is a transitio
        n"
        );
        assert_eq!(*count.borrow(), 1);
        // Second leave after already-left: no transition.
        assert!(!editor.leave_capture_core(), "already-left: no transition");
        assert_eq!(*count.borrow(), 1);
    }

    #[test]
    fn leave_capture_core_reports_transition_after_commit() {
        // After a key commit, committed_in_session=true and on_cancel
        // is suppressed — but the transition still happened and must
        // be reported as true so the host can invalidate layout.
        let count_cancel = Rc::new(RefCell::new(0u32));
        let count_cancel_clone = count_cancel.clone();
        let mut editor = KeybindEditor::new().on_cancel(move || {
            *count_cancel_clone.borrow_mut() += 1;
        });
        editor.enter_capture_core();
        let _outcome = editor.process_key(CAP, &kd(KeyCode::Character('a')));
        let did_transition = editor.leave_capture_core();
        assert!(did_transition);
        assert_eq!(*count_cancel.borrow(), 0);
    }
}
