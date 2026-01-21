// RFC-HAL-114 Stage 4: List Virtualization Tests
//
// Tests for virtualized list where logical item_count != instantiated widgets.
// - visible_range controls which logical indices have widgets
// - Selection/focus operate on logical indices
// - Widget pool is reused with dynamic index assignment
//
// RFC-HAL-134 Phase 6: Prefetch Policy
// realized_range = visible_range expanded by ±PREFETCH_ITEMS (currently 2)
// Example: visible_range=10..20 → realized_range=8..22
// This means widget at slot 0 has logical index = visible.start - PREFETCH_ITEMS

/// RFC-HAL-134 Phase 6: Prefetch expansion constant (must match list.rs)
const PREFETCH_ITEMS: usize = 2;

use halcyon::core::layout::Constraints;
use halcyon::core::math::Size;
use halcyon::core::widget::{LayoutContext, Widget};
use halcyon::widgets::list::List;
use halcyon::widgets::list_item::ListItem;
use halcyon::widgets::list_state::SelectionMode;

// ============================================================================
// Test Helpers
// ============================================================================

fn make_event_context() -> halcyon::core::widget::EventContext<'static> {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));
    let root = tree.create_root(
        Box::new(halcyon::widgets::label::Label::new("dummy")),
        None,
        0,
    );
    let tree_id = tree.node(root).unwrap().id;
    halcyon::core::widget::EventContext::new(
        tree_id,
        std::ptr::null_mut(),
        0,
        std::ptr::null_mut(),
        None,  // INV-TEXT-GEOM-PHASE: No text engine in test
        None,  // RFC-HAL-021 Stage 2.5: Animation capability optional
        false, // has_pointer_capture
    )
}

// ============================================================================
// visible_range Tests
// ============================================================================

#[test]
fn test_visible_range_defaults_to_all_items() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);

    assert_eq!(list.visible_range(), 0..100);
    assert_eq!(list.visible_count(), 100);
}

#[test]
fn test_visible_range_can_be_set() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(1000);
    list.set_visible_range(10..20);

    assert_eq!(list.visible_range(), 10..20);
    assert_eq!(list.visible_count(), 10);
}

#[test]
fn test_visible_range_clamped_to_item_count() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(50);
    list.set_visible_range(40..100); // End exceeds item_count

    assert_eq!(list.visible_range(), 40..50);
    assert_eq!(list.visible_count(), 10);
}

#[test]
fn test_visible_range_clamped_start_and_end() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(20);
    list.set_visible_range(100..200); // Both exceed item_count

    assert_eq!(list.visible_range(), 20..20);
    assert_eq!(list.visible_count(), 0);
}

#[test]
fn test_set_item_count_resets_visible_range() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_visible_range(10..20);

    // Setting item_count again resets visible_range to 0..new_count
    list.set_item_count_for_test(50);
    assert_eq!(list.visible_range(), 0..50);
}

// ============================================================================
// Selection on Logical Indices (Outside Visible Range)
// ============================================================================

#[test]
fn test_select_outside_visible_range_no_panic() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(1000);
    list.set_visible_range(10..20);

    // Select item 500 - outside visible range
    list.handle_item_click(500, Default::default());

    // Should succeed without panic
    assert!(list.is_selected(500));
    assert_eq!(list.focused_index(), Some(500));
}

#[test]
fn test_focus_outside_visible_range() {
    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(1000);
    list.set_visible_range(0..10);

    // Focus can point to any logical index
    list.handle_item_click(999, Default::default());

    assert_eq!(list.focused_index(), Some(999));
    assert!(list.is_selected(999));
}

#[test]
fn test_selection_persists_when_visible_range_moves() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(1000);
    list.set_visible_range(0..10);

    // Select item 5 (visible)
    list.handle_item_click(5, Default::default());
    assert!(list.is_selected(5));

    // Move visible range away
    list.set_visible_range(100..110);

    // Selection persists (it's on logical index, not widget)
    assert!(list.is_selected(5));
}

// ============================================================================
// Real Tree Virtualization Tests
// ============================================================================

#[test]
fn test_virtualized_layout_only_lays_out_visible_count_widgets() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    // Create List with 1000 logical items
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(1000);
    list.set_visible_range(10..20); // Only 10 items visible

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create only 10 ListItem widgets (the widget pool)
    // These will be assigned logical indices 10..20 during layout
    let mut item_nodes = Vec::new();
    for _ in 0..10 {
        let item = ListItem::new(0); // Initial index doesn't matter; will be set during layout
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    // Perform layout
    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        // RFC-HAL-134: Engine calls pre_layout() before layout()
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Verify: Only 10 widgets exist, and they have logical indices from realized_range
    // RFC-HAL-134 Phase 6: realized_range = visible_range expanded by ±PREFETCH_ITEMS
    // visible_range = 10..20, so realized_range = 8..22
    // But only 10 slots, so we get 8..18 (first 10 items of realized_range)
    let realized_start = 10_usize.saturating_sub(PREFETCH_ITEMS); // = 8
    for (widget_idx, &item_node) in item_nodes.iter().enumerate() {
        let (item_widget, _, _) = tree.take_widget(item_node).unwrap();
        if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
            let expected_logical_index = realized_start + widget_idx;
            assert_eq!(
                item.index(),
                expected_logical_index,
                "Widget {} should have logical index {}",
                widget_idx,
                expected_logical_index
            );
        }
        tree.restore_widget(item_node, item_widget, halcyon::core::math::RectF::zero());
    }
}

