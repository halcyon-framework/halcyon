// RFC-HAL-134 Phase 9: Selection & Focus Authority Tests
//
// Integration tests verifying that selection/focus state survives widget reuse
// through actual layout passes with on_rebind() invocations.
//
// Key invariants tested:
// - INV-SEL-EXTERN-1: ListItem has NO internal selection/focus state.
// - INV-SEL-EXTERN-2: Selection/focus authority lives in ListState.
// - INV-SEL-EXTERN-3: ListItem.visual_state() reflects ListState, never internal state.
// - INV-SEL-EXTERN-4: Selection survives scroll away and back (widget reuse).
// - INV-SEL-EXTERN-5: Selection survives slot reuse with different logical index.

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

fn with_list<F, R>(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    list_node: halcyon::core::widget_tree::NodeId,
    f: F,
) -> R
where
    F: FnOnce(&List) -> R,
{
    let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
    let result = if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
        f(list)
    } else {
        panic!("Expected List widget");
    };
    tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 400.0));
    result
}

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

// =============================================================================
// INV-SEL-EXTERN-4: Selection Survives Scroll Away and Back
// =============================================================================

/// Test that selection survives scrolling away and back through actual layout passes.
///
/// This is the primary integration test for Phase 9. It verifies that:
/// 1. Selection is stored in ListState (not ListItem)
/// 2. When widgets are reused via on_rebind(), selection state is NOT lost
/// 3. ListItem.visual_state() correctly reflects selection after rebind
#[test]
fn test_selection_survives_scroll_away_and_back() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(200.0); // ~5 items visible
    list.set_visible_range(0..5);

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create 7 ListItem widgets (visible + prefetch)
    let mut item_nodes = Vec::new();
    for _ in 0..7 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Initial layout
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Select item 3 (which is in the visible range 0..5)
    with_list_mut(tree, list_node, |list| {
        list.handle_item_click(3, halcyon::core::event::Modifiers::default());
    });

    // Verify item 3 is selected
    let is_selected_before = with_list(tree, list_node, |list| {
        assert!(list.is_selected(3), "Item 3 should be selected");
        assert!(list.is_focused(3), "Item 3 should be focused");
        list.is_selected(3)
    });
    assert!(is_selected_before);

    // Scroll FAR away - visible_range 50..55
    // This will cause all widgets to be reused for different logical indices
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(50..55);
    });
    run_layout(tree, list_node, &mut text_engine, &theme);

    // INV-SEL-EXTERN-4: Selection should STILL be on item 3 (stored in ListState)
    with_list(tree, list_node, |list| {
        assert!(
            list.is_selected(3),
            "INV-SEL-EXTERN-4: Selection should survive scroll away"
        );
        assert!(
            list.is_focused(3),
            "INV-SEL-EXTERN-4: Focus should survive scroll away"
        );
    });

    // Scroll BACK to original position
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(0..5);
    });
    run_layout(tree, list_node, &mut text_engine, &theme);

    // INV-SEL-EXTERN-4: Selection should STILL be on item 3
    with_list(tree, list_node, |list| {
        assert!(
            list.is_selected(3),
            "INV-SEL-EXTERN-4: Selection should survive scroll back"
        );
        assert!(
            list.is_focused(3),
            "INV-SEL-EXTERN-4: Focus should survive scroll back"
        );
    });

    // Verify the widget at slot 3 has correct visual_state
    // Slot 3 should have logical index 3 (since realized_range starts at 0)
    with_list_item(tree, item_nodes[3], |item| {
        assert_eq!(item.index(), 3, "Slot 3 should have logical index 3");
        // Note: visual_state() requires visual_state_provider to be wired
        // The List wires this during layout
        let state = item.visual_state();
        assert!(
            state.selected,
            "INV-SEL-EXTERN-3: ListItem.visual_state().selected should reflect ListState"
        );
    });
}

// =============================================================================
// INV-SEL-EXTERN-5: Selection Survives Slot Reuse
// =============================================================================

