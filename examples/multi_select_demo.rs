// RFC-HAL-276: MultiSelect Demo
// Demonstrates MultiSelect with Full, CountBadge, and ToggleOnly modes.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::widgets::multi_select::{
    MultiSelect, MultiSelectDisplayMode, MultiSelectItem, MultiSelectPolicy,
};

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== MultiSelect Demo ===");
    println!("Click to open popup. Space toggles. Enter commits.");
    println!("========================\n");

    let app = App::new(AppConfig::new("MultiSelect Demo").with_size(500.0, 400.0));
    app.run(MultiSelectDemoScreen::new());
}

fn language_items() -> Vec<MultiSelectItem> {
    let names = [
        "Rust",
        "Python",
        "TypeScript",
        "Go",
        "Java",
        "C++",
        "C#",
        "Kotlin",
        "Swift",
        "Ruby",
        "Scala",
        "Haskell",
        "Elixir",
    ];
    names
        .iter()
        .enumerate()
        .map(|(i, name)| MultiSelectItem {
            id: i as u64 + 1,
            label: name.to_string(),
            group: None,
            enabled: true,
        })
        .collect()
}

fn priority_items() -> Vec<MultiSelectItem> {
    let names = ["Low", "Medium", "High", "Critical", "Blocker"];
    names
        .iter()
        .enumerate()
        .map(|(i, name)| MultiSelectItem {
            id: 100 + i as u64,
            label: name.to_string(),
            group: None,
            enabled: true,
        })
        .collect()
}

struct MultiSelectDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl MultiSelectDemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for MultiSelectDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(16.0)));

        // Top padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(20.0)), None, 0);

        // 1. Full policy — Chips mode
        let row1 = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(12.0)), None, 1);
        cx.tree
            .add_child(row1, Box::new(FixedSpacer::horizontal(20.0)), None, 0);
        cx.tree
            .add_child(row1, Box::new(Label::new("Languages:")), None, 1);
        cx.tree.add_child(
            row1,
            Box::new(
                MultiSelect::new()
                    .with_items(language_items())
                    .with_selection(&[1, 3, 5])
                    .with_placeholder("Select languages...")
                    .on_change(|ids| {
                        tracing::info!("Languages changed: {:?}", ids);
                    }),
            ),
            None,
            2,
        );

        // 2. Count badge mode
        let row2 = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(12.0)), None, 2);
        cx.tree
            .add_child(row2, Box::new(FixedSpacer::horizontal(20.0)), None, 0);
        cx.tree
            .add_child(row2, Box::new(Label::new("Count badge:")), None, 1);
        cx.tree.add_child(
            row2,
            Box::new(
                MultiSelect::new()
                    .with_items(language_items())
                    .with_selection(&[2, 4, 6, 8])
                    .with_display_mode(MultiSelectDisplayMode::CountBadge)
                    .with_placeholder("Select languages..."),
            ),
            None,
            2,
        );

        // 3. ToggleOnly policy
        let row3 = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(12.0)), None, 3);
        cx.tree
            .add_child(row3, Box::new(FixedSpacer::horizontal(20.0)), None, 0);
        cx.tree
            .add_child(row3, Box::new(Label::new("Priority:")), None, 1);
        cx.tree.add_child(
            row3,
            Box::new(
                MultiSelect::new()
                    .with_items(priority_items())
                    .with_policy(MultiSelectPolicy::ToggleOnly)
                    .with_placeholder("Select priority..."),
            ),
            None,
            2,
        );

        // Help text
        let help_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(0.0)), None, 4);
        cx.tree
            .add_child(help_row, Box::new(FixedSpacer::horizontal(20.0)), None, 0);
        cx.tree.add_child(
            help_row,
            Box::new(Label::new(
                "Click to open popup. Space toggles. Enter commits.",
            )),
            None,
            1,
        );

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            if matches!(key_code, KeyCode::Escape) {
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
