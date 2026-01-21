// RFC-HAL-114 Stage 5: Scroll-Driven Visible Range Tests
//
// Tests for binding scroll offset to visible_range:
// - Scroll by exact item heights
// - visible_range shifts correctly
// - Selection outside viewport persists
// - Focus becomes visible when scrolled into range
//
// Uses real ScrollArea + List tree.

use halcyon::core::layout::Constraints;
use halcyon::core::math::{RectF, Size};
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
// Basic Scroll Offset → Visible Range Tests
// ============================================================================

#[test]
fn test_update_visible_range_from_scroll_basic() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(24.0); // 24px per item
    list.set_viewport_height(100.0); // ~4.17 items visible

    // Initial: scroll_y = 0
    // count = ceil(100/24) + 1 = ceil(4.17) + 1 = 5 + 1 = 6
    // should show items 0..6
    let changed = list.update_visible_range_from_scroll(0.0);
    assert!(changed);
    assert_eq!(list.visible_range(), 0..6);
}

#[test]
fn test_scroll_by_exact_item_heights() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(96.0); // Exactly 4 items

    // Scroll to 0 - items 0..5
    list.update_visible_range_from_scroll(0.0);
    assert_eq!(list.visible_range(), 0..5);

    // Scroll by 1 item height (24px) - items 1..6
    list.update_visible_range_from_scroll(24.0);
    assert_eq!(list.visible_range(), 1..6);

    // Scroll by 2 item heights (48px) - items 2..7
    list.update_visible_range_from_scroll(48.0);
    assert_eq!(list.visible_range(), 2..7);

    // Scroll by 10 item heights (240px) - items 10..15
    list.update_visible_range_from_scroll(240.0);
    assert_eq!(list.visible_range(), 10..15);
}

#[test]
fn test_scroll_fractional_offsets() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(96.0);

    // Scroll 12px (half an item) - still shows items 0..5
    list.update_visible_range_from_scroll(12.0);
    assert_eq!(list.visible_range(), 0..5);

    // Scroll 23.9px (almost one item) - still shows items 0..5
    list.update_visible_range_from_scroll(23.9);
    assert_eq!(list.visible_range(), 0..5);

    // Scroll 24px (exactly one item) - shows items 1..6
    list.update_visible_range_from_scroll(24.0);
    assert_eq!(list.visible_range(), 1..6);

    // Scroll 36px (1.5 items) - still shows items 1..6
    list.update_visible_range_from_scroll(36.0);
    assert_eq!(list.visible_range(), 1..6);
}

#[test]
fn test_scroll_to_end_of_list() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(96.0); // 4 items

    // Scroll near end
    list.update_visible_range_from_scroll(2280.0); // 95 * 24 = 2280
    assert_eq!(list.visible_range(), 95..100);

    // Scroll past end - clamped to item_count
    list.update_visible_range_from_scroll(3000.0);
    assert_eq!(list.visible_range(), 100..100); // Empty range at end
}

#[test]
fn test_scroll_returns_false_when_no_change() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(96.0);

    // First update changes range
    assert!(list.update_visible_range_from_scroll(0.0));
    assert_eq!(list.visible_range(), 0..5);

    // Same scroll offset - no change
    assert!(!list.update_visible_range_from_scroll(0.0));

    // Small scroll within same item - no change
    assert!(!list.update_visible_range_from_scroll(10.0));

    // Scroll to next item - change
    assert!(list.update_visible_range_from_scroll(24.0));
    assert_eq!(list.visible_range(), 1..6);
}

/// Test that scroll with zero item_height returns false (variable-height mode without fallback).
///
/// RFC-HAL-134: When item_height=0 (variable mode) and no fallback is set,
/// the function is a no-op. In debug builds, a warning assert fires.
#[test]
fn test_scroll_with_zero_item_height_returns_false() {
    use std::panic;

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    // item_height is 0 by default (variable-height mode)
    // No fallback_height set - this is a misconfiguration

    // In debug builds, the debug_assert fires to warn about misconfiguration
    #[cfg(debug_assertions)]
    {
        let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            list.update_visible_range_from_scroll(100.0)
        }));
        // The assert fires, indicating developer should set fallback_height
        assert!(
            result.is_err(),
            "debug_assert should fire for missing fallback_height"
        );
    }

    // In release builds, function silently returns false (no-op)
    #[cfg(not(debug_assertions))]
    {
        let changed = list.update_visible_range_from_scroll(100.0);
        assert!(!changed);
    }
}

