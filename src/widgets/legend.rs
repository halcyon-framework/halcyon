// Legend Widget - Fieldset-style group box with inline caption

use crate::core::layout::{Constraints, Padding};
use crate::core::scene::Color;
use crate::core::widget::{LayoutCtx, PaintCtx, Widget};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetId;
use crate::utils::math::{RectF, Size};

/// Legend widget - fieldset-style container with inline caption
///
/// Legend wraps a single content child and displays a caption text
/// inline with the top border (like HTML fieldset/legend).
pub struct Legend {
    id: WidgetId,
    pub content: NodeId,
    pub label: String,
    pub padding: Padding,
    pub border_thickness: f32,
    pub border_color: Color,
    pub background: Option<Color>,
    pub label_margin_left: f32,
    pub label_gap: f32,
    pub label_size: f32,
    pub label_color: Color,
}

impl Legend {
    pub fn new(content: NodeId, label: impl Into<String>) -> Self {
        Self {
            id: WidgetId::new(),
            content,
            label: label.into(),
            padding: Padding::all(8.0),
            border_thickness: 1.0,
            border_color: Color::from_hex(0xcccccc),
            background: None,
            label_margin_left: 8.0,
            label_gap: 6.0,
            label_size: 14.0,
            label_color: Color::WHITE,
        }
    }

    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = Padding::all(padding);
        self
    }

    pub fn with_edge_padding(mut self, padding: Padding) -> Self {
        self.padding = padding;
        self
    }

    pub fn with_border(mut self, thickness: f32, color: Color) -> Self {
        self.border_thickness = thickness;
        self.border_color = color;
        self
    }

    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    pub fn with_label_color(mut self, color: Color) -> Self {
        self.label_color = color;
        self
    }

    pub fn with_label_size(mut self, size: f32) -> Self {
        self.label_size = size;
        self
    }
}

impl Widget for Legend {
    fn layout(
        &mut self,
        ctx: &mut LayoutCtx,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> Size {
        // 1. Derive inner constraints (like Container)
        let inner_constraints = Constraints::new(
            0.0,
            (constraints.max_width - self.padding.left - self.padding.right).max(0.0),
            0.0,
            (constraints.max_height - self.padding.top - self.padding.bottom).max(0.0),
        );

        // 2. Layout content
        let child_size = if let Some((mut content_widget, content_children, _)) =
            ctx.tree.take_widget(self.content)
        {
            let size = content_widget.layout(ctx, inner_constraints, &content_children);

            // 3. Position content inside legend
            let content_rect =
                RectF::new(self.padding.left, self.padding.top, size.width, size.height);
            ctx.tree
                .restore_widget(self.content, content_widget, content_rect);

            size
        } else {
            Size::zero()
        };

        // 4. Legend size = child size + padding
        let size = Size::new(
            child_size.width + self.padding.left + self.padding.right,
            child_size.height + self.padding.top + self.padding.bottom,
        );

        constraints.constrain(size)
    }

    fn paint(&self, ctx: &mut PaintCtx, rect: RectF, _children: &[NodeId]) {
        // 1. Draw background if present
        if let Some(bg_color) = self.background {
            ctx.scene.push_rect(rect, bg_color, 1);
        }

        // 2. Measure label text
        let (label_width, _) = ctx.text_engine.measure(&self.label, self.label_size);
        let metrics = ctx.text_engine.metrics(&self.label, self.label_size);
        let label_height = metrics.line_height;

        // 3. Compute label position
        let label_x = rect.x + self.label_margin_left + self.label_gap;
        let label_y = rect.y - label_height / 2.0 + self.border_thickness;

        // 4. Draw border with gap for label
        let bt = self.border_thickness;

        // Left segment of top border
        let left_end = rect.x + self.label_margin_left;
        if left_end > rect.x {
            ctx.scene.push_rect(
                RectF::new(rect.x, rect.y, left_end - rect.x, bt),
                self.border_color,
                2,
            );
        }

        // Right segment of top border (after label)
        let right_start = label_x + label_width + self.label_gap;
        let right_end = rect.x + rect.width;
        if right_start < right_end {
            ctx.scene.push_rect(
                RectF::new(right_start, rect.y, right_end - right_start, bt),
                self.border_color,
                2,
            );
        }

        // Bottom border
        ctx.scene.push_rect(
            RectF::new(rect.x, rect.y + rect.height - bt, rect.width, bt),
            self.border_color,
            2,
        );

        // Left border
        ctx.scene.push_rect(
            RectF::new(rect.x, rect.y, bt, rect.height),
            self.border_color,
            2,
        );

        // Right border
        ctx.scene.push_rect(
            RectF::new(rect.x + rect.width - bt, rect.y, bt, rect.height),
            self.border_color,
            2,
        );

        // 5. Draw label text
        let run = ctx.text_engine.shape(&self.label, self.label_size);
        ctx.text_engine
            .draw(&run, label_x, label_y, self.label_color, ctx.scene);

        // Children are painted by tree traversal
    }

    fn id(&self) -> WidgetId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}
