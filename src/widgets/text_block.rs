// RFC-HAL-025: Multi-line Text Layout - TextBlock Widget

use crate::core::event::{Event, EventPhase};
use crate::core::layout::Constraints;
use crate::core::scene::Color;
use crate::core::text_linebreaker::{LineBreaker, LineModel, TextAlign};
use crate::core::widget::{EventCtx, LayoutCtx, PaintCtx, Widget};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetId;
use crate::utils::math::{RectF, Size};

/// Multi-line text widget with wrapping and alignment
pub struct TextBlock {
    id: WidgetId,
    text: String,
    font_size: f32,
    color: Color,
    align: TextAlign,
    wrap: bool,
    // Internal cache
    lines: Vec<LineModel>,
    cached_width: f32,
    cached_size: Size,
}

impl TextBlock {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: WidgetId::new(),
            text: text.into(),
            font_size: 18.0,
            color: Color::WHITE,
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
        self.color = color;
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
    /// RFC-HAL-026: Requires LayoutCtx to propagate layout invalidation
    pub fn set_text(&mut self, text: impl Into<String>, ctx: &mut LayoutCtx) {
        self.text = text.into();
        self.invalidate_cache();
        ctx.invalidate_layout(self.id);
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
    /// callers must also call `ctx.invalidate_layout(self.id())` to propagate layout
    /// dirtiness up the tree. Builder-time methods (with_size, with_wrap, etc.) do not
    /// need this since the widget is not yet in the tree.
    fn invalidate_cache(&mut self) {
        self.cached_width = -1.0;
        self.lines.clear();
        self.cached_size = Size::zero();
    }
}

impl Widget for TextBlock {
    fn layout(
        &mut self,
        ctx: &mut LayoutCtx,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> Size {
        let max_width = constraints.max_width;

        // Detect cache invalidation: width changed OR cache empty
        if self.cached_width != max_width || self.lines.is_empty() {
            // Re-run line breaking
            self.lines = LineBreaker::break_lines(
                &self.text,
                if self.wrap { max_width } else { f32::INFINITY },
                self.font_size,
                ctx.text_engine,
            );

            // Compute total height from real line metrics
            let total_height: f32 = self.lines.iter().map(|l| l.line_height).sum();

            self.cached_width = max_width;
            self.cached_size = Size::new(max_width, total_height);
        }

        self.cached_size
    }

    fn paint(&self, ctx: &mut PaintCtx, rect: RectF, _children: &[NodeId]) {
        let container_width = rect.width;
        let mut cumulative_y = 0.0_f32;

        for line in &self.lines {
            // Compute x offset based on alignment using rect.width only
            let x_offset = match self.align {
                TextAlign::Left => 0.0,
                TextAlign::Center => (container_width - line.width) * 0.5,
                TextAlign::Right => container_width - line.width,
            };

            let line_x = rect.x + x_offset;
            // Snap line Y to integer logical pixels to prevent macro wobble
            let line_y = (rect.y + cumulative_y).round();

            // Draw the cached shaped run
            ctx.text_engine
                .draw(&line.run, line_x, line_y, self.color, ctx.scene);

            // line_height already snapped in LineBreaker - no double rounding
            cumulative_y += line.line_height;
        }
    }

    fn handle_event(&mut self, _ctx: &mut EventCtx, _event: &Event, _phase: EventPhase) -> bool {
        // TextBlock is non-interactive
        false
    }

    fn id(&self) -> WidgetId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        // Pure display widget, clicks pass through
        false
    }
}
