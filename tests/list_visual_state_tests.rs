// RFC-HAL-114 Stage 3: Visual State Exposure Tests
// Tests for derived per-item visual state from List to ListItem.

use halcyon::widgets::label::Label;
use halcyon::widgets::list::List;
use halcyon::widgets::list_item::ListItem;
use halcyon::widgets::list_state::{ListItemVisualState, SelectionMode};

// ============================================================================
// Visual State Default
// ============================================================================

#[test]
fn test_visual_state_default_is_all_false() {
    let vs = ListItemVisualState::default();
    assert!(!vs.selected);
    assert!(!vs.focused);
    assert!(!vs.disabled);
}

// ============================================================================
// List.item_visual_state() Tests
// ============================================================================

#[test]
fn test_item_visual_state_not_selected_not_focused() {
    let list = List::new(SelectionMode::Single);
    let vs = list.item_visual_state(0);
    assert!(!vs.selected);
    assert!(!vs.focused);
    assert!(!vs.disabled);
}

#[test]
fn test_item_visual_state_selected_shows_selected() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(5);

    // Click item 2 to select it
    list.handle_item_click(2, Default::default());

    let vs0 = list.item_visual_state(0);
    let vs2 = list.item_visual_state(2);
    let vs4 = list.item_visual_state(4);

    assert!(!vs0.selected, "Item 0 should not be selected");
    assert!(vs2.selected, "Item 2 should be selected");
    assert!(!vs4.selected, "Item 4 should not be selected");
}

#[test]
fn test_item_visual_state_multi_selection() {
    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(5);

    // Click item 1, then Ctrl+Click item 3
    list.handle_item_click(1, Default::default());
    list.handle_item_click(
        3,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );

    assert!(list.item_visual_state(1).selected);
    assert!(!list.item_visual_state(2).selected);
    assert!(list.item_visual_state(3).selected);
}

#[test]
fn test_item_visual_state_focused_shows_regardless_of_list_focus() {
    // 7aff691: "Fix focused item always showing outline (removed list_has_focus gate)"
    // The focused item outline is always visible for navigation context,
    // independent of whether the List widget has keyboard focus.
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(5);

    // Click item 2 (this sets focused_index)
    list.handle_item_click(2, Default::default());

    // Focused visual state shows even when list doesn't have widget focus
    let vs = list.item_visual_state(2);
    assert!(
        vs.focused,
        "Item should show focused regardless of list widget focus (7aff691)"
    );

    // Non-focused item should not show focused
    let vs0 = list.item_visual_state(0);
    assert!(!vs0.focused, "Item 0 should not show focused");
}

#[test]
fn test_item_visual_state_focused_true_when_list_has_focus() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(5);

    // Click item 2
    list.handle_item_click(2, Default::default());

    // Simulate list gaining focus (normally done via on_focus)
    // We need to use the Widget trait's on_focus method
    use halcyon::core::widget::Widget;
    list.on_focus(&mut make_event_context());

    let vs2 = list.item_visual_state(2);
    assert!(vs2.focused, "Item 2 should be focused when list has focus");

    let vs0 = list.item_visual_state(0);
    assert!(!vs0.focused, "Item 0 should not be focused");
}

#[test]
fn test_item_visual_state_focused_persists_through_blur() {
    // 7aff691: "Fix focused item always showing outline (removed list_has_focus gate)"
    // The focused item visual state persists through blur because it indicates
    // the navigation cursor position, not keyboard focus.
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(5);

    list.handle_item_click(2, Default::default());

    use halcyon::core::widget::Widget;
    list.on_focus(&mut make_event_context());
    assert!(list.item_visual_state(2).focused);

    // Blur the list
    list.on_blur(&mut make_event_context());

    // Focused visual state persists (7aff691: always shows navigation cursor)
    assert!(
        list.item_visual_state(2).focused,
        "Focused visual state persists through blur (7aff691)"
    );

    // focused_index is preserved
    assert_eq!(list.focused_index(), Some(2));
}

#[test]
fn test_item_visual_state_disabled() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(5);
    list.set_disabled(true);

    let vs0 = list.item_visual_state(0);
    let vs2 = list.item_visual_state(2);

    assert!(vs0.disabled, "All items should be disabled");
    assert!(vs2.disabled, "All items should be disabled");
}

#[test]
fn test_item_visual_state_disabled_list_items_all_disabled() {
    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(10);

    // Select some items first
    list.handle_item_click(3, Default::default());
    list.handle_item_click(
        7,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );

    // Now disable the list
    list.set_disabled(true);

    // All items should report disabled
    for i in 0..10 {
        assert!(
            list.item_visual_state(i).disabled,
            "Item {} should be disabled",
            i
        );
    }
}

#[test]
fn test_item_visual_state_none_mode_never_selected() {
    let mut list = List::new(SelectionMode::None);
    list.set_item_count_for_test(5);

    // Click doesn't select in None mode
    list.handle_item_click(2, Default::default());

    for i in 0..5 {
        assert!(
            !list.item_visual_state(i).selected,
            "Item {} should never be selected in None mode",
            i
        );
    }
}