#[test]
fn test_virtualized_visual_state_correct_for_visible_items() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(1000);
    list.set_visible_range(10..20);
    list.handle_item_click(15, Default::default()); // Select logical index 15
    list.on_focus(&mut make_event_context()); // Give list focus

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create 10 ListItem widgets
    let mut item_nodes = Vec::new();
    for _ in 0..10 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    // Perform layout
    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        // RFC-HAL-134: Engine calls pre_layout() before layout()
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // RFC-HAL-134 Phase 6: realized_range = 8..22, but only 10 slots → 8..18
    // Selection is at logical index 15, which is widget_idx = 15 - 8 = 7
    let realized_start = 10_usize.saturating_sub(PREFETCH_ITEMS); // = 8
    let selected_widget_idx = 15 - realized_start; // = 7

    // Verify visual state: item at widget_idx=7 should be selected (logical index 15)
    let (item_widget, _, _) = tree.take_widget(item_nodes[selected_widget_idx]).unwrap();
    if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
        assert_eq!(item.index(), 15);
        let vs = item.visual_state();
        assert!(vs.selected, "Logical index 15 should be selected");
        assert!(vs.focused, "Logical index 15 should be focused");
    }
    tree.restore_widget(
        item_nodes[selected_widget_idx],
        item_widget,
        halcyon::core::math::RectF::zero(),
    );

    // Verify: other items should NOT be selected
    // widget_idx=0 now has logical index = realized_start = 8
    let (item_widget, _, _) = tree.take_widget(item_nodes[0]).unwrap();
    if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
        assert_eq!(item.index(), realized_start); // = 8
        let vs = item.visual_state();
        assert!(
            !vs.selected,
            "Logical index {} should NOT be selected",
            realized_start
        );
        assert!(
            !vs.focused,
            "Logical index {} should NOT be focused",
            realized_start
        );
    }
    tree.restore_widget(
        item_nodes[0],
        item_widget,
        halcyon::core::math::RectF::zero(),
    );
}

#[test]
fn test_visible_range_move_updates_visual_state() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(1000);
    list.set_visible_range(0..10);
    list.handle_item_click(500, Default::default()); // Select logical index 500 (outside visible range)
    list.on_focus(&mut make_event_context());

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create 10 ListItem widgets
    let mut item_nodes = Vec::new();
    for _ in 0..10 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // First layout: visible range 0..10, selection at 500 (not visible)
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        // RFC-HAL-134: Engine calls pre_layout() before layout()
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // All visible items should NOT be selected (selection is at 500)
    for &item_node in &item_nodes {
        let (item_widget, _, _) = tree.take_widget(item_node).unwrap();
        if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
            let vs = item.visual_state();
            assert!(
                !vs.selected,
                "Logical index {} should NOT be selected",
                item.index()
            );
        }
        tree.restore_widget(item_node, item_widget, halcyon::core::math::RectF::zero());
    }

    // Move visible range to include 500
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any_mut().downcast_mut::<List>() {
            list.set_visible_range(495..505);
        }

        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        // RFC-HAL-134: Engine calls pre_layout() before layout()
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // RFC-HAL-134 Phase 6: visible_range = 495..505 → realized_range = 493..507
    // Selection at 500 means widget_idx = 500 - 493 = 7
    let realized_start = 495_usize.saturating_sub(PREFETCH_ITEMS); // = 493
    let selected_widget_idx = 500 - realized_start; // = 7

    let (item_widget, _, _) = tree.take_widget(item_nodes[selected_widget_idx]).unwrap();
    if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
        assert_eq!(item.index(), 500);
        let vs = item.visual_state();
        assert!(
            vs.selected,
            "Logical index 500 should be selected after range move"
        );
        assert!(
            vs.focused,
            "Logical index 500 should be focused after range move"
        );
    }
    tree.restore_widget(
        item_nodes[selected_widget_idx],
        item_widget,
        halcyon::core::math::RectF::zero(),
    );
}

#[test]
fn test_fewer_widgets_than_visible_range() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(1000);
    list.set_visible_range(0..100); // Want 100 visible

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Only create 5 widgets (less than visible_range.len())
    let mut item_nodes = Vec::new();
    for _ in 0..5 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        // RFC-HAL-134: Engine calls pre_layout() before layout()
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Only 5 widgets laid out, indices 0..5
    for (widget_idx, &item_node) in item_nodes.iter().enumerate() {
        let (item_widget, _, _) = tree.take_widget(item_node).unwrap();
        if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
            assert_eq!(item.index(), widget_idx);
        }
        tree.restore_widget(item_node, item_widget, halcyon::core::math::RectF::zero());
    }
}

#[test]
fn test_listitem_set_index() {
    let mut item = ListItem::new(0);
    assert_eq!(item.index(), 0);

    item.set_index(42);
    assert_eq!(item.index(), 42);

    item.set_index(999);
    assert_eq!(item.index(), 999);
}

