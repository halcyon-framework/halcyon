// RFC-HAL-131A: Anchor-Based Scrolling Integration Tests
//
// Tests for anchor-based visual stability in virtualized lists:
// - set_anchor_row API sets anchor correctly
// - Anchor is resolved in post-layout phase (Stage 14)
// - Content mutations preserve visual stability
// - Tests fail if anchor resolution is skipped

use halcyon::core::app::post_layout_resolve_scroll_anchors;
use halcyon::core::layout::Constraints;
use halcyon::core::math::{Point, RectF, Size};
use halcyon::core::scroll_state::{AnchorId, AnchorResolver, ScrollAnchor};
use halcyon::core::widget::{LayoutContext, Widget};
use halcyon::core::widget_tree::NodeId;
use halcyon::widgets::list::List;
use halcyon::widgets::list_item::ListItem;
use halcyon::widgets::list_state::SelectionMode;
use halcyon::widgets::scroll_area::ScrollArea;

// ============================================================================
// set_anchor_row API Tests (standalone, no tree needed)
// ============================================================================

#[test]
fn test_set_anchor_row_sets_anchor() {
    let dummy_content = NodeId(9999);
    let mut scroll_area = ScrollArea::new(dummy_content);

    assert!(!scroll_area.has_anchor(), "Should start without anchor");

    scroll_area.set_anchor_row(50, 100.0);

    assert!(scroll_area.has_anchor(), "Should have anchor after set");
}

#[test]
fn test_clear_anchor_removes_anchor() {
    let dummy_content = NodeId(9999);
    let mut scroll_area = ScrollArea::new(dummy_content);

    scroll_area.set_anchor_row(50, 100.0);
    assert!(scroll_area.has_anchor());

    scroll_area.clear_anchor();
    assert!(!scroll_area.has_anchor(), "Anchor should be cleared");
}

#[test]
fn test_scroll_to_y_clears_anchor() {
    let dummy_content = NodeId(9999);
    let mut scroll_area = ScrollArea::new(dummy_content);

    scroll_area.set_anchor_row(50, 100.0);
    assert!(scroll_area.has_anchor());

    // Absolute scroll should clear anchor (switches to absolute mode)
    scroll_area.scroll_to_y(500.0);
    assert!(
        !scroll_area.has_anchor(),
        "Anchor should be cleared by absolute scroll"
    );
}

// ============================================================================
// List AnchorResolver Tests (unit tests for resolve logic)
// ============================================================================

#[test]
fn test_list_resolve_anchor_basic() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);

    // Anchor to row 10, offset within row = 0
    let anchor = ScrollAnchor::new(
        AnchorId::new(10),
        Point::new(0.0, 0.0),
        Point::new(0.0, 0.0),
    );

    let pos = list.resolve_anchor(&anchor);
    assert_eq!(
        pos,
        Some(Point::new(0.0, 400.0)),
        "Row 10 should be at y = 10 * 40 = 400"
    );
}

#[test]
fn test_list_resolve_anchor_with_target_offset() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);

    // Anchor to row 10, offset 20px into the row
    let anchor = ScrollAnchor::new(
        AnchorId::new(10),
        Point::new(0.0, 20.0),
        Point::new(0.0, 0.0),
    );

    let pos = list.resolve_anchor(&anchor);
    assert_eq!(
        pos,
        Some(Point::new(0.0, 420.0)),
        "Row 10 + 20px offset = 420"
    );
}

#[test]
fn test_list_resolve_anchor_invalid_row() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);

    // Anchor to row 200 (doesn't exist)
    let anchor = ScrollAnchor::new(
        AnchorId::new(200),
        Point::new(0.0, 0.0),
        Point::new(0.0, 0.0),
    );

    let pos = list.resolve_anchor(&anchor);
    assert_eq!(pos, None, "Invalid row should return None");
}

#[test]
fn test_list_find_nearest_anchor_clamps() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);

    // Anchor to row 200 (out of bounds)
    let anchor = ScrollAnchor::new(
        AnchorId::new(200),
        Point::new(0.0, 0.0),
        Point::new(0.0, 50.0),
    );

    let nearest = list.find_nearest_anchor(&anchor);
    assert!(nearest.is_some(), "Should find nearest valid anchor");

    let nearest = nearest.unwrap();
    assert_eq!(nearest.target_id.0, 99, "Should clamp to last row (99)");
    assert_eq!(
        nearest.viewport_offset,
        Point::new(0.0, 50.0),
        "viewport_offset should be preserved"
    );
}

