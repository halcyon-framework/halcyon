// =============================================================================
// SPEC-HAL-260 §5: PropertyEditor Data Model
// =============================================================================

use crate::core::paint::Color;

/// Value types supported by PropertyEditor.
///
/// SPEC-HAL-260 §5.1: Each variant determines which editor widget
/// is mounted in the value cell (Phase 2+). In Phase 1, all values
/// render as read-only text.
#[derive(Debug, Clone)]
pub enum PropertyValue {
    /// Free-form text.
    String(String),
    /// Integer value.
    Integer(i64),
    /// Floating point value.
    Float(f64),
    /// Boolean toggle.
    Bool(bool),
    /// Choice from fixed options.
    Choice {
        selected: usize,
        options: Vec<String>,
    },
    /// Color value.
    Color(Color),
    /// Key binding (display string, e.g., "Ctrl+S").
    KeyBinding(String),
    /// Read-only display value.
    ReadOnly(String),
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
            PropertyValue::Color(c) => format!(
                "#{:02X}{:02X}{:02X}",
                (c.r * 255.0) as u8,
                (c.g * 255.0) as u8,
                (c.b * 255.0) as u8,
            ),
            PropertyValue::KeyBinding(s) => s.clone(),
            PropertyValue::ReadOnly(s) => s.clone(),
            PropertyValue::Section => String::new(),
        }
    }

    /// Whether this value type is a section header (no value cell).
    pub fn is_section(&self) -> bool {
        matches!(self, PropertyValue::Section)
    }
}

/// A single property in the PropertyEditor tree.
///
/// SPEC-HAL-260 §5.2: Wraps HTS NodeMeta with property-specific metadata.
pub struct PropertyNode {
    /// Stable identifier. Maps 1:1 to NodeMeta.node_id.
    pub node_id: u64,
    /// Display name shown in the name column.
    pub label: String,
    /// Current value and implied editor type.
    pub value: PropertyValue,
    /// Whether the user can edit this property (Phase 2+).
    pub editable: bool,
    /// Parent node_id (None for root-level properties).
    pub parent_id: Option<u64>,
}

/// Data source for PropertyEditor.
///
/// SPEC-HAL-260 §5.3: Consumer implements this to provide property data.
pub trait PropertyDataSource {
    /// Return the full property tree.
    fn properties(&self) -> Vec<PropertyNode>;

    /// Monotonic revision counter. PropertyEditor re-reads
    /// properties() when revision changes.
    fn revision(&self) -> u64;

    /// Called when the user commits an edit (Phase 2+).
    /// Returns true if accepted, false if rejected.
    fn commit(&mut self, node_id: u64, value: PropertyValue) -> bool;
}