#[test]
fn test_scroll_with_zero_item_count_returns_false() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(100.0);
    // item_count is 0 by default

    let changed = list.update_visible_range_from_scroll(100.0);
    assert!(!changed);
}

// ============================================================================
// Selection Persistence Tests
// ============================================================================

#[test]
fn test_selection_outside_viewport_persists() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(1000);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(240.0); // 10 items visible

    // Select item 500 (way outside initial viewport)
    list.handle_item_click(500, Default::default());
    assert!(list.is_selected(500));
    assert_eq!(list.focused_index(), Some(500));

    // Update visible range from scroll (at top)
    list.update_visible_range_from_scroll(0.0);
    assert_eq!(list.visible_range(), 0..11);

    // Selection persists
    assert!(list.is_selected(500));
    assert_eq!(list.focused_index(), Some(500));

    // Scroll around - selection still persists
    list.update_visible_range_from_scroll(240.0); // 10..21
    assert!(list.is_selected(500));

    list.update_visible_range_from_scroll(4800.0); // 200..211
    assert!(list.is_selected(500));
}

#[test]
fn test_multi_selection_persists_through_scroll() {
    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(1000);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(240.0);

    // Select multiple items
    list.handle_item_click(100, Default::default());
    list.handle_item_click(
        500,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );
    list.handle_item_click(
        900,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );

    // Update visible range
    list.update_visible_range_from_scroll(0.0);

    // All selections persist
    assert!(list.is_selected(100));
    assert!(list.is_selected(500));
    assert!(list.is_selected(900));
}

// ============================================================================
// Focus Visibility Tests
// ============================================================================

#[test]
fn test_focus_becomes_visible_when_scrolled_into_range() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(1000);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(240.0);
    list.on_focus(&mut make_event_context());

    // Select/focus item 500
    list.handle_item_click(500, Default::default());
    assert_eq!(list.focused_index(), Some(500));

    // Initial scroll at top - focus not in visible range
    list.update_visible_range_from_scroll(0.0);
    assert!(!list.is_in_visible_range(500));

    // Scroll to make focus visible (500 * 24 = 12000)
    list.update_visible_range_from_scroll(12000.0);
    assert!(list.is_in_visible_range(500));

    // Verify visual state shows focus
    let vs = list.item_visual_state(500);
    assert!(vs.selected);
    assert!(vs.focused);
}

#[test]
fn test_scroll_offset_for_index() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(24.0);

    assert_eq!(list.scroll_offset_for_index(0), Some(0.0));
    assert_eq!(list.scroll_offset_for_index(10), Some(240.0));
    assert_eq!(list.scroll_offset_for_index(50), Some(1200.0));
}

#[test]
fn test_scroll_offset_for_index_with_zero_item_height() {
    let list = List::new(SelectionMode::Single);
    // item_height is 0

    assert_eq!(list.scroll_offset_for_index(10), None);
}

#[test]
fn test_is_in_visible_range() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(96.0);

    list.update_visible_range_from_scroll(48.0); // Items 2..7

    assert!(!list.is_in_visible_range(0));
    assert!(!list.is_in_visible_range(1));
    assert!(list.is_in_visible_range(2));
    assert!(list.is_in_visible_range(3));
    assert!(list.is_in_visible_range(4));
    assert!(list.is_in_visible_range(5));
    assert!(list.is_in_visible_range(6));
    assert!(!list.is_in_visible_range(7));
    assert!(!list.is_in_visible_range(100));
}

// ============================================================================
// Real Tree Tests with ScrollArea + List
// ============================================================================

