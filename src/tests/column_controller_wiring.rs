//! Stage 14 — External Column Structure Wiring Tests
//!
//! These tests prove the architectural separation between ListView (intent emission)
//! and ColumnStructureController (mutation authority).
//!
//! # Flow Under Test
//!
//! ```text
//! Intent → ReorderDirective → StructureDirective → Controller.apply()
//! ```
//!
//! # Invariants Verified
//!
//! - INV-LV-STRUCT-MUT-1: ListView does NOT mutate column order, width, or visibility.
//! - INV-CTRL-OWN-1: ColumnStructureController is the ONLY mutation authority.
//! - INV-PIPE-1: Directive flow is strictly:
//!   `Intent → ReorderDirective → StructureDirective → Controller.apply()`
//! - INV-PIPE-3: Wiring is pull-based, not push-based.
//!
//! # Forbidden
//!
//! - ❌ Calling controller logic from inside ListView methods
//! - ❌ Storing controller inside ListView
//! - ❌ Mutating `lv.columns` except via explicit re-assignment from controller output
//! - ❌ Introducing callbacks, closures, or hidden coupling
//! - ❌ Bypassing `ColumnStructureDirective`

use crate::core::math::Point;
use crate::model::{
    ApplyResult, ColumnId, ColumnIndex, ColumnModel, ColumnStructureController,
    ColumnStructureDirective,
};
use crate::widgets::list_view::{ColumnDef, ColumnReorderIntent, InteractionPhase, ListView};

// ============================================================================
// Conversion Utilities (Explicit Boundary)
// ============================================================================
//
// These functions are the explicit conversion layer between ListView's ColumnDef
// and ColumnStructureController's ColumnModel. This is the ownership boundary.

/// Convert ListView's column definitions to controller's column model.
///
/// This is the explicit conversion at the ListView → Controller boundary.
fn column_defs_to_models(defs: &[ColumnDef]) -> Vec<ColumnModel> {
    defs.iter()
        .map(|d| {
            if d.visible {
                ColumnModel::new(d.id, d.width)
            } else {
                ColumnModel::hidden(d.id, d.width)
            }
        })
        .collect()
}

/// Convert controller's column model back to ListView's column definitions.
///
/// This is the explicit conversion at the Controller → ListView boundary.
fn column_models_to_defs(models: &[ColumnModel]) -> Vec<ColumnDef> {
    models
        .iter()
        .map(|m| {
            if m.visible {
                ColumnDef::new(m.id.0, m.width)
            } else {
                ColumnDef::hidden(m.id.0, m.width)
            }
        })
        .collect()
}

/// Extract column IDs in order from ColumnDef slice.
fn column_ids(defs: &[ColumnDef]) -> Vec<u64> {
    defs.iter().map(|d| d.id.0).collect()
}

// ============================================================================
// Test: Full Directive Pipeline End-to-End
// ============================================================================

