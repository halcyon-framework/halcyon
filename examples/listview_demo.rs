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
// 2. Scrollable body (vertical scrolling with mouse wheel - content moves)
// 3. Virtualized row rendering (10,000 rows, only ~34 realized)
// 4. Hit-testing and selection (click selects row, selection highlighted)
// 5. Diagnostics overlay (realized range, scroll_y, total rows visible)
// 6. FPS does not collapse under scroll (virtualization working)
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
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::*;
use halcyon::widgets::flex::Flex;
use halcyon::widgets::label::Label;
use halcyon::widgets::list_view::ListView;
use halcyon::widgets::tabular_view::column::ColumnId;
use halcyon::widgets::tabular_view::data_adapter::{
    CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode,
    ValueState,
};
use halcyon::widgets::tabular_view::intents::{SelectionIntent, TabularIntent};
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

/// Scroll speed multiplier (pixels per scroll unit).
const SCROLL_SPEED: f32 = 40.0;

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
    /// NodeId of the ListView in the tree.
    list_view_node_id: Option<NodeId>,
    /// Current scroll position.
    scroll_y: f32,
    /// Viewport height from last layout.
    viewport_height: f32,
    /// Last click position for hit marker (temporary visualization).
    last_click_pos: Option<(f32, f32)>,
    /// Last selected row index for verification.
    last_selected_row_index: Option<usize>,
}

impl ListViewDemoScreen {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
            built: false,
            list_view_node_id: None,
            scroll_y: 0.0,
            viewport_height: WINDOW_HEIGHT,
            last_click_pos: None,
            last_selected_row_index: None,
        }
    }

    /// Get ListView from tree (for scroll updates).
    fn get_list_view_mut<'a>(
        tree: &'a mut halcyon::core::widget_tree::WidgetTree,
        node_id: NodeId,
    ) -> Option<&'a mut ListView<DemoDataSource>> {
        if let Some(node) = tree.node_mut(node_id) {
            node.widget
                .as_any_mut()
                .downcast_mut::<ListView<DemoDataSource>>()
        } else {
            None
        }
    }
}