#[test]
fn test_item_visual_state_updates_immediately_after_action() {
    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(5);

    // Initial state
    assert!(!list.item_visual_state(1).selected);
    assert!(!list.item_visual_state(2).selected);

    // Click item 1
    list.handle_item_click(1, Default::default());
    assert!(
        list.item_visual_state(1).selected,
        "Selection should update immediately"
    );

    // Ctrl+Click item 2
    list.handle_item_click(
        2,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );
    assert!(list.item_visual_state(1).selected);
    assert!(
        list.item_visual_state(2).selected,
        "New selection should update immediately"
    );

    // Click item 3 (clears and selects only 3)
    list.handle_item_click(3, Default::default());
    assert!(
        !list.item_visual_state(1).selected,
        "Old selection should clear immediately"
    );
    assert!(!list.item_visual_state(2).selected);
    assert!(list.item_visual_state(3).selected);
}

#[test]
fn test_item_visual_state_selected_and_focused_combo() {
    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(5);

    use halcyon::core::widget::Widget;
    list.on_focus(&mut make_event_context());

    // Click item 1
    list.handle_item_click(1, Default::default());

    // Ctrl+Click item 3 (add to selection, moves focus)
    list.handle_item_click(
        3,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );

    let vs1 = list.item_visual_state(1);
    let vs3 = list.item_visual_state(3);

    // Item 1: selected but not focused
    assert!(vs1.selected);
    assert!(
        !vs1.focused,
        "Item 1 should not be focused (focus moved to 3)"
    );

    // Item 3: selected and focused
    assert!(vs3.selected);
    assert!(vs3.focused);
}

#[test]
fn test_item_visual_state_not_focused_not_selected() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(5);

    use halcyon::core::widget::Widget;
    list.on_focus(&mut make_event_context());

    // Click item 2 (selects and focuses)
    list.handle_item_click(2, Default::default());

    // Item 0: neither selected nor focused
    let vs0 = list.item_visual_state(0);
    assert!(!vs0.selected);
    assert!(!vs0.focused);

    // Item 2: both selected and focused
    let vs2 = list.item_visual_state(2);
    assert!(vs2.selected);
    assert!(vs2.focused);
}

// ============================================================================
// ListItem Visual State Query Tests
// ============================================================================

#[test]
fn test_listitem_visual_state_default_when_no_provider() {
    let item = ListItem::new(0);
    let vs = item.visual_state();
    assert_eq!(vs, ListItemVisualState::default());
}

#[test]
fn test_listitem_visual_state_from_provider() {
    let item = ListItem::new(2).with_visual_state_provider(|index| ListItemVisualState {
        selected: index == 2,
        focused: index == 2,
        disabled: false,
    });

    let vs = item.visual_state();
    assert!(vs.selected);
    assert!(vs.focused);
    assert!(!vs.disabled);
}

#[test]
fn test_listitem_visual_state_provider_uses_correct_index() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let queried_index = Arc::new(AtomicUsize::new(999));
    let queried_clone = queried_index.clone();

    let item = ListItem::new(7).with_visual_state_provider(move |index| {
        queried_clone.store(index, Ordering::SeqCst);
        ListItemVisualState::default()
    });

    let _ = item.visual_state();
    assert_eq!(
        queried_index.load(Ordering::SeqCst),
        7,
        "Provider should be called with item's index"
    );
}

#[test]
fn test_listitem_visual_state_always_queries_fresh() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    let call_count = Arc::new(AtomicU32::new(0));
    let call_count_clone = call_count.clone();

    let item = ListItem::new(0).with_visual_state_provider(move |_| {
        call_count_clone.fetch_add(1, Ordering::SeqCst);
        ListItemVisualState::default()
    });

    // Query multiple times
    let _ = item.visual_state();
    let _ = item.visual_state();
    let _ = item.visual_state();

    assert_eq!(
        call_count.load(Ordering::SeqCst),
        3,
        "Provider should be called each time (no caching)"
    );
}

#[test]
fn test_listitem_set_visual_state_provider() {
    let mut item = ListItem::new(1);

    // Initially no provider
    assert_eq!(item.visual_state(), ListItemVisualState::default());

    // Set provider
    item.set_visual_state_provider(|_| ListItemVisualState {
        selected: true,
        focused: false,
        disabled: true,
    });

    let vs = item.visual_state();
    assert!(vs.selected);
    assert!(!vs.focused);
    assert!(vs.disabled);
}

// ============================================================================
// Integration: List provides visual state to ListItem
// ============================================================================

#[test]
fn test_integration_list_provides_visual_state_to_item() {
    use std::cell::RefCell;
    use std::rc::Rc;

    // Create list
    let list = Rc::new(RefCell::new(List::new(SelectionMode::Single)));
    list.borrow_mut().set_item_count_for_test(5);
    list.borrow_mut().handle_item_click(2, Default::default());

    // Give list focus
    use halcyon::core::widget::Widget;
    list.borrow_mut().on_focus(&mut make_event_context());

    // Create ListItem with provider that queries the shared list
    let list_clone = list.clone();
    let item = ListItem::new(2)
        .with_visual_state_provider(move |index| list_clone.borrow().item_visual_state(index));

    let vs = item.visual_state();
    assert!(vs.selected, "Item 2 should be selected");
    assert!(vs.focused, "Item 2 should be focused (list has focus)");
    assert!(!vs.disabled);
}

