// SPEC-HAL-318: Tower embedded in a Halcyon app.
//
// The app starts with Tower auto-spawned. Start LM Studio first.
//
// Usage:
//   1. Start LM Studio with a model loaded
//   2. cargo run --example tower_embedded_demo

use halcyon::agent::TowerConfig;
use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;

fn main() {
    println!("=== Tower Embedded Demo (SPEC-HAL-318) ===");
    println!("Tower + LM Studio drive this UI automatically.");

    let app = App::new(
        AppConfig::new("Tower Demo")
            .with_size(600.0, 400.0)
            .with_tower(TowerConfig {
                control_port: Some(9318),
                ..TowerConfig::default()
            }),
    );
    app.run(DemoScreen::new());
}

struct DemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl DemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for DemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(
            Flex::column()
                .with_spacing(8.0)
                .with_background(cx.app.theme.colors.surfaces.level1),
        ));

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 0);
        cx.tree.add_child(
            root,
            Box::new(Label::new("Tower is driving this UI:")),
            None,
            1,
        );
        cx.tree.add_child(
            root,
            Box::new(TextField::new().with_placeholder("Field 1")),
            None,
            2,
        );
        cx.tree.add_child(
            root,
            Box::new(TextField::new().with_placeholder("Field 2")),
            None,
            3,
        );
        cx.tree.add_child(
            root,
            Box::new(TextField::new().with_placeholder("Field 3")),
            None,
            4,
        );

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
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
