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
    cache_valid: bool,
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
            cache_valid: false,
        }
    }

    pub fn with_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self.cache_valid = false;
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
        self.cache_valid = false;
        self
    }

    /// Set the text content
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.cache_valid = false;
    }

    /// Get the text content
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Invalidate cache (call after external changes)
    pub fn invalidate(&mut self) {
        self.cache_valid = false;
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

        // Check if we need to recompute lines
        let needs_recompute =
            !self.cache_valid || (self.wrap && (self.cached_width - max_width).abs() > 0.001);

        if needs_recompute {
            if self.wrap {
                // Wrap mode: break lines at max_width
                self.lines = LineBreaker::break_lines(
                    &self.text,
                    max_width,
                    self.font_size,
                    ctx.text_engine,
                );
                self.cached_width = max_width;
            } else {
                // No wrap: single line (or split by newlines only)
                self.lines = Vec::new();
                let metrics = ctx.text_engine.metrics(&self.text, self.font_size);

                // Still split by newlines for non-wrap mode
                let mut start = 0;
                for (i, c) in self.text.char_indices() {
                    if c == '\n' {
                        let line_text = &self.text[start..i];
                        let run = ctx.text_engine.shape(line_text, self.font_size);
                        let width = run.width;
                        self.lines.push(LineModel {
                            start,
                            end: i,
                            run,
                            width,
                            line_height: metrics.line_height,
                        });
                        start = i + 1;
                    }
                }
                // Final line
                let line_text = &self.text[start..];
                let run = ctx.text_engine.shape(line_text, self.font_size);
                let width = run.width;
                self.lines.push(LineModel {
                    start,
                    end: self.text.len(),
                    run,
                    width,
                    line_height: metrics.line_height,
                });

                self.cached_width = f32::INFINITY;
            }
            self.cache_valid = true;
        }

        // Compute size from lines
        let width = self
            .lines
            .iter()
            .map(|l| l.width)
            .fold(0.0f32, |a, b| a.max(b));
        let height: f32 = self.lines.iter().map(|l| l.line_height).sum();

        // Constrain to bounds
        let final_width = width.clamp(constraints.min_width, constraints.max_width);
        let final_height = height.clamp(constraints.min_height, constraints.max_height);

        Size::new(final_width, final_height)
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
