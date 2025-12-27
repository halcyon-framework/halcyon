// FlowGrid - A preset wrapper around Flex for responsive grid layouts
//
// FlowGrid provides a simple API for creating responsive grids where items
// automatically wrap to new rows as the container width changes.

use crate::core::layout::{Alignment, FlexParams, LayoutResult};
use crate::core::math::RectF;
use crate::core::scene::Color;
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::flex::Flex;

/// A responsive grid that wraps items into rows
///
/// FlowGrid is a convenience wrapper around Flex that configures it for
/// flow/grid behavior. Items automatically wrap to new rows and grow to
/// fill available space while respecting a minimum item width.
///
/// RFC-HAL-XXX Stage 3.1: Stable Widget Identity
/// FlowGrid tracks its children to ensure stable identity across frames.
/// Children are captured on first layout and reused on subsequent layouts.
/// INV-FLOWGRID-IDENTITY-1: Children captured once, never recreated.
/// INV-FLOWGRID-IDENTITY-2: Stored children used for layout, not passed children.
pub struct FlowGrid {
    id: WidgetInternalId,
    flex: Flex,
    min_item_width: f32,
    spacing: f32,
    /// Stable child identity tracking.
    /// Once populated, these children are used for all subsequent layouts.
    /// This prevents widget recreation on rebuild.
    known_children: Vec<NodeId>,
}

impl FlowGrid {
    /// Create a new FlowGrid with the specified minimum item width
    ///
    /// Items will grow to fill available space but won't shrink below
    /// min_item_width. When items don't fit in a row, they wrap to the next.
    pub fn new(min_item_width: f32) -> Self {
        let flex = Flex::row().with_wrap().with_align_items(Alignment::Stretch);

        Self {
            id: WidgetInternalId::new(),
            flex,
            min_item_width,
            spacing: 0.0,
            known_children: Vec::new(),
        }
    }

    /// Set spacing between items (both horizontal and vertical)
    pub fn with_spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self.flex = Flex::row()
            .with_wrap()
            .with_align_items(Alignment::Stretch)
            .with_spacing(spacing);
        self
    }

    /// Set background color
    pub fn with_background(mut self, color: Color) -> Self {
        self.flex = Flex::row()
            .with_wrap()
            .with_align_items(Alignment::Stretch)
            .with_spacing(self.spacing)
            .with_background(color);
        self
    }

    /// Get the FlexParams for flow grid items
    ///
    /// Call this when adding children to configure them for flow behavior
    pub fn item_flex_params(&self) -> FlexParams {
        FlexParams {
            grow: 1.0,
            shrink: 1.0,
            basis: self.min_item_width,
        }
    }
}

impl WidgetDowncast for FlowGrid {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for FlowGrid {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: crate::core::layout::Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        // Invariant: FlowGrid requires positive min_item_width for proper tile sizing
        debug_assert!(
            self.min_item_width > 0.0,
            "FlowGrid: min_item_width must be > 0 for proper wrap behavior, got {}",
            self.min_item_width
        );

        // RFC-HAL-XXX Stage 3.1: Stable Widget Identity
        // INV-FLOWGRID-IDENTITY-1: Capture children on first layout, never recreate.
        // INV-FLOWGRID-IDENTITY-2: Use stored children for layout, not passed children.
        let layout_children: &[NodeId] = if self.known_children.is_empty() {
            // First layout: capture and store children
            if !children.is_empty() {
                self.known_children = children.to_vec();
                tracing::debug!(
                    "FlowGrid {:?}: captured {} children on first layout",
                    self.id,
                    children.len()
                );
            }
            children
        } else {
            // Subsequent layouts: use stored children (stable identity)
            // Only use stored children if they still exist in the tree
            let valid_children: Vec<NodeId> = self
                .known_children
                .iter()
                .filter(|&&id| cx.tree.node(id).is_some())
                .copied()
                .collect();

            if valid_children.len() != self.known_children.len() {
                // Some children were removed from tree - update our tracking
                self.known_children = valid_children;
            }

            // If passed children differ from stored (new widgets being added),
            // log a warning about identity instability
            if !children.is_empty() && children != self.known_children.as_slice() {
                tracing::warn!(
                    "FlowGrid {:?}: INV-FLOWGRID-IDENTITY VIOLATION - \
                     received {} new children but already have {} known children. \
                     This indicates widget recreation. Using known children.",
                    self.id,
                    children.len(),
                    self.known_children.len()
                );
            }

            &self.known_children
        };

        // Configure each child with flow grid flex params
        let params = self.item_flex_params();
        debug_assert!(
            params.basis > 0.0,
            "FlowGrid: basis must be > 0, got {}",
            params.basis
        );

        for &child_id in layout_children {
            cx.tree.set_flex(child_id, params);
        }

        // RFC-HAL-086 Stage 2: Delegate to internal Flex (returns LayoutResult)
        self.flex.layout(cx, constraints, layout_children)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-XXX Stage 3.1: Use stored children for consistent identity
        self.flex.paint(cx, rect, &self.known_children)
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}
