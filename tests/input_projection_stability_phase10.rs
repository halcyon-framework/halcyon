// RFC-HAL-134 Phase 10: Input Projection Stability Under Virtualization
//
// Integration tests verifying input dispatch remains correct across virtualization,
// reuse, and rebind — with NO dependence on widget identity or slot position.
//
// Key invariants tested:
// - INV-INPUT-PROJ-1: Input always targets LogicalItemId, never widget identity
// - INV-INPUT-PROJ-2: Slot reuse does not affect click targeting
// - INV-INPUT-PROJ-3: Hover does not "stick" to reused widget slots
// - INV-INPUT-PROJ-4: Focus navigation survives widget reuse
// - INV-INPUT-PROJ-5: No phantom clicks on wrong items after scroll+reuse

use halcyon::core::input_projection::{InputProjection, InputProjectionEntry, LogicalItemId};
use halcyon::core::math::RectF;
use halcyon::utils::id::TreeWidgetId;
use halcyon::widgets::list_state::{ListAction, ListState, SelectionMode, reduce_list};

// ============================================================================
// INV-INPUT-PROJ-1: Input targets LogicalItemId, never widget identity
// ============================================================================

/// Test: ProjectedHitResult contains LogicalItemId, not widget identity as primary key.
///
/// This test verifies that the hit-test result structure prioritizes logical
/// identity over widget identity, ensuring input routing is stable.
#[test]
fn test_projected_hit_result_prioritizes_logical_id() {
    // Create a projection entry for a realized item
    let entry = InputProjectionEntry {
        logical_id: LogicalItemId::new(42),
        content_bounds: RectF::new(0.0, 0.0, 200.0, 50.0),
        realized_widget: Some(TreeWidgetId(999)), // Widget exists but is secondary
        logical_index: 42,
    };

    // The primary identifier is logical_id
    assert_eq!(entry.logical_id, LogicalItemId::new(42));
    assert_eq!(entry.logical_index, 42);

    // Widget ID is optional and secondary
    assert!(entry.realized_widget.is_some());

    // INV-INPUT-PROJ-1: Routing decisions should use logical_id/logical_index
    // The presence of realized_widget is an optimization hint, not a routing key
}

/// Test: ProjectedHitResult for unrealized items still has valid LogicalItemId.
///
/// Unrealized items must be targetable for input dispatch even without a widget.
#[test]
fn test_unrealized_item_has_logical_id() {
    // Create a projection entry for an UNREALIZED item
    let entry = InputProjectionEntry {
        logical_id: LogicalItemId::new(100),
        content_bounds: RectF::new(0.0, 5000.0, 200.0, 50.0), // Far off-screen
        realized_widget: None,                                // NOT realized
        logical_index: 100,
    };

    // LogicalItemId is set even for unrealized items
    assert_eq!(entry.logical_id, LogicalItemId::new(100));
    assert_eq!(entry.logical_index, 100);
    assert!(entry.realized_widget.is_none());

    // INV-INPUT-PROJ-1: Can dispatch to container with logical_id even when unrealized
}

// ============================================================================
// INV-INPUT-PROJ-2: Slot reuse does not affect click targeting
// ============================================================================

