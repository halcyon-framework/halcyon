use super::{NodeId, WidgetAccessError, WidgetTree};
use crate::core::{app::anchored_popover, composition::ChildEditError};

impl WidgetTree {
    pub(crate) fn qualify_composition_children(&self, parent: NodeId, children: &[NodeId]) -> Result<(), ChildEditError> {
        if children.iter().any(|&child| self.parent(child) != Some(parent)) {
            return Err(ChildEditError::NotAChild);
        }
        if self.control_subtree_orders.contains_key(&parent) || self.modal_composition.contains_key(&parent) {
            return Err(ChildEditError::ProtectedRole);
        }
        for &child in children {
            self.qualify_composition_branch(parent, child)?;
        }
        Ok(())
    }

    fn qualify_composition_branch(&self, parent: NodeId, child: NodeId) -> Result<(), ChildEditError> {
        // SPEC-HAL-408 INV-408-ORDER: a whole component keeps its internal roles.
        // Relationships owned outside the branch stay with their structural owner.
        if self.node(child).expect("direct child").composite_editor_child || anchored_popover::body_child(self, parent, child) {
            return Err(ChildEditError::ProtectedRole);
        }
        let mut ancestor = Some(parent);
        while let Some(owner) = ancestor {
            if self.control_subtree_affordances.get(&owner).is_some_and(|group| {
                group
                    .sources
                    .iter()
                    .any(|&(source, identity)| self.node(source).is_some_and(|node| node.id == identity) && self.is_descendant_or_same(source, child))
            }) {
                return Err(ChildEditError::ProtectedRole);
            }
            ancestor = self.parent(owner);
        }

        let mut branch = vec![child];
        while let Some(node) = branch.pop() {
            let current = self.node(node).ok_or(ChildEditError::NotAChild)?;
            if current.widget_layout_lease {
                return Err(WidgetAccessError::TemporarilyUnavailable.into());
            }
            if self
                .host_allocations
                .iter()
                .any(|(allocation, _, _)| allocation.owner() == current.id && self.concrete_mount(current.id).as_ref() == Some(allocation))
            {
                return Err(ChildEditError::ProtectedRole);
            }
            branch.extend(self.children(node));
        }
        Ok(())
    }

    pub(crate) fn composition_child_order(&self, parent: NodeId) -> Result<Vec<NodeId>, ChildEditError> {
        let order = self.children(parent);
        if order.iter().any(|&child| self.parent(child) != Some(parent)) {
            return Err(ChildEditError::NotAChild);
        }
        Ok(order)
    }

    pub(crate) fn check_composition_child_gap(index: usize, len: usize) -> Result<(), ChildEditError> {
        if index > len {
            return Err(ChildEditError::OutOfBounds { index, len });
        }
        Ok(())
    }

    fn composition_host(&self, mut node: NodeId) -> NodeId {
        if let Some(host) = self.allocated_host(node) {
            return host;
        }
        while let Some(parent) = self.parent(node) {
            node = parent;
        }
        node
    }

    pub(crate) fn move_composition_child(&mut self, source: NodeId, child: NodeId, destination: NodeId, index: usize) -> Result<bool, ChildEditError> {
        self.qualify_composition_children(source, &[child])?;
        self.qualify_composition_children(destination, &[])?;
        if self.is_descendant_or_same(destination, child) {
            return Err(ChildEditError::Cycle);
        }
        if self.composition_host(source) != self.composition_host(destination) {
            return Err(ChildEditError::DifferentHost);
        }

        let mut source_order = self.composition_child_order(source)?;
        let position = source_order.iter().position(|&node| node == child).ok_or(ChildEditError::NotAChild)?;
        source_order.remove(position);
        if source == destination {
            Self::check_composition_child_gap(index, source_order.len())?;
            source_order.insert(index, child);
            return self.permute_direct_children(source, &source_order).map_err(|()| ChildEditError::NotAChild);
        }

        let mut destination_order = self.composition_child_order(destination)?;
        Self::check_composition_child_gap(index, destination_order.len())?;
        destination_order.insert(index, child);

        // SPEC-HAL-408 INV-408-MOVE: both lists qualify before publication. Only the root's
        // parent and participating sibling links change, without a mount callback.
        self.relink_direct_children(source, &source_order);
        self.relink_direct_children(destination, &destination_order);
        self.nodes[child.0].as_mut().expect("validated child").parent = Some(destination);

        self.structure_generation = self.structure_generation.wrapping_add(1);
        self.mark_layout_dirty(source);
        self.mark_layout_dirty(destination);
        self.mark_subtree_dirty(child);
        self.invalidate_hit_test_grid_for(source);
        self.invalidate_hit_test_grid_for(destination);
        Ok(true)
    }

