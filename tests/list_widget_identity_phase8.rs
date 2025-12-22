// RFC-HAL-134 Phase 8: Widget Identity & State Stability Tests
//
// REAL INTEGRATION TESTS using actual List and ListItem widgets.
// No simulated helpers or fake structs.
//
// Tests verify:
// - INV-ID-1: Logical Identity Authority (identity is logical index)
// - INV-ID-2: State Preservation Rule (preserved IFF same logical index)
// - INV-ID-3: Mandatory Rebind on Index Change (on_rebind required)
// - INV-ID-4: No Slot-Based Identity (identity != slot/pool position)
// - INV-ID-5: Deterministic Rebinding (same sequence = same behavior)

use halcyon::core::layout::Constraints;
use halcyon::core::math::{RectF, Size};
use halcyon::core::widget::LayoutContext;
use halcyon::widgets::list::List;
use halcyon::widgets::list_item::ListItem;
use halcyon::widgets::list_state::SelectionMode;

/// RFC-HAL-134 Phase 6: Prefetch expansion constant (must match list.rs)
const PREFETCH_ITEMS: usize = 2;

// =============================================================================
// Test Infrastructure
// =============================================================================

/// Helper to run a layout pass on a List and its children.
fn run_layout(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    list_node: halcyon::core::widget_tree::NodeId,
    text_engine: &mut halcyon::platform::font_manager_text_engine::FontManagerTextEngine,
    theme: &halcyon::core::theme::Theme,
) {
    let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
    let mut cx = LayoutContext::new(tree, text_engine, theme);
    let constraints = Constraints::tight(Size::new(200.0, 400.0));
    list_widget.pre_layout();
    list_widget.layout(&mut cx, constraints, &list_children);
    tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 400.0));
}

/// Helper to get a ListItem from the tree, run a closure, and restore it.
fn with_list_item<F, R>(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    item_node: halcyon::core::widget_tree::NodeId,
    f: F,
) -> R
where
    F: FnOnce(&ListItem) -> R,
{
    let (item_widget, _, _) = tree.take_widget(item_node).unwrap();
    let result = if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
        f(item)
    } else {
        panic!("Expected ListItem widget");
    };
    tree.restore_widget(item_node, item_widget, RectF::zero());
    result
}

/// Helper to get a mutable ListItem from the tree, run a closure, and restore it.
fn with_list_item_mut<F, R>(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    item_node: halcyon::core::widget_tree::NodeId,
    f: F,
) -> R
where
    F: FnOnce(&mut ListItem) -> R,
{
    let (mut item_widget, _, _) = tree.take_widget(item_node).unwrap();
    let result = if let Some(item) = item_widget.as_any_mut().downcast_mut::<ListItem>() {
        f(item)
    } else {
        panic!("Expected ListItem widget");
    };
    tree.restore_widget(item_node, item_widget, RectF::zero());
    result
}

/// Helper to get a mutable List from the tree, run a closure, and restore it.
fn with_list_mut<F, R>(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    list_node: halcyon::core::widget_tree::NodeId,
    f: F,
) -> R
where
    F: FnOnce(&mut List) -> R,
{
    let (mut list_widget, _, _) = tree.take_widget(list_node).unwrap();
    let result = if let Some(list) = list_widget.as_any_mut().downcast_mut::<List>() {
        f(list)
    } else {
        panic!("Expected List widget");
    };
    tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 400.0));
    result
}

// =============================================================================
// INV-ID-2: State Preservation Rule - CORE TESTS
// Case A: Same slot, same logical index → state preserved (no rebind called)
// Case B: Same slot, different logical index → state reset (rebind called)
// =============================================================================

