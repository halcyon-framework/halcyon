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
        // 1. Measure label text to account for its height
        let metrics = ctx.text_engine.metrics(&self.label, self.label_size);
        let label_height = metrics.line_height;

        // 2. Compute header height: border + padding_top + label + gap
        // This must match exactly what paint() draws
        let header_height =
            self.border_thickness + self.padding.top + label_height + self.label_gap;

        // 3. Derive inner constraints for content (below the header)
        let content_max_height =
            (constraints.max_height - header_height - self.padding.bottom).max(0.0);

        let inner_constraints = Constraints::new(
            0.0,
            (constraints.max_width - self.padding.left - self.padding.right).max(0.0),
            0.0,
            content_max_height,
        );

        // 4. Layout content
        if let Some((mut content_widget, content_children, _)) = ctx.tree.take_widget(self.content)
        {
            let size = content_widget.layout(ctx, inner_constraints, &content_children);

            // 5. Position content below header
            let content_rect =
                RectF::new(self.padding.left, header_height, size.width, size.height);
            ctx.tree
                .restore_widget(self.content, content_widget, content_rect);
        }

        // 6. Read back the actual content rect from tree (authoritative)
        let content_bottom = if let Some(content_rect) = ctx.tree.get_rect(self.content) {
            content_rect.y + content_rect.height
        } else {
            header_height
        };

        // 7. Legend size derived from actual content position
        let content_width = if let Some(content_rect) = ctx.tree.get_rect(self.content) {
            content_rect.width
        } else {
            0.0
        };

        let width = content_width + self.padding.left + self.padding.right;
        let height = content_bottom + self.padding.bottom;

        constraints.constrain(Size::new(width, height))
    }

    fn paint(&self, ctx: &mut PaintCtx, rect: RectF, _children: &[NodeId]) {
        // 1. Draw background if present
        if let Some(bg_color) = self.background {
            ctx.scene.push_rect(rect, bg_color, 1);
        }

        // 2. Measure label text width
        let (label_width, _) = ctx.text_engine.measure(&self.label, self.label_size);

        // 3. Compute label position (below border, with padding)
        // Must match layout: label_y = border_thickness + padding.top
        let label_x = rect.x + self.label_margin_left + self.label_gap;
        let label_y = rect.y + self.border_thickness + self.padding.top;

        // 4. Draw border with gap for label at the top edge
        let bt = self.border_thickness;

        // For fieldset appearance: draw top border with gap around label area
        // The gap is at the very top of the rect, label is drawn below it
        let gap_start = rect.x + self.label_margin_left;
        let gap_end = label_x + label_width + self.label_gap;

        // Left segment of top border
        if gap_start > rect.x {
            ctx.scene.push_rect(
                RectF::new(rect.x, rect.y, gap_start - rect.x, bt),
                self.border_color,
                2,
            );
        }

        // Right segment of top border (after gap)
        if gap_end < rect.x + rect.width {
            ctx.scene.push_rect(
                RectF::new(gap_end, rect.y, rect.x + rect.width - gap_end, bt),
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
