// RFC-HAL-134: Nested ScrollArea Isolation Tests
//
// INV-SCROLL-SYNC-5: Outer ScrollArea sync pass must NOT descend into nested ScrollAreas.
// Each ScrollArea owns its own List sync; nested ScrollAreas process independently.
//
// Test structure:
// - OuterScrollArea (scroll_y = 100)
//   - Container
//     - OuterList (should see scroll_y = 100)
//     - InnerScrollArea (scroll_y = 200)
//       - InnerList (should see scroll_y = 200, NOT 100)

use halcyon::core::app::post_layout_sync_scroll_to_lists;
use halcyon::core::math::Size;
use halcyon::core::widget_tree::WidgetTree;
use halcyon::widgets::label::Label;
use halcyon::widgets::list::List;
use halcyon::widgets::list_state::SelectionMode;
use halcyon::widgets::scroll_area::ScrollArea;

/// Helper to create a simple placeholder widget for tree structure
fn placeholder() -> Box<Label> {
    Box::new(Label::new(""))
}

// ============================================================================
// Test: Nested ScrollArea isolation
// ============================================================================

#[test]
fn test_nested_scroll_area_isolation() {
    let mut tree = WidgetTree::new();

    // Step 1: Create root container
    let root = tree.create_root(placeholder(), None, 0);

    // Step 2: Create outer List (will be content of outer ScrollArea)
    // We need a container to hold both outer list and inner scroll area
    let outer_content = tree.add_child(root, placeholder(), None, 0);

    // Step 3: Create outer List as child of outer_content
    let mut outer_list = List::new(SelectionMode::Single);
    outer_list.set_item_count_for_test(100);
    outer_list.set_item_height_for_test(24.0);
    outer_list.set_viewport_height(200.0);
    outer_list.set_visible_range(0..10); // Initial range
    let outer_list_id = tree.add_child(outer_content, Box::new(outer_list), None, 0);

    // Step 4: Create inner ScrollArea content (container for inner list)
    let inner_content = tree.add_child(root, placeholder(), None, 0);

    // Step 5: Create inner List
    let mut inner_list = List::new(SelectionMode::Single);
    inner_list.set_item_count_for_test(50);
    inner_list.set_item_height_for_test(24.0);
    inner_list.set_viewport_height(100.0);
    inner_list.set_visible_range(0..5); // Initial range
    let inner_list_id = tree.add_child(inner_content, Box::new(inner_list), None, 0);

    // Step 6: Create inner ScrollArea with inner_content as content
    let mut inner_scroll = ScrollArea::new(inner_content);
    inner_scroll.set_viewport_size(Size::new(300.0, 100.0));
    inner_scroll.set_content_size(Size::new(300.0, 50.0 * 24.0)); // 50 items * 24px
    inner_scroll.scroll_to_y(200.0); // Inner scroll offset
    let inner_scroll_id = tree.add_child(outer_content, Box::new(inner_scroll), None, 0);

    // Step 7: Create outer ScrollArea with outer_content as content
    let mut outer_scroll = ScrollArea::new(outer_content);
    outer_scroll.set_viewport_size(Size::new(300.0, 200.0));
    outer_scroll.set_content_size(Size::new(300.0, 100.0 * 24.0)); // 100 items * 24px
    outer_scroll.scroll_to_y(100.0); // Outer scroll offset
    let _outer_scroll_id = tree.add_child(root, Box::new(outer_scroll), None, 0);

    // Verify both ScrollAreas are registered
    assert_eq!(
        tree.scroll_anchor_nodes().len(),
        2,
        "Expected 2 ScrollAreas registered"
    );

    // Step 8: Run the sync pass
    post_layout_sync_scroll_to_lists(&mut tree);

    // Step 9: Verify outer List got outer scroll offset
    let outer_list_widget = tree
        .node(outer_list_id)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<List>()
        .unwrap();

    // Outer scroll_y = 100, item_height = 24
    // Expected first visible: floor(100 / 24) = 4
    let outer_range = outer_list_widget.visible_range();
    assert!(
        outer_range.start <= 4 && outer_range.contains(&4),
        "Outer list visible_range {:?} should reflect outer scroll_y=100 (item ~4)",
        outer_range
    );

    // Step 10: Verify inner List got inner scroll offset (NOT outer)
    let inner_list_widget = tree
        .node(inner_list_id)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<List>()
        .unwrap();

    // Inner scroll_y = 200, item_height = 24
    // Expected first visible: floor(200 / 24) = 8
    let inner_range = inner_list_widget.visible_range();
    assert!(
        inner_range.start <= 8 && inner_range.contains(&8),
        "Inner list visible_range {:?} should reflect inner scroll_y=200 (item ~8), not outer scroll_y=100",
        inner_range
    );

    // Verify inner list was NOT synced with outer scroll offset
    // If incorrectly synced with outer (100), first visible would be ~4
    // If correctly synced with inner (200), first visible would be ~8
    assert!(
        inner_range.start >= 6,
        "Inner list visible_range start {} is too low - may have been incorrectly synced with outer scroll_y",
        inner_range.start
    );
}

