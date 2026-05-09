//! Composition conditions — reserved for future use.
//!
//! Synchronous composition does not require condition tracking.
//! This module is a placeholder for when async composition
//! or layout-dependent sequencing is needed.

/// Placeholder condition type.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Condition {
    /// Widget was successfully created.
    WidgetCreated { widget_id: u64 },

    /// Layout pass completed for a subtree.
    LayoutComplete,
}