#[test]
fn test_scroll_area_list_integration() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    // Create List first
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(240.0); // 10 items visible

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create 15 ListItem widgets (widget pool)
    let mut item_nodes = Vec::new();
    for _ in 0..15 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Layout at scroll offset 0
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();

        if let Some(list) = list_widget.as_any_mut().downcast_mut::<List>() {
            list.update_visible_range_from_scroll(0.0);
        }

        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 240.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 240.0));
    }

    // Verify visible range items (0..11) are among the instantiated widgets.
    // With overscan, widget pool may include items outside visible range.
    // We check that all visible indices are represented, not widget pool ordering.
    {
        let mut instantiated_indices = std::collections::HashSet::new();
        for &item_node in item_nodes.iter() {
            let (item_widget, _, _) = tree.take_widget(item_node).unwrap();
            if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
                instantiated_indices.insert(item.index());
            }
            tree.restore_widget(item_node, item_widget, RectF::zero());
        }
        // All items in visible range must be instantiated
        for idx in 0..11 {
            assert!(
                instantiated_indices.contains(&idx),
                "Visible index {} should be instantiated",
                idx
            );
        }
    }

    // Simulate scroll to offset 240 (10 items down)
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();

        if let Some(list) = list_widget.as_any_mut().downcast_mut::<List>() {
            let changed = list.update_visible_range_from_scroll(240.0);
            assert!(changed);
            assert_eq!(list.visible_range(), 10..21);
        }

        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 240.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 240.0));
    }

    // Verify visible range items (10..21) are among the instantiated widgets.
    // With overscan, widget pool may include items outside visible range.
    {
        let mut instantiated_indices = std::collections::HashSet::new();
        for &item_node in item_nodes.iter() {
            let (item_widget, _, _) = tree.take_widget(item_node).unwrap();
            if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
                instantiated_indices.insert(item.index());
            }
            tree.restore_widget(item_node, item_widget, RectF::zero());
        }
        // All items in visible range must be instantiated
        for idx in 10..21 {
            assert!(
                instantiated_indices.contains(&idx),
                "Visible index {} should be instantiated after scroll",
                idx
            );
        }
    }
}

#[test]
fn test_scroll_area_list_selection_visible_after_scroll() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(240.0);
    list.handle_item_click(50, Default::default()); // Select item 50
    list.on_focus(&mut make_event_context());

    let list_node = tree.create_root(Box::new(list), None, 0);

    let mut item_nodes = Vec::new();
    for _ in 0..15 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Layout at scroll offset 0 - selection not visible
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();

        if let Some(list) = list_widget.as_any_mut().downcast_mut::<List>() {
            list.update_visible_range_from_scroll(0.0);
            assert!(!list.is_in_visible_range(50));
        }

        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 240.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 240.0));
    }

    // Scroll to show selection (item 50 at 1200px)
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();

        if let Some(list) = list_widget.as_any_mut().downcast_mut::<List>() {
            list.update_visible_range_from_scroll(1200.0); // 50..61
            assert!(list.is_in_visible_range(50));
        }

        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 240.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 240.0));
    }

    // Verify item 50 is instantiated with correct selection state.
    // With overscan, we don't assume which widget pool slot has index 50.
    {
        let mut found_item_50 = false;
        for &item_node in item_nodes.iter() {
            let (item_widget, _, _) = tree.take_widget(item_node).unwrap();
            if let Some(item) = item_widget.as_any().downcast_ref::<ListItem>() {
                if item.index() == 50 {
                    found_item_50 = true;
                    let vs = item.visual_state();
                    assert!(vs.selected, "Item 50 should be selected");
                    assert!(vs.focused, "Item 50 should be focused");
                }
            }
            tree.restore_widget(item_node, item_widget, RectF::zero());
        }
        assert!(
            found_item_50,
            "Item 50 should be instantiated after scrolling to it"
        );
    }
}

#[test]
fn test_large_scroll_stress_test() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(10000);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(240.0);

    // Scroll through entire list in chunks
    for i in 0..100 {
        let scroll_y = i as f32 * 240.0;
        list.update_visible_range_from_scroll(scroll_y);

        let first = (scroll_y / 24.0).floor() as usize;
        let expected_start = first.min(10000);
        let expected_end = (first + 11).min(10000);

        assert_eq!(
            list.visible_range().start,
            expected_start,
            "Start mismatch at scroll {}",
            scroll_y
        );
        assert_eq!(
            list.visible_range().end,
            expected_end,
            "End mismatch at scroll {}",
            scroll_y
        );
    }
}

