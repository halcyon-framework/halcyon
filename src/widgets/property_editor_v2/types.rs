// =============================================================================
// SPEC-HAL-260A §5: PropertyEditor Data Model
// =============================================================================
//
// PropertyValue carries over from SPEC-HAL-260 with two variant signature
// updates per §5.1:
//   * KeyBinding now carries the canonical Shortcut from SPEC-HAL-020A
//     (src/runtime/actions.rs), not a free-form string.
//   * ReadOnly wraps another PropertyValue (Boxed for size).
//
// PropertyNode is verbatim carryover.
//
// PropertyDataSource is slimmer than SPEC-HAL-260's trait: no separate
// commit(), no value_columns(), no cell_value(). Permission gate is added.
// Old PE module retains the old trait — T2 does not touch it.
//
// §5.4-§5.6 introduce ColumnKind, EditExitReason, AdvanceDirection, and the
// permission types.

use crate::core::paint::Color;
use crate::core::scene::linear_to_srgb;
use crate::runtime::actions::Shortcut;

// ----------------------------------------------------------------------------
// §5.1 PropertyValue
// ----------------------------------------------------------------------------

/// Value types supported by PropertyEditor.
///
/// Each variant determines which editor widget mounts in the value cell.
/// `Bool` is always-mounted (Checkbox, §6.2); the other editable variants
/// mount on demand via the active edit session (§6.1).
#[derive(Debug, Clone)]
pub enum PropertyValue {
    /// Free-form text. Mounts TextField (SPEC-HAL-013, 014).
    String(String),
    /// Integer value. Mounts SpinBox (SPEC-HAL-212).
    Integer(i64),
    /// Floating point value. Mounts SpinBox (SPEC-HAL-212).
    Float(f64),
    /// Boolean toggle. Always-mounted Checkbox (§6.2).
    Bool(bool),
    /// Choice from fixed options. Mounts ComboBox (SPEC-HAL-201–206).
    Choice {
        selected: usize,
        options: Vec<String>,
    },
    /// Color value. Mounts ColorPickerField (SPEC-HAL-272).
    Color(Color),
    /// Key binding. Mounts KeybindEditor (SPEC-HAL-329).
    ///
    /// SPEC-HAL-260A §5.1: carries the canonical `Shortcut` from
    /// `src/runtime/actions.rs` (Action System, SPEC-HAL-020A), NOT a
    /// free-form string. Display uses `Shortcut::to_display_string()`.
    KeyBinding(Shortcut),
    /// Read-only wrapper. Renders the inner value's display_text() but is
    /// non-editable. Boxed to keep the enum size bounded.
    ReadOnly(Box<PropertyValue>),
    /// Section header (group label, no value). No editor.
    Section,
}

impl PropertyValue {
    /// Display string for the value column.
    pub fn display_text(&self) -> String {
        match self {
            PropertyValue::String(s) => s.clone(),
            PropertyValue::Integer(n) => n.to_string(),
            PropertyValue::Float(f) => format!("{:.2}", f),
            PropertyValue::Bool(b) => {
                if *b {
                    "Yes".to_string()
                } else {
                    "No".to_string()
                }
            }
            PropertyValue::Choice { selected, options } => {
                options.get(*selected).cloned().unwrap_or_default()
            }
            PropertyValue::Color(c) => {
                // Color stores linear RGB internally; convert to sRGB for hex.
                let r = linear_to_srgb(c.r);
                let g = linear_to_srgb(c.g);
                let b = linear_to_srgb(c.b);
                format!(
                    "#{:02X}{:02X}{:02X}",
                    (r * 255.0).round().clamp(0.0, 255.0) as u8,
                    (g * 255.0).round().clamp(0.0, 255.0) as u8,
                    (b * 255.0).round().clamp(0.0, 255.0) as u8,
                )
            }
            PropertyValue::KeyBinding(s) => s.to_display_string(),
            PropertyValue::ReadOnly(inner) => inner.display_text(),
            PropertyValue::Section => String::new(),
        }
    }

    /// Whether the variant supports edit.
    ///
    /// SPEC-HAL-260A §5.1: Section and ReadOnly are non-editable; all other
    /// variants are editable when the per-cell permission gate (§13) permits.
    pub fn is_editable(&self) -> bool {
        !matches!(self, PropertyValue::Section | PropertyValue::ReadOnly(_))
    }

    /// Whether this value type is a section header.
    pub fn is_section(&self) -> bool {
        matches!(self, PropertyValue::Section)
    }
}

// ----------------------------------------------------------------------------
// §5.2 PropertyNode (carried over from SPEC-HAL-260)
// ----------------------------------------------------------------------------

/// A single property in the PropertyEditor tree.
///
/// One node per row. Holds the node's identity, parent linkage, the column-0
/// value, and editable flag. Mapping to multi-column layouts is handled by
/// the policy / column model (not in this file).
pub struct PropertyNode {
    /// Stable identifier. Maps 1:1 to HTS NodeMeta.node_id.
    pub node_id: u64,
    /// Display name shown in the name column.
    pub label: String,
    /// Current value (column 0).
    pub value: PropertyValue,
    /// Whether the user can edit this property at all (subject to the
    /// per-cell permission gate at §13).
    pub editable: bool,
    /// Parent node_id (None for root-level properties).
    pub parent_id: Option<u64>,
}

// ----------------------------------------------------------------------------
// §5.3 PropertyDataSource trait
// ----------------------------------------------------------------------------

/// Data source for PropertyEditor.
///
/// SPEC-HAL-260A §5.3: slimmer than the prior SPEC-HAL-260 trait — no
/// separate `commit(...)`, no `value_columns()`, no `cell_value(...)`.
/// Column layout is governed by the policy / column model, not by the
/// data source.
pub trait PropertyDataSource {
    /// Return the full property tree.
    fn properties(&self) -> Vec<PropertyNode>;

    /// Monotonic revision counter. PropertyEditor re-reads `properties()`
    /// when revision changes.
    fn revision(&self) -> u64;

    /// Commit a value edit for a specific cell. Returns `true` to accept,
    /// `false` to reject. On rejection, PE displays the `validate` error
    /// (if any) inline against the editing cell.
    fn commit_cell(&mut self, row_id: u64, column_index: usize, new_value: PropertyValue) -> bool;

    /// Validate a candidate value before commit. Returns `Ok(())` if valid,
    /// `Err(msg)` if invalid. Default: always valid.
    fn validate(
        &self,
        _row_id: u64,
        _column_index: usize,
        _candidate: &PropertyValue,
    ) -> Result<(), String> {
        Ok(())
    }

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
