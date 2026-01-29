// RFC-HAL-179–182: ListView Demo
//
// Demonstrates ListView as a semantic wrapper over TabularSubstrate with scrolling.
// Shows: row hover highlight, selection highlight, activation callback, virtualization.
// Removing ListView leaves TabularSubstrate behavior identical (minus overlay visuals).
//
// =============================================================================
// CONTENT RENDERING PATTERN (RFC-HAL-173)
// =============================================================================
// TabularSubstrate   = geometry (columns, rows, content_projections)
// External code = content (reads projections, renders text/widgets)
// ListView      = interaction + overlays (selection/hover/focus backgrounds)
//
// TabularSubstrate computes WHERE content goes (content_projections).
// External code decides WHAT content is and how to render it.
// ListView adds VISUAL AFFORDANCES on top (paint-only overlays).
// =============================================================================
//
// SCROLL + VIRTUALIZATION PATTERN (matches List widget):
// - ScrollArea owns scroll state (scroll_y offset)
// - ListView/TabularSubstrate receives scroll_y from app.rs sync mechanism
// - TabularSubstrate virtualizes: only realizes visible rows
// - Hit-testing uses same scroll offset as paint transform
// =============================================================================

use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::layout::FlexParams;
use halcyon::prelude::*;
use halcyon::widgets::flex::Flex;
use halcyon::widgets::label::Label;
use halcyon::widgets::list_view::{ListView, RowActivateIntent};
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::tabular_view::{
    Column, RowId, SelectionIntent, TabularIntent, TabularSubstrate,
};
use std::collections::HashMap;
use std::sync::Arc;

/// Number of items in the list. 100_000 items to demonstrate virtualization.
const ITEM_COUNT: usize = 100_000;
/// Row height in pixels.
const ROW_HEIGHT: f32 = 30.0;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== ListView Demo (RFC-HAL-179–182) ===");
    println!("  - {} items with virtualization", ITEM_COUNT);
    println!("  - Scroll with mouse wheel");
    println!("  - Hover rows for highlight");
    println!("  - Click rows for selection (TabularSubstrate-owned)");
    println!("  - Double-click or Enter for activation callback");
    println!("  - Escape to exit");
    println!("========================================\n");

    let app = App::new(AppConfig::new("ListView Demo").with_size(400.0, 600.0));
    app.run(ListViewDemoScreen::new());
}

struct ListViewDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
    row_ids: Vec<RowId>,
    /// Maps RowId to label text for efficient lookup during paint.
    labels: Arc<HashMap<RowId, String>>,
}

impl ListViewDemoScreen {
    fn new() -> Self {
        // Pre-generate all row IDs and labels
        let row_ids: Vec<RowId> = (0..ITEM_COUNT).map(|_| RowId::new()).collect();
        let labels: HashMap<RowId, String> = row_ids
            .iter()
            .enumerate()
            .map(|(i, &id)| (id, format!("Item {}", i)))
            .collect();

        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
            row_ids,
            labels: Arc::new(labels),
        }
    }
}

impl Screen for ListViewDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Build TabularSubstrate with one column and rows.
        let mut tv = TabularSubstrate::new();
        tv.add_column(Column::new(380.0));
        for &id in &self.row_ids {
            tv.add_row_with_height(id, ROW_HEIGHT);
        }

        // Pre-select first row to show selection highlight works.
        tv.handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
            row_id: self.row_ids[0],
        }));

        // Clone labels Arc for use in paint callback
        let labels = Arc::clone(&self.labels);

        // Wrap in ListView with activation callback and content paint callback.
        // ListView is added directly to the tree so app.rs scroll sync can detect it.
        let list_view = ListView::new(tv)
            .with_on_activate(|intent: RowActivateIntent| {
                println!("[ACTIVATE] RowId = {:?}", intent.row_id.raw());
            })
            .with_on_paint_content(move |cx, rect, tabular| {
                // RFC-HAL-173: Read content projections and render text.
                let projections = tabular.body().content_projections();
                let font_size = cx.theme.typography.font_size;
                let color = cx.theme.colors.typography.primary;
                let left_padding = 8.0;

                for proj in projections {
                    if let Some(label) = labels.get(&proj.cell_id.row_id) {
                        let run = cx.text_engine.shape(label, font_size);
                        let text_x = rect.x + proj.content_rect.x + left_padding;
                        let text_y = rect.y
                            + proj.content_rect.y
                            + (proj.content_rect.height - run.height) / 2.0;
                        cx.text_engine.draw(&run, text_x, text_y, color, cx.scene);
                    }
                }
            });

        // Create the tree structure:
        // Root (Flex column)
        //   └─ ScrollArea (flexible, fills remaining space)
        //        └─ ListView (directly in tree for scroll sync detection)
        let tree_root = cx.tree.root.expect("Tree must have root");
        let root = cx
            .tree
            .add_child(tree_root, Box::new(Flex::column()), None, 0);

        // ScrollArea with deferred wiring
        let scroll_area =
            ScrollArea::new_unwired().with_content_size(380.0, ITEM_COUNT as f32 * ROW_HEIGHT);
        let scroll_area_id = cx.tree.add_child(root, Box::new(scroll_area), None, 0);
        cx.tree.set_flex(scroll_area_id, FlexParams::flexible(1.0));

        // Add ListView directly as child of ScrollArea (for scroll sync detection by app.rs)
        let list_view_id = cx
            .tree
            .add_child(scroll_area_id, Box::new(list_view), None, 0);

        // Wire ScrollArea content to the ListView
        if let Some(node) = cx.tree.node_mut(scroll_area_id) {
            if let Some(scroll_area) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                scroll_area.wire_content(list_view_id);
            }
        }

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
