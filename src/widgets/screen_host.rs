// RFC-HAL-018 Stage 4: ScreenHost Widget
//
// A stateless container widget that hosts the active screen and modal subtrees.
// ScreenHost itself does not know about AppRoot or screens - it's just a conduit
// where AppRoot rebuilds the active view subtree each frame.

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

/// RFC-HAL-018 Stage 4: Host widget for screen and modal subtrees.
///
/// ScreenHost is a **stateless container** that:
/// - Occupies the app's root area (fills available space)
/// - Hosts one "content subtree" created from the active base screen + modals
/// - Does NOT know about AppRoot, ScreenStack, or ModalStack
///
/// Model A1 rule: Screens own their widgets and state.
/// ScreenHost is just a mount point where AppRoot rebuilds subtrees each frame.
///
/// Layout: Fills available space, children get same constraints
/// Paint: No extra rendering, children paint themselves
/// Children ordering: child[0] = base screen, child[1..] = modals (bottom-to-top)
pub struct ScreenHost {
    id: WidgetInternalId,
}

impl ScreenHost {
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
        }
    }
}

impl Default for ScreenHost {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for ScreenHost {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ScreenHost {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        // ScreenHost fills available space
        let size = Size::new(constraints.max_width, constraints.max_height);

        // Layout all children with full constraints (no inset at container level)
        // INV-SCREENHOST-NO-INSET: ScreenHost MUST NOT apply root_inset.
        // root_inset is content padding, applied inside ScrollArea, not here.
        for &child_id in children {
            let child_size = cx.layout_child(child_id, constraints);
            // Position child at (0, 0) - full container allocation
            cx.set_child_rect(
                child_id,
                RectF::new(0.0, 0.0, child_size.width, child_size.height),
            );
        }

        // RFC-HAL-086 Stage 2: Return LayoutResult (no overflow)
        LayoutResult::fit(size)
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // ScreenHost does not paint anything itself.
        // Children (base screen, modals) are painted by the standard traversal.
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        // ScreenHost itself is not hit-testable; its children are.
        false
    }
}