/// Test that selection survives when the SAME slot is reused for a DIFFERENT item,
/// then later reused AGAIN for the original selected item.
#[test]
fn test_selection_survives_slot_reuse_for_different_item() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(40.0); // Only 1 item visible
    list.set_visible_range(0..1);

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create 3 ListItem widgets (1 visible + 2 prefetch)
    let mut item_nodes = Vec::new();
    for _ in 0..3 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Initial layout - slot 0 has logical index 0
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Select item 0
    with_list_mut(tree, list_node, |list| {
        list.handle_item_click(0, halcyon::core::event::Modifiers::default());
    });

    // Verify selection
    with_list(tree, list_node, |list| {
        assert!(list.is_selected(0), "Item 0 should be selected");
    });

    // Scroll to position 50 - slot 0 now has logical index 48 (50 - PREFETCH)
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(50..51);
    });
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Slot 0 is now bound to item 48, NOT item 0
    let slot_0_index_after_scroll = with_list_item(tree, item_nodes[0], |item| item.index());
    assert_eq!(
        slot_0_index_after_scroll,
        50 - PREFETCH_ITEMS,
        "Slot 0 should now have logical index 48"
    );

    // But item 0 should STILL be selected (in ListState)
    with_list(tree, list_node, |list| {
        assert!(
            list.is_selected(0),
            "INV-SEL-EXTERN-5: Selection of item 0 should survive slot reuse"
        );
        // Item 48 should NOT be selected
        assert!(
            !list.is_selected(48),
            "Item 48 should NOT be selected (only item 0 is)"
        );
    });

    // Scroll back to position 0 - slot 0 is rebound to item 0
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(0..1);
    });
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Slot 0 should be back to logical index 0
    let slot_0_index_after_return = with_list_item(tree, item_nodes[0], |item| item.index());
    assert_eq!(
        slot_0_index_after_return, 0,
        "Slot 0 should be back to logical index 0"
    );

    // Selection should STILL be on item 0
    with_list(tree, list_node, |list| {
        assert!(
            list.is_selected(0),
            "INV-SEL-EXTERN-5: Selection should survive slot reuse and rebind"
        );
    });

    // Visual state should reflect selection
    with_list_item(tree, item_nodes[0], |item| {
        let state = item.visual_state();
        assert!(
            state.selected,
            "INV-SEL-EXTERN-3: visual_state().selected should be true for selected item"
        );
    });
}

// =============================================================================
// INV-SEL-EXTERN-2: Multi-Selection Survives Widget Reuse
// =============================================================================

/// Test that multiple selected items survive widget reuse.
#[test]
fn test_multi_selection_survives_widget_reuse() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(200.0);
    list.set_visible_range(0..5);

    let list_node = tree.create_root(Box::new(list), None, 0);

    let mut item_nodes = Vec::new();
    for _ in 0..7 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    run_layout(tree, list_node, &mut text_engine, &theme);

    // Multi-select items 1, 3, 5
    with_list_mut(tree, list_node, |list| {
        list.handle_item_click(1, halcyon::core::event::Modifiers::default());
        list.handle_item_click(
            3,
            halcyon::core::event::Modifiers {
                ctrl: true,
                ..Default::default()
            },
        );
        list.handle_item_click(
            5,
            halcyon::core::event::Modifiers {
                ctrl: true,
                ..Default::default()
            },
        );
    });

    // Verify all are selected
    with_list(tree, list_node, |list| {
        assert!(list.is_selected(1));
        assert!(list.is_selected(3));
        assert!(list.is_selected(5));
        assert!(!list.is_selected(0));
        assert!(!list.is_selected(2));
        assert!(!list.is_selected(4));
    });

    // Scroll away
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(50..55);
    });
    run_layout(tree, list_node, &mut text_engine, &theme);

    // All three should STILL be selected
    with_list(tree, list_node, |list| {
        assert!(
            list.is_selected(1),
            "INV-SEL-EXTERN-2: Multi-selection item 1 should survive"
        );
        assert!(
            list.is_selected(3),
            "INV-SEL-EXTERN-2: Multi-selection item 3 should survive"
        );
        assert!(
            list.is_selected(5),
            "INV-SEL-EXTERN-2: Multi-selection item 5 should survive"
        );
    });

    // Scroll back
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(0..5);
    });
    run_layout(tree, list_node, &mut text_engine, &theme);

    // All three STILL selected
    with_list(tree, list_node, |list| {
        let selection = list.selection();
        assert!(selection.contains(&1));
        assert!(selection.contains(&3));
        assert!(selection.contains(&5));
        assert_eq!(selection.len(), 3);
    });
}

