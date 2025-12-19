// RFC-HAL-130/131: RadioButton Demo
// Demonstrates RadioGroup widget with selection callback.
// RFC-HAL-018: Uses App + Screen pattern

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::widgets::radio_group::RadioId;
use halcyon::widgets::radio_group_widget::{RadioGroup, RadioGroupId};
use std::cell::RefCell;
use std::rc::Rc;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== RadioButton Demo ===");
    println!("Features:");
    println!("  - Click radio button to select");
    println!("  - Tab to focus group, Up/Down to navigate");
    println!("  - Space/Enter to select when focused");
    println!("  - Only one selection per group");
    println!("  - Watch console for selection callbacks");
    println!("Press Escape to exit");
    println!("========================\n");

    let app = App::new(AppConfig::new("RadioButton Demo").with_size(400.0, 400.0));
    app.run(RadioButtonDemoScreen::new());
}

struct RadioButtonDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
    selection_count: Rc<RefCell<u32>>,
}

impl RadioButtonDemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
            selection_count: Rc::new(RefCell::new(0)),
        }
    }
}

impl Screen for RadioButtonDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Root: vertical Flex column
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(16.0)));

        // Top padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(24.0)), None, 0);

        // Title
        cx.tree
            .add_child(root, Box::new(Label::new("RadioButton Demo")), None, 1);

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(8.0)), None, 2);

        // Section: Color selection
        cx.tree
            .add_child(root, Box::new(Label::new("Select a color:")), None, 3);

        // RadioGroup row with margins
        let color_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(12.0)), None, 4);

        cx.tree
            .add_child(color_row, Box::new(FixedSpacer::horizontal(24.0)), None, 0);

        // RadioGroup with 3 members
        let selection_count = self.selection_count.clone();
        let color_group =
            RadioGroup::with_id(RadioGroupId(1), &[RadioId(1), RadioId(2), RadioId(3)])
                .on_selection_changed(move |group_id, selected| {
                    let mut count = selection_count.borrow_mut();
                    *count += 1;
                    let color_name = match selected {
                        Some(RadioId(1)) => "Red",
                        Some(RadioId(2)) => "Green",
                        Some(RadioId(3)) => "Blue",
                        _ => "None",
                    };
                    println!(
                        "[CALLBACK] Group {:?}: selected={} ({}), total_selections={}",
                        group_id,
                        color_name,
                        selected.map(|r| r.0).unwrap_or(0),
                        *count
                    );
                });
        cx.tree.add_child(color_row, Box::new(color_group), None, 1);

        // Labels for each radio
        let labels_col = cx.tree.add_child(
            color_row,
            Box::new(Flex::column().with_spacing(0.0)),
            None,
            2,
        );
        cx.tree
            .add_child(labels_col, Box::new(Label::new("Red")), None, 0);
        cx.tree
            .add_child(labels_col, Box::new(Label::new("Green")), None, 1);
        cx.tree
            .add_child(labels_col, Box::new(Label::new("Blue")), None, 2);

        cx.tree
            .add_child(color_row, Box::new(FixedSpacer::horizontal(24.0)), None, 3);

        // Spacer
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 5);

        // Section: Size selection (with initial selection)
        cx.tree
            .add_child(root, Box::new(Label::new("Select a size:")), None, 6);

        let size_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(12.0)), None, 7);

        cx.tree
            .add_child(size_row, Box::new(FixedSpacer::horizontal(24.0)), None, 0);

        let selection_count2 = self.selection_count.clone();
        let mut size_group =
            RadioGroup::with_id(RadioGroupId(2), &[RadioId(10), RadioId(20), RadioId(30)])
                .on_selection_changed(move |group_id, selected| {
                    let mut count = selection_count2.borrow_mut();
                    *count += 1;
                    let size_name = match selected {
                        Some(RadioId(10)) => "Small",
                        Some(RadioId(20)) => "Medium",
                        Some(RadioId(30)) => "Large",
                        _ => "None",
                    };
                    println!(
                        "[CALLBACK] Group {:?}: selected={} ({}), total_selections={}",
                        group_id,
                        size_name,
                        selected.map(|r| r.0).unwrap_or(0),
                        *count
                    );
                });
        // Set initial selection
        size_group.set_selected(Some(RadioId(20)));
        cx.tree.add_child(size_row, Box::new(size_group), None, 1);

        let labels_col2 = cx.tree.add_child(
            size_row,
            Box::new(Flex::column().with_spacing(0.0)),
            None,
            2,
        );
        cx.tree
            .add_child(labels_col2, Box::new(Label::new("Small")), None, 0);
        cx.tree.add_child(
            labels_col2,
            Box::new(Label::new("Medium (default)")),
            None,
            1,
        );
        cx.tree
            .add_child(labels_col2, Box::new(Label::new("Large")), None, 2);

        cx.tree
            .add_child(size_row, Box::new(FixedSpacer::horizontal(24.0)), None, 3);

        // Spacer
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 8);

        // Section: Disabled group
        cx.tree
            .add_child(root, Box::new(Label::new("Disabled group:")), None, 9);

        let disabled_row =
            cx.tree
                .add_child(root, Box::new(Flex::row().with_spacing(12.0)), None, 10);

        cx.tree.add_child(
            disabled_row,
            Box::new(FixedSpacer::horizontal(24.0)),
            None,
            0,
        );

        let mut disabled_group =
            RadioGroup::with_id(RadioGroupId(3), &[RadioId(100), RadioId(200)]);
        disabled_group.set_selected(Some(RadioId(100)));
        disabled_group.set_disabled(true);
        cx.tree
            .add_child(disabled_row, Box::new(disabled_group), None, 1);

        let labels_col3 = cx.tree.add_child(
            disabled_row,
            Box::new(Flex::column().with_spacing(0.0)),
            None,
            2,
        );
        cx.tree.add_child(
            labels_col3,
            Box::new(Label::new("Option A (locked)")),
            None,
            0,
        );
        cx.tree
            .add_child(labels_col3, Box::new(Label::new("Option B")), None, 1);

        cx.tree.add_child(
            disabled_row,
            Box::new(FixedSpacer::horizontal(24.0)),
            None,
            3,
        );

        // Spacer
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(24.0)), None, 11);

        // Help text
        cx.tree.add_child(
            root,
            Box::new(Label::new(
                "Click or Tab+Up/Down+Space to select | Escape to exit",
            )),
            None,
            12,
        );

        // Bottom padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 13);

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
