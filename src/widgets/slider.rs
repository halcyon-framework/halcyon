//! Scalar Slider, shared value-domain/reducer data and Track paint helpers.
//!
//! Binding HAL210 owns explicit scalar intent and host-painted value exposure;
//! HAL278 supplies construction-selected styles. Application synchronization stays
//! outside the control: changed user values call the callback before ChangeWriter,
//! whose FormBinder observation may coalesce final values independently.
//!
//! Numeric entry uses the real tree-owned HAL101 composite child. The host retains
//! only its qualified relation/observations and numeric commit policy, not another
//! editor. Pill currently paints as Bar; style setters do not adopt Draft HAL319.
//! Existing gradient helpers allocate stop Vecs; no allocation-free claim is made.

use std::cell::Cell;

use crate::{
    core::{
        animation::{Animation, Easing, TransitionHandle},
        composite_text_edit::{CompositeEditOperation, CompositeEditReply, CompositeEditorId},
        event::{Event, EventPhase, KeyCode, KeyboardAuthorityMode, PointerButton, PointerEventKind},
        layout::{
            Constraints, ControlPartRequirement, ControlPartsRequest, ControlPartsRequirements, ControlSideRequirements, LayoutResult, ResolvedControlParts,
        },
        math::{Point, RectF, Size, snap_to_physical},
        paint::{Color, ColorStop, GradientDef, GradientKind, LAYER_CONTENT, RoundedCorners, TrackDisplayStyle, ZIndex},
        paragraph::TextAlign,
        text_engine::{compute_control_line_height, compute_control_text_baseline_y},
        theme::{ControlChromeCategory, ControlChromeState, ControlValidationState},
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::form_binder::{BindingKey, ChangeWriter},
    utils::id::WidgetInternalId,
    widgets::composite_edit_host::{CompositeEditorFilter, CompositeEditorSeed, CompositeEditorState, CompositeHostContinuation, CompositeHostStep},
};

/// Whole-control hover shared by sliders and the stepper. Retained Paint
/// can skip a Timeline sample. Update publishes changes through the terminal
/// return to rest (SPEC-HAL-354 §3, SPEC-HAL-012 INV-012-GRAPHITE-THUMB
/// and INV-012-GRAPHITE-MICROCONTRAST).
#[derive(Default)]
pub(super) struct NumericHover {
    pub(super) value: f32,

    /// The requested endpoint also covers a terminal sample retired before Update.
    transition: Option<(TransitionHandle, f32)>,
}

impl NumericHover {
    pub(super) fn set_hovered(&mut self, cx: &mut EventContext, hovered: bool) {
        if let Some((previous, _)) = self.transition.take() {
            cx.cancel_animation(previous);
        }
        let target = if hovered { 1.0 } else { 0.0 };
        if self.value == target {
            return;
        }

        let easing = if hovered { Easing::EaseOut } else { Easing::EaseIn };
        if let Some(handle) = cx.start_animation(Animation::new(self.value, target, 0.08, easing)) {
            self.transition = Some((handle, target));
        } else {
            // The hover notification itself already invalidates this control.
            self.value = target;
        }
    }

    pub(super) fn needs_update(&self) -> bool {
        self.transition.is_some()
    }

    pub(super) fn update(&mut self, cx: &mut UpdateContext) {
        use crate::core::animation::AnimationSample;

        let Some((handle, target)) = self.transition.take() else { return };
        let next = match cx.sample_animation::<f32>(handle) {
            Some(AnimationSample::Active(value)) => {
                self.transition = Some((handle, target));
                value
            }
            Some(AnimationSample::Completed(value)) => value,
            Some(AnimationSample::Cancelled) => return,
            Some(AnimationSample::Missing) | None => target,
            Some(AnimationSample::TypeMismatch) => panic!("Slider hover handle must contain f32"),
        };
        if next != self.value {
            self.value = next;
            cx.invalidate_paint();
        }
    }
}

/// Paint the shared recessed Track well from the caller's existing geometry/Z.
/// Gradient stops are ordinary scene data allocated here; this is not a geometry
/// owner or an allocation-free implementation of HAL210 INV-H2.
pub(crate) fn paint_track_well(cx: &mut PaintContext, rect: RectF, radius: f32, z: ZIndex) {
    let colors = &cx.theme.colors;

    if cx.theme.is_dark() && cx.theme.slider_track_recipe().is_some() {
        cx.scene.push_rect(rect, cx.theme.desktop_separator(), z, cx.scene_key);
        if rect.width > 2.0 && rect.height > 2.0 {
            cx.scene.push_rect(rect.expand(-1.0), cx.theme.inactive_track_color(), z + 1, None);
        }
        return;
    }

    cx.scene.push_gradient_rect(
        rect,
        radius,
        &GradientDef {
            kind:  GradientKind::Linear,
            stops: vec![
                ColorStop {
                    offset: 0.0,
                    color:  colors.borders.shadow,
                },
                ColorStop {
                    offset: 1.0,
                    color:  cx.theme.track_well_lip(),
                },
            ],
            p0:    (0.0, 0.0),
            p1:    (0.0, 1.0),
        },
        z,
        cx.scene_key,
    );

    let edge = cx.one_px().min(rect.height * 0.5).min(rect.width * 0.5);
    let inner = RectF::new(rect.x + edge, rect.y + edge, (rect.width - 2.0 * edge).max(0.0), (rect.height - 2.0 * edge).max(0.0));
    if inner.width > 0.0 && inner.height > 0.0 {
        cx.scene.push_gradient_rect(
            inner,
            (radius - edge).max(0.0),
            &GradientDef {
                kind:  GradientKind::Linear,
                stops: vec![
                    ColorStop {
                        offset: 0.0,
                        color:  colors.surfaces.content.lerp(colors.borders.shadow, 0.12),
                    },
                    ColorStop {
                        offset: 1.0,
                        color:  colors.surfaces.content.lerp(colors.borders.highlight, 0.22),
                    },
                ],
                p0:    (0.0, 0.0),
                p1:    (0.0, 1.0),
            },
            z + 1,
            None,
        );
    }
}

/// Paint a Track extent inside the existing centerline mapping.
pub(super) fn paint_track_extent(cx: &mut PaintContext, rect: RectF, radius: f32, color: Color, disabled: bool, z: ZIndex) {
    if cx.theme.is_dark() && cx.theme.slider_track_recipe().is_some() {
        let inner = rect.expand(-1.0);
        if inner.width > 0.0 && inner.height > 0.0 {
            cx.scene.push_rect(inner, color, z, None);
        }
        return;
    }
    paint_track_fill(cx, rect, radius, color, disabled, z);
}

/// Paint the existing relief fill for Bar and non-desktop Track appearances.
pub(super) fn paint_track_fill(cx: &mut PaintContext, rect: RectF, radius: f32, color: Color, disabled: bool, z: ZIndex) {
    if disabled {
        cx.scene.push_rounded_rect(rect, color, RoundedCorners::uniform(radius), z, None);
        return;
    }

    // Put the lighting ridge inside the rounded coverage rather than on its
    // anti-aliased edge. Derive every stop from the current color so hover cannot
    // flatten the highlight into the core.
    let highlight = (cx.one_px() / rect.height).min(0.25);
    cx.scene.push_gradient_rect(
        rect,
        radius,
        &GradientDef {
            kind:  GradientKind::Linear,
            stops: vec![
                ColorStop {
                    offset: 0.0,
                    color:  color.darken(0.08),
                },
                ColorStop {
                    offset: highlight,
                    color:  color.lighten(0.28),
                },
                ColorStop { offset: 0.58, color },
                ColorStop {
                    offset: 1.0,
                    color:  color.darken(0.25),
                },
            ],
            p0:    (0.0, 0.0),
            p1:    (0.0, 1.0),
        },
        z,
        None,
    );
}

/// Paint a round thumb using the fill color for its edge as well.
pub(crate) fn paint_track_thumb(cx: &mut PaintContext, rect: RectF, color: Color, pressed: bool, disabled: bool, z: ZIndex) {
    paint_track_thumb_with_edge(cx, rect, color, color, pressed, disabled, z);
}

pub(super) const STOCK_DARK_THUMB_SIZE: Size = Size::new(8.0, 16.0);

/// Clips the stock Dark paint silhouette at the supplied center to its allocation.
pub(super) fn stock_thumb_rect(center: Point, allocation: RectF) -> RectF {
    let size = STOCK_DARK_THUMB_SIZE;
    RectF::new(center.x - size.width * 0.5, center.y - size.height * 0.5, size.width, size.height)
        .intersection(&allocation)
        .unwrap_or(RectF::zero())
}

/// Paint a qualified stock thumb at the caller's resolved center and layer.
pub(super) fn paint_stock_track_thumb(
    cx: &mut PaintContext,
    rect: RectF,
    recipe: crate::core::theme::SliderTrackRecipe,
    hover: f32,
    disabled: bool,
    shadow_layer: ZIndex,
) {
    if cx.theme.is_dark() {
        let fill = if disabled {
            cx.theme.disabled_control_ink()
        } else {
            recipe.thumb.lerp(recipe.thumb_hover, hover)
        };
        cx.scene.push_rect(rect, fill, shadow_layer + 1, None);
        return;
    }
    if let Some((offset, blur, color)) = cx.theme.control_contact_shadow() {
        cx.paint_drop_shadow_spread(rect, rect.height * 0.5, offset, 0.0, blur, color, shadow_layer);
    }
    let fill = recipe.thumb.lerp(recipe.thumb_hover, hover);
    paint_track_thumb_with_edge(cx, rect, fill, recipe.thumb_edge, false, false, shadow_layer + 1);
}

/// Paint the existing bounded stock authority mark within the supplied thumb.
pub(super) fn paint_stock_track_indicator(cx: &mut PaintContext, thumb: RectF, recipe: crate::core::theme::SliderTrackRecipe, z: ZIndex) {
    let diameter = 4.0_f32.min(thumb.width.min(thumb.height) * 0.25);

    if diameter <= 0.0 {
        return;
    }

    if cx.theme.is_dark() && cx.theme.ordinary_control_focus() {
        // SPEC-HAL-012 INV-012-DESKTOP-STATE. Preserve the center mark and
        // inset the current cue within the admitted paint silhouette.
        cx.paint_control_focus(thumb, 0.0, f32::INFINITY, cx.has_capture(), z);
    }
    let center = thumb.center();
    let rect = RectF::new(center.x - diameter * 0.5, center.y - diameter * 0.5, diameter, diameter);
    if cx.theme.is_dark() {
        // The small square stays legible at 1x on the stock rectangular thumb.
        cx.scene.push_rect(rect, recipe.thumb_indicator, z, None);
    } else {
        cx.scene
            .push_rounded_rect(rect, recipe.thumb_indicator, RoundedCorners::uniform(diameter * 0.5), z, None);
    }
}

/// Paint shared round-thumb material with explicit fill/edge colors and state.
/// Existing gradients allocate stop Vecs; geometry and Z remain caller-owned.
pub(super) fn paint_track_thumb_with_edge(cx: &mut PaintContext, rect: RectF, color: Color, edge_color: Color, pressed: bool, disabled: bool, z: ZIndex) {
    let radius = rect.height * 0.5;

    if disabled {
        cx.scene.push_rounded_rect(rect, color, RoundedCorners::uniform(radius), z, None);
        return;
    }

    let flat = cx.theme.is_dark() && cx.theme.slider_track_recipe().is_some_and(|recipe| recipe.thumb_edge == edge_color);
    cx.scene.push_gradient_rect(
        rect,
        radius,
        &GradientDef {
            kind:  GradientKind::Linear,
            stops: vec![
                ColorStop {
                    offset: 0.0,
                    color:  if flat { edge_color } else { edge_color.darken(0.12) },
                },
                ColorStop {
                    offset: 1.0,
                    color:  if flat { edge_color } else { edge_color.darken(0.32) },
                },
            ],
            p0:    (0.0, 0.0),
            p1:    (0.0, 1.0),
        },
        z,
        None,
    );

    let edge = cx.one_px().min(radius);
    let inner = RectF::new(rect.x + edge, rect.y + edge, (rect.width - 2.0 * edge).max(0.0), (rect.height - 2.0 * edge).max(0.0));
    if inner.width > 0.0 && inner.height > 0.0 {
        if flat {
            cx.scene
                .push_rounded_rect(inner, color, RoundedCorners::uniform((radius - edge).max(0.0)), z + 1, None);
            return;
        }
        cx.scene.push_gradient_rect(
            inner,
            (radius - edge).max(0.0),
            &GradientDef {
                kind:  GradientKind::Linear,
                stops: vec![
                    ColorStop {
                        offset: 0.0,
                        color:  if pressed { color.darken(0.10) } else { color.lighten(0.08) },
                    },
                    ColorStop { offset: 0.45, color },
                    ColorStop {
                        offset: 1.0,
                        color:  if pressed { color.lighten(0.12) } else { color.darken(0.10) },
                    },
                ],
                p0:    (0.0, 0.0),
                p1:    (0.0, 1.0),
            },
            z + 1,
            None,
        );
    }
}

// ============================================================================
// State & Events (SPEC-HAL-210)
// ============================================================================

/// Raw scalar/reducer state, separate from a widget's configured domain.
/// Public fields are not validated input or proof of actual focus/Capture ownership.
#[derive(Clone, Debug, PartialEq)]
pub struct SliderState {
    /// Current scalar; reducer value events constrain it through the supplied domain.
    pub value: f32,

    /// Reducer gate: when true, every event returns without state changes.
    pub disabled: bool,

    /// Local focus bit, changed by focus events rather than value adjustment.
    pub focused: bool,

    /// Local drag-active bit; FocusLoss clears it but this is not Capture authority.
    pub active: bool,
}

/// Closed scalar/focus inputs to the pure [`reduce_slider`] owner.
/// These carry no widget, model, input provenance or scheduling capability.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum SliderEvent {
    /// Propose a scalar to constrain, typically from admitted pointer input.
    SetValue(f32),

    /// Add a supplied delta before constraining, typically from keyboard adjustment.
    Adjust(f32),

    /// Set the local focused bit without changing the scalar.
    FocusGain,

    /// Clear local focus and drag-active bits without changing the scalar.
    FocusLoss,
}

