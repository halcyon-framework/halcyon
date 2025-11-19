// RFC-HAL-011: Row (Horizontal Flex Layout)

use crate::core::event::{Event, EventPhase};
use crate::core::layout::Constraints;
use crate::core::widget::{EventCtx, LayoutCtx, PaintCtx, Widget};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetId;
use crate::utils::math::{RectF, Size};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignV {
    Top,
    Center,
    Bottom,
}

/// Horizontal flex layout container
pub struct Row {
    id: WidgetId,
    pub children: Vec<NodeId>,
    pub spacing: f32,
    pub align_vertical: AlignV,
}

impl Row {
    pub fn new(children: Vec<NodeId>) -> Self {
        Self {
            id: WidgetId::new(),
            children,
            spacing: 0.0,
            align_vertical: AlignV::Top,
        }
    }

    pub fn with_spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    pub fn with_align_vertical(mut self, align: AlignV) -> Self {
        self.align_vertical = align;
        self
    }
}

impl Widget for Row {
    fn layout(
        &mut self,
        ctx: &mut LayoutCtx,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> Size {
        if self.children.is_empty() {
            return Size::zero();
        }

        // RFC-HAL-011 Section 3.2: Query each child's intrinsic width with loose constraints
        let loose_constraints = Constraints::new(0.0, f32::INFINITY, 0.0, constraints.max_height);

        let mut child_sizes = Vec::with_capacity(self.children.len());
        let mut total_width = 0.0_f32;
        let mut max_height = 0.0_f32;

        for &child_id in &self.children {
            let child_size = if let Some((mut child_widget, child_children, child_rect)) =
                ctx.tree.take_widget(child_id)
            {
                let size = child_widget.layout(ctx, loose_constraints, &child_children);
                ctx.tree.restore_widget(child_id, child_widget, child_rect);
                size
            } else {
                Size::zero()
            };

            child_sizes.push(child_size);
            total_width += child_size.width;
            max_height = max_height.max(child_size.height);
        }

        // Add spacing
        let total_spacing = self.spacing * (self.children.len() - 1) as f32;
        total_width += total_spacing;

        // Clamp to constraints
        let final_width = total_width.clamp(constraints.min_width, constraints.max_width);
        let final_height = max_height.clamp(constraints.min_height, constraints.max_height);

        // Position children left→right
        let mut x_offset = 0.0_f32;

        for (i, &child_id) in self.children.iter().enumerate() {
            let child_size = child_sizes[i];

            // Calculate vertical alignment offset
            let y_offset = match self.align_vertical {
                AlignV::Top => 0.0,
                AlignV::Center => (final_height - child_size.height) * 0.5,
                AlignV::Bottom => final_height - child_size.height,
            };

            // Update child rect with final position
            if let Some(node) = ctx.tree.node_mut(child_id) {
                node.rect.x = x_offset;
                node.rect.y = y_offset;
                node.rect.width = child_size.width;
                node.rect.height = child_size.height;
                tracing::debug!(
                    "Row child {}: rect=({:.1}, {:.1}, {:.1}x{:.1})",
                    i,
                    x_offset,
                    y_offset,
                    child_size.width,
                    child_size.height
                );
            }

            x_offset += child_size.width + self.spacing;
        }

        Size::new(final_width, final_height)
    }

    fn paint(&self, ctx: &mut PaintCtx, rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-011 Section 3.2: Row paints nothing itself; children paint in their positions
        // Paint each logical child at its calculated position
        for &child_id in &self.children {
            if let Some(child_node) = ctx.tree.node(child_id) {
                let child_rect = RectF::new(
                    rect.x + child_node.rect.x,
                    rect.y + child_node.rect.y,
                    child_node.rect.width,
                    child_node.rect.height,
                );
                tracing::debug!(
                    "PAINT: WidgetId({}) parent_abs=({:.1}, {:.1}) child_rel=({:.1}, {:.1}) child_abs=({:.1}, {:.1})",
                    child_node.id.0,
                    rect.x,
                    rect.y,
                    child_node.rect.x,
                    child_node.rect.y,
                    child_rect.x,
                    child_rect.y
                );
                child_node.widget.paint(ctx, child_rect, &[]);
            }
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
