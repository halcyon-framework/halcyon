// RFC-HAL-133: Linked and Synchronized Scrolling
//
// Engine-level coordinator for propagating scroll offsets between
// linked ScrollArea instances.
//
// Key invariants:
// - INV-LINK-ORDER-1: Link processing occurs before layout_tree()
// - INV-LINK-ORDER-2: Link processing is pure scroll-state mutation
// - INV-LINK-ORDER-3: Link processing must not call anchor resolution
// - INV-LINK-LOOP-1: No derived intent may cause re-entry in same frame
// - INV-LINK-LOOP-2: Symmetric linking via token system only
//
// Forbidden patterns:
// - No layout triggers
// - No realization triggers
// - No anchor resolution
// - No widget-to-widget direct calls

use crate::core::math::Point;
use crate::core::scroll_state::ScrollGroupId;
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::widgets::scroll_area::ScrollArea;
use std::collections::HashMap;

/// Scroll link coordinator for synchronized scrolling.
///
/// RFC-HAL-133: Engine-owned subsystem that propagates scroll offsets
/// between ScrollArea instances in the same group.
///
/// FORBID-LINK-SHARED-STATE: ScrollAreas never share ScrollState.
/// FORBID-LINK-WIDGET-COORDINATION: Widgets do not coordinate among themselves.
pub struct ScrollLinkCoordinator {
    /// Monotonically increasing frame token for loop prevention
    frame_token: u64,
}

impl Default for ScrollLinkCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollLinkCoordinator {
    pub const fn new() -> Self {
        Self { frame_token: 0 }
    }

    /// Advance frame token for new propagation cycle.
    ///
    /// RFC-HAL-133 INV-LINK-LOOP-1: Each frame gets a unique token.
    pub fn begin_frame(&mut self) {
        self.frame_token = self.frame_token.wrapping_add(1);
    }

    /// Get current frame token.
    pub fn frame_token(&self) -> u64 {
        self.frame_token
    }

    /// Propagate scroll offsets within linked groups.
    ///
    /// RFC-HAL-133: Called after input handling, before layout_tree().
    ///
    /// INV-LINK-ORDER-1: Occurs before layout.
    /// INV-LINK-ORDER-2: Pure scroll-state mutation only.
    /// INV-LINK-ORDER-3: No anchor resolution.
    /// INV-LINK-LOOP-1: Frame token prevents re-entry.
    ///
    /// Algorithm:
    /// 1. Collect all ScrollAreas with scroll groups
    /// 2. Group by ScrollGroupId
    /// 3. For each group, find the leader (most recently changed)
    /// 4. Propagate leader's offset to followers (clamped)
    pub fn propagate_scroll_groups(&mut self, tree: &mut WidgetTree) {
        // Phase 1: Collect all node IDs first
        let mut all_nodes = Vec::new();
        tree.for_each_node_in_stable_order(|node_id| {
            all_nodes.push(node_id);
        });

        // Phase 2: Collect all ScrollAreas with scroll groups
        // Build map of group_id -> [(node_id, offset, rect)]
        let mut groups: HashMap<ScrollGroupId, Vec<(NodeId, Point)>> = HashMap::new();
        let mut leader_nodes: HashMap<ScrollGroupId, NodeId> = HashMap::new();

        for node_id in all_nodes.iter().copied() {
            if let Some((widget, _children, rect)) = tree.take_widget(node_id) {
                if let Some(scroll_area) = widget.as_any().downcast_ref::<ScrollArea>() {
                    if let Some(group_id) = scroll_area.scroll_group() {
                        let offset = scroll_area.logical_offset();
                        groups.entry(group_id).or_default().push((node_id, offset));

                        // Check if this is the leader (has current frame token)
                        // The leader is the one that initiated scroll this frame
                        if scroll_area.link_frame_token() == self.frame_token {
                            leader_nodes.insert(group_id, node_id);
                        }
                    }
                }
                // Restore widget with original rect (no changes yet)
                tree.restore_widget(node_id, widget, rect);
            }
        }

        // Phase 3: For each group, propagate from leader to followers
        for (group_id, members) in groups.iter() {
            // Skip single-member groups
            if members.len() < 2 {
                continue;
            }

            // Find leader offset
            let leader_offset = if let Some(&leader_node) = leader_nodes.get(group_id) {
                // Use explicitly marked leader
                members
                    .iter()
                    .find(|(nid, _)| *nid == leader_node)
                    .map(|(_, offset)| *offset)
            } else {
                // No explicit leader - use first member as source
                // (This handles initial sync when no scroll has occurred yet)
                members.first().map(|(_, offset)| *offset)
            };

            let Some(leader_offset) = leader_offset else {
                continue;
            };

            // Propagate to all members
            for (node_id, _current_offset) in members {
                if let Some((mut widget, _children, rect)) = tree.take_widget(*node_id) {
                    if let Some(scroll_area) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
                        // receive_linked_offset uses frame token for loop prevention
                        scroll_area.receive_linked_offset(leader_offset, self.frame_token);
                    }
                    tree.restore_widget(*node_id, widget, rect);
                }
            }
        }
    }

    /// Mark a ScrollArea as the leader for linked scrolling this frame.
    ///
    /// RFC-HAL-133: Called when input causes scroll in a grouped ScrollArea.
    /// The marked ScrollArea becomes the source for offset propagation.
    pub fn mark_leader(&self, tree: &mut WidgetTree, node_id: NodeId) {
        if let Some((mut widget, _children, rect)) = tree.take_widget(node_id) {
            if let Some(scroll_area) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
                scroll_area.mark_as_link_leader(self.frame_token);
            }
            tree.restore_widget(node_id, widget, rect);
        }
    }
}

/// Helper: Check if a ScrollArea belongs to a group and get its info.
///
/// Returns (group_id, current_offset) if in a group, None otherwise.
pub fn get_scroll_group_info(scroll_area: &ScrollArea) -> Option<(ScrollGroupId, Point)> {
    scroll_area
        .scroll_group()
        .map(|group_id| (group_id, scroll_area.logical_offset()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scroll_group_id_equality() {
        let g1 = ScrollGroupId::new(1);
        let g2 = ScrollGroupId::new(1);
        let g3 = ScrollGroupId::new(2);

        assert_eq!(g1, g2);
        assert_ne!(g1, g3);
    }

    #[test]
    fn test_coordinator_frame_token_advances() {
        let mut coord = ScrollLinkCoordinator::new();
        assert_eq!(coord.frame_token(), 0);

        coord.begin_frame();
        assert_eq!(coord.frame_token(), 1);

        coord.begin_frame();
        assert_eq!(coord.frame_token(), 2);
    }
}
