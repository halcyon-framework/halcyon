// =============================================================================
// ListView Authoritative Demo (SPEC-HAL-179/179A Compliant)
// =============================================================================
//
// This demo is the SOLE proof that ListView is a usable UI component.
// It demonstrates all core functionality without abstractions or TreeView hooks.
//
// ## What This Demo Proves
//
// 1. Multi-column rendering (5 columns exceeding window width)
// 2. Mandatory header with column titles (scrolls horizontally with body)
// 3. Scrollable body (vertical + horizontal scrolling via ScrollArea)
// 4. Virtualized row rendering (10,000 rows, only ~34 realized)
// 5. Hit-testing and selection (click selects row, selection highlighted)
// 6. Horizontal scrolling with header/body lockstep
// 7. Column resize works correctly under horizontal scroll
//
// ## Structural Model
//
// ListView is a closed composite:
// - Header region: Fixed at top, scrolls horizontally via HorizontalScrollLink
// - Body region: Inside ScrollArea (vertical + horizontal scroll)
// - Footer child: Mounted as a 0-height structural no-op for resize completeness
//
// =============================================================================

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::FlexParams;
use halcyon::core::scroll_container::HorizontalScrollLink;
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
use halcyon::widgets::tabular_view::{Column, ColumnScrollDomain};

// =============================================================================
// Configuration
// =============================================================================

/// Number of rows in the demo (proves virtualization at scale).
const ROW_COUNT: usize = 1000_000;

/// Row height (matches ListView default, theme.list_geom.row_height for Compact).
const ROW_HEIGHT: f32 = 24.0;

/// Header height.
const HEADER_HEIGHT: f32 = 24.0;

/// Footer remains mounted for structural resize completeness, but is hidden in
/// the demo because it has no content of its own.
const FOOTER_HEIGHT: f32 = 0.0;

/// Initial window dimensions.
const WINDOW_WIDTH: f32 = 800.0;
const WINDOW_HEIGHT: f32 = 800.0;

/// Column widths.
const COL_INDEX_WIDTH: f32 = 80.0;
const COL_NAME_WIDTH: f32 = 200.0;
const COL_DESC_WIDTH: f32 = 400.0;
const COL_STATUS_WIDTH: f32 = 150.0;
const COL_CATEGORY_WIDTH: f32 = 200.0;
// Total: 80 + 200 + 400 + 150 + 200 = 1030px > 800px window → horizontal scroll triggers.

// =============================================================================
// Demo Data Source
// =============================================================================

/// Column identifiers for the demo.
/// These are set after ListView configures its columns.
#[derive(Default)]
struct DemoColumns {
    index: Option<ColumnId>,
    name: Option<ColumnId>,
    description: Option<ColumnId>,
    status: Option<ColumnId>,
    category: Option<ColumnId>,
}

/// In-memory data source for ListView demo.
///
/// Implements SPEC-HAL-188 DataSource trait with:
/// - 10,000 rows with stable RowIds
/// - 3 columns (Index, Name, Description) per SPEC-HAL-179A
/// - Synchronous, in-memory data (no async, no failures)
pub struct DemoDataSource {
    /// RowId sequence (stable for demo lifetime).
    rows: Vec<RowId>,
    /// O(1) RowId → row-position lookup. Built once at construction.
    /// Required so `read_cell` honors the implicit performance contract on
    /// `CellReader::read_cell` (SPEC-HAL-188 §6 + §13: the framework
    /// re-queries every visible cell per frame; an O(N) lookup here gives
    /// O(visible × columns × N) per paint, which freezes at ROW_COUNT ≥ 100k).
    index_by_id: HashMap<RowId, usize>,
    /// Column mapping (set by demo after ListView configuration).
    columns: DemoColumns,
    /// Pending invalidation events (empty for static demo).
    pending_events: Vec<DataInvalidationEvent>,
}

