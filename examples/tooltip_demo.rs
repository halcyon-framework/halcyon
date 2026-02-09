// RFC-HAL-226: Tooltip Demo
// RFC-HAL-018: Uses App + Screen pattern
//
// Demonstrates:
// - Explicit show / hide (T key toggles)
// - Explicit anchor (fixed position below label)
// - Underlying UI remains interactive (Space increments counter through tooltip)
// - Tooltip never captures input or focus
// - No timing behavior exists anywhere in tooltip code

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::math::Point;
use halcyon::core::widget::Widget;
use halcyon::model::tooltip::TooltipPayload;
use halcyon::prelude::*;
use halcyon::widgets::divider::Divider;
use halcyon::widgets::tooltip_surface::TooltipSurface;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== Tooltip Demo (RFC-HAL-226) ===");
    println!("T     — toggle tooltip visibility");
    println!("Space — increment counter (works through tooltip)");
    println!("Escape to exit");
    println!("==================================\n");

    let app = App::new(AppConfig::new("Tooltip Demo").with_size(500.0, 300.0));
    app.run(TooltipDemoScreen::new());
}

struct TooltipDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
    tooltip_visible: bool,
    counter: u32,
}

impl TooltipDemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
            tooltip_visible: false,
            counter: 0,
        }
    }
}

impl Screen for TooltipDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Flex::column()));

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(24.0)), None, 0);
        cx.tree.add_child(
            root,
            Box::new(Label::new("Tooltip Demo (RFC-HAL-226)")),
            None,
            1,
        );
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(4.0)), None, 2);
        cx.tree
            .add_child(root, Box::new(Divider::horizontal()), None, 3);
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 4);

        // Status labels
        let visible_label = if self.tooltip_visible {
            "Tooltip: VISIBLE"
        } else {
            "Tooltip: HIDDEN"
        };
        cx.tree
            .add_child(root, Box::new(Label::new(visible_label)), None, 5);
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(8.0)), None, 6);

        let counter_label = format!("Counter: {} (press Space to increment)", self.counter);
        cx.tree
            .add_child(root, Box::new(Label::new(&counter_label)), None, 7);
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(8.0)), None, 8);

        cx.tree.add_child(
            root,
            Box::new(Label::new(
                "T = toggle tooltip, Space = increment, Escape = exit",
            )),
            None,
            9,
        );

        // Tooltip surface — overlay-only, zero layout footprint
        let mut tooltip = TooltipSurface::new();
        tooltip.set_visible(self.tooltip_visible);
        tooltip.set_anchor(Point::new(50.0, 140.0));
        tooltip.set_content(TooltipPayload::Text(
            "This is a tooltip — purely informational".to_string(),
        ));
        cx.tree.add_child(root, Box::new(tooltip), None, 10);

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        match event {
            FusedInputEvent::KeyDown {
                key_code: KeyCode::Escape,
                ..
            } => {
                cx.request_exit();
                true
            }
            FusedInputEvent::TextInput { text, .. } if text == "t" || text == "T" => {
                self.tooltip_visible = !self.tooltip_visible;
                let state = if self.tooltip_visible {
                    "VISIBLE"
                } else {
                    "HIDDEN"
                };
                println!("Tooltip: {}", state);
                self.needs_rebuild = true;
                true
            }
            FusedInputEvent::KeyDown {
                key_code: KeyCode::Space,
                ..
            } => {
                self.counter += 1;
                println!("Counter: {}", self.counter);
                self.needs_rebuild = true;
                true
            }
            _ => false,
        }
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
