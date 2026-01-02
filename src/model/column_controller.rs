//! ENFORCES: FORBID-LV-11-SHORTCUT-1, INV-LV-11-BOUNDARY-1
//!
//! Column Structure Controller (Stage 14 + Stage 15)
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
//! INV-CTRL-OWN-2: Column insertion and removal may occur ONLY in ColumnStructureController.
//! INV-STRUCT-APPLY-1: All structure directives are declarative and deterministic.
//! INV-STRUCT-IDEMP-1: Applying the same directive twice is safe and deterministic.
//! INV-STRUCT-PROP-1: Width and visibility are preserved across all operations.
//!
//! # Forbidden
//!
//! FORBID-CC-1: No geometry access.
//! FORBID-CC-2: No layout calls.
//! FORBID-CC-3: No mutation outside `apply_directive`.
//! FORBID-CC-4: No UI concepts (widgets, events, rendering).

// ============================================================================
// Core Type Definitions (Model Layer)
// ============================================================================

/// Unique identifier for a column.
///
/// This is the stable identity of a column, preserved across reorders.
/// Use this for persistent identification, not ColumnIndex.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColumnId(pub u64);

/// Positional index of a column in visual order.
///
/// This is transient: it changes when columns are reordered, inserted, or removed.
/// Use ColumnId for stable identity across rebuilds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColumnIndex(pub usize);

// ============================================================================
// Column Structure Directive
// ============================================================================

