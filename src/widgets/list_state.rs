// RFC-HAL-114 List Selection Model — Stage 1 (Pure Semantic Core)
// State + Reducer + Invariants. No widget. No paint. No scrolling.
// Stage 3: Visual State Exposure.
// RFC-HAL-131D: Selection/focus projection - state binds to LogicalItemId.
//
// ============================================================================
// RFC-HAL-142: Visual vs Interaction State Separation
// ============================================================================
//
// This module enforces strict separation between visual and interaction state.
//
// INTERACTION STATE (authoritative, governs behavior):
//   - ListState: focus, selection, anchor, transaction state
//   - These fields determine what the system IS DOING
//
// VISUAL STATE (derived projections, govern appearance):
//   - ListItemVisualState: per-item visual projection
//   - ListVisualState: list-level visual projection
//   - ListPointerTrackingState: pointer tracking for visual feedback
//   - ItemUiState: combined visual projection for rendering
//
// Key RFC-HAL-142 invariants enforced:
// - INV-VISUAL-DERIVED: Visual state is derived from interaction state
// - INV-VISUAL-READONLY: Visual state MUST NOT mutate interaction state
// - INV-INTERACT-AUTH-ONLY: Interaction state MUST NOT depend on visual state
// - INV-STATE-STORAGE-1: Visual and interaction state in separate structs
// - INV-STATE-UPDATE-1: Reducers mutate only interaction state
//
// Key invariants from RFC-HAL-114:
// - INV-STATE-IDENTITY-1: Selection and focus bind to LogicalItemId, never widget identity.
// - INV-STATE-SURVIVAL-1: Selection/focus survive realization and unrealization cycles.
// - INV-REALIZATION-VIEW-1: Realized widgets reflect state; they never store it.
// - INV-NO-IMPLICIT-REALIZE-1: Selection/focus changes must NOT trigger realization.
// - INV-ITEM-STATELESS-1: Item widgets / slots MUST NOT store interaction state.

use crate::core::input_projection::LogicalItemId;
use std::collections::HashSet;

// ============================================================================
// Visual State (RFC-HAL-114 Stage 3, RFC-HAL-142 Visual Layer)
// ============================================================================
//
// Visual state structs are PROJECTIONS of interaction state for rendering.
// They are read-only, derived on demand, and never stored in widgets.
// Visuals → Interaction dependency is FORBIDDEN (RFC-HAL-142 INV-PROJECTION-ONLY).
// ============================================================================

/// Derived per-item visual state for rendering.
///
/// RFC-HAL-142 VISUAL STATE: Read-only projection for paint.
///
/// This is a read-only snapshot. ListItem does NOT own this state.
/// Always derived fresh from List interaction state (no caching).
///
/// INV-VISUAL-DERIVED: All fields are projections of interaction state.
/// INV-VISUAL-READONLY: This struct MUST NOT mutate interaction state.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct ListItemVisualState {
    /// True if the item is selected (projected from ListState.selected_ids).
    pub selected: bool,
    /// True if the item is focused AND the List has focus (projected from ListState.focused_id).
    pub focused: bool,
    /// True if the parent List is disabled (projected from ListState.disabled).
    pub disabled: bool,
}

/// List-level visual state for rendering.
///
/// RFC-HAL-142 VISUAL STATE: Read-only projection for paint.
///
/// This is a read-only snapshot of List-wide state, not per-item state.
/// Used for debug overlays and optional visual hints.
///
/// INV-VISUAL-DERIVED: All fields are projections of interaction state.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct ListVisualState {
    /// True if a transaction is currently active (RFC-HAL-136).
    /// Projected from ListState.transaction_active for optional debug overlay.
    pub transaction_active: bool,
}

// ============================================================================
// Pointer Tracking State (RFC-HAL-142 Visual Layer)
// ============================================================================
//
// Pointer tracking is VISUAL STATE per RFC-HAL-142A Section B.
// It tracks which item the pointer is over/pressing for visual feedback.
// This state is NOT used for interaction decisions (hit-testing uses pointer position directly).
// ============================================================================

/// Pointer tracking state for visual feedback.
///
/// RFC-HAL-142 VISUAL STATE: Tracks pointer position for visual feedback only.
///
/// INV-HOVER-NO-AUTHORITY: Hover MUST NOT grant focus, capture, or selection power.
/// INV-VISUAL-READONLY: This state MUST NOT be read by reducers.
///
/// This struct is separated from interaction state per RFC-HAL-142A INV-STATE-STORAGE-1.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListPointerTrackingState {
    /// Currently hovered item (pointer over). Visual feedback only.
    pub hovered: Option<LogicalItemId>,
    /// Currently pressed item (pointer down, not yet released). Visual feedback only.
    pub pressed: Option<LogicalItemId>,
}

impl ListPointerTrackingState {
    /// Create empty pointer tracking state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Clear all transient pointer state (on pointer leave, etc).
    pub fn clear(&mut self) {
        self.hovered = None;
        self.pressed = None;
    }
}

// ============================================================================
// Item UI State (RFC-HAL-142 Visual Projection)
// ============================================================================
//
// Combined visual projection for rendering a single item.
// Derived on demand from multiple sources, never cached in widgets.
// ============================================================================

/// Combined visual projection for a single item.
///
/// RFC-HAL-142 VISUAL STATE: Read-only projection combining pointer tracking
/// and interaction state for unified rendering.
///
/// INV-ITEM-STATELESS-1: This is constructed ON DEMAND during paint/layout.
/// NEVER stored inside slots or item widgets.
///
/// Items query this during paint to determine visual appearance.
/// The struct combines ListPointerTrackingState (visual) and ListState (interaction)
/// projections for convenient rendering access.
///
/// INV-VISUAL-DERIVED: All fields are projections, not authoritative state.
/// INV-VISUAL-READONLY: This struct MUST NOT mutate interaction state.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct ItemUiState {
    /// True if pointer is currently over this item (from ListPointerTrackingState).
    pub hovered: bool,
    /// True if pointer is pressed on this item (from ListPointerTrackingState).
    pub pressed: bool,
    /// True if this item has keyboard focus (from ListState.focused_id).
    pub focused: bool,
    /// True if this item is selected (from ListState.selected_ids).
    pub selected: bool,
    /// True if the parent List widget has keyboard focus.
    pub list_focused: bool,
}

impl ItemUiState {
    /// Create a new ItemUiState with all fields false.
    pub fn new() -> Self {
        Self::default()
    }

    /// Check if any visual state is active (for conditional rendering).
    pub fn is_active(&self) -> bool {
        self.hovered || self.pressed || self.focused || self.selected
    }

    /// Check if this item should show active selection indicator.
    /// Requires both selection AND list focus.
    pub fn is_active_selection(&self) -> bool {
        self.selected && self.list_focused
    }
}

