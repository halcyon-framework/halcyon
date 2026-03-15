// RFC-HAL-273: TimePicker Demo
// Demonstrates TimePickerField with 24h and 12h display modes.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::widgets::time_picker::{TimeDisplayMode, TimeValue};
use halcyon::widgets::time_picker_field::TimePickerField;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== TimePicker Demo ===");
    println!("Features:");
    println!("  - Click field to open time picker popup");
    println!("  - Up/Down adjusts focused column value with wrapping");
    println!("  - Left/Right navigates between columns");
    println!("  - Enter commits and closes popup");
    println!("  - Escape closes popup without committing");
    println!("  - Scroll wheel adjusts column under cursor");
    println!("  - Digit typing for direct entry (e.g., 1 then 4 sets hour to 14)");
    println!("========================\n");

    let app = App::new(AppConfig::new("TimePicker Demo").with_size(500.0, 300.0));
    app.run(TimePickerDemoScreen::new());
}

struct TimePickerDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl TimePickerDemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for TimePickerDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(12.0)));

        // Top padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(40.0)), None, 0);

        // 24h mode field
        let row_24h = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(12.0)), None, 1);
        cx.tree
            .add_child(row_24h, Box::new(FixedSpacer::horizontal(20.0)), None, 0);
        cx.tree
            .add_child(row_24h, Box::new(Label::new("Time (24h):")), None, 1);
        cx.tree.add_child(
            row_24h,
            Box::new(TimePickerField::new(TimeValue::new(14, 30)).with_window_height(300.0)),
            None,
            2,
        );

        // 12h mode field
        let row_12h = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(12.0)), None, 2);
        cx.tree
            .add_child(row_12h, Box::new(FixedSpacer::horizontal(20.0)), None, 0);
        cx.tree
            .add_child(row_12h, Box::new(Label::new("Time (12h):")), None, 1);
        cx.tree.add_child(
            row_12h,
            Box::new(
                TimePickerField::new(TimeValue::new(9, 15))
                    .with_display_mode(TimeDisplayMode::H12)
                    .with_window_height(300.0),
            ),
            None,
            2,
        );

        // Help text
        let help_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(0.0)), None, 3);
        cx.tree
            .add_child(help_row, Box::new(FixedSpacer::horizontal(20.0)), None, 0);
        cx.tree.add_child(
            help_row,
            Box::new(Label::new("Click a field to open the time picker")),
            None,
            1,
        );

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            if matches!(key_code, KeyCode::Escape) {
                // ESC ignored per demo law
                return false;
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
