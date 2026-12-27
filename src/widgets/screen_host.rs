//! Retained Screen attachment, projection storage and chrome/content allocation.
//!
//! The HAL018 retained Screen bridge and HAL248 projection pull use [`ScreenHost`]
//! as a stable attachment in the existing widget tree. Application/runtime
//! integration supplies the current resolved [`ProjectedSurfaceView`] and owns
//! binding qualification, fresh pulls and terminal clearing.
//!
//! Ordinary retained layout allocates explicit chrome and the HAL333 in-window
//! menu before Screen content. Anchored-popover and modal composition retain
//! their existing full-window allocation paths.

use crate::{
    compositor::ProjectedSurfaceView,
    core::{
        app::window_chrome::{ChromeRoots, current_node},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetTree},
    },
    utils::id::WidgetInternalId,
};

/// Stable same-tree attachment for Screen content, persistent chrome and a resolved projection.
///
/// Stores one complete [`ProjectedSurfaceView`], including its navigation, overlay
/// and focused-surface identities. Application/runtime integration owns the
/// current-frame pull, binding epochs and required clearing on lifecycle changes
/// or a failed current-epoch pull. A stored value alone does not prove freshness;
/// the host does not perform those checks or publish renderer state.
///
/// Explicit chrome roots and an optional menu child reserve strips during Layout.
/// Other children use the remaining content rectangle, except for the existing
/// anchored-popover and custom-chrome modal paths. Child roles come from their
/// registered identities and actual tree membership, rather than child order.
/// Ordinary traversal retains ownership of descendant painting and input.
pub struct ScreenHost {
    id:             WidgetInternalId,
    projected_view: Option<ProjectedSurfaceView>,
    menu_bar_child: Option<NodeId>,

    // INV-424-CHROME-ATTACHMENT: explicit persistent Top/Bottom/Left/Right roots.
    // These are role declarations; layout resolves their current direct children.
    chrome_slots: Option<ChromeRoots>,
}

impl ScreenHost {
    /// Creates a stable host with a fresh widget ID and no projection, menu or chrome.
    ///
    /// Construction does not mount children or request a projection pull.
    pub fn new() -> Self {
        Self {
            id:             WidgetInternalId::new(),
            projected_view: None,
            menu_bar_child: None,
            chrome_slots:   None,
        }
    }

    /// Replaces the single stored resolved projection with `view`.
    ///
    /// The caller must supply current-frame testimony qualified by the active binding
    /// and epoch. This setter stores it without pulling, validating freshness,
    /// scheduling work or invalidating the tree.
    pub fn set_projected_view(&mut self, view: ProjectedSurfaceView) {
        self.projected_view = Some(view);
    }

    /// Clears only the stored projection.
    ///
    /// The application/runtime binding owner calls this at its required lifecycle or
    /// failed-pull boundary. Menu and chrome declarations remain; no tree
    /// invalidation or navigation operation is requested.
    pub fn clear_projected_view(&mut self) {
        self.projected_view = None;
    }

    /// Borrows the currently stored complete projection, or returns `None` initially
    /// or after [`Self::clear_projected_view`].
    ///
    /// `Some` reports storage, not independent freshness or rendering completion.
    /// Reading it schedules no work.
    pub fn projected_view(&self) -> Option<&ProjectedSurfaceView> {
        self.projected_view.as_ref()
    }

    /// Stores or clears the in-window menu child's explicit identity.
    ///
    /// Layout recognizes `node` only when it is among the supplied actual children.
    /// This call neither mounts nor validates that child and requests no layout or
    /// invalidation; the composition owner supplies the same-tree menu.
    pub fn set_menu_bar_child(&mut self, node: Option<NodeId>) {
        self.menu_bar_child = node;
    }

    // Declare persistent chrome once; replacement is rejected by the existing assertion.
    pub(crate) fn set_chrome_slots(&mut self, slots: ChromeRoots) {
        assert!(self.chrome_slots.is_none(), "one persistent chrome declaration per host");
        self.chrome_slots = Some(slots);
    }

    // Resolve each explicit mount now, admitting only direct children of this host.
    fn chrome_roots(&self, tree: &WidgetTree, host: NodeId) -> [Option<NodeId>; 4] {
        std::array::from_fn(|index| {
            self.chrome_slots
                .as_ref()
                .and_then(|slots| slots[index].as_ref())
                .and_then(|mount| current_node(tree, mount))
                .filter(|node| tree.parent(*node) == Some(host))
        })
    }

    // Enumerate the currently resolved roots; descendants are classified below.
    pub(crate) fn chrome_members(&self, tree: &WidgetTree, host: NodeId) -> impl Iterator<Item = NodeId> {
        self.chrome_roots(tree, host).into_iter().flatten()
    }

    // Membership includes each qualified root and its same-tree descendants.
    pub(crate) fn is_chrome_member(&self, tree: &WidgetTree, host: NodeId, node: NodeId) -> bool {
        self.chrome_members(tree, host).any(|root| tree.is_descendant_or_same(node, root))
    }
}

impl Default for ScreenHost {
    /// Creates the same empty, fresh-ID host as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for ScreenHost {
    /// Borrows this concrete host through the shared widget downcast interface.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Borrows this concrete host mutably through the widget downcast interface.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ScreenHost {
    /// Reports no host-specific layout requirement for a theme change.
    ///
    /// Ordinary child and theme propagation retain their own layout decisions.
    fn theme_change_requires_layout(&self, _: &crate::core::theme::Theme, _: &crate::core::theme::Theme) -> bool {
        false
    }

