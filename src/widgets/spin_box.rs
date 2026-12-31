//! Discrete `i64` editing through step controls and a stable tree-owned text editor.
//!
//! [`SpinBox`] keeps a local value projection; the application remains the numeric
//! authority. Programmatic builders and [`SpinBox::set_value`] refresh that
//! projection without emitting user changes. Actual user value changes reach
//! the callback and optional [`ChangeWriter`] binding, whose `f32` channel may
//! lose integer precision.
//!
//! [`SpinBoxDomain`] stores optional bounds and a verbatim step. The reducer
//! uses saturating arithmetic, then applies the lower bound before the upper
//! bound. Direct editing delegates text state to the framework's existing
//! TextField; successful parsing, explicit commit and cancellation stay with
//! the SpinBox host. Numeric values are never animated or debounced here.
//!
//! SPEC-HAL-212 governs the control. SPEC-HAL-101 owns the shared text editor,
//! and SPEC-HAL-208 owns its optional noninteractive label.

use std::cell::Cell;

use crate::{
    core::{
        animation::{Animation, Easing, TransitionHandle},
        composite_text_edit::{CompositeEditOperation, CompositeEditReply, CompositeEditorId},
        event::{Event, EventPhase, KeyCode, KeyboardAuthorityMode, PointerButton, PointerEventKind, PointerType},
        layout::{Constraints, LayoutResult},
        math::{Point, RectF, Size, snap_to_physical},
        paint::{Color, LAYER_CONTENT, RoundedCorners, ZIndex},
        paragraph::TextAlign,
        text_engine::compute_control_text_baseline_y,
        theme::{ControlChromeCategory, ControlChromeState, ControlValidationState},
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::form_binder::{BindingKey, ChangeWriter},
    utils::id::WidgetInternalId,
    widgets::{
        composite_edit_host::{CompositeEditorFilter, CompositeEditorSeed, CompositeEditorState, CompositeHostContinuation, CompositeHostStep},
        slider::NumericHover,
    },
};

const SPIN_BOX_TEXT_LAYER: ZIndex = LAYER_CONTENT + 5;

pub(super) mod visual;

// Local state and semantic events share the explicitly supplied integer domain.

/// Local numeric projection and interaction flags consumed by [`reduce_spin_box`].
///
/// The application retains value authority. Reading [`SpinBox::state`] does not
/// commit a text draft or synchronize an application model.
#[derive(Clone, Debug, PartialEq)]
pub struct SpinBoxState {
    /// Current host scalar, distinct from an uncommitted text-editor draft.
    pub value: i64,

    /// Whether semantic events are rejected, including focus changes.
    pub disabled: bool,

    /// Host focus flag; changing focus alone emits no numeric value.
    pub focused: bool,
}

/// Numeric-step and focus operations accepted by [`reduce_spin_box`].
///
/// Direct text editing and its commit/cancel callbacks use the widget's
/// qualified editor path rather than adding events to this set.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SpinBoxEvent {
    /// Saturating-add the declared step, then apply the domain bounds.
    Increment,

    /// Saturating-subtract the declared step, then apply the domain bounds.
    Decrement,

    /// Set the host focus flag without changing its scalar.
    FocusGain,

    /// Clear the host focus flag without changing its scalar.
    FocusLoss,
}

/// Raw integer bounds and step used by [`reduce_spin_box`].
///
/// Bounds and step are not validated. Constraining applies `min` first and
/// `max` second, including when those bounds are reversed. Zero or negative
/// steps are stored and used verbatim; they are not normalized.
#[derive(Copy, Clone, Debug)]
pub struct SpinBoxDomain {
    /// Optional inclusive lower bound, applied before [`Self::max`].
    pub min: Option<i64>,

    /// Optional inclusive upper bound, applied after [`Self::min`].
    pub max: Option<i64>,

    /// Operand for saturating addition or subtraction, without a positivity check.
    pub step: i64,
}

impl SpinBoxDomain {
    /// Apply the lower bound, then the upper bound, without validating their order.
    fn constrain(&self, value: i64) -> i64 {
        let mut v = value;

        // INV-B3: Apply the configured lower bound first.
        if let Some(min) = self.min {
            if v < min {
                v = min;
            }
        }

        // INV-B3: Apply the configured upper bound after the lower clamp.
        if let Some(max) = self.max {
            if v > max {
                v = max;
            }
        }

        v
    }
}

/// Apply one semantic event to caller-supplied state and domain.
///
/// Step events use saturating integer arithmetic followed by the domain's
/// min-then-max clamp. Returns the new scalar only when it differs from the old
/// one. Focus events update the focus flag and return `None`; disabled state
/// rejects every event without mutation.
///
/// This function invokes no callbacks, writes no binding and schedules no UI
/// work. The widget handles changed-value callbacks and binding emission separately.
pub fn reduce_spin_box(state: &mut SpinBoxState, event: SpinBoxEvent, domain: &SpinBoxDomain) -> Option<i64> {
    // INV-F1: Disabled is absolute — no emission, no value change.
    // SPEC-HAL-212 INV-F1 rejects disabled events before state updates or value emission.
    if state.disabled {
        return None;
    }

    match event {
        // INV-C2: Exactly-once per action.
        SpinBoxEvent::Increment => {
            let new_value = domain.constrain(state.value.saturating_add(domain.step));

            if new_value != state.value {
                state.value = new_value;
                Some(new_value)
            } else {
                None
            }
        }
        SpinBoxEvent::Decrement => {
            let new_value = domain.constrain(state.value.saturating_sub(domain.step));

            if new_value != state.value {
                state.value = new_value;
                Some(new_value)
            } else {
                None
            }
        }
        // INV-F2: Focus does not change value.
        SpinBoxEvent::FocusGain => {
            state.focused = true;
            None
        }
        SpinBoxEvent::FocusLoss => {
            state.focused = false;
            None
        }
    }
}

// INV-D1: Hit testing distinguishes the two step buttons from the numeric region.

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum HitRegion {
    Decrement,
    Value,
    Increment,
}

/// Local logical geometry published together by the SpinBox layout owner.
#[derive(Default)]
pub(crate) struct SpinBoxLayout {
    width:            f32,
    control:          RectF,
    value:            RectF,
    unit:             RectF,
    increment:        RectF,
    decrement:        RectF,
    trailing_stepper: bool,
}

impl SpinBoxLayout {
    fn hit_region(&self, x: f32, y: f32) -> Option<HitRegion> {
        let hits = |region: RectF| region.height > 0.0 && x >= region.x && x < region.right() && y >= region.y && y <= region.bottom();
        // The shared midpoint belongs to Decrement (SPEC-HAL-212).
        if hits(self.decrement) {
            Some(HitRegion::Decrement)
        } else if hits(self.increment) {
            Some(HitRegion::Increment)
        } else if hits(self.value) {
            Some(HitRegion::Value)
        } else {
            None
        }
    }
}

