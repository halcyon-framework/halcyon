//! Declarative widget specifications — no IDs.
//!
//! A WidgetSpec describes a widget tree purely by structure.
//! The orchestrator materializes it into real widgets with real IDs.

use serde_json::Value;

/// A single widget in a declarative spec. No IDs.
#[derive(Debug, Clone)]
pub struct WidgetSpec {
    /// Widget type name (e.g., "Label", "TextField", "Flex").
    pub widget_type: String,

    /// Widget configuration (JSON).
    pub config: Value,

    /// Agent hint for this widget.
    pub hint: Option<String>,

    /// Children (recursive).
    pub children: Vec<WidgetSpec>,

    /// Optional user-defined name. Other widgets can reference this widget
    /// via `config.for = ref_name` and the orchestrator resolves the link
    /// after all widgets are materialized (see compose ref/for system).
    pub ref_name: Option<String>,
}
