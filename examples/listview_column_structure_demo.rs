// DEPRECATED — see listview_column_controller_demo.rs

//! Stage 16: ListView → Controller Integration Demo
//!
//! Non-interactive, deterministic demonstration of the Stage 11–15 pipeline.
//! Proves column structural changes flow through the controller, not the widget.
//!
//! # Pipeline Demonstrated
//!
//! Intent → ReorderDirective → StructureDirective → Controller → ListView.set_columns()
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

fn main() {
    println!("=== Stage 16: ListView → Controller Integration Demo ===");
    println!();
    println!("Demonstrates RFC-HAL-118Q semantics:");
    println!("  - ListView emits directives only (no mutation)");
    println!("  - Controller is the ONLY place that mutates structure");
    println!("  - External code re-injects updated columns via set_columns()");
    println!();

    // =========================================================================
    // Step 1: Initialize ListView with 3 columns
    // =========================================================================
    let columns = vec![
        ColumnDef::new(1, 100.0, "Col 1"),
        ColumnDef::new(2, 100.0, "Col 2"),
        ColumnDef::new(3, 100.0, "Col 3"),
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
    println!("Before: {:?}", before_ids);

    // =========================================================================
    // Step 4: Emit synthetic ColumnStructureDirective::Move
    //
    // Move column 1 from index 0 to index 2:
    //   [1, 2, 3] → [2, 3, 1]
    // =========================================================================
    let directive = ColumnStructureDirective::Move {
        column_id: ColumnId(1),
        from: ColumnIndex(0),
        to: ColumnIndex(2),
    };

    // =========================================================================
    // Step 5: Apply directive to controller
    // =========================================================================
    let result = controller.apply_directive(directive);
    println!("Directive applied: {:?}", result);

    // =========================================================================
    // Step 6: Re-inject updated columns into ListView via set_columns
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

    // =========================================================================
    // Step 7: Log AFTER state
    // =========================================================================
    let after_ids: Vec<u64> = controller.columns().iter().map(|c| c.id.0).collect();
    println!("After:  {:?}", after_ids);

    println!();
    println!("=== Demo Complete ===");
}
