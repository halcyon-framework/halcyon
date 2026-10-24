// SPEC-HAL-274: SegmentedControl Widget
// Horizontal bar of mutually exclusive option segments.

use std::cell::Cell;

use crate::core::animation::{Animation, Easing, TransitionHandle};
use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT, RoundedCorners};
use crate::core::text_engine::compute_control_text_baseline_y;
use crate::core::theme::{ControlChromeCategory, ControlChromeState, ControlValidationState};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::{TreeWidgetId, WidgetInternalId};

// ============================================================================
// Segment Definition
// ============================================================================

#[derive(Clone)]
pub struct Segment {
    pub label: String,
    pub enabled: bool,
}

impl Segment {
    pub fn new(label: &str) -> Self {
        Self {
            label: label.to_string(),
            enabled: true,
        }
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

// ============================================================================
// Widget
// ============================================================================

pub struct SegmentedControl {
    id: WidgetInternalId,
    segments: Vec<Segment>,
    selected: usize,
    focused: bool,
    focused_index: Option<usize>,
    hovered_index: Option<usize>,
    on_change: Option<Box<dyn FnMut(usize)>>,
    equal_width: bool,
    fill_width: bool,
    // Cached layout data
    segment_widths: Vec<f32>,
    segment_x_offsets: Vec<f32>,
    total_width: f32,
    // Animation
    hover_t: Cell<f32>,
    hover_anim: Cell<Option<TransitionHandle>>,
    /// Sibling widgets to mark layout-dirty when the selection changes.
    /// Populated by tab-layout assemblies so that switching tabs forces the
    /// linked TabSwitcher to re-run its layout (otherwise it would be skipped
    /// as clean and the visible child would not update).
    invalidate_targets: Vec<TreeWidgetId>,
}

impl SegmentedControl {
    pub fn new(segments: Vec<Segment>, selected: usize) -> Self {
        debug_assert!(
            segments.len() >= 2,
            "SegmentedControl requires at least 2 segments"
        );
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
            hover_t: Cell::new(0.0),
            hover_anim: Cell::new(None),
            invalidate_targets: Vec::new(),
        }
    }

    pub fn on_change(mut self, f: impl FnMut(usize) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Register a sibling widget to mark layout-dirty whenever the selection
    /// changes. Used by `process_create_tab_layout` to wire a TabSwitcher.
    pub fn add_invalidate_target(&mut self, target: TreeWidgetId) {
        self.invalidate_targets.push(target);
    }

    pub fn with_equal_width(mut self, equal: bool) -> Self {
        self.equal_width = equal;
        self
    }

    /// Fill a finite offered width with equal segments (SPEC-HAL-274 layout addendum).
    /// Measured label minima remain logical overflow if the allocation is too narrow.
    /// Unbounded offers retain intrinsic sizing and the `with_equal_width` option.
    pub fn with_fill_width(mut self, fill: bool) -> Self {
        self.fill_width = fill;
        self
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn set_selected(&mut self, idx: usize) {
        if idx < self.segments.len() {
            self.selected = idx;
        }
    }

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

    fn index_at_x(&self, local_x: f32) -> Option<usize> {
        for (i, (&offset, &width)) in self
            .segment_x_offsets
            .iter()
            .zip(self.segment_widths.iter())
            .enumerate()
        {
            if local_x >= offset && local_x < offset + width {
                return Some(i);
            }
        }
        None
    }

    fn next_enabled(&self, from: usize, forward: bool) -> Option<usize> {
        let n = self.segments.len();
        for step in 1..=n {
            let idx = if forward {
                (from + step) % n
            } else {
                (from + n - step) % n
            };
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
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let geom = &cx.theme.geometry.segmented_control;
        let font_size = cx.theme.typography.font_size;

        // Measure each segment
        let mut widths: Vec<f32> = Vec::with_capacity(self.segments.len());
        for seg in &self.segments {
            let run = cx.text_engine.shape(&seg.label, font_size);
            let w = (run.width + 2.0 * geom.padding_x).max(geom.min_segment_width);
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
        if self.fill_width {
            LayoutResult::new(size, Size::new(total.max(w), geom.height))
        } else {
            LayoutResult::fit(size)
        }
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let geom = &cx.theme.geometry.segmented_control;
        let radius =
            cx.theme
                .chrome_radius(ControlChromeCategory::BinarySelector, geom.radius, false);
        let font_size = cx.theme.typography.font_size;
        let selector_chrome = cx.theme.control_chrome(
            ControlChromeCategory::BinarySelector,
            ControlChromeState::Idle,
            ControlValidationState::Neutral,
        );
        let selected_chrome = cx.theme.control_chrome(
            ControlChromeCategory::RaisedClickable,
            ControlChromeState::Idle,
            ControlValidationState::Neutral,
        );

        // Consume hover animation
        if let Some(handle) = self.hover_anim.get() {
            if let Some(value) = cx.get_animation::<f32>(handle) {
                self.hover_t.set(value);
            } else {
                self.hover_anim.set(None);
            }
        }

        // Widget background
        cx.scene.push_rounded_rect(
            rect,
            cx.theme.colors.surfaces.content,
            RoundedCorners::uniform(radius),
            LAYER_CONTENT,
            None,
        );

        // Selected segment fill
        if self.selected < self.segment_x_offsets.len() {
            let seg_x = rect.x + self.segment_x_offsets[self.selected];
            let seg_w = self.segment_widths[self.selected];
            let seg_rect = RectF::new(seg_x, rect.y, seg_w, rect.height);
            let corners = self.selected_corners(self.selected, radius);
            cx.scene.push_rounded_rect(
                seg_rect,
                selected_chrome
                    .fill
                    .unwrap_or(cx.theme.colors.controls.background),
                corners,
                LAYER_CONTENT + 1,
                None,
            );
        }

        // Hovered segment fill (non-selected)
        let hover_alpha = self.hover_t.get();
        if let Some(hi) = self.hovered_index {
            if hi != self.selected && hi < self.segment_x_offsets.len() && hover_alpha > 0.001 {
                let seg_x = rect.x + self.segment_x_offsets[hi];
                let seg_w = self.segment_widths[hi];
                let seg_rect = RectF::new(seg_x, rect.y, seg_w, rect.height);
                let alpha = hover_alpha * hover_alpha * cx.theme.styles.hover.max_alpha;
                let overlay_color = Color::from_srgb(1.0, 1.0, 1.0, alpha);
                cx.scene
                    .begin_clip(rect, Some(RoundedCorners::uniform(radius)));
                cx.scene
                    .push_rect(seg_rect, overlay_color, LAYER_CONTENT + 1, None);
                cx.scene.end_clip();
            }
        }

        // Separators between segments (skip adjacent to selected)
        for i in 0..self.segments.len() - 1 {
            if i == self.selected || i + 1 == self.selected {
                continue;
            }
            let sep_x = rect.x + self.segment_x_offsets[i] + self.segment_widths[i];
            let sep_inset = rect.height * 0.2;
            let sep_rect = RectF::new(
                sep_x,
                rect.y + sep_inset,
                geom.separator_width,
                rect.height - 2.0 * sep_inset,
            );
            cx.scene.push_rect(
                sep_rect,
                cx.theme.colors.borders.default,
                LAYER_CONTENT + 1,
                None,
            );
        }

        // Outer border
        cx.scene.push_border_rounded_rect(
            rect,
            selector_chrome.border_color,
            selector_chrome.border_width,
            RoundedCorners::uniform(radius),
            LAYER_CONTENT + 2,
            None,
        );

        // Focus ring on focused segment — SPEC-HAL-332 Phase 2:
        // ControlFocusStyle::HairlineRing sourced from the shared chrome
        // contract (no bespoke accent color / outset / radius math).
        if self.focused {
            if let Some(fi) = self.focused_index {
                if fi < self.segment_x_offsets.len() {
                    let chrome = cx.theme.control_chrome(
                        ControlChromeCategory::BinarySelector,
                        ControlChromeState::Focused,
                        ControlValidationState::Neutral,
                    );
                    let ring_radius = cx.theme.chrome_radius(
                        ControlChromeCategory::BinarySelector,
                        radius,
                        false,
                    );
                    let seg_x = rect.x + self.segment_x_offsets[fi];
                    let seg_w = self.segment_widths[fi];
                    let focus_rect = RectF::new(seg_x, rect.y, seg_w, rect.height);
                    let corners = self.selected_corners(fi, ring_radius);
                    cx.scene.push_border_rounded_rect(
                        focus_rect,
                        chrome.focus_color,
                        chrome.focus_width,
                        corners,
                        LAYER_CONTENT + 3,
                        None,
                    );
                }
            }
        }

        // Labels
        let metrics = cx.text_engine.font_metrics(font_size);
        let baseline_y = rect.y
            + compute_control_text_baseline_y(
                rect.height,
                metrics.ascent,
                metrics.descent,
                cx.theme.typography.baseline_offset,
            );
        let label_y = baseline_y - metrics.ascent;

        for (i, seg) in self.segments.iter().enumerate() {
            let text_color = if i == self.selected {
                cx.theme.colors.controls.text
            } else if seg.enabled {
                cx.theme.colors.typography.secondary
            } else {
                cx.theme.colors.typography.muted
            };

            let run = cx.text_engine.shape(&seg.label, font_size);
            let seg_x = rect.x + self.segment_x_offsets[i];
            let seg_w = self.segment_widths[i];
            let text_x = seg_x + (seg_w - run.width) * 0.5;

            cx.scene.push_text_with_backgrounds(
                &run,
                text_x,
                label_y,
                text_color,
                vec![],
                LAYER_CONTENT + 2,
                None,
            );
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                let (lx, ly) = pe.local_pos;

                match pe.kind {
                    PointerEventKind::Move => {
                        let prev = self.hovered_index;
                        self.hovered_index = if ly >= 0.0 && ly <= self.total_width.max(1.0) {
                            self.index_at_x(lx)
                        } else {
                            None
                        };
                        if prev != self.hovered_index {
                            // Hover changed — handled by on_hover_enter/leave at widget level
                        }
                        true
                    }
                    PointerEventKind::Down
                    | PointerEventKind::DoubleClick
                    | PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if let Some(idx) = self.index_at_x(lx) {
                            if self.segments[idx].enabled && idx != self.selected {
                                self.selected = idx;
                                // Keep the focus ring in sync with the active
                                // segment — otherwise it stays on whatever the
                                // last keyboard-focused index was.
                                self.focused_index = Some(idx);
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
            // Bound first: a stale focused_index would otherwise
            // panic on `self.segments[fi]` if it ever drifted
            // past segments.len().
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

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
        self.focused_index = Some(self.selected);
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        self.focused_index = None;
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        let anim = Animation {
            from: self.hover_t.get(),
            to: 1.0,
            duration: 0.12,
            easing: Easing::EaseOut,
        };
        if let Some(handle) = cx.start_animation(anim) {
            self.hover_anim.set(Some(handle));
        } else {
            self.hover_t.set(1.0);
            self.hover_anim.set(None);
        }
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.hovered_index = None;
        let anim = Animation {
            from: self.hover_t.get(),
            to: 0.0,
            duration: 0.12,
            easing: Easing::EaseIn,
        };
        if let Some(handle) = cx.start_animation(anim) {
            self.hover_anim.set(Some(handle));
        } else {
            self.hover_t.set(0.0);
            self.hover_anim.set(None);
        }
    }

    fn debug_type_name(&self) -> &'static str {
        "SegmentedControl"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::app::{layout_tree, test_begin_frame_layout_tracking};
    use crate::core::text_engine::TextEngine;
    use crate::core::theme::Theme;
    use crate::core::widget_tree::WidgetTree;
    use crate::platform::font_manager_text_engine::FontManagerTextEngine;
    use crate::widgets::{flex::Flex, groupbox::GroupBox, tooltip_host::TooltipHost};

    #[test]
    fn segmented_control_fill_width_preserves_intrinsic_and_segment_geometry() {
        fn measure(
            control: &mut SegmentedControl,
            theme: &Theme,
            text: &mut dyn TextEngine,
            max_width: f32,
        ) -> LayoutResult {
            let mut tree = WidgetTree::new();
            let mut cx = LayoutContext::new(&mut tree, text, theme);
            control.layout(
                &mut cx,
                Constraints::new(0.0, max_width, 0.0, f32::INFINITY),
                &[],
            )
        }

        let theme = Theme::default();
        let mut text = FontManagerTextEngine::new();
        let labels = ["Live", "Replay", "Canary", "Locked"];
        let make = || {
            SegmentedControl::new(
                labels
                    .iter()
                    .enumerate()
                    .map(|(i, label)| Segment::new(label).with_enabled(i != 3))
                    .collect(),
                1,
            )
        };
        let geom = &theme.geometry.segmented_control;
        let measured: Vec<f32> = labels
            .iter()
            .map(|label| {
                (text.shape(label, theme.typography.font_size).width + 2.0 * geom.padding_x)
                    .max(geom.min_segment_width)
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
        assert!(
            (fill.segment_widths.iter().sum::<f32>() + separators - fill.total_width).abs() < 0.001
        );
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
        let mut legacy_again = make()
            .with_equal_width(true)
            .with_fill_width(true)
            .with_fill_width(false);
        assert_eq!(
            measure(&mut legacy_again, &theme, &mut text, offered).size,
            legacy.size
        );

        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(GroupBox::new(NodeId(0), "Execution Flags")),
            None,
            0,
        );
        let column = tree.add_child(root, Box::new(Flex::column().with_spacing(5.0)), None, 0);
        crate::replace_widget!(tree, root, GroupBox::new(column, "Execution Flags"));
        let tip = tree.add_child(
            column,
            Box::new(TooltipHost::new("Execution mode for the session")),
            None,
            0,
        );
        let control = tree.add_child(tip, Box::new(make().with_fill_width(true)), None, 0);
        test_begin_frame_layout_tracking();
        {
            let _layout = crate::core::rect_authority::LayoutAuthorityGuard::enter();
            layout_tree(
                &mut tree,
                root,
                Constraints::new(offered + 100.0, offered + 100.0, 0.0, f32::INFINITY),
                &theme,
                &mut text,
                None,
            );
        }
        let column_rect = tree.get_absolute_paint_rect(column).unwrap();
        let tip_rect = tree.get_absolute_paint_rect(tip).unwrap();
        let control_rect = tree.get_absolute_paint_rect(control).unwrap();
        assert!((control_rect.width - column_rect.width).abs() < 0.001);
        assert_eq!(control_rect.x, column_rect.x);
        assert_eq!(control_rect, tip_rect);
        let mounted = tree
            .node(control)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<SegmentedControl>()
            .unwrap();
        assert!((mounted.total_width - control_rect.width).abs() < 0.001);
        assert!(mounted.segment_widths.iter().all(|width| *width >= widest));
    }
}