#[test]
fn test_directly_nested_scroll_area_not_traversed() {
    // Edge case: What if ScrollArea.content IS another ScrollArea directly?
    // The outer sync should not descend into it.

    let mut tree = WidgetTree::new();

    let root = tree.create_root(placeholder(), None, 0);

    // Create inner content and list
    let inner_content = tree.add_child(root, placeholder(), None, 0);

    let mut inner_list = List::new(SelectionMode::Single);
    inner_list.set_item_count_for_test(50);
    inner_list.set_item_height_for_test(24.0);
    inner_list.set_viewport_height(100.0);
    inner_list.set_visible_range(0..5);
    let inner_list_id = tree.add_child(inner_content, Box::new(inner_list), None, 0);

    // Create inner ScrollArea
    let mut inner_scroll = ScrollArea::new(inner_content);
    inner_scroll.set_viewport_size(Size::new(300.0, 100.0));
    inner_scroll.set_content_size(Size::new(300.0, 50.0 * 24.0));
    inner_scroll.scroll_to_y(200.0); // Inner scroll offset = 200
    let inner_scroll_id = tree.add_child(root, Box::new(inner_scroll), None, 0);

    // Create outer ScrollArea whose content IS the inner ScrollArea directly
    // This is a degenerate but valid case
    let mut outer_scroll = ScrollArea::new(inner_scroll_id);
    outer_scroll.set_viewport_size(Size::new(300.0, 200.0));
    outer_scroll.set_content_size(Size::new(300.0, 100.0));
    outer_scroll.scroll_to_y(50.0); // Outer scroll offset = 50
    let _outer_scroll_id = tree.add_child(root, Box::new(outer_scroll), None, 0);

    // Run sync
    post_layout_sync_scroll_to_lists(&mut tree);

    // Inner list should get inner scroll offset (200), not outer (50)
    let inner_list_widget = tree
        .node(inner_list_id)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<List>()
        .unwrap();

    let inner_range = inner_list_widget.visible_range();

    // scroll_y = 200, item_height = 24 → first visible = 8
    // If incorrectly synced with outer (50), first visible would be ~2
    assert!(
        inner_range.start >= 6,
        "Inner list visible_range {:?} should reflect inner scroll_y=200, not outer scroll_y=50",
        inner_range
    );
}

#[test]
fn test_sibling_scroll_areas_independent() {
    // Two sibling ScrollAreas should not affect each other

    let mut tree = WidgetTree::new();

    let root = tree.create_root(placeholder(), None, 0);

    // First ScrollArea with its List
    let content_a = tree.add_child(root, placeholder(), None, 0);
    let mut list_a = List::new(SelectionMode::Single);
    list_a.set_item_count_for_test(100);
    list_a.set_item_height_for_test(24.0);
    list_a.set_viewport_height(200.0);
    list_a.set_visible_range(0..10);
    let list_a_id = tree.add_child(content_a, Box::new(list_a), None, 0);

    let mut scroll_a = ScrollArea::new(content_a);
    scroll_a.set_viewport_size(Size::new(300.0, 200.0));
    scroll_a.set_content_size(Size::new(300.0, 100.0 * 24.0));
    scroll_a.scroll_to_y(240.0); // Scroll A = 240 → first visible = 10
    tree.add_child(root, Box::new(scroll_a), None, 0);

    // Second ScrollArea with its List
    let content_b = tree.add_child(root, placeholder(), None, 0);
    let mut list_b = List::new(SelectionMode::Single);
    list_b.set_item_count_for_test(100);
    list_b.set_item_height_for_test(24.0);
    list_b.set_viewport_height(200.0);
    list_b.set_visible_range(0..10);
    let list_b_id = tree.add_child(content_b, Box::new(list_b), None, 0);

    let mut scroll_b = ScrollArea::new(content_b);
    scroll_b.set_viewport_size(Size::new(300.0, 200.0));
    scroll_b.set_content_size(Size::new(300.0, 100.0 * 24.0));
    scroll_b.scroll_to_y(480.0); // Scroll B = 480 → first visible = 20
    tree.add_child(root, Box::new(scroll_b), None, 0);

    // Run sync
    post_layout_sync_scroll_to_lists(&mut tree);

    // List A should see scroll_y = 240
    let list_a_widget = tree
        .node(list_a_id)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<List>()
        .unwrap();
    let range_a = list_a_widget.visible_range();
    assert!(
        range_a.contains(&10),
        "List A visible_range {:?} should contain item 10 for scroll_y=240",
        range_a
    );

    // List B should see scroll_y = 480
    let list_b_widget = tree
        .node(list_b_id)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<List>()
        .unwrap();
    let range_b = list_b_widget.visible_range();
    assert!(
        range_b.contains(&20),
        "List B visible_range {:?} should contain item 20 for scroll_y=480",
        range_b
    );

    // Ensure they didn't get mixed up
    assert_ne!(
        range_a.start, range_b.start,
        "Sibling scroll areas should have different visible ranges"
    );
}
