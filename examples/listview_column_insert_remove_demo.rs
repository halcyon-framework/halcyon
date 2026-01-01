// DEPRECATED — see listview_column_controller_demo.rs

//! Stage 17: Column Insert / Remove Integration Demo
//!
//! Non-interactive, deterministic demonstration of the Stage 15 directive pipeline.
//! Proves column insertion and removal flow through the controller, not the widget.
//!
//! # Pipeline Demonstrated
//!
//! External code → ColumnStructureDirective::{Insert, Remove} → Controller → ListView.set_columns()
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
    println!("=== Stage 17: Column Insert / Remove Integration Demo ===");
    println!();
    println!("Demonstrates RFC-HAL-118Q semantics for Insert/Remove:");
    println!("  - ListView emits directives only (no mutation)");
    println!("  - Controller is the ONLY place that mutates structure");
    println!("  - External code re-injects updated columns via set_columns()");
    println!();

    // =========================================================================
    // Step 1: Initialize ListView with 3 columns
    // =========================================================================
    let columns = vec![
        ColumnDef::new(1, DEFAULT_WIDTH, "Col 1"),
        ColumnDef::new(2, DEFAULT_WIDTH, "Col 2"),
        ColumnDef::new(3, DEFAULT_WIDTH, "Col 3"),
    ];

    let mut list_view = ListView::new(HEADER_HEIGHT, FOOTER_HEIGHT);
    list_view.set_columns(columns.clone());

    // =========================================================================
    // Step 2: Mirror columns into ColumnStructureController
    // =========================================================================
    let controller_columns: Vec<ColumnModel> = columns
        .iter()
        .map(|def| ColumnModel::new(def.id, def.width))
        .collect();

    let mut controller = ColumnStructureController::new(controller_columns);

    // =========================================================================
    // Step 3: Log BEFORE state
    // =========================================================================
    let before_ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    println!("Before:       {:?}", before_ids);

    // =========================================================================
    // Step 4: Apply Insert directive
    //
    // Insert column 99 at index 1:
    //   [1, 2, 3] → [1, 99, 2, 3]
    // =========================================================================
    let insert_directive = ColumnStructureDirective::Insert {
        at: ColumnIndex(1),
        column: ColumnModel::new(ColumnId(99), DEFAULT_WIDTH),
    };

    let insert_result = controller.apply_directive(insert_directive);
    println!("Insert applied: {:?}", insert_result);

    // =========================================================================
    // Step 5: Re-inject after Insert
    // =========================================================================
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

    let after_insert_ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    println!("After Insert: {:?}", after_insert_ids);

    // =========================================================================
    // Step 6: Apply Remove directive
    //
    // Remove column 2:
    //   [1, 99, 2, 3] → [1, 99, 3]
    // =========================================================================
    let remove_directive = ColumnStructureDirective::Remove {
        column_id: ColumnId(2),
    };

    let remove_result = controller.apply_directive(remove_directive);
    println!("Remove applied: {:?}", remove_result);

    // =========================================================================
    // Step 7: Re-inject after Remove
    // =========================================================================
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

    // =========================================================================
    // Step 8: Log AFTER state
    // =========================================================================
    let after_remove_ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    println!("After Remove: {:?}", after_remove_ids);

    println!();
    println!("=== Demo Complete ===");
}
