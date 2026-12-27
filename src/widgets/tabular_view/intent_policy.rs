//! Pure translation of semantic tabular input into passive intents.
//!
//! [`TabularIntentPolicy`] reads configuration and a caller-supplied context, without
//! owning selection, focus, drag state, geometry, event phases or input capture. The
//! widget supplies hit identities and pre-resolved navigation targets and decides how
//! to apply returned requests. HAL347 consumers retain their own interaction-model
//! configuration lock; the raw policy value does not implement that lock.

use super::{
    intents::{ActivationIntent, ExpansionIntent, SelectionIntent, TabularIntent},
    row::RowId,
};
use crate::core::{
    event::{KeyCode, Modifiers},
    ordered_selection::{SelectionInteractionModel, SelectionMode},
};

// Raw interpretation choices.

/// Selects pointer activation requests; it does not install or invoke a callback.
///
/// Enter handling is independent of this choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationMode {
    /// Plain permitted clicks may emit activation after selection.
    OnClick,
    /// Double-click may emit activation unless detail expansion takes priority.
    OnDoubleClick,
    /// Suppresses click/double-click activation; explicit keyboard requests remain possible.
    ExplicitOnly,
}

/// Controls Shift range interpretation for click/navigation selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangePolicy {
    /// Shift follows the ordinary single-row path.
    Disabled,
    /// Shift may extend a range when the selection mode is Multi.
    ShiftRange,
}

/// Controls the request returned for a semantic drag move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragPolicy {
    /// DragMove emits no selection request.
    Disabled,
    /// DragMove emits `ExtendToRow`, independently of selection mode or context.
    RangeOnDrag,
}

/// Controls whether a semantic subcontrol click reaches row selection interpretation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubcontrolBehavior {
    /// Allows subcontrol clicks through the ordinary row-click rules.
    ClickSelectsRow,
    /// Returns no click intents for subcontrol hits before checking selection or modifiers.
    ClickDoesNotSelectRow,
}

// SPEC-HAL-200 INV-INTENT-IDENTITY-1 (draft) makes hit rows identities resolved by the caller.
// Widgets supply semantic inputs and a read-only context.

/// Semantic input supplied by the widget after routing and hit classification.
///
/// It carries no event phase, repeat/capture admission or geometry. The caller retains
/// those checks and the lifetime of pointer/drag state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntentInput {
    /// A classified row click.
    Click {
        /// Hit row identity.
        target:        RowId,
        /// Modifier snapshot used for Ctrl/Meta-before-Shift precedence.
        modifiers:     Modifiers,
        /// Whether the hit is classified as a row subcontrol.
        is_subcontrol: bool,
    },
    /// A classified double-click; detail expansion can take priority.
    DoubleClick {
        /// Hit row identity.
        target: RowId,
    },
    /// Beginning of caller-owned drag state; the policy returns no intent.
    DragStart {
        /// Initial drag row identity, currently unused by interpretation.
        target:    RowId,
        /// Initial modifier snapshot, currently unused by interpretation.
        modifiers: Modifiers,
    },
    /// A drag target used by the configured range-drag policy.
    DragMove {
        /// Current range-extension target.
        target: RowId,
    },
    /// End of caller-owned drag state; the policy returns no intent.
    DragEnd,
    /// A key supplied for semantic interpretation, without routing/phase admission.
    KeyPress {
        /// Key to interpret; unhandled values produce no requests.
        key:       KeyCode,
        /// Modifier snapshot used by navigation selection.
        modifiers: Modifiers,
    },
}

// SPEC-HAL-200 INV-INTENT-SEMANTIC-1 (draft) accepts interpreted input and context without geometry.
/// A read-only interpretation snapshot supplied by the consumer.
///
/// It does not grant framework focus or capture. Navigation expects `focused_row`
/// to contain the target already resolved by the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntentContext {
    /// Caller-reported focus state; current interpretation does not consult this field.
    pub focused:              bool,
    /// Caller-reported anchor presence; current interpretation does not consult it.
    pub has_anchor:           bool,
    /// Editing state consulted only by the Escape branch.
    pub is_editing:           bool,
    /// Focused row or pre-resolved navigation target, depending on the input.
    pub focused_row:          Option<RowId>,
    /// Current detail-expansion state used by `h`/`l` fall-through decisions.
    pub focused_row_expanded: bool,
}

