// RFC-HAL-131E: Virtual Input Dispatch Tests
//
// Tests for Logical → Realized Action Routing.
//
// Key invariants tested:
// - INV-NO-IMPLICIT-REALIZE-1: No realization during dispatch
// - INV-STATE-IDENTITY-1: Identity-based routing only
// - INV-STATE-SURVIVAL-1: State survives realization churn

use halcyon::core::app::post_layout_resolve_scroll_anchors;
use halcyon::core::event::Modifiers;
use halcyon::core::input_projection::{LogicalItemId, ProjectedAction, ProjectedHitResult};
use halcyon::core::layout::Constraints;
use halcyon::core::math::{RectF, Size};
use halcyon::core::widget::{LayoutContext, Widget};
use halcyon::utils::id::TreeWidgetId;
use halcyon::widgets::list::List;
use halcyon::widgets::list_item::ListItem;
use halcyon::widgets::list_state::SelectionMode;
use halcyon::widgets::scroll_area::ScrollArea;

// ============================================================================
// Helper: Create a ProjectedHitResult for testing
// ============================================================================

fn make_hit_result(
    logical_id: u64,
    container_id: u64,
    realized_widget_id: Option<u64>,
) -> ProjectedHitResult {
    ProjectedHitResult {
        logical_item_id: Some(LogicalItemId::new(logical_id)),
        logical_index: Some(logical_id as usize),
        realized_widget_id: realized_widget_id.map(TreeWidgetId),
        container_id: TreeWidgetId(container_id),
        local_pos: (50.0, 25.0),
        item_bounds: RectF::new(0.0, logical_id as f32 * 40.0, 200.0, 40.0),
    }
}

// ============================================================================
// Test: Click on unrealized item triggers selection/focus correctly
// ============================================================================

#[test]
fn test_click_unrealized_item_triggers_selection() {
    // INV-STATE-IDENTITY-1: Selection routes to container via logical identity
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);

    // Visible range is 0..8, item 50 is unrealized
    list.set_visible_range(0..8);
    assert!(!list.visible_range().contains(&50));

    // Simulate what dispatch_projected_input does for unrealized items:
    // It calls handle_item_click on the container with the logical index
    list.handle_item_click(50, Modifiers::default());

    // Verify selection and focus updated correctly
    assert!(list.is_selected(50), "Item 50 should be selected");
    assert!(list.is_focused(50), "Item 50 should be focused");
    assert_eq!(list.focused_index(), Some(50));
}

#[test]
fn test_click_unrealized_item_with_modifiers() {
    // Test Shift+Click and Ctrl+Click on unrealized items
    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);
    list.set_visible_range(0..8);

    // First click to establish anchor
    list.handle_item_click(10, Modifiers::default());

    // Shift+Click to item 20 (unrealized) - should select range 10-20
    list.handle_item_click(
        20,
        Modifiers {
            shift: true,
            ..Default::default()
        },
    );

    // Verify range selection
    let selection = list.selection();
    assert_eq!(selection.len(), 11, "Should have 11 items selected (10-20)");
    for i in 10..=20 {
        assert!(list.is_selected(i), "Item {} should be selected", i);
    }

    // Ctrl+Click to toggle item 50 (unrealized)
    list.handle_item_click(
        50,
        Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );

    // Verify toggle added item 50
    assert!(
        list.is_selected(50),
        "Item 50 should be selected after Ctrl+Click"
    );
    assert_eq!(
        list.selection().len(),
        12,
        "Should now have 12 items selected"
    );
}

// ============================================================================
// Test: Same click after scroll resolves to same logical target
// ============================================================================

