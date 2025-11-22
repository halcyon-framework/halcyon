// FlowGrid Legends - Demonstrates Legend widget composability
// Tests Legend widgets containing FlowGrids and nested Legends

use halcyon::core::event::Event as HalcyonEvent;
use halcyon::core::event_router::EventRouter;
use halcyon::core::layout::FlexParams;
use halcyon::platform::window::convert_window_event;
use halcyon::prelude::*;
use std::sync::Arc;
use winit::event::{Event as WinitEvent, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

const WINDOW_WIDTH: f32 = 1000.0;
const WINDOW_HEIGHT: f32 = 800.0;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(
        &event_loop,
        "FlowGrid Legends - Groupbox Composability",
        WINDOW_WIDTH as u32,
        WINDOW_HEIGHT as u32,
    );
    let scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    let physical_size = window.inner_size();
    let mut renderer = pollster::block_on(WgpuRenderer::new(
        window.clone(),
        physical_size.width,
        physical_size.height,
    ));

    let theme = Theme::dark();

    let mut widget_tree = build_legends();
    let root = widget_tree.root.unwrap();

    let mut event_router = EventRouter::new();
    let mut last_cursor_pos = (0.0, 0.0);

    println!("=== FlowGrid Legends ===");
    println!("Demonstrates Legend widget composability:");
    println!("1. Simple Legend with FlowGrid");
    println!("2. Legend with two FlowGrids side-by-side");
    println!("3. Nested Legends");
    println!("Resize window to see responsive behavior");
    println!("=========================");

    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Wait);

            match event {
                WinitEvent::WindowEvent {
                    event: win_event, ..
                } => {
                    if let WinitWindowEvent::CursorMoved { position, .. } = &win_event {
                        last_cursor_pos = (
                            position.x as f32 / scale_factor,
                            position.y as f32 / scale_factor,
                        );
                    }

                    if let Some(halcyon_event) =
                        convert_window_event(&win_event, scale_factor, last_cursor_pos)
                    {
                        match &halcyon_event {
                            HalcyonEvent::Pointer(pointer_event) => {
                                event_router
                                    .route_pointer_event(&mut widget_tree, pointer_event.clone());
                                window.request_redraw();
                            }
                            _ => {}
                        }
                    }

                    match win_event {
                        WinitWindowEvent::CloseRequested => {
                            elwt.exit();
                        }
                        WinitWindowEvent::Resized(size) => {
                            renderer.resize(size.width, size.height);

                            let scale = renderer.scale_factor();
                            let logical_w = size.width as f32 / scale;
                            let logical_h = size.height as f32 / scale;
                            let constraints = Constraints::loose(Size::new(logical_w, logical_h));

                            {
                                let text_engine = renderer.text_engine_mut();
                                layout_tree(
                                    &mut widget_tree,
                                    root,
                                    constraints,
                                    &theme,
                                    text_engine,
                                );
                            }

                            window.request_redraw();
                        }
                        WinitWindowEvent::RedrawRequested => {
                            let physical_size = window.inner_size();
                            let scale = renderer.scale_factor();
                            let logical_w = physical_size.width as f32 / scale;
                            let logical_h = physical_size.height as f32 / scale;
                            let constraints = Constraints::loose(Size::new(logical_w, logical_h));

                            {
                                let text_engine = renderer.text_engine_mut();
                                layout_tree(
                                    &mut widget_tree,
                                    root,
                                    constraints,
                                    &theme,
                                    text_engine,
                                );
                            }

                            let scene = {
                                let text_engine = renderer.text_engine_mut();
                                paint_tree(&widget_tree, root, &theme, text_engine)
                            };

                            if let Err(e) = renderer.render(&scene) {
                                tracing::error!("Render error: {:?}", e);
                            }
                        }
                        _ => {}
                    }
                }
                WinitEvent::AboutToWait => {
                    window.request_redraw();
                }
                _ => {}
            }
        })
        .unwrap();
}

