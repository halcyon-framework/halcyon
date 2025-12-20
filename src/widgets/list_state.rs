// RFC-HAL-114 List Selection Model — Stage 1 (Pure Semantic Core)
// State + Reducer + Invariants. No widget. No paint. No scrolling.
// Stage 3: Visual State Exposure.

use std::collections::HashSet;

// ============================================================================
// Visual State (RFC-HAL-114 Stage 3)
// ============================================================================

/// Derived per-item visual state for rendering.
///
/// This is a read-only snapshot. ListItem does NOT own this state.
/// Always derived fresh from List state (no caching).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct ListItemVisualState {
    /// True if the item is selected.
    pub selected: bool,
    /// True if the item is focused AND the List has focus.
    pub focused: bool,
    /// True if the parent List is disabled.
    pub disabled: bool,
}

// ============================================================================
// Selection Mode (RFC-HAL-114 INV-SEL2)
// ============================================================================

/// Selection mode for a List widget.
///
/// Mode is immutable at runtime per RFC-HAL-114.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum SelectionMode {
    /// No selection allowed. Selection is always empty, focus is allowed.
    #[default]
    None,
    /// At most one selected item.
    Single,
    /// Multiple selected items allowed.
    Multi,
}

// ============================================================================
// Core State (RFC-HAL-114 Stage 1)
// ============================================================================

/// List selection state (RFC-HAL-114 Stage 1).
///
/// Selection is List-owned, not ListItem-owned (INV-SEL1).
/// Focus and selection are independent (INV-STATE1).
#[derive(Clone, Debug, PartialEq)]
pub struct ListState {
    /// Keyboard navigation position (INV-K1).
    pub focused_index: Option<usize>,
    /// Currently selected row indices (INV-SEL3).
    pub selected_indices: HashSet<usize>,
    /// Selection mode (INV-SEL2).
    pub selection_mode: SelectionMode,
    /// Anchor for range selection (INV-A1).
    pub anchor_index: Option<usize>,
    /// Disabled state (INV-D1).
    pub disabled: bool,
}

impl Default for ListState {
    fn default() -> Self {
        Self {
            focused_index: None,
            selected_indices: HashSet::new(),
            selection_mode: SelectionMode::None,
            anchor_index: None,
            disabled: false,
        }
    }
}

impl ListState {
    /// Create a new ListState with the specified selection mode.
    pub fn new(selection_mode: SelectionMode) -> Self {
        Self {
            selection_mode,
            ..Default::default()
        }
    }
}

// ============================================================================
// Semantic Actions (RFC-HAL-114 — Closed Set)
// ============================================================================

/// Semantic actions for List selection.
///
/// Actions are device-agnostic and encode intent, not input source.
/// All selection logic lives in the reducer.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ListAction {
    /// Move focus up by one item. No modifier: clears and selects focused.
    FocusUp,
    /// Move focus down by one item. No modifier: clears and selects focused.
    FocusDown,
    /// Move focus to first item. No modifier: clears and selects focused.
    FocusHome,
    /// Move focus to last item. No modifier: clears and selects focused.
    FocusEnd,

    /// Move focus up, extending selection from anchor (Shift+Up).
    ExtendUp,
    /// Move focus down, extending selection from anchor (Shift+Down).
    ExtendDown,
    /// Move focus to first, extending selection from anchor (Shift+Home).
    ExtendHome,
    /// Move focus to last, extending selection from anchor (Shift+End).
    ExtendEnd,

    /// Pointer click on a row (plain click: clears and selects).
    Click { index: usize },
    /// Shift+Click: extend selection from anchor to index.
    ShiftClick { index: usize },
    /// Ctrl/Cmd+Click: toggle selection of index.
    CtrlClick { index: usize },

    /// Toggle selection of focused item (Space key in Multi mode).
    ToggleFocused,

    /// Activate focused item (Enter key). MUST NOT change selection.
    Activate,

    /// Clear all selection.
    ClearSelection,

    /// Click on empty space (clears selection in Single mode, configurable in Multi).
    ClickEmptySpace,
}

// ============================================================================
// Reducer Output (RFC-HAL-114 Stage 1)
// ============================================================================