// ============================================================================
// Selection Model (RFC-HAL-142 Interaction Layer)
// ============================================================================
//
// Selection is INTERACTION STATE - it governs behavior, not just appearance.
// ============================================================================

/// Selection model for tracking selected items.
///
/// RFC-HAL-142 INTERACTION STATE: Authoritative selection membership.
///
/// This is interaction state that governs behavior (e.g., which items are acted upon
/// by bulk operations). Visual selection highlight is DERIVED from this.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectionModel {
    /// Selected item IDs (authoritative selection state).
    selected: HashSet<LogicalItemId>,
}

impl SelectionModel {
    /// Create an empty selection model.
    pub fn new() -> Self {
        Self::default()
    }

    /// Check if an item is selected.
    pub fn is_selected(&self, id: LogicalItemId) -> bool {
        self.selected.contains(&id)
    }

    /// Check if selection is empty.
    pub fn is_empty(&self) -> bool {
        self.selected.is_empty()
    }
}

// ============================================================================
// List Interaction Model (DEPRECATED - RFC-HAL-142 Refactored)
// ============================================================================
//
// DEPRECATED: This struct previously mixed visual and interaction state.
// RFC-HAL-142 requires separation:
//   - Pointer tracking (hovered, pressed) → ListPointerTrackingState (visual)
//   - Focus and selection → ListState (interaction)
//
// This struct is retained for conceptual documentation only.
// The List widget uses ListPointerTrackingState + ListState instead.
// ============================================================================

/// Central model combining pointer tracking and focus/selection state.
///
/// DEPRECATED per RFC-HAL-142: Use ListPointerTrackingState for visual
/// and ListState for interaction instead.
///
/// This struct demonstrates the pre-RFC-HAL-142 pattern where visual
/// (hovered, pressed) and interaction (focused, selection) were mixed.
/// New code should use the separated structs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[deprecated(
    since = "0.1.0",
    note = "RFC-HAL-142: Use ListPointerTrackingState (visual) + ListState (interaction) instead"
)]
pub struct ListInteractionModel {
    /// Currently hovered item (pointer over). VISUAL STATE.
    pub hovered: Option<LogicalItemId>,
    /// Currently pressed item (pointer down, not yet released). VISUAL STATE.
    pub pressed: Option<LogicalItemId>,
    /// Currently focused item (keyboard navigation). INTERACTION STATE.
    pub focused: Option<LogicalItemId>,
    /// Selection state. INTERACTION STATE.
    pub selection: SelectionModel,
}

#[allow(deprecated)]
impl ListInteractionModel {
    /// Create an empty interaction model.
    pub fn new() -> Self {
        Self::default()
    }

    /// Derive ItemUiState for a given logical item ID.
    ///
    /// INV-ITEM-STATELESS-1: Called on demand during paint/layout.
    /// The returned value is a snapshot, not a reference.
    pub fn item_ui_state(&self, id: LogicalItemId) -> ItemUiState {
        ItemUiState {
            hovered: self.hovered == Some(id),
            pressed: self.pressed == Some(id),
            focused: self.focused == Some(id),
            selected: self.selection.is_selected(id),
            list_focused: false, // Deprecated struct doesn't track list focus
        }
    }

    /// Derive ItemUiState for a given logical index.
    ///
    /// Convenience method that converts index to LogicalItemId.
    pub fn item_ui_state_for_index(&self, index: usize) -> ItemUiState {
        self.item_ui_state(LogicalItemId::new(index as u64))
    }

    /// Clear all transient interaction state (hovered, pressed).
    ///
    /// Does NOT clear focus or selection — those are persistent.
    pub fn clear_transient(&mut self) {
        self.hovered = None;
        self.pressed = None;
    }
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
// Selection Interaction Model (RFC-HAL-136)
// ============================================================================

/// Selection interaction model for a List widget.
///
/// RFC-HAL-136: This is orthogonal to SelectionMode.
/// - Immediate: RFC-HAL-135 semantics (click mutates selection directly)
/// - Transactional: RFC-HAL-136 semantics (working set, explicit commit)
///
/// INV-SEL-TXN-STATE-1: Transactional mode uses distinct working/committed state.
/// INV-SEL-TXN-STATE-2: Committed selection immutable during active transaction.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum SelectionInteractionModel {
    /// RFC-HAL-135: Selection mutates immediately on input.
    /// Default behavior for backward compatibility.
    #[default]
    Immediate,
    /// RFC-HAL-136: Selection is a working set, requires explicit commit.
    /// Click navigates focus but does not mutate selection.
    /// Space toggles focused item in working selection.
    Transactional,
}

// ============================================================================
// Core State (RFC-HAL-114 Stage 1, RFC-HAL-131D Update, RFC-HAL-142 Interaction Layer)
// ============================================================================
//
// ListState is INTERACTION STATE per RFC-HAL-142.
// It governs behavior (focus, selection, transactions) and is authoritative.
// Visual appearance is DERIVED from this state, never the reverse.
//
// RFC-HAL-142 compliance:
// - INV-INTERACT-AUTH-ONLY: No visual state fields in this struct
// - INV-STATE-UPDATE-1: reduce_list only mutates this struct, never visual state
// - INV-STATE-STORAGE-1: Separated from visual state (ListPointerTrackingState, etc.)
// ============================================================================

/// List selection state (RFC-HAL-114 Stage 1, RFC-HAL-131D, RFC-HAL-136).
///
/// RFC-HAL-142 INTERACTION STATE: Authoritative state governing behavior.
///
/// Selection is List-owned, not ListItem-owned (INV-SEL1).
/// Focus and selection are independent (INV-STATE1).
///
/// RFC-HAL-131D: Selection and focus bind to LogicalItemId for stable identity.
/// INV-STATE-IDENTITY-1: All state uses LogicalItemId, never widget ID.
/// INV-STATE-SURVIVAL-1: State survives realization/unrealization cycles.
///
/// RFC-HAL-136: Transactional selection support.
/// INV-SEL-TXN-STATE-1: Working and committed selection are distinct containers.
/// INV-SEL-TXN-STATE-2: Committed selection immutable during active transaction.
/// INV-SEL-TXN-LIFE-4: Nested transactions are forbidden.
/// INV-SEL-TXN-LIFE-5: At most one active transaction per widget instance.
///
/// RFC-HAL-142 compliance:
/// - All fields are interaction state (focus, selection, anchors, transactions)
/// - No visual state (hovered, pressed) in this struct
/// - Visual appearance is derived from these fields during paint
#[derive(Clone, Debug, PartialEq)]
pub struct ListState {
    /// RFC-HAL-131D: Keyboard navigation position bound to LogicalItemId (INV-STATE-IDENTITY-1).
    /// INV-K1: Focus is independent of selection.
    pub focused_id: Option<LogicalItemId>,
    /// RFC-HAL-131D: Currently selected items bound to LogicalItemId (INV-STATE-IDENTITY-1).
    /// INV-SEL3: Selection is index-based (now identity-based).
    /// RFC-HAL-136: In Immediate mode, this is the authoritative selection.
    /// In Transactional mode, this is the working selection during an active transaction.
    pub selected_ids: HashSet<LogicalItemId>,
    /// Selection mode (INV-SEL2).
    pub selection_mode: SelectionMode,
    /// RFC-HAL-131D: Anchor for range selection bound to LogicalItemId.
    /// INV-A1: Anchor tracks the origin of range selections.
    /// NOTE: This is the "persistent" anchor set by plain clicks/focus moves.
    pub anchor_id: Option<LogicalItemId>,
    /// Dedicated range anchor for Shift+* operations.
    /// Set on first range-modified action (Shift+*), persists during range interaction.
    /// Cleared only when: transaction ends, selection mode resets, explicit cancel.
    /// NOT implicitly tied to focus, hover, or activation.
    pub range_anchor_id: Option<LogicalItemId>,