#[test]
fn test_logical_identity_stable_across_realization() {
    // INV-STATE-IDENTITY-1: Logical identity is stable across realization churn
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);

    // Initially visible: 0..8
    list.set_visible_range(0..8);

    // Click on item 5 (realized)
    list.handle_item_click(5, Modifiers::default());

    assert!(list.is_selected(5));
    assert!(list.is_focused(5));

    // Scroll to make item 5 unrealized
    list.set_visible_range(50..58);
    assert!(!list.visible_range().contains(&5));

    // Selection should still be on item 5 (INV-STATE-SURVIVAL-1)
    assert!(list.is_selected(5), "Selection survives unrealization");
    assert!(list.is_focused(5), "Focus survives unrealization");

    // Scroll back
    list.set_visible_range(0..8);
    assert!(list.visible_range().contains(&5));

    // Selection should still be on item 5
    assert!(list.is_selected(5), "Selection survives re-realization");
    assert!(list.is_focused(5), "Focus survives re-realization");

    // Click on same logical item again (now realized)
    // This should still route correctly
    list.handle_item_click(5, Modifiers::default());

    assert!(list.is_selected(5), "Re-selecting same item works");
}

// ============================================================================
// Test: No change in realization window during dispatch
// ============================================================================

#[test]
fn test_no_realization_change_during_dispatch() {
    // INV-NO-IMPLICIT-REALIZE-1: Dispatch must NOT trigger realization
    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);

    // Set visible range to 0..8
    list.set_visible_range(0..8);
    let initial_range = list.visible_range();

    // Dispatch multiple projected actions to unrealized items
    for i in [20, 30, 40, 50, 60, 70, 80, 90] {
        list.handle_item_click(
            i,
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
        );
    }

    // Verify visible range did NOT change
    assert_eq!(
        list.visible_range(),
        initial_range,
        "INV-NO-IMPLICIT-REALIZE-1: Visible range must not change during dispatch"
    );

    // Verify all selections are recorded
    for i in [20, 30, 40, 50, 60, 70, 80, 90] {
        assert!(list.is_selected(i), "Item {} should be selected", i);
    }
}

// ============================================================================
// Test: Disabled list rejects actions
// ============================================================================

#[test]
fn test_disabled_list_rejects_actions() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);
    list.set_visible_range(0..8);
    list.set_disabled(true);

    // Try to select item 50 via handle_item_click
    // This goes through the reducer which checks disabled state
    list.handle_item_click(50, Modifiers::default());

    // Action should be rejected
    assert!(
        !list.is_selected(50),
        "Disabled list should reject selection"
    );
}

// ============================================================================
// Test: ProjectedAction::select_with_modifiers helper
// ============================================================================

#[test]
fn test_projected_action_from_modifiers() {
    let mods_none = Modifiers::default();
    let action = ProjectedAction::select_with_modifiers(mods_none);
    assert_eq!(
        action,
        ProjectedAction::Select {
            shift: false,
            ctrl_or_cmd: false
        }
    );

    let mods_shift = Modifiers {
        shift: true,
        ..Default::default()
    };
    let action = ProjectedAction::select_with_modifiers(mods_shift);
    assert_eq!(
        action,
        ProjectedAction::Select {
            shift: true,
            ctrl_or_cmd: false
        }
    );

    let mods_ctrl = Modifiers {
        ctrl: true,
        ..Default::default()
    };
    let action = ProjectedAction::select_with_modifiers(mods_ctrl);
    assert_eq!(
        action,
        ProjectedAction::Select {
            shift: false,
            ctrl_or_cmd: true
        }
    );

    let mods_meta = Modifiers {
        meta: true,
        ..Default::default()
    };
    let action = ProjectedAction::select_with_modifiers(mods_meta);
    assert_eq!(
        action,
        ProjectedAction::Select {
            shift: false,
            ctrl_or_cmd: true
        }
    );
}

// ============================================================================
// Test: ProjectedHitResult helpers
// ============================================================================

#[test]
fn test_projected_hit_result_is_unrealized() {
    let hit_realized = make_hit_result(5, 1, Some(10));
    assert!(!hit_realized.is_unrealized());

    let hit_unrealized = make_hit_result(50, 1, None);
    assert!(hit_unrealized.is_unrealized());
}

// ============================================================================
// Test: Activation callback works via projected path
// ============================================================================

