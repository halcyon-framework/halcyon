//! Shared segmented-strip measurement and rendering.

use super::*;
use crate::core::{text_engine::TextEngine, theme::Theme};

/// Ordinary segment data for a read-only strip, with current and active parts separate.
#[derive(Clone, Debug, PartialEq)]
pub struct SegmentedPreview {
    /// Ordered labels and per-part availability.
    pub segments:    Vec<Segment>,
    /// Current visual value.
    pub selected:    usize,
    /// Optional part under illustration; never changes the current value.
    pub active_part: Option<usize>,
    /// Use the ordinary equal-width policy.
    pub equal_width: bool,
    /// Use the ordinary finite fill-width policy.
    pub fill_width:  bool,
}

impl SegmentedPreview {
    /// Declare an ordinary strip; ControlPreview validates membership atomically.
    pub fn new(segments: Vec<Segment>, selected: usize) -> Self {
        Self {
            segments,
            selected,
            active_part: None,
            equal_width: false,
            fill_width: false,
        }
    }
}

pub(crate) struct SegmentLayout {
    pub(crate) widths:  Vec<f32>,
    pub(crate) offsets: Vec<f32>,
    pub(crate) total:   f32,
    pub(crate) layout:  LayoutResult,
}

pub(crate) fn measure(
    theme: &Theme,
    text: &mut dyn TextEngine,
    constraints: Constraints,
    segments: &[Segment],
    equal_width: bool,
    fill_width: bool,
    disabled: bool,
) -> SegmentLayout {
    let geom = &theme.geometry.segmented_control;
    let font_size = theme.typography.font_size;
    let body = theme.ui_body(font_size);
    let active = theme.ui_text(font_size, crate::platform::font_manager::DesktopFont::SemiBold);

    // Reserve the selected caption's width before it becomes active.
    let mut widths: Vec<f32> = Vec::with_capacity(segments.len());

    for seg in segments {
        let run = body.shape(text, &seg.label);
        let width = if seg.enabled && !disabled && active.font.is_some() {
            active
                .shape_styled(text, &seg.label, None)
                .map_or(run.width, |selected| run.width.max(selected.width))
        } else {
            run.width
        };

        let w = (width + 2.0 * geom.padding_x).max(geom.min_segment_width);
        widths.push(w);
    }

    let sep_total = geom.separator_width * (segments.len() as f32 - 1.0);
    let finite_fill = fill_width && constraints.max_width.is_finite();

    if equal_width || finite_fill {
        let mut max_w = widths.iter().copied().fold(0.0_f32, f32::max);
        if finite_fill {
            let offered = (constraints.max_width - sep_total) / segments.len() as f32;
            max_w = max_w.max(offered);
        }

        for w in &mut widths {
            *w = max_w;
        }
    }

    // Compute x-offsets and total width
    let total: f32 = widths.iter().sum::<f32>() + sep_total;

    let mut offsets = Vec::with_capacity(segments.len());
    let mut x = 0.0;
    for (i, w) in widths.iter().enumerate() {
        offsets.push(x);
        x += w;
        if i < segments.len() - 1 {
            x += geom.separator_width;
        }
    }

    let w = total.min(constraints.max_width).max(constraints.min_width);
    let size = Size::new(w, geom.height);

    // Fill mode exposes the logical bar separately from its constrained allocation.
    let layout = if fill_width {
        LayoutResult::new(size, Size::new(total.max(w), geom.height))
    } else {
        LayoutResult::fit(size)
    };

    SegmentLayout {
        widths,
        offsets,
        total,
        layout,
    }
}

pub(crate) struct SegmentVisual<'a> {
    pub(crate) segments:          &'a [Segment],
    pub(crate) selected:          usize,
    pub(crate) segment_widths:    &'a [f32],
    pub(crate) segment_x_offsets: &'a [f32],
    pub(crate) total_width:       f32,
    pub(crate) fill_width:        bool,
    pub(crate) hovered_index:     Option<usize>,
    pub(crate) hover_t:           f32,
    pub(crate) focused_index:     Option<usize>,
    pub(crate) focus_cue:         bool,
    pub(crate) disabled:          bool,
}

impl SegmentVisual<'_> {
    fn enabled(&self, index: usize) -> bool {
        self.segments[index].enabled && !self.disabled
    }
    fn selected_corners(&self, idx: usize, radius: f32) -> RoundedCorners {
        selected_corners(self.segments.len(), idx, radius)
    }
    pub(crate) fn paint(&self, theme: &Theme, cx: &mut PaintContext, rect: RectF) {
        self.paint_resolved(theme, cx, rect)
    }
}