#[test]
fn test_large_logical_list_small_widget_pool() {
    // Stress test: 10000 logical items, 20 widget pool
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(10000);
    list.set_visible_range(5000..5020);

    // Select items at various logical indices
    list.handle_item_click(5005, Default::default());
    list.handle_item_click(
        5010,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );
    list.handle_item_click(
        5015,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );
    list.on_focus(&mut make_event_context());

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create 20 widgets
    let mut item_nodes = Vec::new();
    for _ in 0..20 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        // RFC-HAL-134: Engine calls pre_layout() before layout()
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // RFC-HAL-134 Phase 6: visible_range = 5000..5020 → realized_range = 4998..5022
    // But only 20 slots, so realized = 4998..5018
    let realized_start = 5000_usize.saturating_sub(PREFETCH_ITEMS); // = 4998

    // Verify indices assigned correctly
    for (widget_idx, &item_node) in item_nodes.iter().enumerate() {
        let (item_widget, _, _) = tree.take_widget(item_node).unwrap();
        if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
            let expected = realized_start + widget_idx;
            assert_eq!(item.index(), expected);

            let vs = item.visual_state();
            let should_be_selected = expected == 5005 || expected == 5010 || expected == 5015;
            assert_eq!(
                vs.selected, should_be_selected,
                "Logical index {} selection mismatch",
                expected
            );
        }
        tree.restore_widget(item_node, item_widget, halcyon::core::math::RectF::zero());
    }
}

// ============================================================================
// Prefetch Window Tests
// ============================================================================

/// Test that prefetch extends realization beyond visible_range.
///
/// PREFETCH_ITEMS = 2 (constant in list.rs), so for visible_range 10..20:
/// - prefetch_start = 10 - 2 = 8
/// - prefetch_end = 20 + 2 = 22
/// - Realized range: 8..22 (14 items)
///
/// Invariants verified:
/// - INV-PREFETCH-1: Prefetch applies to realization only
/// - INV-PREFETCH-2: Prefetch range clamped to [0, item_count)
/// - INV-PREFETCH-3: Prefetch is deterministic and stable
#[test]
fn test_prefetch_window_extends_realization() {
    use halcyon::core::input_projection::InputProjectionProvider;

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    // Create list with 100 items, visible_range 10..20
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(400.0);
    list.set_visible_range(10..20);

    // Set focus before layout to verify it's unchanged after
    list.handle_item_click(15, Default::default());
    let focus_before = list.focused_index();

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create enough widgets for the prefetch window (14 = 10 visible + 2*2 prefetch)
    let mut item_nodes = Vec::new();
    for _ in 0..14 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Perform layout
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 560.0)); // Height for 14 items
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 560.0),
        );
    }

    // Get the list back and verify realized_range
    let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
    if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
        // Verify visible_range unchanged (INV-PREFETCH-1: prefetch doesn't affect visible_range)
        assert_eq!(
            list.visible_range(),
            10..20,
            "visible_range should be unchanged by prefetch"
        );

        // Verify realized_range includes prefetch window
        let realized = list.realized_range();
        assert_eq!(
            realized.start, 8,
            "prefetch should extend realization 2 items before visible_start"
        );
        assert_eq!(
            realized.end, 22,
            "prefetch should extend realization 2 items after visible_end"
        );

        // Verify focus unchanged (INV-PREFETCH-1: prefetch doesn't affect focus)
        assert_eq!(
            list.focused_index(),
            focus_before,
            "focus should be unchanged by prefetch"
        );

        // Verify no pending anchor (INV-PREFETCH-1: prefetch doesn't affect anchors)
        assert!(
            !list.has_pending_focus_anchor(),
            "prefetch should not create anchors"
        );
    }
    tree.restore_widget(
        list_node,
        list_widget,
        halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 560.0),
    );

    // Verify laid out widgets have correct logical indices (8..22)
    for (widget_idx, &item_node) in item_nodes.iter().enumerate() {
        let (item_widget, _, _) = tree.take_widget(item_node).unwrap();
        if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
            let expected_logical_index = 8 + widget_idx; // starts at prefetch_start=8
            assert_eq!(
                item.index(),
                expected_logical_index,
                "Widget {} should have logical index {} (prefetch window)",
                widget_idx,
                expected_logical_index
            );
        }
        tree.restore_widget(item_node, item_widget, halcyon::core::math::RectF::zero());
    }
}

/// Test that prefetch is clamped at boundaries.
///
/// For visible_range 0..5 with 100 items:
/// - prefetch_start = 0.saturating_sub(2) = 0 (clamped at start)
/// - prefetch_end = min(5 + 2, 100) = 7
/// - Realized range: 0..7 (7 items)
#[test]
fn test_prefetch_clamped_at_start() {
    use halcyon::core::input_projection::InputProjectionProvider;

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(200.0);
    list.set_visible_range(0..5); // At start of list

    let list_node = tree.create_root(Box::new(list), None, 0);

    for _ in 0..7 {
        let item = ListItem::new(0);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 280.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 280.0),
        );
    }

    let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
    if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
        let realized = list.realized_range();
        assert_eq!(realized.start, 0, "prefetch_start clamped at 0");
        assert_eq!(realized.end, 7, "prefetch_end = 5 + 2 = 7");
    }
    tree.restore_widget(
        list_node,
        list_widget,
        halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 280.0),
    );
}

