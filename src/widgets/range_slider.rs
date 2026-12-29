//! Retained two-endpoint control sharing SliderDomain, theme geometry and paint helpers.
//!
//! HAL278 owns construction-selected styles and HAL359 strict cross-pipeline Z.
//! HAL275 remains Draft except its explicitly adopted stock Light/Dark round-thumb
//! material, endpoint-identity and round-mouse cursor amendments. These docs describe
//! the installed paths without adopting the remaining Draft interaction proposals.
//!
//! Endpoints keep their identities and application-owned callback meaning. Pill
//! follows Bar, Radial follows Track, and center sliding does not anchor-snap.

use std::cell::Cell;

use crate::{
    core::{
        animation::{Animation, Easing, TransitionHandle},
        event::{CancellationReason, CursorIcon, Event, EventPhase, KeyCode, KeyboardAuthorityMode, PointerButton, PointerEventKind, PointerId, PointerType},
        layout::{
            Constraints, ControlPartRequirement, ControlPartsRequest, ControlPartsRequirements, ControlSideRequirements, LayoutResult, ResolvedControlParts,
        },
        math::{RectF, Size, snap_to_physical},
        paint::{LAYER_CONTENT, RoundedCorners, TrackDisplayStyle},
        text_engine::compute_control_text_baseline_y,
        theme::{ControlChromeCategory, ControlChromeState, ControlValidationState},
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
    widgets::slider::{
        NumericHover, STOCK_DARK_THUMB_SIZE, SliderDomain, paint_stock_track_indicator, paint_stock_track_thumb, paint_track_extent, paint_track_fill,
        paint_track_thumb, paint_track_well, stock_thumb_rect,
    },
};

// ============================================================================
// Handle Identity
// ============================================================================

/// Stable endpoint identity used by drag, keyboard and authority-cue state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RangeHandle {
    /// Lower endpoint; wins the existing equal-distance nearest-handle comparison.
    Low,

    /// Upper endpoint, retained as its own identity without swapping with Low.
    High,
}

// ============================================================================
// Drag Mode (SPEC-HAL-278)
// ============================================================================

/// Existing endpoint or center-drag state, separate from framework Capture ownership.
#[derive(Clone, Copy, PartialEq, Debug)]
enum DragMode {
    /// Dragging a single handle (edge resize).
    Handle(RangeHandle),

    /// Dragging a round endpoint with the primary mouse button.
    RoundMouseHandle(RangeHandle),

    /// Dragging the entire range (center-drag). Stores the grab offset in domain units
    /// (distance from the pointer's domain value to `value.low` at grab time).
    CenterSlide { grab_offset: f32 },
}

// ============================================================================
// Bar Hover Zone
// ============================================================================

/// Which zone of the bar the cursor is currently in.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum BarHoverZone {
    /// Pointer is outside the current eligible handle/center zones.
    #[default]
    None,

    /// Cursor is over the low (left) edge handle zone.
    LowEdge,

    /// Cursor is over the high (right) edge handle zone.
    HighEdge,

    /// Cursor is between the handles (center-drag zone).
    Center,
}

// ============================================================================
// Value Type
// ============================================================================

/// Raw copied endpoints, with no automatic domain or runtime ordering validation.
/// RangeSlider's configured paths apply their existing clamp/order rules; direct
/// public field construction does not grant those guarantees.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RangeValue {
    /// Supplied lower endpoint, independently writable as raw public data.
    pub low: f32,

    /// Supplied upper endpoint, independently writable as raw public data.
    pub high: f32,
}

impl RangeValue {
    /// Store both values unchanged, with only a debug assertion of low <= high.
    ///
    /// # Panics
    ///
    /// When debug assertions are enabled, panics if the ordering predicate is false.
    /// With them disabled, this constructor supplies no runtime validation.
    pub fn new(low: f32, high: f32) -> Self {
        debug_assert!(low <= high, "RangeValue: low ({}) must be <= high ({})", low, high);
        Self { low, high }
    }
}

// ============================================================================
// Widget
// ============================================================================

/// Retained range control with configured domain, stable endpoints and explicit output.
///
/// Construction and set_value use the current clamp/order policy. Changed user
/// endpoint/center movement calls the supplied callback; builders and setters do
/// not. The widget reads no application model and owns no separate text editor.
///
/// Track and its Radial fallback use round endpoint mapping. Bar/Pill also support
/// center sliding with the original grab offset; anchor matching is endpoint-only,
/// in stored declaration order. Style selection is construction-time under HAL278,
/// with the scoped adopted HAL275 amendments preserved and the rest still Draft.
pub struct RangeSlider {
    /// Fresh widget identity; actual focus/Capture belong to the framework.
    id: WidgetInternalId,

    /// Copied configured domain shared by endpoint and center-drag arithmetic.
    domain: SliderDomain,

    /// Host-owned committed endpoints; no application model is read.
    value: RangeValue,

    /// Local input gate; the admitted round-mouse terminal retains its cleanup path.
    disabled: bool,

    /// Local focus bit, not independent Capture authority.
    focused: bool,

    /// Remembered endpoint used by existing keyboard and authority-cue policy.
    focused_handle: RangeHandle,

    /// Current endpoint/center intent and any original center grab offset.
    drag_mode: Option<DragMode>,

    /// Changed-value callback; builders/programmatic setters do not invoke it.
    on_change: Option<Box<dyn FnMut(RangeValue)>>,

    /// Owned trailing caption, not an editor or child widget.
    label: Option<String>,

    /// Raw unsorted anchor declarations; first eligible match wins.
    anchors: Vec<f32>,

    /// Raw logical-pixel snap distance, initially 6.0; no validation is added.
    snap_threshold: f32,

    /// Construction-selected style: Pill uses Bar and Radial uses Track.
    display_style: TrackDisplayStyle,

    /// Current Bar/Pill edge or center hover zone.
    bar_hover_zone: BarHoverZone,

    /// Current low-edge hover presentation sample.
    low_edge_hover_t: Cell<f32>,

    /// Existing Timeline handle for low-edge hover.
    low_edge_hover_anim: Cell<Option<TransitionHandle>>,

