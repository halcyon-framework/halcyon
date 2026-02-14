// =============================================================================
// RFC-HAL-256: RowTopologyEngine — Row Topology Interface Contract
// =============================================================================
//
// RowTopologyEngine owns logical row ordering.
// TabularSubstrate remains orchestrator.
// Virtualization will consume topology output.
// Selection will consume topology identity.
//
// No engine may directly mutate another.
//
// =============================================================================
// OWNERSHIP BOUNDARY
// =============================================================================
//
// Responsibilities:
//   - Row identity ordering
//   - Logical row index resolution
//   - Expand/collapse state (future)
//   - Mapping logical → realized rows (future)
//
// Non-Responsibilities (FORBIDDEN):
//   - Column geometry
//   - Selection state
//   - Scroll offset
//   - Virtualization window
//   - Painting
//   - Hit-testing
//
// INVARIANT-RT-1: RowTopologyEngine must not reference column geometry.
// INVARIANT-RT-2: RowTopologyEngine must not own or mutate selection state.
// INVARIANT-RT-3: RowTopologyEngine must not depend on scroll offset.
// INVARIANT-RT-4: RowTopologyEngine must not perform virtualization windowing.
// INVARIANT-RT-5: RowTopologyEngine must not import substrate types.
// =============================================================================

/// Row topology engine.
///
/// RFC-HAL-256: Owns logical row ordering and identity resolution.
/// Extraction boundary: substrate delegates row ordering questions here;
/// virtualization and selection consume topology output as read-only input.
///
/// Currently a placeholder — contract defined, no logic extracted yet.
#[derive(Debug)]
pub(crate) struct RowTopologyEngine {}

impl RowTopologyEngine {
    /// Create an empty row topology engine.
    pub(crate) fn new() -> Self {
        Self {}
    }

    /// Number of logical rows in the topology.
    ///
    /// Placeholder: returns 0 until row logic is extracted.
    pub(crate) fn row_count(&self) -> usize {
        0
    }

    /// Logical row count (query surface for substrate delegation).
    ///
    /// Passthrough: substrate injects the current count; topology engine
    /// sits in the query path so future extraction can intercept here.
    pub(crate) fn logical_row_count(&self, substrate_count: usize) -> usize {
        substrate_count
    }

    /// Compute the effective row count for sorted index generation.
    ///
    /// Passthrough: substrate injects base_row_count and tree_active flag;
    /// topology engine sits in the decision path so future extraction can
    /// intercept here without changing substrate code.
    pub(crate) fn compute_sorted_row_count(
        &self,
        base_row_count: usize,
        _tree_active: bool,
    ) -> usize {
        base_row_count
    }

    /// Whether the viewport should be realized this frame.
    ///
    /// Passthrough: returns the virtualization_dirty flag as-is.
    /// Structural anchor for future ownership of realization gating.
    pub(crate) fn should_realize(&self, virtualization_dirty: bool) -> bool {
        virtualization_dirty
    }

    /// Post-realization hook.
    ///
    /// No-op: exists as structural anchor for future ownership.
    /// Will eventually track realization state within the engine.
    pub(crate) fn on_realized(&mut self) {}

    /// Validate that sorted indices form a valid permutation of 0..row_count.
    ///
    /// INVARIANT-RT-6: May validate row ordering but must not mutate row storage.
    /// INVARIANT-RT-7: Must not read geometry or scroll state.
    /// INVARIANT-RT-8: Validation must be pure (no side effects).
    pub(crate) fn validate_permutation(&self, indices: &[usize], row_count: usize) {
        debug_assert_eq!(
            indices.len(),
            row_count,
            "INV-TV-ORDERING-PERMUTATION: length mismatch"
        );

        #[cfg(debug_assertions)]
        {
            let mut seen = vec![false; row_count];
            for &i in indices {
                assert!(
                    i < row_count,
                    "INV-TV-ORDERING-PERMUTATION: index out of range"
                );
                assert!(!seen[i], "INV-TV-ORDERING-PERMUTATION: duplicate index");
                seen[i] = true;
            }
        }
    }
}