/// Test that prefetch is clamped at end boundary.
///
/// For visible_range 95..100 with 100 items:
/// - prefetch_start = 95 - 2 = 93
/// - prefetch_end = min(100 + 2, 100) = 100 (clamped at end)
/// - Realized range: 93..100 (7 items)
#[test]
fn test_prefetch_clamped_at_end() {
    use halcyon::core::input_projection::InputProjectionProvider;

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(200.0);
    list.set_visible_range(95..100); // At end of list

    let list_node = tree.create_root(Box::new(list), None, 0);

    for _ in 0..7 {
        let item = ListItem::new(0);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 280.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 280.0),
        );
    }

    let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
    if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
        let realized = list.realized_range();
        assert_eq!(realized.start, 93, "prefetch_start = 95 - 2 = 93");
        assert_eq!(realized.end, 100, "prefetch_end clamped at item_count");
    }
    tree.restore_widget(
        list_node,
        list_widget,
        halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 280.0),
    );
}

// ============================================================================
// Prefetch Deterministic Stability Test
// ============================================================================

/// Test that realized_range is stable across consecutive layouts with identical visible_range.
///
/// INV-PREFETCH-6: Prefetch window must NOT change realized_range ordering stability
/// across frames if visible_range unchanged.
///
/// Scenario: Two consecutive layouts, no scroll input between them.
/// Assertions:
/// - realized_range() identical across frames
/// - no new children created/dropped between frames (same widget indices)
#[test]
fn test_prefetch_deterministic_stability() {
    use halcyon::core::input_projection::InputProjectionProvider;

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    // Create list with fixed configuration
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(400.0);
    list.set_visible_range(20..30); // Fixed visible_range for both frames

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create widgets for realized range (10 visible + 4 prefetch = 14 max)
    let mut item_nodes = Vec::new();
    for _ in 0..14 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // First layout pass
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 560.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 560.0),
        );
    }

    // Capture state after first layout
    let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
    let realized_range_frame1 = if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
        list.realized_range()
    } else {
        panic!("Expected List widget");
    };
    tree.restore_widget(
        list_node,
        list_widget,
        halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 560.0),
    );

    // Capture widget indices after first layout
    let mut indices_frame1 = Vec::new();
    for &item_node in &item_nodes {
        let (item_widget, _, _) = tree.take_widget(item_node).unwrap();
        if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
            indices_frame1.push(item.index());
        }
        tree.restore_widget(item_node, item_widget, halcyon::core::math::RectF::zero());
    }

    // Second layout pass - NO changes to visible_range, NO scroll input
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 560.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 560.0),
        );
    }

    // Capture state after second layout
    let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
    let realized_range_frame2 = if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
        list.realized_range()
    } else {
        panic!("Expected List widget");
    };
    tree.restore_widget(
        list_node,
        list_widget,
        halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 560.0),
    );

    // Capture widget indices after second layout
    let mut indices_frame2 = Vec::new();
    for &item_node in &item_nodes {
        let (item_widget, _, _) = tree.take_widget(item_node).unwrap();
        if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
            indices_frame2.push(item.index());
        }
        tree.restore_widget(item_node, item_widget, halcyon::core::math::RectF::zero());
    }

    // Assertion 1: realized_range() identical across frames (INV-PREFETCH-6)
    assert_eq!(
        realized_range_frame1, realized_range_frame2,
        "INV-PREFETCH-6: realized_range must be stable across frames with unchanged visible_range"
    );

    // Assertion 2: No children created/dropped (same widget indices assigned)
    assert_eq!(
        indices_frame1, indices_frame2,
        "INV-PREFETCH-6: widget indices must be identical across frames (no churn)"
    );

    // Verify expected values: visible_range 20..30, PREFETCH=2 → realized 18..32
    assert_eq!(
        realized_range_frame1.start, 18,
        "prefetch_start = 20 - 2 = 18"
    );
    assert_eq!(realized_range_frame1.end, 32, "prefetch_end = 30 + 2 = 32");
}

// ============================================================================
// Backward Compatibility
// ============================================================================

#[test]
fn test_backward_compat_no_explicit_item_count() {
    // When item_count is not set explicitly, layout infers from children
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let list = List::new(SelectionMode::Single);
    let list_node = tree.create_root(Box::new(list), None, 0);

    // Add 5 children
    for i in 0..5 {
        let item = ListItem::new(i);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();

        // Before layout, item_count is 0
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            assert_eq!(list.item_count(), 0);
        }

        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        // RFC-HAL-134: Engine calls pre_layout() before layout()
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);

        // After layout, item_count is inferred from children
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            assert_eq!(list.item_count(), 5);
            assert_eq!(list.visible_range(), 0..5);
        }

        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }
}

// ============================================================================
// Scroll → Realization Decoupling Tests
// ============================================================================

