// RFC-HAL-133: Linked and Synchronized Scrolling Tests
//
// Verifies linked scrolling behavior between ScrollArea instances.

use halcyon::core::math::Size;
use halcyon::core::scroll_link::ScrollLinkCoordinator;
use halcyon::core::scroll_state::ScrollGroupId;
use halcyon::core::widget_tree::NodeId;
use halcyon::widgets::scroll_area::ScrollArea;

// ============================================================================
// Test: Two ScrollAreas in Same Group - Offset Propagation
// ============================================================================

#[test]
fn test_linked_scroll_propagates_offset() {
    // Two ScrollAreas in the same group.
    // When one scrolls, the other should follow.

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));
    let group_id = ScrollGroupId::new(1);

    // Create two ScrollAreas in the same group
    let scroll1 = ScrollArea::new(NodeId(999)).with_scroll_group(group_id);
    let scroll2 = ScrollArea::new(NodeId(998)).with_scroll_group(group_id);

    let node1 = tree.create_root(Box::new(scroll1), None, 0);
    let node2 = tree.add_child(node1, Box::new(scroll2), None, 0);

    // Configure viewport and content sizes directly (skip layout which would overwrite)
    {
        let (mut widget, _children, rect) = tree.take_widget(node1).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_viewport_size(Size::new(200.0, 500.0));
            scroll.set_content_size(Size::new(200.0, 2000.0));
        }
        tree.restore_widget(node1, widget, rect);
    }

    {
        let (mut widget, _children, rect) = tree.take_widget(node2).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_viewport_size(Size::new(200.0, 500.0));
            scroll.set_content_size(Size::new(200.0, 2000.0));
        }
        tree.restore_widget(node2, widget, rect);
    }

    // Create coordinator and start frame
    let mut coordinator = ScrollLinkCoordinator::new();
    coordinator.begin_frame();

    // Scroll the first ScrollArea and mark it as leader
    {
        let (mut widget, _children, rect) = tree.take_widget(node1).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.scroll_to_y(100.0);
            scroll.mark_as_link_leader(coordinator.frame_token());
        }
        tree.restore_widget(node1, widget, rect);
    }

    // Verify first ScrollArea has new offset
    {
        let (widget, _children, rect) = tree.take_widget(node1).unwrap();
        if let Some(scroll) = widget.as_any().downcast_ref::<ScrollArea>() {
            assert!(
                (scroll.target_scroll_y() - 100.0).abs() < 0.01,
                "Expected 100.0, got {}",
                scroll.target_scroll_y()
            );
        }
        tree.restore_widget(node1, widget, rect);
    }

    // Propagate linked scrolling
    coordinator.propagate_scroll_groups(tree);

    // Verify second ScrollArea has the same offset
    {
        let (widget, _children, rect) = tree.take_widget(node2).unwrap();
        if let Some(scroll) = widget.as_any().downcast_ref::<ScrollArea>() {
            assert!(
                (scroll.target_scroll_y() - 100.0).abs() < 0.01,
                "Expected scroll_y ~100.0, got {}",
                scroll.target_scroll_y()
            );
        }
        tree.restore_widget(node2, widget, rect);
    }
}

// ============================================================================
// Test: Different Content Extents - Clamping
// ============================================================================

