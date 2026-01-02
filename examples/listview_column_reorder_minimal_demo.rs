/*
================================================================================
                    BEHAVIORAL CONTRACT — DO NOT MODIFY
================================================================================

This demo is a BEHAVIORAL CONTRACT for the ListView column reorder pipeline.

WHAT THIS MEANS:
  - This file proves that the full reorder pipeline works end-to-end
  - Any failure indicates a PIPELINE VIOLATION, not a demo bug
  - Do NOT "fix" failures by adjusting expected output or coordinates

WHAT IS LOCKED:
  - Pointer coordinates: col1_point(50.0, 20.0), col3_point(250.0, 20.0)
  - Interaction phases: Press → Drag → Active
  - Expected result: [1, 2, 3] → [2, 3, 1]
  - Pipeline stages: intent → reorder directive → structure directive → apply

IF THIS DEMO FAILS:
  - The reorder pipeline is broken
  - Find and fix the regression in ListView/controller code
  - Do NOT modify this demo to make it pass

EVOLUTION POLICY:
  - Any change to locked values requires a NEW RFC
  - New behavior = new demo, not modification of this one
  - See: docs/contracts/CONTRACT-LV-REORDER-PIPELINE.md

LINEAGE: RFC-HAL-118Q, Stages 26–32

================================================================================
*/

//! Stage 32: Minimal Column Reorder Demo
//!
//! Proves the full reorder pipeline end-to-end:
//!
//! ```text
//! (pointer lifecycle) → resolve intent → map to reorder directive
//!                     → map to structure directive → controller applies
//!                     → reinjection via set_columns()
//! ```
//!
//! This demo is **deterministic** and **scripted**. It does NOT involve
//! real UI interaction — it simulates pointer phases with hardcoded points.
//!
//! # Expected Output
//!
//! ```text
//! Initial: [1, 2, 3]
//! Final: [2, 3, 1]
//! ```
//!
//! # CI / Assert Mode
//!
//! Set `HALCYON_CONTRACT_ASSERT=1` to run silently and panic on deviation.

use std::env;

use halcyon::core::math::Point;
use halcyon::model::{ColumnModel, ColumnStructureController, ColumnStructureDirective};
use halcyon::widgets::list_view::{
    ColumnDef, ColumnReorderDirective, ColumnReorderIntent, InteractionPhase, ListView,
};

const HEADER_HEIGHT: f32 = 40.0;
const FOOTER_HEIGHT: f32 = 32.0;
const DEFAULT_WIDTH: f32 = 100.0;

/// Returns true if running in CI/assert-only mode (silent, panic on deviation).
fn is_assert_mode() -> bool {
    env::var("HALCYON_CONTRACT_ASSERT")
        .map(|v| v == "1")
        .unwrap_or(false)
}

/// Prints only if not in assert mode.
macro_rules! contract_print {
    ($($arg:tt)*) => {
        if !is_assert_mode() {
            println!($($arg)*);
        }
    };
}

