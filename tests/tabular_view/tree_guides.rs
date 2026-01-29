// =============================================================================
// TabularSubstrate Tree Guide Lines Integration Tests
// =============================================================================
//
// Tests for RFC-HAL-172: Tree connector/guide line data model.
// Verifies guide_mask, stem_down, elbow_depth queries on TreeProjection.
// All tests use only public APIs.
// =============================================================================

use halcyon::widgets::tabular_view::{TreeNodeMeta, TreeProjection};

// =============================================================================
// Test 1: Multiple roots, mixed last-child
// =============================================================================

#[test]
fn test_multiple_roots_mixed_last_child() {
    // Tree structure:
    //   root0 (depth=0, has_children)
    //     child0 (depth=1, leaf)     ← NOT last child of root0
    //     child1 (depth=1, leaf)     ← IS last child of root0
    //   root1 (depth=0, has_children)
    //     child2 (depth=1, leaf)     ← IS last child of root1

    let mut projection = TreeProjection::new();
    projection.set_metadata(vec![
        TreeNodeMeta::root(true), // 0: root0
        TreeNodeMeta::leaf(0, 1), // 1: child0 of root0
        TreeNodeMeta::leaf(0, 1), // 2: child1 of root0 (last child)
        TreeNodeMeta::root(true), // 3: root1
        TreeNodeMeta::leaf(3, 1), // 4: child2 of root1 (last child)
    ]);
    projection.compute_visible_indices();

    // child0 (index 1): parent is root0 (index 0).
    // root0 is NOT last root (root1 follows) → bit 0 set.
    // guide_mask[1] should have bit 0 set.
    assert_eq!(
        projection.guide_mask(1) & 1,
        1,
        "child0: ancestor root0 has following sibling root1 → bit 0 set"
    );

    // child1 (index 2): parent is root0 (index 0).
    // root0 is NOT last root → bit 0 set.
    // Same as child0's mask since same parent.
    assert_eq!(
        projection.guide_mask(2) & 1,
        1,
        "child1: ancestor root0 has following sibling root1 → bit 0 set"
    );

    // child2 (index 4): parent is root1 (index 3).
    // root1 IS last root → bit 0 NOT set.
    assert_eq!(
        projection.guide_mask(4) & 1,
        0,
        "child2: ancestor root1 is last root → bit 0 not set"
    );

    // Verify elbow depths
    assert_eq!(projection.elbow_depth(0), 0); // root0
    assert_eq!(projection.elbow_depth(1), 1); // child0
    assert_eq!(projection.elbow_depth(2), 1); // child1
    assert_eq!(projection.elbow_depth(3), 0); // root1
    assert_eq!(projection.elbow_depth(4), 1); // child2

    // Verify stem_down: only roots are expanded with children
    assert!(projection.stem_down(0), "root0 expanded with children");
    assert!(!projection.stem_down(1), "child0 is leaf");
    assert!(!projection.stem_down(2), "child1 is leaf");
    assert!(projection.stem_down(3), "root1 expanded with children");
    assert!(!projection.stem_down(4), "child2 is leaf");
}

// =============================================================================
// Test 2: Deep uneven tree
// =============================================================================

#[test]
fn test_deep_uneven_tree() {
    // Tree structure:
    //   root (depth=0, has_children)
    //     a (depth=1, has_children)    ← NOT last child of root (b exists)
    //       a1 (depth=2, leaf)         ← last child of a
    //     b (depth=1, leaf)            ← IS last child of root

    let mut projection = TreeProjection::new();
    projection.set_metadata(vec![
        TreeNodeMeta::root(true),        // 0: root
        TreeNodeMeta::child(0, 1, true), // 1: a (has children, expanded)
        TreeNodeMeta::leaf(1, 2),        // 2: a1
        TreeNodeMeta::leaf(0, 1),        // 3: b (last child of root)
    ]);
    projection.compute_visible_indices();

    // Node a (index 1): parent is root (index 0).
    // root is the last (only) root → bit 0 NOT set.
    assert_eq!(
        projection.guide_mask(1),
        0,
        "a: root is last root → no continuation"
    );

    // Node a1 (index 2): parent is a (index 1).
    // a is NOT last child of root (b follows) → bit 1 set (at a's depth=1).
    // root is last root → bit 0 NOT set.
    assert_eq!(
        projection.guide_mask(2),
        1 << 1,
        "a1: ancestor a is not last child → bit 1 set"
    );

    // Node b (index 3): parent is root (index 0).
    // root is last root → bit 0 NOT set.
    assert_eq!(
        projection.guide_mask(3),
        0,
        "b: root is last root → no continuation"
    );

    // Verify stem_down
    assert!(projection.stem_down(0), "root expanded with children");
    assert!(projection.stem_down(1), "a expanded with children");
    assert!(!projection.stem_down(2), "a1 is leaf");
    assert!(!projection.stem_down(3), "b is leaf");
}