/// Result of a reduce operation.
///
/// Contains information about what changed for callback dispatch.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ListReduceResult {
    /// True if selection actually changed.
    pub selection_changed: bool,
    /// True if an activation occurred (Enter on focused item).
    pub activated: bool,
    /// The activated index (if any).
    pub activated_index: Option<usize>,
}

// ============================================================================
// Core Reducer (RFC-HAL-114 Stage 1)
// ============================================================================

/// Pure reducer for List selection state.
///
/// Mutates `state` synchronously. Returns what changed.
///
/// Invariants enforced:
/// - Disabled state ignores all actions (INV-D1)
/// - Selection is index-based (INV-SEL3)
/// - Focus and selection are independent (INV-STATE1)
/// - Enter/Activate never mutates selection (INV-K2a)
/// - Range selection only in Multi mode (INV-P2)
pub fn reduce_list(
    state: &mut ListState,
    action: ListAction,
    item_count: usize,
) -> ListReduceResult {
    let mut result = ListReduceResult::default();

    // INV-D1: Disabled list is inert
    if state.disabled {
        return result;
    }

    // Empty list: most actions are no-op
    if item_count == 0 {
        if matches!(
            action,
            ListAction::ClearSelection | ListAction::ClickEmptySpace
        ) {
            let had_selection = !state.selected_indices.is_empty();
            state.selected_indices.clear();
            state.anchor_index = None;
            result.selection_changed = had_selection;
        }
        return result;
    }

    match action {
        // ====================================================================
        // Focus Movement (no modifier) — INV-K3
        // ====================================================================
        ListAction::FocusUp => {
            let new_focus = match state.focused_index {
                Some(idx) if idx > 0 => idx - 1,
                Some(_) => 0,
                None => item_count - 1,
            };
            state.focused_index = Some(new_focus);
            result.selection_changed = apply_single_selection(state, new_focus);
        }

        ListAction::FocusDown => {
            let new_focus = match state.focused_index {
                Some(idx) if idx < item_count - 1 => idx + 1,
                Some(_) => item_count - 1,
                None => 0,
            };
            state.focused_index = Some(new_focus);
            result.selection_changed = apply_single_selection(state, new_focus);
        }

        ListAction::FocusHome => {
            state.focused_index = Some(0);
            result.selection_changed = apply_single_selection(state, 0);
        }

        ListAction::FocusEnd => {
            let last = item_count - 1;
            state.focused_index = Some(last);
            result.selection_changed = apply_single_selection(state, last);
        }

        // ====================================================================
        // Focus Movement with Range Extension (Shift) — INV-K4
        // ====================================================================
        ListAction::ExtendUp => {
            let new_focus = match state.focused_index {
                Some(idx) if idx > 0 => idx - 1,
                Some(_) => 0,
                None => item_count - 1,
            };
            state.focused_index = Some(new_focus);
            result.selection_changed = apply_range_selection(state, new_focus, item_count);
        }

        ListAction::ExtendDown => {
            let new_focus = match state.focused_index {
                Some(idx) if idx < item_count - 1 => idx + 1,
                Some(_) => item_count - 1,
                None => 0,
            };
            state.focused_index = Some(new_focus);
            result.selection_changed = apply_range_selection(state, new_focus, item_count);
        }

        ListAction::ExtendHome => {
            state.focused_index = Some(0);
            result.selection_changed = apply_range_selection(state, 0, item_count);
        }

        ListAction::ExtendEnd => {
            let last = item_count - 1;
            state.focused_index = Some(last);
            result.selection_changed = apply_range_selection(state, last, item_count);
        }

        // ====================================================================
        // Pointer Click — INV-P1
        // ====================================================================
        ListAction::Click { index } => {
            if index < item_count {
                state.focused_index = Some(index);
                result.selection_changed = apply_single_selection(state, index);
            }
        }

        // ====================================================================
        // Shift+Click — INV-P2
        // ====================================================================
        ListAction::ShiftClick { index } => {
            if index < item_count {
                state.focused_index = Some(index);
                result.selection_changed = apply_range_selection(state, index, item_count);
            }
        }

        // ====================================================================
        // Ctrl+Click — INV-P2
        // ====================================================================
        ListAction::CtrlClick { index } => {
            if index < item_count {
                state.focused_index = Some(index);
                result.selection_changed = apply_toggle_selection(state, index);
            }
        }

        // ====================================================================
        // Toggle Focused (Space) — INV-K2
        // ====================================================================
        ListAction::ToggleFocused => {
            if let Some(idx) = state.focused_index {
                if idx < item_count {
                    result.selection_changed = apply_toggle_selection(state, idx);
                }
            }
        }

        // ====================================================================
        // Activate (Enter) — INV-K2a
        // ====================================================================
        ListAction::Activate => {
            // MUST NOT change selection
            if let Some(idx) = state.focused_index {
                if idx < item_count {
                    result.activated = true;
                    result.activated_index = Some(idx);
                }
            }
        }

        // ====================================================================
        // Clear Selection
        // ====================================================================
        ListAction::ClearSelection => {
            let had_selection = !state.selected_indices.is_empty();
            state.selected_indices.clear();
            state.anchor_index = None;
            result.selection_changed = had_selection;
        }

        // ====================================================================
        // Empty Space Click — INV-E1, INV-E2
        // ====================================================================
        ListAction::ClickEmptySpace => {
            // INV-E2: Does not change focus
            // INV-E1: Clears selection in Single mode, also in Multi by default
            let had_selection = !state.selected_indices.is_empty();
            state.selected_indices.clear();
            state.anchor_index = None;
            result.selection_changed = had_selection;
        }
    }

    result
}

