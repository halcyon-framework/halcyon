// RFC-HAL-111: Checkbox Demo
// Demonstrates Checkbox widget with toggle callback.
// RFC-HAL-018: Uses App + Screen pattern

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::widgets::checkbox::Checkbox;
use std::cell::RefCell;
use std::rc::Rc;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== Checkbox Demo ===");
    println!("Features:");
    println!("  - Click checkbox to toggle");
    println!("  - Tab to focus, Space/Enter to toggle when focused");
    println!("  - Watch console for toggle callbacks");
    println!("Press Escape to exit");
    println!("=====================\n");

    let app = App::new(AppConfig::new("Checkbox Demo").with_size(400.0, 300.0));
    app.run(CheckboxDemoScreen::new());
}

struct CheckboxDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
    toggle_count: Rc<RefCell<u32>>,
}

impl CheckboxDemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
            toggle_count: Rc::new(RefCell::new(0)),
        }
    }
}

impl Screen for CheckboxDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Root: vertical Flex column
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(16.0)));

        // Top padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(24.0)), None, 0);

        // Title
        cx.tree
            .add_child(root, Box::new(Label::new("Checkbox Demo")), None, 1);

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(8.0)), None, 2);

        // Content row with margins
        let content_row =
            cx.tree
                .add_child(root, Box::new(Flex::row().with_spacing(12.0)), None, 3);

        // Left margin
        cx.tree.add_child(
            content_row,
            Box::new(FixedSpacer::horizontal(24.0)),
            None,
            0,
        );

        // Checkbox with toggle callback
        let toggle_count = self.toggle_count.clone();
        let checkbox = Checkbox::new().on_toggle_changed(move |checked| {
            let mut count = toggle_count.borrow_mut();
            *count += 1;
            println!(
                "[CALLBACK] Checkbox toggled: checked={}, total_toggles={}",
                checked, *count
            );
        });
        cx.tree.add_child(content_row, Box::new(checkbox), None, 1);

        // Label next to checkbox
        cx.tree
            .add_child(content_row, Box::new(Label::new("Enable feature")), None, 2);

        // Right margin
        cx.tree.add_child(
            content_row,
            Box::new(FixedSpacer::horizontal(24.0)),
            None,
            3,
        );

        // Second checkbox row (initially checked)
        let content_row2 =
            cx.tree
                .add_child(root, Box::new(Flex::row().with_spacing(12.0)), None, 4);

        cx.tree.add_child(
            content_row2,
            Box::new(FixedSpacer::horizontal(24.0)),
            None,
            0,
        );

        let toggle_count2 = self.toggle_count.clone();
        let checkbox2 = Checkbox::checked(true).on_toggle_changed(move |checked| {
            let mut count = toggle_count2.borrow_mut();
            *count += 1;
            println!(
                "[CALLBACK] Checkbox 2 toggled: checked={}, total_toggles={}",
                checked, *count
            );
        });
        cx.tree
            .add_child(content_row2, Box::new(checkbox2), None, 1);

        cx.tree.add_child(
            content_row2,
            Box::new(Label::new("Auto-save (initially checked)")),
            None,
            2,
        );

        cx.tree.add_child(
            content_row2,
            Box::new(FixedSpacer::horizontal(24.0)),
            None,
            3,
        );

        // Third checkbox row (disabled)
        let content_row3 =
            cx.tree
                .add_child(root, Box::new(Flex::row().with_spacing(12.0)), None, 5);

        cx.tree.add_child(
            content_row3,
            Box::new(FixedSpacer::horizontal(24.0)),
            None,
            0,
        );

        let mut checkbox3 = Checkbox::checked(true);
        checkbox3.set_disabled(true);
        cx.tree
            .add_child(content_row3, Box::new(checkbox3), None, 1);

        cx.tree.add_child(
            content_row3,
            Box::new(Label::new("Locked option (disabled)")),
            None,
            2,
        );

        cx.tree.add_child(
            content_row3,
            Box::new(FixedSpacer::horizontal(24.0)),
            None,
            3,
        );

        // Spacer
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(24.0)), None, 6);

        // Help text
        cx.tree.add_child(
            root,
            Box::new(Label::new("Click or Tab+Space to toggle | Escape to exit")),
            None,
            7,
        );

        // Bottom padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 8);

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