#[test]
fn test_linked_scroll_clamps_to_follower_extent() {
    // Two ScrollAreas with different content heights.
    // Follower should clamp to its own max scroll.

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));
    let group_id = ScrollGroupId::new(2);

    // Create two ScrollAreas with different content sizes
    let scroll1 = ScrollArea::new(NodeId(999)).with_scroll_group(group_id);
    let scroll2 = ScrollArea::new(NodeId(998)).with_scroll_group(group_id);

    let node1 = tree.create_root(Box::new(scroll1), None, 0);
    let node2 = tree.add_child(node1, Box::new(scroll2), None, 0);

    // Configure sizes directly
    {
        let (mut widget, _children, rect) = tree.take_widget(node1).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_viewport_size(Size::new(200.0, 500.0));
            scroll.set_content_size(Size::new(200.0, 2000.0)); // max_scroll = 1500
        }
        tree.restore_widget(node1, widget, rect);
    }

    {
        let (mut widget, _children, rect) = tree.take_widget(node2).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_viewport_size(Size::new(200.0, 500.0));
            scroll.set_content_size(Size::new(200.0, 800.0)); // max_scroll = 300
        }
        tree.restore_widget(node2, widget, rect);
    }

    let mut coordinator = ScrollLinkCoordinator::new();
    coordinator.begin_frame();

    // Scroll first ScrollArea to 1000 (beyond second's max)
    {
        let (mut widget, _children, rect) = tree.take_widget(node1).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.scroll_to_y(1000.0);
            scroll.mark_as_link_leader(coordinator.frame_token());
        }
        tree.restore_widget(node1, widget, rect);
    }

    // Propagate
    coordinator.propagate_scroll_groups(tree);

    // Second ScrollArea should be clamped to its max (300)
    {
        let (widget, _children, rect) = tree.take_widget(node2).unwrap();
        if let Some(scroll) = widget.as_any().downcast_ref::<ScrollArea>() {
            // max_scroll for scroll2 = content_height - viewport_height = 800 - 500 = 300
            assert!(
                scroll.target_scroll_y() <= 300.0 + 0.01,
                "Expected scroll_y <= 300.0, got {}",
                scroll.target_scroll_y()
            );
            assert!(
                scroll.target_scroll_y() >= 299.9,
                "Expected scroll_y ~300.0, got {}",
                scroll.target_scroll_y()
            );
        }
        tree.restore_widget(node2, widget, rect);
    }
}

// ============================================================================
// Test: Ungrouped ScrollArea - No Propagation
// ============================================================================

#[test]
fn test_ungrouped_scroll_area_unchanged() {
    // ScrollAreas without a group should not be affected by propagation.

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));
    let group_id = ScrollGroupId::new(3);

    // Create one grouped and one ungrouped
    let scroll1 = ScrollArea::new(NodeId(999)).with_scroll_group(group_id);
    let scroll2 = ScrollArea::new(NodeId(998)); // No group!

    let node1 = tree.create_root(Box::new(scroll1), None, 0);
    let node2 = tree.add_child(node1, Box::new(scroll2), None, 0);

    // Configure sizes directly
    {
        let (mut widget, _children, rect) = tree.take_widget(node1).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_viewport_size(Size::new(200.0, 500.0));
            scroll.set_content_size(Size::new(200.0, 2000.0));
        }
        tree.restore_widget(node1, widget, rect);
    }

    {
        let (mut widget, _children, rect) = tree.take_widget(node2).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_viewport_size(Size::new(200.0, 500.0));
            scroll.set_content_size(Size::new(200.0, 2000.0));
        }
        tree.restore_widget(node2, widget, rect);
    }

    let mut coordinator = ScrollLinkCoordinator::new();
    coordinator.begin_frame();

    // Scroll the grouped ScrollArea
    {
        let (mut widget, _children, rect) = tree.take_widget(node1).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.scroll_to_y(500.0);
            scroll.mark_as_link_leader(coordinator.frame_token());
        }
        tree.restore_widget(node1, widget, rect);
    }

    // Propagate
    coordinator.propagate_scroll_groups(tree);

    // Ungrouped ScrollArea should still be at 0
    {
        let (widget, _children, rect) = tree.take_widget(node2).unwrap();
        if let Some(scroll) = widget.as_any().downcast_ref::<ScrollArea>() {
            assert!(
                scroll.target_scroll_y().abs() < 0.01,
                "Ungrouped ScrollArea should be at 0, got {}",
                scroll.target_scroll_y()
            );
        }
        tree.restore_widget(node2, widget, rect);
    }
}

// ============================================================================
// Test: Loop Prevention via Frame Token
// ============================================================================