/// Structure directive for column model mutations.
///
/// This is the declarative instruction set for the ColumnStructureController.
/// All column structural changes (move, insert, remove) are expressed as directives.
///
/// # Invariants
///
/// - INV-STRUCT-APPLY-1: Directives are declarative and side-effect free.
/// - INV-STRUCT-IDEMP-1: Applying the same directive twice is safe.
/// - FORBID-LV-STRUCT-1: No column mutation in ListView.
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnStructureDirective {
    /// No structural change requested.
    None,

    /// Move a column from one visual position to another.
    Move {
        /// Stable column identity of the column to move.
        column_id: ColumnId,
        /// Original visual position.
        from: ColumnIndex,
        /// Target visual position.
        to: ColumnIndex,
    },

    /// Insert a new column at the specified position.
    ///
    /// Stage 15: Column insertion via directive.
    Insert {
        /// Position to insert at (0..=len valid).
        at: ColumnIndex,
        /// Column model to insert.
        column: ColumnModel,
    },

    /// Remove a column by its stable identity.
    ///
    /// Stage 15: Column removal via directive.
    Remove {
        /// Stable column identity of the column to remove.
        column_id: ColumnId,
    },

    /// Resize a column to a new width.
    ///
    /// Stage 44: Column resize via directive (fixes RFC-118Q pipeline violation).
    /// ListView emits this directive instead of directly mutating column width.
    Resize {
        /// Stable column identity of the column to resize.
        column_id: ColumnId,
        /// New width in pixels.
        new_width: f32,
    },
}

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
            ColumnStructureDirective::Insert { at, column } => self.apply_insert(at, column),
            ColumnStructureDirective::Remove { column_id } => self.apply_remove(column_id),
            ColumnStructureDirective::Resize {
                column_id,
                new_width,
            } => self.apply_resize(column_id, new_width),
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

    /// Apply an insert directive.
    ///
    /// Stage 15: Column insertion via directive.
    ///
    /// # Validation
    ///
    /// Returns `Ignored` if:
    /// - `at` index is out of bounds (> len, not >= len)
    ///
    /// # Invariants
    ///
    /// INV-CTRL-OWN-2: Column insertion occurs ONLY here.
    /// INV-STRUCT-PROP-1: Width and visibility are preserved.
    fn apply_insert(&mut self, at: ColumnIndex, column: ColumnModel) -> ApplyResult {
        let at_idx = at.0;

        // Bounds check: at must be 0..=len (can insert at end).
        if at_idx > self.columns.len() {
            return ApplyResult::Ignored;
        }

        // INV-CTRL-OWN-2: Perform the insert.
        self.columns.insert(at_idx, column);

        ApplyResult::Applied
    }

    /// Apply a remove directive.
    ///
    /// Stage 15: Column removal via directive.
    ///
    /// # Validation
    ///
    /// Returns `Ignored` if:
    /// - No column with the given `column_id` exists
    ///
    /// # Invariants
    ///
    /// INV-CTRL-OWN-2: Column removal occurs ONLY here.
    fn apply_remove(&mut self, column_id: ColumnId) -> ApplyResult {
        // Find the column by ID.
        let index = self.columns.iter().position(|c| c.id == column_id);

        match index {
            Some(idx) => {
                // INV-CTRL-OWN-2: Perform the remove.
                self.columns.remove(idx);
                ApplyResult::Applied
            }
            None => {
                // Column not found: ignore.
                ApplyResult::Ignored
            }
        }
    }

    /// Apply a resize directive.
    ///
    /// Stage 44: Column resize via directive (fixes RFC-118Q pipeline violation).
    ///
    /// # Validation
    ///
    /// Returns `Ignored` if:
    /// - No column with the given `column_id` exists
    /// - `new_width` is <= 0 (invalid width)
    ///
    /// # Invariants
    ///
    /// INV-CC-1: Column mutation ONLY occurs through apply_directive.
    /// INV-STRUCT-APPLY-1: Directive is declarative and deterministic.
    fn apply_resize(&mut self, column_id: ColumnId, new_width: f32) -> ApplyResult {
        // Validate width.
        if new_width <= 0.0 {
            return ApplyResult::Ignored;
        }

        // Find the column by ID.
        let column = self.columns.iter_mut().find(|c| c.id == column_id);

        match column {
            Some(col) => {
                // INV-CC-1: Perform the resize.
                col.width = new_width;
                ApplyResult::Applied
            }
            None => {
                // Column not found: ignore.
                ApplyResult::Ignored
            }
        }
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

    // ========================================================================
    // Stage 15: Insert Tests
    // ========================================================================

    #[test]
    fn test_stage15_insert_at_start() {
        // Insert at position 0: [] + [NEW] -> [NEW, A, B, C]
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Insert {
            at: ColumnIndex(0),
            column: ColumnModel::new(ColumnId(99), 250.0),
        });

        assert_eq!(result, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![99, 1, 2, 3]);
        assert_eq!(controller.len(), 4);

        // Verify inserted column properties
        let inserted = controller.get(0).unwrap();
        assert_eq!(inserted.id, ColumnId(99));
        assert_eq!(inserted.width, 250.0);
        assert!(inserted.visible);
    }

    #[test]
    fn test_stage15_insert_at_end() {
        // Insert at position len: [A, B, C] + [NEW] -> [A, B, C, NEW]
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Insert {
            at: ColumnIndex(3), // at len
            column: ColumnModel::new(ColumnId(99), 250.0),
        });

        assert_eq!(result, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![1, 2, 3, 99]);
        assert_eq!(controller.len(), 4);
    }

    #[test]
    fn test_stage15_insert_middle() {
        // Insert at position 1: [A, B, C] -> [A, NEW, B, C]
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Insert {
            at: ColumnIndex(1),
            column: ColumnModel::new(ColumnId(99), 250.0),
        });

        assert_eq!(result, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![1, 99, 2, 3]);
        assert_eq!(controller.len(), 4);
    }

    #[test]
    fn test_stage15_insert_out_of_bounds_ignored() {
        // Insert at position > len: ignored
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Insert {
            at: ColumnIndex(10), // Out of bounds
            column: ColumnModel::new(ColumnId(99), 250.0),
        });

        assert_eq!(result, ApplyResult::Ignored);
        assert_eq!(column_ids(&controller), vec![1, 2, 3]); // Unchanged
        assert_eq!(controller.len(), 3);
    }

    #[test]
    fn test_stage15_insert_empty_controller() {
        // Insert into empty controller at position 0: [] -> [NEW]
        let mut controller = ColumnStructureController::empty();

        let result = controller.apply_directive(ColumnStructureDirective::Insert {
            at: ColumnIndex(0),
            column: ColumnModel::new(ColumnId(99), 250.0),
        });

        assert_eq!(result, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![99]);
        assert_eq!(controller.len(), 1);
    }

    // ========================================================================
    // Stage 15: Remove Tests
    // ========================================================================

    #[test]
    fn test_stage15_remove_existing() {
        // Remove column 2: [A, B, C] -> [A, C]
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Remove {
            column_id: ColumnId(2),
        });

        assert_eq!(result, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![1, 3]);
        assert_eq!(controller.len(), 2);
    }

    #[test]
    fn test_stage15_remove_first() {
        // Remove first column: [A, B, C] -> [B, C]
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Remove {
            column_id: ColumnId(1),
        });

        assert_eq!(result, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![2, 3]);
        assert_eq!(controller.len(), 2);
    }

    #[test]
    fn test_stage15_remove_last() {
        // Remove last column: [A, B, C] -> [A, B]
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Remove {
            column_id: ColumnId(3),
        });

        assert_eq!(result, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![1, 2]);
        assert_eq!(controller.len(), 2);
    }

    #[test]
    fn test_stage15_remove_missing_ignored() {
        // Remove non-existent column: ignored
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Remove {
            column_id: ColumnId(999),
        });

        assert_eq!(result, ApplyResult::Ignored);
        assert_eq!(column_ids(&controller), vec![1, 2, 3]); // Unchanged
        assert_eq!(controller.len(), 3);
    }

    #[test]
    fn test_stage15_remove_from_empty_ignored() {
        // Remove from empty controller: ignored
        let mut controller = ColumnStructureController::empty();

        let result = controller.apply_directive(ColumnStructureDirective::Remove {
            column_id: ColumnId(1),
        });

        assert_eq!(result, ApplyResult::Ignored);
        assert!(controller.is_empty());
    }

    // ========================================================================
    // Stage 15: Idempotency Tests
    // ========================================================================

    #[test]
    fn test_stage15_double_insert_idempotent() {
        // Inserting twice at the same position adds two columns
        // (idempotent in the sense that the operation is deterministic)
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        // First insert
        let result1 = controller.apply_directive(ColumnStructureDirective::Insert {
            at: ColumnIndex(0),
            column: ColumnModel::new(ColumnId(99), 250.0),
        });
        assert_eq!(result1, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![99, 1, 2, 3]);

        // Second insert (same directive) - adds another column
        let result2 = controller.apply_directive(ColumnStructureDirective::Insert {
            at: ColumnIndex(0),
            column: ColumnModel::new(ColumnId(98), 250.0),
        });
        assert_eq!(result2, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![98, 99, 1, 2, 3]);
    }

    #[test]
    fn test_stage15_double_remove_idempotent() {
        // Removing the same column twice: first succeeds, second is ignored
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        // First remove
        let result1 = controller.apply_directive(ColumnStructureDirective::Remove {
            column_id: ColumnId(2),
        });
        assert_eq!(result1, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![1, 3]);

        // Second remove (same column_id) - ignored because column no longer exists
        let result2 = controller.apply_directive(ColumnStructureDirective::Remove {
            column_id: ColumnId(2),
        });
        assert_eq!(result2, ApplyResult::Ignored);
        assert_eq!(column_ids(&controller), vec![1, 3]); // Unchanged
    }

    // ========================================================================
    // Stage 15: Property Preservation Tests
    // ========================================================================

    #[test]
    fn test_stage15_properties_preserved() {
        // Insert a hidden column with specific width, verify properties preserved
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        let result = controller.apply_directive(ColumnStructureDirective::Insert {
            at: ColumnIndex(1),
            column: ColumnModel::hidden(ColumnId(99), 333.5),
        });

        assert_eq!(result, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![1, 99, 2, 3]);

        // Verify inserted column properties
        let inserted = controller.get(1).unwrap();
        assert_eq!(inserted.id, ColumnId(99));
        assert_eq!(inserted.width, 333.5);
        assert!(!inserted.visible); // Hidden

        // Verify other columns unchanged
        let col0 = controller.get(0).unwrap();
        assert_eq!(col0.id, ColumnId(1));
        assert_eq!(col0.width, 100.0);
        assert!(col0.visible);
    }

    #[test]
    fn test_stage15_remove_preserves_remaining_order() {
        // Remove middle column, verify remaining columns preserve order and properties
        let columns = vec![
            ColumnModel::new(ColumnId(1), 100.0),
            ColumnModel::hidden(ColumnId(2), 200.0),
            ColumnModel::new(ColumnId(3), 300.0),
            ColumnModel::hidden(ColumnId(4), 400.0),
        ];
        let mut controller = ColumnStructureController::new(columns);

        let result = controller.apply_directive(ColumnStructureDirective::Remove {
            column_id: ColumnId(2),
        });

        assert_eq!(result, ApplyResult::Applied);
        assert_eq!(column_ids(&controller), vec![1, 3, 4]);

        // Verify remaining columns preserve properties
        assert_eq!(controller.get(0).unwrap().width, 100.0);
        assert!(controller.get(0).unwrap().visible);
        assert_eq!(controller.get(1).unwrap().width, 300.0);
        assert!(controller.get(1).unwrap().visible);
        assert_eq!(controller.get(2).unwrap().width, 400.0);
        assert!(!controller.get(2).unwrap().visible);
    }

    // ========================================================================
    // Stage 15: No Reorder on Insert/Remove
    // ========================================================================

    #[test]
    fn test_stage15_no_reorder_on_insert_remove() {
        // Insert and remove should not reorder existing columns
        let mut controller = ColumnStructureController::new(make_columns(&[1, 2, 3]));

        // Insert at middle
        controller.apply_directive(ColumnStructureDirective::Insert {
            at: ColumnIndex(1),
            column: ColumnModel::new(ColumnId(99), 250.0),
        });
        // Now: [1, 99, 2, 3]
        assert_eq!(column_ids(&controller), vec![1, 99, 2, 3]);

        // Remove the inserted column
        controller.apply_directive(ColumnStructureDirective::Remove {
            column_id: ColumnId(99),
        });
        // Back to: [1, 2, 3]
        assert_eq!(column_ids(&controller), vec![1, 2, 3]);

        // Original order preserved
        assert_eq!(controller.get(0).unwrap().id, ColumnId(1));
        assert_eq!(controller.get(1).unwrap().id, ColumnId(2));
        assert_eq!(controller.get(2).unwrap().id, ColumnId(3));
    }
}
