//! Index-based single selection in a horizontal bar with independent keyboard focus.
//!
//! [`Segment`] supplies owned label text and per-entry eligibility. User selection
//! changes notify [`SegmentedControl::on_change`] before requesting layout on
//! registered widget identities. Programmatic [`SegmentedControl::set_selected`]
//! only assigns an in-range index; it emits no callback or invalidation.
//!
//! [`SegmentedControl::with_fill_width`] follows the adopted finite fill-width
//! layout addendum. The rest of SPEC-HAL-274 retains its Draft status; these docs
//! describe the currently installed index-based API.

use crate::{
    core::{
        animation::{Animation, AnimationSample, Easing, TransitionHandle},
        event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::{Color, LAYER_CONTENT, RoundedCorners},
        paragraph::TextStyle,
        text_engine::compute_control_text_baseline_y,
        theme::{ControlChromeCategory, ControlChromeState, ControlValidationState},
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    platform::font_manager::FontWeight,
    utils::id::{TreeWidgetId, WidgetInternalId},
};

/// Owned label and eligibility flag for one vector entry in [`SegmentedControl`].
///
/// Entries are addressed by their zero-based vector indices. These raw public
/// fields do not validate labels or define a mounted update/notification lane.
#[derive(Clone)]
pub struct Segment {
    /// Label text, copied verbatim by [`Self::new`]; empty strings are not rejected.
    pub label: String,

    /// Whether user selection and keyboard navigation may choose this entry.
    /// Programmatic [`SegmentedControl::set_selected`] does not enforce this flag.
    pub enabled: bool,
}

impl Segment {
    /// Copy the label verbatim and create an enabled entry.
    ///
    /// No nonempty-label check or text normalization is performed.
    pub fn new(label: &str) -> Self {
        Self {
            label:   label.to_string(),
            enabled: true,
        }
    }

    /// Set this entry's raw eligibility flag before passing it to the control.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// Connected selector that stores one vector index and a separate keyboard focus index.
///
/// A primary pointer selection of an enabled, different entry takes effect
/// immediately and moves the focus index to that entry. Left/Right move focus
/// through enabled entries with wrapping; Home/End choose the first/last enabled
/// entry. Navigation leaves selection unchanged until normal framework keyboard
/// activation commits an eligible, different focused entry.
///
/// Actual user selection changes call the registered callback before requesting
/// layout on registered identities. [`Self::set_selected`] instead accepts any
/// in-range index, including a disabled entry, without notifications or focus
/// synchronization. Selection and labels are not normalized.
///
/// Widths are intrinsic by default, optionally equalized or expanded by the
/// explicit finite fill-width option. Theme geometry/materials and the existing
/// Timeline own presentation. `Default` creates enabled labels `A`/`B`, selects
/// index zero, and leaves both width options off.
pub struct SegmentedControl {
    /// Stable host identity, independent of entry indices.
    id: WidgetInternalId,

    /// Owned entry order used by layout, input and painting.
    segments: Vec<Segment>,

    /// Stored selection; programmatic assignment need not match keyboard focus.
    selected: usize,

    /// Host focus fact gating its keyboard navigation handler.
    focused: bool,

    /// Independently navigated keyboard focus index.
    focused_index: Option<usize>,

    /// Cached pointer-hover index used with the projected hover amount.
    hovered_index: Option<usize>,

    /// Actual changed-selection callback, invoked before linked layout requests.
    on_change: Option<Box<dyn FnMut(usize)>>,

    /// Intrinsic equal-width option, independent of finite fill mode.
    equal_width: bool,

    /// Opt-in finite fill and logical-overflow reporting.
    fill_width: bool,

    /// Layout-owned widths shared by paint and interval hit testing.
    segment_widths: Vec<f32>,

    /// Layout-owned segment starts, including separator gaps.
    segment_x_offsets: Vec<f32>,

    /// Full logical width of the cached bar, before allocation constraints.
    total_width: f32,

    /// Current Timeline-projected hover amount.
    hover_t: f32,

    /// Requested hover amount, also used when a transition is unavailable.
    hover_target: f32,

    /// Current hover transition, sampled only through ordinary Update.
    hover_anim: Option<TransitionHandle>,

    /// Deferred handle awaiting retirement through the Update Timeline owner.
    hover_retiring: Option<TransitionHandle>,

    /// Stored identities requested layout-dirty after a user selection change.
    /// The callback runs first; registration keeps insertion order and duplicates.
    invalidate_targets: Vec<TreeWidgetId>,
}

impl SegmentedControl {
    /// Own the supplied entries and initial index, with intrinsic sizing and no callback.
    ///
    /// Focus/hover start clear, and both equal-width and fill-width options start
    /// off. Labels are not validated, and a disabled selected entry is accepted.
    ///
    /// # Panics
    ///
    /// With debug assertions enabled, panics if fewer than two entries are
    /// supplied or `selected` is out of range. These are debug checks, not
    /// release-mode validation.
    pub fn new(segments: Vec<Segment>, selected: usize) -> Self {
        // Construction shape is debug-checked as one group: at least two
        // entries, with the selected index inside the supplied vector.
        debug_assert!(segments.len() >= 2, "SegmentedControl requires at least 2 segments");
        debug_assert!(selected < segments.len(), "selected index out of bounds");

        Self {
            id: WidgetInternalId::new(),
            segments,
            selected,
            focused: false,
            focused_index: None,
            hovered_index: None,
            on_change: None,
            equal_width: false,
            fill_width: false,
            segment_widths: Vec::new(),
            segment_x_offsets: Vec::new(),
            total_width: 0.0,
            hover_t: 0.0,
            hover_target: 0.0,
            hover_anim: None,
            hover_retiring: None,
            invalidate_targets: Vec::new(),
        }
    }

    /// Install the callback for actual user selection changes.
    ///
    /// Receives the new vector index before registered layout-dirty requests.
    /// Keyboard focus navigation, unchanged activations and [`Self::set_selected`]
    /// do not invoke it.
    pub fn on_change(mut self, f: impl FnMut(usize) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Append a widget identity for layout-dirty requests after user selection changes.
    ///
    /// Registration neither checks nor deduplicates identities. Requests follow
    /// the changed-selection callback in stored order; [`Self::set_selected`]
    /// does not issue them.
    pub fn add_invalidate_target(&mut self, target: TreeWidgetId) {
        self.invalidate_targets.push(target);
    }

    /// Configure intrinsic widths to use the largest measured segment minimum.
    ///
    /// Each minimum includes label measurement, theme padding and the theme
    /// minimum width. Finite fill mode independently equalizes segments even
    /// when this option is false; unbounded fill uses this intrinsic option.
    pub fn with_equal_width(mut self, equal: bool) -> Self {
        self.equal_width = equal;
        self
    }

    /// Configure equal segments to fill a finite offered maximum width.
    ///
    /// The adopted SPEC-HAL-274 layout addendum preserves measured segment
    /// minima. A narrower offer constrains allocation but retains the full
    /// logical bar in `content_size`; parent clipping/overflow policy still owns
    /// visibility. Unbounded offers retain intrinsic segment widths, including
    /// the independent [`Self::with_equal_width`] option.
    pub fn with_fill_width(mut self, fill: bool) -> Self {
        self.fill_width = fill;
        self
    }

    /// Return the stored zero-based selection index, independently of keyboard focus.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Assign an in-range index, silently ignoring an out-of-range one.
    ///
    /// A disabled entry is accepted. This setter emits no callback, requests
    /// no layout/paint invalidation and does not synchronize the focus index.
    pub fn set_selected(&mut self, idx: usize) {
        if idx < self.segments.len() {
            self.selected = idx;
        }
    }

    /// Round only the outer ends of an interval in the connected bar.
    fn selected_corners(&self, idx: usize, radius: f32) -> RoundedCorners {
        let is_first = idx == 0;
        let is_last = idx == self.segments.len() - 1;
        RoundedCorners {
            tl: if is_first { radius } else { 0.0 },
            tr: if is_last { radius } else { 0.0 },
            bl: if is_first { radius } else { 0.0 },
            br: if is_last { radius } else { 0.0 },
        }
    }

    /// Find a cached half-open segment interval; gaps between intervals have no index.
    fn index_at_x(&self, local_x: f32) -> Option<usize> {
        for (i, (&offset, &width)) in self.segment_x_offsets.iter().zip(self.segment_widths.iter()).enumerate() {
            if local_x >= offset && local_x < offset + width {
                return Some(i);
            }
        }

        None
    }

    /// Search at most one full cycle for an enabled destination, with wrapping.
    fn next_enabled(&self, from: usize, forward: bool) -> Option<usize> {
        let n = self.segments.len();

        for step in 1..=n {
            let idx = if forward { (from + step) % n } else { (from + n - step) % n };
            if self.segments[idx].enabled {
                return Some(idx);
            }
        }

        None
    }

    fn first_enabled(&self) -> Option<usize> {
        self.segments.iter().position(|s| s.enabled)
    }

    fn last_enabled(&self) -> Option<usize> {
        self.segments.iter().rposition(|s| s.enabled)
    }

    fn animate_hover(&mut self, cx: &mut EventContext, target: f32, easing: Easing) {
        self.hover_target = target;

        // Event-time Timeline access cancels old handles; otherwise Update retires them.
        if cx.has_animation() {
            for handle in [self.hover_retiring.take(), self.hover_anim.take()].into_iter().flatten() {
                cx.cancel_animation(handle);
            }

            self.hover_anim = cx.start_animation(Animation {
                from: self.hover_t,
                to: target,
                duration: 0.12,
                easing,
            });
        } else if let Some(handle) = self.hover_anim.take() {
            self.hover_retiring = Some(handle);
        }

        // Without an admitted transition, publish the target amount immediately.
        if self.hover_anim.is_none() && self.hover_t != target {
            self.hover_t = target;
            cx.invalidate_paint();
        }
    }
}

impl Default for SegmentedControl {
    fn default() -> Self {
        Self::new(vec![Segment::new("A"), Segment::new("B")], 0)
    }
}

impl WidgetDowncast for SegmentedControl {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for SegmentedControl {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let geom = &cx.theme.geometry.segmented_control;
        let font_size = cx.theme.typography.font_size;
        let medium = TextStyle {
            font_size,
            weight: FontWeight::Medium,
            ..TextStyle::default()
        };
        let body = cx.theme.ui_body(font_size);
        let active = cx.theme.ui_text(font_size, crate::platform::font_manager::DesktopFont::SemiBold);
        let light_style = (!cx.theme.is_dark() && cx.theme.ordinary_segmented_control()).then_some(medium);

        // Reserve the selected caption's width before it becomes active.
        let mut widths: Vec<f32> = Vec::with_capacity(self.segments.len());

        for seg in &self.segments {
            let run = body.shape(cx.text_engine, &seg.label);
            let width = if seg.enabled && (active.font.is_some() || light_style.is_some()) {
                active
                    .shape_styled(cx.text_engine, &seg.label, light_style.as_ref())
                    .map_or(run.width, |selected| run.width.max(selected.width))
            } else {
                run.width
            };

            let w = (width + 2.0 * geom.padding_x).max(geom.min_segment_width);
            widths.push(w);
        }

        let sep_total = geom.separator_width * (self.segments.len() as f32 - 1.0);
        let finite_fill = self.fill_width && constraints.max_width.is_finite();

        if self.equal_width || finite_fill {
            let mut max_w = widths.iter().copied().fold(0.0_f32, f32::max);
            if finite_fill {
                let offered = (constraints.max_width - sep_total) / self.segments.len() as f32;
                max_w = max_w.max(offered);
            }

            for w in &mut widths {
                *w = max_w;
            }
        }

        // Compute x-offsets and total width
        let total: f32 = widths.iter().sum::<f32>() + sep_total;

        let mut offsets = Vec::with_capacity(self.segments.len());
        let mut x = 0.0;
        for (i, w) in widths.iter().enumerate() {
            offsets.push(x);
            x += w;
            if i < self.segments.len() - 1 {
                x += geom.separator_width;
            }
        }

        self.segment_widths = widths;
        self.segment_x_offsets = offsets;
        self.total_width = total;

        let w = total.min(constraints.max_width).max(constraints.min_width);
        let size = Size::new(w, geom.height);

        // Fill mode exposes the logical bar separately from its constrained allocation.
        if self.fill_width {
            LayoutResult::new(size, Size::new(total.max(w), geom.height))
        } else {
            LayoutResult::fit(size)
        }
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let geom = &cx.theme.geometry.segmented_control;
        let radius = cx.theme.chrome_radius(ControlChromeCategory::BinarySelector, geom.radius, false);
        let font_size = cx.theme.typography.font_size;
        let selector_chrome = cx
            .theme
            .control_chrome(ControlChromeCategory::BinarySelector, ControlChromeState::Idle, ControlValidationState::Neutral);
        let selected_chrome = cx
            .theme
            .control_chrome(ControlChromeCategory::RaisedClickable, ControlChromeState::Idle, ControlValidationState::Neutral);
        let recipe = cx.theme.segmented_control_recipe(self.segments[self.selected].enabled);
        let mechanical = recipe.is_some();
        let graphite = mechanical && cx.theme.is_dark();
        // SPEC-HAL-012 INV-012-DESKTOP-METRICS. Snap shared paint edges once
        // on the target grid. Keep the original advances and label baselines.
        let scale = cx.scale_factor;
        let snap = |value| if graphite { crate::core::math::snap_to_physical(value, scale) } else { value };
        let frame = if graphite {
            let (x, y) = (snap(rect.x), snap(rect.y));
            RectF::new(x, y, snap(rect.right()) - x, snap(rect.bottom()) - y)
        } else {
            rect
        };
        let segment = |index: usize| {
            let x = rect.x + self.segment_x_offsets[index];
            let width = self.segment_widths[index];
            let aligned = if graphite { snap(x + width) - snap(x) } else { width };
            RectF::new(snap(x), frame.y, aligned, frame.height)
        };

        // Intrinsic segments can retain their geometry when Flex shrinks the
        // ordinary bar. Explicit fill-width overflow is owned by the parent.
        let clip_to_allocation = !self.fill_width && self.total_width > rect.width;
        if clip_to_allocation {
            cx.scene.begin_clip(rect, None);
        }

        // Widget background
        if let Some(recipe) = &recipe {
            cx.scene.push_gradient_rect(frame, radius, &recipe.face, LAYER_CONTENT, None);
            if let Some(disabled) = recipe.disabled {
                for (i, item) in self.segments.iter().enumerate().take(self.segment_widths.len()) {
                    if !item.enabled && i != self.selected && i < self.segment_x_offsets.len() {
                        cx.scene
                            .push_rounded_rect(segment(i), disabled, self.selected_corners(i, radius), LAYER_CONTENT + 1, None);
                    }
                }
            }
        } else {
            cx.scene
                .push_rounded_rect(rect, cx.theme.colors.surfaces.content, RoundedCorners::uniform(radius), LAYER_CONTENT, None);
        }

        // Selected segment fill
        if self.selected < self.segment_x_offsets.len() {
            let seg_rect = segment(self.selected);
            let corners = self.selected_corners(self.selected, radius);

            if let Some(recipe) = &recipe {
                cx.scene.begin_clip(seg_rect, Some(corners));
                cx.scene.push_gradient_rect(seg_rect, 0.0, &recipe.selected, LAYER_CONTENT + 1, None);
                cx.scene.end_clip();
            } else {
                cx.scene
                    .push_rounded_rect(seg_rect, selected_chrome.fill.unwrap_or(cx.theme.colors.controls.background), corners, LAYER_CONTENT + 1, None);
            }
        }

        // Hover needs an unselected cached segment and a visible projected amount.
        let hover_alpha = self.hover_t;

        if let Some(hi) = self.hovered_index {
            if hi != self.selected
                && hi < self.segment_x_offsets.len()
                && hover_alpha > 0.001
                && (!graphite || self.segments.get(hi).is_some_and(|s| s.enabled))
            {
                let seg_rect = segment(hi);
                let alpha = hover_alpha * hover_alpha * cx.theme.styles.hover.max_alpha;
                let overlay_color = if mechanical {
                    let mut color = if graphite { cx.theme.colors.controls.background_hover } else { cx.theme.colors.surfaces.level2 };
                    color.a = if graphite { hover_alpha } else { alpha };
                    color
                } else {
                    Color::from_srgb(1.0, 1.0, 1.0, alpha)
                };

                cx.scene.begin_clip(frame, Some(RoundedCorners::uniform(radius)));
                cx.scene.push_rect(seg_rect, overlay_color, LAYER_CONTENT + 1 + u32::from(mechanical), None);
                cx.scene.end_clip();
            }
        }

        // Dark uses one shared seam at every contact.
        for i in 0..self.segments.len() - 1 {
            if !graphite && (i == self.selected || i + 1 == self.selected) {
                continue;
            }

            let sep_x = snap(rect.x + self.segment_x_offsets[i] + self.segment_widths[i]);
            let sep_inset = rect.height * 0.2;
            let sep_rect = RectF::new(sep_x, rect.y + sep_inset, geom.separator_width, rect.height - 2.0 * sep_inset);
            let edge = if graphite { cx.theme.desktop_separator() } else { cx.theme.colors.borders.default };

            cx.scene.push_rect(sep_rect, edge, LAYER_CONTENT + 1 + 2 * u32::from(mechanical), None);
        }

        // Outer border
        cx.scene.push_border_rounded_rect(
            frame,
            recipe.as_ref().map_or(selector_chrome.border_color, |recipe| recipe.edge),
            if mechanical && !graphite { cx.one_px() } else { selector_chrome.border_width },
            RoundedCorners::uniform(radius),
            LAYER_CONTENT + 2 + u32::from(mechanical),
            None,
        );

        if let Some(recipe) = &recipe {
            let selected_rect = segment(self.selected);

            if graphite {
                let inner = frame.expand(-1.0);
                let marker = RectF::new(selected_rect.x, inner.bottom() - 2.0, selected_rect.width, 2.0);
                if let Some(marker) = marker.intersection(&inner) {
                    cx.scene.push_rect(marker, recipe.selected_edge, LAYER_CONTENT + 4, None);
                }
            } else {
                cx.scene.push_border_rounded_rect(
                    selected_rect, recipe.selected_edge, cx.one_px(), self.selected_corners(self.selected, radius), LAYER_CONTENT + 4, None,
                );
            }
        }

        // SPEC-HAL-012/328: qualify the existing segment ring with current
        // framework ownership and application cue policy.
        if cx.has_focus_cue() {
            if let Some(fi) = self.focused_index {
                if fi < self.segment_x_offsets.len() {
                    let chrome = cx
                        .theme
                        .control_chrome(ControlChromeCategory::BinarySelector, ControlChromeState::Focused, ControlValidationState::Neutral);
                    let ring_radius = cx.theme.chrome_radius(ControlChromeCategory::BinarySelector, radius, false);
                    let focused = segment(fi);
                    // Offset the navigation cue inside the shared boundary.
                    let physical = graphite && cx.theme.ordinary_control_focus();
                    let inset = if physical {
                        1.0_f32.min(focused.width.min(focused.height) * 0.25)
                    } else {
                        0.0
                    };
                    let focus_rect = focused.expand(-inset);
                    let corners = self.selected_corners(fi, (ring_radius - inset).max(0.0));

                    cx.scene.push_border_rounded_rect(
                        focus_rect,
                        chrome.focus_color,
                        chrome.focus_width.min(focus_rect.width.min(focus_rect.height).max(0.0) * 0.5),
                        corners,
                        LAYER_CONTENT + 3 + 4 * u32::from(mechanical),
                        None,
                    );
                }
            }
        }

        // Labels
        let body = cx.theme.ui_body(font_size);
        let active = cx.theme.ui_text(font_size, crate::platform::font_manager::DesktopFont::SemiBold);
        for (i, seg) in self.segments.iter().enumerate() {
            let text_color = if mechanical && !seg.enabled {
                cx.theme.disabled_control_ink()
            } else if graphite && i == self.selected {
                cx.theme.colors.typography.inverse
            } else if i == self.selected {
                cx.theme.colors.controls.text
            } else if mechanical {
                cx.theme.colors.typography.primary
            } else if seg.enabled {
                cx.theme.colors.typography.secondary
            } else {
                cx.theme.colors.typography.muted
            };

            let font = if i == self.selected && seg.enabled { active } else { body };
            let run = font.shape(cx.text_engine, &seg.label);
            let metrics = font.run_metrics(cx.text_engine, &run, None).expect("segment caption metrics");
            let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset);
            let label_y = baseline_y - metrics.ascent;
            let seg_x = rect.x + self.segment_x_offsets[i];
            let seg_w = self.segment_widths[i];
            let text_x = seg_x + (seg_w - run.width) * 0.5;

            // Intrinsic clipping omits a label unless its whole run fits the admitted interval.
            if clip_to_allocation {
                let admitted_right = rect.right().min(seg_x + seg_w);
                if text_x < rect.x || text_x + run.width > admitted_right {
                    continue;
                }
            }

            cx.scene
                .push_text_with_backgrounds(&run, text_x, label_y, text_color, vec![], LAYER_CONTENT + 2 + 4 * u32::from(mechanical), None);
        }

        if clip_to_allocation {
            cx.scene.end_clip();
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Only target-phase delivery reaches this selection handler.
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                let (lx, ly) = pe.local_pos;

                match pe.kind {
                    PointerEventKind::Move => {
                        let prev = self.hovered_index;
                        self.hovered_index = if ly >= 0.0 && ly <= self.total_width.max(1.0) { self.index_at_x(lx) } else { None };
                        if prev != self.hovered_index {
                            // Widget-level hover hooks own the animation; this branch adds no effect.
                        }
                        true
                    }
                    PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }

                        if let Some(idx) = self.index_at_x(lx) {
                            if self.segments[idx].enabled && idx != self.selected {
                                self.selected = idx;
                                // A pointer selection also moves the independent focus index.
                                self.focused_index = Some(idx);

                                // Notify the application before requesting layout on linked identities.
                                if let Some(ref mut cb) = self.on_change {
                                    cb(idx);
                                }

                                for &target in &self.invalidate_targets {
                                    cx.invalidate_layout_by_id(target);
                                }
                                cx.request_continuous_frames();
                            }
                        }

                        true
                    }
                    _ => false,
                }
            }
            // Navigation is focus-only; Left/Right need an index and an enabled destination.
            Event::Key(ke) if ke.is_down && self.focused => match ke.key_code {
                KeyCode::Left => {
                    if let Some(fi) = self.focused_index {
                        if let Some(next) = self.next_enabled(fi, false) {
                            self.focused_index = Some(next);
                            cx.request_continuous_frames();
                        }
                    }

                    true
                }
                KeyCode::Right => {
                    if let Some(fi) = self.focused_index {
                        if let Some(next) = self.next_enabled(fi, true) {
                            self.focused_index = Some(next);
                            cx.request_continuous_frames();
                        }
                    }

                    true
                }
                KeyCode::Home => {
                    self.focused_index = self.first_enabled();
                    cx.request_continuous_frames();
                    true
                }
                KeyCode::End => {
                    self.focused_index = self.last_enabled();
                    cx.request_continuous_frames();
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn focusable(&self) -> bool {
        true
    }

    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        if let Some(fi) = self.focused_index {
            // Check bounds before reading eligibility; commit only a changed enabled entry.
            if fi < self.segments.len() && fi != self.selected && self.segments[fi].enabled {
                self.selected = fi;

                if let Some(ref mut cb) = self.on_change {
                    cb(fi);
                }

                for &target in &self.invalidate_targets {
                    cx.invalidate_layout_by_id(target);
                }

                cx.invalidate_paint();
            }
        }
    }

    fn accepts_keyboard_activation(&self) -> bool {
        true
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        // Update settles deferred retirement; an unavailable sample stays pending.
        if let Some(handle) = self.hover_retiring {
            match cx.sample_animation::<f32>(handle) {
                Some(AnimationSample::TypeMismatch) => {
                    panic!("SegmentedControl hover handle must contain f32");
                }
                Some(_) => {
                    cx.cancel_animation(handle);
                    self.hover_retiring = None;
                }
                None => {}
            }
        }

        // Without a current transition handle, there is no new hover amount to sample.
        let Some(handle) = self.hover_anim else {
            return;
        };

        let value = match cx.sample_animation::<f32>(handle) {
            Some(AnimationSample::Active(value)) => value,
            Some(AnimationSample::Completed(value)) => {
                self.hover_anim = None;
                value
            }
            Some(AnimationSample::Cancelled) => {
                self.hover_anim = None;
                self.hover_t
            }
            Some(AnimationSample::Missing) => {
                self.hover_anim = None;
                self.hover_target
            }
            None => {
                self.hover_anim = None;
                self.hover_retiring = Some(handle);
                self.hover_target
            }
            Some(AnimationSample::TypeMismatch) => {
                panic!("SegmentedControl hover handle must contain f32");
            }
        };

        // Repaint only when the projected hover amount actually changes.
        if self.hover_t != value {
            self.hover_t = value;
            cx.invalidate_paint();
        }
    }

    fn needs_update(&self) -> bool {
        self.hover_anim.is_some() || self.hover_retiring.is_some()
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
        self.focused_index = Some(self.selected);
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        self.focused_index = None;
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        self.animate_hover(cx, 1.0, Easing::EaseOut);
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.hovered_index = None;
        self.animate_hover(cx, 0.0, Easing::EaseIn);
    }

    fn on_mount(&mut self) {
        self.hover_t = 0.0;
        self.hover_target = 0.0;
        self.hover_anim = None;
        self.hover_retiring = None;
    }

    fn on_unmount(&mut self) {
        self.hover_t = 0.0;
        self.hover_target = 0.0;
        self.hover_anim = None;
        self.hover_retiring = None;
    }

    fn debug_type_name(&self) -> &'static str {
        "SegmentedControl"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{
            app::{layout_tree, test_begin_frame_layout_tracking},
            text_engine::TextEngine,
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::{flex::Flex, groupbox::GroupBox, tooltip_host::TooltipHost},
    };

    #[test]
    fn segmented_control_fill_width_preserves_intrinsic_and_segment_geometry() {
        fn measure(control: &mut SegmentedControl, theme: &Theme, text: &mut dyn TextEngine, max_width: f32) -> LayoutResult {
            let mut tree = WidgetTree::new();
            let mut cx = LayoutContext::new(&mut tree, text, theme);
            control.layout(&mut cx, Constraints::new(0.0, max_width, 0.0, f32::INFINITY), &[])
        }

        // The medium-weight reservation measured below belongs to stock Light.
        let theme = Theme::light();
        let mut text = FontManagerTextEngine::new();
        let labels = ["Live", "Replay", "Canary", "Locked"];
        let make = || SegmentedControl::new(labels.iter().enumerate().map(|(i, label)| Segment::new(label).with_enabled(i != 3)).collect(), 1);
        let geom = &theme.geometry.segmented_control;
        let size = theme.typography.font_size;
        let medium = TextStyle {
            font_size: size,
            weight: FontWeight::Medium,
            ..TextStyle::default()
        };
        let measured: Vec<f32> = labels
            .iter()
            .enumerate()
            .map(|(i, label)| {
                let regular = text.shape(label, size).width;
                let width = if i == 3 {
                    regular
                } else {
                    regular.max(text.shape_styled(label, Some(&medium), size).unwrap().width)
                };
                (width + 2.0 * geom.padding_x).max(geom.min_segment_width)
            })
            .collect();
        let widest = measured.iter().copied().fold(0.0_f32, f32::max);
        let separators = geom.separator_width * (labels.len() - 1) as f32;
        let intrinsic_width = measured.iter().sum::<f32>() + separators;
        let minimum_equal_width = widest * labels.len() as f32 + separators;
        let offered = minimum_equal_width + 100.0;

        let mut intrinsic = make();
        let natural = measure(&mut intrinsic, &theme, &mut text, offered);
        assert_eq!(intrinsic.segment_widths, measured);
        assert_eq!(natural.size.width, intrinsic_width);
        intrinsic.selected = 2;
        assert_eq!(measure(&mut intrinsic, &theme, &mut text, offered).size, natural.size);
        assert_eq!(intrinsic.segment_widths, measured);

        let mut equal = make().with_equal_width(true);
        let legacy = measure(&mut equal, &theme, &mut text, offered);
        assert_eq!(equal.segment_widths, vec![widest; labels.len()]);
        assert_eq!(legacy.size.width, minimum_equal_width);

        let mut fill = make().with_fill_width(true);
        fill.focused = true;
        fill.focused_index = Some(2);
        fill.hovered_index = Some(3);
        let identity = fill.id;
        let filled = measure(&mut fill, &theme, &mut text, offered);
        assert!((filled.size.width - offered).abs() < 0.001);
        assert!((filled.content_size.width - offered).abs() < 0.001);
        let segment_width = (offered - separators) / labels.len() as f32;
        assert_eq!(fill.segment_widths, vec![segment_width; labels.len()]);
        assert!((fill.segment_widths.iter().sum::<f32>() + separators - fill.total_width).abs() < 0.001);
        for i in 0..labels.len() {
            let start = fill.segment_x_offsets[i];
            let end = start + fill.segment_widths[i];
            assert_eq!(fill.index_at_x(start), Some(i));
            assert_eq!(fill.index_at_x(end - 0.01), Some(i));
            assert_eq!(fill.index_at_x(end), None);
            if i + 1 < labels.len() {
                assert_eq!(fill.segment_x_offsets[i + 1], end + geom.separator_width);
            }
        }
        assert_eq!(fill.index_at_x(fill.total_width), None);

        let narrow_width = minimum_equal_width * 0.5;
        let narrow = measure(&mut fill, &theme, &mut text, narrow_width);
        assert_eq!(narrow.size.width, narrow_width);
        assert_eq!(narrow.content_size.width, minimum_equal_width);
        assert_eq!(fill.segment_widths, vec![widest; labels.len()]);
        for (width, minimum) in fill.segment_widths.iter().zip(&measured) {
            assert!(width >= minimum);
        }
        let offsets = fill.segment_x_offsets.clone();
        let repeated = measure(&mut fill, &theme, &mut text, narrow_width);
        assert_eq!(repeated.size, narrow.size);
        assert_eq!(repeated.content_size, narrow.content_size);
        assert_eq!(fill.segment_x_offsets, offsets);
        let unbounded = measure(&mut fill, &theme, &mut text, f32::INFINITY);
        assert_eq!(unbounded.size.width, intrinsic_width);
        assert_eq!(fill.segment_widths, measured);
        assert_eq!(fill.id, identity);
        assert_eq!(fill.selected, 1);
        assert!(fill.focused);
        assert_eq!(fill.focused_index, Some(2));
        assert_eq!(fill.hovered_index, Some(3));
        assert!(!fill.segments[3].enabled);
        let mut legacy_again = make().with_equal_width(true).with_fill_width(true).with_fill_width(false);
        assert_eq!(measure(&mut legacy_again, &theme, &mut text, offered).size, legacy.size);

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(GroupBox::new(NodeId(0), "Execution Flags")), None, 0);
        let column = tree.add_child(root, Box::new(Flex::column().with_spacing(5.0)), None, 0);
        crate::replace_widget!(tree, root, GroupBox::new(column, "Execution Flags"));
        let tip = tree.add_child(column, Box::new(TooltipHost::new("Execution mode for the session")), None, 0);
        let control = tree.add_child(tip, Box::new(make().with_fill_width(true)), None, 0);
        test_begin_frame_layout_tracking();
        {
            let _layout = crate::core::rect_authority::LayoutAuthorityGuard::enter();
            layout_tree(&mut tree, root, Constraints::new(offered + 100.0, offered + 100.0, 0.0, f32::INFINITY), &theme, &mut text, None);
        }
        let column_rect = tree.get_absolute_paint_rect(column).unwrap();
        let tip_rect = tree.get_absolute_paint_rect(tip).unwrap();
        let control_rect = tree.get_absolute_paint_rect(control).unwrap();
        assert!((control_rect.width - column_rect.width).abs() < 0.001);
        assert_eq!(control_rect.x, column_rect.x);
        assert_eq!(control_rect, tip_rect);
        let mounted = tree.node(control).unwrap().widget.as_any().downcast_ref::<SegmentedControl>().unwrap();
        assert!((mounted.total_width - control_rect.width).abs() < 0.001);
        assert!(mounted.segment_widths.iter().all(|width| *width >= widest));

        use crate::{
            core::{app::RetainedSceneTestHarness, layout::FlexParams, scene::SceneNode},
            widgets::label::Label,
        };

        let spacing = 8.0;
        let summary_width = 80.0;
        let partial_width = measured[0] + geom.separator_width + measured[1] * 0.5;
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::row().with_spacing(spacing)), None, 0);
        let tip = tree.add_child(root, Box::new(TooltipHost::new("Filter jobs")), None, 0);
        let control = tree.add_child(tip, Box::new(make()), None, 0);
        let summary = tree.add_child(root, Box::new(Label::new("Jobs status")), None, 1);
        tree.set_flex(summary, FlexParams::fixed(summary_width));
        let mut harness = RetainedSceneTestHarness::new();
        harness.frame(
            &mut tree,
            root,
            Constraints::tight(Size::new(partial_width + spacing + summary_width, geom.height)),
            &theme,
            &mut text,
            &crate::core::icons::builtin_registry(),
        );
        let bounds = tree.get_absolute_paint_rect(control).unwrap();
        let summary = tree.get_absolute_paint_rect(summary).unwrap();
        assert!((bounds.width - partial_width).abs() < 0.001);
        assert!((summary.x - bounds.right() - spacing).abs() < 0.001);
        let mounted = tree.node(control).unwrap().widget.as_any().downcast_ref::<SegmentedControl>().unwrap();
        assert_eq!(mounted.segment_widths, measured);
        assert_eq!(mounted.selected(), 1);
        let owner = tree.widget_id_for_node(control).unwrap();
        let exposed_segment = bounds.right() - geom.separator_width;
        assert_eq!(mounted.index_at_x(exposed_segment - bounds.x), Some(1));
        assert_eq!(tree.hit_test(exposed_segment, bounds.center().y).unwrap().widget_id, owner);
        assert_ne!(tree.hit_test(summary.x, bounds.center().y).map(|hit| hit.widget_id), Some(owner));

        let paint = harness.local_fragment(owner).unwrap();
        let [SceneNode::Clip(clip)] = paint.as_ref() else {
            panic!("ordinary bar must clip its allocation")
        };
        assert_eq!(clip.rect, bounds);
        assert!(clip.children.iter().any(|node| match node {
            SceneNode::BorderRect(border) => border.rect.right() > bounds.right(),
            SceneNode::BorderRectCorners(border) => border.rect.right() > bounds.right(),
            _ => false,
        }));
        let labels: Vec<_> = clip
            .children
            .iter()
            .filter_map(|node| match node {
                SceneNode::Text(label) => Some(label.text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(labels, ["Live"]);
    }

    #[test]
    fn segmented_control_selected_and_focus_perimeters_keep_first_internal_last_corners() {
        use crate::{
            core::{
                app::RetainedSceneTestHarness,
                event::{FusedInputEvent, InteractionDomains, Modifiers, PhysicalKeyCode, WindowId},
                event_router::EventRouter,
                math::Point,
                scene::SceneNode,
            },
            runtime::binding_registry::BindingRegistry,
        };
        use std::{cell::RefCell, rc::Rc, time::Instant};
        fn leaves<'a>(nodes: &'a [SceneNode], out: &mut Vec<&'a SceneNode>) {
            for node in nodes {
                out.push(node);
                if let SceneNode::Clip(clip) = node {
                    leaves(&clip.children, out);
                }
            }
        }
        for theme in [Theme::light(), Theme::dark()] {
            let calls = Rc::new(RefCell::new(Vec::new()));
            let observed = calls.clone();
            let control = SegmentedControl::new(vec![Segment::new("First"), Segment::new("Middle"), Segment::new("Last")], 0)
                .with_fill_width(true)
                .on_change(move |index| observed.borrow_mut().push(index));
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column()), None, 0);
            let node = tree.add_child(root, Box::new(control), None, 0);
            let owner = tree.node(node).unwrap().id;
            let mut text = FontManagerTextEngine::new();
            let icons = crate::core::icons::builtin_registry();
            let mut domains = InteractionDomains::new();
            let mut router = EventRouter::new();
            let mut bindings = BindingRegistry::new();
            let mut harness = RetainedSceneTestHarness::new();
            let frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine, domains: &InteractionDomains| {
                harness.frame_with_appearance(tree, root, Constraints::tight(Size::new(360.0, 100.0)), &theme, text, &icons, domains, WindowId::PRIMARY)
            };
            frame(&mut tree, &mut harness, &mut text, &domains);
            router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
            let bounds = tree.get_absolute_paint_rect(node).unwrap();
            let input = |tree: &mut WidgetTree,
                         domains: &mut InteractionDomains,
                         router: &mut EventRouter,
                         text: &mut FontManagerTextEngine,
                         bindings: &mut BindingRegistry,
                         code,
                         physical,
                         down| {
                let event = if down {
                    FusedInputEvent::KeyDown {
                        window_id:    WindowId::PRIMARY,
                        time:         Instant::now(),
                        key_code:     code,
                        physical_key: physical,
                        reservation:  None,
                        modifiers:    Modifiers::default(),
                        repeat:       false,
                    }
                } else {
                    FusedInputEvent::KeyUp {
                        window_id:    WindowId::PRIMARY,
                        time:         Instant::now(),
                        key_code:     code,
                        physical_key: physical,
                        reservation:  None,
                        modifiers:    Modifiers::default(),
                    }
                };
                router.route_input_event(tree, event, Some(root), text, None, domains.primary_state_mut(), bindings);
            };
            for index in 0..3 {
                if index > 0 {
                    input(&mut tree, &mut domains, &mut router, &mut text, &mut bindings, KeyCode::Right, PhysicalKeyCode::ArrowRight, true);
                    input(&mut tree, &mut domains, &mut router, &mut text, &mut bindings, KeyCode::Right, PhysicalKeyCode::ArrowRight, false);
                }
                input(&mut tree, &mut domains, &mut router, &mut text, &mut bindings, KeyCode::Enter, PhysicalKeyCode::Enter, true);
                input(&mut tree, &mut domains, &mut router, &mut text, &mut bindings, KeyCode::Enter, PhysicalKeyCode::Enter, false);
                assert!(frame(&mut tree, &mut harness, &mut text, &domains).scene_built);
                let control = tree.node(node).unwrap().widget.as_any().downcast_ref::<SegmentedControl>().unwrap();
                assert_eq!((control.selected, control.focused_index), (index, Some(index)));
                assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
                assert_eq!(tree.get_absolute_paint_rect(node).unwrap(), bounds);
                let target = RectF::new(bounds.x + control.segment_x_offsets[index], bounds.y, control.segment_widths[index], bounds.height);
                // Graphite aligns paint to the 1x target. Focus sits inside the
                // selected outline (SPEC-HAL-012 INV-012-GRAPHITE-FOCUS).
                let target = if theme.is_dark() {
                    RectF::new(target.x.round(), target.y.round(), target.right().round() - target.x.round(), target.bottom().round() - target.y.round())
                } else {
                    target
                };
                let inset = if theme.is_dark() { 1.0 } else { 0.0 };
                let radius = theme.chrome_radius(ControlChromeCategory::BinarySelector, theme.geometry.segmented_control.radius, false);
                let corners = control.selected_corners(index, radius).to_array();
                let ring_radius = theme.chrome_radius(ControlChromeCategory::BinarySelector, radius, false);
                let ring_corners = control.selected_corners(index, (ring_radius - inset).max(0.0)).to_array();
                let fragment = harness.local_fragment(owner).unwrap();
                let mut nodes = Vec::new();
                leaves(&fragment, &mut nodes);
                let perimeters = nodes
                    .iter()
                    .filter_map(|node| match node {
                        SceneNode::BorderRect(n) => Some((n.rect, [n.radius; 4], n.z_index)),
                        SceneNode::BorderRectCorners(n) => Some((n.rect, n.corners.to_array(), n.z_index)),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                if theme.is_dark() {
                    let frame = RectF::new(
                        bounds.x.round(), bounds.y.round(),
                        bounds.right().round() - bounds.x.round(),
                        bounds.bottom().round() - bounds.y.round(),
                    );
                    let inner = frame.expand(-1.0);
                    let marker = RectF::new(target.x, inner.bottom() - 2.0, target.width, 2.0).intersection(&inner).unwrap();
                    assert!(nodes.iter().any(|node| matches!(node, SceneNode::Rect(rect)
                        if rect.rect == marker && rect.z_index == LAYER_CONTENT + 4
                            && rect.color == crate::core::paint::Color::from_hex(0xd5d8da).into())));
                    assert!(perimeters.iter().all(|(_, _, z)| *z != LAYER_CONTENT + 4));
                } else {
                    assert!(perimeters.contains(&(target, corners, LAYER_CONTENT + 4)), "selected edge retains all four corners");
                }
                assert!(perimeters.contains(&(target.expand(-inset), ring_corners, LAYER_CONTENT + 7)), "framework focus retains all four corners");
                let clip = nodes
                    .iter()
                    .find_map(|node| match node {
                        SceneNode::Clip(c)
                            if c.children
                                .iter()
                                .any(|child| matches!(child, SceneNode::GradientRect(n) if n.z_index == LAYER_CONTENT + 1)) =>
                        {
                            Some(c)
                        }
                        _ => None,
                    })
                    .expect("ordinary mechanical selected fill keeps its existing rounded clip");
                let actual = clip.rounded.unwrap();
                assert_eq!((clip.rect, [actual.tl, actual.tr, actual.br, actual.bl]), (target, corners));
                let center = Point::new(target.x + target.width * 0.5, target.y + target.height * 0.5);
                assert_eq!(tree.hit_test(center.x, center.y).unwrap().widget_id, owner);
                assert_eq!(*calls.borrow(), (1..=index).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn segmented_control_focus_cue_follows_framework_owner_and_policy() {
        use crate::{
            core::{
                app::{RetainedSceneTestFrame, RetainedSceneTestHarness},
                event::{FusedInputEvent, InteractionDomains, Modifiers, PhysicalKeyCode, PointerId, UiInteractionPolicy, WindowId},
                event_router::EventRouter,
                math::Point,
                scene::SceneNode,
            },
            runtime::binding_registry::BindingRegistry,
            widgets::label::Label,
        };
        use std::{cell::Cell, rc::Rc, sync::Arc, time::Instant};

        fn selector(tree: &WidgetTree, node: NodeId) -> &SegmentedControl {
            tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
        }
        fn composition(frame: &RetainedSceneTestFrame) -> Arc<[SceneNode]> {
            let [SceneNode::RetainedFragment(root)] = frame.scene_root.as_slice() else {
                panic!()
            };
            root.children.clone()
        }
        let calls = Rc::new(Cell::new(0));
        let observed = calls.clone();
        let control = SegmentedControl::new(vec![Segment::new("Live"), Segment::new("Replay")], 0)
            .with_fill_width(true)
            .on_change(move |_| observed.set(observed.get() + 1));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(12.0)), None, 0);
        let node = tree.add_child(root, Box::new(control), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("Stable peer")), None, 1);
        let [root_id, owner, peer_id] = [root, node, peer].map(|id| tree.node(id).unwrap().id);
        let geometry = |tree: &WidgetTree| {
            [root, node, peer].map(|id| {
                let entry = tree.node(id).unwrap();
                (entry.id, entry.widget.id(), tree.get_absolute_paint_rect(id).unwrap(), entry.layout_epoch)
            })
        };
        let stable_state = |tree: &WidgetTree| {
            let value = selector(tree, node);
            (
                value
                    .segments
                    .iter()
                    .map(|segment| (segment.label.clone(), segment.enabled))
                    .collect::<Vec<_>>(),
                value.selected,
                value.equal_width,
                value.fill_width,
                value.segment_widths.clone(),
                value.segment_x_offsets.clone(),
                value.total_width,
                value.hovered_index,
                (value.hover_t, value.hover_anim),
                value.invalidate_targets.clone(),
            )
        };
        let internal_target = |tree: &WidgetTree| {
            let value = selector(tree, node);
            (value.focused, value.focused_index)
        };
        let focus_layer = LAYER_CONTENT + 7;
        fn leaves(nodes: &[SceneNode]) -> Vec<&SceneNode> {
            let mut out = Vec::new();
            for node in nodes {
                match node {
                    SceneNode::Clip(clip) => out.extend(leaves(&clip.children)),
                    _ => out.push(node),
                }
            }
            out
        }
        let ordinary = |nodes: &[SceneNode]| {
            let nodes = leaves(nodes);
            let fills = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::RoundedRect(rect) => Some((rect.rect, rect.color, [rect.radius; 4], rect.z_index)),
                    SceneNode::RoundedRectCorners(rect) => Some((rect.rect, rect.color, rect.corners.to_array(), rect.z_index)),
                    SceneNode::GradientRect(rect) => Some((rect.rect, rect.gradient.stops[0].color.into(), [rect.radius; 4], rect.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let separators = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Rect(rect) => Some((rect.rect, rect.color, rect.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let borders = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::BorderRect(border) if border.z_index != focus_layer => {
                        Some((border.rect, border.fill_color, border.border_color, border.border_width, [border.radius; 4], border.z_index))
                    }
                    SceneNode::BorderRectCorners(border) if border.z_index != focus_layer => {
                        Some((border.rect, border.fill_color, border.border_color, border.border_width, border.corners.to_array(), border.z_index))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let labels = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Text(label) => Some((label.text.clone(), label.position, label.font_size, label.color, label.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            (fills, separators, borders, labels)
        };
        let theme = Theme::light();
        let icons = crate::core::icons::builtin_registry();
        let mut text = FontManagerTextEngine::new();
        let mut harness = RetainedSceneTestHarness::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let mut pointer_domains = InteractionDomains::with_ui_interaction_policy(UiInteractionPolicy::PointerDriven);
        let frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine, domains: &InteractionDomains| {
            harness.frame_with_appearance(tree, root, Constraints::tight(Size::new(400.0, 120.0)), &theme, text, &icons, domains, WindowId::PRIMARY)
        };
        let first = frame(&mut tree, &mut harness, &mut text, &pointer_domains);
        assert!(first.scene_built && !first.needs_next_frame);
        let mut composed = composition(&first);
        let mut previous = harness.local_fragment(owner).unwrap();
        let resting = ordinary(&previous);
        let state = stable_state(&tree);
        let bounds = geometry(&tree);
        let origin = bounds[1].2;
        let control = selector(&tree, node);
        assert!(control.fill_width);
        assert_eq!(control.total_width, origin.width);
        assert_eq!(control.segment_widths[0], control.segment_widths[1]);
        assert_eq!(control.segment_x_offsets[1], control.segment_widths[0] + theme.geometry.segmented_control.separator_width);
        let targets = (0..2)
            .map(|index| RectF::new(origin.x + control.segment_x_offsets[index], origin.y, control.segment_widths[index], origin.height))
            .collect::<Vec<_>>();
        let points = targets
            .iter()
            .map(|rect| Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5))
            .collect::<Vec<_>>();
        let hits = |tree: &WidgetTree| {
            points
                .iter()
                .map(|point| {
                    let hit = tree.hit_test(point.x, point.y).unwrap();
                    (hit.widget_id, hit.local_pos, hit.absolute_bounds)
                })
                .collect::<Vec<_>>()
        };
        let original_hits = hits(&tree);
        assert!(original_hits.iter().all(|hit| hit.0 == owner));
        for (index, point) in points.iter().enumerate() {
            assert_eq!(control.index_at_x(point.x - origin.x), Some(index));
        }
        let selected = resting.0.iter().filter(|rect| rect.3 == LAYER_CONTENT + 1).collect::<Vec<_>>();
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].0, targets[0]);
        let recipe = theme.segmented_control_recipe(true).unwrap();
        assert_eq!(selected[0].1, recipe.selected.stops[0].color.into());
        assert_eq!(resting.3.len(), 2);
        let radius = theme.chrome_radius(ControlChromeCategory::BinarySelector, theme.geometry.segmented_control.radius, false);
        let ring_radius = theme.chrome_radius(ControlChromeCategory::BinarySelector, radius, false);
        let ring_radii = (0..2).map(|index| control.selected_corners(index, ring_radius).to_array()).collect::<Vec<_>>();
        let peer_fragment = harness.local_fragment(peer_id).unwrap();
        let root_fragment = harness.local_fragment(root_id).unwrap();
        let check_projection = |nodes: &[SceneNode], target: Option<usize>, phase: &str| {
            let rings = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::BorderRectCorners(border) if border.z_index == focus_layer => Some(border),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(rings.len(), usize::from(target.is_some()), "{phase}: segment cue must follow current framework owner and policy");
            if let Some(index) = target {
                let ring = rings[0];
                let chrome = theme.control_chrome(ControlChromeCategory::BinarySelector, ControlChromeState::Focused, ControlValidationState::Neutral);
                assert_eq!(ring.rect, targets[index]);
                assert_eq!(ring.border_color, chrome.focus_color.into());
                assert_eq!(ring.border_width, chrome.focus_width);
                assert_eq!(ring.corners.to_array(), ring_radii[index]);
                assert_eq!(ring.fill_color.a, 0.0);
                assert_eq!(ring.z_index, focus_layer);
                assert!(ring.rect.x >= origin.x && ring.rect.x + ring.rect.width <= origin.x + origin.width);
                assert!(resting.0.iter().all(|rect| rect.3 < ring.z_index));
                assert!(resting.2.iter().all(|border| border.5 < ring.z_index));
                assert!(resting.3.iter().all(|label| label.4 < ring.z_index));
            }
            assert_eq!(ordinary(nodes), resting);
        };
        let check_changed = |result: &RetainedSceneTestFrame, harness: &RetainedSceneTestHarness, previous: &Arc<[SceneNode]>, composed: &Arc<[SceneNode]>| {
            assert!(result.scene_built && !result.needs_next_frame);
            assert!(!Arc::ptr_eq(previous, &harness.local_fragment(owner).unwrap()));
            let next = composition(result);
            assert!(!Arc::ptr_eq(composed, &next));
            assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
            assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
            next
        };
        let check_stable = |tree: &WidgetTree| {
            assert_eq!(geometry(tree), bounds);
            assert_eq!(stable_state(tree), state);
            assert_eq!(hits(tree), original_hits);
            assert_eq!(calls.get(), 0);
            assert!(!tree.node(node).unwrap().dirty_layout);
        };
        let settle = |tree: &mut WidgetTree,
                      harness: &mut RetainedSceneTestHarness,
                      text: &mut FontManagerTextEngine,
                      domains: &InteractionDomains,
                      router: &mut EventRouter| {
            router.reset_continuous_frames_request();
            let local = harness.local_fragment(owner).unwrap();
            let idle = frame(tree, harness, text, domains);
            assert!(!idle.scene_built && !idle.visual_changed && !idle.needs_next_frame);
            assert!(Arc::ptr_eq(&local, &harness.local_fragment(owner).unwrap()));
            assert!(!router.continuous_frames_requested());
            check_stable(tree);
        };
        check_projection(&previous, None, "unfocused PointerDriven");

        router.request_focus_for_widget(&mut tree, owner, pointer_domains.primary_state_mut());
        assert_eq!(pointer_domains.primary_state().focus_manager.focused(), Some(owner));
        assert_eq!(internal_target(&tree), (true, Some(0)));
        let pointer = frame(&mut tree, &mut harness, &mut text, &pointer_domains);
        let fragment = harness.local_fragment(owner).unwrap();
        check_projection(&fragment, None, "first focused PointerDriven frame");
        assert_eq!(internal_target(&tree), (true, Some(0)));
        composed = check_changed(&pointer, &harness, &previous, &composed);
        previous = fragment;
        assert!(router.continuous_frames_requested());
        settle(&mut tree, &mut harness, &mut text, &pointer_domains, &mut router);

        let mut navigation_domains = InteractionDomains::new();
        router.request_focus_for_widget(&mut tree, owner, navigation_domains.primary_state_mut());
        assert_eq!(navigation_domains.primary_state().focus_manager.focused(), Some(owner));
        let navigation = frame(&mut tree, &mut harness, &mut text, &navigation_domains);
        let fragment = harness.local_fragment(owner).unwrap();
        check_projection(&fragment, Some(0), "first focused NavigationAndCapture frame");
        composed = check_changed(&navigation, &harness, &previous, &composed);
        previous = fragment;
        assert!(router.continuous_frames_requested());
        settle(&mut tree, &mut harness, &mut text, &navigation_domains, &mut router);

        router.route_input_event(
            &mut tree,
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         Instant::now(),
                key_code:     KeyCode::Right,
                physical_key: PhysicalKeyCode::ArrowRight,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            },
            Some(root),
            &mut text,
            None,
            navigation_domains.primary_state_mut(),
            &mut bindings,
        );
        assert_eq!(internal_target(&tree), (true, Some(1)));
        let moved = frame(&mut tree, &mut harness, &mut text, &navigation_domains);
        let fragment = harness.local_fragment(owner).unwrap();
        check_projection(&fragment, Some(1), "routed Right");
        composed = check_changed(&moved, &harness, &previous, &composed);
        previous = fragment;
        assert!(router.continuous_frames_requested());
        settle(&mut tree, &mut harness, &mut text, &navigation_domains, &mut router);

        navigation_domains.primary_state_mut().focus_manager.set_focus(None);
        assert_eq!(internal_target(&tree), (true, Some(1)));
        assert!(!tree.node(node).unwrap().dirty_paint);
        assert!(!tree.node(root).unwrap().dirty_composition);
        let lost = frame(&mut tree, &mut harness, &mut text, &navigation_domains);
        let fragment = harness.local_fragment(owner).unwrap();
        check_projection(&fragment, None, "actual owner None without widget callback");
        assert_eq!(internal_target(&tree), (true, Some(1)));
        composed = check_changed(&lost, &harness, &previous, &composed);
        previous = fragment;
        settle(&mut tree, &mut harness, &mut text, &navigation_domains, &mut router);

        navigation_domains.primary_state_mut().focus_manager.set_focus(Some(owner));
        assert_eq!(internal_target(&tree), (true, Some(1)));
        assert!(!tree.node(node).unwrap().dirty_paint);
        assert!(!tree.node(root).unwrap().dirty_composition);
        let restored = frame(&mut tree, &mut harness, &mut text, &navigation_domains);
        let fragment = harness.local_fragment(owner).unwrap();
        check_projection(&fragment, Some(1), "actual owner restored without widget callback");
        assert_eq!(internal_target(&tree), (true, Some(1)));
        check_changed(&restored, &harness, &previous, &composed);
        settle(&mut tree, &mut harness, &mut text, &navigation_domains, &mut router);
        assert_eq!(navigation_domains.primary_state().focus_manager.focused(), Some(owner));
        assert!(
            navigation_domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE)
                .is_none()
        );
    }

    #[test]
    fn segmented_control_hover_updates_stationary_retained_owner() {
        use crate::{
            core::{
                animation::{AnimationContext, AnimationSample, Timeline},
                app::RetainedSceneTestHarness,
                event::{FusedInputEvent, InteractionDomains, KeyboardAuthorityMode, PointerButtonsState, PointerDevice, PointerId, WindowId},
                event_router::EventRouter,
                math::Point,
                rect_authority::{PaintAuthorityGuard, UpdateAuthorityGuard},
                scene::{RectNode, SceneBuilder, SceneNode},
                widget::UpdateContext,
            },
            runtime::binding_registry::BindingRegistry,
            widgets::label::Label,
        };
        use std::{cell::Cell, rc::Rc, sync::Arc, time::Instant};

        fn selector(tree: &WidgetTree, node: NodeId) -> &SegmentedControl {
            tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
        }
        fn published(tree: &WidgetTree, node: NodeId) -> (f32, Option<TransitionHandle>) {
            let value = selector(tree, node);
            (value.hover_t, value.hover_anim)
        }
        fn publish(tree: &mut WidgetTree, node: NodeId, animation: Option<AnimationContext<'_>>) -> bool {
            let _update = UpdateAuthorityGuard::enter();
            let mut cx = UpdateContext::new(animation);
            cx.begin_widget_update_for_owner(tree.node(node).unwrap().id);
            tree.node_mut(node).unwrap().widget.update(0.0, &mut cx);
            let (paint, subtree, layout) = cx.take_widget_invalidations();
            assert!(!subtree && !layout);
            if paint {
                tree.mark_paint_dirty(node);
            }
            paint
        }
        fn overlay(nodes: &[SceneNode]) -> Option<(RectF, Option<[f32; 4]>, RectNode)> {
            let mut overlays = nodes
                .iter()
                .filter_map(|node| {
                    let SceneNode::Clip(clip) = node else {
                        return None;
                    };
                    let surface = match clip.children.as_slice() {
                        [SceneNode::GradientRect(_)] => return None,
                        [SceneNode::Rect(surface)] => surface,
                        _ => panic!("mechanical clip must retain its selected gradient or one hover Rect"),
                    };
                    Some((clip.rect, clip.rounded.as_ref().map(|corners| [corners.tl, corners.tr, corners.bl, corners.br]), surface.clone()))
                })
                .collect::<Vec<_>>();
            assert!(overlays.len() <= 1, "one real hover occurrence");
            overlays.pop()
        }
        let ordinary = |nodes: &[SceneNode]| {
            let fills = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::RoundedRect(rect) => Some((rect.rect, rect.color, [rect.radius; 4], rect.z_index)),
                    SceneNode::RoundedRectCorners(rect) => Some((rect.rect, rect.color, rect.corners.to_array(), rect.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let edges = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Rect(rect) => Some((rect.rect, rect.color, rect.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let borders = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::BorderRect(border) => {
                        Some((border.rect, border.fill_color, border.border_color, border.border_width, [border.radius; 4], border.z_index))
                    }
                    SceneNode::BorderRectCorners(border) => {
                        Some((border.rect, border.fill_color, border.border_color, border.border_width, border.corners.to_array(), border.z_index))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let labels = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Text(text) => Some((text.text.clone(), text.position, text.font_size, text.color, text.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let gradients = nodes
                .iter()
                .flat_map(|node| match node {
                    SceneNode::GradientRect(n) => vec![(None, n.rect, n.radius, n.gradient.clone(), n.z_index)],
                    SceneNode::Clip(clip) => clip
                        .children
                        .iter()
                        .filter_map(|child| match child {
                            SceneNode::GradientRect(n) => Some((
                                Some((clip.rect, clip.rounded.map(|corners| [corners.tl, corners.tr, corners.br, corners.bl]))),
                                n.rect,
                                n.radius,
                                n.gradient.clone(),
                                n.z_index,
                            )),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                })
                .collect::<Vec<_>>();
            (fills, edges, borders, labels, gradients)
        };
        let calls = Rc::new(Cell::new(0));
        let observed = calls.clone();
        let control = SegmentedControl::new(vec![Segment::new("Live"), Segment::new("Replay")], 0)
            .with_fill_width(true)
            .on_change(move |_| observed.set(observed.get() + 1));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(12.0)), None, 0);
        let node = tree.add_child(root, Box::new(control), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("Stable peer")), None, 1);
        let [root_id, owner, peer_id] = [root, node, peer].map(|id| tree.node(id).unwrap().id);
        let geometry = |tree: &WidgetTree| {
            [root, node, peer].map(|id| {
                let entry = tree.node(id).unwrap();
                (entry.id, entry.widget.id(), tree.get_absolute_paint_rect(id).unwrap(), entry.layout_epoch)
            })
        };
        let semantic = |tree: &WidgetTree| {
            let value = selector(tree, node);
            (
                value.selected,
                value.focused,
                value.focused_index,
                value
                    .segments
                    .iter()
                    .map(|segment| (segment.label.clone(), segment.enabled))
                    .collect::<Vec<_>>(),
                value.fill_width,
                value.equal_width,
                value.segment_widths.clone(),
                value.segment_x_offsets.clone(),
                value.total_width,
                value.invalidate_targets.clone(),
            )
        };
        let theme = Theme::light();
        let icons = crate::core::icons::builtin_registry();
        let mut text = FontManagerTextEngine::new();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let mut harness = RetainedSceneTestHarness::new();
        let frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine, domains: &InteractionDomains| {
            harness.frame_with_appearance(tree, root, Constraints::tight(Size::new(400.0, 120.0)), &theme, text, &icons, domains, WindowId::PRIMARY)
        };
        let route = |pos: Point,
                     tree: &mut WidgetTree,
                     router: &mut EventRouter,
                     text: &mut FontManagerTextEngine,
                     domains: &mut InteractionDomains,
                     bindings: &mut BindingRegistry,
                     animation: Option<AnimationContext<'_>>| {
            router.route_input_event(
                tree,
                FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    pos,
                    delta: (0.0, 0.0),
                    device: PointerDevice::Mouse,
                    buttons: PointerButtonsState {
                        primary:   false,
                        secondary: false,
                        auxiliary: false,
                    },
                },
                Some(root),
                text,
                animation,
                domains.primary_state_mut(),
                bindings,
            );
        };
        harness.advance_transition_time(0.0);
        frame(&mut tree, &mut harness, &mut text, &domains);
        router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
        assert!(router.continuous_frames_requested());
        frame(&mut tree, &mut harness, &mut text, &domains);
        router.reset_continuous_frames_request();
        let bounds = geometry(&tree);
        let state = semantic(&tree);
        let origin = bounds[1].2;
        let control = selector(&tree, node);
        assert_eq!(control.total_width, origin.width);
        let target = RectF::new(origin.x + control.segment_x_offsets[1], origin.y, control.segment_widths[1], origin.height);
        let point = Point::new(target.x + target.width * 0.5, target.y + target.height * 0.5);
        let outside = Point::new(origin.x - 2.0, origin.y - 2.0);
        let hit = |tree: &WidgetTree| {
            let result = tree.hit_test(point.x, point.y).unwrap();
            (result.widget_id, result.local_pos, result.absolute_bounds)
        };
        let original_hit = hit(&tree);
        let original = harness.local_fragment(owner).unwrap();
        let resting = ordinary(&original);
        assert_eq!(resting.2.iter().filter(|border| border.5 == LAYER_CONTENT + 3).count(), 1);
        let recipe = theme.segmented_control_recipe(true).expect("stock mechanical fixture");
        let radius = theme.chrome_radius(ControlChromeCategory::BinarySelector, theme.geometry.segmented_control.radius, false);
        let selected = RectF::new(origin.x + control.segment_x_offsets[0], origin.y, control.segment_widths[0], origin.height);
        assert_eq!(resting.4.len(), 2, "snapshot must contain actual background and selected gradients");
        assert_eq!(resting.4[0], (None, origin, radius, recipe.face.clone(), LAYER_CONTENT));
        assert_eq!(
            resting.4[1],
            (Some((selected, Some(control.selected_corners(0, radius).to_array()))), selected, 0.0, recipe.selected.clone(), LAYER_CONTENT + 1)
        );
        let peer_fragment = harness.local_fragment(peer_id).unwrap();
        let root_fragment = harness.local_fragment(root_id).unwrap();
        let check_overlay = |nodes: &[SceneNode], progress: Option<f32>| {
            let actual = overlay(nodes);
            assert_eq!(actual.is_some(), progress.is_some());
            if let Some(progress) = progress {
                let (clip, rounded, surface) = actual.unwrap();
                assert_eq!(clip, origin);
                let radius = theme.chrome_radius(ControlChromeCategory::BinarySelector, theme.geometry.segmented_control.radius, false);
                assert_eq!(rounded, Some(RoundedCorners::uniform(radius).to_array()));
                assert_eq!(surface.rect, target);
                let alpha = progress * progress * theme.styles.hover.max_alpha;
                let mut color = theme.colors.surfaces.level2;
                color.a = alpha;
                assert_eq!(surface.color, color.into());
                assert_eq!(surface.z_index, LAYER_CONTENT + 2);
            }
        };
        let check_stable = |tree: &WidgetTree, harness: &RetainedSceneTestHarness| {
            assert_eq!(geometry(tree), bounds);
            assert_eq!(semantic(tree), state);
            assert_eq!(hit(tree), original_hit);
            assert_eq!(calls.get(), 0);
            assert!(!tree.node(node).unwrap().dirty_layout);
            assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
            assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
            assert_eq!(ordinary(&harness.local_fragment(owner).unwrap()), resting);
        };

        route(point, &mut tree, &mut router, &mut text, &mut domains, &mut bindings, Some(harness.animation_context()));
        assert_eq!(domains.primary_state().hovered_widget, Some(owner));
        assert_eq!(selector(&tree, node).hovered_index, Some(1));
        let entered = published(&tree, node).1.unwrap();
        assert_eq!(harness.animation_context().sample::<f32>(entered), AnimationSample::Active(0.0));
        frame(&mut tree, &mut harness, &mut text, &domains);
        check_overlay(&harness.local_fragment(owner).unwrap(), None);
        frame(&mut tree, &mut harness, &mut text, &domains);
        let stationary_start = harness.local_fragment(owner).unwrap();
        assert!(!tree.node(node).unwrap().dirty_paint);
        harness.advance_transition_time(0.06);
        let advanced = frame(&mut tree, &mut harness, &mut text, &domains);
        let progressing = harness.local_fragment(owner).unwrap();
        let observed_alpha = overlay(&progressing).map(|entry| entry.2.color.a);
        eprintln!(
            "stationary input: overlay_alpha={observed_alpha:?} owner_reused={} scene_built={}",
            Arc::ptr_eq(&stationary_start, &progressing),
            advanced.scene_built
        );
        assert!(
            observed_alpha.is_some_and(|alpha| alpha > 0.0),
            "stationary admitted time must progress the actual retained clipped hover overlay without another input or forced dirtiness"
        );
        let AnimationSample::Active(value) = harness.animation_context().sample::<f32>(entered) else {
            panic!()
        };
        assert!(value > 0.0 && value < 1.0);
        check_overlay(&progressing, Some(value));
        assert_eq!(published(&tree, node).0, value);
        assert!(!Arc::ptr_eq(&stationary_start, &progressing));
        check_stable(&tree, &harness);
        let equal = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!equal.scene_built && !equal.visual_changed);
        assert!(Arc::ptr_eq(&progressing, &harness.local_fragment(owner).unwrap()));
        assert!(selector(&tree, node).needs_update());

        harness.advance_transition_time(0.09);
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        let before_paint = published(&tree, node);
        assert!(before_paint.0 > value && before_paint.0 < 1.0);
        assert!(Arc::ptr_eq(&progressing, &harness.local_fragment(owner).unwrap()));
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        for _ in 0..2 {
            let mut scene = SceneBuilder::new();
            let timeline = Timeline::new();
            let rects = Default::default();
            let mut hits = Vec::new();
            let mut tooltips = Vec::new();
            {
                let mut cx = PaintContext::new(
                    &tree,
                    &mut scene,
                    &theme,
                    &mut text,
                    &icons,
                    0,
                    &timeline,
                    &rects,
                    &mut hits,
                    &mut tooltips,
                    1.0,
                    None,
                    KeyboardAuthorityMode::Navigation,
                );
                let _paint = PaintAuthorityGuard::enter();
                selector(&tree, node).paint(&mut cx, origin, &[]);
            }
            check_overlay(&scene.build().root, Some(before_paint.0));
            assert_eq!(published(&tree, node), before_paint);
            assert_eq!(semantic(&tree), state);
        }
        frame(&mut tree, &mut harness, &mut text, &domains);
        check_overlay(&harness.local_fragment(owner).unwrap(), Some(before_paint.0));
        check_stable(&tree, &harness);
        harness.advance_transition_time(0.13);
        assert_eq!(harness.animation_context().sample::<f32>(entered), AnimationSample::Completed(1.0));
        frame(&mut tree, &mut harness, &mut text, &domains);
        assert_eq!(published(&tree, node), (1.0, None));
        check_overlay(&harness.local_fragment(owner).unwrap(), Some(1.0));
        assert!(!selector(&tree, node).needs_update());
        let terminal = harness.local_fragment(owner).unwrap();
        let idle = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!idle.scene_built && !idle.needs_next_frame);
        assert!(Arc::ptr_eq(&terminal, &harness.local_fragment(owner).unwrap()));

        route(outside, &mut tree, &mut router, &mut text, &mut domains, &mut bindings, Some(harness.animation_context()));
        assert_eq!(selector(&tree, node).hovered_index, None);
        let leaving = published(&tree, node).1.unwrap();
        frame(&mut tree, &mut harness, &mut text, &domains);
        check_overlay(&harness.local_fragment(owner).unwrap(), None);
        harness.advance_transition_time(0.17);
        frame(&mut tree, &mut harness, &mut text, &domains);
        let reversing_from = published(&tree, node).0;
        assert!(reversing_from > 0.0 && reversing_from < 1.0);
        route(point, &mut tree, &mut router, &mut text, &mut domains, &mut bindings, Some(harness.animation_context()));
        assert_eq!(harness.animation_context().sample::<f32>(leaving), AnimationSample::Cancelled);
        let reversed = published(&tree, node).1.unwrap();
        assert_eq!(harness.animation_context().sample::<f32>(reversed), AnimationSample::Active(reversing_from));
        frame(&mut tree, &mut harness, &mut text, &domains);
        check_overlay(&harness.local_fragment(owner).unwrap(), Some(reversing_from));
        harness.advance_transition_time(0.20);
        frame(&mut tree, &mut harness, &mut text, &domains);
        let retained = published(&tree, node).0;
        harness.animation_context().cancel(reversed);
        assert_eq!(harness.animation_context().sample::<f32>(reversed), AnimationSample::Cancelled);
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(published(&tree, node), (retained, None));
        assert!(!selector(&tree, node).needs_update());
        let cancelled = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!cancelled.scene_built && !cancelled.needs_next_frame);
        check_overlay(&harness.local_fragment(owner).unwrap(), Some(retained));

        route(outside, &mut tree, &mut router, &mut text, &mut domains, &mut bindings, Some(harness.animation_context()));
        let missed = published(&tree, node).1.unwrap();
        harness.advance_transition_time(0.40);
        harness.advance_transition_time(0.41);
        assert_eq!(harness.animation_context().sample::<f32>(missed), AnimationSample::Missing);
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(published(&tree, node), (0.0, None));
        assert!(!selector(&tree, node).needs_update());
        frame(&mut tree, &mut harness, &mut text, &domains);
        check_overlay(&harness.local_fragment(owner).unwrap(), None);

        route(point, &mut tree, &mut router, &mut text, &mut domains, &mut bindings, None);
        assert_eq!(published(&tree, node), (1.0, None));
        assert!(!selector(&tree, node).needs_update());
        frame(&mut tree, &mut harness, &mut text, &domains);
        check_overlay(&harness.local_fragment(owner).unwrap(), Some(1.0));
        route(outside, &mut tree, &mut router, &mut text, &mut domains, &mut bindings, Some(harness.animation_context()));
        let event_retiring = published(&tree, node).1.unwrap();
        route(point, &mut tree, &mut router, &mut text, &mut domains, &mut bindings, None);
        route(outside, &mut tree, &mut router, &mut text, &mut domains, &mut bindings, None);
        route(point, &mut tree, &mut router, &mut text, &mut domains, &mut bindings, None);
        assert_eq!(published(&tree, node), (1.0, None));
        assert!(selector(&tree, node).needs_update());
        assert!(!publish(&mut tree, node, None));
        assert!(!publish(&mut tree, node, None));
        assert_eq!(harness.animation_context().sample::<f32>(event_retiring), AnimationSample::Active(1.0));
        assert!(selector(&tree, node).needs_update());
        route(outside, &mut tree, &mut router, &mut text, &mut domains, &mut bindings, Some(harness.animation_context()));
        let replacement = published(&tree, node).1.unwrap();
        assert_ne!(replacement, event_retiring);
        assert_eq!(harness.animation_context().sample::<f32>(event_retiring), AnimationSample::Cancelled);
        assert_eq!(harness.animation_context().sample::<f32>(replacement), AnimationSample::Active(1.0));
        assert!(publish(&mut tree, node, None));
        assert_eq!(published(&tree, node), (0.0, None));
        assert!(selector(&tree, node).needs_update());
        assert!(!publish(&mut tree, node, None));
        assert_eq!(harness.animation_context().sample::<f32>(replacement), AnimationSample::Active(1.0));
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(harness.animation_context().sample::<f32>(replacement), AnimationSample::Cancelled);
        assert!(!selector(&tree, node).needs_update());
        assert!(!selector(&tree, node).needs_animation());
        frame(&mut tree, &mut harness, &mut text, &domains);
        let final_owner = harness.local_fragment(owner).unwrap();
        check_overlay(&final_owner, None);
        check_stable(&tree, &harness);
        let idle = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!idle.scene_built && !idle.visual_changed && !idle.needs_next_frame);
        assert!(Arc::ptr_eq(&final_owner, &harness.local_fragment(owner).unwrap()));
        assert!(!router.continuous_frames_requested());
        assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
        assert!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
    }
}