/// Integer editor with decrement, numeric-value and increment regions.
///
/// [`Self::new`] and `Default` start at zero with step one, no bounds, no label
/// and no binding or callbacks. Value/domain builders and [`Self::set_value`]
/// update the local scalar and display cache without emitting a user change.
/// The application remains authoritative and explicitly supplies later values.
///
/// An accepted step press applies one step. Focused Up/Down input steps only
/// in Capture while the host is not directly editing; modifiers do not alter
/// the step, and the widget adds no timed repeat or acceleration. A value-region
/// double-click or ordinary Capture entry activates its stable tree-owned
/// integer TextField. Enter commits successfully parsed text; Escape restores
/// the edit-start value and invokes the explicit cancel callback.
///
/// Actual scalar changes invoke [`Self::on_value_changed`] before the optional
/// binding write. That write casts the `i64` to `f32` and may lose precision.
/// A successful text commit also invokes [`Self::set_on_commit`], even when
/// the scalar is unchanged. The optional owned label is noninteractive.
pub struct SpinBox {
    /// Stable host identity, independent of the tree-owned editor identity.
    id: WidgetInternalId,

    /// Local numeric projection and host interaction flags.
    state: SpinBoxState,

    /// Explicit unvalidated bounds and step for host numeric operations.
    domain: SpinBoxDomain,

    /// SPEC-HAL-208: owned, noninteractive caption outside the numeric control.
    label: Option<String>,

    /// Authored display content inside the numeric body, never editor text.
    unit: Option<String>,

    /// Decimal host display cache, rewritten on host value projection changes.
    value_text: String,

    /// Actual changed-value notification, preceding the optional binding write.
    on_value_changed: Option<Box<dyn FnMut(i64)>>,

    /// Interned application key and writer; emission uses the existing f32 channel.
    binding: Option<(BindingKey, ChangeWriter)>,

    /// SPEC-PM-009 keeps the value and both step targets in the layout owner.
    regions: SpinBoxLayout,

    /// Layout-observed input font size for event-time operations.
    cached_font_size: f32,

    /// Layout-observed TextField horizontal padding.
    cached_text_field_padding_x: f32,

    /// Enrolled button press, retained until release or owner cancellation.
    pressed_region: Option<HitRegion>,

    /// Current engine-projected hover amount; never a numeric value transition.
    hover: NumericHover,

    /// The pointer's current step target and the last target during fade out.
    hovered_step:      Option<HitRegion>,
    last_hovered_step: Option<HitRegion>,

    /// Host hover fact used by the integrated appearance.
    cell_hovered: bool,

    /// Current engine-projected focus amount.
    focus_t: Cell<f32>,

    /// Existing engine-owned focus transition, when one was admitted.
    focus_anim: Cell<Option<TransitionHandle>>,

    /// Tree-owned editor relation and source-qualified draft observation.
    editing_field: CompositeEditorState,

    /// Whether the host delegates direct text editing to that editor.
    editing: bool,

    /// Numeric value restored by internal edit cancellation.
    edit_start_value: i64,

    /// Successful parsed-edit notification, including unchanged-value commits.
    /// Step operations do not invoke this callback.
    on_commit: Option<Box<dyn Fn(i64)>>,

    /// Explicit Escape cancellation only; blur, Capture exit and step cleanup
    /// restore/retire editing without reporting that user cancel intent.
    on_cancel: Option<Box<dyn Fn()>>,
}

/// Closed host resumptions after the engine resolves a qualified editor operation.
pub(crate) enum CompositeSpinContinuation {
    Entry,
    Input,
    Commit { release: bool },
    Retire,
}

impl SpinBox {
    pub(crate) fn cell_editor_visual_facts(&self) -> crate::core::appearance::CellEditorVisualFacts {
        crate::core::appearance::CellEditorVisualFacts {
            disabled: self.state.disabled,
            hovered:  self.cell_hovered,
        }
    }

    /// Select the shared finite text/caret presentation before mounting.
    ///
    /// The real integer editor follows the host's layout alignment. This choice
    /// retains the existing numeric-value and text-motion contracts.
    ///
    /// # Panics
    ///
    /// Panics if the tree-owned editor relation has already been bound.
    pub fn with_smooth_caret_prototype(mut self, enabled: bool) -> Self {
        self.editing_field
            .set_initial_motion(enabled)
            .expect("composite presentation is a construction property");
        self
    }

    pub(crate) fn composite_seed(&self) -> CompositeEditorSeed {
        let mut seed = self.editing_field.construction_seed();
        seed.text = self.value_text.clone();
        seed.stepper_align = Some(TextAlign::Right);
        if self.unit.is_some() {
            seed.align = TextAlign::Right;
        }
        seed.palette = crate::widgets::composite_edit_host::CompositeEditorPalette::InputChrome;
        seed
    }

    pub(crate) fn composite_id(&self) -> Option<&CompositeEditorId> {
        self.editing_field.id.as_ref()
    }

    pub(crate) fn composite_bind(&mut self, id: CompositeEditorId, child: NodeId) -> bool {
        self.editing_field.bind(id, child)
    }

    pub(crate) fn composite_active(&self) -> bool {
        self.editing && !self.state.disabled
    }

    pub(crate) fn composite_visible(&self) -> bool {
        self.composite_active()
    }

    pub(crate) fn composite_policy(&self) -> crate::core::text_edit_policy::TextEditPolicy {
        crate::core::text_edit_policy::TextEditPolicy {
            enabled:   !self.state.disabled,
            read_only: false,
        }
    }

    pub(crate) fn composite_observe(&mut self, reply: &CompositeEditReply) -> bool {
        self.editing_field.absorb(reply)
    }

    fn forward_edit(&self, cx: &mut EventContext) -> bool {
        cx.request_composite_edit(CompositeEditOperation::ForwardCurrentInput, CompositeHostContinuation::Spin(CompositeSpinContinuation::Input))
            .is_ok()
    }

    /// Delegate an admitted browser draft action to the same active resident
    /// editor and consume its reply through ordinary SpinBox input settlement.
    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn handle_browser_text(&self, cx: &mut EventContext, action: crate::core::event_router::browser_text::BrowserTextAction) -> bool {
        self.composite_active()
            && cx
                .request_composite_edit(CompositeEditOperation::BrowserText(action), CompositeHostContinuation::Spin(CompositeSpinContinuation::Input))
                .is_ok()
    }