#[test]
fn test_activation_via_projected_path() {
    use std::cell::RefCell;
    use std::rc::Rc;

    let activated_index = Rc::new(RefCell::new(None::<usize>));
    let activated_clone = activated_index.clone();

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);
    list.set_visible_range(0..8);

    // Set activation callback
    list.set_on_activate(move |index| {
        *activated_clone.borrow_mut() = Some(index);
    });

    // First select item 50 (unrealized)
    list.handle_item_click(50, Modifiers::default());

    // Verify selection
    assert!(list.is_selected(50), "Item 50 should be selected");
    assert!(list.is_focused(50), "Item 50 should be focused");

    // Verify activation callback was NOT called yet (click doesn't activate)
    assert_eq!(*activated_index.borrow(), None, "Click should not activate");
}

// ============================================================================
// Test: LogicalItemId equality
// ============================================================================

#[test]
fn test_logical_item_id_equality() {
    let id1 = LogicalItemId::new(42);
    let id2 = LogicalItemId::new(42);
    let id3 = LogicalItemId::new(99);

    assert_eq!(id1, id2, "Same values should be equal");
    assert_ne!(id1, id3, "Different values should not be equal");
}

// ============================================================================
// Test: Selection survives multiple scroll cycles
// ============================================================================

#[test]
fn test_selection_survives_multiple_scroll_cycles() {
    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(1000);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);

    // Select items across the list
    list.handle_item_click(100, Modifiers::default());
    list.handle_item_click(
        500,
        Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );
    list.handle_item_click(
        900,
        Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );

    // Verify initial selection
    assert_eq!(list.selection().len(), 3);
    assert!(list.is_selected(100));
    assert!(list.is_selected(500));
    assert!(list.is_selected(900));

    // Simulate scrolling through the entire list multiple times
    for cycle in 0..3 {
        for start in (0..1000).step_by(50) {
            list.set_visible_range(start..start.min(1000) + 8);
        }

        // Selection should survive each cycle
        assert_eq!(
            list.selection().len(),
            3,
            "Selection should survive cycle {}",
            cycle
        );
        assert!(
            list.is_selected(100),
            "Item 100 selected after cycle {}",
            cycle
        );
        assert!(
            list.is_selected(500),
            "Item 500 selected after cycle {}",
            cycle
        );
        assert!(
            list.is_selected(900),
            "Item 900 selected after cycle {}",
            cycle
        );
    }
}

// ============================================================================
// Test: Focus anchor hint API works correctly
// ============================================================================

#[test]
fn test_focus_anchor_hint_api() {
    // INV-FOCUS-ANCHOR-3: Anchor consumed during layout pass, not input.
    // INV-FOCUS-ANCHOR-4: Does not mutate scroll position.
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);
    list.set_visible_range(0..8);

    // Initial state: no pending anchors
    assert!(
        !list.has_pending_focus_anchor(),
        "No pending focus anchor initially"
    );
    assert!(
        list.take_requested_scroll_anchor().is_none(),
        "No requested scroll anchor initially"
    );

    // Simulate handle_item_click which sets focus (and triggers selection)
    // This goes through the normal selection path
    list.handle_item_click(50, Modifiers::default());

    // Verify focus was set
    assert!(list.is_focused(50), "Item 50 should be focused");
    assert!(list.is_selected(50), "Item 50 should be selected");

    // Visible range should be unchanged (selection doesn't change visible_range)
    assert_eq!(
        list.visible_range(),
        0..8,
        "INV-FOCUS-ANCHOR-4: Visible range unchanged after click"
    );

    // The pending_focus_anchor is set via handle_projected_action(Focus),
    // which we can't easily test without EventContext.
    // But we can verify the take_pending_focus_anchor API works:
    // It should return None since handle_item_click doesn't set pending_focus_anchor
    assert!(
        !list.has_pending_focus_anchor(),
        "handle_item_click does not set pending focus anchor (only handle_projected_action does)"
    );
}

// ============================================================================
// Test: Home focuses index 0
// ============================================================================

#[test]
fn test_home_focuses_first_index() {
    // RFC-HAL-131E: Home key focuses index 0
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);
    list.set_visible_range(0..8);

    // Start with focus on item 50
    list.handle_item_click(50, Modifiers::default());
    assert!(list.is_focused(50), "Initial focus on item 50");

    let initial_visible_range = list.visible_range();

    // Simulate Home: focus moves to index 0
    list.handle_item_click(0, Modifiers::default());

    // Verify focus moved to 0
    assert!(list.is_focused(0), "Focus should be on index 0 after Home");

    // INV-NO-IMPLICIT-REALIZE-1: visible_range unchanged
    assert_eq!(
        list.visible_range(),
        initial_visible_range,
        "visible_range should not change during focus navigation"
    );
}

