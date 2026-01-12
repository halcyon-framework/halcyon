// RFC-HAL-131C: Input Projection Tests
//
// Tests for virtualization → input projection contract.
//
// Key invariants tested:
// - INV-INPUT-PROJECTION-1: Input queries projection snapshot, never realized tree
// - INV-INPUT-PROJECTION-2: Input resolution does not mutate projection or realization
// - INV-INPUT-IDENTITY-1: Input targets logical identity, stable across realization churn

use halcyon::core::input_projection::{InputProjection, InputProjectionEntry, LogicalItemId};
use halcyon::core::math::RectF;
use halcyon::utils::id::TreeWidgetId;
use halcyon::widgets::list::List;
use halcyon::widgets::list_state::SelectionMode;

// ============================================================================
// Test: Click on unrealized virtual item resolves correctly
// ============================================================================

#[test]
fn test_click_on_unrealized_item_resolves_logical_id() {
    // Create a projection with some realized and some unrealized items
    let mut projection = InputProjection::new();
    projection.set_container(TreeWidgetId(1), RectF::new(0.0, 0.0, 200.0, 300.0));
    projection.set_scroll_offset(0.0, 500.0); // Scrolled down 500px

    // Add 20 items, each 50px tall
    // Items 0-9 are unrealized (y=0-500, but scroll is at 500)
    // Items 10-15 are realized (y=500-800, visible in 300px viewport)
    // Items 16-19 are unrealized (y=800-1000, below viewport)
    for i in 0..20 {
        let y = i as f32 * 50.0;
        let is_realized = (10..=15).contains(&i);
        projection.add_entry(InputProjectionEntry {
            logical_id: LogicalItemId::new(i as u64),
            content_bounds: RectF::new(0.0, y, 200.0, 50.0),
            realized_widget: if is_realized {
                Some(TreeWidgetId(100 + i as u64))
            } else {
                None
            },
            logical_index: i,
        });
    }

    // Click at viewport Y=50 (content Y=550) -> should hit item 11
    let hit = projection.hit_test(100.0, 50.0);
    assert!(hit.is_some());
    let entry = hit.unwrap();
    assert_eq!(entry.logical_id, LogicalItemId::new(11));
    assert_eq!(entry.logical_index, 11);
    assert!(entry.realized_widget.is_some()); // Item 11 is realized

    // Click at viewport Y=350 (content Y=850) -> should hit item 17 (unrealized!)
    // Note: viewport is 300px, so Y=350 is beyond viewport but projection still works
    let hit2 = projection.hit_test(100.0, 350.0);
    assert!(hit2.is_some());
    let entry2 = hit2.unwrap();
    assert_eq!(entry2.logical_id, LogicalItemId::new(17));
    assert_eq!(entry2.logical_index, 17);
    assert!(entry2.realized_widget.is_none()); // Item 17 is unrealized

    // INV-INPUT-IDENTITY-1: Logical identity is stable even for unrealized items
    assert_eq!(entry2.logical_id.0, 17);
}

// ============================================================================
// Test: Scroll + click does not cause extra realization
// ============================================================================

#[test]
fn test_projection_is_read_only_after_layout() {
    // INV-INPUT-PROJECTION-2: Querying the projection does not mutate it

    let mut projection = InputProjection::new();
    projection.set_container(TreeWidgetId(1), RectF::new(0.0, 0.0, 200.0, 300.0));
    projection.set_scroll_offset(0.0, 0.0);

    // Add 5 items
    for i in 0..5 {
        projection.add_entry(InputProjectionEntry {
            logical_id: LogicalItemId::new(i as u64),
            content_bounds: RectF::new(0.0, i as f32 * 50.0, 200.0, 50.0),
            realized_widget: None,
            logical_index: i,
        });
    }

    // Record initial state
    let initial_len = projection.len();
    let initial_scroll = projection.scroll_offset;

    // Perform multiple hit tests
    for _ in 0..10 {
        let _ = projection.hit_test(100.0, 25.0);
        let _ = projection.hit_test(100.0, 75.0);
        let _ = projection.hit_test(100.0, 125.0);
    }

    // Verify projection was not mutated
    assert_eq!(projection.len(), initial_len);
    assert_eq!(projection.scroll_offset, initial_scroll);
    assert_eq!(projection.entries().len(), 5);
}

// ============================================================================
// Test: Repeated input does not change realization window
// ============================================================================

#[test]
fn test_repeated_hit_test_stable() {
    // INV-INPUT-IDENTITY-1: Identity is stable across repeated queries

    let mut projection = InputProjection::new();
    projection.set_container(TreeWidgetId(1), RectF::new(0.0, 0.0, 200.0, 300.0));
    projection.set_scroll_offset(0.0, 100.0);

    // Add items
    for i in 0..10 {
        projection.add_entry(InputProjectionEntry {
            logical_id: LogicalItemId::new(i as u64 + 1000), // Use different IDs
            content_bounds: RectF::new(0.0, i as f32 * 50.0, 200.0, 50.0),
            realized_widget: if (2..=5).contains(&i) {
                Some(TreeWidgetId(i as u64))
            } else {
                None
            },
            logical_index: i,
        });
    }

    // Hit test same point multiple times - should always return same result
    let point = (100.0, 50.0); // Content Y = 150, hits item 3
    let mut results = Vec::new();
    for _ in 0..5 {
        let hit = projection.hit_test(point.0, point.1);
        results.push(hit.map(|e| (e.logical_id, e.logical_index)));
    }

    // All results should be identical
    let first = results[0];
    for result in &results {
        assert_eq!(*result, first);
    }
    assert_eq!(first, Some((LogicalItemId::new(1003), 3)));
}

