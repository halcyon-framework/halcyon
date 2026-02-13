// =============================================================================
// RFC-HAL-257: VirtualizationEngine — Virtualization Interface Contract
// =============================================================================
//
// VirtualizationEngine owns visible row windowing.
// TabularSubstrate remains orchestrator.
// Topology output is consumed as read-only input (future).
// Selection observes virtualization boundaries (future).
//
// No engine may directly mutate another.
//
// =============================================================================
// OWNERSHIP BOUNDARY
// =============================================================================
//
// Responsibilities:
//   - Visible row range computation
//   - Viewport-to-row mapping
//   - Row realization windowing (future)
//
// Non-Responsibilities (FORBIDDEN):
//   - Column geometry
//   - Selection state
//   - Scroll offset ownership
//   - Row ordering decisions (consumes topology output only)
//   - Painting
//   - Hit-testing
//
// INVARIANT-VZ-1: VirtualizationEngine must not reference column geometry.
// INVARIANT-VZ-2: VirtualizationEngine must not own or mutate selection state.
// INVARIANT-VZ-3: VirtualizationEngine must not own scroll offset.
// INVARIANT-VZ-4: VirtualizationEngine must not decide row ordering
//                 (consumes topology output only in future).
// INVARIANT-VZ-5: VirtualizationEngine must not import substrate or widget types.
// =============================================================================

/// Virtualization engine.
///
/// RFC-HAL-257: Owns visible row windowing and viewport-to-row mapping.
/// Extraction boundary: substrate delegates row realization windowing here;
/// topology provides ordering, virtualization produces the visible slice.
///
/// Currently a placeholder — contract defined, no logic extracted yet.
#[derive(Debug)]
pub(crate) struct VirtualizationEngine {}

impl VirtualizationEngine {
    /// Create an empty virtualization engine.
    pub(crate) fn new() -> Self {
        Self {}
    }

    /// Visible row range in the topology.
    ///
    /// Placeholder: returns (0, 0) until realization logic is extracted.
    pub(crate) fn visible_range(&self) -> (usize, usize) {
        (0, 0)
    }

    /// Visible range query surface for substrate delegation.
    ///
    /// Passthrough: substrate injects the current start/end; virtualization
    /// engine sits in the query path so future extraction can intercept here.
    pub(crate) fn visible_range_from(&self, start: usize, end: usize) -> (usize, usize) {
        (start, end)
    }
}