/// Raw copied domain configuration shared by scalar and range controls.
/// Widgets keep their configured copy; public fields do not validate ordering,
/// finiteness or step values. Existing float/clamp behavior remains authoritative.
#[derive(Copy, Clone, Debug)]
pub struct SliderDomain {
    /// Lower endpoint used by the initial clamp and min-relative step quantization.
    pub min: f32,

    /// Upper endpoint used by both clamps and normalized range arithmetic.
    pub max: f32,

    /// Optional raw step. Constraining quantizes only a strictly positive step;
    /// keyboard delta helpers still return the stored value without that filter.
    pub step: Option<f32>,
}

impl SliderDomain {
    /// Initially clamp, then round to a min-relative positive step and clamp again.
    /// Missing/nonpositive steps retain the initial clamp; no new domain validation.
    pub(crate) fn constrain(&self, value: f32) -> f32 {
        let clamped = value.clamp(self.min, self.max);

        if let Some(step) = self.step {
            if step > 0.0 {
                let steps = ((clamped - self.min) / step).round();
                (self.min + steps * step).clamp(self.min, self.max)
            } else {
                clamped
            }
        } else {
            clamped
        }
    }

    /// Return the stored step as-is, or 1% of the range when absent.
    pub(crate) fn small_delta(&self) -> f32 {
        self.step.unwrap_or((self.max - self.min) * 0.01)
    }

    /// Return ten small deltas capped above by the range, without a lower clamp.
    pub(crate) fn large_delta(&self) -> f32 {
        (self.small_delta() * 10.0).min(self.max - self.min)
    }

    /// Normalize and clamp to `[0, 1]`, returning zero for a nonpositive range.
    /// This does not add a finite-value or malformed-domain policy.
    pub(crate) fn normalize(&self, value: f32) -> f32 {
        let range = self.max - self.min;
        if range <= 0.0 { 0.0 } else { ((value - self.min) / range).clamp(0.0, 1.0) }
    }

    /// Clamp the supplied position to `[0, 1]` and apply existing domain arithmetic.
    pub(crate) fn denormalize(&self, t: f32) -> f32 {
        self.min + t.clamp(0.0, 1.0) * (self.max - self.min)
    }
}

/// Side of the optional numeric field, independent of the owned caption.
/// Active editing uses the tree-owned TextField; idle text is host-painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ValueFieldSide {
    /// Value field appears to the left of the track.
    Left,

    /// Value field appears to the right of the body (the default).
    #[default]
    Right,
}

/// Side of a horizontal Slider's owned caption; numeric-field side is independent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SliderLabelSide {
    /// Leading caption on a horizontal Track/Bar/Pill body.
    Left,

    /// Trailing caption, including the supported labeled Radial configuration.
    #[default]
    Right,
}

/// Apply scalar/focus input through the supplied domain without callbacks or UI work.
///
/// A disabled raw state ignores every event. SetValue/Adjust return Some only when
/// the constrained difference exceeds f32::EPSILON; focus events return None.
/// FocusLoss also clears the local active bit. No model access, binding emission,
/// invalidation or frame/animation work occurs in this reducer.
pub fn reduce_slider(state: &mut SliderState, event: SliderEvent, domain: &SliderDomain) -> Option<f32> {
    // SPEC-HAL-210 INV-G1: Disabled is absolute
    if state.disabled {
        return None;
    }

    match event {
        SliderEvent::SetValue(raw) => {
            let new_value = domain.constrain(raw);

            if (new_value - state.value).abs() > f32::EPSILON {
                state.value = new_value;
                Some(new_value)
            } else {
                None
            }
        }
        SliderEvent::Adjust(delta) => {
            let new_value = domain.constrain(state.value + delta);

            if (new_value - state.value).abs() > f32::EPSILON {
                state.value = new_value;
                Some(new_value)
            } else {
                None
            }
        }
        SliderEvent::FocusGain => {
            state.focused = true;
            None
        }
        SliderEvent::FocusLoss => {
            state.focused = false;
            state.active = false;
            None
        }
    }
}

// ============================================================================
// Widget (SPEC-HAL-210 + SPEC-HAL-208)
// ============================================================================

/// Retained scalar control with explicit configured bounds/step and immediate intent.
///
/// Binding HAL210 separates the host's scalar, optional painted caption/value and
/// real tree-owned HAL101 numeric editor. A changed user value calls the callback
/// before ChangeWriter::set_f32; final FormBinder observation does not coalesce
/// independent callback calls. Builders/programmatic set_value do not emit them.
///
/// HAL278 styles are construction-selected: Track, Bar/Pill and Radial use their
/// current distinct geometry/input paths. Style setters store a value; they do not
/// qualify mounted runtime reconfiguration under Draft HAL319. Domain and application
/// synchronization remain explicit, with no reactive model binding.
pub struct Slider {
    /// Fresh widget identity; concrete mount and input custody remain tree-owned.
    id: WidgetInternalId,

    /// Committed scalar and widget-local interaction bits.
    state: SliderState,

    /// Copied construction-configured bounds and optional raw step.
    domain: SliderDomain,

    /// Owned caption, distinct from numeric display and the editor child.
    label: Option<String>,

    /// Horizontal caption side, independent of value_field_side.
    label_side: SliderLabelSide,

    /// Prepared host-painted display and initial seed, not an editor document.
    value_text: String,

    /// Optional display formatter; absent means one fractional digit.
    value_formatter: Option<Box<dyn Fn(f32) -> String>>,

    /// Enables optional numeric display/entry without creating a peer Widget here.
    show_value: bool,

    /// Changed-user callback invoked before the existing binding write.
    on_value_changed: Option<Box<dyn FnMut(f32)>>,

    /// Interned output slot and writer; application owns final-value observation.
    binding: Option<(BindingKey, ChangeWriter)>,

    /// Last Layout-owned outer size used by the ordinary input gate.
    layout_bounds: Cell<Size>,

    /// Layout body extent, also the Radial body size for angular mapping.
    cached_track_length: f32,

    /// Resolved body/caption/value allocation shared by input and paint.
    layout_parts: Option<ResolvedControlParts>,

    /// Whether control-part columns supply final horizontal body mapping.
    aligned_allocation: bool,

    /// Layout-resolved logical thumb diameter for aligned input mapping.
    cached_thumb_diameter: f32,

    /// Measured caption geometry, later resolved relative to body/control center.
    cached_label_rect: Option<RectF>,

