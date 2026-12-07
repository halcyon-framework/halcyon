// SPEC-HAL-267: SplitPane Demo
// Demonstrates horizontal and vertical split panes with drag resize,
// keyboard navigation, double-click reset, nesting, and retained placement.

use std::{cell::RefCell, rc::Rc};

use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        appearance::ButtonMaterialPolicy,
        composition::{Mount, build, button, flex, mount, scroll_area, split_pane, widget},
        layout::Axis,
        paint::Color,
        widget_tree::WidgetHandle,
    },
    prelude::*,
    widgets::split_pane::{SplitPane, SplitPaneSide},
};

fn main() {
    tracing_subscriber::fmt().with_max_level(tracing::Level::INFO).init();

    println!("=== SplitPane Demo ===");
    println!("Features:");
    println!("  - Drag handle to resize panels");
    println!("  - Tab to focus handle, arrow keys to adjust");
    println!("  - Double-click handle to reset to initial ratio");
    println!("  - Escape during drag cancels resize");
    println!("  - Move or collapse the inspector with the buttons above the split");
    println!("Close the window to exit");
    println!("=======================\n");

    let mut config = AppConfig::new("SplitPane Demo").with_size(800.0, 600.0);
    config.theme.button_material_policy = ButtonMaterialPolicy::SdfV3;
    let app = App::new(config);
    app.run(SplitPaneDemoScreen::new());
}

struct SplitPaneDemoScreen {
    needs_rebuild:      bool,
    split:              Option<WidgetHandle<SplitPane>>,
    placement_commands: Rc<RefCell<Vec<PlacementCommand>>>,
}

#[derive(Clone, Copy)]
enum PlacementCommand {
    Side(SplitPaneSide),
    Collapse(bool),
}

impl SplitPaneDemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild:      true,
            split:              None,
            placement_commands: Rc::new(RefCell::new(Vec::new())),
        }
    }
}

fn placement_button(label: &str, action: impl FnMut() + 'static) -> impl Mount<Output = ()> {
    button(widget(Label::new(label))).on_click(action)
}

fn top_left_pane() -> impl Mount<Output = ()> {
    scroll_area(flex(
        Flex::column().with_spacing(8.0).with_padding(EdgeInsets::all(16.0)),
        build(|scope| {
            for i in 0..30 {
                scope.mount(widget(Label::new(&format!("Top-Left Item {}", i + 1))).with_z_order(i))?;
            }
            Ok(())
        }),
    ))
}

fn bottom_left_pane() -> impl Mount<Output = ()> {
    scroll_area(flex(
        Flex::column().with_spacing(8.0).with_padding(EdgeInsets::all(16.0)),
        build(|scope| {
            for i in 0..15 {
                scope.mount(
                    widget(Label::new(&format!(
                        "Bottom-Left Item {} — this label is intentionally wide to force horizontal scrolling when the panel is narrow",
                        i + 1
                    )))
                    .with_z_order(i as i16),
                )?;
            }
            Ok(())
        }),
    ))
    .with_horizontal_scrollbar(true)
    .with_z_order(1)
}

fn inspector_pane() -> impl Mount<Output = ()> {
    scroll_area(flex(
        Flex::column().with_spacing(12.0).with_padding(EdgeInsets::all(16.0)),
        build(|scope| {
            scope.mount(widget(Label::new("Inspector")))?;
            scope.mount(widget(TextField::new().with_text("Retained note")))?;
            scope.mount(widget(FixedSpacer::vertical(8.0)).with_z_order(1))?;

            for i in 0..5i16 {
                scope.mount(
                    button(widget(Label::new(&format!("Button {}", i + 1)).with_color(Color::WHITE)))
                        .on_click(move || println!("[CLICK] Button {}", i + 1))
                        .with_z_order(10 + i),
                )?;
            }
            for i in 1..=24 {
                scope.mount(widget(Label::new(&format!("Inspector detail {i}"))))?;
            }
            Ok(())
        }),
    ))
    .with_z_order(1)
}

impl Screen for SplitPaneDemoScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let body = cx.mount_child(Box::new(Flex::column()));
        let tree = &mut cx.tree;
        let toolbar = tree.add_child(body, Box::new(Flex::row().with_spacing(8.0).with_padding(EdgeInsets::all(8.0))), None, 0);
        for (label, command) in [
            ("Left", PlacementCommand::Side(SplitPaneSide::Left)),
            ("Bottom", PlacementCommand::Side(SplitPaneSide::Bottom)),
            ("Right", PlacementCommand::Side(SplitPaneSide::Right)),
            ("Collapse", PlacementCommand::Collapse(true)),
            ("Expand", PlacementCommand::Collapse(false)),
        ] {
            let commands = Rc::clone(&self.placement_commands);
            mount(tree, toolbar, placement_button(label, move || commands.borrow_mut().push(command))).expect("placement button");
        }

        let (split, _) = mount(
            tree,
            body,
            split_pane(
                Axis::Horizontal,
                split_pane(Axis::Vertical, top_left_pane(), bottom_left_pane())
                    .initial_ratio(0.5)
                    .leading_min(80.0)
                    .trailing_min(80.0)
                    .on_ratio_changed(|r| println!("[SPLIT] Vertical ratio: {:.2}", r)),
                inspector_pane(),
            )
            .initial_ratio(0.4)
            .leading_min(150.0)
            .trailing_min(200.0)
            .on_ratio_changed(|r| println!("[SPLIT] Primary ratio: {:.2}", r))
            .with_flex(FlexParams::flexible(1.0))
            .capture(),
        )
        .expect("SplitPane composition");
        self.split = Some(split);
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let (Some(tree), Some(split)) = (cx.tree.as_deref_mut(), self.split.as_ref()) else {
            return;
        };
        let commands = std::mem::take(&mut *self.placement_commands.borrow_mut());
        if commands.is_empty() {
            return;
        }
        let mut placement = tree.read_widget(split, SplitPane::placement).expect("current SplitPane");
        for command in commands {
            match command {
                PlacementCommand::Side(side) => placement.side = side,
                PlacementCommand::Collapse(collapsed) => placement.collapsed = collapsed,
            }
            tree.request_split_pane_placement(split, placement).expect("current installed panes");
        }
    }

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