pub(super) fn selected_corners(count: usize, idx: usize, radius: f32) -> RoundedCorners {
    let is_first = idx == 0;
    let is_last = idx == count - 1;
    RoundedCorners {
        tl: if is_first { radius } else { 0.0 },
        tr: if is_last { radius } else { 0.0 },
        bl: if is_first { radius } else { 0.0 },
        br: if is_last { radius } else { 0.0 },
    }
}

impl SegmentVisual<'_> {
    fn paint_resolved(&self, theme: &Theme, cx: &mut PaintContext, rect: RectF) {
        let geom = &theme.geometry.segmented_control;
        let radius = theme.chrome_radius(ControlChromeCategory::BinarySelector, geom.radius, false);
        let font_size = theme.typography.font_size;
        let selector_chrome = theme.control_chrome(ControlChromeCategory::BinarySelector, ControlChromeState::Idle, ControlValidationState::Neutral);
        let selected_chrome = theme.control_chrome(ControlChromeCategory::RaisedClickable, ControlChromeState::Idle, ControlValidationState::Neutral);
        let recipe = theme.segmented_control_recipe(self.enabled(self.selected));
        let mechanical = recipe.is_some();
        let graphite = mechanical;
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
                for (i, _item) in self.segments.iter().enumerate().take(self.segment_widths.len()) {
                    if !self.enabled(i) && i != self.selected && i < self.segment_x_offsets.len() {
                        cx.scene
                            .push_rounded_rect(segment(i), disabled, self.selected_corners(i, radius), LAYER_CONTENT + 1, None);
                    }
                }
            }
        } else {
            cx.scene
                .push_rounded_rect(rect, theme.colors.surfaces.content, RoundedCorners::uniform(radius), LAYER_CONTENT, None);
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
                    .push_rounded_rect(seg_rect, selected_chrome.fill.unwrap_or(theme.colors.controls.background), corners, LAYER_CONTENT + 1, None);
            }
        }

        // Hover needs an unselected cached segment and a visible projected amount.
        let hover_alpha = self.hover_t;

        if let Some(hi) = self.hovered_index {
            if hi != self.selected
                && hi < self.segment_x_offsets.len()
                && hover_alpha > 0.001
                && (!graphite || self.segments.get(hi).is_some_and(|s| s.enabled && !self.disabled))
            {
                let seg_rect = segment(hi);
                let alpha = hover_alpha * hover_alpha * theme.styles.hover.max_alpha;
                let overlay_color = if mechanical {
                    let mut color = if graphite { theme.colors.controls.background_hover } else { theme.colors.surfaces.level2 };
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
            let edge = if graphite { theme.desktop_separator() } else { theme.colors.borders.default };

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
                    selected_rect,
                    recipe.selected_edge,
                    cx.one_px(),
                    self.selected_corners(self.selected, radius),
                    LAYER_CONTENT + 4,
                    None,
                );
            }
        }

        // SPEC-HAL-012/328: qualify the existing segment ring with current
        // framework ownership and application cue policy.
        if self.focus_cue {
            if let Some(fi) = self.focused_index {
                if fi < self.segment_x_offsets.len() {
                    let chrome = theme.control_chrome(ControlChromeCategory::BinarySelector, ControlChromeState::Focused, ControlValidationState::Neutral);
                    let ring_radius = theme.chrome_radius(ControlChromeCategory::BinarySelector, radius, false);
                    let focused = segment(fi);
                    // Offset the navigation cue inside the shared boundary.
                    let physical = graphite && theme.ordinary_control_focus();
                    let inset = if physical { 1.0_f32.min(focused.width.min(focused.height) * 0.25) } else { 0.0 };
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
        let body = theme.ui_body(font_size);
        let active = theme.ui_text(font_size, crate::platform::font_manager::DesktopFont::SemiBold);
        for (i, seg) in self.segments.iter().enumerate() {
            let text_color = if mechanical && !self.enabled(i) {
                theme.disabled_control_ink()
            } else if graphite && i == self.selected {
                theme.colors.typography.inverse
            } else if i == self.selected {
                theme.colors.controls.text
            } else if mechanical {
                theme.colors.typography.primary
            } else if self.enabled(i) {
                theme.colors.typography.secondary
            } else {
                theme.colors.typography.muted
            };

            let font = if i == self.selected && self.enabled(i) { active } else { body };
            let run = font.shape(cx.text_engine, &seg.label);
            let metrics = font.run_metrics(cx.text_engine, &run, None).expect("segment caption metrics");
            let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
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
}
