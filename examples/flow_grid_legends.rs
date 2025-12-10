// FlowGrid Legends - Demonstrates fieldset-style Legend widget
// Tests Legend widgets containing FlowGrids and nested Legends
// RFC-HAL-018: Migrated to App + Screen pattern

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::layout::FlexParams;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== FlowGrid Legends ===");
    println!("Demonstrates fieldset-style Legend widget:");
    println!("1. Simple Legend with FlowGrid");
    println!("2. Two Legends side-by-side");
    println!("3. Nested Legends");
    println!("Resize window to see responsive behavior");
    println!("=========================");

    let app = App::new(
        AppConfig::new("FlowGrid Legends - Fieldset Composability").with_size(1000.0, 800.0),
    );
    app.run(FlowGridLegendsScreen::new());
}

struct FlowGridLegendsScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl FlowGridLegendsScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for FlowGridLegendsScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Root: Container with padding and ScrollArea
        let root_container = cx.mount_child(Box::new(
            Container::new(NodeId(0), 8.0).with_background(Color::from_hex(0x1a1a1a)),
        ));

        // Create ScrollArea
        let scroll_area = cx.tree.add_child(
            root_container,
            Box::new(ScrollArea::new(NodeId(0))),
            None,
            0,
        );

        // Main vertical column to stack all sections
        let main_column = cx.tree.add_child(
            scroll_area,
            Box::new(Flex::column().with_spacing(16.0)),
            None,
            0,
        );

        // ========================================================================
        // SECTION 1: Simple Legend with FlowGrid
        // ========================================================================
        build_section1(&mut cx.tree, main_column);

        // ========================================================================
        // SECTION 2: Two Legends side-by-side
        // ========================================================================
        build_section2(&mut cx.tree, main_column);

        // ========================================================================
        // SECTION 3: Nested Legends
        // ========================================================================
        build_section3(&mut cx.tree, main_column);

        // Update scroll_area with correct content NodeId
        let (temp, _, _) = cx.tree.take_widget(scroll_area).unwrap();
        drop(temp);
        cx.tree.restore_widget(
            scroll_area,
            Box::new(ScrollArea::new(main_column)),
            RectF::zero(),
        );

        // Update root Container with correct child (scroll_area)
        let (temp, _, _) = cx.tree.take_widget(root_container).unwrap();
        drop(temp);
        cx.tree.restore_widget(
            root_container,
            Box::new(Container::new(scroll_area, 8.0).with_background(Color::from_hex(0x1a1a1a))),
            RectF::zero(),
        );

        &mut self.placeholder
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}

fn build_section1(tree: &mut WidgetTree, parent: NodeId) {
    // Create Legend placeholder
    let legend = tree.add_child(
        parent,
        Box::new(Legend::new(NodeId(0), "Section 1 - Simple Grid")),
        None,
        0,
    );

    // Create FlowGrid content
    let flow_grid = tree.add_child(
        legend,
        Box::new(FlowGrid::new(120.0).with_spacing(8.0)),
        None,
        0,
    );

    for i in 1..=12 {
        add_grid_item(tree, flow_grid, &format!("Item {}", i), i);
    }

    // Update Legend with correct content
    let (temp, _, _) = tree.take_widget(legend).unwrap();
    drop(temp);
    tree.restore_widget(
        legend,
        Box::new(
            Legend::new(flow_grid, "Section 1 - Simple Grid")
                .with_padding(12.0)
                .with_background(Color::from_hex(0x2a2a2a))
                .with_border(1.0, Color::from_hex(0x444444)),
        ),
        RectF::zero(),
    );
}

fn build_section2(tree: &mut WidgetTree, parent: NodeId) {
    // Horizontal row for two legends side by side
    let h_row = tree.add_child(
        parent,
        Box::new(
            Flex::row()
                .with_wrap()
                .with_spacing(8.0)
                .with_align_items(Alignment::Stretch),
        ),
        None,
        0,
    );

    // Legend A
    let legend_a = tree.add_child(h_row, Box::new(Legend::new(NodeId(0), "Grid A")), None, 0);

    let grid_a = tree.add_child(
        legend_a,
        Box::new(FlowGrid::new(80.0).with_spacing(4.0)),
        None,
        0,
    );

    for i in 1..=6 {
        add_grid_item(tree, grid_a, &format!("A{}", i), 100 + i);
    }

    // Update Legend A
    let (temp, _, _) = tree.take_widget(legend_a).unwrap();
    drop(temp);
    tree.restore_widget(
        legend_a,
        Box::new(
            Legend::new(grid_a, "Grid A")
                .with_padding(8.0)
                .with_background(Color::from_hex(0x2a3a2a))
                .with_border(1.0, Color::from_hex(0x4a6a4a)),
        ),
        RectF::zero(),
    );

    tree.set_flex(
        legend_a,
        FlexParams {
            grow: 1.0,
            shrink: 1.0,
            basis: 200.0,
        },
    );

    // Legend B
    let legend_b = tree.add_child(h_row, Box::new(Legend::new(NodeId(0), "Grid B")), None, 0);

    let grid_b = tree.add_child(
        legend_b,
        Box::new(FlowGrid::new(80.0).with_spacing(4.0)),
        None,
        0,
    );

    for i in 7..=12 {
        add_grid_item(tree, grid_b, &format!("B{}", i), 100 + i);
    }

    // Update Legend B
    let (temp, _, _) = tree.take_widget(legend_b).unwrap();
    drop(temp);
    tree.restore_widget(
        legend_b,
        Box::new(
            Legend::new(grid_b, "Grid B")
                .with_padding(8.0)
                .with_background(Color::from_hex(0x3a2a2a))
                .with_border(1.0, Color::from_hex(0x6a4a4a)),
        ),
        RectF::zero(),
    );

    tree.set_flex(
        legend_b,
        FlexParams {
            grow: 1.0,
            shrink: 1.0,
            basis: 200.0,
        },
    );
}