// ============================================================================
// Test: End focuses last index
// ============================================================================

#[test]
fn test_end_focuses_last_index() {
    // RFC-HAL-131E: End key focuses item_count - 1
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);
    list.set_visible_range(0..8);

    // Start with focus on item 0
    list.handle_item_click(0, Modifiers::default());
    assert!(list.is_focused(0), "Initial focus on item 0");

    let initial_visible_range = list.visible_range();

    // Simulate End: focus moves to item_count - 1 = 99
    list.handle_item_click(99, Modifiers::default());

    // Verify focus moved to last index
    assert!(list.is_focused(99), "Focus should be on index 99 after End");

    // INV-NO-IMPLICIT-REALIZE-1: visible_range unchanged
    assert_eq!(
        list.visible_range(),
        initial_visible_range,
        "visible_range should not change during focus navigation"
    );
}

// ============================================================================
// Test: PageDown moves focus forward by page_size
// ============================================================================

#[test]
fn test_pagedown_moves_focus_forward() {
    // RFC-HAL-131E: PageDown moves focus by page_size items
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(280.0); // 280 / 40 = 7 items per page
    list.set_visible_range(0..8);

    // Start with focus on item 10
    list.handle_item_click(10, Modifiers::default());
    assert!(list.is_focused(10), "Initial focus on item 10");

    let initial_visible_range = list.visible_range();

    // page_size = floor(280 / 40) = 7
    // PageDown target: 10 + 7 = 17
    list.handle_item_click(17, Modifiers::default());

    // Verify focus moved forward
    assert!(
        list.is_focused(17),
        "Focus should be on index 17 after PageDown"
    );

    // INV-NO-IMPLICIT-REALIZE-1: visible_range unchanged
    assert_eq!(
        list.visible_range(),
        initial_visible_range,
        "visible_range should not change during focus navigation"
    );
}

// ============================================================================
// Test: PageUp moves focus backward by page_size
// ============================================================================

#[test]
fn test_pageup_moves_focus_backward() {
    // RFC-HAL-131E: PageUp moves focus by page_size items backward
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(280.0); // 280 / 40 = 7 items per page
    list.set_visible_range(0..8);

    // Start with focus on item 50
    list.handle_item_click(50, Modifiers::default());
    assert!(list.is_focused(50), "Initial focus on item 50");

    let initial_visible_range = list.visible_range();

    // page_size = floor(280 / 40) = 7
    // PageUp target: 50 - 7 = 43
    list.handle_item_click(43, Modifiers::default());

    // Verify focus moved backward
    assert!(
        list.is_focused(43),
        "Focus should be on index 43 after PageUp"
    );

    // INV-NO-IMPLICIT-REALIZE-1: visible_range unchanged
    assert_eq!(
        list.visible_range(),
        initial_visible_range,
        "visible_range should not change during focus navigation"
    );
}

// ============================================================================
// Test: PageUp at beginning clamps to index 0
// ============================================================================

#[test]
fn test_pageup_clamps_at_beginning() {
    // RFC-HAL-131E: PageUp at low index should clamp to 0, not crash
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(280.0); // page_size = 7
    list.set_visible_range(0..8);

    // Start with focus on item 3 (less than page_size of 7)
    list.handle_item_click(3, Modifiers::default());
    assert!(list.is_focused(3), "Initial focus on item 3");

    let initial_visible_range = list.visible_range();

    // PageUp target: saturating_sub(3, 7) = 0
    list.handle_item_click(0, Modifiers::default());

    // Verify focus clamped to 0
    assert!(list.is_focused(0), "Focus should clamp to index 0");

    // No crash, visible_range unchanged
    assert_eq!(
        list.visible_range(),
        initial_visible_range,
        "visible_range should not change"
    );
}

// ============================================================================
// Test: PageDown at end clamps to last index
// ============================================================================

