//! Column Structure Controller (Stage 14)
//!
//! UI-agnostic controller that applies `ColumnStructureDirective` to an owned
//! column model. This is the ONLY place where column mutation is allowed.
//!
//! # Design Principles
//!
//! - Pure data mutation: no geometry, no layout, no UI
//! - Single point of mutation: all column changes go through this controller
//! - Deterministic: identical inputs produce identical outputs
//! - Testable: all behavior is explicit and verifiable
//!
//! # Invariants
//!
//! INV-CC-1: Column mutation ONLY occurs through `apply_directive`.
//! INV-CC-2: Controller owns the column model (not borrowed).
//! INV-CC-3: Invalid directives are ignored, not panicked.
//! INV-CC-4: No geometry access or layout calls.
//!
//! # Forbidden
//!
//! FORBID-CC-1: No geometry access.
//! FORBID-CC-2: No layout calls.
//! FORBID-CC-3: No mutation outside `apply_directive`.
//! FORBID-CC-4: No UI concepts (widgets, events, rendering).

use crate::widgets::list_view::{ColumnId, ColumnIndex, ColumnStructureDirective};

// ============================================================================
// Column Model
// ============================================================================

/// Column model for the structure controller.
///
/// This is a simplified representation of a column suitable for
/// structural operations (reorder, insert, remove).
///
/// # Design Notes
///
/// - `id`: Stable identity across reorders
/// - `width`: Preserved during reorder operations
/// - `visible`: Preserved during reorder operations
///
/// Geometry (x position, computed bounds) is NOT stored here.
/// That belongs to the view layer.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnModel {
    /// Stable column identity.
    pub id: ColumnId,
    /// Column width in pixels.
    pub width: f32,
    /// Whether the column is visible.
    pub visible: bool,
}

impl ColumnModel {
    /// Create a new visible column model.
    pub fn new(id: ColumnId, width: f32) -> Self {
        Self {
            id,
            width,
            visible: true,
        }
    }

    /// Create a new hidden column model.
    pub fn hidden(id: ColumnId, width: f32) -> Self {
        Self {
            id,
            width,
            visible: false,
        }
    }
}

// ============================================================================
// Apply Result
// ============================================================================

/// Result of applying a directive to the column controller.
///
/// # Variants
///
/// - `Applied`: The directive was successfully applied.
/// - `Ignored`: The directive was ignored (invalid indices, missing id, no-op).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyResult {
    /// The directive was successfully applied and columns were mutated.
    Applied,
    /// The directive was ignored (invalid indices, missing id, or no-op).
    Ignored,
}

// ============================================================================
// Column Structure Controller
// ============================================================================

/// Column structure controller.
///
/// Owns the column model and applies structural directives.
/// This is the ONLY place where column mutation is allowed.
///
/// # Invariants
///
/// INV-CC-1: Column mutation ONLY occurs through `apply_directive`.
/// INV-CC-2: Controller owns the column model (not borrowed).
/// INV-CC-3: Invalid directives are ignored, not panicked.
#[derive(Debug, Clone)]
pub struct ColumnStructureController {
    /// Owned column model.
    columns: Vec<ColumnModel>,
}

impl ColumnStructureController {
    /// Create a new controller with the given columns.
    pub fn new(columns: Vec<ColumnModel>) -> Self {
        Self { columns }
    }

    /// Create an empty controller.
    pub fn empty() -> Self {
        Self {
            columns: Vec::new(),
        }
    }

    /// Get the current column count.
    pub fn len(&self) -> usize {
        self.columns.len()
    }

    /// Check if the controller has no columns.
    pub fn is_empty(&self) -> bool {
        self.columns.is_empty()
    }

    /// Get an immutable reference to the columns.
    pub fn columns(&self) -> &[ColumnModel] {
        &self.columns
    }

    /// Get a column by index.
    pub fn get(&self, index: usize) -> Option<&ColumnModel> {
        self.columns.get(index)
    }

    /// Find a column's index by its ID.
    pub fn find_index(&self, id: ColumnId) -> Option<usize> {
        self.columns.iter().position(|c| c.id == id)
    }

    // ========================================================================
    // Directive Application
    // ========================================================================

