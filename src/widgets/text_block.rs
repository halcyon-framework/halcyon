// RFC-HAL-048: Multi-line Text Layout - TextBlock Widget
// Migrated from legacy LineBreaker to ParagraphLayoutEngine

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paragraph::{LayoutParams, Line, Paragraph, ParagraphLayoutEngine, TextAlign};
use crate::core::scene::Color;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use std::borrow::Cow;

/// Multi-line text widget with wrapping and alignment.
///
/// Uses RFC-048 ParagraphLayoutEngine for line breaking and layout,
/// while rendering through TextEngine for renderer compatibility.
pub struct TextBlock {
    id: WidgetInternalId,
    text: String,
    font_size: f32,
    /// Text color. None = use theme.colors.typography.primary (default).
    color: Option<Color>,
    align: TextAlign,
    wrap: bool,
    // Internal cache (RFC-048: uses paragraph::Line instead of LineModel)
    lines: Vec<Line>,
    cached_width: f32,
    cached_size: Size,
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

    /// Set the text content (runtime mutation)
    ///
    /// RFC-HAL-087 Stage 3: Widgets no longer have access to their TreeWidgetId,
    /// so layout invalidation must be handled by the caller who has access to the tree.
    /// The LayoutContext parameter is retained for potential future use.
    pub fn set_text(&mut self, text: impl Into<String>, _cx: &mut LayoutContext) {
        self.text = text.into();
        self.invalidate_cache();
        // Layout invalidation must be handled by caller with access to TreeWidgetId
    }

    /// Get the text content
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Invalidate cache (call after external changes)
    pub fn invalidate(&mut self) {
        self.invalidate_cache();
    }

    /// Internal cache invalidation
    ///
    /// RFC-HAL-026: When used with runtime state changes (after widget is mounted),
    /// callers must also call `cx.invalidate_layout(self.id())` to propagate layout
    /// dirtiness up the tree. Builder-time methods (with_size, with_wrap, etc.) do not
    /// need this since the widget is not yet in the tree.
    fn invalidate_cache(&mut self) {
        self.cached_width = -1.0;
        self.lines.clear();
        self.cached_size = Size::zero();
    }

    /// Extract the text substring for a given line.
    ///
    /// RFC-048: Uses the merged span ranges from all runs in the line.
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

            // Compute total height from paragraph line metrics
            let total_height: f32 = self.lines.iter().map(|l| l.height).sum();

            self.cached_width = max_width;
            self.cached_size = Size::new(max_width, total_height);
        }

        // RFC-HAL-086 Stage 2: Return LayoutResult (no overflow)
        LayoutResult::fit(self.cached_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let container_width = rect.width;
        let color = self.color.unwrap_or(cx.theme.colors.typography.primary);
        let mut cumulative_y = 0.0_f32;

        for line in &self.lines {
            // Compute x offset based on alignment
            let x_offset = self.align.offset(line.width, container_width);

            let line_x = rect.x + x_offset;
            let line_y = rect.y + cumulative_y;

            // Extract text range from line's runs and draw via TextEngine
            // RFC-048: We use TextEngine::shape()+draw() for renderer compatibility,
            // accepting redundant shaping for architectural integrity.
            if let Some(line_text) = self.extract_line_text(line) {
                if !line_text.is_empty() {
                    let run = cx.text_engine.shape(&line_text, self.font_size);
                    cx.text_engine.draw(&run, line_x, line_y, color, cx.scene);
                }
            }

            cumulative_y += line.height;
            cumulative_y = cumulative_y.round(); // prevents non-linear accumulation (arc drift)
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        // TextBlock is non-interactive
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        // Pure display widget, clicks pass through
        false
    }
}
