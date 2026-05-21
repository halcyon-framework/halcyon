// =============================================================================
// Cell Source — Universal Cell Access for Tabular Data
// =============================================================================
//
// Foundation for widgets that present row-keyed cellular data: PropertyEditor,
// future flat data grids, future spreadsheets. Separates STRUCTURE (which is
// widget-specific — tree topology for PE, flat ordering for a grid, infinite
// addressing for a spreadsheet) from CONTENT (which is universal — cells
// addressed by (row_id, column_id) carrying a value and editability flag).
//
// Three-tier model:
//   - Column = schema. Declared at widget setup. Carries ColumnKind, title,
//     default editability. Lives in the consumer widget's core state.
//   - Row = identity + structure. Widget-specific (e.g., PropertyNode for PE
//     carries tree topology, is_section flag, parent linkage).
//   - Cell = value + per-cell state. UNIVERSAL — defined here.
//     `Cell { value, editable }`. Per-cell editable lets a derived /
//     calculated cell be read-only even when its column says "Data, editable".
//
// Per-cell editable is the ONLY override Cell carries. Permission checks,
// validation results, formatting hints, tooltips, and column-kind echoes are
// kept off Cell — they're either queries (with their own lifecycle, lookup
// path, and caching strategy) or column-level schema (set once at registration).
// Cell is the read-hot path: every paint pass calls `cell()` per visible
// row × per visible column. Cell must stay cheap.

use crate::core::paint::Color;
use crate::core::scene::linear_to_srgb;
use crate::model::tabular::column::ColumnId;
use crate::runtime::actions::Shortcut;

// ----------------------------------------------------------------------------
// PropertyValue — the typed value carried by a Cell.
// ----------------------------------------------------------------------------

/// Value types supported by cell-addressed widgets.
///
/// PE-tailored set for now (text, integer, float, bool, choice, color,
/// keybinding, read-only wrapper). A future consumer that wants typed
/// numeric cells without going through this enum would require a generic
/// `Cell<V>` — explicitly deferred (no consumer yet; generics cascade into
/// every cell handler, editor, paint path).
///
/// Section is NOT a value variant. Section is a row-structural property
/// carried by `PropertyNode.is_section` (PE-specific).
#[derive(Debug, Clone)]
pub enum PropertyValue {
    /// Free-form text. Mounts TextField (SPEC-HAL-013, 014).
    String(String),
    /// Integer value. Mounts TextField (SPEC-HAL-013, 014) with integer
    /// input filter.
    Integer(i64),
    /// Floating point value. Mounts TextField (SPEC-HAL-013, 014) with
    /// numeric input filter.
    Float(f64),
    /// Boolean toggle. Always-mounted Checkbox in PE (§6.2); other widgets
    /// may render their own affordance.
    Bool(bool),
    /// Choice from fixed options. Mounts ComboBox (SPEC-HAL-201–206).
    Choice {
        selected: usize,
        options: Vec<String>,
    },
    /// Color value. Mounts ColorPickerField (SPEC-HAL-272).
    Color(Color),
    /// Key binding. Mounts KeybindEditor (SPEC-HAL-329). Carries the
    /// canonical Shortcut from src/runtime/actions.rs (SPEC-HAL-020A),
    /// not a free-form string. Display uses `Shortcut::to_display_string()`
    /// for `Some` and an empty string for `None` (unbound).
    ///
    /// `Option<Shortcut>` enables the steal-binding UX (JC directive
    /// 2026-05-21): when a shortcut is taken from one cell and assigned
    /// to another, the source cell transitions to `KeyBinding(None)` so
    /// the display honestly reflects "no binding."
    KeyBinding(Option<Shortcut>),
    /// Read-only wrapper. Renders the inner value's display_text() but is
    /// non-editable. Boxed to keep the enum size bounded.
    ReadOnly(Box<PropertyValue>),
}

impl PropertyValue {
    /// Display string for the cell.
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
            PropertyValue::KeyBinding(opt) => match opt {
                Some(s) => s.to_display_string(),
                None => String::new(),
            },
            PropertyValue::ReadOnly(inner) => inner.display_text(),
        }
    }

    /// Whether the variant supports edit. `ReadOnly` is the only non-editable
    /// value-side variant; per-cell editability is layered on top via the
    /// `Cell.editable` flag, and consumer permission gating layers on top
    /// of that (e.g., PE's §13 permission_check).
    pub fn is_editable(&self) -> bool {
        !matches!(self, PropertyValue::ReadOnly(_))
    }
}

// ----------------------------------------------------------------------------
// Cell — value + per-cell state.
// ----------------------------------------------------------------------------

/// A single addressable cell in a row-keyed tabular widget.
///
/// Returned by `CellSource::cell(row_id, column_id)`. `None` from `cell()`
/// signals "no cell exists at this address" — for example, a section /
/// header row that has no value for any column, or a sparse spreadsheet
/// cell that hasn't been written.
#[derive(Debug, Clone)]
pub struct Cell {
    /// Cell value.
    pub value: PropertyValue,
    /// Per-cell editability. The CONSUMER computes this — typically the
    /// column's default editability AND'd with any row-level or cell-level
    /// overrides (e.g., calculated cells are non-editable; locked rows are
    /// non-editable). Consumer-side permission gating (e.g., PE's §13
    /// permission_check) layers on top of this flag.
    pub editable: bool,
}

impl Cell {
    pub fn new(value: PropertyValue, editable: bool) -> Self {
        Self { value, editable }
    }

    /// Convenience constructor: a read-only cell.
    pub fn read_only(value: PropertyValue) -> Self {
        Self {
            value,
            editable: false,
        }
    }
}

// ----------------------------------------------------------------------------
// CellSource trait — the universal cell-access seam.
// ----------------------------------------------------------------------------

/// Widget-agnostic cell access. Any widget that presents row-keyed cells
/// in (row_id, column_id) addressing space consumes a `CellSource`.
///
/// Consumer widgets layer their own structural traits on top:
///   - PE's `PropertyDataSource: CellSource` adds `nodes()` for tree
///     topology and `permission_check()` for the §13 gate.
///   - A future flat data grid would consume `CellSource` directly.
///   - A future spreadsheet would consume `CellSource` directly with
///     sparse storage.
pub trait CellSource {
    /// Read the cell at (row_id, column_id). Returns `None` when no cell
    /// exists at this address.
    fn cell(&self, row_id: u64, column_id: ColumnId) -> Option<Cell>;

    /// Commit a new value to the cell at (row_id, column_id). Returns
    /// `true` to accept, `false` to reject. On rejection, the consumer
    /// widget displays the `validate` error (if any) inline against the
    /// editing cell.
    fn commit_cell(&mut self, row_id: u64, column_id: ColumnId, new_value: PropertyValue) -> bool;

    /// Validate a candidate value before commit. Returns `Ok(())` if valid,
    /// `Err(msg)` if invalid. Default: always valid.
    fn validate(
        &self,
        _row_id: u64,
        _column_id: ColumnId,
        _candidate: &PropertyValue,
    ) -> Result<(), String> {
        Ok(())
    }

    /// Monotonic revision counter. Consumer widgets re-read cells when
    /// revision changes.
    fn revision(&self) -> u64;
}