/// Test that realized_range is NOT directly sensitive to scroll offset.
///
/// INV-VIRT-DECOUPLE-1: realized_range MUST be a pure function of visible_range,
/// item metrics, and prefetch policy. It MUST NOT read scroll offset directly.
///
/// Scenario:
/// 1. Create list with fixed item_height, viewport_height, manually set visible_range.
/// 2. Capture realized_range.
/// 3. Call update_visible_range_from_scroll() with multiple different scroll offsets
///    that do NOT change visible_range (all map to same visible_range).
/// 4. Run layout after each call.
/// 5. Assert visible_range unchanged, realized_range unchanged across all scroll offsets.
///
/// This proves: scroll offset cannot leak into realization logic except through visible_range.
#[test]
fn test_realized_range_not_scroll_sensitive() {
    use halcyon::core::input_projection::InputProjectionProvider;

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    // Create list with fixed configuration
    // item_height=40, viewport_height=400 → 10 items visible
    // visible_range 20..31 (11 items: ceil(400/40)+1)
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(400.0);

    // Set initial scroll offset that maps to visible_range starting at 20
    // scroll_y = 800 → first_item = 800/40 = 20
    list.update_visible_range_from_scroll(800.0);
    let initial_visible_range = list.visible_range();
    assert_eq!(
        initial_visible_range.start, 20,
        "initial visible_range should start at 20"
    );

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create enough widgets for realized range (11 visible + 4 prefetch = 15)
    for _ in 0..15 {
        let item = ListItem::new(0);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // First layout pass - capture baseline realized_range
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        // RFC-HAL-134: Engine calls pre_layout() before layout()
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    let baseline_realized_range = {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        let rr = if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            list.realized_range()
        } else {
            panic!("Expected List widget");
        };
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
        rr
    };

    // Test multiple scroll offsets that all map to the same visible_range (start=20)
    // scroll_y in [800, 839] all map to first_item=20 (floor division by 40)
    let test_offsets = [800.0, 805.0, 810.0, 820.0, 830.0, 839.0];

    for &scroll_y in &test_offsets {
        // Update scroll offset
        {
            let (mut list_widget, _, _) = tree.take_widget(list_node).unwrap();
            if let Some(list) = list_widget.as_any_mut().downcast_mut::<List>() {
                list.update_visible_range_from_scroll(scroll_y);
            }
            tree.restore_widget(
                list_node,
                list_widget,
                halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
            );
        }

        // Run layout
        {
            let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
            let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
            let constraints = Constraints::tight(Size::new(200.0, 400.0));
            list_widget.pre_layout();
            list_widget.layout(&mut cx, constraints, &list_children);
            tree.restore_widget(
                list_node,
                list_widget,
                halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
            );
        }

        // Capture and verify
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            // Assertion 1: visible_range unchanged
            assert_eq!(
                list.visible_range(),
                initial_visible_range,
                "INV-VIRT-DECOUPLE-1: visible_range must not change for scroll_y={} (still maps to start=20)",
                scroll_y
            );

            // Assertion 2: realized_range unchanged
            assert_eq!(
                list.realized_range(),
                baseline_realized_range,
                "INV-VIRT-DECOUPLE-1: realized_range must not change for scroll_y={} \
                 (scroll offset cannot leak into realization except through visible_range)",
                scroll_y
            );
        }
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }
}

// ============================================================================
// Virtualization Closure Tests
// ============================================================================

/// Test that virtualization is idempotent across full layout cycles.
///
/// INV-VIRT-COMPLETE-1: Re-running layout with identical inputs MUST NOT change:
/// - visible_range
/// - realized_range
/// - widget identity ordering
///
/// Scenario:
/// 1. Create list (fixed height).
/// 2. Set scroll offset → derive visible_range.
/// 3. Run layout.
/// 4. Capture: visible_range, realized_range, logical indices of all realized ListItem widgets.
/// 5. Run layout AGAIN with no changes.
/// 6. Assert all three identical.
///
/// This test is the "nothing moves unless input moves" proof.
#[test]
fn test_virtualization_idempotent_full_cycle() {
    use halcyon::core::input_projection::InputProjectionProvider;

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    // Create list with fixed configuration
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(400.0);

    // Set scroll offset → derive visible_range
    list.update_visible_range_from_scroll(400.0); // first_item = 400/40 = 10

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create enough widgets for realized range (11 visible + 4 prefetch = 15)
    for i in 0..15 {
        let item = ListItem::new(i);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Helper to run layout and capture state
    fn run_layout_and_capture(
        tree: &mut halcyon::core::widget_tree::WidgetTree,
        list_node: halcyon::core::widget_tree::NodeId,
        text_engine: &mut halcyon::platform::font_manager_text_engine::FontManagerTextEngine,
        theme: &halcyon::core::theme::Theme,
    ) -> (std::ops::Range<usize>, std::ops::Range<usize>, Vec<usize>) {
        // Run layout
        {
            let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
            let mut cx = LayoutContext::new(tree, text_engine, theme);
            let constraints = Constraints::tight(Size::new(200.0, 400.0));
            list_widget.pre_layout();
            list_widget.layout(&mut cx, constraints, &list_children);
            tree.restore_widget(
                list_node,
                list_widget,
                halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
            );
        }

        // Capture state
        let (list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let (visible_range, realized_range) =
            if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
                (list.visible_range(), list.realized_range())
            } else {
                panic!("Expected List widget");
            };

        // Capture logical indices of realized ListItem widgets
        let mut logical_indices = Vec::new();
        for &child_id in &list_children {
            if let Some((child_widget, _, _)) = tree.take_widget(child_id) {
                if let Some(item) = child_widget.as_any().downcast_ref::<ListItem>() {
                    logical_indices.push(item.index());
                }
                tree.restore_widget(
                    child_id,
                    child_widget,
                    halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 40.0),
                );
            }
        }

        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );

        (visible_range, realized_range, logical_indices)
    }

    // First layout cycle - capture baseline
    let (visible_range_1, realized_range_1, indices_1) =
        run_layout_and_capture(tree, list_node, &mut text_engine, &theme);

    // Second layout cycle - no changes to inputs
    let (visible_range_2, realized_range_2, indices_2) =
        run_layout_and_capture(tree, list_node, &mut text_engine, &theme);

    // INV-VIRT-COMPLETE-1: All three must be identical
    assert_eq!(
        visible_range_1, visible_range_2,
        "INV-VIRT-COMPLETE-1: visible_range must not change on repeated layout with identical inputs"
    );

    assert_eq!(
        realized_range_1, realized_range_2,
        "INV-VIRT-COMPLETE-1: realized_range must not change on repeated layout with identical inputs"
    );

    assert_eq!(
        indices_1, indices_2,
        "INV-VIRT-COMPLETE-1: widget identity ordering (logical indices) must not change on repeated layout"
    );

    // Verify expected values
    assert_eq!(
        visible_range_1.start, 10,
        "visible_range should start at 10 (scroll_y=400, item_height=40)"
    );
    assert!(!indices_1.is_empty(), "should have realized widgets");
}

