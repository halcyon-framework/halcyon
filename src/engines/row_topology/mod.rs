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
}