/// Test Case A: Same slot, same logical index → on_rebind() NOT called.
///
/// This is the primary test for INV-ID-2: state preserved IFF same logical index.
/// We verify by checking that last_logical_index remains stable across layouts.
///
/// Scenario:
/// 1. Create List with 100 items, visible_range 10..20
/// 2. Run first layout pass - widgets get indices 8..18 (with prefetch)
/// 3. Capture last_logical_index after first layout
/// 4. Run second layout pass with SAME visible_range
/// 5. Assert last_logical_index unchanged (on_rebind not called again)
#[test]
fn test_case_a_same_slot_same_logical_no_rebind() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(100);
    list.set_item_height(40.0);
    list.set_viewport_height(400.0);
    list.set_visible_range(10..20);

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create 10 ListItem widgets (pool)
    let mut item_nodes = Vec::new();
    for _ in 0..10 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // First layout pass
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Slot 5 has logical index = 8 + 5 = 13 (prefetch_start = 10 - 2 = 8)
    let realized_start = 10_usize.saturating_sub(PREFETCH_ITEMS);
    let test_slot = 5;
    let expected_logical_index = realized_start + test_slot;

    // Capture state after first layout
    let first_last_logical_index = with_list_item(tree, item_nodes[test_slot], |item| {
        assert_eq!(item.index(), expected_logical_index);
        item.last_logical_index()
    });
    assert_eq!(first_last_logical_index, Some(expected_logical_index));

    // Second layout pass - SAME visible_range
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Assert last_logical_index unchanged (on_rebind not called)
    with_list_item(tree, item_nodes[test_slot], |item| {
        assert_eq!(
            item.index(),
            expected_logical_index,
            "INV-ID-2: Logical index should be unchanged"
        );
        assert_eq!(
            item.last_logical_index(),
            first_last_logical_index,
            "INV-ID-2: last_logical_index should be unchanged (no rebind)"
        );
    });
}

/// Test Case B: Same slot, different logical index → on_rebind() called.
///
/// This is the primary test for INV-ID-3: on_rebind() clears transient state.
///
/// Scenario:
/// 1. Create List with 100 items, visible_range 10..20
/// 2. Run first layout pass - widgets get indices 8..18 (with prefetch)
/// 3. Change visible_range to 20..30 (different logical indices)
/// 4. Run second layout pass
/// 5. Assert last_logical_index changed (on_rebind was called)
#[test]
fn test_case_b_same_slot_different_logical_rebind_called() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(100);
    list.set_item_height(40.0);
    list.set_viewport_height(400.0);
    list.set_visible_range(10..20);

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create 10 ListItem widgets (pool)
    let mut item_nodes = Vec::new();
    for _ in 0..10 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // First layout pass
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Slot 5 initially has logical index 13 (8 + 5)
    let test_slot = 5;
    let old_realized_start = 10_usize.saturating_sub(PREFETCH_ITEMS);
    let old_logical_index = old_realized_start + test_slot;

    // Capture state after first layout
    let first_last_logical_index = with_list_item(tree, item_nodes[test_slot], |item| {
        assert_eq!(item.index(), old_logical_index);
        item.last_logical_index()
    });
    assert_eq!(first_last_logical_index, Some(old_logical_index));

    // Change visible_range - slot 5 will now have a DIFFERENT logical index
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(20..30);
    });

    // Second layout pass - DIFFERENT visible_range
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Slot 5 now has logical index = 18 + 5 = 23 (new prefetch_start = 20 - 2 = 18)
    let new_realized_start = 20_usize.saturating_sub(PREFETCH_ITEMS);
    let new_expected_index = new_realized_start + test_slot;

    // Assert on_rebind was called (last_logical_index changed)
    with_list_item(tree, item_nodes[test_slot], |item| {
        assert_eq!(
            item.index(),
            new_expected_index,
            "INV-ID-3: Logical index should change to {}",
            new_expected_index
        );
        assert_eq!(
            item.last_logical_index(),
            Some(new_expected_index),
            "INV-ID-3: last_logical_index should be updated by on_rebind()"
        );
        assert_ne!(
            item.last_logical_index(),
            first_last_logical_index,
            "INV-ID-3: last_logical_index should have changed"
        );
    });
}