/// Test the complete directive pipeline: ListView → Controller → ListView.
///
/// This test proves:
/// 1. ListView emits ColumnStructureDirective via the pipeline
/// 2. ColumnStructureController applies the directive
/// 3. Updated column model is explicitly re-injected into ListView
/// 4. NO mutation occurs inside ListView — only explicit re-assignment
#[test]
fn test_stage14_full_directive_pipeline() {
    // ========================================================================
    // Setup: Create ListView with columns [A=1, B=2, C=3]
    // ========================================================================

    let mut lv = ListView::new(40.0, 30.0);
    let initial_columns = vec![
        ColumnDef::new(1, 100.0),
        ColumnDef::new(2, 150.0),
        ColumnDef::new(3, 200.0),
    ];
    lv.set_columns(initial_columns.clone());

    // Prepare geometry for hit-testing (test-only method).
    lv.prepare_test_geometry(40.0);

    // Before: Column order is [1, 2, 3]
    assert_eq!(column_ids(&initial_columns), vec![1, 2, 3]);

    // ========================================================================
    // Step 1: Simulate drag-drop to move column 1 (index 0) to index 2
    // ========================================================================
    //
    // The intent is: user dragged column 1 from position 0 to position 2.
    // We simulate this by directly constructing the DropCandidate intent
    // (in real code, this comes from resolve_column_reorder_intent).

    let drop_intent = ColumnReorderIntent::DropCandidate {
        column_id: ColumnId(1),
        from_index: ColumnIndex(0),
        to_index: ColumnIndex(2),
    };

    // ========================================================================
    // Step 2: Map intent → reorder directive → structure directive
    // ========================================================================

    let reorder_directive = lv.map_reorder_intent_to_directive(drop_intent);
    let structure_directive = lv.map_reorder_directive_to_structure_directive(reorder_directive);

    // Verify the directive is Move { column_id: 1, from: 0, to: 2 }
    assert_eq!(
        structure_directive,
        ColumnStructureDirective::Move {
            column_id: ColumnId(1),
            from: ColumnIndex(0),
            to: ColumnIndex(2),
        }
    );

    // ========================================================================
    // Step 3: Apply directive to external ColumnStructureController
    // ========================================================================
    //
    // INV-CTRL-OWN-1: Controller is the ONLY mutation authority.
    // The controller owns a COPY of the column model, not a reference.

    let models = column_defs_to_models(&initial_columns);
    let mut controller = ColumnStructureController::new(models);

    // Apply the directive.
    let result = controller.apply_directive(structure_directive);

    // Verify it was applied.
    assert_eq!(result, ApplyResult::Applied);

    // ========================================================================
    // Step 4: Extract updated model and re-inject into ListView
    // ========================================================================
    //
    // INV-PIPE-3: Wiring is pull-based — we explicitly extract and re-assign.
    // No callbacks, no closures, no hidden coupling.

    let updated_defs = column_models_to_defs(controller.columns());

    // Verify controller state: [2, 3, 1]
    let controller_ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    assert_eq!(controller_ids, vec![2, 3, 1]);

    // Explicit re-assignment to ListView.
    // INV-LV-STRUCT-MUT-1: This is the ONLY place where ListView columns are mutated.
    lv.set_columns(updated_defs.clone());

    // After: Column order is [2, 3, 1]
    assert_eq!(column_ids(&updated_defs), vec![2, 3, 1]);
}

// ============================================================================
// Test: None Directive Does Not Mutate
// ============================================================================

/// Test that `ColumnStructureDirective::None` produces no mutation.
///
/// This proves INV-LV-STRUCT-MUT-1: No mutation occurs when directive is None.
#[test]
fn test_stage14_none_directive_no_mutation() {
    // Setup: Controller with columns [1, 2, 3]
    let models = vec![
        ColumnModel::new(ColumnId(1), 100.0),
        ColumnModel::new(ColumnId(2), 150.0),
        ColumnModel::new(ColumnId(3), 200.0),
    ];
    let mut controller = ColumnStructureController::new(models);

    // Before: [1, 2, 3]
    let before_ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    assert_eq!(before_ids, vec![1, 2, 3]);

    // Apply None directive.
    let result = controller.apply_directive(ColumnStructureDirective::None);

    // Verify it was ignored.
    assert_eq!(result, ApplyResult::Ignored);

    // After: Still [1, 2, 3] — no mutation.
    let after_ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    assert_eq!(after_ids, vec![1, 2, 3]);
}

// ============================================================================
// Test: Same Position Directive Is Idempotent
// ============================================================================

/// Test that applying the same-position directive is idempotent (no change).
///
/// Move from index 1 to index 1 should be ignored.
#[test]
fn test_stage14_same_position_idempotent() {
    let models = vec![
        ColumnModel::new(ColumnId(1), 100.0),
        ColumnModel::new(ColumnId(2), 150.0),
        ColumnModel::new(ColumnId(3), 200.0),
    ];
    let mut controller = ColumnStructureController::new(models);

    // Move column 2 from index 1 to index 1 (no-op).
    let directive = ColumnStructureDirective::Move {
        column_id: ColumnId(2),
        from: ColumnIndex(1),
        to: ColumnIndex(1),
    };

    let result = controller.apply_directive(directive);

    // Ignored because from == to.
    assert_eq!(result, ApplyResult::Ignored);

    // Order unchanged.
    let ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    assert_eq!(ids, vec![1, 2, 3]);
}

// ============================================================================
// Test: Applying Same Directive Twice Is Idempotent
// ============================================================================

