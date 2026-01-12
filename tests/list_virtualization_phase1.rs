// RFC-HAL-134 Phase 1: Measurement Substrate Verification Tests
//
// This file mechanically verifies Phase 1 invariants (INV-VIRT-HGT-1 through INV-VIRT-HGT-9).
// These tests prove the measurement substrate is correctly implemented.
//
// Invariants verified:
// - INV-VIRT-HGT-1: Height transitions once from unknown → measured
// - INV-VIRT-HGT-2: Measured heights cached by logical index
// - INV-VIRT-HGT-3: Measurement occurs only during layout (phase separation)
// - INV-VIRT-HGT-4: Unknown heights use deterministic fallback
// - INV-VIRT-HGT-5: Fallback used consistently in all computations
// - INV-VIRT-HGT-6: Fallback immutable after first layout
// - INV-VIRT-HGT-7: Cumulative table is prefix sum of effective heights
// - INV-VIRT-HGT-8: Cumulative table monotonically increasing
// - INV-VIRT-HGT-9: Updates only on measurement or count change

use halcyon::core::layout::Constraints;
use halcyon::core::math::Size;
use halcyon::core::widget::{LayoutContext, Widget};
use halcyon::widgets::list::{List, ListPhase};
use halcyon::widgets::list_item::ListItem;
use halcyon::widgets::list_state::SelectionMode;

// ============================================================================
// INV-VIRT-HGT-6: Fallback Immutable After First Layout
// ============================================================================

/// RFC-HAL-134 Phase 1: Verify fallback_height locks after first layout.
///
/// INV-VIRT-HGT-6: Changing fallback height after first layout is forbidden.
///
/// Test sequence:
/// 1. Create list with fallback_height
/// 2. Run layout (locks fallback)
/// 3. Attempt to change fallback_height
/// 4. Verify debug_assert fires (debug) or value unchanged (release)
#[test]
fn test_inv_virt_hgt_6_fallback_locks_after_layout() {
    use std::panic;

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(10);
    list.set_fallback_height(40.0);
    list.set_viewport_height(400.0);

    let list_node = tree.create_root(Box::new(list), None, 0);

    // Create widgets
    for i in 0..10 {
        let item = ListItem::new(i);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Run layout - this locks fallback_height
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

    // Verify fallback is locked by attempting to change it
    let (mut list_widget, _, _) = tree.take_widget(list_node).unwrap();
    let list = list_widget.as_any_mut().downcast_mut::<List>().unwrap();

    // Capture current fallback
    let fallback_before = list.fallback_height();
    assert_eq!(
        fallback_before, 40.0,
        "Fallback should be 40.0 after layout"
    );

    #[cfg(debug_assertions)]
    {
        // In debug builds, changing fallback after layout triggers debug_assert
        let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            list.set_fallback_height(60.0);
        }));
        assert!(
            result.is_err(),
            "INV-VIRT-HGT-6: debug_assert should fire when changing fallback after first layout"
        );
    }

    #[cfg(not(debug_assertions))]
    {
        // In release builds, we can't prevent the change, but the debug_assert documents the contract
        // This test passes in release mode since the assertion is stripped
        list.set_fallback_height(60.0);
        // Note: In release, the change goes through. The invariant is enforced by debug_assert.
        // The RFC states this is "forbidden" - the debug_assert enforces it in development.
    }

    tree.restore_widget(
        list_node,
        list_widget,
        halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
    );
}

// ============================================================================
// INV-VIRT-HGT-1: Height Transitions Once (No Reversion)
// ============================================================================

