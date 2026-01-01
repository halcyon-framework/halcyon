//! Canonical ListView Visual Demo
//!
//! This is the canonical visual proof that ListView exists as a real widget:
//!
//! # What This Demo Proves
//!
//! 1. **Header shows column labels** — text rendered at column x positions
//! 2. **Footer is real** — stays fixed at bottom, never scrolls
//! 3. **Body scrolls independently** — only content region scrolls vertically
//! 4. **Column alignment is preserved** — header/body/footer share column geometry
//! 5. **Horizontal scroll affects all regions uniformly**
//!
//! # Visual Elements
//!
//! - Header: blue background (#304060) with column header text
//! - Body: dark gray rows (via List + VirtualizedSlot)
//! - Footer: green background (#304030)
//! - Column separators visible in header/footer
//!
//! # How to Verify
//!
//! 1. Scroll vertically — only body moves
//! 2. Observe header labels at column positions
//! 3. Note separators align across header/footer
//!
//! # This Demo Does NOT Cover
//!
//! - Column resize
//! - Column reorder
//! - Column structure changes (Insert/Remove/Move)
//!
//! For structure-change demos, see the console-only demos.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::scene::Color;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::NodeId;
use halcyon::widgets::label::Label;
use halcyon::widgets::list::{List, SlotFactory, demo::VirtualizedSlot};
use halcyon::widgets::list_state::SelectionMode;
use halcyon::widgets::list_view::{
    ColumnDef, ListView, ListViewContentContainer, ListViewFooterContainer, ListViewHeaderContainer,
};
use halcyon::widgets::scroll_area::ScrollArea;
use std::rc::Rc;

const HEADER_HEIGHT: f32 = 40.0;
const FOOTER_HEIGHT: f32 = 32.0;
const ITEM_HEIGHT: f32 = 28.0;
const ITEM_COUNT: usize = 200;
const INITIAL_WIDTH: f32 = 800.0;
const INITIAL_HEIGHT: f32 = 600.0;

// Non-zero h-scroll to demonstrate column alignment across header/body/footer
const H_SCROLL_OFFSET: f32 = 80.0;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== Canonical ListView Visual Demo ===");
    println!();
    println!("What to verify:");
    println!("  1. Header shows column labels: Name, Status, Description, Timestamp");
    println!("  2. Header (blue) stays fixed during vertical scroll");
    println!("  3. Footer (green) stays fixed at bottom");
    println!("  4. Body rows scroll independently");
    println!("  5. Column separators align across header/footer");
    println!();
    println!(
        "H-scroll offset: {}px (columns shifted left)",
        H_SCROLL_OFFSET
    );
    println!("==========================================");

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

        // Column definitions: 4 columns with header labels
        let columns = vec![
            ColumnDef::new(1, 120.0, "Name"),
            ColumnDef::new(2, 80.0, "Status"),
            ColumnDef::new(3, 200.0, "Description"),
            ColumnDef::new(4, 150.0, "Timestamp"),
        ];

        // =====================================================================
        // Widget tree structure:
        //
        // ListView (root)
        // ├── ListViewHeaderContainer [slot 0]
        // ├── ListViewContentContainer [slot 1]
        // │   └── ScrollArea
        // │       └── List
        // └── ListViewFooterContainer [slot 2]
        //
        // Deferred wiring pattern:
        //   1. Create widgets with placeholders
        //   2. Mount to tree (get NodeIds)
        //   3. Wire NodeIds via wire_* methods
        //   4. Sealing happens automatically on first layout
        // =====================================================================

        // --- 1. Create ListView (placeholder wiring, will be wired after mount) ---
        let mut list_view = ListView::new(HEADER_HEIGHT, FOOTER_HEIGHT);
        list_view.set_columns(columns);
        list_view.set_h_scroll_offset(H_SCROLL_OFFSET);

        let list_view_id = cx.mount_child(Box::new(list_view));

        // --- 2. Create and mount header container ---
        let header = ListViewHeaderContainer::new(HEADER_HEIGHT)
            .with_background(Color::rgba(0.19, 0.25, 0.38, 1.0)) // #304060
            .with_separator_color(Color::rgba(0.5, 0.5, 0.6, 0.8));
        let header_id = cx.tree.add_child(list_view_id, Box::new(header), None, 0);

        // --- 3. Create content container (placeholder wiring) ---
        let content = ListViewContentContainer::new();
        let content_id = cx.tree.add_child(list_view_id, Box::new(content), None, 1);

        // --- 4. Create ScrollArea (RFC-HAL-154: unwired, content wired after mount) ---
        let total_content_height = ITEM_COUNT as f32 * ITEM_HEIGHT;
        // RFC-HAL-154: Use new_unwired() for deferred wiring pattern
        let scroll_area =
            ScrollArea::new_unwired().with_content_size(INITIAL_WIDTH, total_content_height);
        let scroll_area_id = cx
            .tree
            .add_child(content_id, Box::new(scroll_area), None, 0);

        // --- 5. Create and mount List inside ScrollArea ---
        let mut list = List::new(SelectionMode::Multi);
        list.set_item_count(ITEM_COUNT);
        list.set_item_height(ITEM_HEIGHT);

        let slot_factory: SlotFactory =
            Rc::new(|slot_idx, height| Box::new(VirtualizedSlot::new(slot_idx, height)));
        list.set_slot_factory(slot_factory);

        let list_id = cx.tree.add_child(scroll_area_id, Box::new(list), None, 0);

        // --- 6. Create and mount footer container ---
        let footer = ListViewFooterContainer::new(FOOTER_HEIGHT)
            .with_background(Color::rgba(0.19, 0.25, 0.19, 1.0)) // #304030
            .with_separator_color(Color::rgba(0.5, 0.6, 0.5, 0.8));
        let footer_id = cx.tree.add_child(list_view_id, Box::new(footer), None, 2);

        // --- 7. Wire up all the NodeId references (deferred wiring phase) ---
        // RFC-HAL-154: Deferred wiring phase — NodeIds exist, layout not started

        if let Some(node) = cx.tree.node_mut(scroll_area_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(list_id);
            }
        }

        // RFC-HAL-154: Wire List.node_id for dynamic slot creation
        if let Some(node) = cx.tree.node_mut(list_id) {
            if let Some(l) = node.widget.as_any_mut().downcast_mut::<List>() {
                l.wire_self_node_id(list_id);
            }
        }

        // Wire ContentContainer.scroll_area
        if let Some(node) = cx.tree.node_mut(content_id) {
            if let Some(cc) = node
                .widget
                .as_any_mut()
                .downcast_mut::<ListViewContentContainer>()
            {
                cc.wire_scroll_area(scroll_area_id);
            }
        }

        // Wire ListView header/content/footer references
        if let Some(node) = cx.tree.node_mut(list_view_id) {
            if let Some(lv) = node.widget.as_any_mut().downcast_mut::<ListView>() {
                lv.wire_header(header_id);
                lv.wire_content(content_id);
                lv.wire_footer(footer_id);
            }
        }

        tracing::info!(
            "Built: ListView={:?}, header={:?}, content={:?}, footer={:?}, scroll={:?}, list={:?}",
            list_view_id,
            header_id,
            content_id,
            footer_id,
            scroll_area_id,
            list_id
        );

        &mut self.placeholder
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}
    fn mark_rebuild(&mut self) {}
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}