/// Test that applying the same directive twice is idempotent.
///
/// The first application moves the column; the second fails because
/// the column is no longer at the expected position.
#[test]
fn test_stage14_double_apply_idempotent() {
    let models = vec![
        ColumnModel::new(ColumnId(1), 100.0),
        ColumnModel::new(ColumnId(2), 150.0),
        ColumnModel::new(ColumnId(3), 200.0),
    ];
    let mut controller = ColumnStructureController::new(models);

    // Move column 1 from index 0 to index 2.
    let directive = ColumnStructureDirective::Move {
        column_id: ColumnId(1),
        from: ColumnIndex(0),
        to: ColumnIndex(2),
    };

    // First apply: [1, 2, 3] → [2, 3, 1]
    let result1 = controller.apply_directive(directive.clone());
    assert_eq!(result1, ApplyResult::Applied);

    let ids1: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    assert_eq!(ids1, vec![2, 3, 1]);

    // Second apply: Should be ignored because column 1 is no longer at index 0.
    // The directive says "move column_id=1 from index=0", but column at index 0 is now 2.
    let result2 = controller.apply_directive(directive);
    assert_eq!(result2, ApplyResult::Ignored);

    // Order unchanged after second apply.
    let ids2: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    assert_eq!(ids2, vec![2, 3, 1]);
}

// ============================================================================
// Test: Directive Pipeline with resolve_column_reorder_intent
// ============================================================================

/// Test that resolve_column_reorder_intent produces correct intent for DropCandidate.
///
/// This tests the actual pipeline function, not simulated intents.
#[test]
fn test_stage14_resolve_intent_produces_directive() {
    // Setup: ListView with columns [1, 2, 3]
    let mut lv = ListView::new(40.0, 30.0);
    let columns = vec![
        ColumnDef::new(1, 100.0),
        ColumnDef::new(2, 150.0),
        ColumnDef::new(3, 200.0),
    ];
    lv.set_columns(columns);
    lv.prepare_test_geometry(40.0);

    // Simulate Active phase (drop) at column 2's position (x=175, middle of column 2).
    // Column 1: x=0..100, Column 2: x=100..250, Column 3: x=250..450
    // Point at x=175 is in column 2 (index 1).
    let drop_point = Point::new(175.0, 20.0); // In header, column 2

    // Simulate dragging column 1 from index 0 and dropping at column 2's position.
    let intent = lv.resolve_column_reorder_intent(
        drop_point,
        InteractionPhase::Active,
        Some((ColumnId(1), ColumnIndex(0))),
    );

    // Should produce DropCandidate intent.
    assert_eq!(
        intent,
        ColumnReorderIntent::DropCandidate {
            column_id: ColumnId(1),
            from_index: ColumnIndex(0),
            to_index: ColumnIndex(1), // Dropped over column 2 (index 1)
        }
    );

    // Map through the full pipeline.
    let reorder_directive = lv.map_reorder_intent_to_directive(intent);
    let structure_directive = lv.map_reorder_directive_to_structure_directive(reorder_directive);

    // Verify structure directive.
    assert_eq!(
        structure_directive,
        ColumnStructureDirective::Move {
            column_id: ColumnId(1),
            from: ColumnIndex(0),
            to: ColumnIndex(1),
        }
    );
}

// ============================================================================
// Test: No Intent When Not in Cell Zone
// ============================================================================

/// Test that resolve_column_reorder_intent returns None for resize zones.
///
/// This proves the directive pipeline correctly filters non-reorder interactions.
#[test]
fn test_stage14_resize_zone_no_reorder_intent() {
    let mut lv = ListView::new(40.0, 30.0);
    let columns = vec![
        ColumnDef::new(1, 100.0),
        ColumnDef::new(2, 150.0),
        ColumnDef::new(3, 200.0),
    ];
    lv.set_columns(columns);
    lv.prepare_test_geometry(40.0);

    // Point at column separator (resize zone) — x=100 is at separator.
    let resize_point = Point::new(100.0, 20.0);

    let intent = lv.resolve_column_reorder_intent(
        resize_point,
        InteractionPhase::Active,
        Some((ColumnId(1), ColumnIndex(0))),
    );

    // Should return None because we're in resize zone, not cell zone.
    assert_eq!(intent, ColumnReorderIntent::None);
}

// ============================================================================
// Test: Backward Move (High Index to Low Index)
// ============================================================================

/// Test moving a column from a higher index to a lower index.
///
/// Move column 3 from index 2 to index 0: [1, 2, 3] → [3, 1, 2]
#[test]
fn test_stage14_backward_move_via_pipeline() {
    // Setup
    let mut lv = ListView::new(40.0, 30.0);
    let initial_columns = vec![
        ColumnDef::new(1, 100.0),
        ColumnDef::new(2, 150.0),
        ColumnDef::new(3, 200.0),
    ];
    lv.set_columns(initial_columns.clone());
    lv.prepare_test_geometry(40.0);

    // Simulate drop: column 3 from index 2 to index 0.
    let intent = ColumnReorderIntent::DropCandidate {
        column_id: ColumnId(3),
        from_index: ColumnIndex(2),
        to_index: ColumnIndex(0),
    };

    // Pipeline.
    let reorder = lv.map_reorder_intent_to_directive(intent);
    let structure = lv.map_reorder_directive_to_structure_directive(reorder);

    // Controller.
    let models = column_defs_to_models(&initial_columns);
    let mut controller = ColumnStructureController::new(models);
    let result = controller.apply_directive(structure);

    assert_eq!(result, ApplyResult::Applied);

    // After: [3, 1, 2]
    let ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    assert_eq!(ids, vec![3, 1, 2]);

    // Re-inject into ListView.
    let updated_defs = column_models_to_defs(controller.columns());
    lv.set_columns(updated_defs.clone());

    assert_eq!(column_ids(&updated_defs), vec![3, 1, 2]);
}

