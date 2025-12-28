// FlowGrid Stress Test - 100 Buttons in a responsive grid
// Tests FlowGrid wrapping behavior as window width changes
// RFC-HAL-018: Migrated to App + Screen pattern

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::scene::Color;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::replace_widget;

const NUM_BUTTONS: usize = 100;
const MIN_BUTTON_WIDTH: f32 = 120.0;
const GUTTER: f32 = 8.0;
const BUTTON_HEIGHT: f32 = 50.0;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== FlowGrid Stress Test ===");
    println!(
        "{} buttons with min width {}px",
        NUM_BUTTONS, MIN_BUTTON_WIDTH
    );
    println!("Window: 800x600");
    println!("Resize window to see buttons reflow into different column counts");
    println!("Hover over buttons to see RFC-HAL-021 smooth hover animations");
    println!("==============================");

    let app =
        App::new(AppConfig::new("FlowGrid Stress Test - 100 Buttons").with_size(800.0, 600.0));
    app.run(FlowGridStressScreen::new());
}

struct FlowGridStressScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl FlowGridStressScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: false,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for FlowGridStressScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // INV-SCROLL-TIGHT-CONSTRAINTS (RFC-HAL-088 Section 15):
        // ScrollArea MUST be wrapped in Flex to receive tight constraints.
        // Without this, ScrollArea only gets loose constraints (min=0, max=inf),
        // never hits final-pass, and max_scroll stays 0 → scrolling breaks.
        let root = cx.mount_child(Box::new(Flex::column()));
        let tree = &mut cx.tree;
        tree.set_flex(root, FlexParams::flexible(1.0));

        // ScrollArea inside Flex - gets tight constraints on Flex's allocation pass
        let scroll_area = tree.add_child(root, Box::new(ScrollArea::new(NodeId(0))), None, 0);
        tree.set_flex(scroll_area, FlexParams::flexible(1.0));

        // Create FlowGrid as the scrollable content
        let flow_grid = tree.add_child(
            scroll_area,
            Box::new(FlowGrid::new(MIN_BUTTON_WIDTH).with_spacing(GUTTER)),
            None,
            0,
        );

        // Create buttons directly in the FlowGrid
        for button_num in 1..=NUM_BUTTONS {
            // Create container to hold button with fixed height
            let container =
                tree.add_child(flow_grid, Box::new(Container::new(NodeId(0), 0.0)), None, 0);

            // Create button with label child
            let button = tree.add_child(
                container,
                Box::new(Button::new(NodeId(0)).with_padding(8.0)),
                None,
                0,
            );

            // Create label for button text
            let label = tree.add_child(
                button,
                Box::new(
                    Label::new(&format!("Button {}", button_num))
                        .with_size(14.0)
                        .with_color(Color::WHITE),
                ),
                None,
                0,
            );

            // Update button with correct child
            replace_widget!(
                tree,
                button,
                Button::new(label).with_padding(8.0).on_click(move || {
                    println!("CLICK: Button {}", button_num);
                })
            );

            // Update container with button and fixed height
            replace_widget!(
                tree,
                container,
                Container::new(button, 0.0).with_height(BUTTON_HEIGHT)
            );
        }

        // Update scroll_area with correct content NodeId
        replace_widget!(tree, scroll_area, ScrollArea::new(flow_grid));

        // Return placeholder - the actual UI is mounted in the tree via mount_child
        &mut self.placeholder
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {
        // Don't set needs_rebuild here - it's already true from ScreenEntry creation
    }

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