// ============================================================================
// Real Integration: List wires provider to ListItem during layout (Stage 3.1)
// ============================================================================

#[test]
fn test_real_tree_list_wires_visual_state_to_listitems() {
    use halcyon::core::layout::Constraints;
    use halcyon::core::widget::LayoutContext;

    // Create a widget tree
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    // Create List widget
    let list = List::new(SelectionMode::Single);
    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create ListItem children and add them to the tree under list_node
    let item0 = ListItem::new(0);
    let item1 = ListItem::new(1);
    let item2 = ListItem::new(2);

    let item0_node = tree.add_child(list_node, Box::new(item0), None, 0);
    let item1_node = tree.add_child(list_node, Box::new(item1), None, 0);
    let item2_node = tree.add_child(list_node, Box::new(item2), None, 0);

    // Create a text engine for layout
    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Take the list widget, perform layout (which wires providers), then restore
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();

        // Click item 1 to select it (we need to do this before layout to set state)
        if let Some(list) = list_widget.as_any_mut().downcast_mut::<List>() {
            // Set item count first - reducer ignores clicks when item_count == 0
            list.set_item_count_for_test(3);
            list.handle_item_click(1, Default::default());

            // Give the list focus
            use halcyon::core::widget::Widget;
            list.on_focus(&mut make_event_context());
        }

        // Create layout context
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);

        // Perform layout - this wires the visual state providers
        let constraints = Constraints::tight(halcyon::core::math::Size::new(200.0, 400.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);

        // Restore the list widget
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Now query visual state from the ListItem children
    // Take item0, check visual_state, restore
    {
        let (item0_widget, _, _) = tree.take_widget(item0_node).unwrap();
        if let Some(item) = item0_widget.as_any().downcast_ref::<ListItem>() {
            let vs = item.visual_state();
            assert!(!vs.selected, "Item 0 should NOT be selected");
            assert!(!vs.focused, "Item 0 should NOT be focused");
            assert!(!vs.disabled, "Item 0 should NOT be disabled");
        }
        tree.restore_widget(
            item0_node,
            item0_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 24.0),
        );
    }

    // Take item1, check visual_state, restore
    {
        let (item1_widget, _, _) = tree.take_widget(item1_node).unwrap();
        if let Some(item) = item1_widget.as_any().downcast_ref::<ListItem>() {
            let vs = item.visual_state();
            assert!(vs.selected, "Item 1 SHOULD be selected");
            assert!(vs.focused, "Item 1 SHOULD be focused (list has focus)");
            assert!(!vs.disabled, "Item 1 should NOT be disabled");
        }
        tree.restore_widget(
            item1_node,
            item1_widget,
            halcyon::core::math::RectF::new(0.0, 24.0, 200.0, 24.0),
        );
    }

    // Take item2, check visual_state, restore
    {
        let (item2_widget, _, _) = tree.take_widget(item2_node).unwrap();
        if let Some(item) = item2_widget.as_any().downcast_ref::<ListItem>() {
            let vs = item.visual_state();
            assert!(!vs.selected, "Item 2 should NOT be selected");
            assert!(!vs.focused, "Item 2 should NOT be focused");
            assert!(!vs.disabled, "Item 2 should NOT be disabled");
        }
        tree.restore_widget(
            item2_node,
            item2_widget,
            halcyon::core::math::RectF::new(0.0, 48.0, 200.0, 24.0),
        );
    }
}

#[test]
fn test_real_tree_disabled_list_shows_disabled_items() {
    use halcyon::core::layout::Constraints;
    use halcyon::core::widget::LayoutContext;

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_disabled(true);
    let list_node = tree.create_root(Box::new(list), None, 0);

    let item0 = ListItem::new(0);
    let item0_node = tree.add_child(list_node, Box::new(item0), None, 0);

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(halcyon::core::math::Size::new(200.0, 400.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    {
        let (item0_widget, _, _) = tree.take_widget(item0_node).unwrap();
        if let Some(item) = item0_widget.as_any().downcast_ref::<ListItem>() {
            let vs = item.visual_state();
            assert!(vs.disabled, "Item should be disabled when list is disabled");
        }
        tree.restore_widget(
            item0_node,
            item0_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 24.0),
        );
    }
}

// ============================================================================
// Helpers
// ============================================================================

fn make_event_context() -> halcyon::core::widget::EventContext<'static> {
    // For tests that only need on_focus/on_blur which don't use the context,
    // we create a minimal context. We leak the tree to get 'static lifetime.
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));
    // Create a root widget so the tree has valid node IDs
    let root = tree.create_root(Box::new(Label::new("dummy")), None, 0);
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