    /// Current high-edge hover presentation sample.
    high_edge_hover_t: Cell<f32>,

    /// Existing Timeline handle for high-edge hover.
    high_edge_hover_anim: Cell<Option<TransitionHandle>>,

    /// Current center-zone hover presentation sample.
    center_hover_t: Cell<f32>,

    /// Existing Timeline handle for center-zone hover.
    center_hover_anim: Cell<Option<TransitionHandle>>,

    /// Last Layout-owned outer allocation for the input gate.
    layout_bounds: Size,

    /// Symmetric paint-only reserve inside a stock Dark Track allocation.
    track_hit_inset: f32,

    /// Resolved horizontal body length shared by mapping and paint.
    cached_track_length: f32,

    /// Parent-resolved body/caption columns when supplied by ordinary Layout.
    aligned_parts: Option<ResolvedControlParts>,

    /// Logical thumb diameter copied from current layout theme metrics.
    cached_thumb_diameter: f32,

    /// Bar/Pill endpoint hit width copied from current layout theme metrics.
    cached_handle_hit_width: f32,

    /// Whole-control hover, independent of Bar's individual drag zones.
    hover: NumericHover,

    /// Existing non-round-mouse drag-demand handle, independent of semantic values.
    drag_anim: Cell<Option<TransitionHandle>>,

    /// Paint projection of the current normalized low endpoint.
    low_render_t: Cell<f32>,

    /// Paint projection of the current normalized high endpoint.
    high_render_t: Cell<f32>,
}

impl RangeSlider {
    /// Construct an enabled Track control, constraining low then high >= low.
    /// Initially has no step, caption, anchors or callback, uses a 6-logical-pixel
    /// snap threshold and remembers Low. Raw bounds retain existing float behavior.
    pub fn new(min: f32, max: f32, low: f32, high: f32) -> Self {
        let domain = SliderDomain { min, max, step: None };
        let clamped_low = domain.constrain(low);
        let clamped_high = domain.constrain(high).max(clamped_low);

        Self {
            id: WidgetInternalId::new(),
            domain,
            value: RangeValue::new(clamped_low, clamped_high),
            disabled: false,
            focused: false,
            focused_handle: RangeHandle::Low,
            drag_mode: None,
            on_change: None,
            label: None,
            anchors: Vec::new(),
            snap_threshold: 6.0,
            display_style: TrackDisplayStyle::Track,
            bar_hover_zone: BarHoverZone::None,
            low_edge_hover_t: Cell::new(0.0),
            low_edge_hover_anim: Cell::new(None),
            high_edge_hover_t: Cell::new(0.0),
            high_edge_hover_anim: Cell::new(None),
            center_hover_t: Cell::new(0.0),
            center_hover_anim: Cell::new(None),
            layout_bounds: Size::zero(),
            track_hit_inset: 0.0,
            cached_track_length: 0.0,
            aligned_parts: None,
            cached_thumb_diameter: 0.0,
            cached_handle_hit_width: 0.0,
            hover: NumericHover::default(),
            drag_anim: Cell::new(None),
            low_render_t: Cell::new(0.0),
            high_render_t: Cell::new(0.0),
        }
    }

    /// Store a raw construction step and independently constrain both endpoints.
    /// Reuses the shared positive-step rule without callback or new validation.
    pub fn with_step(mut self, step: f32) -> Self {
        self.domain.step = Some(step);
        self.value.low = self.domain.constrain(self.value.low);
        self.value.high = self.domain.constrain(self.value.high);
        self
    }

    /// Copy an owned trailing caption without constructing a label child.
    pub fn with_label(mut self, label: &str) -> Self {
        self.label = Some(label.to_string());
        self
    }

    /// Replace raw anchor declarations, preserving supplied order without sorting.
    /// Endpoint pointer matching takes the first eligible anchor within threshold;
    /// keyboard steps and center sliding do not use anchor matching.
    pub fn with_anchors(mut self, anchors: Vec<f32>) -> Self {
        self.anchors = anchors;
        self
    }

    /// Store the raw logical-pixel endpoint snap threshold; default 6.0.
    /// No validation or normalization is performed.
    pub fn with_snap_threshold(mut self, px: f32) -> Self {
        self.snap_threshold = px;
        self
    }

    /// Store construction-selected appearance: Pill uses Bar, Radial uses Track.
    /// This does not authorize runtime style transitions or new geometry behavior.
    pub fn with_display_style(mut self, style: TrackDisplayStyle) -> Self {
        self.display_style = style;
        self
    }