// =============================================================================
// Test 3: Collapsing does not change masks
// =============================================================================

#[test]
fn test_collapsing_does_not_change_guide_masks() {
    // Tree structure:
    //   root (depth=0, has_children)
    //     a (depth=1, has_children)
    //       a1 (depth=2, leaf)
    //     b (depth=1, leaf)

    let mut projection = TreeProjection::new();
    projection.set_metadata(vec![
        TreeNodeMeta::root(true),        // 0: root
        TreeNodeMeta::child(0, 1, true), // 1: a
        TreeNodeMeta::leaf(1, 2),        // 2: a1
        TreeNodeMeta::leaf(0, 1),        // 3: b
    ]);
    projection.compute_visible_indices();

    // Snapshot masks before collapse
    let mask_0 = projection.guide_mask(0);
    let mask_1 = projection.guide_mask(1);
    let mask_2 = projection.guide_mask(2);
    let mask_3 = projection.guide_mask(3);

    // Collapse node 1 (a) — hides a1, makes tree dirty
    projection.collapse(1);
    assert!(projection.is_dirty());

    // Recompute (visible indices will change, but masks should not)
    projection.compute_visible_indices();

    // Verify masks are identical
    assert_eq!(
        projection.guide_mask(0),
        mask_0,
        "root mask unchanged after collapse"
    );
    assert_eq!(
        projection.guide_mask(1),
        mask_1,
        "a mask unchanged after collapse"
    );
    assert_eq!(
        projection.guide_mask(2),
        mask_2,
        "a1 mask unchanged after collapse"
    );
    assert_eq!(
        projection.guide_mask(3),
        mask_3,
        "b mask unchanged after collapse"
    );

    // Visible indices should have changed (a1 hidden)
    assert_eq!(projection.visible_indices(), &[0, 1, 3]);

    // stem_down DOES change: a is now collapsed
    assert!(!projection.stem_down(1), "a collapsed → stem_down false");
    assert!(projection.stem_down(0), "root still expanded");
}

// =============================================================================
// Test 4: Broken parent index treated as root
// =============================================================================

#[test]
fn test_broken_parent_index_treated_as_root() {
    // Node with parent_index = Some(9999) (invalid), depth = 3.
    // INVARIANT-TREE-GUIDE-5: Treat as root for guide purposes.

    let mut projection = TreeProjection::new();
    projection.set_metadata(vec![
        TreeNodeMeta::root(true), // 0: normal root
        TreeNodeMeta::leaf(0, 1), // 1: normal child
        TreeNodeMeta {
            parent_index: Some(9999), // broken!
            depth: 3,
            expanded: false,
            has_children: false,
        }, // 2: broken parent
    ]);
    projection.compute_visible_indices();

    // Broken node: guide_mask should be 0 (treated as root, no ancestors)
    assert_eq!(
        projection.guide_mask(2),
        0,
        "Broken parent_index → treated as root → mask 0"
    );

    // elbow_depth returns the node's declared depth regardless
    assert_eq!(projection.elbow_depth(2), 3);

    // stem_down: not has_children → false
    assert!(!projection.stem_down(2));

    // No panic occurred — INVARIANT-TREE-GUIDE-5 satisfied.
}

// =============================================================================
// Test 5: Complexity guard (linear chain, no O(n²))
// =============================================================================