// ============================================================================
// Integration Tests: ScrollArea + List with real tree
// ============================================================================

fn create_test_tree_with_list(
    item_count: usize,
    item_height: f32,
    viewport_height: f32,
) -> (
    &'static mut halcyon::core::widget_tree::WidgetTree,
    NodeId, // scroll_node
    NodeId, // list_node
) {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    // Create container that will hold ScrollArea
    let container = halcyon::widgets::label::Label::new("container");
    let container_node = tree.create_root(Box::new(container), None, 0);

    // Create List widget
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(item_count);
    list.set_item_height_for_test(item_height);
    list.set_viewport_height(viewport_height);

    let visible_count = (viewport_height / item_height).ceil() as usize + 1;
    list.set_visible_range(0..visible_count.min(item_count));

    // Add List as child of container
    let list_node = tree.add_child(container_node, Box::new(list), None, 0);

    // Create ListItems as children of List
    for _ in 0..visible_count.min(item_count) {
        let item = ListItem::new(0);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    // Create ScrollArea with list_node as content
    let scroll_area = ScrollArea::new(list_node)
        .with_viewport_size(300.0, viewport_height)
        .with_content_size(300.0, item_count as f32 * item_height);

    // Add ScrollArea as child of container
    let scroll_node = tree.add_child(container_node, Box::new(scroll_area), None, 1);

    (tree, scroll_node, list_node)
}

fn do_layout(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    scroll_node: NodeId,
    viewport_size: Size,
) {
    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    let (mut scroll_widget, scroll_children, _) = tree.take_widget(scroll_node).unwrap();
    let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
    let constraints = Constraints::tight(viewport_size);
    // RFC-HAL-134: Engine calls pre_layout() before layout()
    scroll_widget.pre_layout();
    scroll_widget.layout(&mut cx, constraints, &scroll_children);
    tree.restore_widget(
        scroll_node,
        scroll_widget,
        RectF::new(0.0, 0.0, viewport_size.width, viewport_size.height),
    );

    // RFC-HAL-131A Stage 14: Anchor resolution now happens in post-layout phase
    post_layout_resolve_scroll_anchors(tree);
}

#[test]
fn test_anchor_resolves_to_correct_offset() {
    // Setup: 100 items, 40px each, 200px viewport
    // Anchor row 10 at viewport_offset_y = 0 (top of viewport)
    // Expected: logical_offset.y = 10 * 40 - 0 = 400
    let (tree, scroll_node, _list_node) = create_test_tree_with_list(100, 40.0, 200.0);

    // Set anchor
    {
        let (mut scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_anchor_row(10, 0.0);
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }

    // Layout triggers anchor resolution
    do_layout(tree, scroll_node, Size::new(300.0, 200.0));

    // Verify offset
    let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
    if let Some(scroll) = scroll_widget.as_any().downcast_ref::<ScrollArea>() {
        let offset = scroll.logical_offset();
        assert_eq!(
            offset.y, 400.0,
            "Row 10 at viewport top should resolve to scroll offset 400"
        );
    }
    tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
}

#[test]
fn test_anchor_with_viewport_offset() {
    // Anchor row 10 at viewport_offset_y = 80 (80px from top)
    // Expected: logical_offset.y = 10 * 40 - 80 = 320
    let (tree, scroll_node, _list_node) = create_test_tree_with_list(100, 40.0, 200.0);

    {
        let (mut scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_anchor_row(10, 80.0);
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }

    do_layout(tree, scroll_node, Size::new(300.0, 200.0));

    let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
    if let Some(scroll) = scroll_widget.as_any().downcast_ref::<ScrollArea>() {
        let offset = scroll.logical_offset();
        assert_eq!(
            offset.y, 320.0,
            "Row 10 at 80px from top should resolve to scroll offset 320"
        );
    }
    tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
}

// ============================================================================
// Visual Stability on Content Mutation Tests
// ============================================================================

#[test]
fn test_anchor_preserves_visual_stability_on_insert_above() {
    // Test scenario:
    // 1. Anchor row 50 at viewport_offset_y = 0
    // 2. Layout => logical_offset.y = 2000 (50 * 40)
    // 3. "Insert 10 rows above" => update anchor to row 60 (same content now at new index)
    // 4. Layout => logical_offset.y = 2400 (60 * 40)
    // 5. Verify: offset changed by exactly 10 * 40 = 400

    let (tree, scroll_node, list_node) = create_test_tree_with_list(100, 40.0, 200.0);

    // Step 1-2: Anchor row 50, layout
    {
        let (mut scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_anchor_row(50, 0.0);
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }
    do_layout(tree, scroll_node, Size::new(300.0, 200.0));

    let offset_before = {
        let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        let offset = scroll_widget
            .as_any()
            .downcast_ref::<ScrollArea>()
            .map(|s| s.logical_offset().y)
            .unwrap_or(0.0);
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
        offset
    };
    assert_eq!(offset_before, 2000.0, "Initial: row 50 * 40 = 2000");

    // Step 3: "Insert 10 rows above" - simulated by:
    // - Increase item_count to 110
    // - Update anchor to row 60 (the content that was at 50 is now at 60)
    {
        // Update List item_count
        let (mut list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any_mut().downcast_mut::<List>() {
            list.set_item_count_for_test(110);
        }
        tree.restore_widget(list_node, list_widget, RectF::zero());

        // Update ScrollArea: new anchor + content size
        let (mut scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_anchor_row(60, 0.0);
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }

    // Step 4: Layout again
    do_layout(tree, scroll_node, Size::new(300.0, 200.0));

    // Step 5: Verify offset changed correctly
    let offset_after = {
        let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        let offset = scroll_widget
            .as_any()
            .downcast_ref::<ScrollArea>()
            .map(|s| s.logical_offset().y)
            .unwrap_or(0.0);
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
        offset
    };

    assert_eq!(offset_after, 2400.0, "After insert: row 60 * 40 = 2400");

    let delta = offset_after - offset_before;
    assert_eq!(
        delta, 400.0,
        "Offset delta should equal inserted_rows * item_height = 10 * 40 = 400"
    );
}

#[test]
fn test_anchor_preserves_visual_stability_on_remove_above() {
    // 1. Anchor row 50 at viewport_offset_y = 0
    // 2. Layout => logical_offset.y = 2000
    // 3. "Remove 5 rows above" => update anchor to row 45
    // 4. Layout => logical_offset.y = 1800
    // 5. Verify: offset changed by -5 * 40 = -200

    let (tree, scroll_node, list_node) = create_test_tree_with_list(100, 40.0, 200.0);

    // Anchor row 50
    {
        let (mut scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_anchor_row(50, 0.0);
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }
    do_layout(tree, scroll_node, Size::new(300.0, 200.0));

    let offset_before = {
        let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        let offset = scroll_widget
            .as_any()
            .downcast_ref::<ScrollArea>()
            .map(|s| s.logical_offset().y)
            .unwrap_or(0.0);
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
        offset
    };

    // "Remove 5 rows above" - content at 50 is now at 45
    {
        let (mut list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any_mut().downcast_mut::<List>() {
            list.set_item_count_for_test(95);
        }
        tree.restore_widget(list_node, list_widget, RectF::zero());

        let (mut scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_anchor_row(45, 0.0);
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }

    do_layout(tree, scroll_node, Size::new(300.0, 200.0));

    let offset_after = {
        let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        let offset = scroll_widget
            .as_any()
            .downcast_ref::<ScrollArea>()
            .map(|s| s.logical_offset().y)
            .unwrap_or(0.0);
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
        offset
    };

    let delta = offset_after - offset_before;
    assert_eq!(
        delta, -200.0,
        "Offset delta should equal -removed_rows * item_height = -5 * 40 = -200"
    );
}

// ============================================================================
// Anchor Survives Multiple Layouts
// ============================================================================

#[test]
fn test_anchor_persists_across_layouts() {
    let (tree, scroll_node, _list_node) = create_test_tree_with_list(100, 40.0, 200.0);

    // Set anchor
    {
        let (mut scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_anchor_row(25, 50.0);
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }

    // Layout multiple times - anchor should persist and resolve consistently
    for i in 0..3 {
        do_layout(tree, scroll_node, Size::new(300.0, 200.0));

        let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any().downcast_ref::<ScrollArea>() {
            // Row 25 at viewport 50 => offset = 25 * 40 - 50 = 950
            assert_eq!(
                scroll.logical_offset().y,
                950.0,
                "Layout {} should resolve to same offset",
                i
            );
            assert!(
                scroll.has_anchor(),
                "Anchor should persist after layout {}",
                i
            );
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }
}

// ============================================================================
// Absolute Scrolling Unaffected
// ============================================================================

#[test]
fn test_absolute_scroll_unaffected_by_anchor_machinery() {
    let (tree, scroll_node, _list_node) = create_test_tree_with_list(100, 40.0, 200.0);

    // Set absolute offset (no anchor)
    {
        let (mut scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.scroll_to_y(1500.0);
            assert!(!scroll.has_anchor(), "Should be in absolute mode");
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }

    do_layout(tree, scroll_node, Size::new(300.0, 200.0));

    let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
    if let Some(scroll) = scroll_widget.as_any().downcast_ref::<ScrollArea>() {
        assert_eq!(
            scroll.logical_offset().y,
            1500.0,
            "Absolute scroll should remain unchanged"
        );
        assert!(!scroll.has_anchor(), "Should still be in absolute mode");
    }
    tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
}

// ============================================================================
// Test: Anchor Resolution Is Actually Called
// ============================================================================

#[test]
fn test_anchor_resolution_required_for_correct_offset() {
    // This test verifies that anchor resolution is actually happening.
    // Without resolution: offset would remain 0 (initial)
    // With resolution: offset = 75 * 40 = 3000

    let (tree, scroll_node, _list_node) = create_test_tree_with_list(100, 40.0, 200.0);

    // Verify initial offset is 0
    {
        let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any().downcast_ref::<ScrollArea>() {
            assert_eq!(scroll.logical_offset().y, 0.0, "Initial offset should be 0");
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }

    // Set anchor
    {
        let (mut scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_anchor_row(75, 0.0);
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }

    // Layout triggers resolution
    do_layout(tree, scroll_node, Size::new(300.0, 200.0));

    // Verify offset changed (proves resolution happened)
    let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
    if let Some(scroll) = scroll_widget.as_any().downcast_ref::<ScrollArea>() {
        // Max scroll = (100 * 40) - 200 = 3800
        // Anchor offset = 75 * 40 - 0 = 3000 (within bounds)
        assert_eq!(
            scroll.logical_offset().y,
            3000.0,
            "Anchor resolution should set offset to 3000; if this fails, resolution was skipped"
        );
    }
    tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
}

// ============================================================================
// Edge Cases
// ============================================================================

#[test]
fn test_anchor_to_first_row() {
    let (tree, scroll_node, _list_node) = create_test_tree_with_list(100, 40.0, 200.0);

    {
        let (mut scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_anchor_row(0, 0.0);
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }

    do_layout(tree, scroll_node, Size::new(300.0, 200.0));

    let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
    if let Some(scroll) = scroll_widget.as_any().downcast_ref::<ScrollArea>() {
        assert_eq!(
            scroll.logical_offset().y,
            0.0,
            "Row 0 at top should resolve to offset 0"
        );
    }
    tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
}

#[test]
fn test_anchor_to_last_row() {
    let (tree, scroll_node, _list_node) = create_test_tree_with_list(100, 40.0, 200.0);

    {
        let (mut scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_anchor_row(99, 0.0);
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }

    do_layout(tree, scroll_node, Size::new(300.0, 200.0));

    let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
    if let Some(scroll) = scroll_widget.as_any().downcast_ref::<ScrollArea>() {
        // Row 99 at top => offset = 99 * 40 = 3960
        // Max scroll = 4000 - 200 = 3800
        // Should clamp to 3800
        assert_eq!(
            scroll.logical_offset().y,
            3800.0,
            "Last row anchor should clamp to max scroll"
        );
    }
    tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
}

#[test]
fn test_anchor_beyond_content() {
    // Anchor to row that doesn't exist
    let (tree, scroll_node, _list_node) = create_test_tree_with_list(100, 40.0, 200.0);

    {
        let (mut scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.set_anchor_row(200, 0.0);
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }

    do_layout(tree, scroll_node, Size::new(300.0, 200.0));

    // Should fall back to nearest or absolute mode
    let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
    if let Some(scroll) = scroll_widget.as_any().downcast_ref::<ScrollArea>() {
        // The key invariant: no panic, valid offset
        let offset = scroll.logical_offset().y;
        let max_scroll = 3800.0; // (100 * 40) - 200
        assert!(
            offset >= 0.0 && offset <= max_scroll,
            "Offset {} should be valid even for invalid anchor",
            offset
        );
    }
    tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
}