#[test]
fn test_viewport_height_setter_and_getter() {
    let mut list = List::new(SelectionMode::Single);

    assert_eq!(list.viewport_height(), 0.0);

    list.set_viewport_height(500.0);
    assert_eq!(list.viewport_height(), 500.0);

    list.set_viewport_height(1000.0);
    assert_eq!(list.viewport_height(), 1000.0);
}

#[test]
fn test_item_height_setter_and_getter() {
    let mut list = List::new(SelectionMode::Single);

    assert_eq!(list.item_height(), 0.0);

    list.set_item_height_for_test(32.0);
    assert_eq!(list.item_height(), 32.0);

    list.set_item_height_for_test(48.0);
    assert_eq!(list.item_height(), 48.0);
}

#[test]
fn test_different_item_heights() {
    // Test with various item heights
    for item_height in [16.0, 24.0, 32.0, 48.0, 64.0] {
        let mut list = List::new(SelectionMode::Single);
        list.set_item_count_for_test(100);
        list.set_item_height_for_test(item_height);
        list.set_viewport_height(100.0);

        list.update_visible_range_from_scroll(0.0);

        // Expected count = ceil(100 / item_height) + 1
        let expected_count = (100.0 / item_height).ceil() as usize + 1;
        let expected_end = expected_count.min(100);

        assert_eq!(
            list.visible_range(),
            0..expected_end,
            "Failed for item_height {}",
            item_height
        );
    }
}

#[test]
fn test_viewport_exactly_fits_items() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(96.0); // Exactly 4 items

    list.update_visible_range_from_scroll(0.0);

    // ceil(96/24) + 1 = 4 + 1 = 5
    assert_eq!(list.visible_range(), 0..5);
}

#[test]
fn test_viewport_smaller_than_one_item() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(50.0);
    list.set_viewport_height(30.0); // Less than one item

    list.update_visible_range_from_scroll(0.0);

    // ceil(30/50) + 1 = 1 + 1 = 2
    assert_eq!(list.visible_range(), 0..2);
}

// ============================================================================
// RFC-HAL-131B: Scroll-Driven Determinism Tests (INV-VIRT-SCROLL-1/2/3)
// ============================================================================

/// Test that visible_range and realized_range are stable across consecutive layouts
/// with a fixed scroll offset.
///
/// INV-VIRT-SCROLL-2: For a fixed scroll offset, visible_range must be deterministic
/// across frames.
///
/// Scenario: Fixed scroll offset, two consecutive layout passes.
/// Assertions:
/// - visible_range identical across frames
/// - realized_range identical across frames
#[test]
fn test_scroll_driven_fixed_offset_determinism() {
    use halcyon::core::input_projection::InputProjectionProvider;

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    // Create list with fixed configuration
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(400.0); // 10 items visible

    // Set scroll offset ONCE - fixed for both frames
    let fixed_scroll_offset = 200.0; // Scroll down 5 items
    list.update_visible_range_from_scroll(fixed_scroll_offset);

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create widgets for realized range
    let mut item_nodes = Vec::new();
    for _ in 0..16 {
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
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 400.0));
    }

    // Capture state after first layout
    let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
    let (visible_range_frame1, realized_range_frame1) =
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            (list.visible_range(), list.realized_range())
        } else {
            panic!("Expected List widget");
        };
    tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 400.0));

    // Second layout pass - NO changes to scroll offset
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 400.0));
    }

    // Capture state after second layout
    let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
    let (visible_range_frame2, realized_range_frame2) =
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            (list.visible_range(), list.realized_range())
        } else {
            panic!("Expected List widget");
        };
    tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 400.0));

    // Assertion 1: visible_range identical across frames (INV-VIRT-SCROLL-2)
    assert_eq!(
        visible_range_frame1, visible_range_frame2,
        "INV-VIRT-SCROLL-2: visible_range must be deterministic for fixed scroll offset"
    );

    // Assertion 2: realized_range identical across frames
    assert_eq!(
        realized_range_frame1, realized_range_frame2,
        "INV-VIRT-SCROLL-2: realized_range must be deterministic for fixed scroll offset"
    );
}

