// =============================================================================
// ListView Authoritative Demo
// =============================================================================
//
// This demo is the SOLE proof that ListView is a usable UI component.
// It demonstrates all core functionality without abstractions or TreeView hooks.
//
// ## What This Demo Proves
//
// 1. Content rendering (text from data source visible in each row)
// 2. Scrollable body (vertical scrolling via ScrollArea - content moves)
// 3. Virtualized row rendering (10,000 rows, only ~34 realized)
// 4. Hit-testing and selection (click selects row, selection highlighted)
// 5. Diagnostics overlay (realized range, scroll_y, total rows visible)
// 6. FPS does not collapse under scroll (virtualization working)
// 7. Real scrollbars (visible track + thumb, draggable)
//
// ## What This Demo Does NOT Prove (skeleton gaps)
//
// - Header rendering (not painted in ListView skeleton)
// - Footer rendering (not implemented in ListView skeleton)
// - Column resizing (not implemented in ListView skeleton)
// - Keyboard navigation (deferred in ListView skeleton)
//
// The overlay shows "header: NOT PAINTED | footer: NOT IMPL | column_resize: NOT IMPL"
// to make these gaps explicit at runtime.
//
// =============================================================================

use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::FlexParams;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::widgets::flex::Flex;
use halcyon::widgets::label::Label;
use halcyon::widgets::list_view::ListView;
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::tabular_view::column::ColumnId;
use halcyon::widgets::tabular_view::data_adapter::{
    CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode,
    ValueState,
};
use halcyon::widgets::tabular_view::row::RowId;

// =============================================================================
// Configuration
// =============================================================================

/// Number of rows in the demo (proves virtualization at scale).
const ROW_COUNT: usize = 10_000;

/// Row height (matches ListView default, theme.list_geom.row_height for Compact).
const ROW_HEIGHT: f32 = 24.0;

/// Initial window dimensions.
const WINDOW_WIDTH: f32 = 600.0;
const WINDOW_HEIGHT: f32 = 800.0;

// =============================================================================
// Demo Data Source
// =============================================================================

/// In-memory data source for ListView demo.
///
/// Implements RFC-HAL-188 DataSource trait with:
/// - 10,000 rows with stable RowIds
/// - Single column (ListView is single-column)
/// - Synchronous, in-memory data (no async, no failures)
pub struct DemoDataSource {
    /// RowId sequence (stable for demo lifetime).
    rows: Vec<RowId>,
    /// Cell data (row index -> display string).
    data: Vec<String>,
    /// Pending invalidation events (empty for static demo).
    pending_events: Vec<DataInvalidationEvent>,
}

impl DemoDataSource {
    /// Create a new demo data source with ROW_COUNT rows.
    pub fn new() -> Self {
        let rows: Vec<RowId> = (0..ROW_COUNT).map(|_| RowId::new()).collect();
        let data: Vec<String> = (0..ROW_COUNT)
            .map(|i| format!("Row {} - Demo Data", i))
            .collect();
        Self {
            rows,
            data,
            pending_events: Vec::new(),
        }
    }

    /// Get row index by RowId.
    fn row_index(&self, row_id: RowId) -> Option<usize> {
        self.rows.iter().position(|&r| r == row_id)
    }
}

impl DataSource for DemoDataSource {
    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }

    fn extent(&self) -> Extent {
        Extent::Exact(self.rows.len())
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot // Static data, no invalidations
    }

    fn read_cell(&self, row: RowId, _column: ColumnId) -> ValueState<CellValue> {
        match self.row_index(row) {
            Some(idx) => ValueState::Ready(CellValue::String(self.data[idx].clone())),
            None => ValueState::Missing,
        }
    }

    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        std::mem::take(&mut self.pending_events)
    }
}

// =============================================================================
// ListView Demo Screen
// =============================================================================

/// Demo screen that owns and manages a ListView.
struct ListViewDemoScreen {
    /// Placeholder widget for returning from build().
    placeholder: Label,
    /// Whether we've built the tree.
    built: bool,
}

impl ListViewDemoScreen {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
            built: false,
        }
    }
}

impl Screen for ListViewDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;

        // Create ListView with demo data source.
        let source = DemoDataSource::new();
        let list_view = ListView::new(source);

        // Build widget tree (matches list2_demo pattern):
        // Root (Flex column)
        //   └─ ScrollArea (flexible, fills remaining space)
        //        └─ ListView
        let tree_root = cx.tree.root.expect("Tree must have root");
        let root = cx
            .tree
            .add_child(tree_root, Box::new(Flex::column()), None, 0);

        // ScrollArea with deferred wiring.
        // Content size: full content height for scrollbar thumb calculation.
        // INV-SCROLL-EXTENT-1: Content extent = row_count * row_height.
        let content_height = ROW_COUNT as f32 * ROW_HEIGHT;
        let scroll_area = ScrollArea::new_unwired().with_content_size(WINDOW_WIDTH, content_height);
        let scroll_area_id = cx.tree.add_child(root, Box::new(scroll_area), None, 0);
        cx.tree.set_flex(scroll_area_id, FlexParams::flexible(1.0));

        // Add ListView as child of ScrollArea.
        let list_view_id = cx
            .tree
            .add_child(scroll_area_id, Box::new(list_view), None, 0);

        // Wire ScrollArea content to ListView.
        // INV-SCROLL-SOT-1: ScrollArea owns scroll state, ListView receives via sync_scroll.
        if let Some(node) = cx.tree.node_mut(scroll_area_id) {
            if let Some(scroll_area) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                scroll_area.wire_content(list_view_id);
            }
        }

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        // Let all input pass through to the widgets.
        // ScrollArea handles wheel scroll, ListView handles clicks.
        false
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {
        println!("=== ListView Authoritative Demo ===");
        println!();
        println!("Configuration:");
        println!("  - {} rows (virtualized)", ROW_COUNT);
        println!("  - Row height: {}px", ROW_HEIGHT);
        println!("  - Content height: {}px", ROW_COUNT as f32 * ROW_HEIGHT);
        println!();
        println!("Controls:");
        println!("  - Mouse wheel: scroll (via ScrollArea)");
        println!("  - Scrollbar drag: scroll (via ScrollArea)");
        println!("  - Click: select row");
        println!("  - Escape: clear selection");
        println!();
        println!("Verification checklist:");
        println!("  [ ] CONTENT: Each row shows 'Row N - Demo Data' text");
        println!("  [ ] VIRTUALIZATION: Overlay shows realized count bounded (~34), not 10000");
        println!("  [ ] SCROLL MOVES CONTENT: realized range [N..M] changes smoothly with scroll");
        println!("  [ ] SCROLLBAR: Vertical scrollbar visible with thumb; drag works");
        println!("  [ ] HIT-TEST CORRECT: Click row -> highlight matches row under cursor");
        println!("  [ ] SCROLL SYNC: Overlay shows 'scroll_sync: OK' (not DIVERGED)");
        println!();
        println!("RFC-PM-001 Guards (debug build only):");
        println!("  - Panic if 0 realized rows with non-empty viewport");
        println!("  - Panic if hit-test row_index >= row_model.len()");
        println!("  - Panic if selected row_id not in adapter cached_row_ids");
        println!();
        println!("Close window to exit.");
        println!("===================================");
    }

    fn mark_rebuild(&mut self) {
        // No rebuild needed; widget tree is static.
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

// =============================================================================
// Main Entry Point
// =============================================================================

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let app = App::new(
        AppConfig::new("ListView Authoritative Demo").with_size(WINDOW_WIDTH, WINDOW_HEIGHT),
    );
    app.run(ListViewDemoScreen::new());
}