    /// Reserved caption/value widths and current theme gaps.
    cached_part_width: f32,

    /// Actual painted horizontal extent retained for unaligned pointer mapping.
    cached_paint_width: Cell<f32>,

    /// Painted grid-snapped diameter used by legacy unaligned mapping.
    cached_thumb_snapped: Cell<f32>,

    /// Existing hover sample shared by the round thumb and the other display styles.
    hover: NumericHover,

    /// Existing non-Track drag-demand handle; no new clock is introduced.
    drag_anim: Cell<Option<TransitionHandle>>,

    /// Nonsemantic normalized thumb projection; committed value stays immediate.
    thumb_render_t: Cell<f32>,

    /// Keyboard thumb-presentation handle, separate from numeric meaning.
    thumb_anim: Cell<Option<TransitionHandle>>,

    /// Availability-retired handles awaiting ordinary Update cancellation.
    retiring_thumb_animations: Vec<TransitionHandle>,

    /// Stored construction-selected appearance; Pill uses the Bar painter.
    display_style: TrackDisplayStyle,

    /// Sealed tree-child relation and qualified draft observation, never a Widget.
    value_field: CompositeEditorState,

    /// Host numeric edit mode; engine authority still gates actual child delegation.
    value_editing: bool,

    /// Seed/reacquisition continuation pending in the existing composite transaction.
    value_entry_pending: bool,

    /// Committed value retained for the host's cancel/revert policy.
    value_edit_start: f32,

    /// Numeric field side chosen independently of caption placement.
    value_field_side: ValueFieldSide,

    /// Painted widget-local body origin used by unaligned pointer conversion.
    cached_track_offset_x: Cell<f32>,

    /// Layout-copied input typography; constructor value is a pre-Layout fallback.
    cached_font_size: f32,

    /// Layout-copied input padding retained for numeric entry geometry.
    cached_text_field_padding_x: f32,
}

/// Closed host continuation points after the engine ends the child borrow.
pub(crate) enum CompositeSliderContinuation {
    /// Finish initial seed or authority reacquisition.
    Entry,

    /// Consume the current delegated input's qualified observation.
    Input,

    /// Apply the host's numeric parse/constrain/callback policy.
    Commit,

    /// Finish delegation retirement without replaying input.
    Retire,
}

impl Slider {
    /// Configure shared numeric-child text presentation before mounting this control.
    /// Center alignment does not qualify left-aligned P6/P7 content motion.
    ///
    /// # Panics
    ///
    /// Panics if the composite relation has already left its construction phase.
    pub fn with_smooth_caret_prototype(mut self, enabled: bool) -> Self {
        self.value_field
            .set_initial_motion(enabled)
            .expect("composite presentation is a construction property");
        self
    }

    /// Extract owned initial child props for the engine's construction owner.
    pub(crate) fn composite_seed(&self) -> CompositeEditorSeed {
        let mut seed = self.value_field.construction_seed();
        seed.text = self.value_text.clone();
        seed.palette = crate::widgets::composite_edit_host::CompositeEditorPalette::InputChrome;
        seed
    }

    /// Borrow only the opaque registered relation identity, never child state.
    pub(crate) fn composite_id(&self) -> Option<&CompositeEditorId> {
        self.value_field.id.as_ref()
    }

    /// Bind the engine-installed child through the existing sealed relation owner.
    pub(crate) fn composite_bind(&mut self, id: CompositeEditorId, child: NodeId) -> bool {
        self.value_field.bind(id, child)
    }

    /// Report host edit eligibility; actual engine delegation supplies authority.
    pub(crate) fn composite_active(&self) -> bool {
        self.show_value && self.value_editing && !self.state.disabled
    }

    /// Report the host's current child-display role independently of enablement.
    pub(crate) fn composite_visible(&self) -> bool {
        self.show_value && self.value_editing
    }

    /// Supply current host policy without granting child focus or Capture.
    pub(crate) fn composite_policy(&self) -> crate::core::text_edit_policy::TextEditPolicy {
        crate::core::text_edit_policy::TextEditPolicy {
            enabled:   !self.state.disabled,
            read_only: false,
        }
    }

    /// Absorb only the existing qualified child reply into owned observations.
    pub(crate) fn composite_observe(&mut self, reply: &CompositeEditReply) -> bool {
        self.value_field.absorb(reply)
    }

    /// Resume the closed host stage after the engine has ended the child borrow.
    pub(crate) fn resume_composite(
        &mut self,
        cx: &mut EventContext,
        continuation: CompositeSliderContinuation,
        reply: CompositeEditReply,
    ) -> CompositeHostStep {
        if matches!(continuation, CompositeSliderContinuation::Retire) {
            return CompositeHostStep::Done { handled: true };
        }

        if !self.value_field.absorb(&reply) {
            if matches!(continuation, CompositeSliderContinuation::Entry) {
                self.value_editing = false;
                self.value_entry_pending = false;
            }

            return CompositeHostStep::Done { handled: reply.handled };
        }

        if matches!(continuation, CompositeSliderContinuation::Commit) {
            let text = self.value_field.text().to_owned();
            self.commit_value_edit_text(&text);
            cx.invalidate_layout();
            return CompositeHostStep::Done { handled: true };
        }

        if matches!(continuation, CompositeSliderContinuation::Entry | CompositeSliderContinuation::Input) {
            // A combined entry/current-pointer operation keeps the Input
            // continuation; its applied reply also completes the entry seed.
            self.value_entry_pending = false;
        }

        CompositeHostStep::Done {
            handled: matches!(continuation, CompositeSliderContinuation::Entry) || reply.handled,
        }
    }

    /// Construct a fresh enabled Track control with supplied bounds and no step.
    /// Starts at the existing constrained minimum, with no caption/value display,
    /// callback or binding. Raw bounds retain their existing clamp/float behavior.
    pub fn new(min: f32, max: f32) -> Self {
        let domain = SliderDomain { min, max, step: None };
        let value = domain.constrain(min);

        Self {
            id: WidgetInternalId::new(),
            state: SliderState {
                value,
                disabled: false,
                focused: false,
                active: false,
            },
            domain,
            label: None,
            label_side: SliderLabelSide::Right,
            value_text: String::new(),
            value_formatter: None,
            show_value: false,
            on_value_changed: None,
            binding: None,
            layout_bounds: Cell::new(Size::zero()),
            cached_track_length: 0.0,
            layout_parts: None,
            aligned_allocation: false,
            cached_thumb_diameter: 0.0,
            cached_label_rect: None,
            cached_part_width: 0.0,
            cached_paint_width: Cell::new(0.0),
            cached_thumb_snapped: Cell::new(0.0),
            hover: NumericHover::default(),
            drag_anim: Cell::new(None),
            thumb_render_t: Cell::new(0.0),
            thumb_anim: Cell::new(None),
            retiring_thumb_animations: Vec::new(),
            display_style: TrackDisplayStyle::Track,
            value_field: CompositeEditorState::new(TextAlign::Center, CompositeEditorFilter::Decimal),
            value_editing: false,
            value_entry_pending: false,
            value_edit_start: 0.0,
            value_field_side: ValueFieldSide::Right,
            cached_track_offset_x: Cell::new(0.0),
            // INV-CONSTRUCTOR-FALLBACK: synced from theme in layout()
            cached_font_size: 13.0,
            cached_text_field_padding_x: 0.0,
        }
    }

    /// Choose the optional numeric field's construction-time side; default Right.
    /// This does not move the separate caption or synchronize a mounted editor.
    pub fn with_value_field_side(mut self, side: ValueFieldSide) -> Self {
        self.value_field_side = side;
        self
    }

    /// Place the owned caption on a horizontal track's side. Default: Right.
    /// Left is supported by Track/Bar/Pill; a labeled Radial configuration is rejected.
    /// This does not move the numeric field or change input/value semantics.
    pub fn with_label_side(mut self, side: SliderLabelSide) -> Self {
        self.label_side = side;
        self
    }

    /// Store a raw construction step, constrain the scalar and refresh enabled display.
    /// Reuses the existing positive-step rule and optional/custom display formatter;
    /// emits no user callback/binding and does not synchronize a mounted child.
    pub fn with_step(mut self, step: f32) -> Self {
        self.domain.step = Some(step);
        self.state.value = self.domain.constrain(self.state.value);
        self.update_value_text();
        self
    }

    /// Constrain an initial scalar and refresh optional host display, without emission.
    /// This configures owned state, not the live draft of a mounted editor.
    pub fn with_value(mut self, value: f32) -> Self {
        self.state.value = self.domain.constrain(value);
        self.update_value_text();
        self
    }

    /// Store an owned caption without constructing a label child or changing value.
    pub fn with_label(mut self, text: impl Into<String>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// Enable the optional numeric display and prepare its current formatted text.
    /// Ordinary tree construction owns the separate active text-entry child.
    pub fn with_value_display(mut self) -> Self {
        self.show_value = true;
        self.update_value_text();
        self
    }

    /// Replace the display formatter and refresh text if display is enabled.
    /// The formatter receives the current scalar and may run during construction
    /// and endpoint sizing; it has no numeric commit or editor-ownership authority.
    pub fn with_value_formatter<F>(mut self, f: F) -> Self
    where
        F: Fn(f32) -> String + 'static,
    {
        self.value_formatter = Some(Box::new(f));
        self.update_value_text();
        self
    }

    /// Replace the local disabled flag without emitting or changing the scalar.
    /// Adds no invalidation or general availability/lifetime settlement; the
    /// existing tree-qualified Track availability route has its own cleanup.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.state.disabled = disabled;
    }

    /// Settle the existing tree-qualified Track availability route, preserving value.
    pub(crate) fn apply_availability_policy(&mut self, enabled: bool) {
        debug_assert_eq!(self.display_style, TrackDisplayStyle::Track);
        self.set_disabled(!enabled);
        if !enabled {
            if self.value_editing {
                self.cancel_value_edit();
            }

            self.state.active = false;
            self.state.focused = false;
            self.value_entry_pending = false;
            // Availability settles outside the animation capability. Keep custody
            // of any keyboard thumb playback until the ordinary Update can cancel it.
            if let Some(handle) = self.thumb_anim.take() {
                self.retiring_thumb_animations.push(handle);
            }
            self.thumb_render_t.set(self.domain.normalize(self.state.value));
        }
    }

