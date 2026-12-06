// SPEC-HAL-267: SplitPane Demo
// Demonstrates horizontal and vertical split panes with drag resize,
// keyboard navigation, double-click reset, nesting, and retained placement.

use std::{cell::RefCell, rc::Rc};

use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        appearance::ButtonMaterialPolicy,
        paint::Color,
        widget_tree::{WidgetHandle, WidgetTree},
    },
    prelude::*,
    replace_widget,
    widgets::{
        scroll_area::ScrollArea,
        split_pane::{SplitPane, SplitPaneSide},
    },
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

fn placement_button(tree: &mut WidgetTree, toolbar: NodeId, label: &str, action: impl FnMut() + 'static) {
    let button = tree.add_child(toolbar, Box::new(Button::new(NodeId(0))), None, 0);
    let label = tree.add_child(button, Box::new(Label::new(label)), None, 0);
    replace_widget!(tree, button, Button::new(label).on_click(action));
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
            placement_button(tree, toolbar, label, move || commands.borrow_mut().push(command));
        }

        let outer_split = tree.add_child(body, Box::new(SplitPane::horizontal(NodeId(0), NodeId(0))), None, 0);
        tree.set_flex(outer_split, FlexParams::flexible(1.0));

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

        // ── Top-left content: vertical overflow for scroll testing ──
        let top_left_scroll = tree.add_child(left_split, Box::new(ScrollArea::new(NodeId(0))), None, 0);
        let top_left_col = tree.add_child(top_left_scroll, Box::new(Flex::column().with_spacing(8.0).with_padding(EdgeInsets::all(16.0))), None, 0);
        for i in 0..30 {
            tree.add_child(top_left_col, Box::new(Label::new(&format!("Top-Left Item {}", i + 1))), None, i);
        }
        // Fix up ScrollArea child reference
        replace_widget!(tree, top_left_scroll, ScrollArea::new(top_left_col));

        // ── Bottom-left content: horizontal overflow for scroll testing ──
        let bottom_left_scroll = tree.add_child(left_split, Box::new(ScrollArea::new(NodeId(0))), None, 1);
        let bottom_left_col = tree.add_child(bottom_left_scroll, Box::new(Flex::column().with_spacing(8.0).with_padding(EdgeInsets::all(16.0))), None, 0);
        for i in 0..15 {
            tree.add_child(
                bottom_left_col,
                Box::new(Label::new(&format!(
                    "Bottom-Left Item {} — this label is intentionally wide to force horizontal scrolling when the panel is narrow",
                    i + 1
                ))),
                None,
                i as i16,
            );
        }
        replace_widget!(tree, bottom_left_scroll, ScrollArea::new(bottom_left_col).enable_horizontal_scrollbar(true));

        // Replace vertical split with correct child NodeIds
        replace_widget!(
            tree,
            left_split,
            SplitPane::vertical(top_left_scroll, bottom_left_scroll)
                .initial_ratio(0.5)
                .leading_min(80.0)
                .trailing_min(80.0)
                .on_ratio_changed(|r| println!("[SPLIT] Vertical ratio: {:.2}", r))
        );

        // The movable inspector owns a real editor and its ordinary scroll area.
        let inspector = tree.add_child(outer_split, Box::new(ScrollArea::new_unwired()), None, 1);
        let inspector_col = tree.add_child(inspector, Box::new(Flex::column().with_spacing(12.0).with_padding(EdgeInsets::all(16.0))), None, 0);
        tree.add_child(inspector_col, Box::new(Label::new("Inspector")), None, 0);
        tree.add_child(inspector_col, Box::new(TextField::new().with_text("Retained note")), None, 0);
        tree.add_child(inspector_col, Box::new(FixedSpacer::vertical(8.0)), None, 1);

        for i in 0..5i16 {
            let btn = Button::new(NodeId(0));
            let btn_id = tree.add_child(inspector_col, Box::new(btn), None, 10 + i);
            let label_id = tree.add_child(btn_id, Box::new(Label::new(&format!("Button {}", i + 1)).with_color(Color::WHITE)), None, 0);
            replace_widget!(
                tree,
                btn_id,
                Button::new(label_id).on_click(move || {
                    println!("[CLICK] Button {}", i + 1);
                })
            );
        }
        for i in 1..=24 {
            tree.add_child(inspector_col, Box::new(Label::new(&format!("Inspector detail {i}"))), None, 0);
        }
        replace_widget!(tree, inspector, ScrollArea::new(inspector_col));

        // Replace outer split with correct child NodeIds
        replace_widget!(
            tree,
            outer_split,
            SplitPane::horizontal(left_split, inspector)
                .initial_ratio(0.4)
                .leading_min(150.0)
                .trailing_min(200.0)
                .on_ratio_changed(|r| println!("[SPLIT] Primary ratio: {:.2}", r))
        );
        self.split = Some(tree.widget_handle(outer_split).expect("mounted SplitPane"));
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