// =============================================================================
// INV-SEL-EXTERN-1: ListItem Has No Internal Selection State
// =============================================================================

/// Test that ListItem struct has no selection/focus/hover fields.
///
/// This is a structural test - we verify by checking that after rebind,
/// the visual_state is derived purely from external state (ListState).
#[test]
fn test_listitem_no_internal_selection_state() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(40.0);
    list.set_visible_range(0..1);

    let list_node = tree.create_root(Box::new(list), None, 0);

    let item = ListItem::new(0);
    let item_node = tree.add_child(list_node, Box::new(item), None, 0);

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    run_layout(tree, list_node, &mut text_engine, &theme);

    // Select item 0
    with_list_mut(tree, list_node, |list| {
        list.handle_item_click(0, halcyon::core::event::Modifiers::default());
    });

    // Run layout to wire visual_state_provider
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Slot 0 has index 0 - visual_state should show selected
    with_list_item(tree, item_node, |item| {
        assert_eq!(item.index(), 0);
        let state = item.visual_state();
        assert!(state.selected, "Item 0 should show as selected");
    });

    // Now scroll so slot 0 gets rebound to index 50
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(50..51);
    });
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Slot 0 now has index 48 - visual_state should NOT show selected
    // (because item 0 is selected, not item 48)
    with_list_item(tree, item_node, |item| {
        let slot_index = item.index();
        assert_eq!(slot_index, 50 - PREFETCH_ITEMS);
        let state = item.visual_state();
        assert!(
            !state.selected,
            "INV-SEL-EXTERN-1: Slot now shows item {}, which is NOT selected. \
             If this fails, ListItem has internal selection state (violation).",
            slot_index
        );
    });

    // Item 0 is STILL selected in ListState
    with_list(tree, list_node, |list| {
        assert!(list.is_selected(0), "Item 0 is still selected");
        assert!(!list.is_selected(48), "Item 48 is NOT selected");
    });
}

// =============================================================================
// Edge Case: Focus Survives
// =============================================================================

/// Test that focus (not just selection) survives widget reuse.
#[test]
fn test_focus_survives_widget_reuse() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(200.0);
    list.set_visible_range(0..5);

    let list_node = tree.create_root(Box::new(list), None, 0);

    for _ in 0..7 {
        let item = ListItem::new(0);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    run_layout(tree, list_node, &mut text_engine, &theme);

    // Focus item 2
    with_list_mut(tree, list_node, |list| {
        list.handle_item_click(2, halcyon::core::event::Modifiers::default());
    });

    // Verify focus
    with_list(tree, list_node, |list| {
        assert_eq!(list.focused_index(), Some(2));
    });

    // Scroll away
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(50..55);
    });
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Focus should STILL be on item 2
    with_list(tree, list_node, |list| {
        assert_eq!(
            list.focused_index(),
            Some(2),
            "Focus should survive scroll away"
        );
    });

    // Scroll back
    with_list_mut(tree, list_node, |list| {
        list.set_visible_range(0..5);
    });
    run_layout(tree, list_node, &mut text_engine, &theme);

    // Focus STILL on item 2
    with_list(tree, list_node, |list| {
        assert_eq!(
            list.focused_index(),
            Some(2),
            "Focus should survive scroll back"
        );
    });
}
