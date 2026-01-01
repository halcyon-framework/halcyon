/*
STAGE 20 — DEMO CONTRACT (BINDING)

This file is the canonical demonstration of the ListView column
structure pipeline.

The following are FORBIDDEN in this file:

- Mutating column structure inside ListView
- Storing ColumnStructureController inside ListView
- Introducing callbacks, closures, or observers
- Adding interactivity or event handling
- Reordering operations or skipping reinjection
- Demonstrating "shortcuts" or alternative flows

Any change that violates these rules invalidates this demo
and must be rejected.
*/

//! Canonical ListView Column Controller Demo
//!
//! Authoritative, linear demonstration of RFC-HAL-118Q semantics:
//!
//! - Stage 11: Intent/Directive semantic lock
//! - Stage 15: Structure mutation via controller
//! - Stage 16/17: Reinjection discipline
//!
//! # Pipeline Demonstrated
//!
//! ```text
//! Directive → Controller → set_columns()
//! ```
//!
//! This flow is shown **explicitly for each operation**.
//!
//! # Operations (in order)
//!
//! 1. Initial column setup
//! 2. Move (column 1 from index 0 to index 2)
//! 3. Insert (column 99 at index 1)
//! 4. Remove (column 2)
//!
//! # Hard Constraints Enforced
//!
//! - No mutation inside ListView
//! - No controller stored inside ListView
//! - No callbacks, closures, or observers
//! - Explicit, linear data flow only

use halcyon::model::{
    ColumnId, ColumnIndex, ColumnModel, ColumnStructureController, ColumnStructureDirective,
};
use halcyon::widgets::list_view::{ColumnDef, ListView};

const HEADER_HEIGHT: f32 = 40.0;
const FOOTER_HEIGHT: f32 = 32.0;
const DEFAULT_WIDTH: f32 = 100.0;

fn main() {
    println!("=== Canonical ListView Column Controller Demo ===");
    println!();
    println!("RFC-HAL-118Q semantics:");
    println!("  - ListView emits directives only (no mutation)");
    println!("  - Controller is the ONLY place that mutates structure");
    println!("  - External code re-injects updated columns via set_columns()");
    println!();

    // =========================================================================
    // STEP 1: Initial Column Setup
    // =========================================================================
    println!("--- Step 1: Initial Column Setup ---");
    println!();

    let columns = vec![
        ColumnDef::new(1, DEFAULT_WIDTH, "Col 1"),
        ColumnDef::new(2, DEFAULT_WIDTH, "Col 2"),
        ColumnDef::new(3, DEFAULT_WIDTH, "Col 3"),
    ];

    let mut list_view = ListView::new(HEADER_HEIGHT, FOOTER_HEIGHT);
    list_view.set_columns(columns.clone());

    let controller_columns: Vec<ColumnModel> = columns
        .iter()
        .map(|def| ColumnModel::new(def.id, def.width))
        .collect();

    let mut controller = ColumnStructureController::new(controller_columns);

    let initial_ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    println!("Initial: {:?}", initial_ids);
    println!();

    // =========================================================================
    // STEP 2: Move Operation
    //
    // Move column 1 from index 0 to index 2:
    //   [1, 2, 3] → [2, 3, 1]
    // =========================================================================
    println!("--- Step 2: Move (column 1: index 0 → index 2) ---");
    println!();

    let before_move: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    println!("Before Move: {:?}", before_move);

    // PROVENANCE:
    // - Normally emitted by ListView interaction logic (drag-drop)
    // - Originates from resolved user intent (Stage 11 pipeline)
    // - Hardcoded here ONLY for deterministic demonstration
    // - This demo must never infer or fabricate directives at runtime

    // Directive → Controller
    let move_directive = ColumnStructureDirective::Move {
        column_id: ColumnId(1),
        from: ColumnIndex(0),
        to: ColumnIndex(2),
    };
    let move_result = controller.apply_directive(move_directive);
    println!("Directive applied: {:?}", move_result);

    // Controller → set_columns()
    let updated_columns: Vec<ColumnDef> = controller
        .columns()
        .iter()
        .map(|model| {
            let mut def = ColumnDef::new(model.id.0, model.width, format!("Col {}", model.id.0));
            def.visible = model.visible;
            def
        })
        .collect();
    list_view.set_columns(updated_columns);

    let after_move: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    println!("After Move:  {:?}", after_move);
    println!();

    // =========================================================================
    // STEP 3: Insert Operation
    //
    // Insert column 99 at index 1:
    //   [2, 3, 1] → [2, 99, 3, 1]
    // =========================================================================
    println!("--- Step 3: Insert (column 99 at index 1) ---");
    println!();

    let before_insert: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    println!("Before Insert: {:?}", before_insert);

    // PROVENANCE:
    // - Normally emitted by external code (menu action, toolbar, API)
    // - Originates from application-level command, not ListView
    // - Hardcoded here ONLY for deterministic demonstration
    // - This demo must never infer or fabricate directives at runtime

    // Directive → Controller
    let insert_directive = ColumnStructureDirective::Insert {
        at: ColumnIndex(1),
        column: ColumnModel::new(ColumnId(99), DEFAULT_WIDTH),
    };
    let insert_result = controller.apply_directive(insert_directive);
    println!("Directive applied: {:?}", insert_result);

    // Controller → set_columns()
    let updated_columns: Vec<ColumnDef> = controller
        .columns()
        .iter()
        .map(|model| {
            let mut def = ColumnDef::new(model.id.0, model.width, format!("Col {}", model.id.0));
            def.visible = model.visible;
            def
        })
        .collect();
    list_view.set_columns(updated_columns);

    let after_insert: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    println!("After Insert:  {:?}", after_insert);
    println!();

    // =========================================================================
    // STEP 4: Remove Operation
    //
    // Remove column 3:
    //   [2, 99, 3, 1] → [2, 99, 1]
    // =========================================================================
    println!("--- Step 4: Remove (column 3) ---");
    println!();

    let before_remove: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    println!("Before Remove: {:?}", before_remove);

    // PROVENANCE:
    // - Normally emitted by external code (context menu, keyboard shortcut)
    // - Originates from application-level command, not ListView
    // - Hardcoded here ONLY for deterministic demonstration
    // - This demo must never infer or fabricate directives at runtime

    // Directive → Controller
    let remove_directive = ColumnStructureDirective::Remove {
        column_id: ColumnId(3),
    };
    let remove_result = controller.apply_directive(remove_directive);
    println!("Directive applied: {:?}", remove_result);

    // Controller → set_columns()
    let final_columns: Vec<ColumnDef> = controller
        .columns()
        .iter()
        .map(|model| {
            let mut def = ColumnDef::new(model.id.0, model.width, format!("Col {}", model.id.0));
            def.visible = model.visible;
            def
        })
        .collect();
    list_view.set_columns(final_columns);

    let after_remove: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    println!("After Remove:  {:?}", after_remove);
    println!();

    // =========================================================================
    // Summary
    // =========================================================================
    println!("=== Summary ===");
    println!();
    println!("Initial:      {:?}", initial_ids);
    println!("After Move:   {:?}", after_move);
    println!("After Insert: {:?}", after_insert);
    println!("After Remove: {:?}", after_remove);
    println!();
    println!("=== Demo Complete ===");
}
