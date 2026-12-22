// FlowGrid - A preset wrapper around Flex for responsive grid layouts
//
// FlowGrid provides a simple API for creating responsive grids where items
// automatically wrap to new rows as the container width changes.

use crate::{
    core::{
        layout::{Alignment, FlexParams, LayoutResult},
        math::RectF,
        paint::Color,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
    widgets::flex::Flex,
};

/// A responsive row/wrap preset over one owned [`Flex`].
///
/// Children wrap into rows, use cross-axis [`Alignment::Stretch`], and grow
/// into available row width. Spacing starts at zero and the background is absent.
/// During Layout, the tree-owned children receive the parameters returned by
/// [`Self::item_flex_params`]; the existing Flex owns their allocation.
///
/// The preferred item basis is not an unconditional minimum under every parent
/// constraint. Builders change their named property on the same Flex, preserving
/// other configuration and widget identity; they do not schedule mounted updates.
pub struct FlowGrid {
    id:             WidgetInternalId,
    flex:           Flex,
    min_item_width: f32,
}

impl FlowGrid {
    /// Creates a row/wrap/Stretch preset with a preferred logical item basis.
    ///
    /// `min_item_width` should be positive. Construction stores it unchanged;
    /// the existing debug assertion checks it during Layout, not here. Items
    /// wrap and receive growth/shrink weights of one, with this value as their
    /// basis. Parent constraints still govern allocation. Initial spacing is zero.
    pub fn new(min_item_width: f32) -> Self {
        let flex = Flex::row().with_wrap().with_align_items(Alignment::Stretch);

        Self {
            id: WidgetInternalId::new(),
            flex,
            min_item_width,
        }
    }

    /// Replaces the logical gap between items and rows, retaining the selected fill.
    ///
    /// This configures the same owned Flex without validation or mounted
    /// invalidation. It can precede or follow [`Self::with_background`].
    pub fn with_spacing(mut self, spacing: f32) -> Self {
        self.flex = self.flex.with_spacing(spacing);
        self
    }

    /// Replaces the background fill while retaining spacing and the existing preset.
    ///
    /// This configures the same owned Flex. Repeated background/spacing builders
    /// retain the latest value of each property independently, in either order.
    pub fn with_background(mut self, color: Color) -> Self {
        self.flex = self.flex.with_background(color);
        self
    }

    /// Returns growth one, shrink one, and the stored logical item basis.
    ///
    /// FlowGrid assigns these values to every actual tree child during Layout.
    /// Reading the parameters itself neither inserts children nor schedules layout.
    pub fn item_flex_params(&self) -> FlexParams {
        FlexParams {
            grow:   1.0,
            shrink: 1.0,
            basis:  self.min_item_width,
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
    fn layout(&mut self, cx: &mut LayoutContext, constraints: crate::core::layout::Constraints, children: &[NodeId]) -> LayoutResult {
        // Invariant: FlowGrid requires positive min_item_width for proper tile sizing
        debug_assert!(self.min_item_width > 0.0, "FlowGrid: min_item_width must be > 0 for proper wrap behavior, got {}", self.min_item_width);

        // Configure each child with flow grid flex params
        let params = self.item_flex_params();
        debug_assert!(params.basis > 0.0, "FlowGrid: basis must be > 0, got {}", params.basis);

        for &child_id in children {
            cx.tree.set_flex(child_id, params);
        }

        // SPEC-HAL-086 Stage 2: Delegate to internal Flex (returns LayoutResult)
        let result = self.flex.layout(cx, constraints, children);

        // Compute actual content height from child positions (post-Flex layout)
        // SPEC-HAL-141: Use getter for private geometry field
        let mut max_child_bottom: f32 = 0.0;
        for &child_id in children {
            if let Some(rect) = cx.tree.get_rect(child_id) {
                let child_bottom = rect.y + rect.height;
                if child_bottom > max_child_bottom {
                    max_child_bottom = child_bottom;
                }
            }
        }

        // HAL_DEBUG_FLOWGRID: Diagnostic for content height reporting
        #[cfg(debug_assertions)]
        if std::env::var_os("HAL_DEBUG_FLOWGRID").is_some() {
            eprintln!(
                "[HAL_DEBUG_FLOWGRID] FlowGrid layout: flex_size_h={:.1} flex_content_h={:.1} computed_content_h={:.1} max_h={:.1}",
                result.size.height, result.content_size.height, max_child_bottom, constraints.max_height,
            );
        }

        // FlowGrid reports actual content height for both size and content_size.
        // Parent containers (GroupBox, Flex) need the true height to position siblings correctly.
        // ScrollArea will clip and scroll if content exceeds viewport.
        LayoutResult::new(
            crate::core::math::Size::new(result.size.width, max_child_bottom),
            crate::core::math::Size::new(result.content_size.width, max_child_bottom),
        )
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        self.flex.paint(cx, rect, children)
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "FlowGrid"
    }
}
