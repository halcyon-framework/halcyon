//! RFC-HAL-083 Phase-3/4: SceneGraph Diff Engine
//!
//! # Purpose
//!
//! Compute a pure structural diff between two built SceneGraphs.
//! This phase is key-based only - no geometry or content comparison.
//!
//! # Constraints
//!
//! - Identity source: `SceneNodeKey` only
//! - Nodes with `key == None` are **ignored by diff** (ephemeral)
//! - No geometry comparison
//! - No hashing of node contents
//! - Deterministic output (order-stable)
//! - Zero visual / behavioral change
//!
//! # Phase-4 Additions
//!
//! - `extract_scene_keys`: Extract identity-only snapshot (no heavy data cloning)
//! - `compute_diff_from_keys`: Diff from pre-extracted key snapshots
//!
//! # Non-Goals (Phase-3/4)
//!
//! - No property diffs (updates field stays empty)
//! - No ordering/reorder detection
//! - No GPU cache or buffer reuse

use crate::core::scene::{SceneGraph, SceneNode};
use crate::core::scene_identity::SceneNodeKey;

/// Result of diffing two SceneGraphs.
///
/// Contains only key-based structural changes. No content comparison.
#[derive(Debug, Clone, Default)]
pub struct SceneDelta {
    /// Keys present in `next` but not in `prev`.
    pub inserts: Vec<SceneNodeKey>,
    /// Keys present in `prev` but not in `next`.
    pub removes: Vec<SceneNodeKey>,
    /// Keys present in both with changed content.
    /// **ALWAYS EMPTY in Phase-3** - no content comparison yet.
    pub updates: Vec<SceneNodeKey>,
}

impl SceneDelta {
    /// Returns true if there are no changes.
    pub fn is_empty(&self) -> bool {
        self.inserts.is_empty() && self.removes.is_empty() && self.updates.is_empty()
    }
}

/// Compute the structural diff between two SceneGraphs.
///
/// # Arguments
///
/// * `prev` - Previous frame's SceneGraph (None for first frame)
/// * `next` - Current frame's SceneGraph
///
/// # Returns
///
/// A `SceneDelta` containing:
/// - `inserts`: keys in `next` but not in `prev`
/// - `removes`: keys in `prev` but not in `next`
/// - `updates`: always empty in Phase-3 (no content comparison)
///
/// # Notes
///
/// - Ephemeral nodes (`key == None`) are ignored entirely
/// - Output order is deterministic (insertion order preserved)
pub fn compute_scene_diff(prev: Option<&SceneGraph>, next: &SceneGraph) -> SceneDelta {
    // Extract keyed nodes from next scene (preserving order)
    let next_keys = collect_keyed_nodes(next);

    // Extract keyed nodes from prev scene (if any)
    let prev_keys = prev.map(collect_keyed_nodes).unwrap_or_default();

    // Build a set of prev keys for O(1) lookup
    // Note: We use a Vec-based contains check to maintain determinism
    // BTreeSet would also work but Vec is simpler for small N

    let mut delta = SceneDelta::default();

    // Find inserts: key in next but not in prev
    for key in &next_keys {
        if !prev_keys.contains(key) {
            delta.inserts.push(*key);
        }
    }

    // Find removes: key in prev but not in next
    for key in &prev_keys {
        if !next_keys.contains(key) {
            delta.removes.push(*key);
        }
    }

    // updates stays empty in Phase-3 (no content comparison)

    delta
}

// ============================================================================
// RFC-HAL-083 Phase-4: Lightweight Key Extraction
// ============================================================================

/// Extract all keyed node identities from a SceneGraph.
///
/// This is the identity-only snapshot API for Phase-4. It extracts just the
/// `SceneNodeKey` values without cloning any heavy scene data (geometry, text, etc.).
///
/// # Returns
///
/// A `Vec<SceneNodeKey>` containing all keys in traversal order.
/// Ephemeral nodes (`key == None`) are excluded.
pub fn extract_scene_keys(scene: &SceneGraph) -> Vec<SceneNodeKey> {
    collect_keyed_nodes(scene)
}

