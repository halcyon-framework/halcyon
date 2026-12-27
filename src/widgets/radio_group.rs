//! Group-owned radio selection and synchronous semantic reduction under SPEC-HAL-130.
//!
//! Callers supply valid member identities and state. This core has no membership
//! registry, raw input mapping, widget presentation, callback or scheduling owner.

// ============================================================================
// RadioId Type (SPEC-HAL-130 Stage 1)
// ============================================================================

/// Caller-supplied value identifying a member within a radio group.
///
/// This value is not generated or validated and is distinct from widget identity.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct RadioId(
    /// Application-chosen member value; membership is the caller's responsibility.
    pub u32,
);

// ============================================================================
// Core State (SPEC-HAL-130 Stage 1)
// ============================================================================

/// Writable semantic values owned by one radio group under SPEC-HAL-130.
///
/// Selection persists independently of transient member focus and pressed state.
/// The default is enabled with no selected, focused or active member. This value
/// does not register membership or own framework domain focus or pointer capture.
#[derive(Clone, Debug, PartialEq)]
pub struct RadioGroupState {
    /// Sole persistent selection value; `None` represents no selection (INV-G1).
    pub selected: Option<RadioId>,

    /// Hard group override; valid disabled state has no focused or active member (INV-G5).
    pub disabled: bool,

    /// Current internal member target, independent of selection and domain focus (INV-G3).
    pub focused: Option<RadioId>,

    /// Transient armed member, independent of the persistent selection (INV-G4).
    pub active: Option<RadioId>,
}

impl Default for RadioGroupState {
    fn default() -> Self {
        Self {
            selected: None,
            disabled: false,
            focused:  None,
            active:   None,
        }
    }
}

// ============================================================================
// Semantic Events (SPEC-HAL-130 Stage 2) — CLOSED
// ============================================================================

/// Closed set of member events reduced under SPEC-HAL-130 Stages 2 and 3.
///
/// All events are ignored when disabled. Navigation supplies `FocusGain`;
/// admitted primary Down supplies `FocusGain`, `Select`, then `Press`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RadioGroupEvent {
    /// Set selection to this member, preserving focused and active members.
    Select(RadioId),

    /// Select this member and clear active state, even if selection was already equal.
    Activate(RadioId),

    /// Clear active state only if this member is armed, leaving selection unchanged.
    Cancel(RadioId),

    /// Replace the internal focused member without changing selection or active state.
    FocusGain(RadioId),

    /// Clear matching focus and, only then, matching active state; preserve selection.
    FocusLoss(RadioId),

    /// Arm this member without selecting it or changing focus.
    Press(RadioId),
}

// ============================================================================
// Core Reducer (SPEC-HAL-130 Stages 3 + 4)
// ============================================================================

/// Apply one semantic event synchronously to the borrowed group state.
///
/// The caller supplies valid membership and state; this reducer performs no
/// registry lookup or raw input inspection. Disabled state ignores every event
/// without mutation. No callback, binding write or scheduling occurs here.
///
/// Returns `Some(new_selected)` only for an actual selected-value delta. Outer
/// `None` can still accompany transient focus or active changes. The current
/// `Select` and `Activate` events select `Some(member)` and never clear selection.
/// Transitions retain SPEC-HAL-130's atomic, synchronous contract (INV-T2/T4).
pub fn reduce_radio_group(state: &mut RadioGroupState, event: RadioGroupEvent) -> Option<Option<RadioId>> {
    // INV-G5: Disabled overrides all (except selected survives per INV-G6)
    if state.disabled {
        return None;
    }

    // SPEC-HAL-130 INV-T4 (design) settles group state in the reducer call.
    match event {
        RadioGroupEvent::Select(member) => {
            // Stage 3: Select sets selected = Some(member)
            // focused and active unchanged
            let old_selected = state.selected;
            state.selected = Some(member);

            // Stage 4: Emit only if selected actually changed
            if state.selected != old_selected { Some(state.selected) } else { None }
        }

        RadioGroupEvent::Activate(member) => {
            // Stage 3: Activate commits selection and clears active atomically
            let old_selected = state.selected;
            state.selected = Some(member);
            state.active = None;

            // Stage 4: Emit only if selected actually changed
            if state.selected != old_selected { Some(state.selected) } else { None }
        }

        RadioGroupEvent::Cancel(member) => {
            // Stage 3: Cancel clears active only if active = Some(member)
            // Precondition: active = Some(member)
            if state.active == Some(member) {
                state.active = None;
            }
            // Never emits (selected unchanged)
            None
        }

        RadioGroupEvent::FocusGain(member) => {
            // Stage 3: FocusGain sets focused = Some(member)
            // Previous focus holder loses focus implicitly (mutual exclusion by assignment)
            state.focused = Some(member);
            // Never emits (selected unchanged)
            None
        }

        RadioGroupEvent::FocusLoss(member) => {
            // Stage 3: FocusLoss clears focused only if focused = Some(member)
            // Precondition: focused = Some(member)
            if state.focused == Some(member) {
                state.focused = None;
                // If the losing member was armed, active is cleared
                if state.active == Some(member) {
                    state.active = None;
                }
            }
            // Never emits (selected unchanged)
            None
        }

        RadioGroupEvent::Press(member) => {
            // Stage 3: Press arms a member (visual feedback on pointer down)
            // Sets active = Some(member), does not commit selection
            state.active = Some(member);
            // Never emits (selected unchanged)
            None
        }
    }
}
