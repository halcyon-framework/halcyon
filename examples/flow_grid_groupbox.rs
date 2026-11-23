// FlowGrid GroupBoxes - Demonstrates fieldset-style GroupBox widget
// Tests GroupBox widgets containing FlowGrids and nested GroupBoxes
// SPEC-HAL-018: Migrated to App + Screen pattern

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::appearance::ButtonMaterialPolicy;
use halcyon::core::layout::FlexParams;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::replace_widget;
use std::sync::Mutex;

// HAL_DEBUG_LEGEND_PROBE: Track specific button NodeIds for debugging
static TRACKED_BUTTONS: Mutex<Vec<(String, NodeId)>> = Mutex::new(Vec::new());

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== FlowGrid GroupBoxes ===");
    println!("Demonstrates fieldset-style GroupBox widget:");
    println!("1. Simple GroupBox with FlowGrid");
    println!("2. Two GroupBoxes side-by-side");
    println!("3. Nested GroupBoxes");
    println!("Resize window to see responsive behavior");
    println!("=========================");

    let mut config =
        AppConfig::new("FlowGrid GroupBoxes - Fieldset Composability").with_size(1000.0, 800.0);
    config.theme.button_material_policy = ButtonMaterialPolicy::SdfV3;
    let app = App::new(config);
    app.run(FlowGridGroupBoxesScreen::new());
}

struct FlowGridGroupBoxesScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl FlowGridGroupBoxesScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for FlowGridGroupBoxesScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // ScrollArea is the root widget (scrollbar at window edge)
        let scroll_area = cx.mount_child(Box::new(ScrollArea::new(NodeId(0))));
        let tree = &mut cx.tree;

        // Inner container for padding INSIDE the ScrollArea
        let padded_root = tree.add_child(
            scroll_area,
            Box::new(Container::new(NodeId(0), 8.0)),
            None,
            0,
        );

        // Main vertical column to stack all sections
        let main_column = tree.add_child(
            padded_root,
            Box::new(Flex::column().with_spacing(24.0)),
            None,
            0,
        );

        // ========================================================================
        // SECTION 1: Simple GroupBox with FlowGrid
        // ========================================================================
        build_section1(tree, main_column);

        // ========================================================================
        // SECTION 2: Two GroupBoxes side-by-side
        // ========================================================================
        build_section2(tree, main_column);

        // ========================================================================
        // SECTION 3: Nested GroupBoxes
        // ========================================================================
        build_section3(tree, main_column);

        // Wire padded_root Container to use main_column as its child
        replace_widget!(tree, padded_root, Container::new(main_column, 8.0));

        // Wire ScrollArea to use padded_root as its content
        replace_widget!(tree, scroll_area, ScrollArea::new(padded_root));

        // HAL_DEBUG_LEGEND_PROBE: Track main layout nodes
        if std::env::var_os("HAL_DEBUG_LEGEND_PROBE").is_some() {
            if let Ok(mut tracked) = TRACKED_BUTTONS.lock() {
                tracked.push(("scroll_area".to_string(), scroll_area));
                tracked.push(("padded_root".to_string(), padded_root));
                tracked.push(("main_column".to_string(), main_column));
            }
        }

        // HAL_DEBUG_LEGEND_PROBE: Print tracked button info after build
        if std::env::var_os("HAL_DEBUG_LEGEND_PROBE").is_some() {
            eprintln!("\n[HAL_DEBUG_LEGEND_PROBE] === Tracked nodes after build ===");
            if let Ok(tracked) = TRACKED_BUTTONS.lock() {
                for (name, node_id) in tracked.iter() {
                    if let Some(rect) = cx.tree.get_rect(*node_id) {
                        eprintln!(
                            "[HAL_DEBUG_LEGEND_PROBE] {} node={:?} local_rect=({:.1},{:.1},{:.1},{:.1})",
                            name, node_id, rect.x, rect.y, rect.width, rect.height
                        );

                        // Verify A*/B* container heights are 32.0 (regression test for height_stable fix)
                        if name.ends_with("_container") {
                            let expected_height = 32.0;
                            let delta = (rect.height - expected_height).abs();
                            if delta > 0.1 {
                                eprintln!(
                                    "[HAL_DEBUG_LEGEND_PROBE] ERROR: {} height={:.1} expected={:.1} (delta={:.1})",
                                    name, rect.height, expected_height, delta
                                );
                            }
                        }
                    }
                    // Note: absolute_paint_rect not yet computed at build time
                }
            }
            eprintln!("[HAL_DEBUG_LEGEND_PROBE] (absolute_paint_rect computed after layout)");
            eprintln!("[HAL_DEBUG_LEGEND_PROBE] === End tracked nodes ===\n");
        }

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
    // Create GroupBox placeholder
    let groupbox = tree.add_child(
        parent,
        Box::new(GroupBox::new(NodeId(0), "Section 1 - Simple Grid")),
        None,
        0,
    );

    // Create FlowGrid content
    let flow_grid = tree.add_child(
        groupbox,
        Box::new(FlowGrid::new(120.0).with_spacing(8.0)),
        None,
        0,
    );

    for i in 1..=12 {
        add_grid_item(tree, flow_grid, &format!("Item {}", i), i);
    }

    // Update GroupBox with correct content
    replace_widget!(
        tree,
        groupbox,
        GroupBox::new(flow_grid, "Section 1 - Simple Grid")
    );
}