    /// Apply a structure directive to the column model.
    ///
    /// This is the ONLY entry point for column mutation.
    ///
    /// # Returns
    ///
    /// - `ApplyResult::Applied`: The directive was applied and columns were mutated.
    /// - `ApplyResult::Ignored`: The directive was ignored (invalid, no-op, or None).
    ///
    /// # Invariants
    ///
    /// INV-CC-1: Column mutation ONLY occurs through this method.
    /// INV-CC-3: Invalid directives are ignored, not panicked.
    pub fn apply_directive(&mut self, directive: ColumnStructureDirective) -> ApplyResult {
        match directive {
            ColumnStructureDirective::None => {
                // No-op directive: ignore.
                ApplyResult::Ignored
            }
            ColumnStructureDirective::Move {
                column_id,
                from,
                to,
            } => self.apply_move(column_id, from, to),
        }
    }

    /// Apply a move directive.
    ///
    /// # Validation
    ///
    /// Returns `Ignored` if:
    /// - `from == to` (no-op)
    /// - `from` index out of bounds
    /// - `to` index out of bounds
    /// - Column at `from` does not have the expected `column_id`
    fn apply_move(
        &mut self,
        column_id: ColumnId,
        from: ColumnIndex,
        to: ColumnIndex,
    ) -> ApplyResult {
        let from_idx = from.0;
        let to_idx = to.0;

        // No-op: same position.
        if from_idx == to_idx {
            return ApplyResult::Ignored;
        }

        // Bounds check: from.
        if from_idx >= self.columns.len() {
            return ApplyResult::Ignored;
        }

        // Bounds check: to.
        if to_idx >= self.columns.len() {
            return ApplyResult::Ignored;
        }

        // Identity check: column at `from` must have the expected ID.
        if self.columns[from_idx].id != column_id {
            return ApplyResult::Ignored;
        }

        // INV-CC-1: Perform the move.
        // Remove from `from`, insert at `to`.
        let column = self.columns.remove(from_idx);
        self.columns.insert(to_idx, column);

        ApplyResult::Applied
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn make_columns(ids: &[u64]) -> Vec<ColumnModel> {
        ids.iter()
            .map(|&id| ColumnModel::new(ColumnId(id), 100.0))
            .collect()
    }

    fn column_ids(controller: &ColumnStructureController) -> Vec<u64> {
        controller.columns().iter().map(|c| c.id.0).collect()
    }

    // ========================================================================
    // Move: Basic Reorder
    // ========================================================================

    #[test]
    fn test_move_reorders_columns_forward() {
        // Move column 0 to position 2: [A, B, C] -> [B, C, A]
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Move {
            column_id: ColumnId(1),
            from: ColumnIndex(0),
            to: ColumnIndex(2),
        });

        assert_eq!(result, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![2, 3, 1]);
    }

    #[test]
    fn test_move_reorders_columns_backward() {
        // Move column 2 to position 0: [A, B, C] -> [C, A, B]
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Move {
            column_id: ColumnId(3),
            from: ColumnIndex(2),
            to: ColumnIndex(0),
        });