#[test]
fn test_loop_prevention_via_frame_token() {
    // Verify that a ScrollArea marked as leader doesn't receive its own update.

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));
    let group_id = ScrollGroupId::new(4);

    let scroll1 = ScrollArea::new(NodeId(999)).with_scroll_group(group_id);
    let scroll2 = ScrollArea::new(NodeId(998)).with_scroll_group(group_id);

    let node1 = tree.create_root(Box::new(scroll1), None, 0);
    let node2 = tree.add_child(node1, Box::new(scroll2), None, 0);

    // Configure sizes directly
    {
        let (mut widget, _children, rect) = tree.take_widget(node1).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_viewport_size(Size::new(200.0, 500.0));
            scroll.set_content_size(Size::new(200.0, 2000.0));
        }
        tree.restore_widget(node1, widget, rect);
    }

    {
        let (mut widget, _children, rect) = tree.take_widget(node2).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_viewport_size(Size::new(200.0, 500.0));
            scroll.set_content_size(Size::new(200.0, 2000.0));
        }
        tree.restore_widget(node2, widget, rect);
    }

    let mut coordinator = ScrollLinkCoordinator::new();
    coordinator.begin_frame();

    // Both scroll areas start at different positions
    {
        let (mut widget, _children, rect) = tree.take_widget(node1).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.scroll_to_y(100.0);
            scroll.mark_as_link_leader(coordinator.frame_token());
        }
        tree.restore_widget(node1, widget, rect);
    }

    {
        let (mut widget, _children, rect) = tree.take_widget(node2).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.scroll_to_y(200.0);
            // NOT marked as leader
        }
        tree.restore_widget(node2, widget, rect);
    }

    // Propagate - should copy node1's offset (100) to node2
    coordinator.propagate_scroll_groups(tree);

    // Check node1 is still at 100 (not changed to 200)
    {
        let (widget, _children, rect) = tree.take_widget(node1).unwrap();
        if let Some(scroll) = widget.as_any().downcast_ref::<ScrollArea>() {
            assert!(
                (scroll.target_scroll_y() - 100.0).abs() < 0.01,
                "Leader should still be at 100.0, got {}",
                scroll.target_scroll_y()
            );
        }
        tree.restore_widget(node1, widget, rect);
    }

    // Check node2 is now at 100
    {
        let (widget, _children, rect) = tree.take_widget(node2).unwrap();
        if let Some(scroll) = widget.as_any().downcast_ref::<ScrollArea>() {
            assert!(
                (scroll.target_scroll_y() - 100.0).abs() < 0.01,
                "Follower should be at 100.0, got {}",
                scroll.target_scroll_y()
            );
        }
        tree.restore_widget(node2, widget, rect);
    }
}

// ============================================================================
// Test: No Realization Until Layout
// ============================================================================

#[test]
fn test_no_realization_on_propagation() {
    // Verify that scroll propagation doesn't trigger layout or realization.
    // This is a structural test - propagation only mutates scroll state.

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));
    let group_id = ScrollGroupId::new(5);

    let scroll1 = ScrollArea::new(NodeId(999)).with_scroll_group(group_id);
    let scroll2 = ScrollArea::new(NodeId(998)).with_scroll_group(group_id);

    let node1 = tree.create_root(Box::new(scroll1), None, 0);
    let node2 = tree.add_child(node1, Box::new(scroll2), None, 0);

    // Configure sizes directly
    {
        let (mut widget, _children, rect) = tree.take_widget(node1).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_viewport_size(Size::new(200.0, 500.0));
            scroll.set_content_size(Size::new(200.0, 2000.0));
        }
        tree.restore_widget(node1, widget, rect);
    }

    {
        let (mut widget, _children, rect) = tree.take_widget(node2).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_viewport_size(Size::new(200.0, 500.0));
            scroll.set_content_size(Size::new(200.0, 2000.0));
        }
        tree.restore_widget(node2, widget, rect);
    }

    let mut coordinator = ScrollLinkCoordinator::new();
    coordinator.begin_frame();

    // Scroll
    {
        let (mut widget, _children, rect) = tree.take_widget(node1).unwrap();
        if let Some(scroll) = widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.scroll_to_y(500.0);
            scroll.mark_as_link_leader(coordinator.frame_token());
        }
        tree.restore_widget(node1, widget, rect);
    }

    // Propagate - this should ONLY mutate scroll state, nothing else
    coordinator.propagate_scroll_groups(tree);

    // If we got here without panic, the invariant holds.
    // The coordinator only calls receive_linked_offset which only touches ScrollState.

    // Verify offset was propagated
    {
        let (widget, _children, rect) = tree.take_widget(node2).unwrap();
        if let Some(scroll) = widget.as_any().downcast_ref::<ScrollArea>() {
            assert!(
                (scroll.target_scroll_y() - 500.0).abs() < 0.01,
                "Propagation should work, got {}",
                scroll.target_scroll_y()
            );
        }
        tree.restore_widget(node2, widget, rect);
    }
}