fn build_section2(tree: &mut WidgetTree, parent: NodeId) {
    // Horizontal row for two groupboxes side by side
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

    // GroupBox A
    let legend_a = tree.add_child(h_row, Box::new(GroupBox::new(NodeId(0), "Grid A")), None, 0);

    let grid_a = tree.add_child(
        legend_a,
        Box::new(FlowGrid::new(80.0).with_spacing(4.0)),
        None,
        0,
    );

    for i in 1..=6 {
        add_grid_item(tree, grid_a, &format!("A{}", i), 100 + i);
    }

    // Update GroupBox A
    replace_widget!(tree, legend_a, GroupBox::new(grid_a, "Grid A"));

    tree.set_flex(
        legend_a,
        FlexParams {
            grow: 1.0,
            shrink: 1.0,
            basis: 200.0,
        },
    );

    // HAL_DEBUG_LEGEND_PROBE: Track legend_a and grid_a for overlap analysis
    if std::env::var_os("HAL_DEBUG_LEGEND_PROBE").is_some() {
        if let Ok(mut tracked) = TRACKED_BUTTONS.lock() {
            tracked.push(("legend_a".to_string(), legend_a));
            tracked.push(("grid_a".to_string(), grid_a));
            tracked.push(("h_row".to_string(), h_row));
        }
    }

    // GroupBox B
    let legend_b = tree.add_child(h_row, Box::new(GroupBox::new(NodeId(0), "Grid B")), None, 0);

    let grid_b = tree.add_child(
        legend_b,
        Box::new(FlowGrid::new(80.0).with_spacing(4.0)),
        None,
        0,
    );

    for i in 7..=12 {
        add_grid_item(tree, grid_b, &format!("B{}", i), 100 + i);
    }

    // Update GroupBox B
    replace_widget!(tree, legend_b, GroupBox::new(grid_b, "Grid B"));

    tree.set_flex(
        legend_b,
        FlexParams {
            grow: 1.0,
            shrink: 1.0,
            basis: 200.0,
        },
    );

    // HAL_DEBUG_LEGEND_PROBE: Track legend_b and grid_b for overlap analysis
    if std::env::var_os("HAL_DEBUG_LEGEND_PROBE").is_some() {
        if let Ok(mut tracked) = TRACKED_BUTTONS.lock() {
            tracked.push(("legend_b".to_string(), legend_b));
            tracked.push(("grid_b".to_string(), grid_b));
        }
    }
}

fn build_section3(tree: &mut WidgetTree, parent: NodeId) {
    // Outer GroupBox placeholder
    let outer_legend = tree.add_child(
        parent,
        Box::new(GroupBox::new(NodeId(0), "Section 3 - Nested")),
        None,
        0,
    );

    // Vertical stack for nested groupboxes
    let v_stack = tree.add_child(
        outer_legend,
        Box::new(Flex::column().with_spacing(16.0)),
        None,
        0,
    );

    // Inner GroupBox A
    let inner_legend_a = tree.add_child(
        v_stack,
        Box::new(GroupBox::new(NodeId(0), "Inner GroupBox A")),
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

    // Update Inner GroupBox A
    replace_widget!(
        tree,
        inner_legend_a,
        GroupBox::new(inner_grid_a, "Inner GroupBox A")
    );

    // Inner GroupBox B
    let inner_legend_b = tree.add_child(
        v_stack,
        Box::new(GroupBox::new(NodeId(0), "Inner GroupBox B")),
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

    // Update Inner GroupBox B
    replace_widget!(
        tree,
        inner_legend_b,
        GroupBox::new(inner_grid_b, "Inner GroupBox B")
    );

    // Update outer GroupBox
    replace_widget!(
        tree,
        outer_legend,
        GroupBox::new(v_stack, "Section 3 - Nested")
    );

    // HAL_DEBUG_LEGEND_PROBE: Track Section 3's outer_legend for overlap analysis
    if std::env::var_os("HAL_DEBUG_LEGEND_PROBE").is_some() {
        if let Ok(mut tracked) = TRACKED_BUTTONS.lock() {
            tracked.push(("section3_outer_legend".to_string(), outer_legend));
            tracked.push(("section3_v_stack".to_string(), v_stack));
        }
    }
}

fn add_grid_item(tree: &mut WidgetTree, parent: NodeId, text: &str, id: usize) {
    let text_owned = text.to_string();
    let text_for_tracking = text.to_string();
    let container = tree.add_child(parent, Box::new(Container::new(NodeId(0), 0.0)), None, 0);

    let button = tree.add_child(
        container,
        Box::new(Button::new(NodeId(0)).with_padding(6.0)),
        None,
        0,
    );

    let label = tree.add_child(button, Box::new(Label::new(text).with_size(11.0)), None, 0);

    // Update button with label + click handler
    replace_widget!(
        tree,
        button,
        Button::new(label).with_padding(6.0).on_click(move || {
            println!("CLICK: {} (id={})", text_owned, id);
        })
    );

    // Update container with button and fixed height
    replace_widget!(
        tree,
        container,
        Container::new(button, 0.0).with_height(32.0)
    );

    // HAL_DEBUG_LEGEND_PROBE: Track A6, B12 buttons and their containers
    if text_for_tracking == "A6" || text_for_tracking == "B12" {
        if let Ok(mut tracked) = TRACKED_BUTTONS.lock() {
            tracked.push((format!("{}_button", text_for_tracking), button));
            tracked.push((format!("{}_container", text_for_tracking), container));
            tracked.push((format!("{}_label", text_for_tracking), label));
        }
    }
}