/// Test that visible_range.start is monotonically non-decreasing during incremental
/// scroll down.
///
/// INV-VIRT-SCROLL-3: visible_range changes must be monotonic with scroll direction.
///
/// Scenario: Incremental scroll down by small delta twice.
/// Assertions:
/// - visible_range.start is non-decreasing
/// - No backward jump in visible_range
#[test]
fn test_scroll_driven_monotonic_downward() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(400.0); // 10 items visible

    // Initial state
    list.update_visible_range_from_scroll(0.0);
    let visible_start_0 = list.visible_range().start;

    // First scroll down by small delta (20px = half an item)
    list.update_visible_range_from_scroll(20.0);
    let visible_start_1 = list.visible_range().start;

    // Second scroll down by another small delta (total 60px)
    list.update_visible_range_from_scroll(60.0);
    let visible_start_2 = list.visible_range().start;

    // Third scroll down past item boundary (total 120px = 3 items)
    list.update_visible_range_from_scroll(120.0);
    let visible_start_3 = list.visible_range().start;

    // Assertion: visible_range.start is non-decreasing (INV-VIRT-SCROLL-3)
    assert!(
        visible_start_1 >= visible_start_0,
        "INV-VIRT-SCROLL-3: visible_range.start must not decrease during scroll down (0→20px): {} < {}",
        visible_start_1,
        visible_start_0
    );
    assert!(
        visible_start_2 >= visible_start_1,
        "INV-VIRT-SCROLL-3: visible_range.start must not decrease during scroll down (20→60px): {} < {}",
        visible_start_2,
        visible_start_1
    );
    assert!(
        visible_start_3 >= visible_start_2,
        "INV-VIRT-SCROLL-3: visible_range.start must not decrease during scroll down (60→120px): {} < {}",
        visible_start_3,
        visible_start_2
    );

    // Verify no backward jumps: capture all starts during continuous scroll down
    let mut previous_start = 0usize;
    for scroll_y in (0..1000).step_by(10) {
        list.update_visible_range_from_scroll(scroll_y as f32);
        let current_start = list.visible_range().start;
        assert!(
            current_start >= previous_start,
            "INV-VIRT-SCROLL-3: backward jump detected at scroll_y={}: {} < {}",
            scroll_y,
            current_start,
            previous_start
        );
        previous_start = current_start;
    }
}

/// Test that visible_range.start is monotonically non-increasing during incremental
/// scroll up.
///
/// INV-VIRT-SCROLL-3: visible_range changes must be monotonic with scroll direction.
///
/// Scenario: Start from mid scroll offset (800px), scroll up with decreasing scroll_y.
/// Assertions:
/// - visible_range.start is non-increasing
/// - No forward jump in visible_range during upward scroll
#[test]
fn test_scroll_driven_monotonic_upward() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(400.0); // 10 items visible

    // Start from mid position (800px = 20 items)
    list.update_visible_range_from_scroll(800.0);
    let visible_start_0 = list.visible_range().start;

    // First scroll up by small delta (780px)
    list.update_visible_range_from_scroll(780.0);
    let visible_start_1 = list.visible_range().start;

    // Second scroll up by another small delta (740px)
    list.update_visible_range_from_scroll(740.0);
    let visible_start_2 = list.visible_range().start;

    // Third scroll up past item boundary (680px)
    list.update_visible_range_from_scroll(680.0);
    let visible_start_3 = list.visible_range().start;

    // Assertion: visible_range.start is non-increasing during upward scroll (INV-VIRT-SCROLL-3)
    assert!(
        visible_start_1 <= visible_start_0,
        "INV-VIRT-SCROLL-3: visible_range.start must not increase during scroll up (800→780px): {} > {}",
        visible_start_1,
        visible_start_0
    );
    assert!(
        visible_start_2 <= visible_start_1,
        "INV-VIRT-SCROLL-3: visible_range.start must not increase during scroll up (780→740px): {} > {}",
        visible_start_2,
        visible_start_1
    );
    assert!(
        visible_start_3 <= visible_start_2,
        "INV-VIRT-SCROLL-3: visible_range.start must not increase during scroll up (740→680px): {} > {}",
        visible_start_3,
        visible_start_2
    );

    // Stress test: verify no forward jumps during continuous scroll up (descending step_by(10))
    list.update_visible_range_from_scroll(1000.0);
    let mut previous_start = list.visible_range().start;
    for scroll_y in (0..=1000).rev().step_by(10) {
        list.update_visible_range_from_scroll(scroll_y as f32);
        let current_start = list.visible_range().start;
        assert!(
            current_start <= previous_start,
            "INV-VIRT-SCROLL-3: forward jump detected during scroll up at scroll_y={}: {} > {}",
            scroll_y,
            current_start,
            previous_start
        );
        previous_start = current_start;
    }
}

