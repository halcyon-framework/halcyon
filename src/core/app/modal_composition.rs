//! HAL359 §2.6: AppRoot's closed, completed mount declaration.

use super::*;
use crate::core::{paint::ModalPaintBand, widget_tree::WidgetMountToken};

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct ModalCompositionDeclaration {
    host:     WidgetMountToken,
    members:  Vec<(WidgetMountToken, Option<ModalPaintBand>)>,
    overlays: Vec<crate::core::overlay_root::OverlayId>,
    popover:  Option<WidgetMountToken>,
}

impl ModalCompositionDeclaration {
    fn effective_band(&self, tree: &WidgetTree, band: Option<ModalPaintBand>) -> Option<ModalPaintBand> {
        band.filter(|band| *band != ModalPaintBand::WindowForeground || !self.overlays.is_empty() || super::anchored_popover::admitted(tree))
    }

    // Resolve only the declared owner; band() also supports descendant inheritance.
    pub(crate) fn direct_band(&self, tree: &WidgetTree, owner: TreeWidgetId) -> Option<ModalPaintBand> {
        if self.popover.as_ref().is_some_and(|mount| mount.owner() == owner) {
            return super::anchored_popover::admitted(tree).then_some(ModalPaintBand::AnchoredPopover);
        }

        self.members
            .iter()
            .find(|(mount, _)| mount.owner() == owner)
            .and_then(|(_, band)| self.effective_band(tree, *band))
    }

    // Validate exact direct-child and concrete-mount membership before publication.
    pub(crate) fn assert_current(&self, tree: &WidgetTree) {
        let host = tree.find_by_id(self.host.owner()).expect("INV-359-MODAL-HOST");
        assert_eq!(tree.concrete_mount(self.host.owner()).as_ref(), Some(&self.host), "INV-359-MODAL-HOST-LIFETIME");

        let children = tree.children(host);
        assert_eq!(children.len(), self.members.len(), "INV-359-MODAL-DIRECT-MEMBERSHIP");

        // Each declared member must occur once with its original mount lifetime.
        let mut unique = std::collections::HashSet::new();
        for (mount, _) in &self.members {
            let node = tree.find_by_id(mount.owner()).expect("INV-359-MODAL-LIVE-MEMBER");
            assert!(unique.insert(node) && children.contains(&node), "INV-359-MODAL-UNIQUE-MEMBER");
            assert_eq!(tree.concrete_mount(mount.owner()).as_ref(), Some(mount), "INV-359-MODAL-MOUNT-LIFETIME");
        }
    }

    // Walk upward until a declared member supplies this descendant's effective band.
    pub(crate) fn band(&self, tree: &WidgetTree, owner: TreeWidgetId) -> Option<ModalPaintBand> {
        let mut node = tree.find_by_id(owner)?;

        loop {
            let stored = tree.node(node)?;

            // Resolve the two declared roles before walking to the parent.
            // A parked popover body cannot inherit an ordinary member's base band.
            if self.popover.as_ref().is_some_and(|mount| mount.owner() == stored.id) {
                return super::anchored_popover::admitted(tree).then_some(ModalPaintBand::AnchoredPopover);
            }

            if let Some((_, band)) = self.members.iter().find(|(mount, _)| mount.owner() == stored.id) {
                return self.effective_band(tree, *band);
            }

            node = stored.parent?;
        }
    }
}