// =============================================================================
// INV-ID-1: Logical Identity Authority
// =============================================================================

/// Test that identity is the logical index, not slot position.
#[test]
fn test_identity_is_logical_index() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(100);
    list.set_item_height(40.0);
    list.set_viewport_height(400.0);
    list.set_visible_range(10..20);

    let list_node = tree.create_root(Box::new(list), None, 0);

    let mut item_nodes = Vec::new();
    for _ in 0..10 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    run_layout(tree, list_node, &mut text_engine, &theme);

    // realized_range = 8..18 (visible 10..20 with prefetch 2)
    let realized_start = 10_usize.saturating_sub(PREFETCH_ITEMS);

    // Verify each widget has correct logical index
    for (slot, &item_node) in item_nodes.iter().enumerate() {
        let expected_logical_index = realized_start + slot;
        with_list_item(tree, item_node, |item| {
            assert_eq!(
                item.index(),
                expected_logical_index,
                "INV-ID-1: Widget at slot {} should have logical index {}",
                slot,
                expected_logical_index
            );
            assert_eq!(
                item.last_logical_index(),
                Some(expected_logical_index),
                "INV-ID-1: last_logical_index should match current logical index"
            );
        });
    }
}

// =============================================================================
// INV-ID-3: Mandatory Rebind on Index Change
// =============================================================================

/// Test that on_rebind() is called on first layout (None → Some).
#[test]
fn test_rebind_called_on_first_layout() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(10);
    list.set_item_height(40.0);
    list.set_viewport_height(400.0);
    list.set_visible_range(0..10);

    let list_node = tree.create_root(Box::new(list), None, 0);

    let item = ListItem::new(0);
    let item_node = tree.add_child(list_node, Box::new(item), None, 0);

    // Before layout, last_logical_index is None
    let initial_last = with_list_item(tree, item_node, |item| item.last_logical_index());
    assert_eq!(
        initial_last, None,
        "INV-ID-3: last_logical_index should be None before first layout"
    );

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    run_layout(tree, list_node, &mut text_engine, &theme);

    // After layout, on_rebind() should have been called
    with_list_item(tree, item_node, |item| {
        assert_eq!(
            item.last_logical_index(),
            Some(0),
            "INV-ID-3: on_rebind() should have been called (None → Some(0))"
        );
    });
}

/// Test that on_rebind() is called when logical index changes.
#[test]
fn test_rebind_called_on_index_change() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(100);
    list.set_item_height(40.0);
    list.set_viewport_height(40.0); // Just 1 item visible
    list.set_visible_range(0..1);

    let list_node = tree.create_root(Box::new(list), None, 0);

    let item = ListItem::new(0);
    let item_node = tree.add_child(list_node, Box::new(item), None, 0);

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // First layout
    run_layout(tree, list_node, &mut text_engine, &theme);

    let first_last = with_list_item(tree, item_node, |item| item.last_logical_index());
    assert_eq!(first_last, Some(0), "First layout: logical index 0");

    // Change visible_range to different logical index
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(50..51);
    });

    // Second layout
    run_layout(tree, list_node, &mut text_engine, &theme);

    // on_rebind() should have been called with new index
    let realized_start = 50_usize.saturating_sub(PREFETCH_ITEMS);
    with_list_item(tree, item_node, |item| {
        assert_eq!(
            item.last_logical_index(),
            Some(realized_start),
            "INV-ID-3: on_rebind() should have been called with new logical index"
        );
    });
}

