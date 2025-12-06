// RFC-HAL-011: FlexSpacer Widget
// A flexible spacer that expands to fill available space.
// Use with tree.set_flex(node, FlexParams::flexible(1.0)) for flex behavior.

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::widget::{LayoutContext, PaintContext, Widget};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::utils::math::{RectF, Size};

/// Flexible spacer widget.
///
/// Returns zero size in layout; relies on FlexParams to receive space from parent.
/// Use `tree.set_flex(node, FlexParams::flexible(1.0))` after adding to tree.
///
/// # Examples
/// ```ignore
/// // Flex spacer between two buttons in a row
/// let spacer = tree.add_child(row, Box::new(FlexSpacer::new()), None, 0);
/// tree.set_flex(spacer, FlexParams::flexible(1.0));
/// ```
pub struct FlexSpacer {
    id: WidgetInternalId,
}

impl FlexSpacer {
    /// Create a new flexible spacer.
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
        }
    }
}

impl Default for FlexSpacer {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for FlexSpacer {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Return minimum size from constraints.
        // First pass: constraints are loose, so we return (0, 0).
        // Second pass (relayout): constraints are tight with distributed width, so we return that.
        let size = Size::new(constraints.min_width, constraints.min_height);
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
}
