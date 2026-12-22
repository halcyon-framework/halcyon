// SPEC-HAL-011: FixedSpacer Widget
// A simple spacer with fixed dimensions. No children, no events, no painting.

use crate::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};

/// Reserves requested logical dimensions, clamped to incoming layout constraints.
///
/// Use in a column for vertical spacing or a row for horizontal spacing. Each
/// requested dimension is clamped independently, so tight parent constraints can
/// change the result. The spacer paints nothing and does not participate in hit-testing.
///
/// # Examples
/// ```ignore
/// // Vertical spacer in a column
/// tree.add_child(column, Box::new(FixedSpacer::vertical(100.0)), None, 0);
///
/// // Horizontal spacer in a row
/// tree.add_child(row, Box::new(FixedSpacer::horizontal(50.0)), None, 0);
/// ```
pub struct FixedSpacer {
    id:     WidgetInternalId,
    width:  f32,
    height: f32,
}

impl FixedSpacer {
    /// Stores the requested logical width and height for constraint-clamped layout.
    ///
    /// Construction does not validate or clamp either value.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            id: WidgetInternalId::new(),
            width,
            height,
        }
    }

    /// Requests zero width and the given logical height, typically in a column.
    ///
    /// Both dimensions remain subject to the incoming layout constraints.
    pub fn vertical(height: f32) -> Self {
        Self::new(0.0, height)
    }

    /// Requests the given logical width and zero height, typically in a row.
    ///
    /// Both dimensions remain subject to the incoming layout constraints.
    pub fn horizontal(width: f32) -> Self {
        Self::new(width, 0.0)
    }
}

impl WidgetDowncast for FixedSpacer {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for FixedSpacer {
    fn theme_change_requires_layout(&self, _: &crate::core::theme::Theme, _: &crate::core::theme::Theme) -> bool {
        false
    }

    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        // Return fixed size, clamped to constraints
        let size = Size::new(self.width.clamp(constraints.min_width, constraints.max_width), self.height.clamp(constraints.min_height, constraints.max_height));
        LayoutResult::fit(size)
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // No visual representation
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "FixedSpacer"
    }
}