/// Test that on_rebind() is NOT called when logical index unchanged.
#[test]
fn test_rebind_not_called_when_index_unchanged() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(10);
    list.set_item_height(40.0);
    list.set_viewport_height(400.0);
    list.set_visible_range(0..10);

    let list_node = tree.create_root(Box::new(list), None, 0);

    let item = ListItem::new(0);
    let item_node = tree.add_child(list_node, Box::new(item), None, 0);

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // First layout
    run_layout(tree, list_node, &mut text_engine, &theme);

    let first_last = with_list_item(tree, item_node, |item| item.last_logical_index());
    assert_eq!(first_last, Some(0));

    // Second layout - same visible_range
    run_layout(tree, list_node, &mut text_engine, &theme);

    // last_logical_index should be unchanged
    with_list_item(tree, item_node, |item| {
        assert_eq!(
            item.last_logical_index(),
            Some(0),
            "INV-ID-3: on_rebind() should NOT have been called again"
        );
    });
}

// =============================================================================
// INV-ID-4: No Slot-Based Identity
// =============================================================================

/// Test that identity is independent of slot/pool position.
#[test]
fn test_identity_independent_of_slot_position() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(100);
    list.set_item_height(40.0);
    list.set_viewport_height(200.0);
    list.set_visible_range(0..5);

    let list_node = tree.create_root(Box::new(list), None, 0);

    let mut item_nodes = Vec::new();
    for _ in 0..5 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // First layout: items 0..5
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Capture last_logical_index for each slot
    let first_layout_indices: Vec<_> = item_nodes
        .iter()
        .map(|&node| with_list_item(tree, node, |item| item.last_logical_index()))
        .collect();

    // Move visible_range so slots get different logical indices
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(10..15);
    });

    // Second layout
    run_layout(tree, list_node, &mut text_engine, &theme);

    // All widgets should have new logical indices (rebind called)
    let realized_start = 10_usize.saturating_sub(PREFETCH_ITEMS);
    for (slot, &item_node) in item_nodes.iter().enumerate() {
        with_list_item(tree, item_node, |item| {
            let expected_index = realized_start + slot;
            assert_eq!(
                item.index(),
                expected_index,
                "INV-ID-4: Slot {} should now have logical index {}",
                slot,
                expected_index
            );
            assert_eq!(
                item.last_logical_index(),
                Some(expected_index),
                "INV-ID-4: last_logical_index should match new logical index"
            );
            assert_ne!(
                item.last_logical_index(),
                first_layout_indices[slot],
                "INV-ID-4: last_logical_index should have changed"
            );
        });
    }
}

// =============================================================================
// INV-ID-5: Deterministic Rebinding
// =============================================================================

/// Test that identical scroll sequences produce identical state.
#[test]
fn test_deterministic_rebinding() {
    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Helper to create a list, run a sequence of layouts, and capture final state
    fn run_sequence(
        text_engine: &mut halcyon::platform::font_manager_text_engine::FontManagerTextEngine,
        theme: &halcyon::core::theme::Theme,
        visible_ranges: &[std::ops::Range<usize>],
    ) -> Vec<(usize, Option<usize>)> {
        let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

        let mut list = List::new(SelectionMode::Single);
        list.set_item_count(100);
        list.set_item_height(40.0);
        list.set_viewport_height(200.0);
        list.set_visible_range(visible_ranges[0].clone());

        let list_node = tree.create_root(Box::new(list), None, 0);

        let mut item_nodes = Vec::new();
        for _ in 0..5 {
            let item = ListItem::new(0);
            let item_node = tree.add_child(list_node, Box::new(item), None, 0);
            item_nodes.push(item_node);
        }

        // Run through all visible_ranges
        for range in visible_ranges {
            with_list_mut(tree, list_node, |list| {
                list.set_visible_range(range.clone());
            });
            run_layout(tree, list_node, text_engine, theme);
        }

        // Capture final state
        let mut final_state = Vec::new();
        for &item_node in &item_nodes {
            with_list_item(tree, item_node, |item| {
                final_state.push((item.index(), item.last_logical_index()));
            });
        }
        final_state
    }

    // Sequence of visible_range changes
    let sequence = vec![0..5, 10..15, 20..25, 10..15];

    // Run twice with identical sequence
    let state1 = run_sequence(&mut text_engine, &theme, &sequence);
    let state2 = run_sequence(&mut text_engine, &theme, &sequence);

    // States should be identical
    assert_eq!(
        state1, state2,
        "INV-ID-5: Identical sequences must produce identical final state"
    );
}

