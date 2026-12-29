// SPEC-HAL-011: FlexSpacer Widget
// A flexible spacer that expands to fill available space.
// Use with tree.set_flex(node, FlexParams::flexible(1.0)) for flex behavior.

use crate::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};

/// An unpainted spacer that takes the incoming minimum width and height.
///
/// Its natural size is zero under loose constraints. A flex parent can allocate
/// space through tight constraints after distributing growth with the child's
/// flex parameters. Configure a positive grow weight separately with
/// [`WidgetTree::set_flex`](crate::core::widget_tree::WidgetTree::set_flex) on an added child or
/// [`WidgetRecipe::with_flex`](crate::core::composition::WidgetRecipe::with_flex) in a recipe.
/// The spacer paints nothing and is not hit-testable. [`Default`] creates the
/// same spacer as [`Self::new`].
///
/// For one fixed request, use [`FixedSpacer`](crate::widgets::fixed_spacer::FixedSpacer).
/// For regular gaps between children, use [`Flex::with_spacing`](crate::widgets::flex::Flex::with_spacing).
///
/// # Examples
///
/// This isolated tree places a spacer between two buttons and gives it a grow weight of `1.0`.
///
/// ```
/// use halcyon::prelude::{Button, Flex, FlexParams, FlexSpacer, WidgetTree};
///
/// let mut tree = WidgetTree::new();
/// let row = tree.create_root(Box::new(Flex::row()), None, 0);
/// let back = tree.add_child(row, Box::new(Button::with_text("Back")), None, 0);
/// let gap = tree.add_child(row, Box::new(FlexSpacer::new()), None, 0);
/// let next = tree.add_child(row, Box::new(Button::with_text("Next")), None, 0);
///
/// assert_eq!(tree.get_flex(gap).grow, 0.0);
/// tree.set_flex(gap, FlexParams::flexible(1.0));
///
/// assert_eq!(tree.children(row), [back, gap, next]);
/// assert_eq!(tree.get_flex(gap).grow, 1.0);
/// ```
pub struct FlexSpacer {
    id: WidgetInternalId,
}

impl FlexSpacer {
    /// Creates a spacer whose size follows the incoming minimum constraints.
    ///
    /// Configure flex growth separately on the tree; this constructor only
    /// creates the spacer and its widget identity.
    pub fn new() -> Self {
        Self { id: WidgetInternalId::new() }
    }
}

impl Default for FlexSpacer {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for FlexSpacer {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for FlexSpacer {
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        // Invariant 4.1.4: Spacer returns 0 during natural measurement pass (loose constraints)
        // Second pass (relayout): constraints are tight with distributed width, so we return that.
        //
        // This behavior ensures:
        // - First pass: min_width=0 → returns 0, allowing flex distribution to compute share
        // - Second pass: min_width=distributed_width → returns exactly that width
        let size = Size::new(constraints.min_width, constraints.min_height);

        // Guard: When constraints are tight (min==max), we must return the exact size
        debug_assert!(size.width >= 0.0 && size.height >= 0.0, "FlexSpacer: size must be non-negative, got {:?}", size);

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
        "FlexSpacer"
    }
}
