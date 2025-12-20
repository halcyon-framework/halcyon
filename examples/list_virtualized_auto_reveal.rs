// RFC-HAL-114: Virtualized List with Auto-Reveal Demo
// Demonstrates all RFC-HAL-114 stages: virtualization, scroll-driven visible range, focus auto-reveal.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::widgets::list::List;
use halcyon::widgets::list_item::ListItem;
use halcyon::widgets::list_state::SelectionMode;
use halcyon::widgets::scroll_area::ScrollArea;

const ITEM_COUNT: usize = 10_000;
const ITEM_HEIGHT: f32 = 20.0; // Compact desktop-style row height (not web bloat)
const VIEWPORT_HEIGHT: f32 = 400.0;
const VIEWPORT_WIDTH: f32 = 300.0;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== RFC-HAL-114: Virtualized List Demo ===");
    println!("Items: {}", ITEM_COUNT);
    println!("Viewport: {}x{}", VIEWPORT_WIDTH, VIEWPORT_HEIGHT);
    println!("Widget pool: {} items", pool_size());
    println!();
    println!("Controls:");
    println!("  Mouse wheel    - Scroll (items recycle)");
    println!("  Click item     - Focus + select");
    println!("  Up/Down        - Navigate");
    println!("  Home           - Jump to first item");
    println!("  End            - Jump to last item");
    println!("  Escape         - Exit");
    println!();
    println!("Watch console for:");
    println!("  [SCROLL REQUEST] - Focus auto-reveal triggered");
    println!("  [SELECTION]      - Selection changed");
    println!("==========================================\n");

    let app = App::new(AppConfig::new("RFC-HAL-114 Demo").with_size(500.0, 600.0));
    app.run(VirtualizedListScreen::new());
}

fn pool_size() -> usize {
    (VIEWPORT_HEIGHT / ITEM_HEIGHT).ceil() as usize + 2
}

struct VirtualizedListScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl VirtualizedListScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for VirtualizedListScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(16.0)));

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 0);

        cx.tree.add_child(
            root,
            Box::new(Label::new("RFC-HAL-114: Virtualized List (10,000 items)")),
            None,
            1,
        );

        let content_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(0.0)), None, 2);
        cx.tree.set_flex(content_row, FlexParams::flexible(1.0));

        cx.tree.add_child(
            content_row,
            Box::new(FixedSpacer::horizontal(24.0)),
            None,
            0,
        );

        let pool = pool_size();

        let mut list = List::new(SelectionMode::Single);
        list.set_item_count(ITEM_COUNT);
        list.set_item_height(ITEM_HEIGHT);
        list.set_viewport_height(VIEWPORT_HEIGHT);
        list.set_visible_range(0..pool.min(ITEM_COUNT));

        list.set_on_scroll_request(|scroll_y| {
            println!("[SCROLL REQUEST] scroll_y={:.1}", scroll_y);
        });

        list.set_on_selection_changed(|selection| {
            if !selection.is_empty() {
                println!("[SELECTION] {:?}", selection);
            }
        });

        let list_node = cx.tree.add_child(content_row, Box::new(list), None, 99);

        // Add ListItems as children of List, Labels as children of ListItems.
        // Tree structure: List -> ListItem -> Label
        for i in 0..pool {
            let list_item = ListItem::new(i);
            let list_item_node = cx
                .tree
                .add_child(list_node, Box::new(list_item), None, i as i16);

            let label = Label::new(&format!("Item {}", i));
            cx.tree.add_child(list_item_node, Box::new(label), None, 0);
        }

        // ScrollArea must know full content size for scrolling (item_count * item_height)
        let content_height = ITEM_COUNT as f32 * ITEM_HEIGHT;
        let scroll_area = ScrollArea::new(list_node)
            .with_viewport_size(VIEWPORT_WIDTH, VIEWPORT_HEIGHT)
            .with_content_size(VIEWPORT_WIDTH, content_height);
        cx.tree
            .add_child(content_row, Box::new(scroll_area), None, 1);

        cx.tree.add_child(
            content_row,
            Box::new(FixedSpacer::horizontal(24.0)),
            None,
            2,
        );

        cx.tree.add_child(
            root,
            Box::new(Label::new("Up/Down/Home/End to navigate | Escape to exit")),
            None,
            3,
        );

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 4);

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

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
