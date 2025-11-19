// RFC-HAL-011: Container Widget

use crate::core::event::{Event, EventPhase};
use crate::core::layout::Constraints;
use crate::core::scene::Color;
use crate::core::widget::{EventCtx, LayoutCtx, PaintCtx, Widget};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetId;
use crate::utils::math::{RectF, Size};

/// Generic wrapper for layout grouping & background
pub struct Container {
    id: WidgetId,
    pub child: NodeId,
    pub padding: f32,
    pub background: Option<Color>,
    pub radius: f32,
    pub fixed_width: Option<f32>,
    pub fixed_height: Option<f32>,
}

impl Container {
    pub fn new(child: NodeId, padding: f32) -> Self {
        Self {
            id: WidgetId::new(),
            child,
            padding,
            background: None,
            radius: 0.0,
            fixed_width: None,
            fixed_height: None,
        }
    }

    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn with_width(mut self, width: f32) -> Self {
        self.fixed_width = Some(width);
        self
    }

    pub fn with_height(mut self, height: f32) -> Self {
        self.fixed_height = Some(height);
        self
    }
}

impl Widget for Container {
    fn layout(
        &mut self,
        ctx: &mut LayoutCtx,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> Size {
        // RFC-HAL-011 Section 3.1: Apply padding on all sides
        let padding_2x = self.padding * 2.0;

        // Apply fixed width/height if specified
        let mut effective_constraints = constraints;
        if let Some(width) = self.fixed_width {
            effective_constraints.min_width = width;
            effective_constraints.max_width = width;
        }
        if let Some(height) = self.fixed_height {
            effective_constraints.min_height = height;
            effective_constraints.max_height = height;
        }

        // Reduce constraints by padding
        let child_constraints = Constraints::new(
            (effective_constraints.min_width - padding_2x).max(0.0),
            (effective_constraints.max_width - padding_2x).max(0.0),
            (effective_constraints.min_height - padding_2x).max(0.0),
            (effective_constraints.max_height - padding_2x).max(0.0),
        );

        // Layout child with reduced constraints
        let child_size = if let Some((mut child_widget, child_children, child_rect)) =
            ctx.tree.take_widget(self.child)
        {
            let size = child_widget.layout(ctx, child_constraints, &child_children);

            // Update child rect with new size and position (offset by padding)
            let new_rect = RectF::new(self.padding, self.padding, size.width, size.height);
            ctx.tree.restore_widget(self.child, child_widget, new_rect);

            size
        } else {
            Size::zero()
        };

        // Final size = child size + padding*2, or fixed dimensions if specified
        Size::new(
            self.fixed_width.unwrap_or(child_size.width + padding_2x),
            self.fixed_height.unwrap_or(child_size.height + padding_2x),
        )
    }

    fn paint(&self, ctx: &mut PaintCtx, rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-011 Section 3.1: If background exists, draw rounded rectangle
        if let Some(bg_color) = self.background {
            if self.radius > 0.0 {
                ctx.scene.push_rounded_rect(rect, bg_color, self.radius, 1);
            } else {
                ctx.scene.push_rect(rect, bg_color, 1);
            }
        }

        // Call child's paint
        if let Some(child_node) = ctx.tree.node(self.child) {
            let child_rect = RectF::new(
                rect.x + self.padding,
                rect.y + self.padding,
                rect.width - self.padding * 2.0,
                rect.height - self.padding * 2.0,
            );
            child_node.widget.paint(ctx, child_rect, &[]);
        }
    }

    fn id(&self) -> WidgetId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}
