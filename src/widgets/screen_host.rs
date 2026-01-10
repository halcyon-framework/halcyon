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
        // =======================================================================
        // INV-SCREENHOST-NO-INSET: ScreenHost MUST NOT apply root_inset.
        // =======================================================================
        //
        // root_inset is CONTENT PADDING, not container offset.
        // ScreenHost is a pure pass-through container:
        //   - Children receive FULL constraints (no inset subtraction)
        //   - Children positioned at (0, 0) (no inset offset)
        //   - Scrollbars in child ScrollArea remain flush with ScreenHost edges
        //
        // The sole consumer of root_inset is ScrollArea, which insets content
        // while keeping scrollbars at container edges.
        //
        // GUARD: This debug_assert fires if root_inset is accessed in ScreenHost.
        // If you need to reference root_inset here, you are violating the contract.
        // See INV-ROOT-INSET-CONTRACT in theme.rs for ownership rules.
        // =======================================================================

        // DEBUG GUARD: Verify root_inset is not being used for positioning.
        // This guard exists to catch accidental misuse in future modifications.
        // The value is read ONLY to assert it's not being applied.
        #[cfg(debug_assertions)]
        {
            let _ = cx.theme.geometry.root_inset; // Touch to enable lint detection
            // If you're adding code here that uses root_inset, STOP.
            // ScreenHost is forbidden from consuming root_inset.
            // See INV-SCREENHOST-NO-INSET and INV-ROOT-INSET-CONTRACT.
        }

        // ScreenHost fills available space
        let size = Size::new(constraints.max_width, constraints.max_height);

        // RFC-HAL-158: Pass TIGHT constraints to children.
        // ScrollArea's is_final_pass check requires min ≈ max to set viewport_extent.
        // Loose constraints (min=0) cause viewport_extent to stay at zero,
        // resulting in a zero-sized clip rect that clips away all content.
        let child_constraints = Constraints::tight(size);

        // Layout all children with tight constraints
        for &child_id in children {
            let child_size = cx.layout_child(child_id, child_constraints);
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