// ============================================================================
// RFC-HAL-134: Variable-Height Virtualization Tests
// ============================================================================

/// Test that measuring an item does NOT change visible_range in the same frame.
///
/// RFC-HAL-134 INV-VIRT-HGT-NO-RETROACTIVE: Measuring an item MUST NOT mutate
/// current visible_range. Only future scroll computations may differ.
///
/// Scenario:
/// 1. Create variable-height list with fallback_height
/// 2. Set scroll offset → derive visible_range
/// 3. Capture visible_range BEFORE measurement
/// 4. Simulate measuring an item in view (via pending_height_updates)
/// 5. Run layout (which applies measurement)
/// 6. Assert visible_range unchanged in same frame
///
/// NOTE: This test is IGNORED because RFC-HAL-118A forbids variable-height in List v1.
#[test]
#[ignore = "RFC-HAL-118A: Variable-height forbidden in List v1"]
fn test_variable_height_measure_does_not_change_visible_range() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    // Create variable-height list (item_height = 0)
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_fallback_height(40.0); // 40px fallback for unmeasured items
    list.set_viewport_height(400.0);

    // Derive visible_range from scroll offset
    // With fallback_height=40, scroll_y=400 → first visible item = 10
    list.update_visible_range_from_scroll(400.0);
    let visible_range_before = list.visible_range();

    assert_eq!(
        visible_range_before.start, 10,
        "visible_range should start at 10"
    );

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create widgets for the visible items
    for i in 0..15 {
        let item = ListItem::new(i);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    // Simulate measuring item 12 with a different height (60px instead of 40px)
    {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            list.test_push_height_update(12, 60.0);
        }
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Run layout (which applies the height update)
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        // RFC-HAL-134: Engine calls pre_layout() before layout()
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Verify visible_range unchanged after measurement
    let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
    if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
        // INV-VIRT-HGT-NO-RETROACTIVE: visible_range must not change
        assert_eq!(
            list.visible_range(),
            visible_range_before,
            "RFC-HAL-134: visible_range must not change after measuring item in same frame"
        );

        // Verify cumulative_y was updated (heights are measured during layout)
        let cumulative = list.test_cumulative_y();
        assert!(
            cumulative.len() > 10,
            "cumulative_y should have entries for visible items"
        );
        // Verify cumulative_y is monotonic (heights applied correctly)
        for i in 1..cumulative.len() {
            assert!(
                cumulative[i] >= cumulative[i - 1],
                "cumulative_y must be monotonic: [{}]={} < [{}]={}",
                i,
                cumulative[i],
                i - 1,
                cumulative[i - 1]
            );
        }
    }
    tree.restore_widget(
        list_node,
        list_widget,
        halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
    );
}

/// Test that visible_range is deterministic across frames.
///
/// RFC-HAL-134 INV-VIRT-DETERMINISM: Same scroll_offset + same measurements
/// → identical visible_range across frames.
///
/// Scenario:
/// 1. Create variable-height list with some measured heights
/// 2. Call update_visible_range_from_scroll twice with same offset
/// 3. Assert visible_range identical both times
///
/// NOTE: This test is IGNORED because RFC-HAL-118A forbids variable-height in List v1.
#[test]
#[ignore = "RFC-HAL-118A: Variable-height forbidden in List v1"]
fn test_variable_height_determinism() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_fallback_height(40.0);
    list.set_viewport_height(400.0);

    // First computation
    list.update_visible_range_from_scroll(400.0);
    let range1 = list.visible_range();

    // Second computation with identical inputs
    list.update_visible_range_from_scroll(400.0);
    let range2 = list.visible_range();

    assert_eq!(
        range1, range2,
        "RFC-HAL-134: visible_range must be deterministic for identical inputs"
    );

    // Third computation at different offset
    list.update_visible_range_from_scroll(800.0);
    let range3 = list.visible_range();

    // Fourth computation returning to original offset
    list.update_visible_range_from_scroll(400.0);
    let range4 = list.visible_range();

    assert_eq!(
        range1, range4,
        "RFC-HAL-134: visible_range must return to same value for same offset"
    );

    // Verify range3 is different (sanity check)
    assert_ne!(
        range1.start, range3.start,
        "different scroll offsets should yield different visible_range"
    );
}

