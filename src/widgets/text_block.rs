// SPEC-HAL-048: Multi-line Text Layout - TextBlock Widget
// Migrated from legacy LineBreaker to ParagraphLayoutEngine

use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::Color;
use crate::core::paragraph::{LayoutParams, Line, Paragraph, ParagraphLayoutEngine, TextAlign};
use crate::core::text_selection::{
    ReadOnlyTextSelection, TextSelectionPolicy, hit_test_run, x_for_offset,
};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use std::borrow::Cow;

/// Multi-line text widget with wrapping and alignment.
///
/// Uses SPEC-048 ParagraphLayoutEngine for line breaking and layout,
/// while rendering through TextEngine for renderer compatibility.
pub struct TextBlock {
    id: WidgetInternalId,
    text: String,
    font_size: f32,
    /// Text color. None = use theme.colors.typography.primary (default).
    color: Option<Color>,
    align: TextAlign,
    wrap: bool,
    // Internal cache (SPEC-048: uses paragraph::Line instead of LineModel)
    lines: Vec<Line>,
    cached_width: f32,
    cached_size: Size,
    /// SPEC-HAL-315: Optional read-only text selection.
    text_selection: Option<ReadOnlyTextSelection>,
    /// Cached layout size for clip_bounds. Set during layout.
    layout_size: Option<Size>,
}

impl TextBlock {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            text: text.into(),
            font_size: 18.0,
            color: None, // Default: use theme.colors.typography.primary
            align: TextAlign::Left,
            wrap: true,
            lines: Vec::new(),
            cached_width: -1.0,
            cached_size: Size::zero(),
            text_selection: None,
            layout_size: None,
        }
    }

    pub fn with_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self.invalidate_cache();
        self
    }

    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn with_align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    pub fn with_wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self.invalidate_cache();
        self
    }

    pub(crate) fn set_font_size(&mut self, size: f32) {
        if (self.font_size - size).abs() > f32::EPSILON {
            self.font_size = size;
            self.invalidate_cache();
        }
    }

    pub(crate) fn set_color(&mut self, color: Option<Color>) {
        self.color = color;
    }

    /// Set the text content (runtime mutation)
    ///
    /// SPEC-HAL-158 INV-DIRTY-1: Automatic invalidation on state mutation.
    /// Caller must provide the NodeId so tree invalidation is enforced atomically.
    /// This makes it impossible to mutate layout-affecting state without propagation.
    pub fn set_text(
        &mut self,
        text: impl Into<String>,
        cx: &mut LayoutContext,
        node_id: crate::core::widget_tree::NodeId,
    ) {
        self.text = text.into();
        self.invalidate_cache();
        // SPEC-HAL-158 INV-DIRTY-1: Automatic tree invalidation (enforced, not caller-responsible)
        cx.tree.mark_layout_dirty(node_id);
        // INV-315-1: Sync selection text, clamp offsets.
        if let Some(ref mut sel) = self.text_selection {
            sel.set_text(self.text.clone());
        }
    }

    /// Get the text content
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Internal cache invalidation (private)
    ///
    /// SPEC-HAL-158 INV-DIRTY-1: This is internal-only. Public mutation paths
    /// (set_text) handle tree invalidation atomically. Builder-time methods
    /// (with_size, with_wrap, etc.) call this directly since widget is not yet in tree.
    fn invalidate_cache(&mut self) {
        self.cached_width = -1.0;
        self.lines.clear();
        self.cached_size = Size::zero();
        self.layout_size = None;
    }

    /// Extract the text substring for a given line.
    ///
    /// SPEC-048: Uses the merged span ranges from all runs in the line.
    /// Handles non-contiguous ranges by collecting and sorting.
    fn extract_line_text<'a>(&'a self, line: &Line) -> Option<Cow<'a, str>> {
        if line.runs.is_empty() {
            return Some(Cow::Borrowed(""));
        }

        // Collect all ranges from runs
        let mut ranges: Vec<_> = line.runs.iter().map(|run| run.range.clone()).collect();

        // Sort by start index
        ranges.sort_by_key(|r| r.start);

        // If single contiguous range, return borrowed slice
        if ranges.len() == 1 {
            let r = &ranges[0];
            return self.text.get(r.clone()).map(Cow::Borrowed);
        }

        // Multiple ranges: concatenate into owned string
        let mut out = String::new();
        for r in ranges {
            if let Some(slice) = self.text.get(r.clone()) {
                out.push_str(slice);
            }
        }

        Some(Cow::Owned(out))
    }

    /// SPEC-HAL-315: Enable text selection with the given policy.
    pub fn with_selection_policy(mut self, policy: TextSelectionPolicy) -> Self {
        if policy != TextSelectionPolicy::Disabled {
            self.text_selection = Some(ReadOnlyTextSelection::new(policy, self.text.clone()));
        }
        self
    }

    pub fn set_selection_policy(&mut self, policy: TextSelectionPolicy) {
        if policy == TextSelectionPolicy::Disabled {
            self.text_selection = None;
        } else {
            match &mut self.text_selection {
                Some(sel) => sel.set_policy(policy),
                None => {
                    self.text_selection =
                        Some(ReadOnlyTextSelection::new(policy, self.text.clone()));
                }
            }
        }
    }

    fn is_selectable(&self) -> bool {
        self.text_selection.is_some()
    }

    /// Compute the byte range of a line from its runs.
    fn line_byte_range(line: &Line) -> (usize, usize) {
        if line.runs.is_empty() {
            return (0, 0);
        }
        let start = line.runs.first().unwrap().range.start;
        let end = line.runs.last().unwrap().range.end;
        (start, end)
    }

    /// Hit-test: map (local_x, local_y) to a byte offset in self.text.
    ///
    /// Walks cached lines with the same cumulative-Y-rounding as paint
    /// to ensure hit positions match rendered positions.
    fn hit_test_position(
        &self,
        local_x: f32,
        local_y: f32,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
    ) -> usize {
        let mut cumulative_y = 0.0_f32;

        for line in &self.lines {
            let line_top = cumulative_y;
            cumulative_y += line.height;
            cumulative_y = cumulative_y.round();
            let line_bottom = cumulative_y;

            if local_y < line_bottom || std::ptr::eq(line, self.lines.last().unwrap()) {
                // This is the target line (or last line if Y is past all lines).
                let (line_byte_start, _line_byte_end) = Self::line_byte_range(line);
                if let Some(line_text) = self.extract_line_text(line) {
                    if !line_text.is_empty() {
                        let run = text_engine.shape(&line_text, self.font_size);
                        let local_offset = hit_test_run(&run, local_x);
                        return line_byte_start + local_offset;
                    }
                }
                return line_byte_start;
            }
            let _ = line_top;
        }
        self.text.len()
    }
}