/// Compute diff from pre-extracted key snapshots.
///
/// This is the Phase-4 API for diffing without holding full SceneGraph references.
/// Use `extract_scene_keys` to create snapshots, then diff between frames.
///
/// # Arguments
///
/// * `prev_keys` - Keys from previous frame (None for first frame)
/// * `next_keys` - Keys from current frame
pub fn compute_diff_from_keys(
    prev_keys: Option<&Vec<SceneNodeKey>>,
    next_keys: &Vec<SceneNodeKey>,
) -> SceneDelta {
    let prev = prev_keys.map(|v| v.as_slice()).unwrap_or(&[]);

    let mut delta = SceneDelta::default();

    // Find inserts: key in next but not in prev
    for key in next_keys {
        if !prev.contains(key) {
            delta.inserts.push(*key);
        }
    }

    // Find removes: key in prev but not in next
    for key in prev {
        if !next_keys.contains(key) {
            delta.removes.push(*key);
        }
    }

    delta
}

/// Collect all SceneNodeKeys from a SceneGraph, in traversal order.
///
/// Nodes with `key == None` are skipped (ephemeral).
fn collect_keyed_nodes(graph: &SceneGraph) -> Vec<SceneNodeKey> {
    let mut keys = Vec::new();
    collect_keyed_nodes_recursive(&graph.root, &mut keys);
    keys
}

/// Recursively collect keys from a list of SceneNodes.
fn collect_keyed_nodes_recursive(nodes: &[SceneNode], keys: &mut Vec<SceneNodeKey>) {
    for node in nodes {
        // Extract key from node (if any)
        if let Some(key) = extract_key(node) {
            keys.push(key);
        }

        // Recurse into children (Clip and Layer nodes have children)
        match node {
            SceneNode::Clip(clip) => {
                collect_keyed_nodes_recursive(&clip.children, keys);
            }
            SceneNode::Layer(layer) => {
                collect_keyed_nodes_recursive(&layer.children, keys);
            }
            SceneNode::Scroll(scroll) => {
                collect_keyed_nodes_recursive(&scroll.children, keys);
            }
            _ => {}
        }
    }
}

/// Extract the SceneNodeKey from a SceneNode, if present.
fn extract_key(node: &SceneNode) -> Option<SceneNodeKey> {
    match node {
        SceneNode::Rect(n) => n.key,
        SceneNode::BorderRect(n) => n.key,
        SceneNode::RoundedRect(n) => n.key,
        SceneNode::Text(n) => n.key,
        SceneNode::Image(n) => n.key,
        SceneNode::Clip(n) => n.key,
        SceneNode::Layer(n) => n.key,
        SceneNode::Scroll(n) => n.key,
        SceneNode::Circle(n) => n.key,
        SceneNode::Ellipse(n) => n.key,
        SceneNode::Line(n) => n.key,
        SceneNode::Polyline(n) => n.key,
        SceneNode::Path(n) => n.key,
        SceneNode::ScrollbarV(n) => n.key,
        SceneNode::ScrollbarH(n) => n.key,
    }
}