#[test]
fn test_large_linear_chain_computes_quickly() {
    // 5000-node linear chain: each node is child of the previous.
    // INVARIANT-TREE-GUIDE-6: Must be O(n), not O(n²).
    const N: usize = 5000;

    let mut nodes = Vec::with_capacity(N);
    // First node is root
    nodes.push(TreeNodeMeta::child(0, 0, true)); // root with children
    nodes[0].parent_index = None;

    for i in 1..N {
        nodes.push(TreeNodeMeta {
            parent_index: Some(i - 1),
            depth: i as u32,
            expanded: true,
            has_children: i < N - 1, // all except last have children
        });
    }

    let mut projection = TreeProjection::new();
    projection.set_metadata(nodes);
    projection.compute_visible_indices();

    // All nodes visible (all expanded)
    assert_eq!(projection.visible_indices().len(), N);

    // Sanity checks on a few values:
    // Root (0): mask = 0 (only root, no following sibling)
    assert_eq!(projection.guide_mask(0), 0);

    // Node 1: parent is root (0). Root is last root → bit 0 not set.
    assert_eq!(projection.guide_mask(1), 0);

    // Deep node (e.g. 50): all ancestors are only-children → no continuation bits
    // (linear chain: each node is the only child of its parent = last child)
    assert_eq!(
        projection.guide_mask(50),
        0,
        "Linear chain: all nodes are only-children"
    );

    // Last node: stem_down = false (no children)
    assert!(!projection.stem_down(N - 1));
    // Second-to-last: stem_down = true (has children, expanded)
    assert!(projection.stem_down(N - 2));

    // elbow_depth at node 100
    assert_eq!(projection.elbow_depth(100), 100);

    // Guide mask bits: since it's a linear chain (each parent has exactly one child),
    // all is_last_child = true, so all masks are 0.
    for i in 0..N {
        assert_eq!(
            projection.guide_mask(i),
            0,
            "Linear chain node {} should have mask 0",
            i
        );
    }
}

// =============================================================================
// Additional tests: multi-level continuation
// =============================================================================

#[test]
fn test_multi_level_continuation_bits() {
    // Tree with multiple levels of continuation:
    //   root0 (depth=0)         ← NOT last root
    //     a (depth=1)           ← NOT last child of root0
    //       a1 (depth=2, leaf)  ← last child of a
    //     b (depth=1, leaf)     ← IS last child of root0
    //   root1 (depth=0, leaf)   ← IS last root

    let mut projection = TreeProjection::new();
    projection.set_metadata(vec![
        TreeNodeMeta::root(true),        // 0: root0
        TreeNodeMeta::child(0, 1, true), // 1: a
        TreeNodeMeta::leaf(1, 2),        // 2: a1
        TreeNodeMeta::leaf(0, 1),        // 3: b
        TreeNodeMeta::root(false),       // 4: root1 (leaf root)
    ]);
    projection.compute_visible_indices();

    // a1 (index 2): parent = a (index 1)
    //   a is NOT last child of root0 (b follows) → bit 1 set
    //   root0 is NOT last root (root1 follows) → bit 0 set
    // So mask = 0b11 = 3
    assert_eq!(
        projection.guide_mask(2),
        0b11,
        "a1: both root0 and a have following siblings → bits 0+1 set"
    );

    // b (index 3): parent = root0 (index 0)
    //   root0 is NOT last root → bit 0 set
    // mask = 0b01 = 1
    assert_eq!(
        projection.guide_mask(3),
        0b01,
        "b: root0 has following root1 → bit 0 set"
    );

    // root1 (index 4): root, last root
    assert_eq!(
        projection.guide_mask(4),
        0,
        "root1: last root → no continuation"
    );
}

#[test]
fn test_guide_queries_out_of_range() {
    let mut projection = TreeProjection::new();
    projection.set_metadata(vec![TreeNodeMeta::root(true)]);
    projection.compute_visible_indices();

    // Out-of-range queries return safe defaults
    assert_eq!(projection.guide_mask(999), 0);
    assert!(!projection.stem_down(999));
    assert_eq!(projection.elbow_depth(999), 0);
}

#[test]
fn test_guide_queries_inactive_projection() {
    let projection = TreeProjection::new();

    // Inactive (no metadata): all queries return defaults
    assert_eq!(projection.guide_mask(0), 0);
    assert!(!projection.stem_down(0));
    assert_eq!(projection.elbow_depth(0), 0);
}