    pub(crate) fn resume_composite(&mut self, cx: &mut EventContext, continuation: CompositeSpinContinuation, reply: CompositeEditReply) -> CompositeHostStep {
        // Retirement completes without reopening input on the host.
        if matches!(continuation, CompositeSpinContinuation::Retire) {
            return CompositeHostStep::Done { handled: true };
        }

        // Disabled hosts cannot resume an input operation.
        if self.state.disabled {
            return CompositeHostStep::Done { handled: false };
        }

        // Continue only from an applied observation of this concrete editor.
        if !self.editing_field.absorb(&reply) {
            if matches!(continuation, CompositeSpinContinuation::Entry) {
                self.editing = false;
            }

            return CompositeHostStep::Done { handled: reply.handled };
        }

        match continuation {
            CompositeSpinContinuation::Commit { release } => {
                let text = self.editing_field.text().to_owned();

                self.commit_edit_text(&text);
                if release {
                    cx.release_keyboard_capture();
                }
                cx.invalidate_layout();

                CompositeHostStep::Done { handled: true }
            }
            CompositeSpinContinuation::Entry => CompositeHostStep::Done { handled: true },
            CompositeSpinContinuation::Input => CompositeHostStep::Done { handled: reply.handled },
            CompositeSpinContinuation::Retire => unreachable!(),
        }
    }

    /// Create an enabled, unfocused editor at zero with step one and no bounds.
    ///
    /// No label, binding or callbacks are installed. The stable tree-owned
    /// integer editor is configured for centered text. `Default` uses this path.
    pub fn new() -> Self {
        let mut s = Self {
            id:                          WidgetInternalId::new(),
            state:                       SpinBoxState {
                value:    0,
                disabled: false,
                focused:  false,
            },
            domain:                      SpinBoxDomain {
                min:  None,
                max:  None,
                step: 1,
            },
            label:                       None,
            unit:                        None,
            value_text:                  String::new(),
            on_value_changed:            None,
            binding:                     None,
            regions:                     SpinBoxLayout::default(),
            // INV-CONSTRUCTOR-FALLBACK: synced from theme in layout()
            cached_font_size:            13.0,
            cached_text_field_padding_x: 0.0,
            pressed_region:              None,
            hover:                       NumericHover::default(),
            hovered_step:                None,
            last_hovered_step:           None,
            cell_hovered:                false,
            focus_t:                     Cell::new(0.0),
            focus_anim:                  Cell::new(None),
            editing_field:               CompositeEditorState::new(TextAlign::Center, CompositeEditorFilter::Integer),
            editing:                     false,
            edit_start_value:            0,
            on_commit:                   None,
            on_cancel:                   None,
        };

        s.update_value_text();

        s
    }

    /// Set the construction value through the current min-then-max clamp.
    ///
    /// Refreshes the host display cache without invoking callbacks or a binding.
    pub fn with_value(mut self, value: i64) -> Self {
        self.state.value = self.domain.constrain(value);
        self.update_value_text();
        self
    }

    /// Store the declared step verbatim, without snapping the current value.
    ///
    /// Zero and negative steps are accepted. Later step actions use saturating
    /// addition/subtraction; this builder emits no change.
    pub fn with_step(mut self, step: i64) -> Self {
        self.domain.step = step;
        self
    }

    /// Store the lower bound, then constrain the current value and refresh its text.
    ///
    /// The upper bound is applied afterward when present. Bounds are not
    /// validated for order, and this builder invokes no callbacks or binding.
    pub fn with_min(mut self, min: i64) -> Self {
        self.domain.min = Some(min);
        self.state.value = self.domain.constrain(self.state.value);
        self.update_value_text();
        self
    }

    /// Store the upper bound, then constrain the current value and refresh its text.
    ///
    /// The lower bound is applied first when present. Bounds are not validated
    /// for order, and this builder invokes no callbacks or binding.
    pub fn with_max(mut self, max: i64) -> Self {
        self.domain.max = Some(max);
        self.state.value = self.domain.constrain(self.state.value);
        self.update_value_text();
        self
    }

    /// Set the owned noninteractive caption after the numeric control.
    ///
    /// Its label area is excluded from step/value hit regions (INV-D2).
    pub fn with_label(mut self, text: impl Into<String>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// Display a single-line unit inside the numeric body before the stepper.
    ///
    /// The last supplied text replaces the previous unit; empty text clears it.
    /// Units are subdued display content, independent of the external
    /// [`Self::with_label`] caption. They never enter numeric editing, selection,
    /// clipboard values, parsing, callbacks or step operations. Under constraints
    /// the unit clips before reducing the necessary numeric and step allocations.
    /// A finite minimum width grows this unit-bearing assembly; a loose maximum
    /// alone keeps its natural size. The existing no-unit layout is unchanged.
    ///
    /// ```
    /// use halcyon::widgets::spin_box::SpinBox;
    /// let speed = SpinBox::new().with_value(1450).with_unit("rpm");
    /// ```
    pub fn with_unit(mut self, unit: impl Into<String>) -> Self {
        let unit = unit.into();
        self.unit = (!unit.is_empty()).then_some(unit);
        self
    }

    /// Replace the host scalar through the current min-then-max clamp.
    ///
    /// Refreshes the host display cache without callbacks or a binding write.
    /// This context-free setter neither invalidates layout/paint nor promises
    /// to replace an active tree-owned editor's provisional text.
    pub fn set_value(&mut self, value: i64) {
        self.state.value = self.domain.constrain(value);
        self.update_value_text();
    }

    /// Set the local disabled flag, normally during construction.
    ///
    /// This only assigns the flag. Mounted changes that must retire interaction
    /// use [`WidgetTree::request_widget_enabled`](crate::core::widget_tree::WidgetTree::request_widget_enabled),
    /// whose framework-owned cutoff performs qualified teardown.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.state.disabled = disabled;
    }

    /// Return whether the local disabled flag is clear.
    ///
    /// This does not independently qualify a mounted input/session owner.
    pub fn is_enabled(&self) -> bool {
        !self.state.disabled
    }

    pub(crate) fn apply_availability_policy(&mut self, enabled: bool) {
        self.set_disabled(!enabled);

        if !enabled {
            self.pressed_region = None;
            self.editing = false;
            self.state.focused = false;

            self.cell_hovered = false;
            self.hover = NumericHover::default();
            self.focus_t.set(0.0);
            self.focus_anim.set(None);
        }
    }

    /// Return the current host scalar, excluding uncommitted text-editor input.
    pub fn value(&self) -> i64 {
        self.state.value
    }

    /// Install the callback for actual scalar changes caused by a user step or parsed edit.
    ///
    /// Receives the exact `i64` before the optional binding write. Saturated or
    /// clamped no-op steps, focus changes and programmatic setters do not call it.
    pub fn on_value_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(i64) + 'static,
    {
        self.on_value_changed = Some(Box::new(callback));
        self
    }

    /// Intern an application key and retain its writer for changed-value emission.
    ///
    /// Actual user scalar changes are cast to `f32` and sent through
    /// [`ChangeWriter::set_f32`] after the changed-value callback. Large `i64`
    /// values may lose precision. This is output only: the widget never reads
    /// an application model or sends programmatic setter changes through it.
    pub fn set_binding(&mut self, key: &str, writer: ChangeWriter) {
        let binding_key = writer.intern(key);
        self.binding = Some((binding_key, writer));
    }

