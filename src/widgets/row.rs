// RFC-HAL-011: Row (Horizontal Flex Layout)

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::utils::math::{RectF, Size};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignV {
    Top,
    Center,
    Bottom,
}

/// Horizontal flex layout container
pub struct Row {
    id: WidgetInternalId,
    pub children: Vec<NodeId>,
    pub spacing: f32,
    pub align_vertical: AlignV,
}

impl Row {
    pub fn new(children: Vec<NodeId>) -> Self {
        Self {
            id: WidgetInternalId::new(),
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
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        if self.children.is_empty() {
            // RFC-HAL-086 Stage 2: Return LayoutResult (no overflow)
            return LayoutResult::zero();
        }

        // RFC-HAL-011 Section 3.2: Query each child's intrinsic width with loose constraints
        // RFC-HAL-026: Use layout_child which honors dirty flags
        let loose_constraints = Constraints::new(0.0, f32::INFINITY, 0.0, constraints.max_height);

        let mut child_sizes = Vec::with_capacity(self.children.len());
        let mut total_width = 0.0_f32;
        let mut max_height = 0.0_f32;

        for &child_id in &self.children {
            // RFC-HAL-026: Use layout_child to honor dirty flags
            let child_size = cx.layout_child(child_id, loose_constraints);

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
            // RFC-HAL-026: Size is already set by layout_child, only set position
            cx.set_child_rect(
                child_id,
                RectF::new(x_offset, y_offset, child_size.width, child_size.height),
            );
            tracing::debug!(
                "Row child {}: rect=({:.1}, {:.1}, {:.1}x{:.1})",
                i,
                x_offset,
                y_offset,
                child_size.width,
                child_size.height
            );

            x_offset += child_size.width + self.spacing;
        }

        // RFC-HAL-086 Stage 2: Return LayoutResult (no overflow)
        LayoutResult::fit(Size::new(final_width, final_height))
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-011 Section 3.2: Row paints nothing itself
        // SPEC Section 6: Widget must paint ONLY itself, NOT its children
        // Children are painted by traversal in app::paint_node()

        // Row has no visual representation, so nothing to paint
        // All children will be painted automatically by traversal
        // with absolute rects computed from their relative positions
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        // RFC-HAL-011: Transparent, does not intercept events
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}