fn build_legends() -> WidgetTree {
    let mut tree = WidgetTree::new();

    let root = tree.create_root(Box::new(Label::new("")), None, 0);
    let scroll_area = tree.add_child(root, Box::new(ScrollArea::new(NodeId(0))), None, 0);

    // Main vertical column to stack all sections
    let main_column = tree.add_child(
        scroll_area,
        Box::new(Flex::column().with_spacing(16.0)),
        None,
        0,
    );

    // ========================================================================
    // SECTION 1: Simple Legend with FlowGrid
    // ========================================================================
    build_section1(&mut tree, main_column);

    // ========================================================================
    // SECTION 2: Legend containing two FlowGrids side-by-side
    // ========================================================================
    build_section2(&mut tree, main_column);

    // ========================================================================
    // SECTION 3: Nested Legends
    // ========================================================================
    build_section3(&mut tree, main_column);

    // Update scroll_area with correct content NodeId
    let (temp, _, _) = tree.take_widget(scroll_area).unwrap();
    drop(temp);
    tree.restore_widget(
        scroll_area,
        Box::new(ScrollArea::new(main_column)),
        RectF::zero(),
    );

    // Replace root with scroll area container
    let (temp, _, _) = tree.take_widget(root).unwrap();
    drop(temp);
    tree.restore_widget(
        root,
        Box::new(Container::new(scroll_area, 8.0).with_background(Color::from_hex(0x1a1a1a))),
        RectF::new(0.0, 0.0, WINDOW_WIDTH, WINDOW_HEIGHT),
    );

    tree
}

fn build_section1(tree: &mut WidgetTree, parent: NodeId) {
    // Create Legend placeholder first
    let legend = tree.add_child(parent, Box::new(Legend::new(NodeId(0), NodeId(0))), None, 0);

    // Create header label as child of legend
    let header_label = tree.add_child(
        legend,
        Box::new(
            Label::new("Section 1 - Simple Grid")
                .with_size(16.0)
                .with_color(Color::WHITE),
        ),
        None,
        0,
    );

    // Create FlowGrid content as child of legend
    let flow_grid = tree.add_child(
        legend,
        Box::new(FlowGrid::new(120.0).with_spacing(8.0)),
        None,
        0,
    );

    for i in 1..=12 {
        add_grid_item(tree, flow_grid, &format!("Item {}", i), i);
    }

    // Update Legend with correct header and content
    let (temp, _, _) = tree.take_widget(legend).unwrap();
    drop(temp);
    tree.restore_widget(
        legend,
        Box::new(
            Legend::new(header_label, flow_grid)
                .with_padding(12.0)
                .with_background(Color::from_hex(0x2a2a2a))
                .with_border(Color::from_hex(0x444444), 1.0)
                .with_radius(6.0)
                .with_spacing(8.0),
        ),
        RectF::zero(),
    );
}

fn build_section2(tree: &mut WidgetTree, parent: NodeId) {
    // Create Legend placeholder first
    let legend = tree.add_child(parent, Box::new(Legend::new(NodeId(0), NodeId(0))), None, 0);

    // Create header label as child of legend
    let header_label = tree.add_child(
        legend,
        Box::new(
            Label::new("Section 2 - Two Grids")
                .with_size(16.0)
                .with_color(Color::WHITE),
        ),
        None,
        0,
    );

    // Create horizontal Flex for two grids side by side
    let h_flex = tree.add_child(
        legend,
        Box::new(
            Flex::row()
                .with_wrap()
                .with_spacing(8.0)
                .with_align_items(Alignment::Stretch),
        ),
        None,
        0,
    );

    // FlowGrid A container
    let container_a = tree.add_child(
        h_flex,
        Box::new(
            Container::new(NodeId(0), 8.0)
                .with_background(Color::from_hex(0x2a3a2a))
                .with_radius(4.0),
        ),
        None,
        0,
    );

    let grid_a = tree.add_child(
        container_a,
        Box::new(FlowGrid::new(80.0).with_spacing(4.0)),
        None,
        0,
    );

    for i in 1..=6 {
        add_grid_item(tree, grid_a, &format!("A{}", i), 100 + i);
    }

    // Update container_a with correct child
    let (temp, _, _) = tree.take_widget(container_a).unwrap();
    drop(temp);
    tree.restore_widget(
        container_a,
        Box::new(
            Container::new(grid_a, 8.0)
                .with_background(Color::from_hex(0x2a3a2a))
                .with_radius(4.0),
        ),
        RectF::zero(),
    );

    tree.set_flex(
        container_a,
        FlexParams {
            grow: 1.0,
            shrink: 1.0,
            basis: 200.0,
        },
    );

    // FlowGrid B container
    let container_b = tree.add_child(
        h_flex,
        Box::new(
            Container::new(NodeId(0), 8.0)
                .with_background(Color::from_hex(0x3a2a2a))
                .with_radius(4.0),
        ),
        None,
        0,
    );

    let grid_b = tree.add_child(
        container_b,
        Box::new(FlowGrid::new(80.0).with_spacing(4.0)),
        None,
        0,
    );

    for i in 7..=12 {
        add_grid_item(tree, grid_b, &format!("B{}", i), 100 + i);
    }

    // Update container_b with correct child
    let (temp, _, _) = tree.take_widget(container_b).unwrap();
    drop(temp);
    tree.restore_widget(
        container_b,
        Box::new(
            Container::new(grid_b, 8.0)
                .with_background(Color::from_hex(0x3a2a2a))
                .with_radius(4.0),
        ),
        RectF::zero(),
    );

    tree.set_flex(
        container_b,
        FlexParams {
            grow: 1.0,
            shrink: 1.0,
            basis: 200.0,
        },
    );

    // Update Legend with correct header and content
    let (temp, _, _) = tree.take_widget(legend).unwrap();
    drop(temp);
    tree.restore_widget(
        legend,
        Box::new(
            Legend::new(header_label, h_flex)
                .with_padding(12.0)
                .with_background(Color::from_hex(0x252525))
                .with_border(Color::from_hex(0x555555), 1.0)
                .with_radius(6.0)
                .with_spacing(8.0),
        ),
        RectF::zero(),
    );
}