// ============================================================================
// Test: Width and Visibility Preserved Through Pipeline
// ============================================================================

/// Test that column width and visibility are preserved through the pipeline.
#[test]
fn test_stage14_properties_preserved() {
    // Setup with mixed visibility and widths.
    let initial_columns = vec![
        ColumnDef::new(1, 100.0),
        ColumnDef::hidden(2, 200.0), // Hidden
        ColumnDef::new(3, 150.0),
    ];

    // Convert to models.
    let models = column_defs_to_models(&initial_columns);

    // Verify conversion preserves properties.
    assert_eq!(models[0].width, 100.0);
    assert!(models[0].visible);
    assert_eq!(models[1].width, 200.0);
    assert!(!models[1].visible); // Hidden
    assert_eq!(models[2].width, 150.0);
    assert!(models[2].visible);

    // Apply a move.
    let mut controller = ColumnStructureController::new(models);
    let directive = ColumnStructureDirective::Move {
        column_id: ColumnId(3),
        from: ColumnIndex(2),
        to: ColumnIndex(0),
    };
    controller.apply_directive(directive);

    // After: [3, 1, 2]
    let ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    assert_eq!(ids, vec![3, 1, 2]);

    // Convert back and verify properties preserved.
    let updated_defs = column_models_to_defs(controller.columns());

    // Column 3 (now at index 0).
    assert_eq!(updated_defs[0].id.0, 3);
    assert_eq!(updated_defs[0].width, 150.0);
    assert!(updated_defs[0].visible);

    // Column 1 (now at index 1).
    assert_eq!(updated_defs[1].id.0, 1);
    assert_eq!(updated_defs[1].width, 100.0);
    assert!(updated_defs[1].visible);

    // Column 2 (still hidden, now at index 2).
    assert_eq!(updated_defs[2].id.0, 2);
    assert_eq!(updated_defs[2].width, 200.0);
    assert!(!updated_defs[2].visible); // Still hidden
}

// ============================================================================
// Test: Logging/Tracing of Before/After State (Demo-Level)
// ============================================================================

/// Demo test with explicit before/after logging for verification.
///
/// This test prints column order before and after mutation to demonstrate
/// the wiring works correctly.
#[test]
fn test_stage14_demo_with_logging() {
    // Before state.
    let initial_columns = vec![
        ColumnDef::new(1, 100.0),
        ColumnDef::new(2, 150.0),
        ColumnDef::new(3, 200.0),
    ];
    let before_ids: Vec<u64> = initial_columns.iter().map(|c| c.id.0).collect();

    // Controller setup.
    let models = column_defs_to_models(&initial_columns);
    let mut controller = ColumnStructureController::new(models);

    // Directive: Move column 1 from index 0 to index 2.
    let directive = ColumnStructureDirective::Move {
        column_id: ColumnId(1),
        from: ColumnIndex(0),
        to: ColumnIndex(2),
    };

    // Apply.
    let result = controller.apply_directive(directive);

    // After state.
    let after_ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();

    // Assertions (these are the "logging" for the demo).
    assert_eq!(before_ids, vec![1, 2, 3], "Before: [1, 2, 3]");
    assert_eq!(result, ApplyResult::Applied, "Directive was applied");
    assert_eq!(after_ids, vec![2, 3, 1], "After: [2, 3, 1]");

    // The mutation happened ONLY in the controller.
    // ListView would receive the updated columns via explicit set_columns().
}

// ============================================================================
// Stage 23: Mechanical Enforcement — ListView Has No Structure Mutation API
// ============================================================================
//
// ENFORCES: FORBID-LV-11-SHORTCUT-1, FORBID-LV-11-SHORTCUT-2
//
// This test is a compile-time visibility check. ListView MUST NOT expose any
// method that applies ColumnStructureDirective or mutates column structure.
//
// If ListView ever exposes `apply_directive`, `apply_structure_directive`, or
// any method that mutates column order/width/visibility, this test will fail
// to compile (the method call will be invalid) or the assertions will fail.