    /// Install the callback for a successfully parsed direct-edit commit.
    ///
    /// Receives the final constrained `i64`, including when it equals the old
    /// scalar. On a changed value, the changed-value callback and binding write
    /// run first. Invalid text and step actions do not invoke this callback.
    pub fn set_on_commit<F: Fn(i64) + 'static>(&mut self, f: F) {
        self.on_commit = Some(Box::new(f));
    }

    /// Install the callback for explicit Escape cancellation during direct editing.
    ///
    /// The edit-start scalar is restored first. Internal cleanup from blur,
    /// Capture exit or a step action does not invoke this callback.
    pub fn set_on_cancel<F: Fn() + 'static>(&mut self, f: F) {
        self.on_cancel = Some(Box::new(f));
    }

    /// Borrow the immutable host scalar and interaction flags.
    ///
    /// This observes local state only; it neither commits an active text draft
    /// nor reads an application model.
    pub fn state(&self) -> &SpinBoxState {
        &self.state
    }

    /// Process a semantic event through the reducer.
    fn on_semantic_event(&mut self, event: SpinBoxEvent) -> Option<i64> {
        let result = reduce_spin_box(&mut self.state, event, &self.domain);

        if let Some(new_value) = result {
            self.update_value_text();

            if let Some(callback) = &mut self.on_value_changed {
                callback(new_value);
            }

            // INV-G1: The existing binding channel carries a possibly lossy f32 projection.
            if let Some((key, writer)) = &self.binding {
                writer.set_f32(*key, new_value as f32);
            }
        }

        result
    }

    /// Rewrite the decimal host display cache; its String capacity may grow.
    fn update_value_text(&mut self) {
        self.value_text.clear();
        use std::fmt::Write;
        let _ = write!(self.value_text, "{}", self.state.value);
    }

    /// Enter direct-edit mode: TextField becomes active with current value selected.
    ///
    /// The pending Capture-entry notification must not seed the same edit twice.
    fn enter_edit_mode(&mut self, cx: &mut EventContext) {
        if self.state.disabled || self.editing {
            return;
        }

        self.editing = true;
        self.edit_start_value = self.state.value;
        cx.request_keyboard_capture();
        if cx
            .request_composite_edit(
                CompositeEditOperation::SeedForEntry {
                    text:       self.value_text.clone(),
                    select_all: true,
                },
                CompositeHostContinuation::Spin(CompositeSpinContinuation::Entry),
            )
            .is_err()
        {
            self.editing = false;
        }

        cx.invalidate_layout();
    }

    /// Commit edit: parse text, clamp, update value, fire callbacks.
    fn commit_edit_text(&mut self, text: &str) {
        self.editing = false;

        if let Ok(parsed) = text.trim().parse::<i64>() {
            let clamped = self.domain.constrain(parsed);

            if clamped != self.state.value {
                self.state.value = clamped;
                self.update_value_text();

                if let Some(cb) = &mut self.on_value_changed {
                    cb(self.state.value);
                }

                if let Some((key, writer)) = &self.binding {
                    writer.set_f32(*key, self.state.value as f32);
                }
            }

            // SPEC-HAL-260A §6.3: successful parsing reports explicit commit
            // even when the constrained scalar did not change.
            if let Some(cb) = self.on_commit.as_ref() {
                cb(self.state.value);
            }
        }
    }

    /// Cancel edit: revert to value at edit start.
    fn cancel_edit(&mut self) {
        self.editing = false;
        self.state.value = self.edit_start_value;
        self.update_value_text();
    }

    fn set_step_hover(&mut self, cx: &mut EventContext, region: Option<HitRegion>) {
        let step = region.filter(|region| *region != HitRegion::Value);
        if step != self.hovered_step {
            self.hovered_step = step;
            cx.invalidate_paint();
        }
    }
}

fn paint_step_arrow(cx: &mut PaintContext, center: Point, half_width: f32, half_height: f32, direction: f32, ink: Color, layer: ZIndex) {
    if half_width <= 0.0 || half_height <= 0.0 {
        return;
    }
    let base_y = center.y - direction * half_height;
    let mut arrow = crate::renderer::path::Path::new();
    arrow.move_to(center.x - half_width, base_y);
    arrow.line_to(center.x + half_width, base_y);
    arrow.line_to(center.x, center.y + direction * half_height);
    arrow.close();
    cx.scene.push_path(arrow, ink, layer, None);
}