        assert_eq!(result, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![3, 1, 2]);
    }

    #[test]
    fn test_move_adjacent_columns() {
        // Move column 0 to position 1: [A, B, C] -> [B, A, C]
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Move {
            column_id: ColumnId(1),
            from: ColumnIndex(0),
            to: ColumnIndex(1),
        });

        assert_eq!(result, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![2, 1, 3]);
    }

    // ========================================================================
    // Move: No-op (from == to)
    // ========================================================================

    #[test]
    fn test_move_same_position_ignored() {
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Move {
            column_id: ColumnId(2),
            from: ColumnIndex(1),
            to: ColumnIndex(1),
        });

        assert_eq!(result, ApplyResult::Ignored);
        assert_eq!(column_ids(&controller), vec![1, 2, 3]); // Unchanged
    }

    // ========================================================================
    // Move: Invalid Indices
    // ========================================================================

    #[test]
    fn test_move_from_out_of_bounds_ignored() {
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Move {
            column_id: ColumnId(1),
            from: ColumnIndex(10), // Out of bounds
            to: ColumnIndex(0),
        });

        assert_eq!(result, ApplyResult::Ignored);
        assert_eq!(column_ids(&controller), vec![1, 2, 3]); // Unchanged
    }

    #[test]
    fn test_move_to_out_of_bounds_ignored() {
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Move {
            column_id: ColumnId(1),
            from: ColumnIndex(0),
            to: ColumnIndex(10), // Out of bounds
        });

        assert_eq!(result, ApplyResult::Ignored);
        assert_eq!(column_ids(&controller), vec![1, 2, 3]); // Unchanged
    }

    // ========================================================================
    // Move: ID Mismatch
    // ========================================================================

    #[test]
    fn test_move_wrong_column_id_ignored() {
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        // Column at index 0 has ID 1, not ID 999
        let result = controller.apply_directive(ColumnStructureDirective::Move {
            column_id: ColumnId(999), // Wrong ID
            from: ColumnIndex(0),
            to: ColumnIndex(2),
        });

        assert_eq!(result, ApplyResult::Ignored);
        assert_eq!(column_ids(&controller), vec![1, 2, 3]); // Unchanged
    }

    // ========================================================================
    // None Directive
    // ========================================================================

    #[test]
    fn test_none_directive_ignored() {
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::None);

        assert_eq!(result, ApplyResult::Ignored);
        assert_eq!(column_ids(&controller), vec![1, 2, 3]); // Unchanged
    }

    // ========================================================================
    // Controller State: Before/After Explicit
    // ========================================================================

    #[test]
    fn test_controller_state_explicit_before_after() {
        let mut controller = ColumnStructureController::new(make_columns(&[10, 20, 30, 40]));

        // Before: [10, 20, 30, 40]
        assert_eq!(column_ids(&controller), vec![10, 20, 30, 40]);
        assert_eq!(controller.len(), 4);

        // Move 30 from index 2 to index 0
        let result = controller.apply_directive(ColumnStructureDirective::Move {
            column_id: ColumnId(30),
            from: ColumnIndex(2),
            to: ColumnIndex(0),
        });

        // After: [30, 10, 20, 40]
        assert_eq!(result, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![30, 10, 20, 40]);
        assert_eq!(controller.len(), 4);

        // Column properties preserved
        assert_eq!(controller.get(0).unwrap().width, 100.0);
        assert!(controller.get(0).unwrap().visible);
    }

    // ========================================================================
    // Empty Controller
    // ========================================================================

    #[test]
    fn test_empty_controller_move_ignored() {
        let mut controller = ColumnStructureController::empty();

        let result = controller.apply_directive(ColumnStructureDirective::Move {
            column_id: ColumnId(1),
            from: ColumnIndex(0),
            to: ColumnIndex(0),
        });

        assert_eq!(result, ApplyResult::Ignored);
        assert!(controller.is_empty());
    }

    // ========================================================================
    // Find Index
    // ========================================================================

    #[test]
    fn test_find_index_by_id() {
        let controller = ColumnStructureController::new(make_columns(&[10, 20, 30]));

        assert_eq!(controller.find_index(ColumnId(10)), Some(0));
        assert_eq!(controller.find_index(ColumnId(20)), Some(1));
        assert_eq!(controller.find_index(ColumnId(30)), Some(2));
        assert_eq!(controller.find_index(ColumnId(999)), None);
    }

    // ========================================================================
    // Width and Visibility Preserved
    // ========================================================================

    #[test]
    fn test_move_preserves_width_and_visibility() {
        let columns = vec![
            ColumnModel::new(ColumnId(1), 100.0),
            ColumnModel::hidden(ColumnId(2), 200.0),
            ColumnModel::new(ColumnId(3), 150.0),
        ];
        let mut controller = ColumnStructureController::new(columns);

        // Move hidden column 2 from index 1 to index 0
        let result = controller.apply_directive(ColumnStructureDirective::Move {
            column_id: ColumnId(2),
            from: ColumnIndex(1),
            to: ColumnIndex(0),
        });

        assert_eq!(result, ApplyResult::Applied);

        // Column 2 is now at index 0, still hidden with width 200
        let moved = controller.get(0).unwrap();
        assert_eq!(moved.id, ColumnId(2));
        assert_eq!(moved.width, 200.0);
        assert!(!moved.visible);
    }
}