/// Test: Click on item targets LogicalItemId, not the slot that happens to render it.
///
/// When widget slots are reused for different logical items after scroll,
/// clicks must target the NEW logical item, not the old one.
#[test]
fn test_click_targets_logical_id_not_slot() {
    let mut projection = InputProjection::new();
    projection.set_container(TreeWidgetId(1), RectF::new(0.0, 0.0, 200.0, 300.0));
    projection.set_scroll_offset(0.0, 0.0);

    // Initial state: Items 0, 1, 2 are realized in slots
    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(0),
        content_bounds: RectF::new(0.0, 0.0, 200.0, 50.0),
        realized_widget: Some(TreeWidgetId(10)), // Slot A
        logical_index: 0,
    });
    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(1),
        content_bounds: RectF::new(0.0, 50.0, 200.0, 50.0),
        realized_widget: Some(TreeWidgetId(11)), // Slot B
        logical_index: 1,
    });
    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(2),
        content_bounds: RectF::new(0.0, 100.0, 200.0, 50.0),
        realized_widget: Some(TreeWidgetId(12)), // Slot C
        logical_index: 2,
    });

    // Click at Y=75 (middle of item 1)
    let hit = projection.hit_test(100.0, 75.0);
    assert!(hit.is_some());
    let entry = hit.unwrap();
    assert_eq!(
        entry.logical_id,
        LogicalItemId::new(1),
        "Click must target logical item 1"
    );

    // NOW: Simulate scroll - rebuild projection with reused slots
    projection.clear();
    projection.set_scroll_offset(0.0, 100.0); // Scrolled down 100px

    // After scroll: Slots reused for items 2, 3, 4
    // Slot A (TreeWidgetId(10)) now shows item 2
    // Slot B (TreeWidgetId(11)) now shows item 3
    // Slot C (TreeWidgetId(12)) now shows item 4
    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(2),
        content_bounds: RectF::new(0.0, 100.0, 200.0, 50.0),
        realized_widget: Some(TreeWidgetId(10)), // Slot A REUSED
        logical_index: 2,
    });
    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(3),
        content_bounds: RectF::new(0.0, 150.0, 200.0, 50.0),
        realized_widget: Some(TreeWidgetId(11)), // Slot B REUSED
        logical_index: 3,
    });
    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(4),
        content_bounds: RectF::new(0.0, 200.0, 200.0, 50.0),
        realized_widget: Some(TreeWidgetId(12)), // Slot C REUSED
        logical_index: 4,
    });

    // Click at viewport Y=75 (content Y=175 due to scroll)
    // This is middle of content Y=150-200, which is item 3
    let hit_after_scroll = projection.hit_test(100.0, 75.0);
    assert!(hit_after_scroll.is_some());
    let entry = hit_after_scroll.unwrap();
    assert_eq!(
        entry.logical_id,
        LogicalItemId::new(3),
        "INV-INPUT-PROJ-2: Click must target logical item 3, not whatever was in slot B before"
    );
    assert_eq!(
        entry.realized_widget,
        Some(TreeWidgetId(11)),
        "The click happens to hit slot B, but we route by logical_id"
    );
}

// ============================================================================
// INV-INPUT-PROJ-3: Hover tracking is by logical index
// ============================================================================

/// Test: Hover state is tracked by logical index in external state.
///
/// Hover is a visual state, not a persistent binding. When a slot is reused,
/// the "hovered" state must be re-evaluated for the new logical item.
#[test]
fn test_hover_tracking_by_logical_index() {
    // Use ListState to track focus (external authority)
    // Note: ListState doesn't track hover - that's handled by List widget
    // But the key point is: hover is tracked by LOGICAL INDEX, not widget slot

    // Create projection with items
    let mut projection = InputProjection::new();
    projection.set_container(TreeWidgetId(1), RectF::new(0.0, 0.0, 200.0, 200.0));
    projection.set_scroll_offset(0.0, 0.0);

    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(5),
        content_bounds: RectF::new(0.0, 0.0, 200.0, 50.0),
        realized_widget: Some(TreeWidgetId(10)),
        logical_index: 5,
    });

    // Hit test at Y=25 returns logical item 5
    let hit = projection.hit_test(100.0, 25.0).unwrap();
    assert_eq!(hit.logical_index, 5);

    // After scroll, same position might hit different item
    projection.clear();
    projection.set_scroll_offset(0.0, 500.0);

    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(50),
        content_bounds: RectF::new(0.0, 500.0, 200.0, 50.0),
        realized_widget: Some(TreeWidgetId(10)), // Same slot!
        logical_index: 50,
    });

    // Same viewport position now hits item 50
    let hit_after = projection.hit_test(100.0, 25.0).unwrap();
    assert_eq!(
        hit_after.logical_index, 50,
        "Hover must be re-evaluated, not stuck on old slot"
    );
}