/// Test that visible_range is unaffected by layout passes and slot pool state.
///
/// INV-VIRT-SCROLL-4: update_visible_range_from_scroll(scroll_y) must be a pure function
/// of its inputs and immutable list config; it must not read/derive from realized
/// children count, slot pool state, or any layout-time transient.
///
/// Scenario:
/// 1. Build a tree, set fixed scroll offset, capture visible_range.
/// 2. Run layout pass that forces realization binding.
/// 3. Run layout again with same constraints.
/// 4. Assert visible_range unchanged.
/// 5. Reduce children count (fewer ListItem nodes than realized_range needs).
/// 6. Run layout again and assert visible_range still unchanged.
#[test]
fn test_scroll_driven_no_layout_side_effects_on_visible_range() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    // Create list with fixed configuration
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(400.0); // 10 items visible

    // Set scroll offset ONCE - fixed for all passes
    let fixed_scroll_offset = 200.0;
    list.update_visible_range_from_scroll(fixed_scroll_offset);

    // Capture visible_range BEFORE any layout (pure computation)
    let visible_range_before_layout = list.visible_range();

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create PLENTY of widgets for realized range (16 slots)
    let mut item_nodes = Vec::new();
    for _ in 0..16 {
        let item = ListItem::new(0);
        let item_node = tree.add_child(list_node, Box::new(item), None, 0);
        item_nodes.push(item_node);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // First layout pass - forces realization binding
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 400.0));
    }

    // Capture visible_range after first layout
    let visible_range_after_layout1 = {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        let vr = if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            list.visible_range()
        } else {
            panic!("Expected List widget");
        };
        tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 400.0));
        vr
    };

    // Second layout pass - same constraints
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 400.0));
    }

    // Capture visible_range after second layout
    let visible_range_after_layout2 = {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        let vr = if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            list.visible_range()
        } else {
            panic!("Expected List widget");
        };
        tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 400.0));
        vr
    };

    // Assertion 1: visible_range unchanged across layout passes
    assert_eq!(
        visible_range_before_layout, visible_range_after_layout1,
        "INV-VIRT-SCROLL-4: visible_range must not change from layout pass 1"
    );
    assert_eq!(
        visible_range_after_layout1, visible_range_after_layout2,
        "INV-VIRT-SCROLL-4: visible_range must not change from layout pass 2"
    );

    // Now: reduce available children (simulate slot pool with fewer slots than needed)
    // Remove some item nodes to reduce pool capacity
    for &item_node in item_nodes.iter().skip(4) {
        tree.remove_node(item_node);
    }

    // Third layout pass - with reduced slot pool
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 400.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 400.0));
    }

    // Capture visible_range after layout with reduced slots
    let visible_range_after_reduced_slots = {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        let vr = if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            list.visible_range()
        } else {
            panic!("Expected List widget");
        };
        tree.restore_widget(list_node, list_widget, RectF::new(0.0, 0.0, 200.0, 400.0));
        vr
    };

    // Assertion 2: visible_range STILL unchanged even with reduced slot pool
    // This specifically detects accidental coupling to slot pool / realization capacity
    assert_eq!(
        visible_range_after_layout2, visible_range_after_reduced_slots,
        "INV-VIRT-SCROLL-4: visible_range must not couple to slot pool capacity. \
         Layout with fewer slots should NOT change visible_range."
    );
}
