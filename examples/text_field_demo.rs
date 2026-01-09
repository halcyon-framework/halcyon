// RFC-HAL-101 Stage-4: TextField Demo
// Validates: proper caret timing via EngineTicker, vertical alignment
// NO selection, NO editing
// RFC-HAL-018: Migrated to App + Screen pattern

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::widget::Widget;
use halcyon::prelude::*;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== TextField Stage-4 Demo ===");
    println!("Click the TextField to focus it (caret visible, blinking)");
    println!("Caret blink driven by EngineTicker, not Instant in paint");
    println!("Press Escape to exit");
    println!("==============================\n");

    let app = App::new(AppConfig::new("TextField Demo").with_size(600.0, 200.0));
    app.run(TextFieldDemoScreen::new());
}

struct TextFieldDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl TextFieldDemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for TextFieldDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Root: vertical Flex column with padding
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(16.0)));

        // Top spacer for vertical centering
        let spacer1 = cx
            .tree
            .add_child(root, Box::new(FlexSpacer::new()), None, 0);
        cx.tree.set_flex(spacer1, FlexParams::flexible(1.0));

        // Create a row to hold the text field with horizontal margins
        let row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(0.0)), None, 1);

        // Left margin
        cx.tree
            .add_child(row, Box::new(FixedSpacer::horizontal(32.0)), None, 0);

        // TextField with initial text
        cx.tree.add_child(
            row,
            Box::new(
                TextField::new()
                    .with_text("Click here and select some text")
                    .with_placeholder("Enter text..."),
            ),
            None,
            1,
        );

        // Right margin
        cx.tree
            .add_child(row, Box::new(FixedSpacer::horizontal(32.0)), None, 2);

        // Bottom spacer for vertical centering
        let spacer2 = cx
            .tree
            .add_child(root, Box::new(FlexSpacer::new()), None, 2);
        cx.tree.set_flex(spacer2, FlexParams::flexible(1.0));

        // Info label at bottom
        cx.tree.add_child(
            root,
            Box::new(Label::new(
                "Stage-4: Caret via EngineTicker | Escape to exit",
            )),
            None,
            3,
        );

        // Bottom padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 4);

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        // Exit on Escape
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
