// RFC-HAL-114 Stage 4: List Virtualization Tests
//
// Tests for virtualized list where logical item_count != instantiated widgets.
// - visible_range controls which logical indices have widgets
// - Selection/focus operate on logical indices
// - Widget pool is reused with dynamic index assignment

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
    halcyon::core::widget::EventContext::new(tree_id, std::ptr::null_mut(), 0, std::ptr::null_mut())
}

// ============================================================================
// visible_range Tests
// ============================================================================

#[test]
fn test_visible_range_defaults_to_all_items() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(100);

    assert_eq!(list.visible_range(), 0..100);
    assert_eq!(list.visible_count(), 100);
}

#[test]
fn test_visible_range_can_be_set() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(1000);
    list.set_visible_range(10..20);

    assert_eq!(list.visible_range(), 10..20);
    assert_eq!(list.visible_count(), 10);
}

#[test]
fn test_visible_range_clamped_to_item_count() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(50);
    list.set_visible_range(40..100); // End exceeds item_count

    assert_eq!(list.visible_range(), 40..50);
    assert_eq!(list.visible_count(), 10);
}

#[test]
fn test_visible_range_clamped_start_and_end() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(20);
    list.set_visible_range(100..200); // Both exceed item_count

    assert_eq!(list.visible_range(), 20..20);
    assert_eq!(list.visible_count(), 0);
}

#[test]
fn test_set_item_count_resets_visible_range() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(100);
    list.set_visible_range(10..20);

    // Setting item_count again resets visible_range to 0..new_count
    list.set_item_count(50);
    assert_eq!(list.visible_range(), 0..50);
}

// ============================================================================
// Selection on Logical Indices (Outside Visible Range)
// ============================================================================

#[test]
fn test_select_outside_visible_range_no_panic() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(1000);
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
    list.set_item_count(1000);
    list.set_visible_range(0..10);

    // Focus can point to any logical index
    list.handle_item_click(999, Default::default());

    assert_eq!(list.focused_index(), Some(999));
    assert!(list.is_selected(999));
}

#[test]
fn test_selection_persists_when_visible_range_moves() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(1000);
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
    list.set_item_count(1000);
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
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Verify: Only 10 widgets exist, and they have logical indices 10..20
    for (widget_idx, &item_node) in item_nodes.iter().enumerate() {
        let (item_widget, _, _) = tree.take_widget(item_node).unwrap();
        if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
            let expected_logical_index = 10 + widget_idx;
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
    list.set_item_count(1000);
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
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Verify visual state: item at widget_idx=5 should be selected (logical index 15)
    let (item_widget, _, _) = tree.take_widget(item_nodes[5]).unwrap();
    if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
        assert_eq!(item.index(), 15);
        let vs = item.visual_state();
        assert!(vs.selected, "Logical index 15 should be selected");
        assert!(vs.focused, "Logical index 15 should be focused");
    }
    tree.restore_widget(
        item_nodes[5],
        item_widget,
        halcyon::core::math::RectF::zero(),
    );

    // Verify: other items should NOT be selected
    let (item_widget, _, _) = tree.take_widget(item_nodes[0]).unwrap();
    if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
        assert_eq!(item.index(), 10);
        let vs = item.visual_state();
        assert!(!vs.selected, "Logical index 10 should NOT be selected");
        assert!(!vs.focused, "Logical index 10 should NOT be focused");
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
    list.set_item_count(1000);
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
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Now widget_idx=5 should have logical index 500 and be selected
    let (item_widget, _, _) = tree.take_widget(item_nodes[5]).unwrap();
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
        item_nodes[5],
        item_widget,
        halcyon::core::math::RectF::zero(),
    );
}

#[test]
fn test_fewer_widgets_than_visible_range() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(1000);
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
    list.set_item_count(10000);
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
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Verify indices assigned correctly
    for (widget_idx, &item_node) in item_nodes.iter().enumerate() {
        let (item_widget, _, _) = tree.take_widget(item_node).unwrap();
        if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
            let expected = 5000 + widget_idx;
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
    list.set_item_count(100);
    list.set_item_height(40.0);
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
    list.set_item_count(100);
    list.set_item_height(40.0);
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
    list.set_item_count(100);
    list.set_item_height(40.0);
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
    list.set_item_count(100);
    list.set_item_height(40.0);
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