    /// Return the committed scalar, independently of any active editor draft.
    pub fn value(&self) -> f32 {
        self.state.value
    }

    /// Read the stored style, including for ordinary tree snapshots.
    /// This does not qualify runtime style transitions under Draft HAL319.
    pub fn display_style(&self) -> TrackDisplayStyle {
        self.display_style
    }

    /// Replace the changed-user-value callback; it runs before the binding write.
    /// Construction and programmatic setters do not invoke it. FormBinder's final
    /// value coalescing does not coalesce these independent callback invocations.
    pub fn on_value_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(f32) + 'static,
    {
        self.on_value_changed = Some(Box::new(callback));
        self
    }

    /// Intern an output key and replace the writer used after changed-user callbacks.
    /// Does not read a model, emit the current value or subscribe to later changes.
    pub fn set_binding(&mut self, key: &str, writer: ChangeWriter) {
        let binding_key = writer.intern(key);
        self.binding = Some((binding_key, writer));
    }

    /// Borrow committed scalar/local bits, not the domain or editor document.
    pub fn state(&self) -> &SliderState {
        &self.state
    }

    /// Reduce once, refresh host text, then invoke callback before the binding write.
    fn on_semantic_event(&mut self, event: SliderEvent) -> Option<f32> {
        let result = reduce_slider(&mut self.state, event, &self.domain);

        if let Some(new_value) = result {
            // Host display refresh precedes callback/binding; a hidden display does no work.
            if self.show_value {
                self.update_value_text();
            }

            if let Some(callback) = &mut self.on_value_changed {
                callback(new_value);
            }

            // SPEC-HAL-210 INV-F1: Emit via ChangeWriter::set_f32
            if let Some((key, writer)) = &self.binding {
                writer.set_f32(*key, new_value);
            }
        }

        result
    }

    /// Re-evaluate only enabled host display, using the current scalar/formatter.
    fn update_value_text(&mut self) {
        if self.show_value {
            self.value_text.clear();
            if let Some(formatter) = &self.value_formatter {
                self.value_text = formatter(self.state.value);
            } else {
                use std::fmt::Write;
                let _ = write!(self.value_text, "{:.1}", self.state.value);
            }
        }
    }

    /// Use parent-resolved geometry only when this allocation is actually aligned.
    fn aligned_parts(&self) -> Option<ResolvedControlParts> {
        self.layout_parts.filter(|_| self.aligned_allocation)
    }

    /// Convert widget-local X through current body/thumb geometry and the domain.
    fn x_to_value(&self, local_x: f32) -> f32 {
        let track_w = self.aligned_parts().map_or(self.cached_paint_width.get(), |p| p.body.width);
        let thumb_d = if self.aligned_allocation { self.cached_thumb_diameter } else { self.cached_thumb_snapped.get() };
        let thumb_radius = thumb_d * 0.5;
        let usable = track_w - thumb_d;

        // Translate widget-local x to track-local x (track may be offset when
        // value field is on the left).
        let track_local_x = local_x - self.aligned_parts().map_or(self.cached_track_offset_x.get(), |p| p.body.x);
        let t = if usable > 0.0 { ((track_local_x - thumb_radius) / usable).clamp(0.0, 1.0) } else { 0.0 };
        self.domain.denormalize(t)
    }

    /// Store the construction-selected style; Pill currently follows Bar rendering.
    /// A labeled Radial control requires the trailing caption side at Layout.
    pub fn with_display_style(mut self, style: TrackDisplayStyle) -> Self {
        self.display_style = style;
        self
    }

    /// Replace only stored style, without invalidation or geometry/session repair.
    /// Supported selection remains construction-time under HAL278; this existing
    /// setter is not adoption of Draft HAL319 runtime transitions.
    pub fn set_display_style(&mut self, style: TrackDisplayStyle) {
        self.display_style = style;
    }

    /// Constrain a programmatic scalar and refresh optional host-painted value text.
    /// No user callback/binding, invalidation, active-draft reset or implicit child
    /// synchronization occurs; child-dependent work retains its engine owner.
    pub fn set_value(&mut self, value: f32) {
        self.state.value = self.domain.constrain(value);
        self.update_value_text();
    }

    /// Convert a local X position to a domain value for bar style (no thumb offset).
    fn x_to_value_bar(&self, local_x: f32) -> f32 {
        let track_local_x = local_x - self.aligned_parts().map_or(self.cached_track_offset_x.get(), |p| p.body.x);
        let width = self.aligned_parts().map_or(self.cached_paint_width.get(), |p| p.body.width);
        let t = (track_local_x / width).clamp(0.0, 1.0);
        self.domain.denormalize(t)
    }

    /// Read only the current resolved numeric slot, or zero when absent.
    fn value_field_rect(&self) -> RectF {
        self.layout_parts.and_then(|p| p.value).unwrap_or(RectF::zero())
    }

    /// Map admitted touch geometry through the existing scalar-event owner.
    fn set_touch_track_value(&mut self, cx: &mut EventContext, position: Point) {
        if !self.aligned_body_has_travel() {
            return;
        }

        if self.value_editing {
            self.cancel_value_edit();
        }

        let value = match self.display_style {
            TrackDisplayStyle::Track => self.x_to_value(position.x),
            TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => self.x_to_value_bar(position.x),
            TrackDisplayStyle::Radial => self.angle_to_value(position.x, position.y, self.cached_track_length),
        };

        self.on_semantic_event(SliderEvent::SetValue(value));
        cx.invalidate_paint();
    }

    /// Check current aligned body travel without inventing a replacement allocation.
    fn aligned_body_has_travel(&self) -> bool {
        self.aligned_parts()
            .is_none_or(|p| p.body.width > if self.display_style == TrackDisplayStyle::Track { self.cached_thumb_diameter } else { 0.0 })
    }

    /// Read the Layout-owned caption region for ordinary label/input policy.
    fn label_rect(&self) -> Option<RectF> {
        self.layout_parts.and_then(|p| p.label)
    }

    /// Paint owned caption/idle numeric text; active entry belongs to the real child.
    fn paint_label(&self, cx: &mut PaintContext, rect: RectF) {
        let theme = cx.theme;

        if let (Some(label_text), Some(label_rect)) = (&self.label, self.label_rect()) {
            let run = theme.ui_body(theme.typography.font_size).shape(cx.text_engine, label_text);
            let text_color = theme.field_caption_color(self.state.disabled);
            cx.text_engine
                .draw(&run, rect.x + label_rect.x, rect.y + label_rect.y, text_color, LAYER_CONTENT, cx.scene);
        }

        if let Some(value) = self.layout_parts.and_then(|p| p.value) {
            let font_size = theme.typography.input_font_size;
            let value_rect = RectF::new(rect.x + value.x, rect.y + value.y, value.width, value.height);
            let field_state = if self.state.disabled {
                ControlChromeState::Disabled
            } else if self.value_editing && cx.has_capture() {
                ControlChromeState::Captured
            } else {
                ControlChromeState::Idle
            };
            let standalone = cx.cell_editor_presentation() == crate::core::appearance::CellEditorPresentation::Standalone;
            let style = if standalone { theme.ordinary_input_chrome(field_state) } else { theme.input_chrome(field_state) };
            let recipe = standalone.then(|| theme.input_surface_recipe(&style)).flatten();
            let emphasized = field_state == ControlChromeState::Captured;

            if recipe.is_some() {
                crate::widgets::text_field::paint_bounded_input_surface(cx, value_rect, &style, emphasized, recipe.as_ref());
            } else {
                crate::widgets::text_field::paint_input_surface(cx, value_rect, &style, emphasized);
            }

            if !self.value_editing && !self.value_text.is_empty() {
                let font = theme.ui_value(font_size);
                let run = font.shape(cx.text_engine, &self.value_text);
                let centered_x = value_rect.x + (value_rect.width - run.width) / 2.0;
                let metrics = font.run_metrics(cx.text_engine, &run, None).expect("Slider value metrics");
                let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
                let text_color = if self.state.disabled { theme.colors.typography.muted } else { theme.colors.typography.primary };
                cx.text_engine
                    .draw(&run, centered_x, baseline_y - metrics.ascent, text_color, LAYER_CONTENT + 3 + u32::from(recipe.is_some()), cx.scene);
            }
        }
    }

    /// Resolve the existing theme focus/Capture stroke without new geometry policy.
    fn focus_cue_width(cx: &PaintContext, captured: bool) -> f32 {
        let chrome = cx.theme.control_chrome(
            ControlChromeCategory::TrackRange,
            if captured { ControlChromeState::Captured } else { ControlChromeState::Focused },
            ControlValidationState::Neutral,
        );
        if captured && chrome.focus_width == cx.theme.focus_ring.focused_width {
            chrome.focus_width + cx.one_px()
        } else {
            chrome.focus_width
        }
    }

    /// Read current local drag/framework Capture facts, excluding numeric editing.
    fn track_is_active(&self, cx: &PaintContext) -> bool {
        !self.state.disabled && !self.value_editing && (self.state.active || cx.has_capture())
    }

    /// Paint the existing bounded authority cue from current qualified appearance.
    fn paint_focus_cue(&self, cx: &mut PaintContext, target: RectF, bounds: RectF) {
        let track = self.display_style == TrackDisplayStyle::Track;
        let captured = track && cx.has_capture();

        if self.state.disabled || self.value_editing || (!track && self.track_is_active(cx)) || (!captured && !cx.has_focus_cue()) {
            return;
        }

        if track && cx.theme.ordinary_control_focus() {
            if let Some(recipe) = cx.theme.slider_track_recipe() {
                paint_stock_track_indicator(cx, target, recipe, LAYER_CONTENT + 6);
                return;
            }
        }

        let chrome = cx.theme.control_chrome(
            ControlChromeCategory::TrackRange,
            if captured { ControlChromeState::Captured } else { ControlChromeState::Focused },
            ControlValidationState::Neutral,
        );
        let width = Self::focus_cue_width(cx, captured);

        // Keep the Track cue separate from the thumb fill.
        let gap = if track { 2.0 * cx.one_px() } else { 0.0 };
        let outset = width + gap;
        let expanded = target.expand(outset);
        let cue_rect =
            if expanded.left() >= bounds.left() && expanded.right() <= bounds.right() && expanded.top() >= bounds.top() && expanded.bottom() <= bounds.bottom()
            {
                expanded
            } else {
                let Some(clipped) = expanded.intersection(&bounds) else {
                    return;
                };
                clipped
            };
        let radius = match self.display_style {
            TrackDisplayStyle::Track => target.height * 0.5,
            TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => 0.0,
            TrackDisplayStyle::Radial => chrome.radius,
        };
        let cue_radius = (radius + outset).min(cue_rect.width.min(cue_rect.height) * 0.5);
        cx.scene.push_border_rounded_rect(
            cue_rect,
            if captured { cx.theme.focus_ring.capture_color } else { chrome.focus_color },
            width,
            RoundedCorners::uniform(cue_radius),
            crate::core::paint::LAYER_FOCUS + 1,
            None,
        );
    }