    // =========================================================================
    // Range Session State (RFC-HAL-135B: Proper range session semantics)
    // =========================================================================
    /// True when a Shift-range session is active.
    /// Session starts on first Shift-range action, ends on non-Shift selection mutation.
    range_session_active: bool,

    /// Snapshot of selection at range session start.
    /// Combined with current range to produce `base ∪ range` on each update.
    /// This allows disjoint Ctrl/Cmd selections to persist during Shift-range.
    range_base_selection: HashSet<LogicalItemId>,

    /// Last computed range (start, end) for debugging and testing.
    /// Updated on each range session update.
    range_last_range: Option<(usize, usize)>,

    /// Disabled state (INV-D1).
    pub disabled: bool,

    // =========================================================================
    // RFC-HAL-136: Transactional Selection State
    // =========================================================================
    /// RFC-HAL-136: Selection interaction model.
    /// Determines whether selection mutations are immediate or transactional.
    pub interaction_model: SelectionInteractionModel,

    /// RFC-HAL-136: Committed selection (immutable during active transaction).
    /// INV-SEL-TXN-STATE-2: Only modified by commit_transaction().
    /// In Immediate mode, this is unused (always empty).
    committed_selection: HashSet<LogicalItemId>,

    /// RFC-HAL-136: Transaction active flag.
    /// INV-SEL-TXN-LIFE-5: At most one active transaction.
    /// INV-SEL-TXN-LIFE-4: Nested transactions are forbidden.
    transaction_active: bool,

    /// Config-time lock: true after first event processed.
    /// INV-INTERACTION-MODEL-LOCK-1: interaction_model is fixed at config-time.
    /// INV-INTERACTION-MODEL-LOCK-2: Runtime switching is unsupported after first event.
    interaction_model_locked: bool,
}