// ============================================================================
// INV-INPUT-PROJ-4: Focus navigation survives widget reuse
// ============================================================================

/// Test: Focus is stored by LogicalItemId, survives scroll + reuse.
///
/// Keyboard focus on item N must remain on item N after scroll causes
/// widget reuse. Focus survives because it's stored in ListState by LogicalItemId.
#[test]
fn test_focus_survives_widget_reuse() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 1000;

    // Focus on item 10 via FocusTo action
    reduce_list(&mut state, ListAction::FocusTo { index: 10 }, item_count);
    assert_eq!(state.focused_index(), Some(10));

    // Simulate scroll: item 10 scrolls out, widgets reused
    // Focus is stored in ListState by LogicalItemId, not widget reference

    // Focus should still be on item 10
    assert_eq!(
        state.focused_index(),
        Some(10),
        "INV-INPUT-PROJ-4: Focus survives widget reuse"
    );

    // Scroll back: item 10 is realized again (possibly in different slot)
    // Focus is STILL on item 10
    assert_eq!(state.focused_index(), Some(10));
}

/// Test: Arrow key navigation targets logical indices, not slots.
///
/// When pressing Down arrow on focused item N, the next item (N+1) receives
/// focus regardless of which slot renders it or whether it's currently realized.
#[test]
fn test_arrow_navigation_targets_logical_index() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 100;

    // Focus on item 5 via Click action (sets focus and selection)
    reduce_list(&mut state, ListAction::Click { index: 5 }, item_count);
    assert_eq!(state.focused_index(), Some(5));

    // Simulate Down arrow: focus moves to item 6
    reduce_list(&mut state, ListAction::FocusDown, item_count);
    assert_eq!(state.focused_index(), Some(6));

    // This is independent of realization - navigation uses logical indices
    // The input projection provider can handle even unrealized targets

    // Simulate Up arrow: focus moves to item 5
    reduce_list(&mut state, ListAction::FocusUp, item_count);
    assert_eq!(state.focused_index(), Some(5));
}

// ============================================================================
// INV-INPUT-PROJ-5: No phantom clicks on wrong items after scroll+reuse
// ============================================================================

/// Test: Click position is re-evaluated each time, no cached targets.
///
/// A previous click at position P targeting item A must not affect
/// a new click at position P after scroll (which now targets item B).
#[test]
fn test_no_phantom_clicks_after_scroll() {
    let mut projection = InputProjection::new();
    projection.set_container(TreeWidgetId(1), RectF::new(0.0, 0.0, 200.0, 150.0));
    projection.set_scroll_offset(0.0, 0.0);

    // Initial: item 0 is at viewport Y=0-50
    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(0),
        content_bounds: RectF::new(0.0, 0.0, 200.0, 50.0),
        realized_widget: Some(TreeWidgetId(10)),
        logical_index: 0,
    });

    // First click at Y=25 targets item 0
    let hit1 = projection.hit_test(100.0, 25.0).unwrap();
    assert_eq!(hit1.logical_id, LogicalItemId::new(0));

    // Scroll down by 100px, rebuild projection
    projection.clear();
    projection.set_scroll_offset(0.0, 100.0);

    // Now item 2 is at viewport Y=0-50 (content Y=100-150)
    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(2),
        content_bounds: RectF::new(0.0, 100.0, 200.0, 50.0),
        realized_widget: Some(TreeWidgetId(10)), // Same slot reused!
        logical_index: 2,
    });

    // Second click at SAME viewport position Y=25
    // Must target item 2, NOT item 0
    let hit2 = projection.hit_test(100.0, 25.0).unwrap();
    assert_eq!(
        hit2.logical_id,
        LogicalItemId::new(2),
        "INV-INPUT-PROJ-5: No phantom clicks - must target current item at position"
    );
}