impl IntentContext {
    /// Constructs an ordinary public context with false flags and no focused row.
    ///
    /// The name is a convenience; the method is not test-only and grants no input authority.
    pub fn default_test() -> Self {
        Self {
            focused:              false,
            has_anchor:           false,
            is_editing:           false,
            focused_row:          None,
            focused_row_expanded: false,
        }
    }
}

// SPEC-HAL-200 INV-INTENT-STATELESS-1 and FORBID-INTENT-3 (draft) keep only configuration here.
// Presets and pure interpretation; consumers own state and admission.

/// Raw configuration for stateless semantic input interpretation.
///
/// HAL347 consumers configure it before their interaction-model lock and own lock
/// enforcement. The fields remain ordinary public values; this type has no runtime
/// selection, focus, anchor, hover or drag state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabularIntentPolicy {
    /// Selection-mode guard for clicks, navigation and ordinary Space handling.
    pub selection_mode:      SelectionMode,
    /// Pointer activation choice; Enter activation is not gated by this field.
    pub activation_mode:     ActivationMode,
    /// Shift range behavior when Multi selection is active.
    pub range_selection:     RangePolicy,
    /// DragMove behavior, independent of selection-mode checks.
    pub drag_selection:      DragPolicy,
    /// Subcontrol-click admission before the other click rules.
    pub subcontrol_behavior: SubcontrolBehavior,
    /// Immediate/transactional declaration used by consumers; `interpret` does not branch on it.
    pub interaction_model:   SelectionInteractionModel,
    /// Enables detail expansion on double-click/Enter/Space and `h`/`l`, with `i` activation.
    pub expansion_enabled:   bool,
}

impl TabularIntentPolicy {
    /// Returns Single selection, click activation, no range/drag and immediate interaction.
    ///
    /// Subcontrol clicks select rows; detail expansion is disabled.
    pub fn single() -> Self {
        Self {
            selection_mode:      SelectionMode::Single,
            activation_mode:     ActivationMode::OnClick,
            range_selection:     RangePolicy::Disabled,
            drag_selection:      DragPolicy::Disabled,
            subcontrol_behavior: SubcontrolBehavior::ClickSelectsRow,
            interaction_model:   SelectionInteractionModel::Immediate,
            expansion_enabled:   false,
        }
    }

    /// Returns Multi selection, double-click activation, Shift range and range drag.
    ///
    /// Subcontrol clicks are excluded, interaction is immediate and detail expansion is disabled.
    pub fn multi() -> Self {
        Self {
            selection_mode:      SelectionMode::Multi,
            activation_mode:     ActivationMode::OnDoubleClick,
            range_selection:     RangePolicy::ShiftRange,
            drag_selection:      DragPolicy::RangeOnDrag,
            subcontrol_behavior: SubcontrolBehavior::ClickDoesNotSelectRow,
            interaction_model:   SelectionInteractionModel::Immediate,
            expansion_enabled:   false,
        }
    }

    /// Returns no selection, explicit-only activation, no range/drag and immediate interaction.
    ///
    /// Subcontrol clicks are allowed but the click selection guard still returns no intents;
    /// explicit Enter may activate the supplied focused row. Detail expansion is disabled.
    pub fn focus_only() -> Self {
        Self {
            selection_mode:      SelectionMode::None,
            activation_mode:     ActivationMode::ExplicitOnly,
            range_selection:     RangePolicy::Disabled,
            drag_selection:      DragPolicy::Disabled,
            subcontrol_behavior: SubcontrolBehavior::ClickSelectsRow,
            interaction_model:   SelectionInteractionModel::Immediate,
            expansion_enabled:   false,
        }
    }

