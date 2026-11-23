// FlowGrid Stress Test - 100 Buttons in a responsive grid
// Tests FlowGrid wrapping behavior as window width changes
// SPEC-HAL-018: Migrated to App + Screen pattern

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::appearance::ButtonMaterialPolicy;
use halcyon::core::paint::Color;
use halcyon::core::theme::Theme;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::replace_widget;

const NUM_BUTTONS: usize = 100;
const MIN_BUTTON_WIDTH: f32 = 100.0;
const GUTTER: f32 = 6.0;
// Button height now comes from theme geometry (Compact: 24px, Regular: 28px)

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    // Print theme geometry instrumentation for density verification
    let theme = Theme::default();
    println!("=== FlowGrid Stress Test - Density Verification ===");
    println!("Density mode:        {:?}", theme.density);
    println!("Button height token: {:.1}px", theme.geometry.button.height);
    println!(
        "Button padding_x:    {:.1}px",
        theme.geometry.button.padding_x
    );
    println!(
        "Button padding_y:    {:.1}px",
        theme.geometry.button.padding_y
    );
    println!("Button radius:       {:.1}px", theme.geometry.button.radius);
    println!("Typography font:     {:.1}px", theme.typography.font_size);
    println!("Typography line_h:   {:.1}px", theme.typography.line_height);
    println!(
        "Baseline offset:     {:.1}px (optical)",
        theme.typography.baseline_offset
    );
    println!("---");
    println!(
        "{} buttons, min width {}px, gutter {}px",
        NUM_BUTTONS, MIN_BUTTON_WIDTH, GUTTER
    );
    println!("Resize window to see buttons reflow");
    println!("===================================================");

    let mut config = AppConfig::new("FlowGrid Stress Test - 100 Buttons").with_size(400.0, 400.0);
    config.theme.button_material_policy = ButtonMaterialPolicy::SdfV3;
    let app = App::new(config);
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
        // INV-SCROLL-TIGHT-CONSTRAINTS (SPEC-HAL-088 Section 15):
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
        // No Container wrapper, no explicit padding/size - uses theme defaults
        for button_num in 1..=NUM_BUTTONS {
            // Create button placeholder
            let button = tree.add_child(flow_grid, Box::new(Button::new(NodeId(0))), None, 0);

            // Create label for button text (uses theme.typography.font_size by default)
            let label = tree.add_child(
                button,
                Box::new(Label::new(&format!("Button {}", button_num)).with_color(Color::WHITE)),
                None,
                0,
            );

            // Update button with correct child (uses theme.geometry.button.padding_* by default)
            replace_widget!(
                tree,
                button,
                Button::new(label).on_click(move || {
                    println!("CLICK: Button {}", button_num);
                })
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
