// RFC-HAL-011: Panel (Framed / Bordered Container)

use crate::core::event::{Event, EventPhase};
use crate::core::layout::Constraints;
use crate::core::scene::Color;
use crate::core::widget::{EventCtx, LayoutCtx, PaintCtx, Widget};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetId;
use crate::utils::math::{RectF, Size};

/// Framed container with border and background
pub struct Panel {
    id: WidgetId,
    pub child: NodeId,
    pub margin: f32,
    pub padding: f32,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: f32,
    pub background: Color,
}

impl Panel {
    pub fn new(child: NodeId) -> Self {
        Self {
            id: WidgetId::new(),
            child,
            margin: 0.0,
            padding: 8.0,
            border_color: Color::from_hex(0x505050),
            border_width: 1.0,
            radius: 6.0,
            background: Color::from_hex(0x2a2a2a),
        }
    }

    pub fn with_margin(mut self, margin: f32) -> Self {
        self.margin = margin;
        self
    }

    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    pub fn with_border(mut self, color: Color, width: f32) -> Self {
        self.border_color = color;
        self.border_width = width;
        self
    }

    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn with_background(mut self, color: Color) -> Self {
        self.background = color;
        self
    }
}

impl Widget for Panel {
    fn layout(
        &mut self,
        ctx: &mut LayoutCtx,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> Size {
        // RFC-HAL-011 Section 3.4: Apply margin (external), padding (internal), border width
        let total_margin = self.margin * 2.0;
        let total_padding = self.padding * 2.0;
        let total_border = self.border_width * 2.0;
        let total_extra = total_margin + total_padding + total_border;

        // Reduce constraints for child
        let child_constraints = Constraints::new(
            (constraints.min_width - total_extra).max(0.0),
            (constraints.max_width - total_extra).max(0.0),
            (constraints.min_height - total_extra).max(0.0),
            (constraints.max_height - total_extra).max(0.0),
        );

        // Layout child
        let child_size = if let Some((mut child_widget, child_children, child_rect)) =
            ctx.tree.take_widget(self.child)
        {
            let size = child_widget.layout(ctx, child_constraints, &child_children);

            // Position child inside margin + border + padding
            let child_offset = self.margin + self.border_width + self.padding;
            let new_rect = RectF::new(child_offset, child_offset, size.width, size.height);
            ctx.tree.restore_widget(self.child, child_widget, new_rect);

            size
        } else {
            Size::zero()
        };

        // Final size includes margin, padding, border
        Size::new(
            child_size.width + total_extra,
            child_size.height + total_extra,
        )
    }

    fn paint(&self, ctx: &mut PaintCtx, rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-011 Section 3.4: Draw background, border, then child

        // Apply margin to get panel rect
        let panel_rect = RectF::new(
            rect.x + self.margin,
            rect.y + self.margin,
            rect.width - self.margin * 2.0,
            rect.height - self.margin * 2.0,
        );

        // Draw background
        if self.radius > 0.0 {
            ctx.scene
                .push_rounded_rect(panel_rect, self.background, self.radius, 2);
        } else {
            ctx.scene.push_rect(panel_rect, self.background, 2);
        }

        // Draw border
        if self.border_width > 0.0 {
            ctx.scene.push_border_rect(
                panel_rect,
                Color::TRANSPARENT,
                self.border_color,
                self.border_width,
                2,
            );
        }

        // Paint child (tree traversal handles this automatically)
        if let Some(child_node) = ctx.tree.node(self.child) {
            let child_offset = self.margin + self.border_width + self.padding;
            let child_rect = RectF::new(
                rect.x + child_offset,
                rect.y + child_offset,
                rect.width - (self.margin + self.border_width + self.padding) * 2.0,
                rect.height - (self.margin + self.border_width + self.padding) * 2.0,
            );
            child_node.widget.paint(ctx, child_rect, &[]);
        }
    }

    fn handle_event(&mut self, _ctx: &mut EventCtx, _event: &Event, _phase: EventPhase) -> bool {
        // RFC-HAL-011: Transparent, does not intercept events
        false
    }

    fn id(&self) -> WidgetId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}