impl WidgetDowncast for TextBlock {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TextBlock {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let max_width = constraints.max_width;

        // Detect cache invalidation: width changed OR cache empty
        if self.cached_width != max_width || self.lines.is_empty() {
            // Guard: zero or negative width produces degenerate layout.
            // Non-visible widgets may receive max_width=0.0 from parent.
            if max_width <= 0.0 {
                self.lines.clear();
                self.cached_width = max_width;
                self.cached_size = Size::zero();
                self.layout_size = Some(Size::zero());
                return LayoutResult::new(Size::zero(), Size::zero());
            }
            // Determine effective width for line breaking
            let effective_width = if self.wrap {
                if max_width.is_finite() {
                    max_width
                } else {
                    // "wrap with infinite max" is nonsense: treat as no-wrap
                    f32::INFINITY
                }
            } else {
                f32::INFINITY
            };

            // L2.INV1: Get canonical metrics from text engine for ALL lines
            let canonical_metrics = cx.text_engine.metrics("", self.font_size);

            // Build layout parameters
            let params = LayoutParams {
                max_width: effective_width,
                scale: 1.0, // UI thread operates in logical space
                canonical_metrics,
            };

            // Build paragraph with uniform styling
            let color = self.color.unwrap_or(cx.theme.colors.typography.primary);
            let paragraph = Paragraph::from_plain_text(self.text.clone(), self.font_size, color);

            // Use ParagraphLayoutEngine with the TextEngine's shaper
            self.lines = if let Some(shaper) = cx.text_engine.shaper() {
                ParagraphLayoutEngine::layout(&paragraph, shaper, &params)
            } else {
                // TODO: TextEngine without shaper - fallback to empty line
                // This should not happen with FontManagerTextEngine
                vec![Line::empty(canonical_metrics)]
            };

            // Compute natural extent from paragraph line metrics. A finite
            // parent width is a fill-width allocation; an unbounded measurement
            // must report shaped text width, never the infinity sentinel.
            let natural_width = self.lines.iter().map(|line| line.width).fold(0.0, f32::max);
            let resolved_width = if max_width.is_finite() {
                max_width
            } else {
                natural_width
            };
            let total_height: f32 = self.lines.iter().map(|l| l.height).sum();

            self.cached_width = max_width;
            self.cached_size = Size::new(resolved_width, total_height);
        }

        // Cache constrained size for clip_bounds.
        let constrained_h = self.cached_size.height.min(constraints.max_height);
        self.layout_size = Some(Size::new(
            self.cached_size.width.min(constraints.max_width),
            constrained_h,
        ));

