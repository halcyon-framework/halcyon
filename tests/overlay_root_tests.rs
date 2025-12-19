// ============================================================================
// RFC-HAL-127 Stage 1: OverlayRoot Integration Tests
// ============================================================================
//
// These tests verify that the OverlayRoot structure is properly exported
// and behaves correctly from an integration perspective.
//
// Invariants tested:
// - S1.INV4: Deterministic stack semantics (LIFO)
// - S1.INV2: Modal-only surface (all entries are Modal kind)
// - S1.INV5: Reserved fields exist
// ============================================================================

use halcyon::core::overlay_root::{OverlayId, OverlayKind, OverlayRoot};
use halcyon::core::widget_tree::NodeId;

/// S1.INV4: Push and pop follow LIFO semantics.
#[test]
fn push_pop_is_lifo() {
    let mut root = OverlayRoot::new();

    // Push three modals
    let id1 = root.push_modal(None);
    let id2 = root.push_modal(None);
    let id3 = root.push_modal(None);

    assert_eq!(root.len(), 3);
    assert!(!root.is_empty());

    // Pop in reverse order (LIFO)
    let popped3 = root.pop_top_modal().expect("should have overlay");
    assert_eq!(popped3.id, id3);

    let popped2 = root.pop_top_modal().expect("should have overlay");
    assert_eq!(popped2.id, id2);

    let popped1 = root.pop_top_modal().expect("should have overlay");
    assert_eq!(popped1.id, id1);

    // Stack is now empty
    assert!(root.is_empty());
    assert_eq!(root.len(), 0);
    assert!(root.pop_top_modal().is_none());
}

/// S1.INV4: top_id returns the most recently pushed overlay's ID.
#[test]
fn top_modal_id_is_last() {
    let mut root = OverlayRoot::new();

    // Empty stack has no top
    assert!(root.top_id().is_none());
    assert!(root.top().is_none());

    // Push first modal
    let id1 = root.push_modal(None);
    assert_eq!(root.top_id(), Some(id1));

    // Push second modal - now top
    let id2 = root.push_modal(None);
    assert_eq!(root.top_id(), Some(id2));

    // Push third modal - now top
    let id3 = root.push_modal(None);
    assert_eq!(root.top_id(), Some(id3));

    // Pop - id2 is now top
    root.pop_top_modal();
    assert_eq!(root.top_id(), Some(id2));

    // Pop - id1 is now top
    root.pop_top_modal();
    assert_eq!(root.top_id(), Some(id1));

    // Pop - empty
    root.pop_top_modal();
    assert!(root.top_id().is_none());
}

/// S1.INV2: All entries in Stage 1 have Modal kind.
#[test]
fn all_entries_are_modal_kind() {
    let mut root = OverlayRoot::new();

    root.push_modal(None);
    root.push_modal(None);
    root.push_modal(None);

    // All entries should be Modal kind
    for entry in root.iter() {
        assert_eq!(entry.kind, OverlayKind::Modal);
    }

    // Top entry is also Modal
    assert_eq!(root.top().unwrap().kind, OverlayKind::Modal);
}

/// S1.INV5: Reserved fields exist and have expected default values.
#[test]
fn reserved_fields_exist_with_defaults() {
    let mut root = OverlayRoot::new();
    root.push_modal(None);

    let entry = root.top().expect("should have entry");

    // focus_restore_target: None (not populated in Stage 1)
    assert!(entry.focus_restore_target.is_none());

    // dismiss_policy: modal defaults (on_escape = true, on_outside_click = false)
    assert!(!entry.dismiss_policy.on_outside_click);
    assert!(entry.dismiss_policy.on_escape);

    // blocks_scroll: true for modals
    assert!(entry.blocks_scroll);
}

/// OverlayIds are unique and monotonically increasing.
#[test]
fn overlay_ids_are_unique_and_monotonic() {
    let mut root = OverlayRoot::new();

    let id1 = root.push_modal(None);
    let id2 = root.push_modal(None);
    let id3 = root.push_modal(None);

    // IDs are unique
    assert_ne!(id1, id2);
    assert_ne!(id2, id3);
    assert_ne!(id1, id3);

    // IDs are monotonically increasing
    assert!(id1.raw() < id2.raw());
    assert!(id2.raw() < id3.raw());
}

/// Can look up entries by ID.
#[test]
fn get_by_id() {
    let mut root = OverlayRoot::new();

    let id1 = root.push_modal(Some(NodeId(100)));
    let id2 = root.push_modal(Some(NodeId(200)));

    // Can find both entries
    let entry1 = root.get(id1).expect("should find id1");
    assert_eq!(entry1.mounted_node, Some(NodeId(100)));

    let entry2 = root.get(id2).expect("should find id2");
    assert_eq!(entry2.mounted_node, Some(NodeId(200)));

    // Non-existent ID returns None
    let fake_id = OverlayId::from_test_raw(999);
    assert!(root.get(fake_id).is_none());
}

/// Can mutate entries via get_mut.
#[test]
fn get_mut_by_id() {
    let mut root = OverlayRoot::new();

    let id = root.push_modal(None);

    // Mutate the entry
    {
        let entry = root.get_mut(id).expect("should find entry");
        entry.blocks_scroll = false;
    }

    // Verify mutation persisted
    let entry = root.get(id).expect("should find entry");
    assert!(!entry.blocks_scroll);
}

/// Can associate mounted_node with overlay.
#[test]
fn mounted_node_association() {
    let mut root = OverlayRoot::new();

    let node = NodeId(42);
    let id = root.push_modal(Some(node));

    let entry = root.get(id).expect("should find entry");
    assert_eq!(entry.mounted_node, Some(node));

    // Can push without mounted_node
    let id2 = root.push_modal(None);
    let entry2 = root.get(id2).expect("should find entry");
    assert!(entry2.mounted_node.is_none());
}

/// Iteration order is bottom-to-top.
#[test]
fn iteration_order_is_bottom_to_top() {
    let mut root = OverlayRoot::new();

    let id1 = root.push_modal(Some(NodeId(1)));
    let id2 = root.push_modal(Some(NodeId(2)));
    let id3 = root.push_modal(Some(NodeId(3)));

    let ids: Vec<OverlayId> = root.iter().map(|e| e.id).collect();

    assert_eq!(ids, vec![id1, id2, id3]);
}

// ============================================================================
// Test Helpers
// ============================================================================

/// Extension trait for test-only construction of OverlayId.
trait OverlayIdTestExt {
    fn from_test_raw(raw: u64) -> OverlayId;
}

impl OverlayIdTestExt for OverlayId {
    fn from_test_raw(raw: u64) -> OverlayId {
        // This is a bit of a hack for testing - we create an OverlayId
        // by going through the normal push/pop cycle
        // For actual testing, we just compare against IDs we got from push_modal
        // This helper is only used for the "not found" case
        unsafe { std::mem::transmute(raw) }
    }
}
