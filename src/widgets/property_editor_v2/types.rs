// =============================================================================
// SPEC-HAL-260A §5: PropertyEditor Data Model
// =============================================================================
//
// PropertyValue and Cell + the CellSource trait live in
// `src/engines/cell_source/mod.rs` — universal cell-access foundation
// shared with future tabular widgets (flat data grids, spreadsheets).
//
// This file holds the PE-specific types:
//   - PropertyNode: tree-structural row metadata (node_id, label, parent
//     linkage, section flag). NO value — values come from the CellSource
//     via cell(row_id, column_id).
//   - PropertyDataSource: extends CellSource with tree topology (nodes())
//     and the §13 permission gate.
//   - ColumnKind, EditExitReason, AdvanceDirection, PermissionQuery /
//     PermissionAction / PermissionResult.

use crate::engines::cell_source::CellSource;

// ----------------------------------------------------------------------------
// §5.2 PropertyNode + §5.5.1 PropertyNodeKind
// ----------------------------------------------------------------------------

/// PE-specific row archetype (SPEC-HAL-260A §5.5.1). Finer-grained than
/// the core binary `RowArchetype { Data, Band }` — PE distinguishes two
/// visual band levels (Section and SubSection) that paint with distinct
/// backgrounds. PE's `PropertyDataSource` impl projects this to the core
/// `RowArchetype` at the trait boundary: `Section` and `SubSection` both
/// map to `RowArchetype::Band`; `Data` maps to `RowArchetype::Data`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PropertyNodeKind {
    /// A property row hosting cells. `CellSource::cell()` returns `Some`
    /// per Data column when the consumer populates. Cell-mode focus,
    /// selection, and edit apply.
    Data,
    /// A top-level grouping band. No cells. Paints with
    /// `list_colors.header_background`. May host a disclosure toggle.
    Section,
    /// A nested grouping band within a Section. No cells. Paints with
    /// `list_colors.subheader_background`. INV-ARCHETYPE-HIERARCHY
    /// (§5.5.1): `parent_id` must resolve to a `Section` node — no
    /// SubSection at root, no SubSection under a Data row, no SubSection
    /// nested under another SubSection.
    SubSection,
}

/// A single property row in the PropertyEditor tree.
///
/// Tree-structural metadata ONLY — identity, label, parent linkage, row
/// archetype. Cell values are NOT carried by PropertyNode; they come from
/// the `CellSource` via `cell(row_id, column_id)` (see
/// `src/engines/cell_source/mod.rs`).
pub struct PropertyNode {
    /// Stable identifier. Maps 1:1 to HTS NodeMeta.node_id.
    pub node_id: u64,
    /// Display name shown in the tree column.
    pub label: String,
    /// Parent node_id (None for root-level properties).
    pub parent_id: Option<u64>,
    /// Row archetype (SPEC-HAL-260A §5.5.1). Governs paint, hit-test,
    /// focus, navigation, selection, and edit behavior. PE's
    /// `PropertyDataSource` impl projects this to the core `RowArchetype`
    /// (`{Data, Band}`) at the `CellSource::row_archetype` trait boundary.
    pub kind: PropertyNodeKind,
}

// ----------------------------------------------------------------------------
// §5.3 PropertyDataSource trait
// ----------------------------------------------------------------------------

/// Data source for PropertyEditor.
///
/// Extends `CellSource` (universal cell access — `cell()`, `commit_cell()`,
/// `validate()`, `revision()`) with PE-specific concerns: tree topology
/// (`nodes()`) and the §13 permission gate.
pub trait PropertyDataSource: CellSource {
    /// Return the full property tree (rows as PropertyNode topology). Cell
    /// values come separately via `CellSource::cell()`.
    fn nodes(&self) -> Vec<PropertyNode>;

    /// Per-cell permission gate. Default: always permit (preserves today's
    /// behavior for callers that have not opted into the access policy).
    fn permission_check(&self, _query: PermissionQuery) -> PermissionResult {
        PermissionResult::Permit
    }
}

// ----------------------------------------------------------------------------
// §5.4 ColumnKind
// ----------------------------------------------------------------------------

/// Column classification for cell-mode addressing and editability rules.
///
/// `#[non_exhaustive]` per SPEC-HAL-260A §5.4: future widening (e.g.,
/// `Indicator`, `Action`, `Name`) must not break trait users.
#[non_exhaustive]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ColumnKind {
    /// Holds property values; subject to per-cell editability.
    Data,
    /// Structural or informational (tree label, future Indicator / Action
    /// columns). Not editable. May render disclosure toggles. May be a
    /// cursor target on Section rows.
    NonData,
}

// ----------------------------------------------------------------------------
// §5.5 EditExitReason / AdvanceDirection
// ----------------------------------------------------------------------------

/// Why an active edit session terminated. Carried in the
/// `on_exit(EditExitReason, Option<PropertyValue>)` callback signaled by
/// the editor (or by PE itself in the ForcedCancel path).
#[derive(Copy, Clone, Debug)]
pub enum EditExitReason {
    /// Editor signaled value should be committed.
    Commit,
    /// Editor signaled value should be discarded (Escape path).
    Cancel,
    /// Editor signaled commit and request cell-mode advance.
    CommitAndAdvance { direction: AdvanceDirection },
    /// Editor was forcibly unmounted by PE (e.g., blur policy = Cancel,
    /// data revision changed mid-edit).
    ForcedCancel,
}

/// Direction of cell-mode advance after CommitAndAdvance.
#[derive(Copy, Clone, Debug)]
pub enum AdvanceDirection {
    Next,
    Previous,
}

// ----------------------------------------------------------------------------
// §5.6 Permission types
// ----------------------------------------------------------------------------

/// Query passed to `PropertyDataSource::permission_check`.
pub struct PermissionQuery {
    pub row_id: u64,
    /// `None` when the action is row-wide (Focus, Select, Tree). `Some(idx)`
    /// when the action is cell-specific (Edit, Activate).
    pub column_index: Option<usize>,
    pub action: PermissionAction,
}

/// Action being checked. `#[non_exhaustive]` per SPEC-HAL-260A §5.6: the
/// access policy port (deferred per §16) extends this enum without breaking
/// callers.
#[non_exhaustive]
#[derive(Copy, Clone, Debug)]
pub enum PermissionAction {
    /// Move focus to the cell / row.
    Focus,
    /// Select the row.
    Select,
    /// Begin an edit session.
    Edit,
    /// Activate (e.g., toggle Bool, expand Section).
    Activate,
    /// Extend selection via drag.
    DragExtend,
    /// Tree-structural action (expand / collapse).
    Tree,
}

/// Permission gate result.
#[derive(Copy, Clone, Debug)]
pub enum PermissionResult {
    Permit,
    Deny,
}