// ============================================================================
// RFC-HAL-083 Phase-3: Diff Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::RectF;
    use crate::core::scene::{RectNode, SceneBuilder};
    use crate::core::style::Color;

    fn make_rect_node(key: Option<SceneNodeKey>) -> SceneNode {
        SceneNode::Rect(RectNode {
            rect: RectF::new(0.0, 0.0, 10.0, 10.0),
            color: Color::WHITE,
            z_index: 0,
            key,
        })
    }

    fn build_scene_with_nodes(nodes: Vec<SceneNode>) -> SceneGraph {
        SceneGraph {
            root: nodes,
            clear_color: Color::BLACK,
        }
    }

    /// Test: Identical scenes → empty delta
    #[test]
    fn test_identical_scenes_empty_delta() {
        let key1 = SceneNodeKey::new(1);
        let key2 = SceneNodeKey::new(2);

        let scene =
            build_scene_with_nodes(vec![make_rect_node(Some(key1)), make_rect_node(Some(key2))]);

        let delta = compute_scene_diff(Some(&scene), &scene);

        assert!(
            delta.is_empty(),
            "Identical scenes should produce empty delta"
        );
        assert!(delta.inserts.is_empty());
        assert!(delta.removes.is_empty());
        assert!(delta.updates.is_empty());
    }

    /// Test: All-new scene (prev = None) → all inserts
    #[test]
    fn test_all_new_scene_all_inserts() {
        let key1 = SceneNodeKey::new(1);
        let key2 = SceneNodeKey::new(2);
        let key3 = SceneNodeKey::new(3);

        let scene = build_scene_with_nodes(vec![
            make_rect_node(Some(key1)),
            make_rect_node(Some(key2)),
            make_rect_node(Some(key3)),
        ]);

        let delta = compute_scene_diff(None, &scene);

        assert_eq!(delta.inserts.len(), 3);
        assert!(delta.inserts.contains(&key1));
        assert!(delta.inserts.contains(&key2));
        assert!(delta.inserts.contains(&key3));
        assert!(delta.removes.is_empty());
        assert!(delta.updates.is_empty());
    }

    /// Test: Node removed → remove only
    #[test]
    fn test_node_removed() {
        let key1 = SceneNodeKey::new(1);
        let key2 = SceneNodeKey::new(2);

        let prev =
            build_scene_with_nodes(vec![make_rect_node(Some(key1)), make_rect_node(Some(key2))]);

        let next = build_scene_with_nodes(vec![make_rect_node(Some(key1))]);

        let delta = compute_scene_diff(Some(&prev), &next);

        assert!(delta.inserts.is_empty());
        assert_eq!(delta.removes.len(), 1);
        assert!(delta.removes.contains(&key2));
        assert!(delta.updates.is_empty());
    }

    /// Test: Ephemeral-only scenes → empty delta
    #[test]
    fn test_ephemeral_only_empty_delta() {
        let prev = build_scene_with_nodes(vec![make_rect_node(None), make_rect_node(None)]);

        let next = build_scene_with_nodes(vec![
            make_rect_node(None),
            make_rect_node(None),
            make_rect_node(None),
        ]);

        let delta = compute_scene_diff(Some(&prev), &next);

        assert!(
            delta.is_empty(),
            "Ephemeral-only scenes should produce empty delta"
        );
    }

    /// Test: Mixed keyed + ephemeral → diff only keyed
    #[test]
    fn test_mixed_keyed_ephemeral() {
        let key1 = SceneNodeKey::new(1);
        let key2 = SceneNodeKey::new(2);
        let key3 = SceneNodeKey::new(3);

        let prev = build_scene_with_nodes(vec![
            make_rect_node(Some(key1)),
            make_rect_node(None), // ephemeral
            make_rect_node(Some(key2)),
        ]);

        let next = build_scene_with_nodes(vec![
            make_rect_node(Some(key1)),
            make_rect_node(None), // ephemeral
            make_rect_node(None), // ephemeral
            make_rect_node(Some(key3)),
        ]);

        let delta = compute_scene_diff(Some(&prev), &next);

        // key1 in both → no change
        // key2 only in prev → remove
        // key3 only in next → insert
        // ephemeral nodes ignored

        assert_eq!(delta.inserts.len(), 1);
        assert!(delta.inserts.contains(&key3));
        assert_eq!(delta.removes.len(), 1);
        assert!(delta.removes.contains(&key2));
        assert!(delta.updates.is_empty());
    }

    /// Test: Order preservation (inserts in traversal order)
    #[test]
    fn test_order_preservation() {
        let keys: Vec<SceneNodeKey> = (1..=5).map(SceneNodeKey::new).collect();

        let scene = build_scene_with_nodes(keys.iter().map(|k| make_rect_node(Some(*k))).collect());

        let delta = compute_scene_diff(None, &scene);

        // Inserts should be in traversal order
        assert_eq!(delta.inserts, keys);
    }
}