fn build_section3(tree: &mut WidgetTree, parent: NodeId) {
    // Outer Legend placeholder
    let outer_legend = tree.add_child(
        parent,
        Box::new(Legend::new(NodeId(0), "Section 3 - Nested")),
        None,
        0,
    );

    // Vertical stack for nested legends
    let v_stack = tree.add_child(
        outer_legend,
        Box::new(Flex::column().with_spacing(8.0)),
        None,
        0,
    );

    // Inner Legend A
    let inner_legend_a = tree.add_child(
        v_stack,
        Box::new(Legend::new(NodeId(0), "Inner Legend A")),
        None,
        0,
    );

    let inner_grid_a = tree.add_child(
        inner_legend_a,
        Box::new(FlowGrid::new(80.0).with_spacing(4.0)),
        None,
        0,
    );

    for i in 1..=6 {
        add_grid_item(tree, inner_grid_a, &format!("{}", i), 200 + i);
    }

    // Update Inner Legend A
    let (temp, _, _) = tree.take_widget(inner_legend_a).unwrap();
    drop(temp);
    tree.restore_widget(
        inner_legend_a,
        Box::new(
            Legend::new(inner_grid_a, "Inner Legend A")
                .with_padding(8.0)
                .with_background(Color::from_hex(0x2a2a3a))
                .with_border(1.0, Color::from_hex(0x4a4aaa)),
        ),
        RectF::zero(),
    );

    // Inner Legend B
    let inner_legend_b = tree.add_child(
        v_stack,
        Box::new(Legend::new(NodeId(0), "Inner Legend B")),
        None,
        0,
    );

    let inner_grid_b = tree.add_child(
        inner_legend_b,
        Box::new(FlowGrid::new(80.0).with_spacing(4.0)),
        None,
        0,
    );

    for i in 7..=12 {
        add_grid_item(tree, inner_grid_b, &format!("{}", i), 200 + i);
    }

    // Update Inner Legend B
    let (temp, _, _) = tree.take_widget(inner_legend_b).unwrap();
    drop(temp);
    tree.restore_widget(
        inner_legend_b,
        Box::new(
            Legend::new(inner_grid_b, "Inner Legend B")
                .with_padding(8.0)
                .with_background(Color::from_hex(0x3a2a3a))
                .with_border(1.0, Color::from_hex(0xaa4aaa)),
        ),
        RectF::zero(),
    );

    // Update outer Legend
    let (temp, _, _) = tree.take_widget(outer_legend).unwrap();
    drop(temp);
    tree.restore_widget(
        outer_legend,
        Box::new(
            Legend::new(v_stack, "Section 3 - Nested")
                .with_padding(12.0)
                .with_background(Color::from_hex(0x222222))
                .with_border(2.0, Color::from_hex(0x666666)),
        ),
        RectF::zero(),
    );
}

fn add_grid_item(tree: &mut WidgetTree, parent: NodeId, text: &str, id: usize) {
    let text_owned = text.to_string();
    let container = tree.add_child(parent, Box::new(Container::new(NodeId(0), 0.0)), None, 0);

    let button = tree.add_child(
        container,
        Box::new(Button::new(NodeId(0)).with_padding(6.0)),
        None,
        0,
    );

    let label = tree.add_child(
        button,
        Box::new(Label::new(text).with_size(11.0).with_color(Color::WHITE)),
        None,
        0,
    );

    let (temp, _, _) = tree.take_widget(button).unwrap();
    drop(temp);
    tree.restore_widget(
        button,
        Box::new(Button::new(label).with_padding(6.0).on_click(move || {
            println!("CLICK: {} (id={})", text_owned, id);
        })),
        RectF::zero(),
    );

    let (temp, _, _) = tree.take_widget(container).unwrap();
    drop(temp);
    tree.restore_widget(
        container,
        Box::new(Container::new(button, 0.0).with_height(32.0)),
        RectF::zero(),
    );
}