// ============================================================================
// Test: List widget implements InputProjectionProvider correctly
// ============================================================================

#[test]
fn test_list_provides_input_projection() {
    use halcyon::core::input_projection::InputProjectionProvider;

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);
    list.set_visible_range(10..18); // 8 items visible

    // Check logical item count
    assert_eq!(list.logical_item_count(), 100);

    // Check logical item bounds for fixed height
    let bounds0 = list.logical_item_bounds(0);
    assert!(bounds0.is_some());
    let b = bounds0.unwrap();
    assert_eq!(b.y, 0.0);
    assert_eq!(b.height, 40.0);

    let bounds50 = list.logical_item_bounds(50);
    assert!(bounds50.is_some());
    let b = bounds50.unwrap();
    assert_eq!(b.y, 50.0 * 40.0); // 2000.0
    assert_eq!(b.height, 40.0);

    // Check logical item ID
    let id0 = list.logical_item_id(0);
    assert_eq!(id0, Some(LogicalItemId::new(0)));

    let id50 = list.logical_item_id(50);
    assert_eq!(id50, Some(LogicalItemId::new(50)));

    // Check out of bounds
    let id_oob = list.logical_item_id(100);
    assert!(id_oob.is_none());

    let bounds_oob = list.logical_item_bounds(100);
    assert!(bounds_oob.is_none());
}

// ============================================================================
// Test: Projection respects scroll offset
// ============================================================================

#[test]
fn test_projection_scroll_offset() {
    let mut projection = InputProjection::new();
    projection.set_container(TreeWidgetId(1), RectF::new(0.0, 0.0, 200.0, 300.0));
    projection.set_scroll_offset(0.0, 200.0); // Scrolled down 200px

    // Add items at content positions
    for i in 0..10 {
        projection.add_entry(InputProjectionEntry {
            logical_id: LogicalItemId::new(i as u64),
            content_bounds: RectF::new(0.0, i as f32 * 50.0, 200.0, 50.0),
            realized_widget: None,
            logical_index: i,
        });
    }

    // Viewport Y=0 -> Content Y=200 -> Item 4
    let hit = projection.hit_test(100.0, 0.0);
    assert!(hit.is_some());
    assert_eq!(hit.unwrap().logical_index, 4);

    // Viewport Y=100 -> Content Y=300 -> Item 6
    let hit2 = projection.hit_test(100.0, 100.0);
    assert!(hit2.is_some());
    assert_eq!(hit2.unwrap().logical_index, 6);
}

// ============================================================================
// Test: Find by logical ID
// ============================================================================

#[test]
fn test_find_by_logical_id() {
    let mut projection = InputProjection::new();

    // Add items with specific IDs
    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(100),
        content_bounds: RectF::new(0.0, 0.0, 100.0, 50.0),
        realized_widget: None,
        logical_index: 0,
    });
    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(200),
        content_bounds: RectF::new(0.0, 50.0, 100.0, 50.0),
        realized_widget: Some(TreeWidgetId(5)),
        logical_index: 1,
    });
    projection.add_entry(InputProjectionEntry {
        logical_id: LogicalItemId::new(300),
        content_bounds: RectF::new(0.0, 100.0, 100.0, 50.0),
        realized_widget: None,
        logical_index: 2,
    });

    // Find by ID
    let found = projection.find_by_id(LogicalItemId::new(200));
    assert!(found.is_some());
    assert_eq!(found.unwrap().logical_index, 1);
    assert!(found.unwrap().realized_widget.is_some());

    // ID not found
    let not_found = projection.find_by_id(LogicalItemId::new(999));
    assert!(not_found.is_none());
}

// ============================================================================
// Test: item_at_y for binary search
// ============================================================================

#[test]
fn test_item_at_y() {
    let mut projection = InputProjection::new();

    // Add items with varying heights
    let heights = [30.0, 50.0, 40.0, 60.0, 35.0];
    let mut y = 0.0;
    for (i, &h) in heights.iter().enumerate() {
        projection.add_entry(InputProjectionEntry {
            logical_id: LogicalItemId::new(i as u64),
            content_bounds: RectF::new(0.0, y, 100.0, h),
            realized_widget: None,
            logical_index: i,
        });
        y += h;
    }

    // Test item_at_y
    // Y=0 -> Item 0 (0-30)
    let item = projection.item_at_y(0.0);
    assert!(item.is_some());
    assert_eq!(item.unwrap().logical_index, 0);

    // Y=29 -> Item 0
    let item = projection.item_at_y(29.0);
    assert!(item.is_some());
    assert_eq!(item.unwrap().logical_index, 0);

    // Y=30 -> Item 1 (30-80)
    let item = projection.item_at_y(30.0);
    assert!(item.is_some());
    assert_eq!(item.unwrap().logical_index, 1);

    // Y=100 -> Item 2 (80-120)
    let item = projection.item_at_y(100.0);
    assert!(item.is_some());
    assert_eq!(item.unwrap().logical_index, 2);

    // Y=200 -> Item 4 (180-215)
    let item = projection.item_at_y(200.0);
    assert!(item.is_some());
    assert_eq!(item.unwrap().logical_index, 4);

    // Y=220 -> None (past end)
    let item = projection.item_at_y(220.0);
    assert!(item.is_none());
}