    /// Allocates the supplied maximum extent through the existing retained tree.
    ///
    /// Uses `max_width` and `max_height` directly, without a finite fallback or root
    /// inset. Top and Bottom chrome reserve clamped measured strips first; Left and
    /// Right use the remaining height. The actual menu child's returned height then
    /// positions its strip and reduces the remaining content height.
    ///
    /// Other children receive tight content constraints at the remaining origin.
    /// An anchored-popover body receives loose full-window constraints at the origin;
    /// with custom chrome, actual modal-band children receive tight full-window
    /// constraints there so their shielding includes chrome. Returns the full supplied
    /// size after these ordinary child allocations.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        // INV-SCREENHOST-NO-INSET / INV-ROOT-INSET-CONTRACT: root_inset is not
        // applied here. This debug-only read performs no assertion or lint check.
        #[cfg(debug_assertions)]
        {
            let _ = cx.theme.geometry.root_inset;
        }

        // Preserve the supplied full extent; native geometry and insets have other owners.
        // SPEC-HAL-090 INV-ROOT-INSET-CONTENT (proposed) keeps the host allocation at its full extent.
        let size = Size::new(constraints.max_width, constraints.max_height);

        // INV-424-CHROME-LAYOUT: one ordinary allocation traversal. Horizontal
        // strips measure in full width; vertical strips use the remaining height.
        let slots = cx.current_node().map(|host| self.chrome_roots(cx.tree, host)).unwrap_or([None; 4]);
        let mut content = RectF::new(0.0, 0.0, size.width, size.height);

        for (index, child) in slots.into_iter().enumerate() {
            let Some(child) = child.filter(|child| children.contains(child)) else {
                continue;
            };

            // Top/Bottom reserve full-width strips before the side slots.
            if index < 2 {
                let measured = cx.layout_child(child, Constraints::new(content.width, content.width, 0.0, content.height));
                let height = measured.height.min(content.height).max(0.0);
                let y = if index == 0 { content.y } else { content.bottom() - height };

                cx.set_child_rect(child, RectF::new(content.x, y, content.width, height));
                if index == 0 {
                    content.y += height;
                }
                content.height -= height;
            } else {
                // Left/Right measure against the remaining content height.
                let measured = cx.layout_child(child, Constraints::new(0.0, content.width, content.height, content.height));
                let width = measured.width.min(content.width).max(0.0);
                let x = if index == 2 { content.x } else { content.right() - width };

                cx.set_child_rect(child, RectF::new(x, content.y, width, content.height));
                if index == 2 {
                    content.x += width;
                }
                content.width -= width;
            }
        }

        // SPEC-HAL-333 INV-G2: the actual registered menu measures within the
        // remaining width. Its returned height determines placement and subtraction.
        if let Some(bar_id) = self.menu_bar_child {
            if children.contains(&bar_id) {
                let bar_constraints = Constraints::new(content.width, content.width, 0.0, content.height);
                let bar_size = cx.layout_child(bar_id, bar_constraints);

                cx.set_child_rect(bar_id, RectF::new(content.x, content.y, content.width, bar_size.height));
                content.y += bar_size.height;
                content.height = (content.height - bar_size.height).max(0.0);
            }
        }

        // SPEC-HAL-158: tight constraints finalize child viewports, including
        // ScrollArea's viewport extent and corresponding clip geometry.
        let content_size = Size::new(content.width, content.height);
        let child_constraints = Constraints::tight(content_size);

        // Keep explicit role allocation separate from ordinary content and overlay children.
        for &child_id in children {
            // Configured menu and chrome roots have already received their allocation.
            if Some(child_id) == self.menu_bar_child || slots.contains(&Some(child_id)) {
                continue;
            }

            // Anchored-popover measurement retains its full-window coordinate space.
            if cx
                .current_node()
                .is_some_and(|host| crate::core::app::anchored_popover::body_child(cx.tree, host, child_id))
            {
                let measured = cx.layout_child(child_id, Constraints::loose(size));
                cx.set_child_rect(child_id, RectF::new(0.0, 0.0, measured.width, measured.height));
                continue;
            }

            // Modal coverage belongs to the existing modal composition owner.
            // In a custom host its window overlay also shields the chrome.
            if self.chrome_slots.is_some()
                && cx
                    .tree
                    .widget_id_for_node(child_id)
                    .is_some_and(|owner| matches!(cx.tree.modal_root_band(owner), Some(crate::core::paint::ModalPaintBand::Modal(_))))
            {
                let measured = cx.layout_child(child_id, Constraints::tight(size));
                cx.set_child_rect(child_id, RectF::new(0.0, 0.0, measured.width, measured.height));
                continue;
            }

            let child_size = cx.layout_child(child_id, child_constraints);
            cx.set_child_rect(child_id, RectF::new(content.x, content.y, child_size.width, child_size.height));
        }

        // The host itself fits the complete supplied extent.
        LayoutResult::fit(size)
    }

    /// Emits no primitives; ordinary traversal paints the actual descendants.
    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    /// Returns the stable widget identity created with this host.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Excludes the host itself from hit testing; descendant routing remains external.
    fn hit_testable(&self) -> bool {
        false
    }

    /// Returns the concrete `ScreenHost` name for widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "ScreenHost"
    }
}
