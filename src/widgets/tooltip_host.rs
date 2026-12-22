//! Ordinary tree wrapper that publishes passive plain-text tooltip regions.
//! SPEC-HAL-226A is Draft design provenance, not a new lifecycle authority.

use crate::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::tooltip::{TooltipPayload, TooltipPlacement},
    utils::id::WidgetInternalId,
};

/// Non-hit-testable wrapper that publishes tooltip content for its supplied paint rect.
///
/// The ordinary [`crate::core::widget_tree::WidgetTree`] owns the child. Layout
/// forwards the first child's constraints/control parts and result, placing it at
/// the origin, or returns zero size when absent; it does not validate every raw-tree
/// arity. Timing, visibility and placement belong to the App/window's manager and
/// frame owner. The wrapper owns no timer, focus or capture policy.
pub struct TooltipHost {
    /// Fresh wrapper identity, independent of its ordinary tree child.
    id: WidgetInternalId,

    /// Owned text published at this wrapper's actual paint bounds.
    content: TooltipPayload,

    /// Stored preference, initially Auto; registration does not resolve an anchor.
    placement: TooltipPlacement,
}

impl TooltipHost {
    /// Create a fresh wrapper identity with owned plain text and Auto preference.
    /// The child is supplied through the ordinary tree, not owned by this constructor.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id:        WidgetInternalId::new(),
            content:   TooltipPayload::Text(text.into()),
            placement: TooltipPlacement::Auto,
        }
    }

    /// Consume and return this wrapper with a new preference, preserving its identity.
    /// This does not compute placement or start the manager's lifecycle.
    pub fn with_placement(mut self, placement: TooltipPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Replace owned text while preserving the wrapper identity and placement preference.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.content = TooltipPayload::Text(text.into());
    }
}

impl WidgetDowncast for TooltipHost {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TooltipHost {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let Some(&child) = children.first() else {
            return LayoutResult::fit(Size::zero());
        };

        let result = cx.forward_control_parts(child, constraints);
        cx.set_child_rect(child, RectF::new(0.0, 0.0, result.size.width, result.size.height));
        LayoutResult::new(result.size, result.content_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.register_tooltip_at(rect, self.content.clone(), self.placement);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "TooltipHost"
    }
}