// =============================================================================
// Scroll Away and Back Scenarios
// =============================================================================

/// Test that scrolling away and back correctly rebinds widgets.
#[test]
fn test_scroll_away_and_back_rebinds() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(100);
    list.set_item_height(40.0);
    list.set_viewport_height(200.0);
    list.set_visible_range(0..5);

    let list_node = tree.create_root(Box::new(list), None, 0);

    let mut item_nodes = Vec::new();
    for _ in 0..5 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // First layout: items 0..5
    run_layout(tree, list_node, &mut text_engine, &theme);

    let initial_last = with_list_item(tree, item_nodes[0], |item| item.last_logical_index());
    assert_eq!(initial_last, Some(0));

    // Scroll far away
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(50..55);
    });
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Widget should have new logical index
    let far_away_last = with_list_item(tree, item_nodes[0], |item| {
        assert_eq!(item.index(), 50 - PREFETCH_ITEMS);
        item.last_logical_index()
    });
    assert_eq!(far_away_last, Some(50 - PREFETCH_ITEMS));

    // Scroll back to original position
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(0..5);
    });
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Widget should rebind back to index 0
    with_list_item(tree, item_nodes[0], |item| {
        assert_eq!(
            item.index(),
            0,
            "After scrolling back, slot 0 should have logical index 0"
        );
        assert_eq!(
            item.last_logical_index(),
            Some(0),
            "last_logical_index should be updated back to 0"
        );
    });
}

/// Test partial scroll where widgets keep same logical indices.
#[test]
fn test_partial_scroll_same_indices_no_rebind() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(100);
    list.set_item_height(40.0);
    list.set_viewport_height(200.0);
    list.set_visible_range(0..5);

    let list_node = tree.create_root(Box::new(list), None, 0);

    let mut item_nodes = Vec::new();
    for _ in 0..7 {
        // Create 7 widgets for prefetch
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // First layout: realized range 0..7 (visible 0..5 + prefetch 2)
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Capture last_logical_index after first layout
    let first_layout_indices: Vec<_> = item_nodes
        .iter()
        .map(|&node| with_list_item(tree, node, |item| item.last_logical_index()))
        .collect();

    // Partial scroll: visible_range 2..7
    // realized_range 0..9, but we only have 7 widgets, so realized 0..7
    // All slots keep same logical indices
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(2..7);
    });
    run_layout(tree, list_node, &mut text_engine, &theme);

    // All widgets should have same last_logical_index (no rebind)
    for (slot, &item_node) in item_nodes.iter().enumerate() {
        with_list_item(tree, item_node, |item| {
            assert_eq!(
                item.last_logical_index(),
                first_layout_indices[slot],
                "Slot {} should NOT have been rebound (same logical index)",
                slot
            );
        });
    }
}

// =============================================================================
// Edge Cases
// =============================================================================

/// Test rebind to index 0 (edge case for any off-by-one bugs).
#[test]
fn test_rebind_to_index_zero() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(100);
    list.set_item_height(40.0);
    list.set_viewport_height(40.0); // 1 item visible
    list.set_visible_range(50..51); // Start at logical 50

    let list_node = tree.create_root(Box::new(list), None, 0);

    let item = ListItem::new(0);
    let item_node = tree.add_child(list_node, Box::new(item), None, 0);

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // First layout: logical index 48 (50 - 2 prefetch)
    run_layout(tree, list_node, &mut text_engine, &theme);

    let first_last = with_list_item(tree, item_node, |item| item.last_logical_index());
    assert_eq!(first_last, Some(50 - PREFETCH_ITEMS));

    // Move to visible_range 0..1 → realized starting at 0
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(0..1);
    });
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Should rebind to index 0
    with_list_item(tree, item_node, |item| {
        assert_eq!(item.index(), 0, "Should rebind to index 0");
        assert_eq!(
            item.last_logical_index(),
            Some(0),
            "last_logical_index should be 0"
        );
    });
}

