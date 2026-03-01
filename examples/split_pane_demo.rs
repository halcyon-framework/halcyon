// RFC-HAL-267: SplitPane Demo
// Demonstrates horizontal and vertical split panes with drag resize,
// keyboard navigation, double-click reset, min constraints, and nesting.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::paint::Color;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::replace_widget;
use halcyon::widgets::split_pane::SplitPane;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== SplitPane Demo ===");
    println!("Features:");
    println!("  - Drag handle to resize panels");
    println!("  - Tab to focus handle, arrow keys to adjust");
    println!("  - Double-click handle to reset to initial ratio");
    println!("  - Escape during drag cancels resize");
    println!("  - Nested split: left panel contains a vertical split");
    println!("Press Escape to exit");
    println!("=======================\n");

    let app = App::new(AppConfig::new("SplitPane Demo").with_size(800.0, 600.0));
    app.run(SplitPaneDemoScreen::new());
}

struct SplitPaneDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl SplitPaneDemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for SplitPaneDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Layout:
        //   ┌─────────────┬─────────────────┐
        //   │  Top-Left   │                  │
        //   │  (labels)   │   Right Panel    │
        //   ├─────────────┤   (buttons)      │
        //   │ Bottom-Left │                  │
        //   │  (labels)   │                  │
        //   └─────────────┴─────────────────┘
        //
        // Outer: horizontal split (left_split | right_panel)
        // Left:  vertical split (top_left | bottom_left)

        // ── Outer horizontal split (placeholder NodeIds, replaced below) ──
        let outer_split = cx.mount_child(Box::new(
            SplitPane::horizontal(NodeId(0), NodeId(0))
                .initial_ratio(0.4)
                .leading_min(150.0)
                .trailing_min(200.0)
                .on_ratio_changed(|r| println!("[SPLIT] Horizontal ratio: {:.2}", r)),
        ));
        let tree = &mut cx.tree;

        // ── Left side: nested vertical split (placeholder NodeIds) ──
        let left_split = tree.add_child(
            outer_split,
            Box::new(
                SplitPane::vertical(NodeId(0), NodeId(0))
                    .initial_ratio(0.5)
                    .leading_min(80.0)
                    .trailing_min(80.0)
                    .on_ratio_changed(|r| println!("[SPLIT] Vertical ratio: {:.2}", r)),
            ),
            None,
            0,
        );

        // ── Top-left content ──
        let top_left_col = tree.add_child(
            left_split,
            Box::new(
                Flex::column()
                    .with_spacing(8.0)
                    .with_padding(EdgeInsets::all(16.0)),
            ),
            None,
            0,
        );
        tree.add_child(
            top_left_col,
            Box::new(Label::new("Top-Left Panel")),
            None,
            0,
        );
        tree.add_child(
            top_left_col,
            Box::new(Label::new("Drag the handles to resize.")),
            None,
            1,
        );
        tree.add_child(
            top_left_col,
            Box::new(Label::new("Double-click to reset.")),
            None,
            2,
        );

        // ── Bottom-left content ──
        let bottom_left_col = tree.add_child(
            left_split,
            Box::new(
                Flex::column()
                    .with_spacing(8.0)
                    .with_padding(EdgeInsets::all(16.0)),
            ),
            None,
            1,
        );
        tree.add_child(
            bottom_left_col,
            Box::new(Label::new("Bottom-Left Panel")),
            None,
            0,
        );
        tree.add_child(
            bottom_left_col,
            Box::new(Label::new("Tab to focus handle,")),
            None,
            1,
        );
        tree.add_child(
            bottom_left_col,
            Box::new(Label::new("arrow keys to adjust.")),
            None,
            2,
        );

        // Replace vertical split with correct child NodeIds
        replace_widget!(
            tree,
            left_split,
            SplitPane::vertical(top_left_col, bottom_left_col)
                .initial_ratio(0.5)
                .leading_min(80.0)
                .trailing_min(80.0)
                .on_ratio_changed(|r| println!("[SPLIT] Vertical ratio: {:.2}", r))
        );

        // ── Right panel content ──
        let right_col = tree.add_child(
            outer_split,
            Box::new(
                Flex::column()
                    .with_spacing(12.0)
                    .with_padding(EdgeInsets::all(16.0)),
            ),
            None,
            1,
        );
        tree.add_child(right_col, Box::new(Label::new("Right Panel")), None, 0);
        tree.add_child(right_col, Box::new(FixedSpacer::vertical(8.0)), None, 1);

        for i in 0..5i16 {
            let btn = Button::new(NodeId(0));
            let btn_id = tree.add_child(right_col, Box::new(btn), None, 10 + i);
            let label_id = tree.add_child(
                btn_id,
                Box::new(Label::new(&format!("Button {}", i + 1)).with_color(Color::WHITE)),
                None,
                0,
            );
            replace_widget!(
                tree,
                btn_id,
                Button::new(label_id).on_click(move || {
                    println!("[CLICK] Button {}", i + 1);
                })
            );
        }

        // Replace outer split with correct child NodeIds
        replace_widget!(
            tree,
            outer_split,
            SplitPane::horizontal(left_split, right_col)
                .initial_ratio(0.4)
                .leading_min(150.0)
                .trailing_min(200.0)
                .on_ratio_changed(|r| println!("[SPLIT] Horizontal ratio: {:.2}", r))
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