        // SPEC-HAL-086 Stage 2: Return LayoutResult (no overflow)
        LayoutResult::fit(self.cached_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let container_width = rect.width;
        let color = self.color.unwrap_or(cx.theme.colors.typography.primary);
        let mut cumulative_y = 0.0_f32;

        // Selection range (if any).
        let sel_range = self.text_selection.as_ref().and_then(|sel| {
            if sel.has_selection() {
                Some(sel.range())
            } else {
                None
            }
        });
        let highlight_color = {
            let mut c = cx.theme.colors.accents.muted;
            c.a = cx.theme.typography.selection_alpha;
            c
        };

        let available_h = rect.height;

        for line in &self.lines {
            // Truncate: if this line's bottom exceeds available height, stop.
            if cumulative_y + line.height > available_h + 0.5 {
                break;
            }

            let x_offset = self.align.offset(line.width, container_width);
            let line_x = rect.x + x_offset;
            let line_y = rect.y + cumulative_y;

            if let Some(line_text) = self.extract_line_text(line) {
                if !line_text.is_empty() {
                    let run = cx.text_engine.shape(&line_text, self.font_size);

                    // Check if selection overlaps this line.
                    if let Some((sel_start, sel_end)) = sel_range {
                        let (lb_start, lb_end) = Self::line_byte_range(line);
                        if sel_end > lb_start && sel_start < lb_end {
                            let local_start = sel_start.max(lb_start) - lb_start;
                            let local_end = sel_end.min(lb_end) - lb_start;
                            let x0 = x_for_offset(&run, local_start);
                            let x1 = x_for_offset(&run, local_end);
                            if (x1 - x0) > 0.01 {
                                let bg = crate::core::paint::TextBackgroundSpan {
                                    x_offset: x0,
                                    y_offset: 0.0,
                                    width: x1 - x0,
                                    height: run.height,
                                    color: highlight_color,
                                };
                                cx.text_engine.draw_with_backgrounds(
                                    &run,
                                    line_x,
                                    line_y,
                                    color,
                                    vec![bg],
                                    crate::core::paint::LAYER_CONTENT,
                                    cx.scene,
                                );
                                cumulative_y += line.height;
                                cumulative_y = cumulative_y.round();
                                continue;
                            }
                        }
                    }

                    cx.text_engine.draw(
                        &run,
                        line_x,
                        line_y,
                        color,
                        crate::core::paint::LAYER_CONTENT,
                        cx.scene,
                    );
                }
            }

            cumulative_y += line.height;
            cumulative_y = cumulative_y.round();
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if self.text_selection.is_none() {
            return false;
        }

        match event {
            // ── PointerDown: start selection ──
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                    && pe.kind == PointerEventKind::Down
                    && pe.button == Some(PointerButton::Primary) =>
            {
                let click_count = cx.click_count();
                let in_capture = cx.has_pointer_capture();
                let shift = pe.modifiers.shift;
                let offset =
                    self.hit_test_position(pe.local_pos.0, pe.local_pos.1, cx.text_engine());
                let sel = self.text_selection.as_mut().unwrap();
                if sel.pointer_down(offset, click_count, shift, in_capture, shift) {
                    cx.capture_pointer(PointerButton::Primary);
                    return true;
                }
                false
            }

            // ── DoubleClick: word selection ──
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                    && pe.kind == PointerEventKind::DoubleClick
                    && pe.button == Some(PointerButton::Primary) =>
            {
                let in_capture = cx.has_pointer_capture();
                let offset =
                    self.hit_test_position(pe.local_pos.0, pe.local_pos.1, cx.text_engine());
                let sel = self.text_selection.as_mut().unwrap();
                if sel.pointer_down(offset, 2, false, in_capture, false) {
                    return true;
                }
                false
            }

            // ── TripleClick: select all ──
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                    && pe.kind == PointerEventKind::TripleClick
                    && pe.button == Some(PointerButton::Primary) =>
            {
                let in_capture = cx.has_pointer_capture();
                let offset =
                    self.hit_test_position(pe.local_pos.0, pe.local_pos.1, cx.text_engine());
                let sel = self.text_selection.as_mut().unwrap();
                if sel.pointer_down(offset, 3, false, in_capture, false) {
                    return true;
                }
                false
            }

            // ── PointerMove: extend drag selection ──
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                    && pe.kind == PointerEventKind::Move =>
            {
                let is_dragging = self
                    .text_selection
                    .as_ref()
                    .map_or(false, |s| s.is_dragging());
                if !is_dragging {
                    return false;
                }
                let offset =
                    self.hit_test_position(pe.local_pos.0, pe.local_pos.1, cx.text_engine());
                let sel = self.text_selection.as_mut().unwrap();
                sel.pointer_move(offset);
                true
            }

            // ── PointerUp: end drag ──
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                    && pe.kind == PointerEventKind::Up
                    && pe.button == Some(PointerButton::Primary) =>
            {
                let is_dragging = self
                    .text_selection
                    .as_ref()
                    .map_or(false, |s| s.is_dragging());
                if is_dragging {
                    let sel = self.text_selection.as_mut().unwrap();
                    sel.pointer_up();
                    cx.release_pointer();
                    return true;
                }
                false
            }

            // ── Escape: clear selection ──
            Event::Key(ke)
                if phase == EventPhase::Target && ke.is_down && ke.key_code == KeyCode::Escape =>
            {
                let sel = self.text_selection.as_mut().unwrap();
                if sel.has_selection() {
                    sel.clear();
                    return true;
                }
                false
            }

            // ── Text: Ctrl/Cmd+C copy, Ctrl/Cmd+A select all ──
            Event::Text(te) if phase == EventPhase::Target => {
                #[cfg(target_os = "macos")]
                let shortcut_mod = te.modifiers.meta;
                #[cfg(not(target_os = "macos"))]
                let shortcut_mod = te.modifiers.ctrl;

                if !shortcut_mod {
                    return false;
                }

                let sel = self.text_selection.as_mut().unwrap();
                match te.text.as_str() {
                    "c" | "C" => {
                        if let Some(text) = sel.copy_to_clipboard() {
                            cx.clipboard_set_text(&text);
                            return true;
                        }
                        false
                    }
                    "a" | "A" => {
                        sel.select_all();
                        true
                    }
                    _ => false,
                }
            }

            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        self.is_selectable()
    }

    fn focusable(&self) -> bool {
        self.is_selectable()
    }

    fn capture_eligible(&self) -> bool {
        self.is_selectable()
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.clear_read_only_text_selection();
    }

    fn on_capture_leave(&mut self, _cx: &mut EventContext) {
        if let Some(ref mut sel) = self.text_selection {
            if sel.policy() == TextSelectionPolicy::OnCapture {
                sel.clear();
            }
        }
    }

    fn clear_read_only_text_selection(&mut self) -> bool {
        let Some(sel) = self.text_selection.as_mut() else {
            return false;
        };
        if !sel.has_selection() && !sel.is_dragging() {
            return false;
        }
        sel.clear();
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "TextBlock"
    }
}

#[cfg(test)]
mod line_sequence_tests {
    use super::*;
    use crate::core::app::RetainedSceneTestHarness;
    use crate::core::icon::IconRegistry;
    use crate::core::scene::{SceneNode, TextNode};
    use crate::core::theme::Theme;
    use crate::core::widget_tree::WidgetTree;
    use crate::platform::font_manager_text_engine::FontManagerTextEngine;

    const TEXT: &str =
        "The left half of the image is visible. Its right half is covered by an orange rectangle.";

    fn collect_text<'a>(nodes: &'a [SceneNode], texts: &mut Vec<&'a TextNode>) {
        for node in nodes {
            match node {
                SceneNode::Text(text) => texts.push(text),
                SceneNode::RetainedFragment(fragment) => collect_text(&fragment.children, texts),
                SceneNode::Clip(clip) => collect_text(&clip.children, texts),
                SceneNode::Layer(layer) => collect_text(&layer.children, texts),
                SceneNode::Scroll(scroll) => collect_text(&scroll.children, texts),
                _ => {}
            }
        }
    }

    #[test]
    fn paragraph_line_order_reaches_text_block_paint_in_source_order() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(TextBlock::new(TEXT).with_size(23.0)), None, 0);
        let mut text_engine = FontManagerTextEngine::new();
        let mut harness = RetainedSceneTestHarness::new();
        let frame = harness.frame(
            &mut tree,
            root,
            Constraints {
                min_width: 371.0,
                max_width: 371.0,
                min_height: 0.0,
                max_height: 200.0,
            },
            &Theme::dark(),
            &mut text_engine,
            &IconRegistry::new(&[]),
        );

        let mut texts = Vec::new();
        collect_text(&frame.scene_root, &mut texts);
        let painted_lines: Vec<_> = texts.iter().map(|text| text.text.as_str()).collect();

        assert!(painted_lines.len() >= 3);
        assert_eq!(painted_lines.concat(), TEXT);
        assert!(
            texts
                .windows(2)
                .all(|pair| { pair[0].position.y < pair[1].position.y })
        );
    }
}