/// Test monotonicity for variable-height scroll.
///
/// RFC-HAL-134 INV-VIRT-MONOTONIC: Scrolling down in steps →
/// visible_range.start never decreases.
///
/// Scenario:
/// 1. Create variable-height list with fallback_height
/// 2. Scroll down in steps
/// 3. Assert visible_range.start is non-decreasing
#[test]
fn test_variable_height_monotonicity() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(1000);
    list.set_fallback_height(40.0);
    list.set_viewport_height(400.0);

    let mut prev_start = 0usize;

    // Scroll down in steps of 20px
    for scroll_y in (0..2000).step_by(20) {
        list.update_visible_range_from_scroll(scroll_y as f32);
        let current_start = list.visible_range().start;

        assert!(
            current_start >= prev_start,
            "RFC-HAL-134 INV-VIRT-MONOTONIC: visible_range.start decreased from {} to {} at scroll_y={}",
            prev_start,
            current_start,
            scroll_y
        );

        prev_start = current_start;
    }

    // Verify we scrolled a meaningful distance
    assert!(
        prev_start >= 40,
        "should have scrolled past item 40 (final start={})",
        prev_start
    );
}

// ============================================================================
// RFC-HAL-134: Misuse Closure Tests
// ============================================================================

/// Test that variable-height mode with no fallback is a no-op.
///
/// RFC-HAL-134 INV-VIRT-HGT-NO-IMPLICIT-FALLBACK: If item_height == 0 and
/// fallback_height == 0, update_visible_range_from_scroll() MUST be a no-op.
/// Layout MUST NOT infer or synthesize any height.
///
/// Scenario:
/// 1. Create variable-height list (item_height = 0)
/// 2. Do NOT set fallback_height (remains 0)
/// 3. Call update_visible_range_from_scroll
/// 4. Assert visible_range unchanged (no-op)
///
/// Note: In debug builds, a debug_assert fires to warn about misconfiguration.
/// This test uses catch_unwind to handle the assertion and verify the no-op behavior.
#[test]
fn test_no_implicit_fallback() {
    use std::panic;

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    // Note: item_height defaults to 0, fallback_height defaults to 0
    // This is variable-height mode with no fallback set
    list.set_viewport_height(400.0);

    // Capture initial visible_range
    let initial_range = list.visible_range();
    assert_eq!(
        initial_range,
        0..100,
        "initial visible_range should be 0..item_count"
    );

    // In debug builds, calling with fallback_height=0 triggers a debug_assert warning.
    // This is intentional - it warns developers about misconfiguration.
    // In release builds, the function is simply a no-op.
    #[cfg(debug_assertions)]
    {
        // Verify debug_assert fires with correct message
        let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            list.update_visible_range_from_scroll(500.0)
        }));
        assert!(
            result.is_err(),
            "debug_assert should fire for fallback_height=0 misconfiguration"
        );
    }

    #[cfg(not(debug_assertions))]
    {
        // In release: should be no-op without panic
        let changed = list.update_visible_range_from_scroll(500.0);
        assert!(
            !changed,
            "RFC-HAL-134: update_visible_range_from_scroll must return false (no-op) when fallback_height=0"
        );
    }

    // visible_range should remain unchanged (no implicit fallback inference)
    assert_eq!(
        list.visible_range(),
        initial_range,
        "RFC-HAL-134: visible_range must be unchanged when fallback_height=0 (no implicit fallback)"
    );
}

/// Test that measured heights cannot revert to fallback.
///
/// RFC-HAL-134 INV-VIRT-HGT-LOCK: Once an index is measured, it MUST NOT
/// revert to fallback. This prevents measurement direction from going backwards.
///
/// Scenario:
/// 1. Create variable-height list with fallback
/// 2. Measure item i (push height update, run layout)
/// 3. Verify measured height stored
/// 4. Attempt to "remove" measurement (push 0.0 height)
/// 5. Run layout again
/// 6. Assert effective height remains the original measured value
///
/// Note: In debug builds, the revert attempt triggers a debug_assert warning.
/// The guard still prevents the revert; the test verifies both behaviors.
#[test]
fn test_measurement_irreversibility() {
    use std::panic;

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    // Create variable-height list
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(10);
    list.set_fallback_height(40.0);
    list.set_viewport_height(400.0);

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create widgets for items
    for i in 0..10 {
        let item = ListItem::new(i);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Step 1: Push a measured height for item 5
    {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            list.test_push_height_update(5, 60.0); // Measured height = 60
        }
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Run layout to apply the height update
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        // RFC-HAL-134: Engine calls pre_layout() before layout()
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Verify height was measured
    let measured_height = {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        let h = if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            let heights = list.test_measured_heights();
            assert_eq!(heights[5], 60.0, "Item 5 should be measured at 60.0");
            heights[5]
        } else {
            0.0
        };
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
        h
    };

    // Step 2: Attempt to "revert" measurement by pushing 0.0
    // This simulates an attempt to clear the measurement
    {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            list.test_push_height_update(5, 0.0); // Attempt to revert
        }
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Run layout again
    // In debug builds, the debug_assert fires for the revert attempt.
    // In release builds, the guard silently skips the revert.
    #[cfg(debug_assertions)]
    {
        let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
            let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
            let constraints = Constraints::tight(Size::new(200.0, 400.0));
            list_widget.pre_layout();
            list_widget.layout(&mut cx, constraints, &list_children);
            tree.restore_widget(
                list_node,
                list_widget,
                halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
            );
        }));
        assert!(
            result.is_err(),
            "debug_assert should fire for revert attempt (measured height -> 0)"
        );
    }

    #[cfg(not(debug_assertions))]
    {
        // In release: layout runs, guard skips the revert
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        // RFC-HAL-134: Engine calls pre_layout() before layout()
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Step 3: Verify measurement was NOT reverted (in release mode)
    // In debug mode, the panic happened during layout, so we check the pre-layout state
    #[cfg(not(debug_assertions))]
    {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            let heights = list.test_measured_heights();
            assert_eq!(
                heights[5], 60.0,
                "RFC-HAL-134 INV-VIRT-HGT-LOCK: Measured height at index 5 must NOT revert to fallback. \
                 Expected 60.0, got {}",
                heights[5]
            );

            // Also verify via is_item_measured
            assert!(
                list.is_item_measured(5),
                "Item 5 must still be marked as measured after revert attempt"
            );
        }
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // In debug mode, verify the height was correct BEFORE the attempted revert
    #[cfg(debug_assertions)]
    {
        assert_eq!(
            measured_height, 60.0,
            "RFC-HAL-134 INV-VIRT-HGT-LOCK: Measured height was 60.0 before revert attempt"
        );
    }
}