    pub(super) fn relink_direct_children(&mut self, parent: NodeId, order: &[NodeId]) {
        self.nodes[parent.0].as_mut().expect("validated parent").first_child = order.first().copied();
        for (index, child) in order.iter().enumerate() {
            self.nodes[child.0].as_mut().expect("validated child").next_sibling = order.get(index + 1).copied();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{
            app::{EngineTicker, layout_tree},
            composition::{clear_children, move_child, remove_child, set_child_flex},
            layout::{Alignment, Constraints, FlexParams},
            math::{RectF, Size},
            rect_authority::LayoutAuthorityGuard,
            theme::Theme,
            widget_tree::{HIT_TEST_ACCEL_THRESHOLD, WidgetKey},
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::{flex::Flex, label::Label},
    };
    use std::{collections::HashSet, time::Instant};

    #[test]
    fn composition_children_ages_only_the_affected_host_grid_and_records_both_paths() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::row().with_align_items(Alignment::Stretch)), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("Peer")), None, 0);
        let host = tree.add_child(root, Box::new(Flex::row()), None, 0);
        let other_host = tree.add_child(root, Box::new(Flex::column()), None, 0);
        for node in [host, other_host] {
            tree.set_flex(node, FlexParams::flexible(1.0));
        }

        let source = tree.add_child(host, Box::new(Flex::column()), None, 0);
        let destination = tree.add_child(host, Box::new(Flex::column()), None, 0);
        let child = tree.add_child(source, Box::new(Label::new("Moving")), Some(WidgetKey::U64(7)), 9);
        let neighbor = tree.add_child(source, Box::new(Label::new("Staying")), None, 0);
        for _ in tree.node_count()..HIT_TEST_ACCEL_THRESHOLD {
            tree.add_child(other_host, Box::new(Label::new("")), None, 0);
        }

        let size = Size::new(700.0, 240.0);
        let viewport = RectF::new(0.0, 0.0, size.width, size.height);
        let limits = Constraints::tight(size);
        let mut ticker = EngineTicker::new(Instant::now());
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let theme = Theme::default();
        let layout = |tree: &mut WidgetTree, ticker: &mut EngineTicker, text: &mut FontManagerTextEngine| {
            ticker.begin_frame();
            {
                let _layout = LayoutAuthorityGuard::enter();
                layout_tree(tree, root, limits, &theme, text, None);
            }
            tree.rebuild_hit_test_grid(viewport);
        };
        layout(&mut tree, &mut ticker, &mut text);
        for node in [host, other_host] {
            let bounds = tree.get_absolute_paint_rect(node).unwrap();
            tree.observe_host_allocation(node, Constraints::tight(Size::new(bounds.width, bounds.height)), 1.0);
        }
        tree.rebuild_hit_test_grid(viewport);

        let [host_id, other_host_id, source_id, destination_id, child_id] =
            [host, other_host, source, destination, child].map(|node| tree.widget_id_for_node(node).unwrap());
        let [root_handle, source_handle, destination_handle, host_handle, other_handle] =
            [root, source, destination, host, other_host].map(|node| tree.widget_handle::<Flex>(node).unwrap());
        let child_handle = tree.any_widget_handle(child).unwrap();
        let child_mount = tree.concrete_mount(child_id).unwrap();
        assert!(tree.host_hit_test_grids.contains_key(&host_id));
        assert!(tree.host_hit_test_grids.contains_key(&other_host_id));

        let generation = tree.structure_generation();
        let sequence = tree.geometry_sequence;
        assert_eq!(move_child(&mut tree, &source_handle, &child_handle, &source_handle, 0), Ok(false));
        assert_eq!(set_child_flex(&mut tree, &source_handle, &child_handle, FlexParams::default()), Ok(false));
        assert_eq!(clear_children(&mut tree, &destination_handle), Ok(0));
        assert_eq!(move_child(&mut tree, &source_handle, &child_handle, &other_handle, 0), Err(ChildEditError::DifferentHost));
        assert_eq!(remove_child(&mut tree, &root_handle, &host_handle), Err(ChildEditError::ProtectedRole));
        assert_eq!(clear_children(&mut tree, &root_handle), Err(ChildEditError::ProtectedRole));
        assert_eq!(tree.children(root), [peer, host, other_host]);
        assert_eq!(tree.children(source), [child, neighbor]);
        assert_eq!(tree.structure_generation(), generation);
        assert_eq!(tree.geometry_sequence, sequence);
        assert!(tree.host_hit_test_grids.contains_key(&host_id));
        assert!(tree.host_hit_test_grids.contains_key(&other_host_id));

        assert_eq!(move_child(&mut tree, &source_handle, &child_handle, &source_handle, 1), Ok(true));
        assert_eq!(tree.structure_generation(), generation + 1);
        assert_eq!(tree.children(source), [neighbor, child]);
        assert!(!tree.host_hit_test_grids.contains_key(&host_id));
        assert!(tree.host_hit_test_grids.contains_key(&other_host_id));

        layout(&mut tree, &mut ticker, &mut text);
        assert!(tree.host_hit_test_grids.contains_key(&host_id));
        let sequence = tree.geometry_sequence;
        assert_eq!(move_child(&mut tree, &source_handle, &child_handle, &destination_handle, 0), Ok(true));
        assert_eq!(tree.structure_generation(), generation + 2);
        for (node, id) in [(source, source_id), (destination, destination_id)] {
            assert!(tree.geometry_origins[&id] > sequence);
            assert!(tree.node(node).unwrap().dirty_layout);
            assert!(tree.node(node).unwrap().dirty_paint);
        }
        assert!(!tree.host_hit_test_grids.contains_key(&host_id));
        assert!(tree.host_hit_test_grids.contains_key(&other_host_id));
        assert_eq!(tree.children(source), [neighbor]);
        assert_eq!(tree.children(destination), [child]);
        assert_eq!(tree.parent(child), Some(destination));
        assert_eq!(tree.resolve_widget(&child_handle), Ok(child));
        assert!(tree.concrete_mount(child_id).as_ref() == Some(&child_mount));
        assert_eq!(tree.node(child).unwrap().key, Some(WidgetKey::U64(7)));
        assert_eq!(tree.node(child).unwrap().z_order, 9);
        assert!(tree.drain_pending_removals().is_empty());
        assert!(tree.drain_pending_node_removals().is_empty());
    }

    #[test]
    fn composition_children_clear_preflights_a_descendant_lease_before_retirement() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let first = tree.add_child(root, Box::new(Label::new("First")), None, 0);
        let branch = tree.add_child(root, Box::new(Flex::column()), None, 0);
        let leaf = tree.add_child(branch, Box::new(Label::new("Leased")), None, 0);
        let parent = tree.widget_handle::<Flex>(root).unwrap();
        let handles = [first, branch, leaf].map(|node| tree.any_widget_handle(node).unwrap());
        let retired: HashSet<_> = [first, branch, leaf].into_iter().map(|node| tree.widget_id_for_node(node).unwrap()).collect();
        let generation = tree.structure_generation();
        let sequence = tree.geometry_sequence;

        let (widget, _, rect) = tree.take_widget(leaf).unwrap();
        assert_eq!(clear_children(&mut tree, &parent), Err(WidgetAccessError::TemporarilyUnavailable.into()));
        assert_eq!(tree.children(root), [first, branch]);
        assert_eq!(tree.resolve_widget(&handles[0]), Ok(first));
        assert_eq!(tree.structure_generation(), generation);
        assert_eq!(tree.geometry_sequence, sequence);
        assert!(tree.drain_pending_removals().is_empty());
        {
            let _layout = LayoutAuthorityGuard::enter();
            tree.restore_widget(leaf, widget, rect);
        }

        assert_eq!(clear_children(&mut tree, &parent), Ok(2));
        assert_eq!(tree.resolve_widget(&parent), Ok(root));
        for handle in handles {
            assert_eq!(tree.resolve_widget(&handle), Err(WidgetAccessError::RetiredMount));
        }
        let removed = tree.drain_pending_removals();
        assert_eq!(removed.len(), retired.len());
        assert_eq!(removed.into_iter().collect::<HashSet<_>>(), retired);
    }
}