fn main() {
    contract_print!("=== Stage 32: Minimal Column Reorder Demo ===");
    contract_print!();

    // =========================================================================
    // STEP 1: Setup
    // =========================================================================
    contract_print!("--- Step 1: Setup ---");
    contract_print!();

    // Create columns [1, 2, 3] with constant widths.
    let columns = vec![
        ColumnDef::new(1, DEFAULT_WIDTH, "Col 1"),
        ColumnDef::new(2, DEFAULT_WIDTH, "Col 2"),
        ColumnDef::new(3, DEFAULT_WIDTH, "Col 3"),
    ];

    // Create ListView.
    let mut list_view = ListView::new(HEADER_HEIGHT, FOOTER_HEIGHT);
    list_view.set_columns(columns.clone());

    // Prepare geometry for hit-testing (normally done in layout()).
    // Stage 44: prepare_test_geometry now takes layout_width as second argument.
    let layout_width = DEFAULT_WIDTH * 4.0; // Room for all columns
    list_view.prepare_test_geometry(HEADER_HEIGHT, layout_width);

    // Create controller initialized from same columns.
    let controller_columns: Vec<ColumnModel> = columns
        .iter()
        .map(|def| ColumnModel::new(def.id, def.width))
        .collect();
    let mut controller = ColumnStructureController::new(controller_columns);

    let initial_ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    contract_print!("Initial: {:?}", initial_ids);
    contract_print!();

    // =========================================================================
    // STEP 2: Deterministic Pointer Lifecycle Simulation
    // =========================================================================
    //
    // Column geometry:
    //   Column 1 (id=1, index 0): x = 0..100
    //   Column 2 (id=2, index 1): x = 100..200
    //   Column 3 (id=3, index 2): x = 200..300
    //
    // Resize margin is 4px, so cell zone for column 1 is x in [4, 96].
    // Cell zone for column 3 is x in [204, 296].
    //
    // We simulate: reorder column 1 from index 0 to index 2.
    // Lifecycle:
    //   1. Press on column 1 header cell
    //   2. Drag over column 3 header cell
    //   3. Active (release) over column 3 header cell
    // =========================================================================

    contract_print!("--- Step 2: Pointer Lifecycle Simulation ---");
    contract_print!();

    // Safe coordinates:
    let col1_point = Point::new(50.0, 20.0); // Center of column 1 header
    let col3_point = Point::new(250.0, 20.0); // Center of column 3 header

    // Phase 1: Press on column 1
    contract_print!("Phase 1: Press on column 1 header");
    let intent_press =
        list_view.resolve_column_reorder_intent(col1_point, InteractionPhase::Press, None);
    contract_print!("  Intent: {:?}", intent_press);

    // Extract drag_origin from the Press intent
    let drag_origin = match intent_press {
        ColumnReorderIntent::DragCandidate {
            column_id,
            column_index,
        } => {
            contract_print!(
                "  → DragCandidate: column_id={:?}, column_index={:?}",
                column_id,
                column_index
            );
            Some((column_id, column_index))
        }
        other => panic!("Expected DragCandidate from Press phase, got {:?}", other),
    };

    // Phase 2: Drag over column 3
    contract_print!();
    contract_print!("Phase 2: Drag over column 3 header");
    let intent_drag =
        list_view.resolve_column_reorder_intent(col3_point, InteractionPhase::Drag, drag_origin);
    contract_print!("  Intent: {:?}", intent_drag);

    match &intent_drag {
        ColumnReorderIntent::Dragging {
            column_id,
            from_index,
            hover_index,
        } => {
            contract_print!(
                "  → Dragging: column_id={:?}, from={:?}, hover={:?}",
                column_id,
                from_index,
                hover_index
            );
        }
        other => panic!("Expected Dragging from Drag phase, got {:?}", other),
    }

    // Phase 3: Active (release) over column 3
    contract_print!();
    contract_print!("Phase 3: Active (release) over column 3 header");
    let intent_active =
        list_view.resolve_column_reorder_intent(col3_point, InteractionPhase::Active, drag_origin);
    contract_print!("  Intent: {:?}", intent_active);

    let drop_intent = match &intent_active {
        ColumnReorderIntent::DropCandidate {
            column_id,
            from_index,
            to_index,
        } => {
            contract_print!(
                "  → DropCandidate: column_id={:?}, from={:?}, to={:?}",
                column_id,
                from_index,
                to_index
            );
            intent_active.clone()
        }
        other => panic!("Expected DropCandidate from Active phase, got {:?}", other),
    };

    contract_print!();

    // =========================================================================
    // STEP 3: Map Intent → Reorder Directive → Structure Directive
    // =========================================================================
    contract_print!("--- Step 3: Map Intent to Directives ---");
    contract_print!();

    // Map to reorder directive
    let reorder_directive = list_view.map_reorder_intent_to_directive(drop_intent);
    contract_print!("Reorder Directive: {:?}", reorder_directive);

    match &reorder_directive {
        ColumnReorderDirective::WantsReorder {
            column_id,
            from,
            to,
        } => {
            contract_print!(
                "  → WantsReorder: column_id={:?}, from={:?}, to={:?}",
                column_id,
                from,
                to
            );
        }
        ColumnReorderDirective::None => {
            panic!("Expected WantsReorder, got None (no reorder produced)");
        }
    }

    // Map to structure directive
    let structure_directive =
        list_view.map_reorder_directive_to_structure_directive(reorder_directive);
    contract_print!("Structure Directive: {:?}", structure_directive);

    match &structure_directive {
        ColumnStructureDirective::Move {
            column_id,
            from,
            to,
        } => {
            contract_print!(
                "  → Move: column_id={:?}, from={:?}, to={:?}",
                column_id,
                from,
                to
            );
        }
        other => panic!("Expected Move directive, got {:?}", other),
    }

    contract_print!();

    // =========================================================================
    // STEP 4: Controller Mutation + Reinjection
    // =========================================================================
    contract_print!("--- Step 4: Controller Mutation + Reinjection ---");
    contract_print!();

    // Apply directive to controller
    let apply_result = controller.apply_directive(structure_directive);
    contract_print!("Directive applied: {:?}", apply_result);

    // Rebuild columns from controller
    let updated_columns: Vec<ColumnDef> = controller
        .columns()
        .iter()
        .map(|model| {
            let mut def = ColumnDef::new(model.id.0, model.width, format!("Col {}", model.id.0));
            def.visible = model.visible;
            def
        })
        .collect();

    // Reinject via set_columns()
    list_view.set_columns(updated_columns);
    contract_print!("Reinjected via set_columns()");

    contract_print!();

    // =========================================================================
    // STEP 5: Verify Final Order
    // =========================================================================
    contract_print!("--- Step 5: Final Order ---");
    contract_print!();

    let final_ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    contract_print!("Final: {:?}", final_ids);

    // Verify expected result
    let expected = vec![2, 3, 1];
    assert_eq!(
        final_ids, expected,
        "CONTRACT VIOLATION: Final order must be {:?}, got {:?}",
        expected, final_ids
    );

    contract_print!();
    contract_print!("=== Demo Complete: Pipeline Verified ===");
}
