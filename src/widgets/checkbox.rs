// RFC-HAL-111 Checkbox Core Reducer
// Pure semantic core. No UI. No input mapping. No visuals.

/// Checkbox state vector (RFC-HAL-111 Stage 1)
#[derive(Clone, Debug, PartialEq)]
pub struct CheckboxState {
    pub checked: bool,
    pub disabled: bool,
    pub focused: bool,
    pub active: bool,
}

/// Semantic events (RFC-HAL-111 Stage 2) — CLOSED
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CheckboxEvent {
    Activate,
    Cancel,
    FocusGain,
    FocusLoss,
}

/// Pure reducer implementing RFC-HAL-111 Stage 7 + Stage 8.
///
/// Mutates `state` synchronously.
/// Returns `Some(new_checked)` only when `Activate` toggles `checked`.
/// Returns `None` otherwise.
pub fn reduce_checkbox(state: &mut CheckboxState, event: CheckboxEvent) -> Option<bool> {
    // INV-D1: Disabled means inert — all events are no-ops
    if state.disabled {
        return None;
    }

    match event {
        CheckboxEvent::Activate => {
            // Stage 7: Activate toggles checked, clears active
            state.checked = !state.checked;
            state.active = false;
            // Stage 8: Emit ToggleChanged only when checked changes (it always does here)
            Some(state.checked)
        }
        CheckboxEvent::Cancel => {
            // Stage 7: Cancel clears active, never toggles
            state.active = false;
            None
        }
        CheckboxEvent::FocusGain => {
            // Stage 7: FocusGain sets focused = true
            state.focused = true;
            None
        }
        CheckboxEvent::FocusLoss => {
            // Stage 7: FocusLoss sets focused = false, clears active
            state.focused = false;
            state.active = false;
            None
        }
    }
}