/// RFC-HAL-134 Phase 1: Verify measured height cannot revert to fallback.
///
/// INV-VIRT-HGT-1: Once measured, height is immutable until item identity changes.
///
/// Test sequence:
/// 1. Create variable-height list
/// 2. Measure item i (push height update, run layout)
/// 3. Verify measured height stored
/// 4. Attempt to "revert" measurement (push 0.0 or negative height)
/// 5. Verify debug_assert fires (debug) and height unchanged (release)
#[test]
fn test_inv_virt_hgt_1_measured_height_no_reversion() {
    use std::panic;

    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(10);
    list.set_fallback_height(40.0);
    list.set_viewport_height(400.0);

    let list_node = tree.create_root(Box::new(list), None, 0);

    for i in 0..10 {
        let item = ListItem::new(i);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Step 1: Push measured height for item 3
    {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            list.test_push_height_update(3, 75.0); // Measured = 75px
        }
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Run layout to apply measurement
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

    // Verify height was measured
    {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            let heights = list.test_measured_heights();
            assert_eq!(
                heights[3], 75.0,
                "INV-VIRT-HGT-1: Item 3 should be measured at 75.0"
            );
            assert!(
                list.is_item_measured(3),
                "INV-VIRT-HGT-1: Item 3 should be marked as measured"
            );
        }
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Step 2: Attempt to revert measurement (push 0.0)
    {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            list.test_push_height_update(3, 0.0); // Attempt revert
        }
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 400.0),
        );
    }

    // Run layout - should trigger assertion in debug, no-op in release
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
            "INV-VIRT-HGT-1: debug_assert should fire when reverting measured height to 0"
        );
    }

    #[cfg(not(debug_assertions))]
    {
        // In release: layout runs, guard skips the revert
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

        // Verify height was NOT reverted
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            let heights = list.test_measured_heights();
            assert_eq!(
                heights[3], 75.0,
                "INV-VIRT-HGT-1: Measured height must NOT revert to 0. Expected 75.0, got {}",
                heights[3]
            );
            assert!(
                list.is_item_measured(3),
                "INV-VIRT-HGT-1: Item 3 must still be marked as measured"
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
// INV-VIRT-HGT-7 & INV-VIRT-HGT-8: Cumulative Table Verification
// ============================================================================

/// RFC-HAL-134 Phase 1: Verify cumulative_y is prefix sum and monotonic.
///
/// INV-VIRT-HGT-7: Cumulative height table is pure prefix sum of effective heights.
/// INV-VIRT-HGT-8: Cumulative height table is monotonically increasing.
///
/// Test sequence:
/// 1. Create small synthetic list with known heights
/// 2. Measure some items with specific heights
/// 3. Verify cumulative_y[i] == sum(effective_height(0..i))
/// 4. Verify cumulative_y[i] <= cumulative_y[i+1] for all i
///
/// NOTE: This test is IGNORED because RFC-HAL-118A forbids variable-height in List v1.
/// The variable-height infrastructure is dormant scaffolding for future List v2.
/// This test validates dormant functionality.
#[test]
#[ignore = "RFC-HAL-118A: Variable-height forbidden in List v1 - dormant scaffolding test"]
fn test_inv_virt_hgt_7_8_cumulative_prefix_sum_monotonic() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(5);
    list.set_fallback_height(30.0); // Fallback = 30px
    list.set_viewport_height(200.0);

    let list_node = tree.create_root(Box::new(list), None, 0);

    for i in 0..5 {
        let item = ListItem::new(i);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Push measured heights for some items:
    // Index 0: measured = 40px
    // Index 1: unmeasured (fallback = 30px)
    // Index 2: measured = 50px
    // Index 3: unmeasured (fallback = 30px)
    // Index 4: measured = 20px
    {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            list.test_push_height_update(0, 40.0);
            list.test_push_height_update(2, 50.0);
            list.test_push_height_update(4, 20.0);
        }
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 200.0),
        );
    }

    // Run layout to apply measurements
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 200.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 200.0),
        );
    }

    // Verify cumulative_y
    let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
    if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
        let cumulative = list.test_cumulative_y();
        let heights = list.test_measured_heights();

        // Expected effective heights:
        // [0] = 40 (measured)
        // [1] = 30 (fallback)
        // [2] = 50 (measured)
        // [3] = 30 (fallback)
        // [4] = 20 (measured)
        let expected_effective = [40.0, 30.0, 50.0, 30.0, 20.0];

        // Verify measured heights
        assert_eq!(heights[0], 40.0, "Height[0] should be measured");
        assert_eq!(heights[1], 0.0, "Height[1] should be unmeasured (0)");
        assert_eq!(heights[2], 50.0, "Height[2] should be measured");
        assert_eq!(heights[3], 0.0, "Height[3] should be unmeasured (0)");
        assert_eq!(heights[4], 20.0, "Height[4] should be measured");

        // INV-VIRT-HGT-7: Verify prefix sum property
        // cumulative_y[i] = sum(effective_height(0..i))
        let mut expected_sum = 0.0;
        for i in 0..=5 {
            assert!(
                (cumulative[i] - expected_sum).abs() < 0.01,
                "INV-VIRT-HGT-7: cumulative_y[{}] should be {}, got {}",
                i,
                expected_sum,
                cumulative[i]
            );
            if i < 5 {
                expected_sum += expected_effective[i];
            }
        }

        // Expected cumulative values:
        // [0] = 0
        // [1] = 40
        // [2] = 70
        // [3] = 120
        // [4] = 150
        // [5] = 170
        assert!((cumulative[0] - 0.0).abs() < 0.01, "cumulative[0] = 0");
        assert!((cumulative[1] - 40.0).abs() < 0.01, "cumulative[1] = 40");
        assert!((cumulative[2] - 70.0).abs() < 0.01, "cumulative[2] = 70");
        assert!((cumulative[3] - 120.0).abs() < 0.01, "cumulative[3] = 120");
        assert!((cumulative[4] - 150.0).abs() < 0.01, "cumulative[4] = 150");
        assert!((cumulative[5] - 170.0).abs() < 0.01, "cumulative[5] = 170");

        // INV-VIRT-HGT-8: Verify monotonicity
        for i in 1..cumulative.len() {
            assert!(
                cumulative[i] >= cumulative[i - 1],
                "INV-VIRT-HGT-8: cumulative_y must be monotonic. [{}]={} < [{}]={}",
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
        halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 200.0),
    );
}