    /// Consume resolved geometry and stock material without changing the scalar.
    fn paint_track_style(&self, cx: &mut PaintContext, rect: RectF) {
        if !self.aligned_body_has_travel() {
            self.paint_label(cx, rect);
            return;
        }

        let theme = cx.theme;
        let geom = &theme.geometry.slider;
        let recipe = theme.slider_track_recipe();
        let accent = recipe.map_or_else(|| theme.track_accent_colors(false).0, |recipe| recipe.fill);

        let _track_length = geom.track_length;
        let track_thickness = geom.track_thickness;
        let thumb_diameter = geom.thumb_diameter;

        // Track centered vertically
        let track_y = rect.y + (rect.height - track_thickness) * 0.5;

        // SPEC-HAL-093 v3: per-coordinate snap to physical pixel grid;
        // 1-physical-pixel sunken sculpted border (input control).
        let scale = cx.scale_factor;
        let one_px = cx.one_px();

        let parts = self.layout_parts.expect("Slider must be laid out before Paint");
        let actual_track_w = parts.body.width;
        let track_x = rect.x + parts.body.x;

        let slot_left = snap_to_physical(track_x, scale);
        let by = snap_to_physical(track_y, scale);
        let slot_right = snap_to_physical(track_x + actual_track_w, scale);
        let bb = snap_to_physical(track_y + track_thickness, scale);
        let thumb_y_logical = rect.y + (rect.height - thumb_diameter) * 0.5;
        let thumb_y_snapped = snap_to_physical(thumb_y_logical, scale);
        let thumb_diameter_snapped = snap_to_physical(rect.y + (rect.height + thumb_diameter) * 0.5, scale) - thumb_y_snapped;
        // Keep the cue outside the visible track, with the thumb touching
        // each visible endpoint. Label/value placement retains the outer slot.
        // SPEC-HAL-012 INV-012-DESKTOP-CONTROLS. The new cue and paint
        // silhouette do not participate in this existing hit/center inset.
        let cue_outset = if theme.is_dark() && theme.ordinary_control_focus() {
            1.0 + 3.0 * one_px
        } else {
            Self::focus_cue_width(cx, false).max(Self::focus_cue_width(cx, true)) + 2.0 * one_px
        };
        let inset = if self.aligned_allocation {
            0.0
        } else {
            ((cue_outset / one_px).ceil() * one_px).min(((slot_right - slot_left - thumb_diameter_snapped) * 0.5).max(0.0))
        };
        let bx = slot_left + inset;
        let br = slot_right - inset;
        let bw = br - bx;
        let bh = bb - by;
        let snapped_track = RectF::new(bx, by, bw, bh);

        // Cache the actual rendered track width and offset for handle_event pointer mapping.
        if !self.aligned_allocation {
            self.cached_paint_width.set(bw);
            self.cached_track_offset_x.set(bx - rect.x);
            self.cached_thumb_snapped.set(thumb_diameter_snapped);
        }

        paint_track_well(cx, snapped_track, bh * 0.5, 2);

        // Thumb (raised — circular, snapped position)
        let t = self.thumb_render_t.get();
        let thumb_travel = (bw - thumb_diameter_snapped).max(0.0);
        let thumb_x = bx + thumb_travel * t;
        let thumb_x_snapped = snap_to_physical(thumb_x, scale);

        // Filled portion of track (from track start to thumb center)
        let thumb_center_x = thumb_x_snapped + thumb_diameter_snapped * 0.5;
        let fill_width = thumb_center_x - bx;
        if fill_width > 0.0 {
            let fill_rect = RectF::new(bx, by, fill_width, bh);
            let fill_color = if self.state.disabled { theme.colors.borders.default } else { accent };
            paint_track_extent(cx, fill_rect, bh * 0.5, fill_color, self.state.disabled, 4);
        }

        let hit_thumb = RectF::new(thumb_x_snapped, thumb_y_snapped, thumb_diameter_snapped, thumb_diameter_snapped);
        let thumb_rect = if recipe.is_some() && cx.theme.is_dark() {
            stock_thumb_rect(hit_thumb.center(), rect)
        } else {
            hit_thumb
        };
        let thumb_color = if self.state.disabled { theme.colors.typography.muted } else { accent };

        if let Some(recipe) = recipe.filter(|_| !self.state.disabled || theme.is_dark()) {
            paint_stock_track_thumb(cx, thumb_rect, recipe, self.hover.value, self.state.disabled, 5);
        } else {
            paint_track_thumb(cx, thumb_rect, thumb_color, false, self.state.disabled, 5);
        }

        self.paint_focus_cue(cx, thumb_rect, rect);
        self.paint_label(cx, rect);
    }

    /// Paint the existing Bar/Pill body and tab, retaining their current Z owners.
    fn paint_bar_style(&self, cx: &mut PaintContext, rect: RectF) {
        if !self.aligned_body_has_travel() {
            self.paint_label(cx, rect);
            return;
        }

        let theme = cx.theme;
        let geom = &theme.geometry.track_bar;
        let (accent, accent_hover) = theme.track_accent_colors(cx.has_capture() && !self.value_editing);
        let bar_height = geom.bar_height;

        let bar_y = rect.y + (rect.height - bar_height) * 0.5;

        // SPEC-HAL-093 v3: per-coordinate snap to physical pixel grid;
        // 1-physical-pixel sunken sculpted border (input control).
        let scale = cx.scale_factor;
        let one_px = cx.one_px();

        let parts = self.layout_parts.expect("Slider must be laid out before Paint");
        let actual_track_w = parts.body.width;
        let track_x = rect.x + parts.body.x;

        let bx = snap_to_physical(track_x, scale);
        let by = snap_to_physical(bar_y, scale);
        let br = snap_to_physical(track_x + actual_track_w, scale);
        let bb = snap_to_physical(bar_y + bar_height, scale);
        let bw = br - bx;
        let bh = bb - by;
        if !self.aligned_allocation {
            self.cached_paint_width.set(bw);
            self.cached_track_offset_x.set(track_x - rect.x);
        }

        let snapped_bar = RectF::new(bx, by, bw, bh);

        // Background fill
        cx.scene.push_rect(snapped_bar, theme.colors.surfaces.content, 1, None);

        // Sunken border: shadow top-left, highlight bottom-right
        let shadow = theme.colors.borders.shadow;
        let highlight = theme.colors.borders.highlight;
        cx.scene.push_rect(RectF::new(bx, by, bw, one_px), shadow, 2, None);
        cx.scene.push_rect(RectF::new(bx, by + one_px, one_px, bh - 2.0 * one_px), shadow, 2, None);
        cx.scene.push_rect(RectF::new(bx, bb - one_px, bw, one_px), highlight, 2, None);
        cx.scene
            .push_rect(RectF::new(br - one_px, by + one_px, one_px, bh - 2.0 * one_px), highlight, 2, None);

        // Fill from left to value position
        let t = self.thumb_render_t.get();
        let fill_x = t * bw;
        if fill_x > 0.0 {
            let fill_rect = RectF::new(bx, bar_y, fill_x, bar_height);
            // Existing hover/press and navigation emphasis modulate the palette
            // already qualified for this owner's keyboard Capture.
            let focus_emphasis = if self.track_is_active(cx) {
                1.0
            } else if !self.value_editing && cx.has_focus_cue() {
                0.5
            } else {
                0.0
            };
            let fill_color = if self.state.disabled {
                theme.colors.borders.default
            } else {
                let blend = self.hover.value.max(focus_emphasis);
                accent.lerp(accent_hover, blend)
            };
            paint_track_fill(cx, fill_rect, 0.0, fill_color, self.state.disabled, 3);
        }

        // Handle: vertical edge tab at value position
        let handle_w = 4.0;
        let handle_overhang = 3.0;
        let handle_x = bx + fill_x;
        let handle_color = if self.state.disabled {
            theme.colors.typography.muted
        } else if self.track_is_active(cx) {
            accent
        } else {
            theme.colors.borders.strong
        };
        let handle_rect = RectF::new(handle_x - handle_w * 0.5, bar_y - handle_overhang, handle_w, bar_height + handle_overhang * 2.0);
        let painted_handle = if self.track_is_active(cx) { handle_rect.expand(handle_w * 0.25) } else { handle_rect };
        cx.scene.push_rect(painted_handle, handle_color, 4, None);

        self.paint_focus_cue(cx, handle_rect, rect);
        self.paint_label(cx, rect);
    }

    /// Paint the current angular body; numeric value and editor policy stay host-owned.
    fn paint_radial_style(&self, cx: &mut PaintContext, rect: RectF) {
        let theme = cx.theme;
        let (accent, accent_hover) = theme.track_accent_colors(cx.has_capture() && !self.value_editing);
        let body = self.layout_parts.expect("Slider must be laid out before Paint").body;
        let size = body.width;
        let track_offset_x = body.x;
        let track_x = rect.x + track_offset_x;

        let track_color = theme.colors.surfaces.content;
        // Keyboard Capture selects its own palette; hover/press and navigation
        // only modulate the current palette through the existing emphasis.
        // INV-FC-NO-NEW-GEOMETRY: same `fill_color` value used by the same
        // `push_radial_gauge` call — no new primitive.
        let focus_emphasis = if self.track_is_active(cx) {
            1.0
        } else if !self.value_editing && cx.has_focus_cue() {
            0.5
        } else {
            0.0
        };
        let fill_color = if self.state.disabled {
            theme.colors.borders.default
        } else {
            let blend = self.hover.value.max(focus_emphasis);
            accent.lerp(accent_hover, blend)
        };

        let fill = self.thumb_render_t.get();
        let gauge_rect = RectF::new(track_x, rect.y, size, size);
        let empty_zones = [(0.0, 0.0, [0.0; 4]); 4];
        cx.scene.push_radial_gauge(
            gauge_rect,
            fill,
            if self.track_is_active(cx) { 0.20 } else { 0.15 },
            track_color,
            fill_color,
            fill_color,
            0.0,
            1.0,
            0.0,
            0,
            0,
            0,
            empty_zones,
            0,
            0,
            0.0,
            0.0,
            [0.0; 4],
            2,
            None,
        );

        self.paint_focus_cue(cx, gauge_rect, rect);
        self.cached_track_offset_x.set(track_offset_x);
        self.paint_label(cx, rect);
    }