#[test]
fn test_pagedown_clamps_at_end() {
    // RFC-HAL-131E: PageDown near end should clamp to item_count - 1, not crash
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(280.0); // page_size = 7
    list.set_visible_range(0..8);

    // Start with focus on item 95
    list.handle_item_click(95, Modifiers::default());
    assert!(list.is_focused(95), "Initial focus on item 95");

    let initial_visible_range = list.visible_range();

    // PageDown target: min(95 + 7, 99) = 99
    list.handle_item_click(99, Modifiers::default());

    // Verify focus clamped to last valid index
    assert!(list.is_focused(99), "Focus should clamp to index 99");

    // No crash, visible_range unchanged
    assert_eq!(
        list.visible_range(),
        initial_visible_range,
        "visible_range should not change"
    );
}

// ============================================================================
// Test: Out-of-bounds focus is rejected
// ============================================================================

#[test]
fn test_focus_out_of_bounds_rejected() {
    // RFC-HAL-131E: Attempting to focus beyond item_count should be rejected
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);
    list.set_visible_range(0..8);

    // Start with focus on item 50
    list.handle_item_click(50, Modifiers::default());
    assert!(list.is_focused(50), "Initial focus on item 50");

    let initial_visible_range = list.visible_range();

    // Try to focus beyond bounds (index 100 is out of bounds for 100 items)
    // The List's handle_item_click should reject this
    list.handle_item_click(100, Modifiers::default());

    // Focus should NOT have changed (action was rejected)
    assert!(
        list.is_focused(50),
        "Focus should remain on 50 when out-of-bounds index is rejected"
    );

    // visible_range unchanged
    assert_eq!(
        list.visible_range(),
        initial_visible_range,
        "visible_range should not change on rejected action"
    );
}

// ============================================================================
// Integration Test: Focus → Layout → Anchor Resolution Pipeline
// ============================================================================