impl AppRoot {
    // Publish completed host membership only after lifecycle and mount checks.
    pub(super) fn publish_modal_composition(&self, tree: &mut WidgetTree) {
        let popover = super::anchored_popover::body_declaration(tree, self.root_node);

        if self.modals.is_empty() && popover.is_none() {
            tree.set_modal_composition(None, self.root_node);
            return;
        }

        // Retiring roots cannot be republished as live modal members.
        assert!(self.pending_widget_teardowns.is_empty(), "INV-359-MODAL-TEARDOWN");
        assert_eq!(self.modals.len(), self.overlay_root.len(), "INV-359-MODAL-STACK-PARITY");

        let mount = |node: NodeId| {
            let stored = tree.node(node).expect("INV-359-MODAL-LIVE-ROOT");
            assert_eq!(stored.parent, Some(self.root_node), "INV-359-MODAL-DIRECT-ROOT");
            tree.concrete_mount(stored.id).expect("INV-359-MODAL-ROOT-MOUNT")
        };

        // Base, chrome and menu members retain their unprefixed role.
        let mut members = Vec::new();
        if let Some(base) = self.base_screen_node {
            members.push((mount(base), None));
        }

        if let Some(host) = tree
            .node(self.root_node)
            .and_then(|node| node.widget.as_any().downcast_ref::<crate::widgets::screen_host::ScreenHost>())
        {
            members.extend(host.chrome_members(tree, self.root_node).map(|child| (mount(child), None)));
        }

        if let Some(menu) = self
            .menu_bar_node
            .filter(|node| tree.node(*node).is_some_and(|n| n.parent == Some(self.root_node)))
        {
            members.push((mount(menu), None));
        }

        // Modal ranks follow the existing paired stack order.
        let mut overlays = Vec::new();
        for (rank, (modal, overlay)) in self.modals.stack.iter().zip(self.overlay_root.iter()).enumerate() {
            let root = modal.mounted_node.expect("INV-359-MODAL-MOUNTED");
            assert_eq!(overlay.mounted_node, Some(root), "INV-359-MODAL-OVERLAY-MOUNT-PARITY");
            assert!(!overlays.contains(&overlay.id), "INV-359-MODAL-OVERLAY-IDENTITY");
            overlays.push(overlay.id);
            members.push((mount(root), Some(ModalPaintBand::Modal(rank))));
        }

        // Toast output keeps its independently owned window-foreground role.
        if let Some(toast) = self.toast_widget_node {
            let band = (!self.modals.is_empty() || super::anchored_popover::admitted(tree)).then_some(ModalPaintBand::WindowForeground);
            members.push((mount(toast), band));
        }

        if let Some(body) = &popover {
            // Exact parked membership is recorded even before admission. Only
            // completed geometry/focus can produce its effective prefix.
            members.push((body.clone(), None));
        }

        let declaration = ModalCompositionDeclaration {
            host: tree
                .concrete_mount(tree.node(self.root_node).expect("ScreenHost").id)
                .expect("ScreenHost mount"),
            members,
            overlays,
            popover,
        };

        declaration.assert_current(tree);
        tree.set_modal_composition(Some(declaration), self.root_node);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{layout::Constraints, math::Size},
        widgets::{label::Label, screen_host::ScreenHost},
    };

    struct Root {
        placeholder: Label,
        mounted:     Rc<Cell<Option<NodeId>>>,
        text:        &'static str,
    }

    impl Screen for Root {
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }

        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn crate::core::widget::Widget {
            self.mounted.set(Some(cx.mount_child(Box::new(Label::new(self.text)))));
            &mut self.placeholder
        }

        fn handle_input(&mut self, _: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
            false
        }
    }

    #[test]
    fn modal_composition_stack_metadata_preserves_local_arcs_and_refuses_stale_membership() {
        let mut tree = WidgetTree::new();
        let host = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(Theme::light()), host);
        let nodes = std::array::from_fn::<_, 3, _>(|_| Rc::new(Cell::new(None)));
        let screen = |index: usize, text: &'static str| {
            Box::new(Root {
                placeholder: Label::new(""),
                mounted: nodes[index].clone(),
                text,
            })
        };

        app.push_screen(screen(0, "Base"));
        app.open_modal(screen(1, "First"));
        app.open_modal(screen(2, "Second"));
        app.rebuild_active_view(&mut tree);

        let mut frames = RetainedSceneTestHarness::new();
        let mut text = crate::platform::font_manager_text_engine::FontManagerTextEngine::new_with_system_ui();
        let icons = crate::core::icons::builtin_registry();
        let constraints = Constraints::tight(Size::new(320.0, 180.0));

        frames.frame(&mut tree, host, constraints, &Theme::light(), &mut text, &icons);

        let owners = nodes.each_ref().map(|node| tree.widget_id_for_node(node.get().unwrap()).unwrap());
        let locals = owners.map(|id| frames.local_fragment(id).unwrap());

        app.modals.stack.swap(0, 1);
        {
            let mut entries: Vec<_> = app.overlay_root.iter_mut().collect();
            let (left, right) = entries.split_at_mut(1);
            std::mem::swap(&mut *left[0], &mut *right[0]);
        }

        app.publish_modal_composition(&mut tree);
        assert!(tree.node(host).unwrap().dirty_composition);

        for node in &nodes {
            assert!(!tree.node(node.get().unwrap()).unwrap().dirty_paint);
        }

        assert_eq!(tree.modal_band(owners[1]), Some(ModalPaintBand::Modal(1)));
        assert_eq!(tree.modal_band(owners[2]), Some(ModalPaintBand::Modal(0)));

        assert!(frames.frame(&mut tree, host, constraints, &Theme::light(), &mut text, &icons).scene_built);

        for (owner, before) in owners.into_iter().zip(locals) {
            assert!(Arc::ptr_eq(&before, &frames.local_fragment(owner).unwrap()));
        }

        // A stale slot is not allowed to silently become base output.
        tree.remove_node(nodes[1].get().unwrap());
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tree.assert_modal_composition_current())).is_err());
    }
}