// ============================================================================
// Selection Helpers
// ============================================================================

/// Apply single selection: clear existing and select the given index.
/// Returns true if selection changed.
fn apply_single_selection(state: &mut ListState, index: usize) -> bool {
    match state.selection_mode {
        SelectionMode::None => {
            // No selection allowed, but anchor tracks for potential mode change
            let had_selection = !state.selected_indices.is_empty();
            state.selected_indices.clear();
            state.anchor_index = Some(index);
            had_selection
        }
        SelectionMode::Single | SelectionMode::Multi => {
            let old_selection = state.selected_indices.clone();
            state.selected_indices.clear();
            state.selected_indices.insert(index);
            state.anchor_index = Some(index);
            state.selected_indices != old_selection
        }
    }
}

/// Apply range selection from anchor to index (Multi mode only).
/// Returns true if selection changed.
fn apply_range_selection(state: &mut ListState, index: usize, item_count: usize) -> bool {
    match state.selection_mode {
        SelectionMode::None => {
            // No selection allowed
            let had_selection = !state.selected_indices.is_empty();
            state.selected_indices.clear();
            had_selection
        }
        SelectionMode::Single => {
            // Single mode: range has no effect, just select the index
            apply_single_selection(state, index)
        }
        SelectionMode::Multi => {
            let anchor = state.anchor_index.unwrap_or(index);
            let old_selection = state.selected_indices.clone();
            state.selected_indices.clear();
            let start = anchor.min(index);
            let end = anchor.max(index).min(item_count - 1);
            for i in start..=end {
                state.selected_indices.insert(i);
            }
            // Anchor persists (INV-A1)
            if state.anchor_index.is_none() {
                state.anchor_index = Some(index);
            }
            state.selected_indices != old_selection
        }
    }
}

/// Toggle selection of a single index.
/// Returns true if selection changed.
fn apply_toggle_selection(state: &mut ListState, index: usize) -> bool {
    match state.selection_mode {
        SelectionMode::None => {
            // No selection allowed
            false
        }
        SelectionMode::Single => {
            // Single mode: toggle means select if not selected, deselect if selected
            if state.selected_indices.contains(&index) {
                state.selected_indices.remove(&index);
                state.anchor_index = None;
                true
            } else {
                state.selected_indices.clear();
                state.selected_indices.insert(index);
                state.anchor_index = Some(index);
                true
            }
        }
        SelectionMode::Multi => {
            // Multi mode: toggle the index
            let changed = if state.selected_indices.contains(&index) {
                state.selected_indices.remove(&index);
                true
            } else {
                state.selected_indices.insert(index);
                true
            };
            state.anchor_index = Some(index);
            changed
        }
    }
}
