// RFC-HAL-134 Phase 8: ListItem Rebind Transient State Clearing
//
// Engine-internal tests that directly verify on_rebind() field clearing.
// These tests MUST live in src/tests/ because they access pub(crate) test accessors.
//
// Integration tests (tests/list_widget_identity_phase8.rs) verify the BEHAVIOR
// through last_logical_index tracking. These tests verify the MECHANISM.
//
// INV-ID-3: Mandatory Rebind on Index Change
// - on_rebind() must clear ALL transient per-item state
// - previous_height, bounds are transient (must not survive rebind)
// - last_logical_index is updated (for rebind detection)

use crate::core::math::Size;
use crate::widgets::list_item::ListItem;

/// Unit test: on_rebind() clears previous_height.
#[test]
fn test_on_rebind_clears_previous_height() {
    let mut item = ListItem::new(0);

    // Set transient state
    item.test_set_previous_height(123.456);
    assert_eq!(item.test_previous_height(), 123.456);

    // Call set_index and on_rebind
    item.set_index(5);
    item.on_rebind(5);

    // Transient state should be cleared
    assert_eq!(
        item.test_previous_height(),
        0.0,
        "on_rebind() must reset previous_height to 0.0"
    );
}

/// Unit test: on_rebind() clears bounds.
#[test]
fn test_on_rebind_clears_bounds() {
    let mut item = ListItem::new(0);

    // Set transient state
    item.test_set_bounds(Size::new(100.0, 50.0));
    assert_eq!(item.test_bounds(), Size::new(100.0, 50.0));

    // Call set_index and on_rebind
    item.set_index(5);
    item.on_rebind(5);

    // Transient state should be cleared
    assert_eq!(
        item.test_bounds(),
        Size::zero(),
        "on_rebind() must reset bounds to Size::zero()"
    );
}

/// Unit test: on_rebind() updates last_logical_index.
#[test]
fn test_on_rebind_updates_last_logical_index() {
    let mut item = ListItem::new(0);

    // Initially None
    assert_eq!(item.last_logical_index(), None);

    // First bind
    item.set_index(3);
    item.on_rebind(3);
    assert_eq!(item.last_logical_index(), Some(3));

    // Second bind to different index
    item.set_index(7);
    item.on_rebind(7);
    assert_eq!(item.last_logical_index(), Some(7));
}

/// Unit test: on_rebind() clears ALL transient fields.
#[test]
fn test_on_rebind_clears_all_transient_fields() {
    let mut item = ListItem::new(0);

    // Set ALL transient fields to non-default values
    item.test_set_previous_height(999.0);
    item.test_set_bounds(Size::new(100.0, 200.0));

    // Verify they're set
    assert_eq!(item.test_previous_height(), 999.0);
    assert_eq!(item.test_bounds(), Size::new(100.0, 200.0));

    // Call on_rebind
    item.set_index(42);
    item.on_rebind(42);

    // ALL transient fields should be cleared
    assert_eq!(
        item.test_previous_height(),
        0.0,
        "previous_height must be cleared"
    );
    assert_eq!(item.test_bounds(), Size::zero(), "bounds must be cleared");
    assert_eq!(
        item.last_logical_index(),
        Some(42),
        "last_logical_index must be updated"
    );
}