#[test]
fn test_stem_down_changes_with_expansion() {
    let mut projection = TreeProjection::new();
    projection.set_metadata(vec![
        TreeNodeMeta::root(true),        // 0: root, expanded, has_children
        TreeNodeMeta::child(0, 1, true), // 1: child, expanded, has_children
        TreeNodeMeta::leaf(1, 2),        // 2: grandchild
    ]);
    projection.compute_visible_indices();

    assert!(
        projection.stem_down(0),
        "root: expanded + has_children → true"
    );
    assert!(
        projection.stem_down(1),
        "child: expanded + has_children → true"
    );
    assert!(!projection.stem_down(2), "grandchild: leaf → false");

    // Collapse child (index 1)
    projection.collapse(1);
    projection.compute_visible_indices();

    assert!(projection.stem_down(0), "root still expanded");
    assert!(!projection.stem_down(1), "child: collapsed → false");
    assert!(!projection.stem_down(2), "grandchild still leaf");
}

#[test]
fn test_guide_mask_with_three_children() {
    // Verify first child, middle child, and last child get correct masks.
    //   root (depth=0)
    //     child0 (depth=1)   ← NOT last
    //     child1 (depth=1)   ← NOT last
    //     child2 (depth=1)   ← IS last

    let mut projection = TreeProjection::new();
    projection.set_metadata(vec![
        TreeNodeMeta::root(true), // 0: root (only root)
        TreeNodeMeta::leaf(0, 1), // 1: child0
        TreeNodeMeta::leaf(0, 1), // 2: child1
        TreeNodeMeta::leaf(0, 1), // 3: child2 (last)
    ]);
    projection.compute_visible_indices();

    // root is last (only) root → bit 0 never set for its children
    assert_eq!(
        projection.guide_mask(1),
        0,
        "child0: root is only root → no bit 0"
    );
    assert_eq!(
        projection.guide_mask(2),
        0,
        "child1: root is only root → no bit 0"
    );
    assert_eq!(
        projection.guide_mask(3),
        0,
        "child2: root is only root → no bit 0"
    );
}

#[test]
fn test_deeply_nested_guide_bits() {
    // Verify bits accumulate correctly at deeper levels.
    //   root0 (depth=0)         ← NOT last root
    //     a (depth=1)           ← NOT last child of root0
    //       a1 (depth=2)        ← NOT last child of a
    //         a1x (depth=3)     ← last child of a1
    //       a2 (depth=2, leaf)  ← IS last child of a
    //     b (depth=1, leaf)     ← IS last child of root0
    //   root1 (depth=0, leaf)   ← IS last root

    let mut projection = TreeProjection::new();
    projection.set_metadata(vec![
        TreeNodeMeta::root(true),        // 0: root0
        TreeNodeMeta::child(0, 1, true), // 1: a
        TreeNodeMeta::child(1, 2, true), // 2: a1
        TreeNodeMeta::leaf(2, 3),        // 3: a1x
        TreeNodeMeta::leaf(1, 2),        // 4: a2
        TreeNodeMeta::leaf(0, 1),        // 5: b
        TreeNodeMeta::root(false),       // 6: root1
    ]);
    projection.compute_visible_indices();

    // a1x (index 3): ancestors are a1(2), a(1), root0(0)
    //   root0 NOT last root → bit 0 set
    //   a NOT last child of root0 (b follows) → bit 1 set
    //   a1 NOT last child of a (a2 follows) → bit 2 set
    // mask = 0b111 = 7
    assert_eq!(
        projection.guide_mask(3),
        0b111,
        "a1x: all ancestors have following siblings"
    );

    // a2 (index 4): ancestors are a(1), root0(0)
    //   root0 NOT last root → bit 0 set
    //   a NOT last child of root0 → bit 1 set
    // mask = 0b011 = 3
    assert_eq!(
        projection.guide_mask(4),
        0b011,
        "a2: root0+a have following siblings"
    );

    // b (index 5): ancestor is root0(0)
    //   root0 NOT last root → bit 0 set
    // mask = 0b001 = 1
    assert_eq!(
        projection.guide_mask(5),
        0b001,
        "b: root0 has following root1"
    );
}
