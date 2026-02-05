// List Interaction Policy
//
// DEPRECATED: RFC-HAL-200 supersedes this module with TabularIntentPolicy.
// TabularIntentPolicy (in tabular_view::intent_policy) is the sole interaction
// policy for all tabular consumers. This module will be deleted once all
// consumers are migrated.
//
// Declarative interaction policy layer for List, modeled after TextEditingPolicy.
// This struct describes rules, not state.
//
// ============================================================================
// INVARIANTS (binding)
// ============================================================================
//
// INV-POLICY-STATELESS-1: Policy never stores state.
//   Policy fields are configuration values, not runtime state.
//   Hover, pressed, selection, focus are owned by List, not policy.
//
// INV-POLICY-PURE-1: Policy never mutates List directly.
//   Policy is consulted by List; it does not modify List fields.
//   All state transitions happen in List::handle_event.
//
// INV-POLICY-INTERPRET-1: Policy only interprets input intent.
//   Given an event and current state, policy returns interpretation.
//   E.g., "this click means toggle selection" vs "this click means set selection".
//
// INV-POLICY-OWNERSHIP-1: List remains the sole owner of interaction state.
//   Selection, hover, pressed, focus are List fields.
//   Slots remain dumb—they query List, never store state.
//
// ============================================================================

use crate::widgets::list_state::SelectionMode;

/// Declarative interaction policy for List.
///
/// **DEPRECATED:** RFC-HAL-200 supersedes this with `TabularIntentPolicy`.
/// TODO(RFC-HAL-200): Migrate List (v1) to TabularIntentPolicy, then delete this struct.
///
/// Describes rules for how input events translate to selection, activation,
/// and other interactions. Policy is configuration, not state.
///
/// See invariants INV-POLICY-* above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListInteractionPolicy {
    /// Selection mode: None, Single, or Multi.
    /// Determines how many items can be selected simultaneously.
    pub selection_mode: SelectionMode,

    /// When activation callbacks fire.
    pub activation_mode: ActivationMode,

    /// Whether Shift+click performs range selection.
    pub range_selection: RangeSelectionPolicy,

    /// Whether pointer drag performs range selection.
    pub drag_selection: DragSelectionPolicy,

    /// Whether clicking a subcontrol (e.g., checkbox) selects the item.
    pub subcontrol_policy: SubcontrolPolicy,
}

impl ListInteractionPolicy {
    /// Default policy matching current behavior.
    ///
    /// - Single selection
    /// - Activation on click
    /// - No range selection
    /// - No drag selection
    /// - Subcontrols select item
    pub fn default_single() -> Self {
        Self {
            selection_mode: SelectionMode::Single,
            activation_mode: ActivationMode::OnClick,
            range_selection: RangeSelectionPolicy::Disabled,
            drag_selection: DragSelectionPolicy::Disabled,
            subcontrol_policy: SubcontrolPolicy::ClickSelectsItem,
        }
    }

    /// Multi-selection policy.
    ///
    /// - Multi selection
    /// - Activation on double-click (to distinguish from selection)
    /// - Shift+click range selection
    /// - No drag selection
    /// - Subcontrols do not select item
    pub fn multi() -> Self {
        Self {
            selection_mode: SelectionMode::Multi,
            activation_mode: ActivationMode::OnDoubleClick,
            range_selection: RangeSelectionPolicy::ShiftRange,
            drag_selection: DragSelectionPolicy::Disabled,
            subcontrol_policy: SubcontrolPolicy::ClickDoesNotSelectItem,
        }
    }
}

impl Default for ListInteractionPolicy {
    fn default() -> Self {
        Self::default_single()
    }
}

/// When activation callbacks fire.
///
/// Activation is distinct from selection. Activation typically opens, runs,
/// or invokes the item. Selection marks it for batch operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActivationMode {
    /// Activate on single click (current behavior for single-selection lists).
    #[default]
    OnClick,

    /// Activate on double-click (typical for multi-selection lists).
    OnDoubleClick,

    /// Activation only via explicit keyboard (Enter) or programmatic call.
    ExplicitOnly,
}

/// Whether Shift+click performs range selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RangeSelectionPolicy {
    /// Shift+click has no special behavior.
    #[default]
    Disabled,

    /// Shift+click selects all items from anchor to target.
    ShiftRange,
}

/// Whether pointer drag performs range selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DragSelectionPolicy {
    /// Drag has no selection effect.
    #[default]
    Disabled,

    /// Drag selects range from press point to current pointer.
    RangeOnDrag,
}

/// Whether clicking a subcontrol (checkbox, button inside item) selects the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SubcontrolPolicy {
    /// Clicking anywhere in the item (including subcontrols) selects it.
    #[default]
    ClickSelectsItem,

    /// Clicking subcontrols does not select the item.
    /// Only clicking empty space or explicit selection areas selects.
    ClickDoesNotSelectItem,
}