impl Default for SpinBox {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for SpinBox {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for SpinBox {
    fn theme_change_requires_layout(&self, previous: &crate::core::theme::Theme, next: &crate::core::theme::Theme) -> bool {
        !previous.same_control_metrics(next)
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let integrated = cx.cell_editor_presentation() == crate::core::appearance::CellEditorPresentation::CellIntegrated;
        let geometry = visual::measure(cx.theme, cx.text_engine, constraints, self.domain, &self.value_text, &self.unit, &self.label, integrated);
        if self.regions.trailing_stepper != geometry.regions.trailing_stepper {
            self.hovered_step = None;
            self.last_hovered_step = None;
        }
        self.regions = geometry.regions;
        self.cached_font_size = geometry.font_size;
        self.cached_text_field_padding_x = geometry.padding_x;
        let value = self.regions.value;
        self.editing_field.layout(cx, Constraints::tight(value.size()), value.x, value.y);

        LayoutResult::fit(geometry.size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Consume the existing focus animation.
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

        visual::SpinBoxVisual {
            regions:                     &self.regions,
            value_text:                  &self.value_text,
            unit:                        &self.unit,
            label:                       &self.label,
            disabled:                    self.state.disabled,
            editing:                     self.editing,
            captured:                    cx.has_capture(),
            focused:                     cx.is_focused(),
            focus_cue:                   cx.has_focus_cue(),
            pointer_captured:            cx.appearance_facts().is_some_and(|facts| facts.pointer_captured()),
            integrated:                  cx.cell_editor_presentation() == crate::core::appearance::CellEditorPresentation::CellIntegrated,
            hover_t:                     self.hover.value,
            focus_t:                     self.focus_t.get(),
            pressed_region:              self.pressed_region,
            hovered_step:                self.hovered_step,
            last_hovered_step:           self.last_hovered_step,
            cell_hovered:                self.cell_hovered,
            cached_text_field_padding_x: self.cached_text_field_padding_x,
        }
        .paint(cx.theme, cx, rect);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Only target-phase delivery reaches the host's input policy.
        if phase != EventPhase::Target {
            return false;
        }

        // INV-F1: Disabled is absolute.
        if self.state.disabled {
            return false;
        }

        // If editing, intercept Enter (commit) / Escape (cancel) before any other dispatch.
        if self.editing {
            if let Event::Key(ke) = event {
                if ke.is_down {
                    match ke.key_code {
                        KeyCode::Enter => {
                            let _ = cx.request_composite_edit(
                                CompositeEditOperation::ObserveAndActivity,
                                CompositeHostContinuation::Spin(CompositeSpinContinuation::Commit { release: true }),
                            );

                            return true;
                        }
                        KeyCode::Escape => {
                            self.cancel_edit();

                            // SPEC-HAL-260A §6.3: Escape during direct-edit
                            // is explicit user cancel intent. Other
                            // cancel_edit invocations (blur, capture-leave,
                            // +/- click during edit) are internal state
                            // cleanup and do NOT fire this callback.
                            if let Some(cb) = self.on_cancel.as_ref() {
                                cb();
                            }

                            return true;
                        }
                        _ => {}
                    }
                }
            }
        }

        match event {
            Event::Pointer(pe) => {
                let (local_x, local_y) = pe.local_pos;
                let region = self.regions.hit_region(local_x, local_y);
                if self.regions.trailing_stepper && pe.kind == PointerEventKind::Move && pe.pointer_type != PointerType::Touch {
                    self.set_step_hover(cx, region);
                }
                if self.pressed_region.is_none() && region == Some(HitRegion::Value) && local_y < self.regions.control.height && local_x < self.regions.width {
                    cx.request_cursor(crate::core::event::CursorIcon::Text);
                }

                match pe.kind {
                    // Double-click on value area enters edit mode.
                    PointerEventKind::DoubleClick if region == Some(HitRegion::Value) && pe.button == Some(PointerButton::Primary) => {
                        self.on_semantic_event(SpinBoxEvent::FocusGain);
                        self.enter_edit_mode(cx);
                        true
                    }
                    PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }

                        // INV-D3: Only button regions start press.
                        // INV-D2: Label clicks do not change value.
                        match region {
                            Some(HitRegion::Decrement) | Some(HitRegion::Increment) => {
                                // +/- buttons exit edit mode if active (no implicit commit).
                                if self.editing {
                                    self.cancel_edit();
                                }

                                self.on_semantic_event(SpinBoxEvent::FocusGain);
                                self.pressed_region = region;
                                cx.capture_pointer(PointerButton::Primary);

                                // Apply one declared step on press; release only clears the press.
                                match region.unwrap() {
                                    HitRegion::Decrement => {
                                        self.on_semantic_event(SpinBoxEvent::Decrement);
                                    }
                                    HitRegion::Increment => {
                                        self.on_semantic_event(SpinBoxEvent::Increment);
                                    }
                                    HitRegion::Value => {}
                                }

                                true
                            }
                            Some(HitRegion::Value) => {
                                // Click on value region: focus only, no value change (INV-F2).
                                self.on_semantic_event(SpinBoxEvent::FocusGain);
                                if self.editing {
                                    let _ = self.forward_edit(cx);
                                }

                                true
                            }
                            None => false,
                        }
                    }
                    PointerEventKind::Up => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }

                        if self.pressed_region.take().is_some() {
                            true
                        } else if self.editing {
                            self.forward_edit(cx)
                        } else {
                            false
                        }
                    }
                    PointerEventKind::Move => {
                        // An enrolled button press consumes movement without another step.
                        if self.pressed_region.is_some() {
                            true
                        } else if self.editing {
                            self.forward_edit(cx)
                        } else {
                            false
                        }
                    }
                    _ => {
                        if self.editing {
                            self.forward_edit(cx)
                        } else {
                            false
                        }
                    }
                }
            }
            // INV-E1: Arrow keys explicit. Up = increment, Down = decrement.
            // INV-E2: Modifier keys inert (no shift/ctrl handling).
            Event::Key(ke) if ke.is_down => {
                // Enter / F2 on focused (not editing) → enter edit mode.
                if !self.editing && self.state.focused && (ke.key_code == KeyCode::Enter || ke.key_code == KeyCode::F2) {
                    self.enter_edit_mode(cx);
                    return true;
                }

                match ke.key_code {
                    KeyCode::Up | KeyCode::Down => {
                        if cx.keyboard_mode != KeyboardAuthorityMode::Capture {
                            return false; // Let framework handle navigation
                        }

                        // Only a focused, non-editing host steps in Capture.
                        match ke.key_code {
                            KeyCode::Up => {
                                if self.state.focused && !self.editing {
                                    self.on_semantic_event(SpinBoxEvent::Increment);
                                    return true;
                                }
                            }
                            KeyCode::Down => {
                                if self.state.focused && !self.editing {
                                    self.on_semantic_event(SpinBoxEvent::Decrement);
                                    return true;
                                }
                            }
                            _ => unreachable!(),
                        }
                    }
                    _ => {}
                }

                if self.editing { self.forward_edit(cx) } else { false }
            }
            _ => {
                if self.editing {
                    self.forward_edit(cx)
                } else {
                    false
                }
            }
        }
    }

    fn focusable(&self) -> bool {
        !self.state.disabled
    }

    fn paints_own_focus_indicator(&self) -> bool {
        true
    }

    fn on_focus(&mut self, cx: &mut EventContext) {
        self.on_semantic_event(SpinBoxEvent::FocusGain);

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

    fn on_blur(&mut self, cx: &mut EventContext) {
        self.pressed_region = None;

        // Tab away during editing → value reverts (no implicit commit).
        if self.editing {
            self.cancel_edit();
        }
        let _ = cx.request_composite_edit(CompositeEditOperation::RetireDelegation, CompositeHostContinuation::Spin(CompositeSpinContinuation::Retire));

        if self.state.disabled {
            return;
        }

        self.on_semantic_event(SpinBoxEvent::FocusLoss);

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

    fn accepts_keyboard_activation(&self) -> bool {
        false
    }

    fn on_pointer_capture_cancel(&mut self, _: &mut EventContext, _: crate::core::event::PointerId, _: crate::core::event::CancellationReason) {
        self.pressed_region = None;
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        if self.state.disabled {
            return;
        }

        self.cell_hovered = true;
        // The hover lifecycle owns the Timeline handle. The routed point
        // chooses which of the laid-out stepper halves uses the sample.
        self.hover.set_hovered(cx, true);
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.cell_hovered = false;
        self.last_hovered_step = self.hovered_step.take();
        self.hover.set_hovered(cx, false);
    }

    fn on_mount(&mut self) {
        self.hover = NumericHover::default();
        self.hovered_step = None;
        self.last_hovered_step = None;
        self.focus_t.set(0.0);
        self.focus_anim.set(None);
    }

    fn needs_update(&self) -> bool {
        self.hover.needs_update()
    }

    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        self.hover.update(cx);
    }

    fn touch_target(&self, hit: crate::core::event::TouchHit) -> Option<crate::core::event::TouchTarget> {
        use crate::core::event::TouchTarget;

        if self.state.disabled {
            return None;
        }

        self.regions.hit_region(hit.local_position.x, hit.local_position.y).map(|region| match region {
            HitRegion::Increment => TouchTarget::Increment,
            HitRegion::Decrement => TouchTarget::Decrement,
            HitRegion::Value => TouchTarget::Editor,
        })
    }

    fn on_touch_tap(&mut self, cx: &mut EventContext, tap: crate::core::event::TouchTap) -> bool {
        use crate::core::event::TouchTarget;

        if self.state.disabled {
            return false;
        }

        match tap.target {
            TouchTarget::Editor => cx
                .request_composite_edit(
                    CompositeEditOperation::PlaceTouchCaret { local_x: tap.local_position.x },
                    CompositeHostContinuation::Spin(CompositeSpinContinuation::Input),
                )
                .is_ok(),
            TouchTarget::Increment | TouchTarget::Decrement => {
                if self.editing {
                    self.cancel_edit();
                }

                self.on_semantic_event(if tap.target == TouchTarget::Increment { SpinBoxEvent::Increment } else { SpinBoxEvent::Decrement });
                cx.invalidate_paint();
                true
            }
            _ => false,
        }
    }

    fn capture_eligible(&self) -> bool {
        !self.state.disabled
    }

    fn on_capture_enter(&mut self, cx: &mut EventContext) {
        // SPEC-HAL-328 Category C: I/Enter enters Capture → start editing.
        self.enter_edit_mode(cx);
    }

    fn on_capture_leave(&mut self, cx: &mut EventContext) {
        if self.editing {
            if cx.is_availability_transition() {
                // The delegated text was provisional. Keep the current projected number.
                self.editing = false;
            } else {
                self.cancel_edit();
            }
            cx.invalidate_layout();
        }

        let _ = cx.request_composite_edit(CompositeEditOperation::RetireDelegation, CompositeHostContinuation::Spin(CompositeSpinContinuation::Retire));
    }

    fn debug_type_name(&self) -> &'static str {
        "SpinBox"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{app::RetainedSceneTestHarness, layout::EdgeInsets, scene::SceneNode, text_engine::TextEngine, theme::Theme, widget_tree::WidgetTree},
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::flex::Flex,
    };

    #[test]
    fn spin_box_unit_fits_the_real_body_and_clips_before_numeric_or_step_content() {
        fn unit_text(nodes: &[SceneNode]) -> Option<(&crate::core::scene::TextNode, RectF)> {
            for node in nodes {
                if let SceneNode::Clip(clip) = node {
                    for child in &clip.children {
                        if let SceneNode::Text(text) = child
                            && text.text == "rpm"
                        {
                            return Some((text, clip.rect));
                        }
                    }
                    if let Some(found) = unit_text(&clip.children) {
                        return Some(found);
                    }
                }
            }
            None
        }

        let icons = crate::core::icons::builtin_registry();
        let mut text = FontManagerTextEngine::new();
        for theme in [Theme::dark(), Theme::light()] {
            let mut tree = WidgetTree::new();
            let spin = tree.create_root(Box::new(SpinBox::new().with_value(1450).with_unit("bar").with_unit("rpm")), None, 0);
            let owner = tree.widget_id_for_node(spin).unwrap();
            let mut harness = RetainedSceneTestHarness::new();
            harness.frame(&mut tree, spin, Constraints::tight(Size::new(150.0, 26.0)), &theme, &mut text, &icons);
            let widget = tree.node(spin).unwrap().widget().as_any().downcast_ref::<SpinBox>().unwrap();
            assert_eq!(widget.value_text, "1450");
            assert!(widget.label.is_none());
            assert_eq!(widget.regions.control, RectF::new(0.0, 0.0, 150.0, 26.0));
            let measured_unit = (theme.ui_body(12.0).measure(&mut text, "rpm").0 + theme.geometry.text_field.padding_x).max(28.0);
            assert_eq!(widget.regions.value, RectF::new(0.0, 0.0, 134.0 - measured_unit, 26.0));
            assert_eq!(widget.regions.unit, RectF::new(134.0 - measured_unit, 0.0, measured_unit, 26.0));
            assert_eq!(widget.regions.increment, RectF::new(134.0, 0.0, 16.0, 13.0));
            assert_eq!(widget.regions.hit_region(120.0, 13.0), None);
            let fragment = harness.local_fragment(owner).unwrap();
            let (unit, clip) = unit_text(&fragment).expect("actual clipped unit run");
            assert_eq!(clip, widget.regions.unit);
            assert_eq!(unit.font_size, 12.0);
            assert_eq!(unit.color, theme.colors.typography.muted.into());
            let metrics = theme.ui_body(12.0).metrics(&mut text);
            let numeric = theme.ui_value(13.0).metrics(&mut text);
            let baseline = compute_control_text_baseline_y(26.0, numeric.ascent, numeric.descent, theme.typography.baseline_offset);
            assert!((unit.position.y + metrics.ascent - baseline).abs() < 0.001);

            for (width, expected_unit) in [(80.0, 16.0), (34.0, 0.0), (12.0, 0.0)] {
                tree.mark_layout_dirty(spin);
                harness.frame(&mut tree, spin, Constraints::tight(Size::new(width, 26.0)), &theme, &mut text, &icons);
                let widget = tree.node(spin).unwrap().widget().as_any().downcast_ref::<SpinBox>().unwrap();
                assert_eq!(widget.regions.control.width, width);
                assert_eq!(widget.regions.unit.width, expected_unit);
                assert_eq!(widget.regions.unit.right(), widget.regions.increment.x);
                assert_eq!(widget.regions.value.right(), widget.regions.unit.x);
                assert!(widget.regions.value.width >= (width - 16.0).min(48.0));
            }

            let mut tree = WidgetTree::new();
            let spin = tree.create_root(Box::new(SpinBox::new().with_value(1450).with_unit("rpm").with_label("Speed")), None, 0);
            harness.frame(&mut tree, spin, Constraints::tight(Size::new(150.0, 26.0)), &theme, &mut text, &icons);
            let label_extent = theme.ui_body(theme.typography.font_size).measure(&mut text, "Speed").0 + theme.geometry.spin_box.label_gap;
            let widget = tree.node(spin).unwrap().widget().as_any().downcast_ref::<SpinBox>().unwrap();
            assert!((widget.regions.control.width + label_extent - 150.0).abs() < 0.001);
            assert_eq!(widget.regions.hit_region(widget.regions.control.right() + 1.0, 13.0), None);

            for unit in [Some("rpm"), None] {
                let mut widget = SpinBox::new().with_value(1450).with_unit("rpm");
                if unit.is_none() {
                    widget = widget.with_unit("");
                }
                let mut tree = WidgetTree::new();
                let spin = tree.create_root(Box::new(widget), None, 0);
                harness.frame(&mut tree, spin, Constraints::loose(Size::new(300.0, 26.0)), &theme, &mut text, &icons);
                let widget = tree.node(spin).unwrap().widget().as_any().downcast_ref::<SpinBox>().unwrap();
                assert_eq!(widget.regions.control.width, if unit.is_some() { 64.0 + measured_unit } else { 64.0 });
            }
        }
    }

    #[test]
    fn spin_box_unit_alternatives_keep_split_steps_and_disabled_ink() {
        use crate::core::theme::DensityMode;
        let mut explicit = Theme::dark();
        explicit.geometry.spin_box.button_width = 18.0;
        let icons = crate::core::icons::builtin_registry();
        let mut text = FontManagerTextEngine::new();
        for theme in [
            Theme::dark_with_density(DensityMode::Intermediate30),
            Theme::light_with_density(DensityMode::Intermediate30),
            explicit,
        ] {
            let mut widget = SpinBox::new().with_value(1450).with_unit("rpm");
            widget.set_disabled(true);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(widget), None, 0);
            let owner = tree.widget_id_for_node(root).unwrap();
            let mut harness = RetainedSceneTestHarness::new();
            harness.frame(&mut tree, root, Constraints::tight(Size::new(150.0, 30.0)), &theme, &mut text, &icons);
            let widget = tree.node(root).unwrap().widget().as_any().downcast_ref::<SpinBox>().unwrap();
            assert!(!widget.regions.trailing_stepper);
            assert_eq!(widget.regions.decrement.x, 0.0);
            assert_eq!(widget.regions.decrement.width, theme.geometry.spin_box.button_width);
            assert_eq!(widget.regions.increment.width, theme.geometry.spin_box.button_width);
            assert_eq!(widget.regions.increment.right(), 150.0);
            assert_eq!(widget.regions.value.right(), widget.regions.unit.x);
            assert_eq!(widget.regions.unit.right(), widget.regions.increment.x);
            assert_eq!(widget.regions.hit_region(widget.regions.unit.center().x, 15.0), None);
            let fragment = harness.local_fragment(owner).unwrap();
            assert!(
                fragment
                    .iter()
                    .any(|node| matches!(node, SceneNode::Clip(clip) if clip.children.iter().any(|child|
                        matches!(child, SceneNode::Text(run) if run.text == "rpm" && run.color == theme.disabled_control_ink().into())
                    )))
            );
        }
    }

    #[test]
    fn spin_box_unit_routed_steps_and_retained_editor_keep_independent_content() {
        use crate::{
            core::{
                app::{
                    AppConfig, AppContext, AppRoot,
                    app_root_overlay_input_tests::{RecordingInputScreen, dispatch_physical_raw},
                },
                event::{Modifiers, PointerDevice, RawButtonState, RawInputEvent, UiInteractionPolicy, WindowId},
                event_router::EventRouter,
                input_fusion::InputFusion,
            },
            runtime::actions::ActionId,
            widgets::{screen_host::ScreenHost, text_field::TextField},
        };
        use std::{cell::RefCell, rc::Rc};
        for theme in [Theme::dark(), Theme::light()] {
            let changes = Rc::new(RefCell::new(Vec::new()));
            let output = changes.clone();
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(
                    SpinBox::new()
                        .with_value(1450)
                        .with_unit("rpm")
                        .on_value_changed(move |v| output.borrow_mut().push(v)),
                ),
                None,
                0,
            );
            let spin = root;
            let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
            app.push_screen(Box::new(RecordingInputScreen {
                host:   ScreenHost::new(),
                events: Rc::new(RefCell::new(Vec::new())),
            }));
            let mut domains = AppConfig::default()
                .with_ui_interaction_policy(UiInteractionPolicy::NavigationAndCapture)
                .interaction_domains();
            let mut router = EventRouter::new();
            let mut fusion = InputFusion::new();
            let mut text = FontManagerTextEngine::new();
            let mut harness = RetainedSceneTestHarness::new();
            let icons = crate::core::icons::builtin_registry();
            harness.frame_with_appearance(&mut tree, root, Constraints::tight(Size::new(150.0, 26.0)), &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            macro_rules! raw {
                ($event:expr) => {
                    dispatch_physical_raw(&mut app, &mut tree, &mut router, domains.primary_state_mut(), &mut fusion, &mut text, $event)
                };
            }
            for down in [true, false] {
                raw!(RawInputEvent::PointerButton {
                    window_id: WindowId::PRIMARY,
                    time:      std::time::Instant::now(),
                    device:    PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                    state:     if down { RawButtonState::Pressed } else { RawButtonState::Released },
                    position:  Point::new(142.0, 6.0),
                });
                assert_eq!(&*changes.borrow(), &[1451]);
            }
            for down in [true, false] {
                raw!(RawInputEvent::PointerButton {
                    window_id: WindowId::PRIMARY,
                    time:      std::time::Instant::now(),
                    device:    PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                    state:     if down { RawButtonState::Pressed } else { RawButtonState::Released },
                    position:  Point::new(120.0, 13.0),
                });
            }
            assert_eq!(&*changes.borrow(), &[1451], "unit presses perform no numeric action");
            assert!(router.handle_engine_action(&mut tree, ActionId::FOCUS_NEXT, Some(root), domains.primary_state_mut(), &mut text, None));
            assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(root), domains.primary_state_mut(), &mut text, None));
            raw!(RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time:      std::time::Instant::now(),
                text:      "-".into(),
                modifiers: Modifiers::default(),
            });
            let owner = tree.widget_id_for_node(spin).unwrap();
            let editor = tree.composite_child(&tree.composite_editor_id(owner).unwrap()).unwrap();
            let identity = tree.widget_id_for_node(editor);
            for palette in [Theme::light(), Theme::dark()] {
                tree.mark_layout_dirty(spin);
                harness.frame_with_appearance(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(150.0, 26.0)),
                    &palette,
                    &mut text,
                    &icons,
                    &domains,
                    WindowId::PRIMARY,
                );
                assert_eq!(tree.widget_id_for_node(editor), identity);
                assert_eq!(tree.node(editor).unwrap().widget().as_any().downcast_ref::<TextField>().unwrap().text(), "-");
                let widget = tree.node(spin).unwrap().widget().as_any().downcast_ref::<SpinBox>().unwrap();
                assert_eq!(widget.value(), 1451);
                assert!(tree.get_rect(editor).unwrap().right() <= widget.regions.unit.x);
            }
            assert_eq!(&*changes.borrow(), &[1451]);
        }
    }

    #[test]
    fn spin_box_stock_stepper_respects_narrow_and_explicit_allocations() {
        fn arrow_bounds(nodes: &[SceneNode], out: &mut Vec<RectF>) {
            for node in nodes {
                match node {
                    SceneNode::Path(path) => out.push(path.path.bounds()),
                    SceneNode::Clip(clip) => arrow_bounds(&clip.children, out),
                    _ => {}
                }
            }
        }

        let dark = Theme::dark();
        let mut recolored = dark.clone();
        recolored.colors.controls.background = Color::from_hex(0x56362c);
        let mut explicit = dark.clone();
        explicit.geometry.spin_box.button_width = 18.0;
        let intermediate = Theme::dark_with_density(crate::core::theme::DensityMode::Intermediate30);
        assert_eq!(intermediate.geometry.spin_box.button_width, 26.0);
        let icons = crate::core::icons::builtin_registry();
        let mut text = FontManagerTextEngine::new();
        let mut tree = WidgetTree::new();
        let spin = tree.create_root(Box::new(SpinBox::new().with_value(7).with_label("Port")), None, 0);
        let owner = tree.widget_id_for_node(spin).unwrap();
        let mut harness = RetainedSceneTestHarness::new();

        for (theme, limit, step_width, trailing) in [
            (&dark, Size::new(300.0, 60.0), 16.0, true),
            (&dark, Size::new(34.0, 13.0), 16.0, true),
            (&dark, Size::new(12.0, 6.0), 6.0, true),
            (&recolored, Size::new(300.0, 60.0), 16.0, true),
            (&intermediate, Size::new(300.0, 60.0), 26.0, false),
            (&explicit, Size::new(300.0, 60.0), 18.0, false),
        ] {
            tree.mark_subtree_dirty(spin);
            harness.frame(&mut tree, spin, Constraints::loose(limit), theme, &mut text, &icons);
            let widget = tree.node(spin).unwrap().widget().as_any().downcast_ref::<SpinBox>().unwrap();
            let regions = &widget.regions;
            assert_eq!(regions.increment.width, step_width);
            assert_eq!(regions.decrement.width, step_width);
            assert_eq!(regions.trailing_stepper, trailing);
            let inc = regions.increment.center();
            let dec = regions.decrement.center();
            assert_eq!(regions.hit_region(inc.x, inc.y), Some(HitRegion::Increment));
            assert_eq!(regions.hit_region(dec.x, dec.y), Some(HitRegion::Decrement));
            assert_eq!(regions.hit_region(regions.control.right(), inc.y), None);
            assert_eq!(regions.hit_region(inc.x, regions.control.bottom() + 1.0), None);
            if !trailing {
                assert_eq!(regions.decrement.x, 0.0);
                assert_eq!(regions.value.x, step_width);
                assert_eq!(inc.y, dec.y);
                continue;
            }

            assert_eq!(regions.value.x, 0.0);
            assert_eq!(regions.value.right(), regions.increment.x);
            assert_eq!(regions.increment.bottom(), regions.decrement.y);
            assert_eq!(regions.hit_region(dec.x, regions.decrement.y), Some(HitRegion::Decrement));
            let bounds = tree.get_rect(spin).unwrap();
            assert!(regions.control.width <= bounds.width && regions.control.height <= bounds.height);
            let fragment = harness.local_fragment(owner).unwrap();
            if std::ptr::eq(theme, &recolored) {
                assert!(
                    fragment
                        .iter()
                        .any(|node| matches!(node, SceneNode::Clip(clip) if clip.children.iter().any(|node| matches!(
                            node, SceneNode::Rect(face) if face.z_index == LAYER_CONTENT + 4 && face.color == recolored.colors.controls.background.into()
                        ))))
                );
            }
            let mut arrows = Vec::new();
            arrow_bounds(&fragment, &mut arrows);
            assert_eq!(arrows.len(), 2);
            for (arrow, region) in arrows.into_iter().zip([regions.increment, regions.decrement]) {
                assert!(region.contains(arrow.pos()));
                assert!(region.contains(Point::new(arrow.right(), arrow.bottom())));
                assert_eq!(arrow.center(), region.center());
                if limit.height == 60.0 {
                    assert_eq!(arrow.size(), Size::new(7.0, 4.0));
                }
            }
        }
    }

    #[test]
    fn spin_box_owned_caption_obeys_allocated_trailing_slot() {
        const CAPTION: &str = "Target px";
        let theme = Theme::light();
        let icons = crate::core::icons::builtin_registry();
        let mut text = FontManagerTextEngine::new();
        let caption_width = theme.ui_body(theme.typography.font_size).measure(&mut text, CAPTION).0;
        let padding = 7.0;
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_padding(EdgeInsets::all(padding))), None, 0);
        let spin = tree.add_child(root, Box::new(SpinBox::new().with_min(16).with_max(16384).with_value(2048).with_label(CAPTION)), None, 0);
        let owner = tree.widget_id_for_node(spin).unwrap();
        let mut harness = RetainedSceneTestHarness::new();
        let frame = |harness: &mut RetainedSceneTestHarness, tree: &mut WidgetTree, text: &mut FontManagerTextEngine, width: f32| {
            harness.frame(tree, root, Constraints::tight(Size::new(width, 70.0)), &theme, text, &icons);
        };
        let geometry = |tree: &WidgetTree| {
            let widget = tree.node(spin).unwrap().widget.as_any().downcast_ref::<SpinBox>().unwrap();
            assert_eq!(widget.value(), 2048);
            let regions = &widget.regions;
            assert!(
                regions
                    .hit_region(regions.control.width + theme.geometry.spin_box.label_gap, regions.control.height * 0.5)
                    .is_none()
            );
            (regions.control.width, regions.decrement.width, regions.value.width)
        };
        let caption = |harness: &RetainedSceneTestHarness| {
            let fragment = harness.local_fragment(owner).unwrap();
            assert!(!fragment.iter().any(|node| matches!(node, SceneNode::Text(label) if label.text == CAPTION)));
            fragment.iter().find_map(|node| {
                let SceneNode::Clip(clip) = node else { return None };
                clip.children.iter().find_map(|node| match node {
                    SceneNode::Text(label) if label.text == CAPTION => {
                        assert!(clip.rounded.is_none());
                        Some((clip.rect, label.position))
                    }
                    _ => None,
                })
            })
        };

        frame(&mut harness, &mut tree, &mut text, 280.0);
        let original = geometry(&tree);
        let caption_start = original.0 + theme.geometry.spin_box.label_gap;
        let bounds = tree.get_absolute_paint_rect(spin).unwrap();
        let (full_clip, position) = caption(&harness).expect("ordinary caption");
        assert_eq!(position.x, bounds.x + caption_start);
        assert_eq!(full_clip.x, position.x);
        assert!(full_clip.width + 0.001 >= caption_width);

        frame(&mut harness, &mut tree, &mut text, 2.0 * padding + caption_start + 0.5 * caption_width);
        assert_eq!(geometry(&tree), original);
        let bounds = tree.get_absolute_paint_rect(spin).unwrap();
        let (partial_clip, partial_position) = caption(&harness).expect("constrained caption");
        assert_eq!(partial_position, position);
        assert_eq!(partial_clip.right(), bounds.right());
        assert!(partial_clip.width > 0.0 && partial_clip.width < caption_width);

        frame(&mut harness, &mut tree, &mut text, 2.0 * padding + original.0);
        assert_eq!(geometry(&tree), original);
        assert!(caption(&harness).is_none(), "empty trailing slot must emit no caption");
    }
}