    /// Translates one semantic input into ordered passive requests without mutating state.
    ///
    /// Clicks check subcontrols and selection mode, then Ctrl/Meta before Shift; an ordinary
    /// click selects before optional activation. Double-click prefers detail expansion.
    /// DragStart/DragEnd are empty; configured range DragMove ignores mode/context guards.
    /// Navigation uses the caller's pre-resolved row, with Ctrl/Meta suppressing selection
    /// before Shift range handling. Enter requests expansion or activation. Escape is empty
    /// while editing and otherwise requests clear; Space follows expansion/selection rules.
    /// Expansion-enabled `h`/`l` request only a state change, and `i` requests activation.
    ///
    /// The `focused` and `has_anchor` context flags are not consulted. This method neither
    /// admits framework input nor executes requests; callers own routing and application.
    // SPEC-HAL-200 INV-INTENT-PURE-1 (draft) produces intent values without applying them.
    pub fn interpret(&self, event: &IntentInput, context: &IntentContext) -> Vec<TabularIntent> {
        match event {
            IntentInput::Click {
                target,
                modifiers,
                is_subcontrol,
            } => self.interpret_click(*target, *modifiers, *is_subcontrol),
            IntentInput::DoubleClick { target } => self.interpret_double_click(*target),
            IntentInput::DragStart { .. } => {
                // SPEC-HAL-200 INV-INTENT-OWNERSHIP-1 (draft) leaves active drag state with the widget.
                // SPEC-HAL-200 §8.5: Drag state (active, anchor) is owned by the widget.
                // DragStart does not produce selection intents from the policy.
                Vec::new()
            }
            IntentInput::DragMove { target } => self.interpret_drag_move(*target),
            IntentInput::DragEnd => Vec::new(),
            IntentInput::KeyPress { key, modifiers } => self.interpret_key_press(*key, *modifiers, context),
        }
    }

    // Pointer selection checks subcontrols, selection mode, then modifiers.

    fn interpret_click(&self, target: RowId, modifiers: Modifiers, is_subcontrol: bool) -> Vec<TabularIntent> {
        // §8.3 Subcontrol Click
        if is_subcontrol && self.subcontrol_behavior == SubcontrolBehavior::ClickDoesNotSelectRow {
            return Vec::new();
        }

        // SelectionMode::None → no selection intents
        if self.selection_mode == SelectionMode::None {
            return Vec::new();
        }

        let is_ctrl_or_cmd = modifiers.ctrl || modifiers.meta;
        let is_shift = modifiers.shift;

        let mut intents = Vec::new();

        if is_ctrl_or_cmd {
            // §8.3 Ctrl/Cmd+Click
            intents.push(TabularIntent::Selection(SelectionIntent::ToggleRow { row_id: target }));
        } else if is_shift {
            // §8.3 Shift+Click
            match (self.range_selection, self.selection_mode) {
                (RangePolicy::Disabled, _) => {
                    // Same as plain click
                    intents.push(TabularIntent::Selection(SelectionIntent::SelectRow { row_id: target }));
                }
                (RangePolicy::ShiftRange, SelectionMode::None) => {
                    // No effect (already handled above, but defensive)
                }
                (RangePolicy::ShiftRange, SelectionMode::Single) => {
                    // Range not meaningful for single
                    intents.push(TabularIntent::Selection(SelectionIntent::SelectRow { row_id: target }));
                }
                (RangePolicy::ShiftRange, SelectionMode::Multi) => {
                    intents.push(TabularIntent::Selection(SelectionIntent::ExtendToRow { row_id: target }));
                }
            }
        } else {
            // §8.3 Plain Click (no modifiers)
            intents.push(TabularIntent::Selection(SelectionIntent::SelectRow { row_id: target }));

            // Activation on plain click only
            if self.activation_mode == ActivationMode::OnClick {
                intents.push(TabularIntent::Activation(ActivationIntent::Activate { row_id: target }));
            }
        }

        intents
    }

    fn interpret_double_click(&self, target: RowId) -> Vec<TabularIntent> {
        // SPEC-HAL-313: Expansion takes priority over activation on double-click.
        if self.expansion_enabled {
            vec![TabularIntent::Expansion(ExpansionIntent::Toggle { row_id: target })]
        } else if self.activation_mode == ActivationMode::OnDoubleClick {
            vec![TabularIntent::Activation(ActivationIntent::Activate { row_id: target })]
        } else {
            Vec::new()
        }
    }

    // Drag lifecycle state is external; only DragMove produces a range request.

    fn interpret_drag_move(&self, target: RowId) -> Vec<TabularIntent> {
        match self.drag_selection {
            DragPolicy::Disabled => Vec::new(),
            DragPolicy::RangeOnDrag => {
                vec![TabularIntent::Selection(SelectionIntent::ExtendToRow { row_id: target })]
            }
        }
    }

