//! Column Reorder Intent State Machine (Stage 26)
//!
//! This module defines the **frozen** semantic state machine for column reorder intent.
//! It contains pure data types and pure transition logic only.
//!
//! # Invariants
//!
//! - INV-LV-11-INTENT-1: Intent is descriptive, not prescriptive.
//! - INV-LV-11-INTENT-2: Intent resolution is pure.
//!
//! This module does not emit directives and cannot mutate structure.
//!
//! # Forbidden
//!
//! - UI code
//! - Pointer / mouse / drag handling
//! - Geometry access
//! - Rendering
//! - Mutation
//! - Controller calls
//! - Emitting directives
//! - Side effects of any kind
//!
//! # Design
//!
//! The state machine is a pure function: `transition(from, event) -> to`.
//! Same inputs always produce the same outputs.
//!
//! Invalid transitions return the input state unchanged (no-op policy).
//! This policy is applied consistently across all invalid transition attempts.

use crate::model::ColumnId;

// ============================================================================
// Stage 26: Column Reorder Intent State Machine (Semantic Freeze)
// ============================================================================
//
// ENFORCES: INV-LV-11-INTENT-1, INV-LV-11-INTENT-2
//
// This module defines the frozen state machine for column reorder intent.
// All transitions are explicit, deterministic, and side-effect free.
//
// INVALID TRANSITION POLICY: Return `from` unchanged.

/// Column reorder intent state.
///
/// Represents the current state of a column reorder interaction.
/// This is **descriptive only** — it does not cause any mutation.
///
/// # Invariants
///
/// - INV-LV-11-INTENT-1: Intent is descriptive, not prescriptive.
/// - INV-LV-11-INTENT-2: Intent resolution is pure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnReorderIntentState {
    /// No reorder interaction active.
    Idle,

    /// User is hovering over a column header (potential drag candidate).
    Hover { column_id: ColumnId },

    /// User is actively dragging a column.
    Dragging {
        column_id: ColumnId,
        origin_index: usize,
    },

    /// User has identified a valid drop target.
    DropCandidate {
        column_id: ColumnId,
        target_index: usize,
    },

    /// Reorder interaction was cancelled.
    Cancelled,
}

/// Events that drive state transitions.
///
/// These events describe **observations**, not commands.
/// They do not execute anything — they signal what happened.
///
/// # Invariants
///
/// - INV-LV-11-INTENT-1: Events are descriptive, not prescriptive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReorderIntentEvent {
    /// User entered hover over a column header.
    EnterHover { column_id: ColumnId },

    /// User exited hover (returned to idle).
    ExitHover,

    /// User started dragging from current hover position.
    StartDrag { origin_index: usize },

    /// User moved drag to a new potential drop target.
    UpdateDropTarget { target_index: usize },

    /// User released drag, confirming drop candidate.
    ConfirmDrop,

    /// User cancelled the interaction (escape, leave bounds, etc.).
    Cancel,

    /// Reset to idle state.
    Reset,
}