/// Test repeated layouts with identical state (stability).
#[test]
fn test_repeated_layouts_stable() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(10);
    list.set_item_height(40.0);
    list.set_viewport_height(400.0);
    list.set_visible_range(0..10);

    let list_node = tree.create_root(Box::new(list), None, 0);

    let item = ListItem::new(0);
    let item_node = tree.add_child(list_node, Box::new(item), None, 0);

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Run 100 layout passes with identical input
    for _ in 0..100 {
        run_layout(tree, list_node, &mut text_engine, &theme);
    }

    // Widget should have stable state
    with_list_item(tree, item_node, |item| {
        assert_eq!(item.index(), 0, "Index should be stable at 0");
        assert_eq!(
            item.last_logical_index(),
            Some(0),
            "last_logical_index should be stable at Some(0)"
        );
    });
}

// =============================================================================
// Unit Tests for on_rebind() Transient State Clearing
// =============================================================================

/// Unit test: on_rebind() clears previous_height.
#[test]
fn test_on_rebind_clears_previous_height() {
    let mut item = ListItem::new(0);

    // Set transient state
    item.test_set_previous_height(123.456);
    assert_eq!(item.test_previous_height(), 123.456);

    // Call set_index and on_rebind
    item.set_index(5);
    item.on_rebind(5);

    // Transient state should be cleared
    assert_eq!(
        item.test_previous_height(),
        0.0,
        "on_rebind() must reset previous_height to 0.0"
    );
}

/// Unit test: on_rebind() clears bounds.
#[test]
fn test_on_rebind_clears_bounds() {
    let mut item = ListItem::new(0);

    // Set transient state
    item.test_set_bounds(Size::new(100.0, 50.0));
    assert_eq!(item.test_bounds(), Size::new(100.0, 50.0));

    // Call set_index and on_rebind
    item.set_index(5);
    item.on_rebind(5);

    // Transient state should be cleared
    assert_eq!(
        item.test_bounds(),
        Size::zero(),
        "on_rebind() must reset bounds to Size::zero()"
    );
}

/// Unit test: on_rebind() updates last_logical_index.
#[test]
fn test_on_rebind_updates_last_logical_index() {
    let mut item = ListItem::new(0);

    // Initially None
    assert_eq!(item.last_logical_index(), None);

    // First bind
    item.set_index(3);
    item.on_rebind(3);
    assert_eq!(item.last_logical_index(), Some(3));

    // Second bind to different index
    item.set_index(7);
    item.on_rebind(7);
    assert_eq!(item.last_logical_index(), Some(7));
}

/// Unit test: on_rebind() clears ALL transient fields.
#[test]
fn test_on_rebind_clears_all_transient_fields() {
    let mut item = ListItem::new(0);

    // Set ALL transient fields to non-default values
    item.test_set_previous_height(999.0);
    item.test_set_bounds(Size::new(100.0, 200.0));

    // Verify they're set
    assert_eq!(item.test_previous_height(), 999.0);
    assert_eq!(item.test_bounds(), Size::new(100.0, 200.0));

    // Call on_rebind
    item.set_index(42);
    item.on_rebind(42);

    // ALL transient fields should be cleared
    assert_eq!(
        item.test_previous_height(),
        0.0,
        "previous_height must be cleared"
    );
    assert_eq!(item.test_bounds(), Size::zero(), "bounds must be cleared");
    assert_eq!(
        item.last_logical_index(),
        Some(42),
        "last_logical_index must be updated"
    );
}
