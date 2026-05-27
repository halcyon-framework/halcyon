// =============================================================================
// CellMechanicsSubstrate — Cell mechanics atop a hierarchical substrate
// =============================================================================
//
// Substrate-level engine composing `HierarchicalTabularSubstrate` (HTS) and
// extending it with the cell-bearing-widget mechanics that PE v2 currently
// owns internally: realized-cell content cache, cell-paint dispatch,
// always-mounted-editor reconciliation, edit-session lifecycle,
// per-variant editor construction, cell-mode hit-test, cell-mode focus,
// edit-mode keyboard routing, permission enforcement, validation feedback,
// content-width measurement. Extraction lands incrementally across the
// follow-up tasks; PE v2 internals migrate to read through CMS, then
// TreeView wires as the second consumer.
//
// Composition over subsumption: CMS owns an HTS field. HTS remains an
// independent engine for any consumer that wants topology + virtualization
// without cell mechanics. CMS is a higher-level engine that adds the
// cell-mechanics layer on top.
//
// Generic parameter over substrate trait is the right end-state for when
// ListView (flat substrate) and TabularView consume CMS. V1 hard-codes HTS
// — premature generics carry an ergonomic cost. Generalization arrives
// with the third consumer.
//
// Non-goals (same as HTS — SPEC-HAL-259 §13): no rendering API, no UI
// events, no gesture handling. Those belong to consumer widget bodies.
//
// INV-CMS-001: HTS is owned. No alias, no shared reference. All HTS
//              access from CMS consumers routes through `hts()` /
//              `hts_mut()`.
// INV-CMS-002: No widget, layout, or rendering dependency. Engine tier
//              only — same constraint that governs HTS, ColumnGeometryEngine,
//              and the others under `src/engines/`.

use crate::engines::hierarchical::HierarchicalTabularSubstrate;

/// CellMechanicsSubstrate — composes HTS, adds cell-mechanics state.
///
/// At this stage the struct is empty beyond the HTS composition. Subsequent
/// extraction tasks add fields one mechanism at a time, each landing with
/// its PE v2 rewire so the test suite stays green throughout the migration.
pub struct CellMechanicsSubstrate {
    hts: HierarchicalTabularSubstrate,
}

impl CellMechanicsSubstrate {
    /// Construct a new CMS with a default-initialized HTS.
    pub fn new() -> Self {
        Self {
            hts: HierarchicalTabularSubstrate::new(),
        }
    }

    /// Read access to the composed HTS.
    pub fn hts(&self) -> &HierarchicalTabularSubstrate {
        &self.hts
    }

    /// Mutable access to the composed HTS. Consumer widgets that need to
    /// mutate HTS (set columns, set tree data, set viewport height, etc.)
    /// route through this accessor.
    pub fn hts_mut(&mut self) -> &mut HierarchicalTabularSubstrate {
        &mut self.hts
    }
}

impl Default for CellMechanicsSubstrate {
    fn default() -> Self {
        Self::new()
    }
}
