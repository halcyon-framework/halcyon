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
use crate::model::tabular::column::ColumnId;
use crate::runtime::actions::Shortcut;

// ----------------------------------------------------------------------------
// §5.2 PropertyNode
// ----------------------------------------------------------------------------

/// A single property row in the PropertyEditor tree.
///
/// Tree-structural metadata ONLY — identity, label, parent linkage, section
/// flag. Cell values are NOT carried by PropertyNode; they come from the
/// `CellSource` via `cell(row_id, column_id)` (see
/// `src/engines/cell_source/mod.rs`).
pub struct PropertyNode {
    /// Stable identifier. Maps 1:1 to HTS NodeMeta.node_id.
    pub node_id: u64,
    /// Display name shown in the tree column.
    pub label: String,
    /// Parent node_id (None for root-level properties).
    pub parent_id: Option<u64>,
    /// Section header flag. Section rows have no editable cells; PE Body
    /// paints them with a distinct background per §14.3. Cells for section
    /// rows return `None` from `CellSource::cell()`.
    pub is_section: bool,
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

    /// SPEC-HAL-329 §6.4 (display) + SPEC-HAL-260A §11 (commit gate):
    /// Probe the data source for an existing binding equal to `shortcut`,
    /// excluding the `exclude` cell (the one being edited). Returns a
    /// human-readable conflict message, or `None` when no conflict.
    ///
    /// PE Body uses this two ways:
    ///   - At editor-mount time: wires `KeybindEditor::with_conflict_check`
    ///     so the user SEES the conflict displayed below the value
    ///     (the widget itself does not touch any registry —
    ///     INV-KBE-NO-REGISTRY; the closure does the lookup).
    ///   - Consumers' `commit_cell` may call this to reject the commit
    ///     (return `false`) when the candidate would create a duplicate.
    ///
    /// Default: `None` — no conflicts ever. Consumers that manage a
    /// binding registry (SPEC-HAL-020C) override this to consult it.
    fn keybinding_conflict(
        &self,
        _shortcut: Shortcut,
        _exclude: (u64, ColumnId),
    ) -> Option<String> {
        None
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
