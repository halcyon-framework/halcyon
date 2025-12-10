// FlowGrid Legends - Demonstrates fieldset-style Legend widget
// Tests Legend widgets containing FlowGrids and nested Legends

use halcyon::core::app::{
    EngineTicker, FrameReason, compute_absolute_paint_rects, compute_absolute_positions,
    run_single_frame,
};
use halcyon::core::event::Modifiers;
use halcyon::core::event_router::EventRouter;
use halcyon::core::input_fusion::InputFusion;
use halcyon::core::layout::FlexParams;
use halcyon::platform::window::{HalcyonEvent, convert_modifiers, convert_window_event};
use halcyon::prelude::*;
use halcyon::utils::math::Point;
use std::sync::Arc;
use std::time::Instant;
use winit::event::{Event as WinitEvent, StartCause, WindowEvent as WinitWindowEvent};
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
        "FlowGrid Legends - Fieldset Composability",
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
    let mut input_fusion = InputFusion::new();
    let mut ticker = EngineTicker::new(Instant::now());
    let mut fused_events = Vec::new();
    let mut last_cursor_pos = (0.0, 0.0);
    let mut current_modifiers = Modifiers::default();

    println!("=== FlowGrid Legends ===");
    println!("Demonstrates fieldset-style Legend widget:");
    println!("1. Simple Legend with FlowGrid");
    println!("2. Two Legends side-by-side");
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
                    // Track focus state in renderer to skip rendering when unfocused
                    if let WinitWindowEvent::Focused(focused) = &win_event {
                        renderer.set_focused(*focused);
                        if *focused {
                            window.request_redraw();
                        }
                    }

                    // Track modifier key state
                    if let WinitWindowEvent::ModifiersChanged(mods) = &win_event {
                        current_modifiers = convert_modifiers(&mods.state());
                    }

                    if let WinitWindowEvent::CursorMoved { position, .. } = &win_event {
                        let new_pos = (
                            position.x as f32 / scale_factor,
                            position.y as f32 / scale_factor,
                        );
                        if let Some(halcyon_event) = convert_window_event(
                            &win_event,
                            scale_factor,
                            last_cursor_pos,
                            current_modifiers,
                        ) {
                            match halcyon_event {
                                HalcyonEvent::RawInput(raw) => {
                                    input_fusion.process_raw(raw, &mut fused_events);
                                    for fused in fused_events.drain(..) {
                                        event_router.route_input_event(
                                            &mut widget_tree,
                                            fused,
                                            Some(root),
                                        );
                                    }
                                    window.request_redraw();
                                }
                                HalcyonEvent::Window(_) => {}
                            }
                        }
                        last_cursor_pos = new_pos;
                    } else if let Some(halcyon_event) = convert_window_event(
                        &win_event,
                        scale_factor,
                        last_cursor_pos,
                        current_modifiers,
                    ) {
                        match halcyon_event {
                            HalcyonEvent::RawInput(raw) => {
                                input_fusion.process_raw(raw, &mut fused_events);
                                for fused in fused_events.drain(..) {
                                    event_router.route_input_event(
                                        &mut widget_tree,
                                        fused,
                                        Some(root),
                                    );
                                }
                                window.request_redraw();
                            }
                            HalcyonEvent::Window(_) => {}
                        }
                    }

                    match win_event {
                        WinitWindowEvent::CloseRequested => {
                            elwt.exit();
                        }
                        WinitWindowEvent::Resized(size) => {
                            renderer.resize(size.width, size.height);
                            ticker.notify_reason(FrameReason::Forced); // Resize always forces a frame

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

                            // RFC-HAL-041/042: Canonical frame timing (begin_frame calls Instant::now internally)
                            let frame_time = ticker.begin_frame();

                            // RFC-HAL-088 Stage 3: Update scroll animations BEFORE event routing
                            let dt_secs = frame_time.dt.as_secs_f32();
                            widget_tree.update_scroll_animations(dt_secs);

                            // RFC-HAL-088 Stage 3: Recompute positions and viewports for hit-testing
                            compute_absolute_positions(&mut widget_tree, root, Point::zero());
                            compute_absolute_paint_rects(&mut widget_tree, root, Point::zero());
                            widget_tree.compute_viewports(root);

                            // Now route events with current viewports
                            input_fusion.process_frame(&frame_time, &mut ticker, &mut fused_events);
                            for fused in fused_events.drain(..) {
                                event_router.route_input_event(&mut widget_tree, fused, Some(root));
                            }

                            // RFC-HAL-086 Stage 12: Signal animation when scroll needs continuous frames
                            if widget_tree.any_scroll_needs_animation() {
                                ticker.notify_reason(FrameReason::Animation);
                            }

                            // RFC-HAL-043 Phase 4: Skip render when throttled (idle + interval not met)
                            if ticker.should_throttle(frame_time.now) {
                                return;
                            }

                            // RFC-HAL-042 Phase-2: Canonical layout + paint + render
                            run_single_frame(
                                &mut widget_tree,
                                root,
                                constraints,
                                &theme,
                                &mut renderer,
                            );

                            // RFC-HAL-043: Mark that we actually rendered
                            ticker.mark_rendered(frame_time.now);
                        }
                        _ => {}
                    }
                }
                WinitEvent::NewEvents(StartCause::Init) => {
                    // Request initial redraw immediately on startup to avoid white flash
                    window.request_redraw();
                }
                WinitEvent::AboutToWait => {
                    if renderer.is_focused() {
                        window.request_redraw();
                    }
                }
                _ => {}
            }
        })
        .unwrap();
}

fn build_legends() -> WidgetTree {
    let mut tree = WidgetTree::new();

    // FIX #5: Root is constructed as Container DIRECTLY, not replaced later
    // 1. Create root as Container (with placeholder child NodeId(0))
    let root = tree.create_root(
        Box::new(Container::new(NodeId(0), 8.0).with_background(Color::from_hex(0x1a1a1a))),
        None,
        0,
    );

    // 2. Create ScrollArea AFTER Container (with placeholder content NodeId(0))
    let scroll_area = tree.add_child(root, Box::new(ScrollArea::new(NodeId(0))), None, 0);

    // 3. Main vertical column to stack all sections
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
    // SECTION 2: Two Legends side-by-side
    // ========================================================================
    build_section2(&mut tree, main_column);

    // ========================================================================
    // SECTION 3: Nested Legends
    // ========================================================================
    build_section3(&mut tree, main_column);

    // FIX #5: Update scroll_area with correct content NodeId
    let (temp, _, _) = tree.take_widget(scroll_area).unwrap();
    drop(temp);
    tree.restore_widget(
        scroll_area,
        Box::new(ScrollArea::new(main_column)),
        RectF::zero(),
    );

    // FIX #5: Update root Container with correct child (scroll_area)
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