fn build_section3(tree: &mut WidgetTree, parent: NodeId) {
    // Create outer Legend placeholder first
    let outer_legend = tree.add_child(parent, Box::new(Legend::new(NodeId(0), NodeId(0))), None, 0);

    // Create header label as child of outer legend
    let header_label = tree.add_child(
        outer_legend,
        Box::new(
            Label::new("Section 3 - Nested")
                .with_size(16.0)
                .with_color(Color::WHITE),
        ),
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
        Box::new(Legend::new(NodeId(0), NodeId(0))),
        None,
        0,
    );

    let inner_header_a = tree.add_child(
        inner_legend_a,
        Box::new(
            Label::new("Inner Legend A")
                .with_size(14.0)
                .with_color(Color::from_hex(0xcccccc)),
        ),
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

    // Update inner legend A
    let (temp, _, _) = tree.take_widget(inner_legend_a).unwrap();
    drop(temp);
    tree.restore_widget(
        inner_legend_a,
        Box::new(
            Legend::new(inner_header_a, inner_grid_a)
                .with_padding(8.0)
                .with_background(Color::from_hex(0x2a2a3a))
                .with_border(Color::from_hex(0x4444aa), 1.0)
                .with_radius(4.0)
                .with_spacing(6.0),
        ),
        RectF::zero(),
    );

    // Inner Legend B
    let inner_legend_b = tree.add_child(
        v_stack,
        Box::new(Legend::new(NodeId(0), NodeId(0))),
        None,
        0,
    );

    let inner_header_b = tree.add_child(
        inner_legend_b,
        Box::new(
            Label::new("Inner Legend B")
                .with_size(14.0)
                .with_color(Color::from_hex(0xcccccc)),
        ),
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

    // Update inner legend B
    let (temp, _, _) = tree.take_widget(inner_legend_b).unwrap();
    drop(temp);
    tree.restore_widget(
        inner_legend_b,
        Box::new(
            Legend::new(inner_header_b, inner_grid_b)
                .with_padding(8.0)
                .with_background(Color::from_hex(0x3a2a3a))
                .with_border(Color::from_hex(0xaa44aa), 1.0)
                .with_radius(4.0)
                .with_spacing(6.0),
        ),
        RectF::zero(),
    );

    // Update outer Legend with correct header and content
    let (temp, _, _) = tree.take_widget(outer_legend).unwrap();
    drop(temp);
    tree.restore_widget(
        outer_legend,
        Box::new(
            Legend::new(header_label, v_stack)
                .with_padding(12.0)
                .with_background(Color::from_hex(0x222222))
                .with_border(Color::from_hex(0x666666), 2.0)
                .with_radius(8.0)
                .with_spacing(8.0),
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