/// Pure state transition function.
///
/// Given the current state and an event, returns the next state.
///
/// # Properties
///
/// - Deterministic: same inputs always produce same outputs.
/// - Pure: no mutation, no side effects, no geometry access.
/// - Total: handles all state/event combinations.
///
/// # Invalid Transition Policy
///
/// Invalid transitions return `from` unchanged (no-op).
/// This policy is applied consistently.
///
/// # Legal Transitions
///
/// - Idle → Hover (via EnterHover)
/// - Hover → Idle (via ExitHover or Reset)
/// - Hover → Dragging (via StartDrag)
/// - Hover → Cancelled (via Cancel)
/// - Dragging → DropCandidate (via UpdateDropTarget or ConfirmDrop)
/// - Dragging → Cancelled (via Cancel)
/// - DropCandidate → Dragging (via StartDrag — re-drag)
/// - DropCandidate → Cancelled (via Cancel)
/// - Any → Idle (via Reset)
/// - Cancelled → Idle (via Reset)
///
/// # Forbidden Transitions
///
/// - Dragging → Dragging with different column (must Cancel first)
/// - DropCandidate without prior Dragging
/// - Any "teleport" that skips intermediate states
///
/// # Invariants
///
/// - INV-LV-11-INTENT-1: Intent is descriptive, not prescriptive.
/// - INV-LV-11-INTENT-2: Intent resolution is pure.
pub fn transition(
    from: ColumnReorderIntentState,
    event: ReorderIntentEvent,
) -> ColumnReorderIntentState {
    use ColumnReorderIntentState::*;
    use ReorderIntentEvent::*;

    match (from, event) {
        // ====================================================================
        // Reset: Any state → Idle
        // ====================================================================
        (_, Reset) => Idle,

        // ====================================================================
        // Cancel: Most states → Cancelled
        // ====================================================================
        (Idle, Cancel) => Idle, // Already idle, no-op
        (Hover { .. }, Cancel) => Cancelled,
        (Dragging { .. }, Cancel) => Cancelled,
        (DropCandidate { .. }, Cancel) => Cancelled,
        (Cancelled, Cancel) => Cancelled, // Already cancelled, no-op

        // ====================================================================
        // Idle transitions
        // ====================================================================
        (Idle, EnterHover { column_id }) => Hover { column_id },
        (Idle, _) => Idle, // Invalid: return unchanged

        // ====================================================================
        // Hover transitions
        // ====================================================================
        (Hover { .. }, ExitHover) => Idle,
        (Hover { column_id }, StartDrag { origin_index }) => Dragging {
            column_id,
            origin_index,
        },
        (Hover { .. }, EnterHover { column_id: new_id }) => {
            // Switching hover to different column is allowed
            Hover { column_id: new_id }
        }
        (Hover { .. }, _) => from, // Invalid: return unchanged

        // ====================================================================
        // Dragging transitions
        // ====================================================================
        (Dragging { column_id, .. }, UpdateDropTarget { target_index }) => DropCandidate {
            column_id,
            target_index,
        },
        (
            Dragging {
                column_id,
                origin_index,
            },
            ConfirmDrop,
        ) => {
            // Confirm without explicit target: treat as drop at origin (no-move)
            DropCandidate {
                column_id,
                target_index: origin_index,
            }
        }
        (Dragging { .. }, _) => from, // Invalid: return unchanged

        // ====================================================================
        // DropCandidate transitions
        // ====================================================================
        (DropCandidate { column_id, .. }, StartDrag { origin_index }) => {
            // Re-drag: user wants to adjust drop position
            Dragging {
                column_id,
                origin_index,
            }
        }
        (DropCandidate { column_id, .. }, UpdateDropTarget { target_index }) => {
            // Update drop target while still in drop candidate
            DropCandidate {
                column_id,
                target_index,
            }
        }
        (DropCandidate { .. }, _) => from, // Invalid: return unchanged

        // ====================================================================
        // Cancelled transitions
        // ====================================================================
        (Cancelled, EnterHover { column_id }) => Hover { column_id }, // Allow restart
        (Cancelled, _) => Cancelled,                                  // Invalid: return unchanged
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ColumnReorderIntentState::*;
    use ReorderIntentEvent::*;

    const COL_1: ColumnId = ColumnId(1);
    const COL_2: ColumnId = ColumnId(2);

    // ========================================================================
    // Legal Transition Tests
    // ========================================================================

    #[test]
    fn test_idle_to_hover() {
        let state = transition(Idle, EnterHover { column_id: COL_1 });
        assert_eq!(state, Hover { column_id: COL_1 });
    }

    #[test]
    fn test_hover_to_idle() {
        let state = transition(Hover { column_id: COL_1 }, ExitHover);
        assert_eq!(state, Idle);
    }

    #[test]
    fn test_hover_to_dragging() {
        let state = transition(Hover { column_id: COL_1 }, StartDrag { origin_index: 0 });
        assert_eq!(
            state,
            Dragging {
                column_id: COL_1,
                origin_index: 0
            }
        );
    }

    #[test]
    fn test_hover_to_cancelled() {
        let state = transition(Hover { column_id: COL_1 }, Cancel);
        assert_eq!(state, Cancelled);
    }

    #[test]
    fn test_dragging_to_drop_candidate() {
        let state = transition(
            Dragging {
                column_id: COL_1,
                origin_index: 0,
            },
            UpdateDropTarget { target_index: 2 },
        );
        assert_eq!(
            state,
            DropCandidate {
                column_id: COL_1,
                target_index: 2
            }
        );
    }

    #[test]
    fn test_dragging_to_cancelled() {
        let state = transition(
            Dragging {
                column_id: COL_1,
                origin_index: 0,
            },
            Cancel,
        );
        assert_eq!(state, Cancelled);
    }

    #[test]
    fn test_drop_candidate_to_cancelled() {
        let state = transition(
            DropCandidate {
                column_id: COL_1,
                target_index: 2,
            },
            Cancel,
        );
        assert_eq!(state, Cancelled);
    }

    #[test]
    fn test_drop_candidate_to_dragging_redrag() {
        let state = transition(
            DropCandidate {
                column_id: COL_1,
                target_index: 2,
            },
            StartDrag { origin_index: 2 },
        );
        assert_eq!(
            state,
            Dragging {
                column_id: COL_1,
                origin_index: 2
            }
        );
    }

    #[test]
    fn test_drop_candidate_update_target() {
        let state = transition(
            DropCandidate {
                column_id: COL_1,
                target_index: 2,
            },
            UpdateDropTarget { target_index: 3 },
        );
        assert_eq!(
            state,
            DropCandidate {
                column_id: COL_1,
                target_index: 3
            }
        );
    }

    // ========================================================================
    // Reset Tests
    // ========================================================================

    #[test]
    fn test_reset_from_any_state() {
        assert_eq!(transition(Idle, Reset), Idle);
        assert_eq!(transition(Hover { column_id: COL_1 }, Reset), Idle);
        assert_eq!(
            transition(
                Dragging {
                    column_id: COL_1,
                    origin_index: 0
                },
                Reset
            ),
            Idle
        );
        assert_eq!(
            transition(
                DropCandidate {
                    column_id: COL_1,
                    target_index: 2
                },
                Reset
            ),
            Idle
        );
        assert_eq!(transition(Cancelled, Reset), Idle);
    }

    // ========================================================================
    // Forbidden Transition Tests (No-Op Policy)
    // ========================================================================

    #[test]
    fn test_idle_invalid_transitions_noop() {
        // Cannot start drag from idle (must hover first)
        assert_eq!(transition(Idle, StartDrag { origin_index: 0 }), Idle);
        // Cannot update drop target from idle
        assert_eq!(transition(Idle, UpdateDropTarget { target_index: 2 }), Idle);
        // Cannot confirm drop from idle
        assert_eq!(transition(Idle, ConfirmDrop), Idle);
        // Cancel from idle is already idle
        assert_eq!(transition(Idle, Cancel), Idle);
    }

    #[test]
    fn test_hover_invalid_transitions_noop() {
        let hover = Hover { column_id: COL_1 };
        // Cannot update drop target from hover (must be dragging)
        assert_eq!(
            transition(hover, UpdateDropTarget { target_index: 2 }),
            hover
        );
        // Cannot confirm drop from hover
        assert_eq!(transition(hover, ConfirmDrop), hover);
    }

    #[test]
    fn test_dragging_invalid_transitions_noop() {
        let dragging = Dragging {
            column_id: COL_1,
            origin_index: 0,
        };
        // Cannot enter hover while dragging
        assert_eq!(
            transition(dragging, EnterHover { column_id: COL_2 }),
            dragging
        );
        // Cannot exit hover while dragging
        assert_eq!(transition(dragging, ExitHover), dragging);
        // Cannot start another drag while dragging (different column would be invalid)
        assert_eq!(
            transition(dragging, StartDrag { origin_index: 1 }),
            dragging
        );
    }

    #[test]
    fn test_drop_candidate_invalid_transitions_noop() {
        let drop_candidate = DropCandidate {
            column_id: COL_1,
            target_index: 2,
        };
        // Cannot enter hover from drop candidate
        assert_eq!(
            transition(drop_candidate, EnterHover { column_id: COL_2 }),
            drop_candidate
        );
        // Cannot exit hover from drop candidate
        assert_eq!(transition(drop_candidate, ExitHover), drop_candidate);
        // ConfirmDrop is not meaningful from DropCandidate (already there)
        assert_eq!(transition(drop_candidate, ConfirmDrop), drop_candidate);
    }

    #[test]
    fn test_cancelled_invalid_transitions_noop() {
        // Most events are no-op from Cancelled, except EnterHover and Reset
        assert_eq!(transition(Cancelled, ExitHover), Cancelled);
        assert_eq!(
            transition(Cancelled, StartDrag { origin_index: 0 }),
            Cancelled
        );
        assert_eq!(
            transition(Cancelled, UpdateDropTarget { target_index: 2 }),
            Cancelled
        );
        assert_eq!(transition(Cancelled, ConfirmDrop), Cancelled);
        assert_eq!(transition(Cancelled, Cancel), Cancelled);
    }

    #[test]
    fn test_cancelled_to_hover_restart() {
        // Can restart interaction from Cancelled via EnterHover
        let state = transition(Cancelled, EnterHover { column_id: COL_1 });
        assert_eq!(state, Hover { column_id: COL_1 });
    }

    // ========================================================================
    // Determinism Tests
    // ========================================================================

    #[test]
    fn test_same_input_same_output() {
        let state1 = Dragging {
            column_id: COL_1,
            origin_index: 0,
        };
        let event1 = UpdateDropTarget { target_index: 2 };

        let result1 = transition(state1, event1);
        let result2 = transition(state1, event1);
        let result3 = transition(state1, event1);

        assert_eq!(result1, result2);
        assert_eq!(result2, result3);
    }

    #[test]
    fn test_reapply_same_transition_deterministic() {
        // Applying the same transition repeatedly should be deterministic
        let mut state = Idle;

        state = transition(state, EnterHover { column_id: COL_1 });
        assert_eq!(state, Hover { column_id: COL_1 });

        // Reapply EnterHover with same column
        state = transition(state, EnterHover { column_id: COL_1 });
        assert_eq!(state, Hover { column_id: COL_1 });

        // Reapply EnterHover with different column (switch hover)
        state = transition(state, EnterHover { column_id: COL_2 });
        assert_eq!(state, Hover { column_id: COL_2 });
    }

    // ========================================================================
    // No Directive Emission Test
    // ========================================================================

    #[test]
    fn test_no_directive_emission() {
        // This test exists to document that the transition function does NOT
        // emit or imply any directive. It returns only a state.
        //
        // INV-LV-11-INTENT-1: Intent is descriptive, not prescriptive.
        //
        // The return type is ColumnReorderIntentState, not a tuple with directives.
        // The caller is responsible for interpreting the state if needed.

        let state = transition(
            Dragging {
                column_id: COL_1,
                origin_index: 0,
            },
            UpdateDropTarget { target_index: 2 },
        );

        // State is just a state - no directive attached
        match state {
            DropCandidate {
                column_id,
                target_index,
            } => {
                assert_eq!(column_id, COL_1);
                assert_eq!(target_index, 2);
                // No directive field, no side effect, just data
            }
            _ => panic!("Expected DropCandidate"),
        }
    }

    // ========================================================================
    // Full Lifecycle Test
    // ========================================================================

    #[test]
    fn test_full_reorder_lifecycle() {
        let mut state = Idle;

        // Enter hover
        state = transition(state, EnterHover { column_id: COL_1 });
        assert_eq!(state, Hover { column_id: COL_1 });

        // Start drag
        state = transition(state, StartDrag { origin_index: 0 });
        assert_eq!(
            state,
            Dragging {
                column_id: COL_1,
                origin_index: 0
            }
        );

        // Move to drop target
        state = transition(state, UpdateDropTarget { target_index: 2 });
        assert_eq!(
            state,
            DropCandidate {
                column_id: COL_1,
                target_index: 2
            }
        );

        // Reset to idle (interaction complete, caller handles directive emission)
        state = transition(state, Reset);
        assert_eq!(state, Idle);
    }

    #[test]
    fn test_cancelled_lifecycle() {
        let mut state = Idle;

        // Enter hover
        state = transition(state, EnterHover { column_id: COL_1 });
        // Start drag
        state = transition(state, StartDrag { origin_index: 0 });
        // Cancel
        state = transition(state, Cancel);
        assert_eq!(state, Cancelled);

        // Reset to idle
        state = transition(state, Reset);
        assert_eq!(state, Idle);
    }
}