impl Screen for ListViewDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            // Each frame: update viewport height from layout.
            if let Some(node_id) = self.list_view_node_id {
                if let Some(size) = cx.tree.get_cached_size(node_id) {
                    self.viewport_height = size.height;
                }
            }
            return &mut self.placeholder;
        }
        self.built = true;

        // Build widget tree: Flex column containing ListView.
        let tree_root = cx.tree.root.expect("Tree must have root");

        // Root Flex column.
        let root = cx
            .tree
            .add_child(tree_root, Box::new(Flex::column()), None, 0);

        // Create ListView with demo data source.
        let source = DemoDataSource::new();
        let list_view = ListView::new(source);

        // Mount ListView in tree.
        let list_view_id = cx.tree.add_child(root, Box::new(list_view), None, 0);
        cx.tree.set_flex(list_view_id, FlexParams::flexible(1.0));

        self.list_view_node_id = Some(list_view_id);

        // Initial scroll setup.
        self.scroll_y = 0.0;

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        let Some(node_id) = self.list_view_node_id else {
            return false;
        };

        // tree is Option<&mut WidgetTree> - get mutable reference if available.
        let Some(tree) = cx.tree.as_mut() else {
            return false;
        };

        match event {
            FusedInputEvent::Scroll { delta, .. } => {
                // Scroll handling: delta.1 is vertical scroll in logical pixels.
                // Get content height from ListView.
                let max_scroll = {
                    if let Some(list_view) = Self::get_list_view_mut(tree, node_id) {
                        let ch = list_view.content_height();
                        (ch - self.viewport_height).max(0.0)
                    } else {
                        return false;
                    }
                };

                // Update scroll position (invert delta: scroll down = positive delta).
                let new_scroll = self.scroll_y - delta.1 * SCROLL_SPEED / 40.0;
                self.scroll_y = new_scroll.clamp(0.0, max_scroll);

                // Apply to ListView.
                if let Some(list_view) = Self::get_list_view_mut(tree, node_id) {
                    list_view.set_scroll_y(self.scroll_y);
                }

                // Returning true triggers redraw.
                true
            }
            FusedInputEvent::PointerDown { pos, .. } => {
                // Store click position for hit marker visualization.
                self.last_click_pos = Some((pos.x, pos.y));

                // Hit-test and selection.
                if let Some(list_view) = Self::get_list_view_mut(tree, node_id) {
                    // CRITICAL: body_hit_test expects VIEWPORT coordinates.
                    // It internally adds scroll_y to convert to content coords.
                    // Do NOT add scroll_y here - that causes double-application.
                    let local_x = pos.x;
                    let local_y = pos.y; // viewport-local, NOT content-local

                    // Get substrate scroll_y for logging.
                    let substrate_scroll_y = list_view.substrate().body().scroll_y();

                    // Hit test through substrate.
                    if let Some(hit_result) = list_view.substrate().body_hit_test(local_x, local_y)
                    {
                        let (row_id, hit_row_index) = match hit_result {
                            halcyon::widgets::tabular_view::body::BodyHitResult::Cell(cell_id) => {
                                // Find row index from row_id.
                                let idx = list_view
                                    .adapter()
                                    .cached_row_ids()
                                    .iter()
                                    .position(|&r| r == cell_id.row_id);
                                (cell_id.row_id, idx)
                            }
                            halcyon::widgets::tabular_view::body::BodyHitResult::TreeControl {
                                row_index,
                            } => {
                                if let Some(rid) = list_view.substrate().row_model().get(row_index)
                                {
                                    (rid, Some(row_index))
                                } else {
                                    return false;
                                }
                            }
                        };

                        // Store selected row index for verification.
                        self.last_selected_row_index = hit_row_index;

                        // Forward SelectRow intent to substrate.
                        let intent =
                            TabularIntent::Selection(SelectionIntent::SelectRow { row_id });
                        list_view.substrate_mut().handle_intent(&intent);

                        // Detailed logging for hit-test verification.
                        // RFC-PM-001: Log all relevant data for debugging coordinate issues.
                        let row_y_content = hit_row_index.map(|idx| idx as f32 * ROW_HEIGHT);
                        let row_y_viewport = row_y_content.map(|y| y - substrate_scroll_y);
                        println!(
                            "[HIT-TEST] click_pos=({:.1},{:.1}) scroll_y={:.1} hit_row_index={:?} row_id={:?}",
                            pos.x, pos.y, substrate_scroll_y, hit_row_index, row_id
                        );
                        println!(
                            "[HIT-TEST] row_y_content={:?} row_y_viewport={:?} row_bounds=[{:.1}..{:.1}]",
                            row_y_content,
                            row_y_viewport,
                            row_y_viewport.unwrap_or(0.0),
                            row_y_viewport.unwrap_or(0.0) + ROW_HEIGHT
                        );

                        return true;
                    } else {
                        println!(
                            "[HIT-TEST] MISS at ({:.1},{:.1}) scroll_y={:.1}",
                            pos.x, pos.y, substrate_scroll_y
                        );
                    }
                }
                false
            }
            FusedInputEvent::KeyDown { key_code, .. } => {
                // Keyboard handling.
                match key_code {
                    halcyon::core::event::KeyCode::Escape => {
                        // Clear selection on Escape.
                        if let Some(list_view) = Self::get_list_view_mut(tree, node_id) {
                            let intent = TabularIntent::Selection(SelectionIntent::ClearSelection);
                            list_view.substrate_mut().handle_intent(&intent);
                            println!("[DEMO] Selection cleared");
                        }
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        }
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
        println!("  - Mouse wheel: scroll");
        println!("  - Click: select row");
        println!("  - Escape: clear selection");
        println!();
        println!("Verification checklist:");
        println!("  [ ] CONTENT: Each row shows 'Row N - Demo Data' text");
        println!("  [ ] VIRTUALIZATION: Overlay shows realized count bounded (~34), not 10000");
        println!("  [ ] SCROLL MOVES CONTENT: realized range [N..M] changes smoothly with scroll");
        println!("  [ ] HIT-TEST CORRECT: Click row -> highlight matches row under cursor");
        println!(
            "  [ ] HIT-TEST LOGS: Console shows [HIT-TEST] with click_pos, scroll_y, row_index"
        );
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