    /// Choose the longer formatted endpoint by byte length, preferring min on a tie.
    /// Layout measures that one string, not every glyph width/intermediate value.
    fn max_value_text(&self) -> String {
        if let Some(fmt) = &self.value_formatter {
            let a = fmt(self.domain.min);
            let b = fmt(self.domain.max);
            if a.len() >= b.len() { a } else { b }
        } else {
            let a = format!("{:.1}", self.domain.min);
            let b = format!("{:.1}", self.domain.max);
            if a.len() >= b.len() { a } else { b }
        }
    }

    /// Enter direct-edit mode for the value field.
    fn enter_value_edit(&mut self, cx: &mut EventContext) {
        self.value_editing = true;
        self.value_entry_pending = true;
        self.value_edit_start = self.state.value;

        // The existing Slider owner requests Capture for the editor's caret and keys.
        cx.request_keyboard_capture();
        if cx
            .request_composite_edit(
                CompositeEditOperation::SeedForEntry {
                    text:       self.value_text.clone(),
                    select_all: true,
                },
                CompositeHostContinuation::Slider(CompositeSliderContinuation::Entry),
            )
            .is_err()
        {
            self.value_editing = false;
            self.value_entry_pending = false;
        }

        // The engine settles the child seed before the ordinary Layout pass.
        cx.invalidate_layout();
    }

    /// Stage the engine's current-input child operation; admission is not a child result.
    fn forward_value_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        let _ = (event, phase);
        cx.request_composite_edit(CompositeEditOperation::ForwardCurrentInput, CompositeHostContinuation::Slider(CompositeSliderContinuation::Input))
            .is_ok()
    }

    /// End host edit mode, parse/constrain the qualified draft and emit only a change.
    fn commit_value_edit_text(&mut self, text: &str) {
        self.value_editing = false;

        if let Ok(parsed) = text.trim().parse::<f32>() {
            let clamped = self.domain.constrain(parsed);

            if (clamped - self.state.value).abs() > f32::EPSILON {
                self.state.value = clamped;
                self.update_value_text();
                if let Some(cb) = &mut self.on_value_changed {
                    cb(self.state.value);
                }

                if let Some((key, writer)) = &self.binding {
                    writer.set_f32(*key, self.state.value);
                }
            }
        }
    }

    /// Cancel value edit: revert to value at edit start.
    fn cancel_value_edit(&mut self) {
        self.value_editing = false;
        self.state.value = self.value_edit_start;
        self.update_value_text();
    }

    /// Convert pointer position to domain value for radial style (angular mapping).
    fn angle_to_value(&self, local_x: f32, local_y: f32, size: f32) -> f32 {
        let center_x = self.cached_track_offset_x.get() + size * 0.5;
        let center_y = size * 0.5;
        let dx = local_x - center_x;
        let dy = local_y - center_y;
        let angle = f32::atan2(-dx, dy); // top-center = 0, clockwise
        let norm = (angle + std::f32::consts::PI) / (2.0 * std::f32::consts::PI);
        self.domain.denormalize(norm.clamp(0.0, 1.0))
    }
}

/// Construct the ordinary 0..100 Track control at its minimum, with no value display.
impl Default for Slider {
    fn default() -> Self {
        Self::new(0.0, 100.0)
    }
}

impl WidgetDowncast for Slider {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Slider {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let geom = &cx.theme.geometry.slider;
        self.layout_parts = None;
        self.aligned_allocation = false;
        self.cached_label_rect = self.label.as_ref().map(|label_text| {
            let font_size = cx.theme.typography.font_size;
            let font = cx.theme.ui_body(font_size);
            let run = font.shape(cx.text_engine, label_text);
            let metrics = font.run_metrics(cx.text_engine, &run, None).expect("Slider caption metrics");
            RectF::new(
                geom.label_gap,
                compute_control_text_baseline_y(0.0, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset) - metrics.ascent,
                run.width,
                metrics.ascent + metrics.descent,
            )
        });
        self.cached_part_width = self.cached_label_rect.map_or(0.0, |rect| rect.x + rect.width);

        if self.display_style == TrackDisplayStyle::Radial {
            assert!(self.label_side == SliderLabelSide::Right || self.label.is_none(), "Slider left captions require a horizontal display style");
            let size = cx.theme.geometry.track_bar.bar_height * 2.0;
            self.cached_track_length = size;
            self.cached_thumb_diameter = geom.thumb_diameter;
            let mut total_width = size;
            let mut value_width = 0.0;
            let mut height = size;
            if self.label.is_some() || self.show_value {
                let font_size = if self.show_value {
                    cx.theme.typography.input_font_size.max(cx.theme.typography.font_size)
                } else {
                    cx.theme.typography.font_size
                };
                let font = if self.show_value { cx.theme.ui_value(font_size) } else { cx.theme.ui_body(font_size) };
                let metrics = font.metrics(cx.text_engine);
                let label_height = metrics.ascent + metrics.descent;
                height = height.max(label_height);
                if let Some(fit) = cx.theme.field_control_fit().filter(|_| self.show_value) {
                    let line = compute_control_line_height(cx.theme.typography.line_height, &metrics, cx.theme.typography.baseline_offset);
                    height = height.max(fit.natural_height(line));
                }
            }

            if let Some(label_rect) = self.cached_label_rect {
                total_width += label_rect.x + label_rect.width;
            }

            if self.show_value {
                let max_text = self.max_value_text();
                let font_size = cx.theme.typography.input_font_size;
                let padding_x = cx.theme.geometry.text_field.padding_x;
                self.cached_font_size = font_size;
                self.cached_text_field_padding_x = padding_x;
                let (text_w, _) = cx.theme.ui_value(font_size).measure(cx.text_engine, &max_text);
                let value_field_width = text_w + padding_x * 2.0;
                value_width = value_field_width;
                self.cached_part_width += geom.label_gap + value_field_width;
                total_width += geom.label_gap + value_field_width;
            }

            let width = total_width.clamp(constraints.min_width, constraints.max_width);
            let height = height.clamp(constraints.min_height, constraints.max_height);
            self.layout_bounds.set(Size::new(width, height));

            let body_x = if self.show_value && self.value_field_side == ValueFieldSide::Left {
                value_width + geom.label_gap
            } else {
                0.0
            };
            let label = self.cached_label_rect.map(|mut label| {
                label.x += body_x + size;
                label.y += height * 0.5;
                label
            });
            let value = self.show_value.then(|| {
                RectF::new(
                    if self.value_field_side == ValueFieldSide::Left {
                        0.0
                    } else {
                        body_x + size + self.cached_label_rect.map_or(0.0, |r| r.x + r.width) + geom.label_gap
                    },
                    0.0,
                    value_width,
                    height,
                )
            });
            self.layout_parts = Some(ResolvedControlParts {
                body: RectF::new(body_x, 0.0, size, size),
                label,
                value,
            });

            if let Some(value) = value {
                self.value_field
                    .layout(cx, Constraints::tight(Size::new(value.width, value.height)), value.x, value.y);
            }

            return LayoutResult::fit(self.layout_bounds.get());
        }

        let track_height = match self.display_style {
            TrackDisplayStyle::Track => geom.thumb_diameter, // Height accommodates thumb
            TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => cx.theme.geometry.track_bar.bar_height,
            TrackDisplayStyle::Radial => unreachable!(),
        };
        let track_width = geom.track_length;

        // Cache geometry for handle_event (no theme access in EventContext).
        // The final parent allocation is resolved below before child Layout.
        self.cached_track_length = track_width;
        self.cached_thumb_diameter = geom.thumb_diameter;

        // SPEC-HAL-210 INV-D1: Layout accounts for track + label + value label
        let mut total_width = track_width;
        let mut height = track_height.max(cx.theme.geometry.text_field.height);

        if self.label.is_some() || self.show_value {
            let font_size = if self.show_value {
                cx.theme.typography.input_font_size.max(cx.theme.typography.font_size)
            } else {
                cx.theme.typography.font_size
            };
            let font = if self.show_value { cx.theme.ui_value(font_size) } else { cx.theme.ui_body(font_size) };
            let metrics = font.metrics(cx.text_engine);
            let label_height = metrics.ascent + metrics.descent;
            height = height.max(label_height);
            if let Some(fit) = cx.theme.field_control_fit().filter(|_| self.show_value) {
                let line = compute_control_line_height(cx.theme.typography.line_height, &metrics, cx.theme.typography.baseline_offset);
                height = height.max(fit.natural_height(line));
            }
        }

        if let Some(label_rect) = self.cached_label_rect {
            total_width += label_rect.x + label_rect.width;
        }

        if self.show_value {
            let max_text = self.max_value_text();
            let font_size = cx.theme.typography.input_font_size;
            let padding_x = cx.theme.geometry.text_field.padding_x;
            self.cached_font_size = font_size;
            self.cached_text_field_padding_x = padding_x;
            let (text_w, _) = cx.theme.ui_value(font_size).measure(cx.text_engine, &max_text);
            let value_field_width = text_w + padding_x * 2.0;
            self.cached_part_width += geom.label_gap + value_field_width;
            total_width += geom.label_gap + value_field_width;
        }