// ============================================================================
// INV-VIRT-HGT-3: Measurement Only During Layout (Phase Separation)
// ============================================================================

/// RFC-HAL-134 Phase 1: Verify measurement processing guarded by phase.
///
/// INV-VIRT-HGT-3: Height measurement MUST occur only during layout.
///
/// Test sequence:
/// 1. Create list in ScrollCompute phase (default)
/// 2. Push pending height update
/// 3. Attempt to process updates (should fail in ScrollCompute)
/// 4. Transition to LayoutApply
/// 5. Process updates (should succeed)
#[test]
fn test_inv_virt_hgt_3_measurement_phase_guard() {
    use std::panic;

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(10);
    list.set_fallback_height(40.0);
    list.set_viewport_height(200.0);

    // Default phase is ScrollCompute
    assert_eq!(
        list.current_phase(),
        ListPhase::ScrollCompute,
        "Default phase should be ScrollCompute"
    );

    // Push a height update
    list.test_push_height_update(0, 60.0);
    assert_eq!(list.test_pending_height_updates_len(), 1);

    // Attempt to process during ScrollCompute - ILLEGAL
    #[cfg(debug_assertions)]
    {
        let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            list.test_try_process_height_updates();
        }));
        assert!(
            result.is_err(),
            "INV-VIRT-HGT-3: debug_assert should fire for measurement during ScrollCompute"
        );
    }

    #[cfg(not(debug_assertions))]
    {
        let processed = list.test_try_process_height_updates();
        assert!(
            !processed,
            "INV-VIRT-HGT-3: Measurement processing must return false in ScrollCompute"
        );
    }

    // Transition to LayoutApply
    list.test_force_layout_phase();
    assert_eq!(list.current_phase(), ListPhase::LayoutApply);

    // Re-add update (may have been drained or not depending on implementation)
    list.test_push_height_update(1, 70.0);

    // Now processing should succeed
    let processed = list.test_try_process_height_updates();
    assert!(
        processed,
        "INV-VIRT-HGT-3: Measurement processing should work in LayoutApply"
    );

    // Cleanup
    list.test_force_scroll_phase();
}

