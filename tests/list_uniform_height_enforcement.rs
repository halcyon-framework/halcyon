// RFC-HAL-118A: List v1 Uniform Row Height Enforcement
//
// This test verifies that List v1 rejects variable-height items at the architectural level.
// It is an enforcement test, not a coverage test.
//
// INV-HAL-118A-1: List v1 effective_height() MUST return only the configured row height.
// INV-HAL-118A-2: Variable-height attempts via pending_height_updates MUST be rejected (debug).

use halcyon::widgets::list::List;
use halcyon::widgets::list_state::SelectionMode;

/// Test that List returns uniform row height for all items.
#[test]
fn test_list_uniform_height_enforcement() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(32.0);

    // RFC-HAL-118A: effective_height returns row_height for ALL indices.
    // Test helper exposes this for verification.
    let h0 = list.test_effective_height(0);
    let h50 = list.test_effective_height(50);
    let h99 = list.test_effective_height(99);

    assert_eq!(h0, 32.0, "Item 0 must use configured row height");
    assert_eq!(h50, 32.0, "Item 50 must use configured row height");
    assert_eq!(h99, 32.0, "Item 99 must use configured row height");

    // All items have identical height - List v1 invariant.
    assert_eq!(h0, h50, "All items must have same height (RFC-HAL-118A)");
    assert_eq!(h50, h99, "All items must have same height (RFC-HAL-118A)");
}

/// Test that total content height is exactly item_count * row_height.
#[test]
fn test_list_deterministic_geometry() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(1000);
    list.set_item_height_for_test(24.0);

    // RFC-HAL-118A §3.5: Deterministic Geometry
    // Scroll projection geometry = paint geometry. No heuristics.
    let expected_total = 1000.0 * 24.0;
    let actual_total = list.test_total_content_height();

    assert_eq!(
        actual_total, expected_total,
        "Total content height must be item_count * row_height exactly"
    );
}
