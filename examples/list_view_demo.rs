// RFC-HAL-118B: ListView Columnar Projection Demo
//
// Demonstrates ListView widget with:
// - Fixed header band with column titles
// - Fixed footer band with totals/summary
// - 3 columns with fixed widths
// - 200 items for virtualization exercise
// - Selection semantics unchanged from List (shift-click, shift-drag)
//
// INV-LISTVIEW-SEL-1: Selection state is owned by List.
// INV-LISTVIEW-SCROLL-1: Scroll state is owned by List.
// INV-HEADER-INERT-1: Header does not affect selection.
// INV-FOOTER-INERT-1: Footer does not affect selection.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::{Alignment, FlexParams};
use halcyon::core::math::{Point, RectF};
use halcyon::core::scene::Color;
use halcyon::core::widget::Widget;
use halcyon::widgets::fixed_spacer::FixedSpacer;
use halcyon::widgets::flex::Flex;
use halcyon::widgets::label::Label;
use halcyon::widgets::list::{List, SlotFactory, demo::VirtualizedSlot};
use halcyon::widgets::list_state::{SelectionInteractionModel, SelectionMode};
use halcyon::widgets::list_view::{ColumnId, ListView, ListViewColumn};
use halcyon::widgets::scroll_area::ScrollArea;
// RFC-HAL-118B Section 5.4: ListView's child MUST be a ScrollArea containing the List.
// The ScrollArea is the sole scroll authority (INV-SCROLL-AUTH-1).
// Structure: ListView -> ScrollArea -> List
// Header/footer are painted by ListView and remain fixed; body scrolls via ScrollArea.
use std::rc::Rc;

const ITEM_HEIGHT: f32 = 32.0;
const ITEM_COUNT: usize = 1000;
const HEADER_HEIGHT: f32 = 36.0;
const FOOTER_HEIGHT: f32 = 32.0;
const INITIAL_WIDTH: f32 = 600.0;
const INITIAL_HEIGHT: f32 = 500.0;

// Column widths
const COL_ID_WIDTH: f32 = 80.0;
const COL_NAME_WIDTH: f32 = 280.0;
const COL_VALUE_WIDTH: f32 = 120.0;

// Colors
const HEADER_TEXT: Color = Color::new(0.9, 0.9, 0.9, 1.0);
const FOOTER_TEXT: Color = Color::new(0.7, 0.8, 0.7, 1.0);

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== RFC-HAL-118B ListView Demo ===");
    println!();
    println!("Features demonstrated:");
    println!("  - Fixed header band with column titles");
    println!("  - Fixed footer band with totals");
    println!("  - 3 columns (ID, Name, Value)");
    println!("  - {} items with virtualization", ITEM_COUNT);
    println!();
    println!("Selection (unchanged from List):");
    println!("  - Click: Select single item");
    println!("  - Shift+Click: Extend range selection");
    println!("  - Shift+Drag: Drag range selection");
    println!("  - Ctrl+Click: Toggle individual items");
    println!("  - ESC: Clear selection");
    println!();
    println!("Header/Footer are inert (clicking does nothing)");
    println!("========================================");

    let app = App::new(AppConfig::new("ListView Demo").with_size(INITIAL_WIDTH, INITIAL_HEIGHT));
    app.run(ListViewDemo::new());
}

struct ListViewDemo {
    built: bool,
    placeholder: Label,
}