        let requirements = ControlPartsRequirements {
            leading: ControlSideRequirements {
                label: self
                    .cached_label_rect
                    .filter(|_| self.label_side == SliderLabelSide::Left)
                    .map(|r| ControlPartRequirement {
                        width: r.width,
                        gap:   geom.label_gap,
                    }),
                value: (self.show_value && self.value_field_side == ValueFieldSide::Left).then_some(ControlPartRequirement {
                    width: self.cached_part_width - self.cached_label_rect.map_or(0.0, |r| r.x + r.width) - geom.label_gap,
                    gap:   geom.label_gap,
                }),
            },
            trailing: ControlSideRequirements {
                label: self
                    .cached_label_rect
                    .filter(|_| self.label_side == SliderLabelSide::Right)
                    .map(|r| ControlPartRequirement {
                        width: r.width,
                        gap:   geom.label_gap,
                    }),
                value: (self.show_value && self.value_field_side == ValueFieldSide::Right).then_some(ControlPartRequirement {
                    width: self.cached_part_width - self.cached_label_rect.map_or(0.0, |r| r.x + r.width) - geom.label_gap,
                    gap:   geom.label_gap,
                }),
            },
            body_width: track_width,
            height,
        };
        let size = constraints.constrain(Size::new(total_width, height));
        let columns = match cx.control_parts_request() {
            Some(ControlPartsRequest::Measure) => {
                cx.report_control_parts(requirements);
                crate::core::layout::ControlPartColumns::with_trailing_order(
                    size.width,
                    requirements.leading,
                    requirements.trailing,
                    crate::core::layout::ControlTrailingOrder::LabelThenValue,
                )
            }
            Some(ControlPartsRequest::Arrange(columns)) => {
                self.aligned_allocation = true;
                columns
            }
            None if self.label_side == SliderLabelSide::Left && self.label.is_some() => {
                self.aligned_allocation = true;
                crate::core::layout::ControlPartColumns::new(size.width, requirements.leading, requirements.trailing)
            }
            None => crate::core::layout::ControlPartColumns::with_trailing_order(
                size.width,
                requirements.leading,
                requirements.trailing,
                crate::core::layout::ControlTrailingOrder::LabelThenValue,
            ),
        };
        let mut parts = columns.resolve(requirements, size.height);

        if let (Some(label), Some(measured)) = (parts.label.as_mut(), self.cached_label_rect) {
            label.y = measured.y + size.height * 0.5;
            label.height = measured.height;
        }

        self.cached_track_length = parts.body.width;

        if let Some(value) = parts.value {
            self.value_field
                .layout(cx, Constraints::tight(Size::new(value.width, value.height)), value.x, value.y);
        }

        self.layout_parts = Some(parts);
        self.layout_bounds.set(size);

        LayoutResult::new(size, Size::new(columns.content_width().max(size.width), height.max(size.height)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Consume the thumb position animation.
        {
            let _allow = crate::core::rect_authority::AllowPaintMutationGuard::enter();
            if let Some(handle) = self.thumb_anim.get() {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    self.thumb_render_t.set(value);
                } else {
                    self.thumb_anim.set(None);
                    self.thumb_render_t.set(self.domain.normalize(self.state.value));
                }
            } else {
                self.thumb_render_t.set(self.domain.normalize(self.state.value));
            }
        }

        match self.display_style {
            TrackDisplayStyle::Track => self.paint_track_style(cx, rect),
            TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => self.paint_bar_style(cx, rect),
            TrackDisplayStyle::Radial => self.paint_radial_style(cx, rect),
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        if self.state.disabled {
            return false;
        }

        if let Event::Pointer(pe) = event {
            if self.show_value
                && !self.state.active
                && RectF::new(0.0, 0.0, self.layout_bounds.get().width, self.layout_bounds.get().height).contains(Point::new(pe.local_pos.0, pe.local_pos.1))
                && self.value_field_rect().contains(Point::new(pe.local_pos.0, pe.local_pos.1))
            {
                cx.request_cursor(crate::core::event::CursorIcon::Text);
            }
        }

        // Enter/Escape retain host policy. Other eligible input stages the existing
        // engine transaction; its qualified child result returns via resume_composite.
        // Track input keeps the current cancel/fallthrough policy.
        if self.value_editing {
            if let Event::Key(ke) = event {
                if ke.is_down {
                    match ke.key_code {
                        KeyCode::Enter => {
                            let _ = cx.request_composite_edit(
                                CompositeEditOperation::ObserveAndActivity,
                                CompositeHostContinuation::Slider(CompositeSliderContinuation::Commit),
                            );
                            return true;
                        }
                        KeyCode::Escape => {
                            self.cancel_value_edit();
                            return true;
                        }
                        _ => {}
                    }
                }
            }

            // Gate pointer events: only forward to value_field if the
            // pointer is inside the value field rect. Clicks outside
            // cancel edit and fall through to normal slider handling.
            if let Event::Pointer(pe) = event {
                let (local_x, local_y) = pe.local_pos;
                let vr = self.value_field_rect();
                if (vr.width > 0.0 && vr.contains(Point::new(local_x, local_y)))
                    || (cx.has_pointer_capture() && matches!(pe.kind, PointerEventKind::Move | PointerEventKind::Up))
                {
                    // Escape preserves the draft while releasing Capture.
                    // A new primary press must reacquire the real host authority,
                    // including fused double/triple presses, before child input.
                    if cx.keyboard_mode == KeyboardAuthorityMode::Navigation
                        && pe.button == Some(PointerButton::Primary)
                        && matches!(pe.kind, PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick)
                    {
                        cx.request_keyboard_capture();
                    }

                    // Click inside value field → forward to TextField
                    if self.forward_value_event(cx, event, phase) {
                        return true;
                    }
                } else if pe.kind == PointerEventKind::Down || pe.kind == PointerEventKind::DoubleClick {
                    // Click outside value field → cancel edit, fall through
                    // to normal slider handling (track click, drag, etc.)
                    self.cancel_value_edit();
                    // DON'T return — fall through to the match event below
                }

                // Move/Up outside value field during editing: ignore
                // (fall through to normal handler)
            } else {
                // Non-pointer events (Key not handled above, Text, etc.)
                // → forward to value_field
                if self.forward_value_event(cx, event, phase) {
                    return true;
                }
            }
        }

        match event {
            Event::Pointer(pe) => {
                // SPEC-HAL-210 INV-D3: Full-area hit testing
                let (local_x, local_y) = pe.local_pos;
                let bounds = self.layout_bounds.get();
                let inside = local_x >= 0.0 && local_x <= bounds.width && local_y >= 0.0 && local_y <= bounds.height;

                match pe.kind {
                    PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }

                        if inside {
                            if self.show_value {
                                let vr = self.value_field_rect();
                                if vr.width > 0.0 && vr.contains(Point::new(local_x, local_y)) {
                                    self.on_semantic_event(SliderEvent::FocusGain);
                                    self.enter_value_edit(cx);
                                    // Entry keeps select-all; later presses place the caret.
                                    return true;
                                }
                            }

                            if self.label_rect().is_some_and(|rect| rect.contains(Point::new(local_x, local_y))) {
                                self.on_semantic_event(SliderEvent::FocusGain);
                                return true;
                            }

                            if let Some(parts) = self.aligned_parts() {
                                if !self.aligned_body_has_travel() || !parts.body.contains(Point::new(local_x, local_y)) {
                                    return false;
                                }
                            }

                            // Pointer down on slider proper exits any in-progress edit (revert).
                            if self.value_editing {
                                self.cancel_value_edit();
                            }
                            self.on_semantic_event(SliderEvent::FocusGain);
                            self.state.active = true;

                            // SPEC-HAL-210 INV-B1: Set value on click position
                            let raw = match self.display_style {
                                TrackDisplayStyle::Track => self.x_to_value(local_x),
                                TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => self.x_to_value_bar(local_x),
                                TrackDisplayStyle::Radial => self.angle_to_value(local_x, local_y, self.cached_track_length),
                            };
                            self.on_semantic_event(SliderEvent::SetValue(raw));

                            cx.capture_pointer(PointerButton::Primary);
                            if self.display_style == TrackDisplayStyle::Track {
                                if let Some(handle) = self.thumb_anim.take() {
                                    cx.cancel_animation(handle);
                                }

                                if pe.pointer_type == crate::core::event::PointerType::Mouse && pe.id == crate::core::event::PointerId::MOUSE {
                                    cx.request_cursor(crate::core::event::CursorIcon::Hidden);
                                }
                            } else {
                                let keep_alive = Animation {
                                    from:     0.0,
                                    to:       1.0,
                                    duration: 3600.0,
                                    easing:   Easing::Linear,
                                };

                                if let Some(handle) = cx.start_animation(keep_alive) {
                                    self.drag_anim.set(Some(handle));
                                }
                            }

                            true
                        } else {
                            false
                        }
                    }

                    // SPEC-HAL-210 INV-B2: Drag is continuous intent
                    PointerEventKind::Move => {
                        if self.state.active {
                            if !self.aligned_body_has_travel() {
                                return false;
                            }

                            self.thumb_anim.set(None);
                            let raw = match self.display_style {
                                TrackDisplayStyle::Track => self.x_to_value(local_x),
                                TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => self.x_to_value_bar(local_x),
                                TrackDisplayStyle::Radial => self.angle_to_value(local_x, local_y, self.cached_track_length),
                            };
                            self.on_semantic_event(SliderEvent::SetValue(raw));
                            if self.display_style == TrackDisplayStyle::Track
                                && pe.pointer_type == crate::core::event::PointerType::Mouse
                                && pe.id == crate::core::event::PointerId::MOUSE
                                && cx.has_pointer_capture()
                            {
                                cx.request_cursor(crate::core::event::CursorIcon::Hidden);
                            }
                            true
                        } else {
                            false
                        }
                    }
                    PointerEventKind::Up => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }

                        if self.state.active {
                            self.state.active = false;
                            self.drag_anim.set(None);
                            self.thumb_anim.set(None);
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            }

            // SPEC-HAL-210 INV-B3: Keyboard parity
            Event::Key(ke) if ke.is_down => {
                if !self.value_editing {
                    match ke.key_code {
                        KeyCode::Right => {
                            if cx.keyboard_mode != KeyboardAuthorityMode::Capture {
                                return false;
                            }

                            if self.state.focused {
                                let old_t = self.thumb_render_t.get();
                                self.on_semantic_event(SliderEvent::Adjust(self.domain.small_delta()));
                                let new_t = self.domain.normalize(self.state.value);
                                if (new_t - old_t).abs() > 0.001 {
                                    let anim = Animation {
                                        from:     old_t,
                                        to:       new_t,
                                        duration: 0.08,
                                        easing:   Easing::EaseOut,
                                    };

                                    if let Some(handle) = cx.start_animation(anim) {
                                        self.thumb_anim.set(Some(handle));
                                    }
                                }

                                return true;
                            }
                            return false;
                        }
                        KeyCode::Left => {
                            if cx.keyboard_mode != KeyboardAuthorityMode::Capture {
                                return false;
                            }

                            if self.state.focused {
                                let old_t = self.thumb_render_t.get();
                                self.on_semantic_event(SliderEvent::Adjust(-self.domain.small_delta()));
                                let new_t = self.domain.normalize(self.state.value);
                                if (new_t - old_t).abs() > 0.001 {
                                    let anim = Animation {
                                        from:     old_t,
                                        to:       new_t,
                                        duration: 0.08,
                                        easing:   Easing::EaseOut,
                                    };

                                    if let Some(handle) = cx.start_animation(anim) {
                                        self.thumb_anim.set(Some(handle));
                                    }
                                }

                                return true;
                            }
                            return false;
                        }
                        KeyCode::PageUp => {
                            if self.state.focused {
                                let old_t = self.thumb_render_t.get();
                                self.on_semantic_event(SliderEvent::Adjust(self.domain.large_delta()));
                                let new_t = self.domain.normalize(self.state.value);
                                if (new_t - old_t).abs() > 0.001 {
                                    let anim = Animation {
                                        from:     old_t,
                                        to:       new_t,
                                        duration: 0.08,
                                        easing:   Easing::EaseOut,
                                    };

                                    if let Some(handle) = cx.start_animation(anim) {
                                        self.thumb_anim.set(Some(handle));
                                    }
                                }

                                return true;
                            }
                            return false;
                        }
                        KeyCode::PageDown => {
                            if self.state.focused {
                                let old_t = self.thumb_render_t.get();
                                self.on_semantic_event(SliderEvent::Adjust(-self.domain.large_delta()));
                                let new_t = self.domain.normalize(self.state.value);
                                if (new_t - old_t).abs() > 0.001 {
                                    let anim = Animation {
                                        from:     old_t,
                                        to:       new_t,
                                        duration: 0.08,
                                        easing:   Easing::EaseOut,
                                    };

                                    if let Some(handle) = cx.start_animation(anim) {
                                        self.thumb_anim.set(Some(handle));
                                    }
                                }

                                return true;
                            }
                            return false;
                        }
                        KeyCode::Home => {
                            if self.state.focused {
                                self.on_semantic_event(SliderEvent::SetValue(self.domain.min));
                                return true;
                            }
                            return false;
                        }
                        KeyCode::End => {
                            if self.state.focused {
                                self.on_semantic_event(SliderEvent::SetValue(self.domain.max));
                                return true;
                            }
                            return false;
                        }
                        _ => {}
                    }
                }

                if self.value_editing { self.forward_value_event(cx, event, phase) } else { false }
            }

            // SPEC-HAL-210 INV-B3 + SPEC-HAL-176: Plain unmodified h/l in
            // Capture mode act as small-delta decrement/increment, mirroring
            // the KeyCode::Left/Right Capture-mode behavior. h/l arrive as
            // Event::Text (not KeyDown) for unmodified letter keys per the
            // platform layer. Widget-owned interpretation in Capture mode.
            Event::Text(te) => {
                if !self.value_editing && self.state.focused && cx.keyboard_mode == KeyboardAuthorityMode::Capture && (te.text == "h" || te.text == "l") {
                    let delta = if te.text == "l" { self.domain.small_delta() } else { -self.domain.small_delta() };
                    let old_t = self.thumb_render_t.get();
                    self.on_semantic_event(SliderEvent::Adjust(delta));
                    let new_t = self.domain.normalize(self.state.value);
                    if (new_t - old_t).abs() > 0.001 {
                        let anim = Animation {
                            from:     old_t,
                            to:       new_t,
                            duration: 0.08,
                            easing:   Easing::EaseOut,
                        };

                        if let Some(handle) = cx.start_animation(anim) {
                            self.thumb_anim.set(Some(handle));
                        }
                    }
                    return true;
                }

                if self.value_editing {
                    return self.forward_value_event(cx, event, phase);
                }
                false
            }
            _ => {
                if self.value_editing {
                    self.forward_value_event(cx, event, phase)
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

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.on_semantic_event(SliderEvent::FocusGain);
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        // Focus loss reverts in-progress edit (no implicit commit).
        if self.value_editing {
            self.cancel_value_edit();
        }
        let _ = cx.request_composite_edit(CompositeEditOperation::RetireDelegation, CompositeHostContinuation::Slider(CompositeSliderContinuation::Retire));
        self.on_semantic_event(SliderEvent::FocusLoss);
    }

    fn accepts_keyboard_activation(&self) -> bool {
        false
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        // Use the ordinary control hover transition for Track as well. The
        if !self.state.disabled {
            self.hover.set_hovered(cx, true);
        }
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.hover.set_hovered(cx, false);
    }

    fn on_mount(&mut self) {
        self.hover = NumericHover::default();
        self.retiring_thumb_animations.clear();
    }

    fn needs_update(&self) -> bool {
        self.hover.needs_update() || !self.retiring_thumb_animations.is_empty()
    }

    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        self.hover.update(cx);
        if self
            .retiring_thumb_animations
            .first()
            .is_some_and(|handle| cx.sample_animation::<f32>(*handle).is_some())
        {
            for handle in self.retiring_thumb_animations.drain(..) {
                cx.cancel_animation(handle);
            }
        }
    }

    fn touch_target(&self, hit: crate::core::event::TouchHit) -> Option<crate::core::event::TouchTarget> {
        use crate::core::event::TouchTarget;
        if self.state.disabled {
            return None;
        }

        let position = hit.local_position;
        if self.show_value && self.value_field_rect().contains(position) {
            Some(TouchTarget::Editor)
        } else if self.label_rect().is_some_and(|rect| rect.contains(position)) {
            Some(TouchTarget::Control)
        } else {
            (self.aligned_body_has_travel() && self.aligned_parts().is_none_or(|parts| parts.body.contains(position))).then_some(TouchTarget::Track)
        }
    }

    fn on_touch_tap(&mut self, cx: &mut EventContext, tap: crate::core::event::TouchTap) -> bool {
        use crate::core::event::TouchTarget;
        match tap.target {
            TouchTarget::Editor if !self.value_editing => {
                self.enter_value_edit(cx);
                true
            }
            TouchTarget::Editor => cx
                .request_composite_edit(
                    CompositeEditOperation::PlaceTouchCaret { local_x: tap.local_position.x },
                    CompositeHostContinuation::Slider(CompositeSliderContinuation::Input),
                )
                .is_ok(),
            TouchTarget::Track => {
                self.set_touch_track_value(cx, tap.local_position);
                true
            }
            TouchTarget::Control => true,
            _ => false,
        }
    }

    fn gesture_surface(&self) -> &'static [crate::core::event::GestureKind] {
        &[crate::core::event::GestureKind::Drag]
    }

    fn touch_drag_axis(&self, target: crate::core::event::TouchTarget) -> Option<crate::core::event::GestureAxis> {
        use crate::core::event::GestureAxis;
        (target == crate::core::event::TouchTarget::Track).then_some(if self.display_style == TrackDisplayStyle::Radial {
            GestureAxis::Any
        } else {
            GestureAxis::Horizontal
        })
    }

    fn on_touch_drag_motion(&mut self, cx: &mut EventContext, motion: crate::core::event::TouchDragMotion) {
        self.set_touch_track_value(cx, motion.local_position);
    }

    fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, pointer: crate::core::event::PointerId, _: crate::core::event::CancellationReason) {
        if self.display_style == TrackDisplayStyle::Track && pointer == crate::core::event::PointerId::MOUSE {
            self.state.active = false;
            if let Some(handle) = self.drag_anim.take() {
                cx.cancel_animation(handle);
            }
        }
    }