// =============================================================================
// RFC-HAL-134: Layout/Scroll Phase Separation Tests
// =============================================================================

/// RFC-HAL-134 Test: Illegal scroll during layout.
///
/// Verifies that calling update_visible_range_from_scroll() while in LayoutApply phase:
/// - Triggers debug_assert in debug builds
/// - Returns false (no-op) in release builds
#[test]
fn test_illegal_scroll_during_layout() {
    use halcyon::widgets::list::{List, ListPhase};
    use halcyon::widgets::list_state::SelectionMode;
    use std::panic;

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(200.0);

    // Initial state: ScrollCompute phase
    assert_eq!(
        list.current_phase(),
        ListPhase::ScrollCompute,
        "Initial phase should be ScrollCompute"
    );

    // Normal scroll works in ScrollCompute
    let changed = list.update_visible_range_from_scroll(0.0);
    assert!(changed, "Scroll should work in ScrollCompute phase");

    // Transition to LayoutApply phase
    list.test_force_layout_phase();
    assert_eq!(
        list.current_phase(),
        ListPhase::LayoutApply,
        "Phase should be LayoutApply after force"
    );

    // Try to scroll during layout - ILLEGAL
    #[cfg(debug_assertions)]
    {
        let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            list.update_visible_range_from_scroll(100.0);
        }));
        assert!(
            result.is_err(),
            "RFC-HAL-134: debug_assert should fire for scroll during LayoutApply"
        );
    }

    #[cfg(not(debug_assertions))]
    {
        // In release: returns false (guarded no-op)
        let visible_range_before = list.visible_range();
        let changed = list.update_visible_range_from_scroll(100.0);
        assert!(
            !changed,
            "RFC-HAL-134: Scroll during LayoutApply must return false (no-op)"
        );
        assert_eq!(
            list.visible_range(),
            visible_range_before,
            "RFC-HAL-134: visible_range must not change during LayoutApply scroll attempt"
        );
    }

    // Reset phase for cleanup
    list.test_force_scroll_phase();
}

/// RFC-HAL-134 Test: Illegal measurement during scroll.
///
/// Verifies that attempting to process pending height updates during ScrollCompute phase:
/// - Triggers debug_assert in debug builds
/// - Returns false (ignored) in release builds
#[test]
fn test_illegal_measurement_during_scroll() {
    use halcyon::widgets::list::{List, ListPhase};
    use halcyon::widgets::list_state::SelectionMode;
    use std::panic;

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(10);
    list.set_fallback_height(50.0);
    list.set_viewport_height(200.0);

    // Initial state: ScrollCompute phase
    assert_eq!(
        list.current_phase(),
        ListPhase::ScrollCompute,
        "Initial phase should be ScrollCompute"
    );

    // Push a pending height update
    list.test_push_height_update(0, 75.0);
    assert_eq!(
        list.test_pending_height_updates_len(),
        1,
        "Pending update should be queued"
    );

    // Try to process updates during scroll phase - ILLEGAL
    #[cfg(debug_assertions)]
    {
        let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            list.test_try_process_height_updates();
        }));
        assert!(
            result.is_err(),
            "RFC-HAL-134: debug_assert should fire for measurement processing during ScrollCompute"
        );
    }

    #[cfg(not(debug_assertions))]
    {
        // In release: returns false (guarded)
        let processed = list.test_try_process_height_updates();
        assert!(
            !processed,
            "RFC-HAL-134: Measurement processing during ScrollCompute must return false"
        );

        // Updates should still be in the queue (not drained)
        // Note: In the guard implementation, we return early without draining
        // But since debug_assert(false) in the release build doesn't panic,
        // and we return early, the queue is preserved
    }

    // Now transition to LayoutApply and verify processing works
    list.test_force_layout_phase();

    // Re-add an update for release mode test (debug mode panicked above)
    #[cfg(not(debug_assertions))]
    list.test_push_height_update(1, 80.0);

    #[cfg(debug_assertions)]
    list.test_push_height_update(0, 75.0); // Re-add since we panicked

    let processed = list.test_try_process_height_updates();
    assert!(
        processed,
        "RFC-HAL-134: Measurement processing should work in LayoutApply phase"
    );

    // Reset phase for cleanup
    list.test_force_scroll_phase();
}