// ============================================================================
// INV-VIRT-HGT-2 & INV-VIRT-HGT-4: Index-Based Caching and Fallback
// ============================================================================

/// RFC-HAL-134 Phase 1: Verify heights are indexed by logical index and fallback works.
///
/// INV-VIRT-HGT-2: Measured heights MUST be cached by logical index.
/// INV-VIRT-HGT-4: Unknown heights MUST be represented by deterministic fallback.
///
/// Test sequence:
/// 1. Create list with fallback
/// 2. Check unmeasured item uses fallback
/// 3. Measure specific index
/// 4. Verify is_item_measured returns correct values
/// 5. Verify other indices still use fallback
#[test]
fn test_inv_virt_hgt_2_4_index_caching_and_fallback() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(5);
    list.set_fallback_height(25.0);
    list.set_viewport_height(200.0);

    let list_node = tree.create_root(Box::new(list), None, 0);

    for i in 0..5 {
        let item = ListItem::new(i);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Before any measurement, all items use fallback
    {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            for i in 0..5 {
                assert!(
                    !list.is_item_measured(i),
                    "INV-VIRT-HGT-4: Item {} should be unmeasured initially",
                    i
                );
            }
        }
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 200.0),
        );
    }

    // Measure only index 2
    {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            list.test_push_height_update(2, 55.0);
        }
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 200.0),
        );
    }

    // Run layout
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 200.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 200.0),
        );
    }

    // Verify: only index 2 is measured, others use fallback
    let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
    if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
        // INV-VIRT-HGT-2: Height cached by logical index
        assert!(
            !list.is_item_measured(0),
            "INV-VIRT-HGT-2: Index 0 should be unmeasured"
        );
        assert!(
            !list.is_item_measured(1),
            "INV-VIRT-HGT-2: Index 1 should be unmeasured"
        );
        assert!(
            list.is_item_measured(2),
            "INV-VIRT-HGT-2: Index 2 should be measured"
        );
        assert!(
            !list.is_item_measured(3),
            "INV-VIRT-HGT-2: Index 3 should be unmeasured"
        );
        assert!(
            !list.is_item_measured(4),
            "INV-VIRT-HGT-2: Index 4 should be unmeasured"
        );

        let heights = list.test_measured_heights();
        assert_eq!(
            heights[2], 55.0,
            "INV-VIRT-HGT-2: Measured height at index 2 should be 55.0"
        );

        // INV-VIRT-HGT-4: Unmeasured items show 0 in measured_heights (fallback applied elsewhere)
        assert_eq!(
            heights[0], 0.0,
            "INV-VIRT-HGT-4: Unmeasured index 0 has raw height 0 (fallback applied in effective_height)"
        );
    }
    tree.restore_widget(
        list_node,
        list_widget,
        halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 200.0),
    );
}

// ============================================================================
// INV-VIRT-HGT-5: Consistent Fallback Usage
// ============================================================================