    fn capture_eligible(&self) -> bool {
        !self.state.disabled
    }

    fn on_capture_enter(&mut self, cx: &mut EventContext) {
        if self.value_editing && !self.value_entry_pending {
            self.value_entry_pending = true;
            if cx
                .request_composite_edit(
                    CompositeEditOperation::SeedForEntry {
                        text:       self.value_field.text().to_owned(),
                        select_all: false,
                    },
                    CompositeHostContinuation::Slider(CompositeSliderContinuation::Entry),
                )
                .is_err()
            {
                self.value_entry_pending = false;
            }
        }
    }

    fn on_capture_leave(&mut self, cx: &mut EventContext) {
        self.value_entry_pending = false;
        let _ = cx.request_composite_edit(CompositeEditOperation::RetireDelegation, CompositeHostContinuation::Slider(CompositeSliderContinuation::Retire));
    }

    fn debug_type_name(&self) -> &'static str {
        "Slider"
    }
}

#[cfg(test)]
#[test]
fn track_availability_retires_owned_thumb_playback() {
    use crate::core::{
        animation::{AnimationContext, AnimationSample, Timeline},
        widget_tree::{WidgetAvailabilityError, WidgetTree},
    };

    let mut timeline = Timeline::new();
    timeline.update(0.0).unwrap();
    let handle = timeline.start(Animation::new(0.0_f32, 1.0, 0.08, Easing::EaseOut)).unwrap();
    let mut slider = Slider::new(0.0, 100.0).with_value(42.0);
    slider.thumb_anim.set(Some(handle));
    slider.value_editing = true;
    slider.value_edit_start = slider.value();
    slider.apply_availability_policy(false);
    assert!(!slider.value_editing);
    assert_eq!(slider.value(), 42.0);
    assert!(slider.needs_update());
    slider.update(0.0, &mut UpdateContext::new(None));
    assert!(slider.needs_update());
    slider.apply_availability_policy(true);
    slider.update(0.0, &mut UpdateContext::new(Some(AnimationContext::new(&mut timeline))));
    assert_eq!(timeline.sample::<f32>(handle), AnimationSample::Cancelled);
    assert!(!slider.needs_update());
    for style in [TrackDisplayStyle::Bar, TrackDisplayStyle::Pill, TrackDisplayStyle::Radial] {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Slider::default().with_display_style(style)), None, 0);
        assert_eq!(tree.request_widget_enabled(root, false), Err(WidgetAvailabilityError::UnsupportedWidget));
    }
}