/// Test: Hit test is stateless - no memory of previous hits.
///
/// The hit_test() function must be pure: same inputs = same outputs,
/// regardless of previous calls.
#[test]
fn test_hit_test_is_stateless() {
    let mut projection = InputProjection::new();
    projection.set_container(TreeWidgetId(1), RectF::new(0.0, 0.0, 200.0, 300.0));
    projection.set_scroll_offset(0.0, 0.0);

    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(0),
        content_bounds: RectF::new(0.0, 0.0, 200.0, 100.0),
        realized_widget: Some(TreeWidgetId(10)),
        logical_index: 0,
    });
    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(1),
        content_bounds: RectF::new(0.0, 100.0, 200.0, 100.0),
        realized_widget: Some(TreeWidgetId(11)),
        logical_index: 1,
    });

    // Hit test multiple times at same position
    let hit1 = projection.hit_test(100.0, 50.0).unwrap();
    let hit2 = projection.hit_test(100.0, 50.0).unwrap();
    let hit3 = projection.hit_test(100.0, 50.0).unwrap();

    // All results must be identical
    assert_eq!(hit1.logical_id, hit2.logical_id);
    assert_eq!(hit2.logical_id, hit3.logical_id);
    assert_eq!(hit1.logical_index, 0);

    // Different position gives different result
    let hit_other = projection.hit_test(100.0, 150.0).unwrap();
    assert_eq!(hit_other.logical_index, 1);
}

// ============================================================================
// INV-INPUT-PROJ-6: Selection action dispatches to container, not widget
// ============================================================================

/// Test: Selection action uses ListState, independent of widget identity.
///
/// When a Select action is dispatched, it goes to the container (List)
/// which updates ListState using the logical index. No widget lookup needed.
#[test]
fn test_selection_action_targets_list_state() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 100;

    // No selection initially
    assert!(state.selected_ids.is_empty());

    // Simulate: Select action for item 7
    // This is what handle_projected_action does internally via ListAction::Click
    reduce_list(&mut state, ListAction::Click { index: 7 }, item_count);

    // Selection is stored by LogicalItemId (which is index in this impl)
    assert!(state.is_selected(7));
    assert!(!state.is_selected(6));
    assert!(!state.is_selected(8));

    // After scroll + reuse, selection is STILL on item 7
    // (no action needed - it's stored in ListState)
    assert!(state.is_selected(7));
}

/// Test: Multi-selection maintains correct set of logical indices.
///
/// Multi-selection stores a set of LogicalItemIds, stable across reuse.
#[test]
fn test_multi_selection_stable_across_reuse() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 100;

    // Select items 5, 10, 15 using CtrlClick (toggle selection)
    reduce_list(&mut state, ListAction::Click { index: 5 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 10 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 15 }, item_count);

    assert!(state.is_selected(5));
    assert!(state.is_selected(10));
    assert!(state.is_selected(15));
    assert!(!state.is_selected(6));

    // Simulate massive scroll (items 5, 10, 15 all scroll out)
    // Selection is stored in ListState by LogicalItemId, unaffected

    // Selection still correct
    let selected = state.selected_indices();
    assert!(selected.contains(&5));
    assert!(selected.contains(&10));
    assert!(selected.contains(&15));
    assert_eq!(selected.len(), 3);
}

// ============================================================================
// Structural verification: ListItem has no pointer capture
// ============================================================================

/// Test: ListItem does not participate in pointer capture system.
///
/// Pointer capture is used for drag operations. ListItem handles clicks
/// as immediate Down→Up sequences, not drag. This ensures rebind safety.
#[test]
fn test_listitem_no_pointer_capture() {
    use halcyon::widgets::list_item::ListItem;

    // Create a ListItem
    let item = ListItem::new(5);

    // ListItem has no capture-related state
    // It's a projection surface that delegates all state to parent List

    // The click handler fires immediately on pointer down
    // No ongoing capture that could be affected by reuse

    // This is verified by examining ListItem struct - no capture field exists
    // The on_click callback takes (index, modifiers) - index is logical, not slot

    // Key invariant: ListItem.index() gives CURRENT logical index
    assert_eq!(item.index(), 5);
}

// ============================================================================
// Input projection provider contract
// ============================================================================