impl Default for ListState {
    fn default() -> Self {
        Self {
            focused_id: None,
            selected_ids: HashSet::new(),
            selection_mode: SelectionMode::None,
            anchor_id: None,
            range_anchor_id: None,
            // Range session state defaults
            range_session_active: false,
            range_base_selection: HashSet::new(),
            range_last_range: None,
            disabled: false,
            // RFC-HAL-136: Transactional state defaults
            interaction_model: SelectionInteractionModel::Immediate,
            committed_selection: HashSet::new(),
            transaction_active: false,
            interaction_model_locked: false,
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

    // ========================================================================
    // RFC-HAL-131D: Index ↔ LogicalItemId Conversion Helpers
    // ========================================================================

    /// RFC-HAL-131D: Convert an index to LogicalItemId.
    /// INV-STATE-IDENTITY-1: All external indices are converted to LogicalItemId.
    #[inline]
    pub fn index_to_id(index: usize) -> LogicalItemId {
        LogicalItemId::new(index as u64)
    }

    /// RFC-HAL-131D: Convert a LogicalItemId to index.
    /// Used for visual state queries and range computations.
    #[inline]
    pub fn id_to_index(id: LogicalItemId) -> usize {
        id.0 as usize
    }

    /// RFC-HAL-131D: Get focused index for compatibility.
    /// Returns the index representation of the focused LogicalItemId.
    pub fn focused_index(&self) -> Option<usize> {
        self.focused_id.map(Self::id_to_index)
    }

    /// RFC-HAL-131D: Check if an index is selected.
    /// INV-STATE-IDENTITY-1: Query by LogicalItemId internally.
    pub fn is_selected(&self, index: usize) -> bool {
        self.selected_ids.contains(&Self::index_to_id(index))
    }

    /// RFC-HAL-131D: Check if an index is focused.
    /// INV-STATE-IDENTITY-1: Query by LogicalItemId internally.
    pub fn is_focused(&self, index: usize) -> bool {
        self.focused_id == Some(Self::index_to_id(index))
    }

    /// RFC-HAL-131D: Get selected indices for compatibility.
    /// Returns the index representation of all selected LogicalItemIds.
    pub fn selected_indices(&self) -> HashSet<usize> {
        self.selected_ids
            .iter()
            .map(|id| Self::id_to_index(*id))
            .collect()
    }

    /// FIX B1: Get the minimum selected index as anchor fallback.
    /// When SHIFT+Click has no anchor and no focus, use the first (minimum)
    /// selected item as anchor instead of falling back to the clicked index.
    /// This provides more intuitive range extension behavior.
    pub fn first_selected_index(&self) -> Option<usize> {
        self.selected_ids
            .iter()
            .map(|id| Self::id_to_index(*id))
            .min()
    }

    /// RFC-HAL-135: Get persistent anchor index for invariant testing.
    /// Returns the index representation of the anchor LogicalItemId.
    pub fn anchor_index(&self) -> Option<usize> {
        self.anchor_id.map(Self::id_to_index)
    }

    /// Get range anchor index for Shift+* range selection.
    /// Returns the index representation of the range_anchor LogicalItemId.
    pub fn range_anchor_index(&self) -> Option<usize> {
        self.range_anchor_id.map(Self::id_to_index)
    }

    /// Clear the range anchor (e.g., when transaction ends or selection is cleared).
    pub fn clear_range_anchor(&mut self) {
        self.range_anchor_id = None;
    }

    // =========================================================================
    // Range Session Management (RFC-HAL-135B: Proper range session semantics)
    // =========================================================================

    /// Check if a range session is currently active.
    pub fn is_range_session_active(&self) -> bool {
        self.range_session_active
    }

    /// Get the last computed range (for testing/debugging).
    pub fn range_last_range(&self) -> Option<(usize, usize)> {
        self.range_last_range
    }

    /// Begin a new range session with the given anchor and base selection snapshot.
    ///
    /// R3 — Range session start rule:
    /// - Set `range_session_active = true`
    /// - Set `range_base_selection = selected_ids.clone()` (snapshot before range applied)
    /// - Set `range_anchor_id` from the provided anchor index
    /// - Also sets `anchor_id` for backward compatibility if not already set
    fn begin_range_session(&mut self, anchor_index: usize) {
        self.range_session_active = true;
        self.range_base_selection = self.selected_ids.clone();
        self.range_anchor_id = Some(Self::index_to_id(anchor_index));
        // Also set persistent anchor for backward compatibility
        if self.anchor_id.is_none() {
            self.anchor_id = Some(Self::index_to_id(anchor_index));
        }
        self.range_last_range = None;
    }

    /// Update the current range session with a new end index.
    ///
    /// R4 — Range session update rule:
    /// - Anchor is FIXED: `range_anchor_id` (do not change it)
    /// - Compute `new_range = [anchor..end]`
    /// - For Multi mode: Set `selected_ids = range_base_selection ∪ new_range`
    /// - For Single mode: Set `selected_ids = {end_index}` (range collapses to single)
    /// - For None mode: Selection stays empty
    /// - Update `range_last_range`.
    ///
    /// Returns true if selection changed.
    fn apply_range_session(&mut self, end_index: usize, item_count: usize) -> bool {
        let anchor_index = match self.range_anchor_id {
            Some(id) => Self::id_to_index(id),
            None => return false, // No anchor means no session
        };

        // Compute range
        let start = anchor_index.min(end_index);
        let end = anchor_index
            .max(end_index)
            .min(item_count.saturating_sub(1));

        // Record for debugging
        self.range_last_range = Some((start, end));

        // Save old selection for change detection
        let old_selection = self.selected_ids.clone();

        match self.selection_mode {
            SelectionMode::None => {
                // Selection stays empty
                self.selected_ids.clear();
            }
            SelectionMode::Single => {
                // Single mode: range collapses to just the end index
                self.selected_ids.clear();
                self.selected_ids.insert(Self::index_to_id(end_index));
            }
            SelectionMode::Multi => {
                // R4: selected_ids = base ∪ new_range
                // Start with base selection
                self.selected_ids = self.range_base_selection.clone();

                // Add the new range
                for i in start..=end {
                    self.selected_ids.insert(Self::index_to_id(i));
                }
            }
        }

        self.selected_ids != old_selection
    }

    /// End the current range session.
    ///
    /// R5 — Range session termination rule:
    /// Clear `range_session_active`, `range_anchor_id`, `range_base_selection`, `range_last_range`.
    fn end_range_session(&mut self) {
        self.range_session_active = false;
        self.range_anchor_id = None;
        self.range_base_selection.clear();
        self.range_last_range = None;
    }

    /// Finalize a range gesture completely, preventing any implicit extension.
    ///
    /// INV-RANGE-LIFECYCLE-1 — Range gesture finalization:
    /// After a range gesture completes (e.g., Shift+Drag ends):
    /// - Range session terminates (via end_range_session)
    /// - Focus is cleared (prevents keyboard-initiated implicit extension)
    /// - In transactional mode, anchor is cleared (prevents Shift+Click fallback)
    ///
    /// This makes implicit extension impossible: no focus, no anchor (in txn mode),
    /// no range session. Subsequent range gestures must establish their own anchors.
    fn finalize_range_gesture(&mut self) {
        self.end_range_session();
        // INV-RANGE-FINALIZE-1: Clear focus to prevent implicit extension
        self.focused_id = None;
        // INV-TRX-ANCHOR-1: In transactional mode, clear anchor to prevent Shift+Click fallback
        if self.is_transactional() && self.transaction_active {
            self.anchor_id = None;
        }
    }

    // =========================================================================
    // RFC-HAL-136: Transactional Selection Methods
    // =========================================================================

    /// RFC-HAL-136: Check if transactional mode is active.
    pub fn is_transactional(&self) -> bool {
        self.interaction_model == SelectionInteractionModel::Transactional
    }

    /// RFC-HAL-136: Check if a transaction is currently active.
    ///
    /// INV-SEL-TXN-LIFE-5: At most one active transaction per widget instance.
    pub fn is_transaction_active(&self) -> bool {
        self.transaction_active
    }

    /// RFC-HAL-136: Begin a transactional selection session.
    ///
    /// INV-SEL-TXN-LIFE-1: Entry into transactional mode MUST be explicit.
    /// INV-SEL-TXN-LIFE-4: Nested transactions are forbidden.
    /// INV-SEL-TXN-LIFE-5: At most one active transaction per widget instance.
    ///
    /// Returns true if transaction was started, false if already in transaction.
    pub fn begin_transaction(&mut self) -> bool {
        // INV-SEL-TXN-LIFE-4: Forbid nested transactions
        if self.transaction_active {
            return false;
        }

        // Only valid in Transactional mode
        if self.interaction_model != SelectionInteractionModel::Transactional {
            return false;
        }

        // INV-SEL-TXN-STATE-1: Working and committed are distinct.
        // Copy current selection to committed, then use selected_ids as working.
        self.committed_selection = self.selected_ids.clone();
        self.transaction_active = true;
        true
    }

    /// RFC-HAL-136: Commit the transactional selection session.
    ///
    /// INV-SEL-TXN-LIFE-2: Termination only via explicit commit/cancel/mode switch.
    /// INV-SEL-TXN-COMMIT-1: Without explicit commit, working selection has no external effect.
    /// INV-SEL-TXN-COMMIT-2: Commit produces a snapshot of the working selection.
    /// INV-SEL-TXN-STATE-3: Commit atomically replaces committed selection.
    ///
    /// Returns the committed selection snapshot, or None if no transaction was active.
    pub fn commit_transaction(&mut self) -> Option<HashSet<LogicalItemId>> {
        if !self.transaction_active {
            return None;
        }

        // INV-SEL-TXN-STATE-3: Atomic replacement of committed selection
        self.committed_selection = self.selected_ids.clone();
        self.transaction_active = false;
        // R5: End range session on transaction end
        self.end_range_session();

        // Return snapshot of committed selection
        Some(self.committed_selection.clone())
    }

    /// RFC-HAL-136: Cancel the transactional selection session.
    ///
    /// INV-SEL-TXN-LIFE-2: Termination only via explicit commit/cancel/mode switch.
    /// INV-SEL-TXN-STATE-4: Cancel restores working selection to committed selection.
    /// INV-SEL-TXN-CANCEL-1: Transactional selection MUST be cancellable.
    /// INV-TRX-ESC-1: In transactional mode, cancel leaves system in active transactional state.
    ///
    /// Effects:
    /// - discard working selection
    /// - restore last committed state
    /// - leave focus unchanged
    /// - clear range anchor
    /// - in transactional mode: remain in active transaction (INV-TRX-ESC-1)
    ///
    /// Returns true if a transaction was cancelled, false if none was active.
    pub fn cancel_transaction(&mut self) -> bool {
        if !self.transaction_active {
            return false;
        }

        // INV-SEL-TXN-STATE-4: Restore working to committed
        self.selected_ids = self.committed_selection.clone();

        // INV-TRX-ESC-1: In transactional mode, remain in active transactional state.
        // The invariant requires: interaction_model == Transactional → transaction_active == true.
        // Only mode switch (set_interaction_model) may set transaction_active = false.
        // Cancel in transactional mode resets working selection but keeps transaction active.
        if !self.is_transactional() {
            self.transaction_active = false;
        }

        // R5: End range session on transaction cancel
        self.end_range_session();
        self.anchor_id = None;

        // Focus is left unchanged per RFC-HAL-136 Section G
        true
    }

    /// RFC-HAL-136: Get the working selection (current selection being edited).
    ///
    /// In Immediate mode, returns the authoritative selection.
    /// In Transactional mode during transaction, returns the working set.
    pub fn working_selection(&self) -> &HashSet<LogicalItemId> {
        &self.selected_ids
    }

    /// RFC-HAL-136: Get the committed selection.
    ///
    /// In Immediate mode, returns empty set (unused).
    /// In Transactional mode, returns the last committed selection.
    /// INV-SEL-TXN-STATE-2: Committed selection immutable during active transaction.
    pub fn committed_selection(&self) -> &HashSet<LogicalItemId> {
        &self.committed_selection
    }

    /// RFC-HAL-136: Get the committed selection as indices.
    ///
    /// Returns the index representation of all committed LogicalItemIds.
    pub fn committed_indices(&self) -> HashSet<usize> {
        self.committed_selection
            .iter()
            .map(|id| Self::id_to_index(*id))
            .collect()
    }

    /// RFC-HAL-136: Set the interaction model.
    ///
    /// INV-INTERACTION-MODEL-LOCK-1: interaction_model is fixed at config-time.
    /// INV-INTERACTION-MODEL-LOCK-2: Runtime switching is unsupported after first event.
    ///
    /// If called after the model is locked (first event), this is a no-op in release
    /// and debug_asserts in debug mode.
    ///
    /// Changing the model cancels any active transaction.
    /// INV-SEL-TXN-LIFE-2: Mode switch terminates transaction.
    pub fn set_interaction_model(&mut self, model: SelectionInteractionModel) {
        // INV-INTERACTION-MODEL-LOCK-2: No-op if locked
        if self.interaction_model_locked {
            debug_assert!(
                false,
                "INV-INTERACTION-MODEL-LOCK-2 VIOLATION: set_interaction_model() called after first event"
            );
            return;
        }

        if self.interaction_model == model {
            return;
        }

        // Cancel any active transaction on mode switch
        if self.transaction_active {
            self.cancel_transaction();
        }

        self.interaction_model = model;

        // Clear transactional state when switching to Immediate
        if model == SelectionInteractionModel::Immediate {
            self.committed_selection.clear();
        }
    }

    /// Lock the interaction model after first event.
    ///
    /// INV-INTERACTION-MODEL-LOCK-1: interaction_model is fixed at config-time.
    /// Called automatically on first input event.
    pub fn lock_interaction_model(&mut self) {
        self.interaction_model_locked = true;
    }

    /// Check if interaction model is locked.
    pub fn is_interaction_model_locked(&self) -> bool {
        self.interaction_model_locked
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
    /// Move focus up by one item. RFC-HAL-135B K.1: selection/anchor unchanged.
    FocusUp,
    /// Move focus down by one item. RFC-HAL-135B K.1: selection/anchor unchanged.
    FocusDown,
    /// Move focus to first item. RFC-HAL-135B K.2: selection/anchor unchanged.
    FocusHome,
    /// Move focus to last item. RFC-HAL-135B K.2: selection/anchor unchanged.
    FocusEnd,

    /// Move focus up, extending selection from anchor (Shift+Up).
    ExtendUp,
    /// Move focus down, extending selection from anchor (Shift+Down).
    ExtendDown,
    /// Move focus to first, extending selection from anchor (Shift+Home).
    ExtendHome,
    /// Move focus to last, extending selection from anchor (Shift+End).
    ExtendEnd,

    /// Move focus up by one page. RFC-HAL-135B K.2: selection/anchor unchanged.
    FocusPageUp { page_size: usize },
    /// Move focus down by one page. RFC-HAL-135B K.2: selection/anchor unchanged.
    FocusPageDown { page_size: usize },
    /// Move focus up by page, extending selection from anchor (Shift+PageUp).
    ExtendPageUp { page_size: usize },
    /// Move focus down by page, extending selection from anchor (Shift+PageDown).
    ExtendPageDown { page_size: usize },

    /// Move focus up without changing selection (Ctrl+Up).
    MoveFocusUp,
    /// Move focus down without changing selection (Ctrl+Down).
    MoveFocusDown,
    /// Move focus to first item without changing selection (Ctrl+Home).
    MoveFocusHome,
    /// Move focus to last item without changing selection (Ctrl+End).
    MoveFocusEnd,
    /// Move focus up by page without changing selection (Ctrl+PageUp).
    MoveFocusPageUp { page_size: usize },
    /// Move focus down by page without changing selection (Ctrl+PageDown).
    MoveFocusPageDown { page_size: usize },

    /// Pointer click on a row (plain click: clears and selects).
    Click { index: usize },
    /// Shift+Click: extend selection from anchor to index.
    ShiftClick { index: usize },
    /// Ctrl/Cmd+Click: toggle selection of index.
    CtrlClick { index: usize },

    /// RFC-HAL-135: Drag selection with explicit anchor.
    /// Sets selection to range(anchor..index) WITHOUT modifying persistent anchor.
    /// INV-LIST-SEL-NO-ANCHOR-MUTATION: persistent anchor unchanged.
    /// INV-LIST-SEL-DRAG-MOVE-1: uses drag_anchor, not persistent anchor.
    DragSelect { anchor: usize, index: usize },

    /// RFC-HAL-136: End a Shift+Drag gesture.
    /// INV-TRX-ANCHOR-1: In transactional mode, clears range anchor to prevent implicit extension.
    DragEnd,

    /// Toggle selection of focused item (Space key in Multi mode).
    ToggleFocused,

    /// Activate focused item (Enter key). MUST NOT change selection.
    Activate,

    /// RFC-HAL-131E: Set focus to a specific index without changing selection.
    /// Used for projected focus actions on unrealized items.
    FocusTo { index: usize },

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
// Core Reducer (RFC-HAL-114 Stage 1, RFC-HAL-142 Interaction Reducer)
// ============================================================================
//
// This reducer is an INTERACTION REDUCER per RFC-HAL-142:
// - Mutates ONLY interaction state (ListState)
// - NEVER reads visual state (hovered, pressed, pointer tracking)
// - NEVER mutates visual state
//
// Visual state is derived AFTER reducer runs, during paint phase.
// This separation ensures:
// - Testable logic without rendering
// - No visual-induced behavior changes
// - Deterministic interaction outcomes
// ============================================================================

/// Pure reducer for List selection state.
///
/// RFC-HAL-142 INTERACTION REDUCER: Mutates only interaction state.
///
/// Mutates `state` synchronously. Returns what changed.
///
/// RFC-HAL-142 compliance:
/// - INV-STATE-UPDATE-1: This reducer mutates ONLY ListState (interaction)
/// - INV-VIS-INT-SEP-1: Visual state is NEVER read in this reducer
/// - INV-VIS-INT-SEP-2: No behavior depends on visual state
///
/// Invariants enforced:
/// - Disabled state ignores all actions (INV-D1)
/// - Selection is identity-based (INV-STATE-IDENTITY-1)
/// - Focus and selection are independent (INV-STATE1)
/// - Enter/Activate never mutates selection (INV-K2a)
/// - Range selection only in Multi mode (INV-P2)
/// - INV-NO-IMPLICIT-REALIZE-1: State changes never trigger realization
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
            state.end_range_session();
            let had_selection = !state.selected_ids.is_empty();
            state.selected_ids.clear();
            state.anchor_id = None;
            result.selection_changed = had_selection;
        }
        return result;
    }

    match action {
        // ====================================================================
        // Focus Movement (no modifier) — RFC-HAL-135B K.1/K.2
        // R5: Terminate range session on non-Shift focus action.
        // FORBID-LIST-KBD-1: Arrow keys must not select implicitly.
        // Selection and anchor unchanged.
        // ====================================================================
        ListAction::FocusUp => {
            // R5: End any active range session
            state.end_range_session();
            let current_idx = state.focused_index();
            let new_focus = match current_idx {
                Some(idx) if idx > 0 => idx - 1,
                Some(_) => 0,
                None => item_count - 1,
            };
            state.focused_id = Some(ListState::index_to_id(new_focus));
            // RFC-HAL-135B K.1: Selection unchanged, anchor unchanged
        }

        ListAction::FocusDown => {
            // R5: End any active range session
            state.end_range_session();
            let current_idx = state.focused_index();
            let new_focus = match current_idx {
                Some(idx) if idx < item_count - 1 => idx + 1,
                Some(_) => item_count - 1,
                None => 0,
            };
            state.focused_id = Some(ListState::index_to_id(new_focus));
            // RFC-HAL-135B K.1: Selection unchanged, anchor unchanged
        }

        ListAction::FocusHome => {
            // R5: End any active range session
            state.end_range_session();
            state.focused_id = Some(ListState::index_to_id(0));
            // RFC-HAL-135B K.2: Selection unchanged, anchor unchanged
        }

        ListAction::FocusEnd => {
            // R5: End any active range session
            state.end_range_session();
            let last = item_count - 1;
            state.focused_id = Some(ListState::index_to_id(last));
            // RFC-HAL-135B K.2: Selection unchanged, anchor unchanged
        }

        ListAction::FocusPageUp { page_size } => {
            // R5: End any active range session
            state.end_range_session();
            let current_idx = state.focused_index();
            let new_focus = match current_idx {
                Some(idx) => idx.saturating_sub(page_size),
                None => 0,
            };
            state.focused_id = Some(ListState::index_to_id(new_focus));
            // RFC-HAL-135B K.2: Selection unchanged, anchor unchanged
        }

        ListAction::FocusPageDown { page_size } => {
            // R5: End any active range session
            state.end_range_session();
            let current_idx = state.focused_index();
            let new_focus = match current_idx {
                Some(idx) => (idx + page_size).min(item_count - 1),
                None => page_size.min(item_count - 1),
            };
            state.focused_id = Some(ListState::index_to_id(new_focus));
            // RFC-HAL-135B K.2: Selection unchanged, anchor unchanged
        }

        // ====================================================================
        // Focus Movement with Range Extension (Shift) — INV-K4
        // R3/R4: Range session semantics - base ∪ range, anchor fixed during session.
        // ====================================================================
        ListAction::ExtendUp => {
            let current_idx = state.focused_index();
            let new_focus = match current_idx {
                Some(idx) if idx > 0 => idx - 1,
                Some(_) => 0,
                None => item_count - 1,
            };
            // R3: Start session if not active, anchor = pre-move focus
            if !state.range_session_active {
                let anchor = current_idx.unwrap_or(new_focus);
                state.begin_range_session(anchor);
            }
            state.focused_id = Some(ListState::index_to_id(new_focus));
            // R4: Apply range session (base ∪ range)
            result.selection_changed = state.apply_range_session(new_focus, item_count);
        }

        ListAction::ExtendDown => {
            let current_idx = state.focused_index();
            let new_focus = match current_idx {
                Some(idx) if idx < item_count - 1 => idx + 1,
                Some(_) => item_count - 1,
                None => 0,
            };
            // R3: Start session if not active, anchor = pre-move focus
            if !state.range_session_active {
                let anchor = current_idx.unwrap_or(new_focus);
                state.begin_range_session(anchor);
            }
            state.focused_id = Some(ListState::index_to_id(new_focus));
            // R4: Apply range session (base ∪ range)
            result.selection_changed = state.apply_range_session(new_focus, item_count);
        }

        ListAction::ExtendHome => {
            let current_idx = state.focused_index();
            // R3: Start session if not active, anchor = pre-move focus
            if !state.range_session_active {
                let anchor = current_idx.unwrap_or(0);
                state.begin_range_session(anchor);
            }
            state.focused_id = Some(ListState::index_to_id(0));
            // R4: Apply range session (base ∪ range)
            result.selection_changed = state.apply_range_session(0, item_count);
        }

        ListAction::ExtendEnd => {
            let current_idx = state.focused_index();
            let last = item_count - 1;
            // R3: Start session if not active, anchor = pre-move focus
            if !state.range_session_active {
                let anchor = current_idx.unwrap_or(last);
                state.begin_range_session(anchor);
            }
            state.focused_id = Some(ListState::index_to_id(last));
            // R4: Apply range session (base ∪ range)
            result.selection_changed = state.apply_range_session(last, item_count);
        }

        ListAction::ExtendPageUp { page_size } => {
            let current_idx = state.focused_index();
            let new_focus = match current_idx {
                Some(idx) => idx.saturating_sub(page_size),
                None => 0,
            };
            // R3: Start session if not active, anchor = pre-move focus
            if !state.range_session_active {
                let anchor = current_idx.unwrap_or(new_focus);
                state.begin_range_session(anchor);
            }
            state.focused_id = Some(ListState::index_to_id(new_focus));
            // R4: Apply range session (base ∪ range)
            result.selection_changed = state.apply_range_session(new_focus, item_count);
        }

        ListAction::ExtendPageDown { page_size } => {
            let current_idx = state.focused_index();
            let new_focus = match current_idx {
                Some(idx) => (idx + page_size).min(item_count - 1),
                None => page_size.min(item_count - 1),
            };
            // R3: Start session if not active, anchor = pre-move focus
            if !state.range_session_active {
                let anchor = current_idx.unwrap_or(new_focus);
                state.begin_range_session(anchor);
            }
            state.focused_id = Some(ListState::index_to_id(new_focus));
            // R4: Apply range session (base ∪ range)
            result.selection_changed = state.apply_range_session(new_focus, item_count);
        }

        // ====================================================================
        // Focus-Only Movement (Ctrl+Arrow) — INV-K5
        // Move focus without changing selection. Anchor unchanged.
        // R5: Terminate range session on non-Shift focus action.
        // ====================================================================
        ListAction::MoveFocusUp => {
            // R5: End any active range session
            state.end_range_session();
            let current_idx = state.focused_index();
            let new_focus = match current_idx {
                Some(idx) if idx > 0 => idx - 1,
                Some(_) => 0,
                None => item_count - 1,
            };
            state.focused_id = Some(ListState::index_to_id(new_focus));
            // Selection unchanged. Anchor unchanged.
        }

        ListAction::MoveFocusDown => {
            // R5: End any active range session
            state.end_range_session();
            let current_idx = state.focused_index();
            let new_focus = match current_idx {
                Some(idx) if idx < item_count - 1 => idx + 1,
                Some(_) => item_count - 1,
                None => 0,
            };
            state.focused_id = Some(ListState::index_to_id(new_focus));
            // Selection unchanged. Anchor unchanged.
        }

        ListAction::MoveFocusHome => {
            // R5: End any active range session
            state.end_range_session();
            state.focused_id = Some(ListState::index_to_id(0));
            // Selection unchanged. Anchor unchanged.
        }

        ListAction::MoveFocusEnd => {
            // R5: End any active range session
            state.end_range_session();
            let last = item_count - 1;
            state.focused_id = Some(ListState::index_to_id(last));
            // Selection unchanged. Anchor unchanged.
        }

        ListAction::MoveFocusPageUp { page_size } => {
            // R5: End any active range session
            state.end_range_session();
            let current_idx = state.focused_index();
            let new_focus = match current_idx {
                Some(idx) => idx.saturating_sub(page_size),
                None => 0,
            };
            state.focused_id = Some(ListState::index_to_id(new_focus));
            // Selection unchanged. Anchor unchanged.
        }

        ListAction::MoveFocusPageDown { page_size } => {
            // R5: End any active range session
            state.end_range_session();
            let current_idx = state.focused_index();
            let new_focus = match current_idx {
                Some(idx) => (idx + page_size).min(item_count - 1),
                None => page_size.min(item_count - 1),
            };
            state.focused_id = Some(ListState::index_to_id(new_focus));
            // Selection unchanged. Anchor unchanged.
        }

        // ====================================================================
        // Pointer Click — INV-P1
        // R5: Terminate range session on non-Shift selection action.
        // ====================================================================
        ListAction::Click { index } => {
            if index < item_count {
                // R5: End any active range session
                state.end_range_session();
                state.focused_id = Some(ListState::index_to_id(index));
                result.selection_changed = apply_single_selection(state, index);
            }
        }

        // ====================================================================
        // Shift+Click — INV-P2
        // R3: Uses persistent anchor (anchor_id), not drag anchor.
        // RFC-HAL-135 T15: After drag, Shift+Click extends from PERSISTENT anchor.
        // RFC-HAL-135: Shift+Click REPLACES selection with range(anchor..target).
        // RFC-HAL-136 INV-TRX-ADD-1: In transactional mode, ADD to selection instead.
        // RFC-HAL-136 INV-TRX-ANCHOR-2: In transactional mode, don't use focus as fallback.
        // ====================================================================
        ListAction::ShiftClick { index } => {
            if index < item_count {
                // Always end existing session and start fresh with persistent anchor
                // RFC-HAL-135 T15: Shift+Click after drag uses persistent anchor, not drag anchor
                state.end_range_session();
                // INV-TRX-ANCHOR-2: In transactional mode, don't use focus as anchor fallback.
                // This prevents implicit extension from a previous drag's focus position.
                //
                // FIX B1: Anchor fallback chain for multi-select (immediate mode):
                // 1. anchor_index() - persistent anchor from previous selection
                // 2. focused_index() - current focus position
                // 3. first_selected_index() - minimum selected item (if any selection exists)
                // 4. index - clicked position (range becomes single item)
                //
                // This ensures SHIFT+Click with no anchor/focus but existing selection
                // extends from the first selected item, not from 0 or clicked position.
                let anchor = if state.is_transactional() && state.is_transaction_active() {
                    state.anchor_index().unwrap_or(index)
                } else {
                    state
                        .anchor_index()
                        .or(state.focused_index())
                        .or(state.first_selected_index())
                        .unwrap_or(index)
                };
                // RFC-HAL-135: In immediate mode, REPLACE selection with range.
                // RFC-HAL-136 INV-TRX-ADD-1: In transactional mode, ADD to selection.
                if !state.is_transactional() || !state.is_transaction_active() {
                    state.selected_ids.clear();
                }
                state.begin_range_session(anchor);
                state.focused_id = Some(ListState::index_to_id(index));
                // Apply range session (base ∪ range in transactional, range only in immediate)
                result.selection_changed = state.apply_range_session(index, item_count);
            }
        }

        // ====================================================================
        // Ctrl+Click — INV-P2
        // R5: Terminate range session on non-Shift selection action.
        // ====================================================================
        ListAction::CtrlClick { index } => {
            if index < item_count {
                // R5: End any active range session
                state.end_range_session();
                state.focused_id = Some(ListState::index_to_id(index));
                result.selection_changed = apply_toggle_selection(state, index);
            }
        }

        // ====================================================================
        // RFC-HAL-135: Drag Select — INV-LIST-SEL-DRAG-MOVE-1
        // Each NEW drag (different anchor) starts a fresh session.
        // Moves within the same drag continue the session.
        // RFC-HAL-135 D.5: Selection = range(drag_anchor...hovered), NOT base ∪ range.
        // RFC-HAL-136 INV-TRX-ADD-1: In transactional mode, ADD to selection instead.
        // ====================================================================
        ListAction::DragSelect { anchor, index } => {
            if anchor < item_count && index < item_count {
                let anchor_id = ListState::index_to_id(anchor);
                // Detect new drag: no session OR anchor changed
                let is_new_drag =
                    !state.range_session_active || state.range_anchor_id != Some(anchor_id);
                if is_new_drag {
                    // End previous session (if any) and start fresh
                    state.end_range_session();
                    // RFC-HAL-135 D.5: In immediate mode, REPLACE selection with range only.
                    // RFC-HAL-136 INV-TRX-ADD-1: In transactional mode, ADD to selection.
                    if !state.is_transactional() || !state.is_transaction_active() {
                        state.selected_ids.clear();
                    }
                    state.begin_range_session(anchor);
                }
                // Focus follows drag end
                state.focused_id = Some(ListState::index_to_id(index));
                // Apply range session (base ∪ range in transactional, range only in immediate)
                result.selection_changed = state.apply_range_session(index, item_count);
            }
        }

        // ====================================================================
        // RFC-HAL-135: Drag End — INV-RANGE-LIFECYCLE-1
        // Called when a Shift+Drag gesture completes (pointer up after drag).
        // Centralizes all range finalization in finalize_range_gesture().
        // ====================================================================
        ListAction::DragEnd => {
            state.finalize_range_gesture();
        }

        // ====================================================================
        // Toggle Focused (Space) — INV-K2
        // R5: Terminate range session on non-Shift selection action.
        // ====================================================================
        ListAction::ToggleFocused => {
            if let Some(idx) = state.focused_index() {
                if idx < item_count {
                    // R5: End any active range session
                    state.end_range_session();
                    result.selection_changed = apply_toggle_selection(state, idx);
                }
            }
        }

        // ====================================================================
        // Activate (Enter) — INV-K2a
        // ====================================================================
        ListAction::Activate => {
            // MUST NOT change selection
            if let Some(idx) = state.focused_index() {
                if idx < item_count {
                    result.activated = true;
                    result.activated_index = Some(idx);
                }
            }
        }

        // ====================================================================
        // RFC-HAL-131E: Focus To Specific Index
        // R5: Terminate range session on non-Shift focus action.
        // ====================================================================
        ListAction::FocusTo { index } => {
            // Set focus without changing selection
            // INV-STATE-IDENTITY-1: Focus stored as LogicalItemId
            if index < item_count {
                // R5: End any active range session
                state.end_range_session();
                state.focused_id = Some(ListState::index_to_id(index));
                // FIX A1: In transactional mode, also set anchor so SHIFT+Click can extend from it.
                // In immediate mode, plain click uses ListAction::Click which sets anchor.
                // In transactional mode, plain click uses FocusTo to avoid mutating selection,
                // but we still need to set anchor for subsequent SHIFT+Click to work.
                // Keyboard navigation (FocusUp/FocusDown) has its own handlers that don't set anchor.
                if state.is_transactional() {
                    state.anchor_id = Some(ListState::index_to_id(index));
                }
            }
            // result.selection_changed stays false - we didn't change selection
        }

        // ====================================================================
        // Clear Selection
        // R5: Terminate range session on selection-clearing action.
        // ====================================================================
        ListAction::ClearSelection => {
            // R5: End any active range session
            state.end_range_session();
            let had_selection = !state.selected_ids.is_empty();
            state.selected_ids.clear();
            state.anchor_id = None;
            result.selection_changed = had_selection;
        }

        // ====================================================================
        // Empty Space Click — INV-E1, INV-E2
        // R5: Terminate range session on selection-clearing action.
        // ====================================================================
        ListAction::ClickEmptySpace => {
            // R5: End any active range session
            state.end_range_session();
            // INV-E2: Does not change focus
            // INV-E1: Clears selection in Single mode, also in Multi by default
            let had_selection = !state.selected_ids.is_empty();
            state.selected_ids.clear();
            state.anchor_id = None;
            result.selection_changed = had_selection;
        }
    }

    // INV-TRX-ESC-1: Transactional mode must never have transaction_active == false.
    // This invariant ensures Shift+Drag always uses additive semantics in transactional mode.
    debug_assert!(
        !(state.is_transactional() && !state.transaction_active),
        "INV-TRX-ESC-1 violated: transactional mode without active transaction"
    );

    result
}

// ============================================================================
// Selection Helpers (RFC-HAL-131D: Use LogicalItemId internally)
// ============================================================================

/// Apply single selection: clear existing and select the given index.
/// Returns true if selection changed.
/// INV-STATE-IDENTITY-1: Stores as LogicalItemId internally.
fn apply_single_selection(state: &mut ListState, index: usize) -> bool {
    let id = ListState::index_to_id(index);
    match state.selection_mode {
        SelectionMode::None => {
            // No selection allowed, but anchor tracks for potential mode change
            let had_selection = !state.selected_ids.is_empty();
            state.selected_ids.clear();
            state.anchor_id = Some(id);
            had_selection
        }
        SelectionMode::Single | SelectionMode::Multi => {
            let old_selection = state.selected_ids.clone();
            state.selected_ids.clear();
            state.selected_ids.insert(id);
            state.anchor_id = Some(id);
            state.selected_ids != old_selection
        }
    }
}

/// Toggle selection of a single index.
/// Returns true if selection changed.
/// INV-STATE-IDENTITY-1: Stores as LogicalItemId internally.
/// INV-A2: Anchor is NOT reset on toggle operations (Ctrl+Click, Space).
fn apply_toggle_selection(state: &mut ListState, index: usize) -> bool {
    let id = ListState::index_to_id(index);
    match state.selection_mode {
        SelectionMode::None => {
            // No selection allowed
            false
        }
        SelectionMode::Single => {
            // FIX B2: In single-select mode, CTRL+Click behaves like plain click
            // (just select, don't toggle/deselect). This prevents CTRL+Click from
            // creating a no-selection state which is confusing in single-select UIs.
            // INV-A2: Anchor unchanged on toggle operations.
            let old_selection = state.selected_ids.clone();
            state.selected_ids.clear();
            state.selected_ids.insert(id);
            state.selected_ids != old_selection
        }
        SelectionMode::Multi => {
            // Multi mode: toggle the index without affecting others
            // INV-A2: Anchor unchanged on toggle.
            let was_selected = state.selected_ids.contains(&id);
            tracing::debug!(
                "[TOGGLE] index={} id={:?} was_selected={} selection_before={:?}",
                index,
                id,
                was_selected,
                state.selected_ids
            );
            if was_selected {
                state.selected_ids.remove(&id);
                tracing::debug!("[TOGGLE] REMOVED, selection_after={:?}", state.selected_ids);
                true
            } else {
                state.selected_ids.insert(id);
                tracing::debug!(
                    "[TOGGLE] INSERTED, selection_after={:?}",
                    state.selected_ids
                );
                true
            }
        }
    }
}
