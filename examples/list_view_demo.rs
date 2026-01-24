// RFC-HAL-179–182: ListView Demo
//
// Demonstrates ListView as a semantic wrapper over TabularView.
// Shows: row hover highlight, selection highlight, activation callback.
// Removing ListView leaves TabularView behavior identical (minus visuals).

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::widgets::list_view::{ListView, RowActivateIntent};
use halcyon::widgets::tabular_view::{Column, RowId, SelectionIntent, TabularIntent, TabularView};

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== ListView Demo (RFC-HAL-179–182) ===");
    println!("  - Hover rows for highlight");
    println!("  - Click rows for selection (TabularView-owned)");
    println!("  - Double-click or Enter for activation callback");
    println!("  - Escape to exit");
    println!("========================================\n");

    let app = App::new(AppConfig::new("ListView Demo").with_size(400.0, 500.0));
    app.run(ListViewDemoScreen::new());
}

struct ListViewDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
    row_ids: Vec<RowId>,
}

impl ListViewDemoScreen {
    fn new() -> Self {
        let row_ids: Vec<RowId> = (0..20).map(|_| RowId::new()).collect();
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
            row_ids,
        }
    }
}

impl Screen for ListViewDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Build TabularView with one column and rows.
        let mut tv = TabularView::new();
        tv.add_column(Column::new(380.0));
        for &id in &self.row_ids {
            tv.add_row_with_height(id, 30.0);
        }

        // Pre-select first row to show selection highlight works.
        tv.handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
            row_id: self.row_ids[0],
        }));

        // Wrap in ListView with activation callback.
        let list_view = ListView::new(tv).with_on_activate(|intent: RowActivateIntent| {
            println!("[ACTIVATE] RowId = {:?}", intent.row_id.raw());
        });

        // Mount into tree.
        cx.mount_child(Box::new(list_view));

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            if matches!(key_code, KeyCode::Escape) {
                cx.request_exit();
                return true;
            }
        }
        false
    }

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