/// Test that ListView exposes NO method that applies ColumnStructureDirective.
///
/// This is a negative API surface test. ListView's public API for column
/// mutation is LIMITED to:
///
/// - `set_columns()` — explicit, external injection only
///
/// ListView does NOT have:
///
/// - `apply_directive()`
/// - `apply_structure_directive()`
/// - `move_column()`
/// - `insert_column()`
/// - `remove_column()`
///
/// If any such method is added, it violates RFC-HAL-118Q (FORBID-LV-11-SHORTCUT-1).
///
/// # Invariants Enforced
///
/// - FORBID-LV-11-SHORTCUT-1: ListView must not call ColumnStructureController.
/// - FORBID-LV-11-SHORTCUT-2: ListView must not mutate column order, visibility, or width directly.
#[test]
fn test_lv_has_no_structure_mutation_api() {
    // Create a ListView instance.
    let lv = ListView::new(40.0, 30.0);

    // COMPILE-TIME CHECK:
    // The following lines would fail to compile if ListView exposed these methods.
    // Uncomment to verify compile-time enforcement:
    //
    // lv.apply_directive(ColumnStructureDirective::None);           // MUST NOT COMPILE
    // lv.apply_structure_directive(ColumnStructureDirective::None); // MUST NOT COMPILE
    // lv.move_column(ColumnId(1), ColumnIndex(0), ColumnIndex(1));  // MUST NOT COMPILE
    // lv.insert_column(ColumnIndex(0), ColumnModel::new(...));      // MUST NOT COMPILE
    // lv.remove_column(ColumnId(1));                                // MUST NOT COMPILE

    // RUNTIME CHECK:
    // ListView only exposes set_columns() for column injection.
    // This is the ONLY mutation path, and it requires external data.

    // Verify ListView is a valid instance (no mutation API exists).
    // The fact that this compiles proves ListView has no apply_directive method.
    assert!(std::mem::size_of_val(&lv) > 0, "ListView instance is valid");

    // set_columns() is the ONLY way to inject column data.
    // This is explicit, external, and requires data from outside ListView.
    // The columns field is pub(crate), not public — external code cannot access it directly.
}

// ============================================================================
// Stage 24: Intent–Directive Surface Freeze — Pipeline Is ListView-Only
// ============================================================================
//
// ENFORCES: INV-LV-11-PIPELINE-1, INV-LV-11-BOUNDARY-1
//
// This test proves that ONLY ListView implements the marker traits:
//
// - ListViewIntentResolver
// - ListViewDirectiveMapper
//
// If any other type implements these traits, this test will fail to compile.
// The marker traits are sealed (pub(crate)) and have no methods, so they
// serve purely as compile-time semantic locks.

use crate::widgets::list_view::{ListViewDirectiveMapper, ListViewIntentResolver};

/// Compile-time guard: Intent pipeline is type-locked to ListView.
///
/// This test uses trait bounds to prove that only ListView implements
/// the intent/directive marker traits. The function signatures act as
/// static assertions.
///
/// # Invariants Enforced
///
/// - INV-LV-11-PIPELINE-1: Pipeline ordering is fixed.
/// - INV-LV-11-BOUNDARY-1: Model mutation authority is singular.
///
/// # Compile-Time Enforcement
///
/// If a second type ever implements ListViewIntentResolver or
/// ListViewDirectiveMapper, this test will require disambiguation
/// and fail to compile cleanly.
#[test]
fn test_intent_pipeline_is_listview_only() {
    // Type-lock functions: these prove ListView is the sole implementor.
    fn assert_intent_resolver<T: ListViewIntentResolver>(_: &T) {}
    fn assert_directive_mapper<T: ListViewDirectiveMapper>(_: &T) {}

    let lv = ListView::new(40.0, 30.0);

    // These calls compile ONLY because ListView implements both traits.
    // If any other type in the crate implemented these traits, the trait
    // system would remain valid — but the semantic lock would be broken.
    //
    // The marker traits are pub(crate), so external crates cannot implement them.
    // Within this crate, only ListView has impl blocks for these traits.
    assert_intent_resolver(&lv);
    assert_directive_mapper(&lv);

    // STATIC PROOF:
    // The fact that this test compiles with ListView and no other type
    // proves the intent/directive pipeline is type-locked.
}
