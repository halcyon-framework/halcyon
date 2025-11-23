// RFC-HAL-031: Multi-line Text Layout - TextBlock Widget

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

    /// Set the text content
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.invalidate_cache();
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
    fn invalidate_cache(&mut self) {
        self.cached_width = -1.0;
        self.lines.clear();
        self.cached_size = Size::zero();
    }

    /// Measure and cache text layout
    /// All line-breaking and shaping happens here
    fn measure(&mut self, ctx: &mut LayoutCtx, constraints: Constraints) {
        let max_width = if self.wrap {
            constraints.max_width
        } else {
            f32::INFINITY
        };

        // Check if we need to recompute
        if self.cached_width >= 0.0 && (self.cached_width - max_width).abs() < 0.001 {
            return; // Cache is valid
        }

        // Clear and recompute
        self.lines.clear();

        if self.wrap {
            // Wrap mode: use LineBreaker
            self.lines =
                LineBreaker::break_lines(&self.text, max_width, self.font_size, ctx.text_engine);
        } else {
            // No wrap: split by newlines only, use LineBreaker with INFINITY width
            self.lines = LineBreaker::break_lines(
                &self.text,
                f32::INFINITY,
                self.font_size,
                ctx.text_engine,
            );
        }

        // Compute and cache size
        let width = self
            .lines
            .iter()
            .map(|l| l.width)
            .fold(0.0f32, |a, b| a.max(b));
        let height: f32 = self.lines.iter().map(|l| l.line_height).sum();

        // Constrain to bounds
        let final_width = width.clamp(constraints.min_width, constraints.max_width);
        let final_height = height.clamp(constraints.min_height, constraints.max_height);

        self.cached_size = Size::new(final_width, final_height);
        self.cached_width = max_width;
    }
}

impl Widget for TextBlock {
    fn layout(
        &mut self,
        ctx: &mut LayoutCtx,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> Size {
        self.measure(ctx, constraints);
        self.cached_size
    }

    fn paint(&self, ctx: &mut PaintCtx, rect: RectF, _children: &[NodeId]) {
        let mut y = rect.y;

        for line in &self.lines {
            // Compute x based on alignment
            let x = match self.align {
                TextAlign::Left => rect.x,
                TextAlign::Center => rect.x + (rect.width - line.width) * 0.5,
                TextAlign::Right => rect.x + rect.width - line.width,
            };

            // Draw the shaped run
            ctx.text_engine.draw(&line.run, x, y, self.color, ctx.scene);

            y += line.line_height;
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