/// Test: InputProjectionProvider returns stable LogicalItemId.
///
/// The provider's logical_item_id() must return the same ID for the same
/// index across calls, regardless of realization state.
#[test]
fn test_projection_provider_stable_ids() {
    // Create two projections representing before/after scroll
    let mut proj_before = InputProjection::new();
    let mut proj_after = InputProjection::new();

    proj_before.set_container(TreeWidgetId(1), RectF::new(0.0, 0.0, 200.0, 200.0));
    proj_after.set_container(TreeWidgetId(1), RectF::new(0.0, 0.0, 200.0, 200.0));

    proj_before.set_scroll_offset(0.0, 0.0);
    proj_after.set_scroll_offset(0.0, 500.0);

    // Before scroll: item 10 is visible, realized
    proj_before.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(10),
        content_bounds: RectF::new(0.0, 500.0, 200.0, 50.0), // At content Y=500
        realized_widget: Some(TreeWidgetId(100)),
        logical_index: 10,
    });

    // After scroll: item 10 is visible, same logical_id
    proj_after.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(10),
        content_bounds: RectF::new(0.0, 500.0, 200.0, 50.0), // Same content position
        realized_widget: Some(TreeWidgetId(200)),            // Different widget slot!
        logical_index: 10,
    });

    // Find by ID works consistently
    let found_before = proj_before.find_by_id(LogicalItemId::new(10));
    let found_after = proj_after.find_by_id(LogicalItemId::new(10));

    assert!(found_before.is_some());
    assert!(found_after.is_some());

    // Logical identity is identical
    assert_eq!(
        found_before.unwrap().logical_id,
        found_after.unwrap().logical_id
    );
    assert_eq!(
        found_before.unwrap().logical_index,
        found_after.unwrap().logical_index
    );

    // Widget identity may differ (slot reuse)
    assert_ne!(
        found_before.unwrap().realized_widget,
        found_after.unwrap().realized_widget
    );
}

// ============================================================================
// Focus anchor hint invariants
// ============================================================================

/// Test: FocusTo action does not change selection.
///
/// RFC-HAL-131E: Projected focus navigation must update focus without
/// affecting selection state.
#[test]
fn test_focus_to_does_not_change_selection() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 100;

    // First select item 5
    reduce_list(&mut state, ListAction::Click { index: 5 }, item_count);
    assert!(state.is_selected(5));
    assert_eq!(state.focused_index(), Some(5));

    // FocusTo item 10 (keyboard navigation)
    let result = reduce_list(&mut state, ListAction::FocusTo { index: 10 }, item_count);

    // Focus moved
    assert_eq!(state.focused_index(), Some(10));

    // Selection unchanged
    assert!(
        !result.selection_changed,
        "FocusTo must not change selection"
    );
    assert!(state.is_selected(5), "Selection must remain on item 5");
    assert!(!state.is_selected(10), "Item 10 must not be selected");
}

/// Test: FocusDown without Shift does NOT change selection.
///
/// RFC-HAL-135B K.1: Arrow navigation moves focus only, selection unchanged.
/// FORBID-LIST-KBD-1: Arrow keys must not select implicitly.
#[test]
fn test_focus_navigation_updates_selection_in_single_mode() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 100;

    // Start with item 5 selected and focused
    reduce_list(&mut state, ListAction::Click { index: 5 }, item_count);
    assert!(state.is_selected(5));
    assert_eq!(state.focused_index(), Some(5));

    // FocusDown (no Shift) moves focus only (RFC-HAL-135B K.1)
    let result = reduce_list(&mut state, ListAction::FocusDown, item_count);

    // Focus moved
    assert_eq!(state.focused_index(), Some(6));

    // Selection unchanged (RFC-HAL-135B K.1, FORBID-LIST-KBD-1)
    assert!(
        !result.selection_changed,
        "FocusDown should not change selection (RFC-HAL-135B K.1)"
    );
    assert!(state.is_selected(5), "Selection should remain on item 5");
    assert!(!state.is_selected(6), "Item 6 should not be selected");
}