    // Keyboard requests use the caller's current/pre-resolved focused row.

    fn interpret_key_press(&self, key: KeyCode, modifiers: Modifiers, context: &IntentContext) -> Vec<TabularIntent> {
        match key {
            // Navigation targets have already been resolved by the caller; j/k use the same path.
            KeyCode::Up
            | KeyCode::Down
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::PageUp
            | KeyCode::PageDown
            | KeyCode::Character('j')
            | KeyCode::Character('k') => self.interpret_navigation(modifiers, context),

            // Enter: expansion toggle (if enabled) or activation
            KeyCode::Enter => {
                if let Some(row_id) = context.focused_row {
                    if self.expansion_enabled {
                        vec![TabularIntent::Expansion(ExpansionIntent::Toggle { row_id })]
                    } else {
                        vec![TabularIntent::Activation(ActivationIntent::Activate { row_id })]
                    }
                } else {
                    Vec::new()
                }
            }

            // The edit owner handles Escape while editing; otherwise request selection clear.
            KeyCode::Escape => {
                if context.is_editing {
                    Vec::new()
                } else {
                    vec![TabularIntent::Selection(SelectionIntent::ClearSelection)]
                }
            }

            // Space: expansion toggle (if enabled) or selection toggle
            KeyCode::Space => {
                if self.expansion_enabled {
                    if let Some(row_id) = context.focused_row {
                        vec![TabularIntent::Expansion(ExpansionIntent::Toggle { row_id })]
                    } else {
                        Vec::new()
                    }
                } else {
                    self.interpret_space(context)
                }
            }

            // An already-collapsed row leaves h without a policy request.
            KeyCode::Character('h') if self.expansion_enabled => {
                if let Some(row_id) = context.focused_row {
                    if context.focused_row_expanded {
                        vec![TabularIntent::Expansion(ExpansionIntent::Collapse { row_id })]
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                }
            }

            // An already-expanded row leaves l without a policy request.
            KeyCode::Character('l') if self.expansion_enabled => {
                if let Some(row_id) = context.focused_row {
                    if !context.focused_row_expanded {
                        vec![TabularIntent::Expansion(ExpansionIntent::Expand { row_id })]
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                }
            }

            // If delivered here with expansion enabled, i requests activation.
            KeyCode::Character('i') if self.expansion_enabled => {
                if let Some(row_id) = context.focused_row {
                    vec![TabularIntent::Activation(ActivationIntent::Activate { row_id })]
                } else {
                    Vec::new()
                }
            }

            // All other keys: no intent from the policy
            _ => Vec::new(),
        }
    }

    // Use the pre-resolved target; Ctrl/Meta takes precedence over Shift in this policy.
    fn interpret_navigation(&self, modifiers: Modifiers, context: &IntentContext) -> Vec<TabularIntent> {
        if self.selection_mode == SelectionMode::None {
            return Vec::new();
        }

        let Some(row_id) = context.focused_row else {
            return Vec::new();
        };

        let is_ctrl_or_cmd = modifiers.ctrl || modifiers.meta;
        let is_shift = modifiers.shift;

        // §8.4: Ctrl/Cmd → Focus only (no selection)
        if is_ctrl_or_cmd {
            return Vec::new();
        }

        // §8.4: Shift + Multi + ShiftRange → ExtendToRow
        if is_shift && self.range_selection == RangePolicy::ShiftRange && self.selection_mode == SelectionMode::Multi {
            return vec![TabularIntent::Selection(SelectionIntent::ExtendToRow { row_id })];
        }

        // §8.4: Plain or Shift+Single/Disabled → SelectRow
        vec![TabularIntent::Selection(SelectionIntent::SelectRow { row_id })]
    }

    fn interpret_space(&self, context: &IntentContext) -> Vec<TabularIntent> {
        let Some(row_id) = context.focused_row else {
            return Vec::new();
        };

        match self.selection_mode {
            SelectionMode::None => Vec::new(),
            SelectionMode::Single => vec![TabularIntent::Selection(SelectionIntent::SelectRow { row_id })],
            SelectionMode::Multi => vec![TabularIntent::Selection(SelectionIntent::ToggleRow { row_id })],
        }
    }
}
