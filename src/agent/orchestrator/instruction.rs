//! Tower composition instructions.
//!
//! Each variant maps to a composition action the orchestrator
//! can execute against the Wireframe engine.

use serde_json::Value;

/// A single composition instruction.
#[derive(Debug, Clone)]
pub enum Instruction {
    /// Add a widget to the tree.
    AddWidget {
        parent_id: u64,
        widget_type: String,
        config: Value,
        hint: Option<String>,
    },

    /// Remove a widget and its subtree.
    RemoveWidget { widget_id: u64 },

    /// Update widget configuration.
    ConfigureWidget { widget_id: u64, config: Value },

    /// Move a widget to a new parent.
    MoveWidget {
        widget_id: u64,
        new_parent_id: u64,
        index: Option<usize>,
    },

    /// Remove all children of a container.
    ClearChildren { widget_id: u64 },

    /// Set an agent hint on a widget.
    SetHint { widget_id: u64, hint: String },

    /// SPEC-HAL-321: Create a tabbed layout.
    CreateTabLayout {
        parent_id: u64,
        tabs: Vec<String>,
        index: Option<usize>,
    },

    /// SPEC-HAL-321: Create a split layout.
    CreateSplitLayout {
        parent_id: u64,
        orientation: String,
        ratio: Option<f32>,
        index: Option<usize>,
    },

    /// SPEC-HAL-321: Create a form section.
    CreateFormSection {
        parent_id: u64,
        title: String,
        description: Option<String>,
        index: Option<usize>,
    },

    /// SPEC-HAL-321: Create a window region.
    CreateWindowRegion {
        parent_id: u64,
        title: String,
        width: Option<f32>,
        height: Option<f32>,
        index: Option<usize>,
    },

    /// Attach a design annotation.
    Annotate { widget_id: u64, note: String },

    /// Capture a snapshot of the tree.
    Snapshot { name: String },

    /// Set window dimensions.
    SetWindowSize { width: f32, height: f32 },

    /// Get window dimensions.
    GetWindowSize,

    /// Set whether window is resizable.
    SetResizable { resizable: bool },
}
