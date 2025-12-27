// RFC-HAL-021 Stage 5: Button Hover Animation Example
// Demonstrates hover animation using the capability injection pipeline.
// Single button, logs hover enter/leave, visual confirmation only.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::replace_widget;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== RFC-HAL-021 Stage 5: Button Hover Animation ===");
    println!("Move mouse over button to see smooth hover animation.");
    println!("Watch console for hover enter/leave logs.");
    println!("Press Escape to exit.");
    println!("===================================================\n");

    let app = App::new(AppConfig::new("Button Hover Animation").with_size(400.0, 300.0));
    app.run(ButtonHoverScreen::new());
}

struct ButtonHoverScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl ButtonHoverScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for ButtonHoverScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Root: centered column
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(16.0)));

        // Top spacer to push button toward center
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(100.0)), None, 0);

        // Centered row for button
        let center_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(0.0)), None, 1);

        // Left spacer
        cx.tree.add_child(
            center_row,
            Box::new(FixedSpacer::horizontal(120.0)),
            None,
            0,
        );

        // Button with label child
        let button_node =
            cx.tree
                .add_child(center_row, Box::new(Label::new("placeholder")), None, 1);
        let label_node = cx
            .tree
            .add_child(button_node, Box::new(Label::new("Hover Me")), None, 0);
        replace_widget!(
            cx.tree,
            button_node,
            Button::new(label_node).with_padding(16.0)
        );

        // Right spacer
        cx.tree.add_child(
            center_row,
            Box::new(FixedSpacer::horizontal(120.0)),
            None,
            2,
        );

        // Bottom spacer
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(100.0)), None, 2);

        // Help text
        cx.tree.add_child(
            root,
            Box::new(Label::new("Hover over button | Escape to exit")),
            None,
            3,
        );

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            if matches!(key_code, KeyCode::Escape) {
                println!("Escape pressed, exiting...");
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