    /// Replace the callback for actual changed user values, including drag/keyboard.
    /// Builders and programmatic setters do not invoke it; application owns syncing.
    pub fn on_change(mut self, f: impl FnMut(RangeValue) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Replace only the local disabled flag, without changing values or emitting.
    /// Does not itself retire a drag or invalidate paint. Existing admitted
    /// round-mouse terminal cleanup remains available through its input owner.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    /// Copy the current committed endpoints, preserving Low/High identities.
    pub fn value(&self) -> RangeValue {
        self.value
    }

    /// Programmatically constrain low, then constrain high and raise it to low.
    /// Replaces the pair without callback, invalidation or a new domain policy.
    pub fn set_value(&mut self, low: f32, high: f32) {
        let l = self.domain.constrain(low);
        let h = self.domain.constrain(high).max(l);
        self.value = RangeValue::new(l, h);
    }

    /// Publish the current committed pair through the existing optional callback.
    fn emit_change(&mut self) {
        if let Some(ref mut cb) = self.on_change {
            cb(self.value);
        }
    }

    /// Map body-local X through current round-thumb travel and shared domain arithmetic.
    fn x_to_value(&self, local_x: f32) -> f32 {
        let thumb_radius = self.cached_thumb_diameter * 0.5;
        let usable = self.cached_track_length - self.cached_thumb_diameter;
        let t = if usable > 0.0 { ((local_x - thumb_radius) / usable).clamp(0.0, 1.0) } else { 0.0 };
        self.domain.denormalize(t)
    }

    /// Map body-local X across the Bar/Pill body with its existing zero-length fallback.
    fn x_to_value_bar(&self, local_x: f32) -> f32 {
        let t = if self.cached_track_length > 0.0 {
            (local_x / self.cached_track_length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.domain.denormalize(t)
    }

    /// Select nearest current round endpoint, preferring Low on equal distance.
    fn nearest_handle(&self, local_x: f32) -> RangeHandle {
        let thumb_r = self.cached_thumb_diameter * 0.5;
        let usable = (self.cached_track_length - self.cached_thumb_diameter).max(0.0);
        let low_t = self.domain.normalize(self.value.low);
        let high_t = self.domain.normalize(self.value.high);
        let low_cx = thumb_r + low_t * usable;
        let high_cx = thumb_r + high_t * usable;
        let dist_low = (local_x - low_cx).abs();
        let dist_high = (local_x - high_cx).abs();
        if dist_low <= dist_high { RangeHandle::Low } else { RangeHandle::High }
    }

    /// Constrain one endpoint against both domain and its peer; emit only above EPSILON.
    fn set_handle_value(&mut self, handle: RangeHandle, raw: f32) {
        let constrained = self.domain.constrain(raw);

        match handle {
            RangeHandle::Low => {
                let new_low = constrained.min(self.value.high);

                if (new_low - self.value.low).abs() > f32::EPSILON {
                    self.value.low = new_low;
                    self.emit_change();
                }
            }
            RangeHandle::High => {
                let new_high = constrained.max(self.value.low);

                if (new_high - self.value.high).abs() > f32::EPSILON {
                    self.value.high = new_high;
                    self.emit_change();
                }
            }
        }
    }

    /// Route an endpoint-relative delta through the same constrain/emission owner.
    fn adjust_handle(&mut self, handle: RangeHandle, delta: f32) {
        match handle {
            RangeHandle::Low => {
                let raw = self.value.low + delta;
                self.set_handle_value(RangeHandle::Low, raw);
            }
            RangeHandle::High => {
                let raw = self.value.high + delta;
                self.set_handle_value(RangeHandle::High, raw);
            }
        }
    }

    /// Return the first stored in-domain anchor within the logical-pixel threshold.
    /// Uses round-thumb travel; absent/unusable/no-match paths retain the raw value.
    fn snap_to_anchor(&self, raw_value: f32, local_x: f32) -> f32 {
        if self.anchors.is_empty() {
            return raw_value;
        }

        let thumb_r = self.cached_thumb_diameter * 0.5;
        let usable = self.cached_track_length - self.cached_thumb_diameter;

        if usable <= 0.0 {
            return raw_value;
        }

        for &anchor in &self.anchors {
            if anchor < self.domain.min || anchor > self.domain.max {
                continue;
            }
            let anchor_t = self.domain.normalize(anchor);
            let anchor_px = thumb_r + anchor_t * usable;
            if (local_x - anchor_px).abs() <= self.snap_threshold {
                return anchor;
            }
        }

        raw_value
    }

    /// Apply the same first-eligible anchor rule to full-width Bar/Pill mapping.
    fn snap_to_anchor_bar(&self, raw_value: f32, local_x: f32) -> f32 {
        if self.anchors.is_empty() {
            return raw_value;
        }

        let track_length = self.cached_track_length;

        if track_length <= 0.0 {
            return raw_value;
        }

        for &anchor in &self.anchors {
            if anchor < self.domain.min || anchor > self.domain.max {
                continue;
            }
            let anchor_t = self.domain.normalize(anchor);
            let anchor_px = anchor_t * track_length;
            if (local_x - anchor_px).abs() <= self.snap_threshold {
                return anchor;
            }
        }

        raw_value
    }

    /// Prioritize Low edge, High edge, interior center, then nearest outside endpoint.
    fn hit_test_bar(&self, local_x: f32) -> Option<DragMode> {
        let track_length = self.cached_track_length;
        let handle_hit_w = self.cached_handle_hit_width;
        let low_t = self.domain.normalize(self.value.low);
        let high_t = self.domain.normalize(self.value.high);
        let low_px = low_t * track_length;
        let high_px = high_t * track_length;

        // Check edge handles first (priority over center)
        if (local_x - low_px).abs() <= handle_hit_w * 0.5 {
            return Some(DragMode::Handle(RangeHandle::Low));
        }

        if (local_x - high_px).abs() <= handle_hit_w * 0.5 {
            return Some(DragMode::Handle(RangeHandle::High));
        }

        // Check center zone (between handles)
        if local_x > low_px && local_x < high_px {
            let grab_value = self.x_to_value_bar(local_x);
            let offset = grab_value - self.value.low;
            return Some(DragMode::CenterSlide { grab_offset: offset });
        }

        // Outside range — move nearest handle
        if local_x <= low_px {
            return Some(DragMode::Handle(RangeHandle::Low));
        }

        if local_x >= high_px {
            return Some(DragMode::Handle(RangeHandle::High));
        }

        None
    }

    /// Determine which bar zone the cursor is in, using cached geometry.
    fn compute_bar_zone(&self, local_x: f32) -> BarHoverZone {
        let track_length = self.cached_track_length;
        let half_hit = self.cached_handle_hit_width * 0.5;
        let low_t = self.domain.normalize(self.value.low);
        let high_t = self.domain.normalize(self.value.high);
        let low_px = low_t * track_length;
        let high_px = high_t * track_length;

        // Edge handles take priority
        if (local_x - low_px).abs() <= half_hit {
            return BarHoverZone::LowEdge;
        }

        if (local_x - high_px).abs() <= half_hit {
            return BarHoverZone::HighEdge;
        }

        // Center zone
        if local_x > low_px && local_x < high_px {
            return BarHoverZone::Center;
        }

        BarHoverZone::None
    }

    /// Request existing independent hover legs only for zones whose membership changed.
    fn animate_zone_transition(&self, cx: &mut EventContext, old: BarHoverZone, new: BarHoverZone) {
        let duration = 0.07;
        let easing = Easing::EaseOut;

        // Low edge
        if (old == BarHoverZone::LowEdge) != (new == BarHoverZone::LowEdge) {
            let target = if new == BarHoverZone::LowEdge { 1.0 } else { 0.0 };
            let anim = Animation {
                from: self.low_edge_hover_t.get(),
                to: target,
                duration,
                easing,
            };

            if let Some(h) = cx.start_animation(anim) {
                self.low_edge_hover_anim.set(Some(h));
            }
        }

        // High edge
        if (old == BarHoverZone::HighEdge) != (new == BarHoverZone::HighEdge) {
            let target = if new == BarHoverZone::HighEdge { 1.0 } else { 0.0 };
            let anim = Animation {
                from: self.high_edge_hover_t.get(),
                to: target,
                duration,
                easing,
            };

            if let Some(h) = cx.start_animation(anim) {
                self.high_edge_hover_anim.set(Some(h));
            }
        }

        // Center
        if (old == BarHoverZone::Center) != (new == BarHoverZone::Center) {
            let target = if new == BarHoverZone::Center { 1.0 } else { 0.0 };
            let anim = Animation {
                from: self.center_hover_t.get(),
                to: target,
                duration,
                easing,
            };

            if let Some(h) = cx.start_animation(anim) {
                self.center_hover_anim.set(Some(h));
            }
        }
    }

    /// Consume current drag/Capture facts without turning a local identity into authority.
    fn handle_is_active(&self, cx: &PaintContext, handle: RangeHandle) -> bool {
        !self.disabled
            && match self.drag_mode {
                Some(DragMode::Handle(active) | DragMode::RoundMouseHandle(active)) => active == handle,
                Some(DragMode::CenterSlide { .. }) => true,
                None => cx.has_capture() && handle == self.focused_handle,
            }
    }

    /// Paint the existing clipped Navigation cue; active Capture/drag owns other cues.
    fn paint_focus_cue(&self, cx: &mut PaintContext, target: RectF, bounds: RectF, radius: f32) {
        if cx.has_capture() || self.drag_mode.is_some() {
            return;
        }

        let chrome = cx
            .theme
            .control_chrome(ControlChromeCategory::TrackRange, ControlChromeState::Focused, ControlValidationState::Neutral);
        let width = chrome.focus_width;

        let Some(cue_rect) = target.expand(width).intersection(&bounds) else {
            return;
        };

        let cue_radius = (radius + width).min(cue_rect.width.min(cue_rect.height) * 0.5);
        cx.scene
            .push_border_rounded_rect(cue_rect, chrome.focus_color, width, RoundedCorners::uniform(cue_radius), crate::core::paint::LAYER_FOCUS, None);
    }

    /// Paint current Track/Radial-fallback geometry and adopted stock endpoint material.
    fn paint_track_style(&self, cx: &mut PaintContext, rect: RectF) {
        let theme = cx.theme;
        let geom = &theme.geometry.slider;
        let (accent, accent_hover) = theme.track_accent_colors(cx.has_capture());
        let (rest_accent, rest_hover) = theme.track_accent_colors(false);
        let recipe = theme.slider_track_recipe().filter(|_| theme.ordinary_control_focus());
        let scale = cx.scale_factor;
        let aligned_legacy = recipe.is_none() && self.aligned_parts.is_some();

        let track_x = if aligned_legacy { snap_to_physical(rect.x, scale) } else { rect.x };
        let track_length = if aligned_legacy {
            snap_to_physical(rect.x + self.cached_track_length, scale) - track_x
        } else {
            self.cached_track_length
        };

        if track_length <= 0.0 || (self.aligned_parts.is_some() && self.cached_track_length <= self.cached_thumb_diameter) {
            self.paint_label(cx, rect, 0.0);
            return;
        }

        let track_thickness = geom.track_thickness;
        let thumb_diameter = geom.thumb_diameter;

        // Track centered vertically
        let track_y = rect.y + (rect.height - track_thickness) * 0.5;
        let track_rect = if recipe.is_some() {
            let x = snap_to_physical(track_x, scale);
            let y = snap_to_physical(track_y, scale);
            RectF::new(x, y, snap_to_physical(track_x + track_length, scale) - x, snap_to_physical(track_y + track_thickness, scale) - y)
        } else {
            RectF::new(track_x, track_y, track_length, track_thickness)
        };
        let track_radius = track_rect.height * 0.5;

        // Coordinate track emphasis with the current handle focus stroke.
        let focus_emphasis = if cx.has_focus_cue() { 1.0 } else { 0.0 };

        paint_track_well(cx, track_rect, track_radius, 1);

        // Anchor tick marks (below fill and thumbs)
        let usable = (track_length - thumb_diameter).max(0.0);
        let anchor_color = theme.colors.borders.strong;
        for &anchor in &self.anchors {
            if anchor < self.domain.min || anchor > self.domain.max {
                continue;
            }
            let t = self.domain.normalize(anchor);
            let tick_cx = track_x + thumb_diameter * 0.5 + t * usable;
            let tick_w = 1.0;
            let tick_h = track_thickness + 4.0;
            let tick_y = track_y - 2.0;
            let tick_rect = RectF::new(tick_cx - tick_w * 0.5, tick_y, tick_w, tick_h);
            cx.scene.push_rect(tick_rect, anchor_color, 3, None);
        }

        // Range fill between the two handles
        let low_t = self.low_render_t.get();
        let high_t = self.high_render_t.get();
        let low_cx = track_x + thumb_diameter * 0.5 + low_t * usable;
        let high_cx = track_x + thumb_diameter * 0.5 + high_t * usable;
        let thumb_bounds = |center: f32| {
            let x = center - thumb_diameter * 0.5;
            let y = rect.y + (rect.height - thumb_diameter) * 0.5;
            if recipe.is_some() {
                let top = snap_to_physical(y, scale);
                let diameter = snap_to_physical(y + thumb_diameter, scale) - top;
                RectF::new(snap_to_physical(x, scale), top, diameter, diameter)
            } else {
                RectF::new(x, y, thumb_diameter, thumb_diameter)
            }
        };
        let low_thumb = thumb_bounds(low_cx);
        let high_thumb = thumb_bounds(high_cx);
        let (fill_left, fill_right) = if recipe.is_some() { (low_thumb.center().x, high_thumb.center().x) } else { (low_cx, high_cx) };
        let fill_width = fill_right - fill_left;
        if fill_width > 0.0 {
            let fill_rect = RectF::new(fill_left, track_rect.y, fill_width, track_rect.height);
            let fill_color = if self.disabled {
                theme.colors.borders.default
            } else if let Some(recipe) = recipe {
                recipe.fill
            } else {
                let blend = self.hover.value.max(focus_emphasis);
                accent.lerp(accent_hover, blend)
            };
            paint_track_extent(cx, fill_rect, track_radius, fill_color, self.disabled, 4);
        }

        // Determine which handle is active/focused for z-ordering
        let active_or_focused = match self.drag_mode {
            Some(DragMode::Handle(h) | DragMode::RoundMouseHandle(h)) => h,
            _ => self.focused_handle,
        };
        let enlarge_thumbs = !self.disabled && (cx.has_capture() || self.drag_mode.is_some());

        let stock_dark_track = self.display_style == TrackDisplayStyle::Track && theme.stock_dark_track_cross_metrics();
        let visual_thumb = |thumb: RectF| {
            let mut center = thumb.center();
            if stock_dark_track {
                // HAL-275 keeps the longitudinal center from the existing
                // track mapping. Center on the logical cross axis so snapping
                // the hit box cannot trim an otherwise fitting silhouette.
                center.y = rect.center().y;
            }
            stock_thumb_rect(center, rect)
        };

        // Paint both thumbs
        for (handle, thumb_rect) in [(RangeHandle::Low, low_thumb), (RangeHandle::High, high_thumb)] {
            // Keep the entire active handle above the other, including its material.
            let z = if handle == active_or_focused { 8 } else { 5 };
            if let Some(recipe) = recipe {
                let visual = visual_thumb(thumb_rect);
                paint_stock_track_thumb(cx, visual, recipe, self.hover.value, self.disabled, z);
                continue;
            }
            let painted_thumb = if enlarge_thumbs { thumb_rect.expand(thumb_diameter * 0.125) } else { thumb_rect };
            // Keyboard Capture belongs to the whole range, including both endpoints.
            let thumb_color = if self.disabled {
                theme.colors.typography.muted
            } else if cx.has_capture() {
                accent.lerp(accent_hover, self.hover.value)
            } else {
                rest_accent.lerp(rest_hover, self.hover.value)
            };

            let pressed = matches!(self.drag_mode, Some(DragMode::CenterSlide { .. }))
                || matches!(self.drag_mode, Some(DragMode::Handle(h) | DragMode::RoundMouseHandle(h)) if h == handle);
            paint_track_thumb(cx, painted_thumb, thumb_color, pressed, self.disabled, z);

            if cx.has_focus_cue() && !self.disabled && handle == active_or_focused {
                let ring_radius = theme.chrome_radius(ControlChromeCategory::TrackRange, painted_thumb.height * 0.5, true);
                self.paint_focus_cue(cx, thumb_rect, rect, ring_radius);
            }
        }

        if let Some(recipe) = recipe.filter(|_| !self.disabled && (cx.has_capture() || cx.has_focus_cue())) {
            let thumb = if active_or_focused == RangeHandle::Low { low_thumb } else { high_thumb };
            let visual = visual_thumb(thumb);
            paint_stock_track_indicator(cx, visual, recipe, 11);
        }

        // Paint label text after track
        self.paint_label(cx, rect, track_length);
    }

    /// Paint current Bar/Pill fill, anchor ticks and independently emphasized edge tabs.
    fn paint_bar_style(&self, cx: &mut PaintContext, rect: RectF) {
        let theme = cx.theme;
        let geom = &theme.geometry.track_bar;
        let (accent, accent_hover) = theme.track_accent_colors(cx.has_capture());
        let track_x = if self.aligned_parts.is_some() {
            crate::core::math::snap_to_physical(rect.x, cx.scale_factor)
        } else {
            rect.x
        };
        let track_length = if self.aligned_parts.is_some() {
            crate::core::math::snap_to_physical(rect.x + self.cached_track_length, cx.scale_factor) - track_x
        } else {
            self.cached_track_length
        };

        if track_length <= 0.0 || (self.aligned_parts.is_some() && self.cached_track_length <= 0.0) {
            self.paint_label(cx, rect, 0.0);
            return;
        }

        let bar_height = geom.bar_height;
        // Bar background (full width, centered vertically)
        let bar_y = rect.y + (rect.height - bar_height) * 0.5;
        let bar_rect = RectF::new(track_x, bar_y, track_length, bar_height);

        // Coordinate bar emphasis with the current handle focus stroke.
        let focus_emphasis = if cx.has_focus_cue() { 1.0 } else { 0.0 };

        // Background + border
        cx.scene.push_rect(bar_rect, theme.colors.surfaces.content, 1, None);
        cx.scene.push_border_rect(bar_rect, theme.colors.borders.default, 1.0, 2, None);

        // Anchor tick marks
        let anchor_color = theme.colors.borders.strong;
        for &anchor in &self.anchors {
            if anchor < self.domain.min || anchor > self.domain.max {
                continue;
            }
            let t = self.domain.normalize(anchor);
            let tick_cx = track_x + t * track_length;
            let tick_w = 1.0;
            let tick_h = bar_height + 4.0;
            let tick_y = bar_y - 2.0;
            let tick_rect = RectF::new(tick_cx - tick_w * 0.5, tick_y, tick_w, tick_h);
            cx.scene.push_rect(tick_rect, anchor_color, 4, None);
        }

        // Range fill (low -> high)
        let low_t = self.low_render_t.get();
        let high_t = self.high_render_t.get();
        let low_x = track_x + low_t * track_length;
        let high_x = track_x + high_t * track_length;
        let fill_width = high_x - low_x;
        if fill_width > 0.0 {
            let fill_rect = RectF::new(low_x, bar_y, fill_width, bar_height);
            // Keep existing center-hover/navigation emphasis within the palette
            // already qualified for this owner's keyboard Capture.
            let ct = self.center_hover_t.get();
            let fill_color = if self.disabled {
                theme.colors.borders.default
            } else {
                let blend = (ct * 0.4).max(focus_emphasis);
                accent.lerp(accent_hover, blend)
            };
            paint_track_fill(cx, fill_rect, 0.0, fill_color, self.disabled, 3);
        }

        // Edge handle tabs — simple vertical bars extending above/below the bar
        let handle_w = 4.0;
        let handle_overhang = 3.0; // extends this many px above and below the bar
        let lt = self.low_edge_hover_t.get();
        let ht = self.high_edge_hover_t.get();

        // Handle colors: dark contrasting color, brighter on hover
        let rest_handle = theme.colors.borders.strong;
        let hot_handle = theme.colors.typography.primary;
        let active_or_focused = match self.drag_mode {
            Some(DragMode::Handle(handle)) => handle,
            _ => self.focused_handle,
        };

        for (handle, handle_x, anim_t) in [(RangeHandle::Low, low_x, lt), (RangeHandle::High, high_x, ht)] {
            let handle_color = if self.disabled {
                theme.colors.typography.muted
            } else if cx.has_capture() {
                accent
            } else {
                rest_handle.lerp(hot_handle, anim_t)
            };
            let handle_rect = RectF::new(handle_x - handle_w * 0.5, bar_y - handle_overhang, handle_w, bar_height + handle_overhang * 2.0);
            let painted_handle = if self.handle_is_active(cx, handle) { handle_rect.expand(handle_w * 0.25) } else { handle_rect };
            cx.scene.push_rect(painted_handle, handle_color, 4, None);
        }

        if cx.has_focus_cue() && !self.disabled {
            let focus_x = match active_or_focused {
                RangeHandle::Low => low_x,
                RangeHandle::High => high_x,
            };
            let handle_rect = RectF::new(focus_x - handle_w * 0.5, bar_y - handle_overhang, handle_w, bar_height + handle_overhang * 2.0);
            let ring_radius = theme.chrome_radius(ControlChromeCategory::TrackRange, geom.radius, false);
            self.paint_focus_cue(cx, handle_rect, rect, ring_radius);
        }

        // Paint label text after track
        self.paint_label(cx, rect, track_length);
    }

    /// Paint the owned caption from ordinary resolved parts/current font metrics.
    fn paint_label(&self, cx: &mut PaintContext, rect: RectF, track_length: f32) {
        if let Some(label_text) = &self.label {
            let theme = cx.theme;
            let geom = &theme.geometry.slider;
            let text_x = self
                .aligned_parts
                .map_or(rect.x + track_length + geom.label_gap, |p| rect.x - p.body.x + p.label.unwrap().x);
            let font_size = theme.typography.font_size;
            let font = theme.ui_body(font_size);
            let run = font.shape(cx.text_engine, label_text);
            let metrics = font.run_metrics(cx.text_engine, &run, None).expect("RangeSlider caption metrics");
            let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
            let label_y = self.aligned_parts.map_or(baseline_y - metrics.ascent, |p| rect.y + p.label.unwrap().y);
            let text_color = theme.field_caption_color(self.disabled);
            cx.text_engine.draw(&run, text_x, label_y, text_color, LAYER_CONTENT + 2, cx.scene);
        }
    }
}

/// Construct the ordinary 0..100 Track range with endpoints 25 and 75.
impl Default for RangeSlider {
    fn default() -> Self {
        Self::new(0.0, 100.0, 25.0, 75.0)
    }
}

impl WidgetDowncast for RangeSlider {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for RangeSlider {
    fn theme_change_requires_layout(&self, previous: &crate::core::theme::Theme, next: &crate::core::theme::Theme) -> bool {
        !previous.same_control_metrics(next)
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        self.aligned_parts = None;

        let geom_slider = &cx.theme.geometry.slider;
        let mut height = match self.display_style {
            TrackDisplayStyle::Track | TrackDisplayStyle::Radial => geom_slider.thumb_diameter.max(geom_slider.track_thickness),
            TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => cx.theme.geometry.track_bar.bar_height,
        };
        let track_width = geom_slider.track_length;

        self.cached_thumb_diameter = geom_slider.thumb_diameter;
        self.cached_handle_hit_width = cx.theme.geometry.track_bar.handle_hit_width;

        let mut total_width = track_width;

        let caption = cx.theme.ui_body(cx.theme.typography.font_size);
        let label_run = self.label.as_deref().map(|label| caption.shape(cx.text_engine, label));
        let label_metrics = label_run
            .as_ref()
            .map(|run| caption.run_metrics(cx.text_engine, run, None).expect("RangeSlider caption metrics"));
        if let Some(metrics) = label_metrics {
            height = height.max(metrics.ascent + metrics.descent);
        }

        let hit_height = height;
        if self.display_style == TrackDisplayStyle::Track && cx.theme.stock_dark_track_cross_metrics() {
            // SPEC-HAL-012 INV-012-DESKTOP-CONTROLS and HAL-275. Reserve
            // paint space around the existing pointer admission band.
            height = height.max(STOCK_DARK_THUMB_SIZE.height);
        }
        let track_hit_inset = |allocated: f32| (allocated.min(height) - hit_height).max(0.0) * 0.5;

        if let Some(run) = &label_run {
            total_width += geom_slider.label_gap + run.width;
        }

        let label_requirement = label_run.as_ref().map(|run| ControlPartRequirement {
            width: run.width,
            gap:   geom_slider.label_gap,
        });
        let requirements = ControlPartsRequirements {
            leading: ControlSideRequirements::default(),
            trailing: ControlSideRequirements {
                label: label_requirement,
                value: None,
            },
            body_width: track_width,
            height,
        };

        match cx.control_parts_request() {
            Some(ControlPartsRequest::Measure) => cx.report_control_parts(requirements),
            Some(ControlPartsRequest::Arrange(columns)) => {
                assert_ne!(self.display_style, TrackDisplayStyle::Radial, "radial alignment is not supported");
                let size = constraints.constrain(Size::new(total_width, height));
                let mut parts = columns.resolve(requirements, size.height);

                if let (Some(label), Some(metrics)) = (parts.label.as_mut(), label_metrics) {
                    label.y =
                        compute_control_text_baseline_y(size.height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset) - metrics.ascent;
                    label.height = metrics.ascent + metrics.descent;
                }

                self.cached_track_length = parts.body.width;
                self.aligned_parts = Some(parts);
                self.layout_bounds = size;
                self.track_hit_inset = track_hit_inset(size.height);

                return LayoutResult::new(size, Size::new(columns.content_width().max(size.width), height.max(size.height)));
            }
            None => {}
        }

        let width = total_width.clamp(constraints.min_width, constraints.max_width);
        self.cached_track_length = (width - (total_width - track_width)).max(0.0);
        let height = height.clamp(constraints.min_height, constraints.max_height);
        self.layout_bounds = Size::new(width, height);
        self.track_hit_inset = track_hit_inset(height);

        LayoutResult::fit(self.layout_bounds)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Consume animations
        {
            let _allow = crate::core::rect_authority::AllowPaintMutationGuard::enter();
            // Consume bar hover zone animations
            if let Some(h) = self.low_edge_hover_anim.get() {
                if let Some(v) = cx.get_animation::<f32>(h) {
                    self.low_edge_hover_t.set(v);
                } else {
                    self.low_edge_hover_anim.set(None);
                }
            }

            if let Some(h) = self.high_edge_hover_anim.get() {
                if let Some(v) = cx.get_animation::<f32>(h) {
                    self.high_edge_hover_t.set(v);
                } else {
                    self.high_edge_hover_anim.set(None);
                }
            }

            if let Some(h) = self.center_hover_anim.get() {
                if let Some(v) = cx.get_animation::<f32>(h) {
                    self.center_hover_t.set(v);
                } else {
                    self.center_hover_anim.set(None);
                }
            }

            // Update render positions from current values
            self.low_render_t.set(self.domain.normalize(self.value.low));
            self.high_render_t.set(self.domain.normalize(self.value.high));
        }

        let rect = self
            .aligned_parts
            .map_or(rect, |p| RectF::new(rect.x + p.body.x, rect.y, p.body.width, rect.height));

        match self.display_style {
            TrackDisplayStyle::Track | TrackDisplayStyle::Radial => self.paint_track_style(cx, rect),
            TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => self.paint_bar_style(cx, rect),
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

        let round_mouse_drag = matches!(self.drag_mode, Some(DragMode::RoundMouseHandle(_)));
        // A disabled control still needs the terminal event for an admitted mouse drag.
        if self.disabled && !(round_mouse_drag && matches!(event, Event::Pointer(pe) if pe.kind == PointerEventKind::Up)) {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                let round_mouse = matches!(self.display_style, TrackDisplayStyle::Track | TrackDisplayStyle::Radial)
                    && pe.pointer_type == PointerType::Mouse
                    && pe.id == PointerId::MOUSE;
                let pointer_travel = match self.display_style {
                    TrackDisplayStyle::Track | TrackDisplayStyle::Radial => self.cached_track_length - self.cached_thumb_diameter,
                    TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => self.cached_track_length,
                };

                if pointer_travel <= 0.0 && pe.kind != PointerEventKind::Up {
                    return false;
                }

                let (mut local_x, local_y) = pe.local_pos;
                local_x -= self.aligned_parts.map_or(0.0, |p| p.body.x);
                let inside = local_x >= 0.0
                    && local_x <= self.aligned_parts.map_or(self.layout_bounds.width, |p| p.body.width)
                    && local_y >= self.track_hit_inset
                    && local_y <= self.layout_bounds.height - self.track_hit_inset;

                match pe.kind {
                    PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }

                        if inside && local_x <= self.cached_track_length {
                            let mode = match self.display_style {
                                TrackDisplayStyle::Track | TrackDisplayStyle::Radial => {
                                    let handle = self.nearest_handle(local_x);
                                    let raw = self.x_to_value(local_x);
                                    let snapped = self.snap_to_anchor(raw, local_x);
                                    self.set_handle_value(handle, snapped);
                                    if round_mouse { DragMode::RoundMouseHandle(handle) } else { DragMode::Handle(handle) }
                                }
                                TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => {
                                    let mode = self.hit_test_bar(local_x).unwrap_or(DragMode::Handle(RangeHandle::Low));
                                    // For edge handle hits, move the handle to the click position
                                    if let DragMode::Handle(handle) = mode {
                                        let raw = self.x_to_value_bar(local_x);
                                        let snapped = self.snap_to_anchor_bar(raw, local_x);
                                        self.set_handle_value(handle, snapped);
                                    }

                                    // CenterSlide: don't move anything on down, just record offset
                                    mode
                                }
                            };
                            if let DragMode::Handle(handle) | DragMode::RoundMouseHandle(handle) = mode {
                                self.focused_handle = handle;
                            }
                            self.drag_mode = Some(mode);

                            cx.capture_pointer(PointerButton::Primary);
                            if round_mouse {
                                cx.request_cursor(CursorIcon::Hidden);
                            } else {
                                // Keep frame loop alive during drag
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
                    PointerEventKind::Move => {
                        if let Some(mode) = self.drag_mode {
                            if round_mouse != round_mouse_drag || (round_mouse && !cx.has_pointer_capture()) {
                                return false;
                            }
                            match mode {
                                DragMode::Handle(handle) | DragMode::RoundMouseHandle(handle) => {
                                    match self.display_style {
                                        TrackDisplayStyle::Track | TrackDisplayStyle::Radial => {
                                            let raw = self.x_to_value(local_x);
                                            let snapped = self.snap_to_anchor(raw, local_x);
                                            self.set_handle_value(handle, snapped);
                                        }
                                        TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => {
                                            let raw = self.x_to_value_bar(local_x);
                                            let snapped = self.snap_to_anchor_bar(raw, local_x);
                                            self.set_handle_value(handle, snapped);
                                        }
                                    }

                                    if round_mouse {
                                        cx.request_cursor(CursorIcon::Hidden);
                                    }
                                    true
                                }
                                DragMode::CenterSlide { grab_offset } => {
                                    let cursor_value = self.x_to_value_bar(local_x);
                                    let new_low = cursor_value - grab_offset;
                                    let gap = self.value.high - self.value.low;
                                    let clamped_low = new_low.clamp(self.domain.min, self.domain.max - gap);
                                    let clamped_high = clamped_low + gap;

                                    if (clamped_low - self.value.low).abs() > f32::EPSILON {
                                        self.value.low = self.domain.constrain(clamped_low);
                                        self.value.high = self.domain.constrain(clamped_high);
                                        self.emit_change();
                                    }
                                    true
                                }
                            }
                        } else if matches!(self.display_style, TrackDisplayStyle::Bar | TrackDisplayStyle::Pill) && inside {
                            // Update hover zone for visual feedback
                            let old_zone = self.bar_hover_zone;
                            let new_zone = self.compute_bar_zone(local_x);

                            if new_zone != old_zone {
                                self.animate_zone_transition(cx, old_zone, new_zone);
                                self.bar_hover_zone = new_zone;
                                true
                            } else {
                                false
                            }
                        } else {
                            if self.bar_hover_zone != BarHoverZone::None {
                                let old = self.bar_hover_zone;
                                self.bar_hover_zone = BarHoverZone::None;
                                self.animate_zone_transition(cx, old, BarHoverZone::None);
                                true
                            } else {
                                false
                            }
                        }
                    }
                    PointerEventKind::Up => {
                        if pe.button != Some(PointerButton::Primary) || (round_mouse_drag && !round_mouse) {
                            return false;
                        }

                        if self.drag_mode.is_some() {
                            self.drag_mode = None;
                            self.drag_anim.set(None);
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down && self.focused => {
                // SPEC-HAL-328 INV-FC-1: Category C arrows only respond in Capture mode.
                if cx.keyboard_mode != KeyboardAuthorityMode::Capture {
                    return false;
                }
                match ke.key_code {
                    KeyCode::Right | KeyCode::Up => {
                        let handle = if ke.modifiers.shift { RangeHandle::High } else { RangeHandle::Low };
                        self.adjust_handle(handle, self.domain.small_delta());
                        self.focused_handle = handle;
                        cx.request_continuous_frames();
                        true
                    }
                    KeyCode::Left | KeyCode::Down => {
                        let handle = if ke.modifiers.shift { RangeHandle::High } else { RangeHandle::Low };
                        self.adjust_handle(handle, -self.domain.small_delta());
                        self.focused_handle = handle;
                        cx.request_continuous_frames();
                        true
                    }
                    KeyCode::Tab => {
                        // Toggle focused handle between Low and High
                        self.focused_handle = if ke.modifiers.shift { RangeHandle::Low } else { RangeHandle::High };
                        cx.request_continuous_frames();
                        true
                    }
                    KeyCode::Home => {
                        match self.focused_handle {
                            RangeHandle::Low => self.set_handle_value(RangeHandle::Low, self.domain.min),
                            RangeHandle::High => self.set_handle_value(RangeHandle::High, self.value.low),
                        }
                        cx.request_continuous_frames();
                        true
                    }
                    KeyCode::End => {
                        match self.focused_handle {
                            RangeHandle::Low => self.set_handle_value(RangeHandle::Low, self.value.high),
                            RangeHandle::High => self.set_handle_value(RangeHandle::High, self.domain.max),
                        }
                        cx.request_continuous_frames();
                        true
                    }
                    _ => false,
                }
            }

            // SPEC-HAL-210 INV-B3 + SPEC-HAL-176: Plain h/l in Capture mode
            // adjusts the Low handle by small_delta; Shift+h / Shift+l
            // adjusts the High handle. Mirrors the arrow keys' shift-modifier
            // handle selection above. h/l arrive as Event::Text (not KeyDown)
            // for unmodified letter keys; Shift produces "H" / "L". Handle
            // selection is read from te.modifiers.shift (authoritative even
            // under CapsLock).
            Event::Text(te) if self.focused && cx.keyboard_mode == KeyboardAuthorityMode::Capture && matches!(te.text.as_str(), "h" | "H" | "l" | "L") => {
                let delta = if te.text.eq_ignore_ascii_case("l") {
                    self.domain.small_delta()
                } else {
                    -self.domain.small_delta()
                };
                let handle = if te.modifiers.shift { RangeHandle::High } else { RangeHandle::Low };
                self.adjust_handle(handle, delta);
                self.focused_handle = handle;
                cx.request_continuous_frames();
                true
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        !self.disabled
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
        self.focused_handle = RangeHandle::Low;
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        self.drag_mode = None;
    }

    fn accepts_keyboard_activation(&self) -> bool {
        false
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        if !self.disabled {
            self.hover.set_hovered(cx, true);
        }
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        let old = self.bar_hover_zone;
        self.bar_hover_zone = BarHoverZone::None;
        if old != BarHoverZone::None {
            self.animate_zone_transition(cx, old, BarHoverZone::None);
        }
        self.hover.set_hovered(cx, false);
    }

    fn on_mount(&mut self) {
        self.hover = NumericHover::default();
    }

    fn needs_update(&self) -> bool {
        self.hover.needs_update()
    }

    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        self.hover.update(cx);
    }

    fn on_pointer_capture_cancel(&mut self, _cx: &mut EventContext, pointer: PointerId, _: CancellationReason) {
        if pointer == PointerId::MOUSE && matches!(self.drag_mode, Some(DragMode::RoundMouseHandle(_))) {
            self.drag_mode = None;
        }
    }

    fn debug_type_name(&self) -> &'static str {
        "RangeSlider"
    }

    fn capture_eligible(&self) -> bool {
        !self.disabled
    }

    fn on_capture_enter(&mut self, _cx: &mut EventContext) {
        // Capture state observed via PaintContext::has_capture(); no local mirror.
    }

    fn on_capture_leave(&mut self, _cx: &mut EventContext) {
        // Capture state observed via PaintContext::has_capture(); no local mirror.
    }
}