impl ListViewDemo {
    fn new() -> Self {
        Self {
            built: false,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for ListViewDemo {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;

        // Root column layout
        let root = cx.mount_child(Box::new(
            Flex::column()
                .with_spacing(8.0)
                .with_align_items(Alignment::Stretch),
        ));

        // Title
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(8.0)), None, 0);
        cx.tree.add_child(
            root,
            Box::new(Label::new("RFC-HAL-118B: ListView Columnar Demo")),
            None,
            1,
        );
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(4.0)), None, 2);

        // Create ListView with columns
        let columns = vec![
            ListViewColumn::new(
                ColumnId::new(1),
                COL_ID_WIDTH,
                Box::new(|_row, _col, _rect, _cx| {
                    // Body cell rendering is DEFERRED per RFC instruction.
                    // List handles its own row rendering via VirtualizedSlot.
                }),
            )
            .with_header_renderer(Box::new(move |_col_id, rect, cx| {
                render_header_cell(cx, rect, "ID");
            }))
            .with_footer_renderer(Box::new(move |_col_id, rect, cx| {
                render_footer_cell(cx, rect, "Count:");
            })),
            ListViewColumn::new(
                ColumnId::new(2),
                COL_NAME_WIDTH,
                Box::new(|_row, _col, _rect, _cx| {}),
            )
            .with_header_renderer(Box::new(move |_col_id, rect, cx| {
                render_header_cell(cx, rect, "Name");
            }))
            .with_footer_renderer(Box::new(move |_col_id, rect, cx| {
                render_footer_cell(cx, rect, "");
            })),
            ListViewColumn::new(
                ColumnId::new(3),
                COL_VALUE_WIDTH,
                Box::new(|_row, _col, _rect, _cx| {}),
            )
            .with_header_renderer(Box::new(move |_col_id, rect, cx| {
                render_header_cell(cx, rect, "Value");
            }))
            .with_footer_renderer(Box::new(move |_col_id, rect, cx| {
                // Show total: sum of all item values (fake calculation)
                let total = (0..ITEM_COUNT).map(|i| i * 10).sum::<usize>();
                render_footer_cell(cx, rect, &format!("{}", total));
            })),
        ];

        let mut list_view = ListView::new(columns);
        list_view.set_header_height(HEADER_HEIGHT);
        list_view.set_footer_height(FOOTER_HEIGHT);

        // RFC-HAL-118B Section 5.4: ListView's child MUST be a ScrollArea containing the List.
        // INV-SCROLL-AUTH-1: ScrollArea is the sole scroll authority for the body region.
        let list_view_id = cx.tree.add_child(root, Box::new(list_view), None, 3);
        cx.tree.set_flex(list_view_id, FlexParams::flexible(1.0));

        // Create List widget first (so we can set content_size correctly)
        // INV-LISTVIEW-SEL-DEFAULT-1: ListView requires transactional multi-selection.
        let mut list = List::new(SelectionMode::Multi)
            .on_selection_changed(|selection| {
                println!("[SELECTION] Changed: {:?}", selection);
            })
            .on_activate(|index| {
                println!("[ACTIVATE] Item {} activated", index);
            });
        list.set_interaction_model(SelectionInteractionModel::Transactional);

        list.set_item_count(ITEM_COUNT);
        list.set_item_height(ITEM_HEIGHT);

        // Slot factory for virtualized rows
        let slot_factory: SlotFactory =
            Rc::new(|slot_idx, height| Box::new(VirtualizedSlot::new(slot_idx, height)));
        list.set_slot_factory(slot_factory);

        // Create ScrollArea with explicit content_size (matches working demos pattern)
        // ScrollArea::new(placeholder).with_content_size() then update content after List added
        let scroll_area = ScrollArea::new(halcyon::core::widget_tree::NodeId(0))
            .with_content_size(INITIAL_WIDTH, ITEM_COUNT as f32 * ITEM_HEIGHT);
        let scroll_area_id = cx
            .tree
            .add_child(list_view_id, Box::new(scroll_area), None, 0);

        // Add List as child of ScrollArea
        let list_id = cx.tree.add_child(scroll_area_id, Box::new(list), None, 0);

        // Update ScrollArea content reference (critical for proper scroll behavior)
        if let Some(node) = cx.tree.node_mut(scroll_area_id) {
            if let Some(scroll_area) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                scroll_area.content = list_id;
            }
        }

        // Set List's node_id for dynamic slot creation
        if let Some(node) = cx.tree.node_mut(list_id) {
            if let Some(list) = node.widget.as_any_mut().downcast_mut::<List>() {
                list.set_node_id(list_id);
            }
        }

        // Instructions
        cx.tree.add_child(
            root,
            Box::new(Label::new(
                "Click/Shift+Click/Shift+Drag to select | ESC clears | Header/Footer are inert",
            )),
            None,
            4,
        );
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(8.0)), None, 5);

        tracing::info!("Built: ListView with {} columns, {} items", 3, ITEM_COUNT);

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        // RFC-HAL-135: ESC handled by List
        false
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {}

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

/// Render a header cell with centered text
fn render_header_cell(cx: &mut halcyon::core::widget::PaintContext, rect: RectF, text: &str) {
    let text_x = rect.x + 8.0;
    let text_y = rect.y + (rect.height / 2.0) + 4.0;

    cx.scene.push_text(
        Point::new(text_x, text_y),
        text.to_string(),
        14.0,
        HEADER_TEXT,
        1,
    );
}

/// Render a footer cell with left-aligned text
fn render_footer_cell(cx: &mut halcyon::core::widget::PaintContext, rect: RectF, text: &str) {
    if text.is_empty() {
        return;
    }

    let text_x = rect.x + 8.0;
    let text_y = rect.y + (rect.height / 2.0) + 4.0;

    cx.scene.push_text(
        Point::new(text_x, text_y),
        text.to_string(),
        12.0,
        FOOTER_TEXT,
        1,
    );
}
