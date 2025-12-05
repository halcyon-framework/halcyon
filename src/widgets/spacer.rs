// RFC-HAL-011: Spacer (Empty Flexible Element)

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::utils::math::{RectF, Size};

/// Empty flexible element for spacing
pub struct Spacer {
    id: WidgetInternalId,
    pub min: f32,
    pub max: f32,
}

impl Spacer {
    pub fn new(min: f32, max: f32) -> Self {
        Self {
            id: WidgetInternalId::new(),
            min,
            max,
        }
    }

    /// Create a flexible spacer that expands to fill available space
    pub fn flex() -> Self {
        Self::new(0.0, f32::INFINITY)
    }

    /// Create a fixed-size spacer
    pub fn fixed(size: f32) -> Self {
        Self::new(size, size)
    }
}

impl Widget for Spacer {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // RFC-HAL-011 Section 3.7: Return min size; parent Row/Column distributes extra space
        // For now, return min size clamped to constraints
        let width = self.min.clamp(constraints.min_width, constraints.max_width);
        let height = self
            .min
            .clamp(constraints.min_height, constraints.max_height);

        // RFC-HAL-086 Stage 2: Return LayoutResult (no overflow)
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-011 Section 3.7: No painting
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        // RFC-HAL-011: No events
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}