/// RFC-HAL-134 Phase 1: Verify fallback is used consistently in cumulative table.
///
/// INV-VIRT-HGT-5: Fallback height MUST be used consistently in all computations.
///
/// Test sequence:
/// 1. Create list with known row height
/// 2. Leave all items unmeasured
/// 3. Run layout
/// 4. Verify cumulative_y uses row height consistently
///
/// NOTE: RFC-HAL-118A enforces uniform row height in List v1.
/// This test now verifies the uniform height behavior.
#[test]
fn test_inv_virt_hgt_5_consistent_fallback_usage() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(4);
    list.set_item_height_for_test(35.0); // RFC-HAL-118A: All items use uniform row height
    list.set_viewport_height(200.0);

    let list_node = tree.create_root(Box::new(list), None, 0);

    for i in 0..4 {
        let item = ListItem::new(i);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // Run layout (no measurements pushed)
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 200.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 200.0),
        );
    }

    // Verify cumulative_y uses row height consistently (RFC-HAL-118A)
    let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
    if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
        let cumulative = list.test_cumulative_y();
        let row_height = list.item_height();

        assert_eq!(row_height, 35.0, "Row height should be 35.0");

        // Expected: cumulative[i] = i * row_height (RFC-HAL-118A: uniform height)
        // [0] = 0, [1] = 35, [2] = 70, [3] = 105, [4] = 140
        for i in 0..=4 {
            let expected = i as f32 * row_height;
            assert!(
                (cumulative[i] - expected).abs() < 0.01,
                "RFC-HAL-118A: cumulative_y[{}] should be {} ({}*{}), got {}",
                i,
                expected,
                i,
                row_height,
                cumulative[i]
            );
        }
    }
    tree.restore_widget(
        list_node,
        list_widget,
        halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 200.0),
    );
}

// ============================================================================
// INV-VIRT-HGT-9: Updates Only on Measurement or Count Change
// ============================================================================

/// RFC-HAL-134 Phase 1: Verify cumulative table stability when no changes occur.
///
/// INV-VIRT-HGT-9: Updates to cumulative table MAY only occur when:
/// - a new height is measured
/// - item count changes
///
/// Test sequence:
/// 1. Create list, run layout, capture cumulative_y
/// 2. Run layout AGAIN with no changes
/// 3. Verify cumulative_y unchanged
#[test]
fn test_inv_virt_hgt_9_cumulative_stable_without_changes() {
    let tree = Box::leak(Box::new(halcyon::core::widget_tree::WidgetTree::new()));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(5);
    list.set_fallback_height(40.0);
    list.set_viewport_height(200.0);

    let list_node = tree.create_root(Box::new(list), None, 0);

    for i in 0..5 {
        let item = ListItem::new(i);
        tree.add_child(list_node, Box::new(item), None, 0);
    }

    let mut text_engine = halcyon::platform::font_manager_text_engine::FontManagerTextEngine::new();
    let theme = halcyon::core::theme::Theme::dark();

    // First layout
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 200.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 200.0),
        );
    }

    // Capture cumulative_y after first layout
    let cumulative_first: Vec<f32>;
    {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        cumulative_first = if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            list.test_cumulative_y().to_vec()
        } else {
            vec![]
        };
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 200.0),
        );
    }

    // Second layout - NO changes
    {
        let (mut list_widget, list_children, _) = tree.take_widget(list_node).unwrap();
        let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
        let constraints = Constraints::tight(Size::new(200.0, 200.0));
        list_widget.pre_layout();
        list_widget.layout(&mut cx, constraints, &list_children);
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 200.0),
        );
    }

    // Capture cumulative_y after second layout
    let cumulative_second: Vec<f32>;
    {
        let (list_widget, _, _) = tree.take_widget(list_node).unwrap();
        cumulative_second = if let Some(list) = list_widget.as_any().downcast_ref::<List>() {
            list.test_cumulative_y().to_vec()
        } else {
            vec![]
        };
        tree.restore_widget(
            list_node,
            list_widget,
            halcyon::core::math::RectF::new(0.0, 0.0, 200.0, 200.0),
        );
    }

    // Verify identical
    assert_eq!(
        cumulative_first, cumulative_second,
        "INV-VIRT-HGT-9: cumulative_y must be identical across layouts with no measurement or count changes"
    );
}