impl DemoDataSource {
    /// Create a new demo data source with ROW_COUNT rows.
    pub fn new() -> Self {
        let rows: Vec<RowId> = (0..ROW_COUNT).map(|_| RowId::new()).collect();
        let index_by_id: HashMap<RowId, usize> =
            rows.iter().enumerate().map(|(i, r)| (*r, i)).collect();
        Self {
            rows,
            index_by_id,
            columns: DemoColumns::default(),
            pending_events: Vec::new(),
        }
    }

    /// Set column IDs (called after ListView.add_column()).
    pub fn set_columns(
        &mut self,
        index: ColumnId,
        name: ColumnId,
        description: ColumnId,
        status: ColumnId,
        category: ColumnId,
    ) {
        self.columns.index = Some(index);
        self.columns.name = Some(name);
        self.columns.description = Some(description);
        self.columns.status = Some(status);
        self.columns.category = Some(category);
    }

    /// Get row index by RowId. O(1) HashMap lookup.
    fn row_index(&self, row_id: RowId) -> Option<usize> {
        self.index_by_id.get(&row_id).copied()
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

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        let Some(idx) = self.row_index(row) else {
            return ValueState::Missing;
        };

        // Return different data per column.
        if Some(column) == self.columns.index {
            ValueState::Ready(CellValue::Int(idx as i64))
        } else if Some(column) == self.columns.name {
            ValueState::Ready(CellValue::String(format!("Item {}", idx)))
        } else if Some(column) == self.columns.description {
            ValueState::Ready(CellValue::String(format!(
                "Description for row {} - demo data with some extra text",
                idx
            )))
        } else if Some(column) == self.columns.status {
            let status = match idx % 3 {
                0 => "Active",
                1 => "Pending",
                _ => "Archived",
            };
            ValueState::Ready(CellValue::String(status.to_string()))
        } else if Some(column) == self.columns.category {
            let category = match idx % 4 {
                0 => "Engineering",
                1 => "Marketing",
                2 => "Finance",
                _ => "Operations",
            };
            ValueState::Ready(CellValue::String(category.to_string()))
        } else {
            ValueState::Missing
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

        // Create data source.
        let source = DemoDataSource::new();

        // Create ListView WITHOUT columns first (we'll add them and get IDs).
        let mut list_view = ListView::new(source);

        // Configure 5 columns. Total width > 800px window → horizontal scroll triggers.
        // Index column is pinned left — it stays fixed during horizontal scroll.
        let col_index = list_view.add_column_raw(
            "Index",
            Column::new(COL_INDEX_WIDTH).with_scroll_domain(ColumnScrollDomain::PinnedLeft),
        );
        let col_name = list_view.add_column("Name", COL_NAME_WIDTH);
        let col_desc = list_view.add_column("Description", COL_DESC_WIDTH);
        let col_status = list_view.add_column("Status", COL_STATUS_WIDTH);
        let col_category = list_view.add_column("Category", COL_CATEGORY_WIDTH);

        // Set column IDs on the data source (accessed via adapter).
        list_view.adapter_mut().source_mut().set_columns(
            col_index,
            col_name,
            col_desc,
            col_status,
            col_category,
        );

        // Keep footer mounted for resize completeness, but hidden by default.
        list_view.set_footer_height(FOOTER_HEIGHT);

        // Wire horizontal scroll link for header/footer alignment with body scroll.
        let hscroll_link = HorizontalScrollLink::new();
        let hscroll_freeze = Rc::new(Cell::new(false));
        list_view.set_horizontal_scroll_link(hscroll_link.clone(), hscroll_freeze.clone());

        // Create body and footer widgets BEFORE moving list_view (shares Rc state).
        let body_widget = list_view.create_body_widget();
        let footer_widget = list_view.create_footer_widget();

        // Build widget tree:
        // Root (Flex column)
        //   └─ ListView (flexible, fills remaining space)
        //        ├─ ScrollArea (body scroll, h-scroll enabled) [children[0]]
        //        │    └─ ListViewBody (row content)
        //        └─ ListViewFooter [children[1]]
        let tree_root = cx.tree.root.expect("Tree must have root");
        let root = cx
            .tree
            .add_child(tree_root, Box::new(Flex::column()), None, 0);

        // Add ListView as child of Flex.
        let list_view_id = cx.tree.add_child(root, Box::new(list_view), None, 0);
        cx.tree.set_flex(list_view_id, FlexParams::flexible(1.0));

        // Add ScrollArea (unwired) as child of ListView.
        // Disable vertical inset so body content touches header directly.
        // Enable horizontal scrollbar and wire scroll link + freeze.
        let scroll_area = ScrollArea::new_unwired()
            .enable_horizontal_scrollbar(true)
            .with_horizontal_scroll_link(hscroll_link)
            .with_horizontal_freeze(hscroll_freeze);
        let scroll_area_id = cx
            .tree
            .add_child(list_view_id, Box::new(scroll_area), None, 0);

        // Add body widget as child of ScrollArea.
        let body_id = cx
            .tree
            .add_child(scroll_area_id, Box::new(body_widget), None, 0);

        // Wire ScrollArea to its content.
        if let Some(node) = cx.tree.node_mut(scroll_area_id) {
            if let Some(scroll_area_widget) = node.widget.as_any_mut().downcast_mut::<ScrollArea>()
            {
                scroll_area_widget.wire_content(body_id);
            }
        }

        // Add footer widget as child of ListView (children[1]).
        // Footer is positioned below body, fixed at bottom.
        let _footer_id = cx
            .tree
            .add_child(list_view_id, Box::new(footer_widget), None, 0);

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        // Let all input pass through to the widgets.
        // ScrollArea handles wheel scroll, ListView handles clicks.
        false
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {
        println!("=== ListView Multi-Column Demo (SPEC-HAL-179A) ===");
        println!();
        println!("Configuration:");
        println!("  - {} rows (virtualized)", ROW_COUNT);
        println!(
            "  - 5 columns: Index ({}px), Name ({}px), Description ({}px), Status ({}px), Category ({}px)",
            COL_INDEX_WIDTH, COL_NAME_WIDTH, COL_DESC_WIDTH, COL_STATUS_WIDTH, COL_CATEGORY_WIDTH
        );
        println!(
            "  - Total column width: {}px > {}px window → horizontal scroll",
            COL_INDEX_WIDTH
                + COL_NAME_WIDTH
                + COL_DESC_WIDTH
                + COL_STATUS_WIDTH
                + COL_CATEGORY_WIDTH,
            WINDOW_WIDTH
        );
        println!("  - Row height: {}px", ROW_HEIGHT);
        println!("  - Header height: {}px", HEADER_HEIGHT);
        println!();
        println!("Structural model (INV-LV-DOMAIN-1):");
        println!("  - Header: FIXED at top, scrolls horizontally with body");
        println!("  - Body: Scrollable region (vertical + horizontal)");
        println!(
            "  - Footer: mounted structural no-op, hidden by default ({}px)",
            FOOTER_HEIGHT
        );
        println!();
        println!("Controls:");
        println!("  - Mouse wheel: scroll body vertically and horizontally");
        println!("  - Click: select row");
        println!("  - Drag separator: resize column");
        println!("  - Double-click separator: auto-size column");
        println!();
        println!("Verification checklist:");
        println!("  [ ] 5 columns visible (total > window width)");
        println!("  [ ] Horizontal scrollbar appears");
        println!("  [ ] Scroll horizontally: header and body move in lockstep");
        println!("  [ ] Hover separator while scrolled: correct separator highlights");
        println!("  [ ] Drag separator while scrolled: correct column resizes");
        println!("  [ ] Double-click separator while scrolled: auto-size works");
        println!();
        println!("Close window to exit.");
        println!("=================================================");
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
        AppConfig::new("ListView Multi-Column Demo").with_size(WINDOW_WIDTH, WINDOW_HEIGHT),
    );
    app.run(ListViewDemoScreen::new());
}