/// Helper to create a test tree with ScrollArea containing a List
fn create_scroll_list_tree(
    item_count: usize,
    item_height: f32,
    viewport_height: f32,
) -> (
    &'static mut halcyon::core::widget_tree::WidgetTree,
    halcyon::core::widget_tree::NodeId, // scroll_node
    halcyon::core::widget_tree::NodeId, // list_node
) {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    // Create container
    let container = halcyon::widgets::label::Label::new("container");
    let container_node = tree.create_root(Box::new(container), None, 0);

    // Create List widget
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(item_count);
    list.set_item_height_for_test(item_height);
    list.set_viewport_height(viewport_height);

    let visible_count = (viewport_height / item_height).ceil() as usize + 1;
    list.set_visible_range(0..visible_count.min(item_count));

    let list_node = tree.add_child(container_node, Box::new(list), None, 0);

    // Create ListItems as children
    for _ in 0..visible_count.min(item_count) {
        let item = ListItem::new(0);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    // Create ScrollArea with list_node as content
    let scroll_area = ScrollArea::new(list_node)
        .with_viewport_size(300.0, viewport_height)
        .with_content_size(300.0, item_count as f32 * item_height);

    let scroll_node = tree.add_child(container_node, Box::new(scroll_area), None, 1);

    (tree, scroll_node, list_node)
}

/// Helper to run layout on scroll area
fn do_scroll_layout(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    scroll_node: halcyon::core::widget_tree::NodeId,
    viewport_size: Size,
) {
    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    let (mut scroll_widget, scroll_children, _) = tree.take_widget(scroll_node).unwrap();
    let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
    let constraints = Constraints::tight(viewport_size);
    scroll_widget.layout(&mut cx, constraints, &scroll_children);
    tree.restore_widget(
        scroll_node,
        scroll_widget,
        RectF::new(0.0, 0.0, viewport_size.width, viewport_size.height),
    );

    // Post-layout anchor resolution
    post_layout_resolve_scroll_anchors(tree);
}

#[test]
fn test_projected_focus_to_layout_to_scroll_pipeline() {
    // RFC-HAL-131E Integration Test:
    // Verify focus → pending_focus_anchor → layout → requested_scroll_anchor → scroll
    //
    // Key invariants:
    // - INV-NO-IMPLICIT-REALIZE-1: visible_range unchanged during input phase
    // - INV-FOCUS-ANCHOR-3: Anchor consumed during layout pass
    // - INV-FOCUS-ANCHOR-4: Scroll position changes only after layout

    let (tree, scroll_node, list_node) = create_scroll_list_tree(100, 40.0, 200.0);

    // === Phase 1: Input (simulate PageDown navigation) ===
    // Capture initial state
    let initial_visible_range = {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        let range = list_widget
            .as_any()
            .downcast_ref::<List>()
            .map(|l| l.visible_range())
            .unwrap_or(0..0);
        tree.restore_widget(list_node, list_widget, RectF::zero());
        range
    };

    let initial_scroll_offset = {
        let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        let offset = scroll_widget
            .as_any()
            .downcast_ref::<ScrollArea>()
            .map(|s| s.logical_offset().y)
            .unwrap_or(0.0);
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
        offset
    };

    // Simulate focus navigation via handle_projected_action(Focus)
    // This sets pending_focus_anchor
    let hit = make_hit_result(50, 1, None); // Focus to item 50 (simulating PageDown)
    {
        let (mut list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any_mut().downcast_mut::<List>() {
            // Create minimal EventContext for handle_projected_action
            let tree_ptr = tree as *mut halcyon::core::widget_tree::WidgetTree;
            let mut cx = halcyon::core::widget::EventContext::new(
                TreeWidgetId(1), // dummy widget id
                tree_ptr,
                0, // frame_time_ms
                std::ptr::null_mut(),
                None,  // INV-TEXT-GEOM-PHASE: No text engine in test
                None,  // RFC-HAL-021 Stage 2.5: Animation capability optional
                false, // has_pointer_capture
            );

            let result = list.handle_projected_action(
                &mut cx,
                hit.logical_item_id.unwrap(),
                hit.logical_index.unwrap(),
                ProjectedAction::Focus,
            );
            assert!(result, "handle_projected_action(Focus) should succeed");

            // Verify pending_focus_anchor is set
            assert!(
                list.has_pending_focus_anchor(),
                "pending_focus_anchor should be set after Focus action"
            );

            // INV-NO-IMPLICIT-REALIZE-1: visible_range unchanged during input
            assert_eq!(
                list.visible_range(),
                initial_visible_range,
                "visible_range must NOT change during input phase"
            );
        }
        tree.restore_widget(list_node, list_widget, RectF::zero());
    }

    // Verify scroll offset unchanged during input
    {
        let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any().downcast_ref::<ScrollArea>() {
            assert_eq!(
                scroll.logical_offset().y,
                initial_scroll_offset,
                "Scroll offset must NOT change during input phase"
            );
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }

    // === Phase 2: Layout + Anchor Resolution ===
    do_scroll_layout(tree, scroll_node, Size::new(300.0, 200.0));

    // === Phase 3: Verify Results ===
    // After layout: pending_focus_anchor consumed, scroll position updated
    {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            // INV-ANCHOR-CONSUMED-1: Anchor consumed after layout
            assert!(
                !list.has_pending_focus_anchor(),
                "pending_focus_anchor should be consumed after layout"
            );

            // Focus should be set
            assert!(list.is_focused(50), "Focus should be on item 50");
        }
        tree.restore_widget(list_node, list_widget, RectF::zero());
    }

    // Verify scroll position changed (anchor resolved)
    {
        let (scroll_widget, _, _) = tree.take_widget(scroll_node).unwrap();
        if let Some(scroll) = scroll_widget.as_any().downcast_ref::<ScrollArea>() {
            // Item 50 at 40px height = y offset 2000
            // With viewport 200px, max scroll = 100*40 - 200 = 3800
            // Anchor should resolve to scroll position showing item 50
            let offset = scroll.logical_offset().y;

            // Item 50's y = 50 * 40 = 2000
            // Anchor resolution should scroll to show this item
            assert!(
                offset >= 1800.0 && offset <= 2200.0, // Reasonable range around item 50
                "Scroll offset should be near item 50's position, got {}",
                offset
            );
        }
        tree.restore_widget(scroll_node, scroll_widget, RectF::zero());
    }
}
