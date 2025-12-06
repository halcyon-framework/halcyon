// FlowGrid Megatest - Multiple constraint behaviors demonstration
// Tests various FlowGrid and Container constraint combinations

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

const WINDOW_WIDTH: f32 = 900.0;
const WINDOW_HEIGHT: f32 = 800.0;
const GUTTER: f32 = 8.0;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(
        &event_loop,
        "FlowGrid Megatest - Constraint Behaviors",
        WINDOW_WIDTH as u32,
        WINDOW_HEIGHT as u32,
    );
    let scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    // RFC-HAL-024: Pass physical size to renderer
    let physical_size = window.inner_size();
    let mut renderer = pollster::block_on(WgpuRenderer::new(
        window.clone(),
        physical_size.width,
        physical_size.height,
    ));

    let theme = Theme::dark();

    let mut widget_tree = build_megatest();
    let root = widget_tree.root.unwrap();

    let mut event_router = EventRouter::new();
    let mut input_fusion = InputFusion::new();
    let mut ticker = EngineTicker::new(Instant::now());
    let mut fused_events = Vec::new();
    let mut last_cursor_pos = (0.0, 0.0);
    let mut current_modifiers = Modifiers::default();

    println!("=== FlowGrid Megatest ===");
    println!("Demonstrates 5 different constraint behaviors:");
    println!("1. Responsive Elastic - items stretch to fill");
    println!("2. Fixed Tiles - fixed width AND height");
    println!("3. Fixed Width Only - natural height from content");
    println!("4. Min Width Only - standard FlowGrid behavior");
    println!("5. Mixed Constraints - various combinations");
    println!("Resize window to see different behaviors");
    println!("===========================");

    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Wait);

            match event {
                WinitEvent::WindowEvent {
                    event: win_event, ..
                } => {
                    // Track focus state for macOS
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

                    // Update cursor position for delta calculation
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

                            // Recompute logical constraints from new physical size
                            let scale = renderer.scale_factor();
                            let logical_w = size.width as f32 / scale;
                            let logical_h = size.height as f32 / scale;
                            let constraints = Constraints::loose(Size::new(logical_w, logical_h));

                            // Re-run layout with new constraints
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
                            // Use actual window size for constraints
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

fn build_megatest() -> WidgetTree {
    let mut tree = WidgetTree::new();

    // Create a placeholder root first
    let root = tree.create_root(Box::new(Label::new("")), None, 0);

    // Create ScrollArea - no fixed viewport, will use constraints
    let scroll_area = tree.add_child(root, Box::new(ScrollArea::new(NodeId(0))), None, 0);

    // Create vertical Flex::column to stack all sections
    let main_column = tree.add_child(
        scroll_area,
        Box::new(Flex::column().with_spacing(16.0)),
        None,
        0,
    );

    // ========================================================================
    // SECTION 1: Responsive Elastic FlowGrid
    // ========================================================================
    add_section_header(
        &mut tree,
        main_column,
        "Section 1 - Responsive Elastic FlowGrid",
    );

    let section1_grid = tree.add_child(
        main_column,
        Box::new(FlowGrid::new(100.0).with_spacing(GUTTER)),
        None,
        0,
    );

    for i in 1..=8 {
        add_elastic_button(&mut tree, section1_grid, &format!("Elastic {}", i), i);
    }

    // ========================================================================
    // SECTION 2: Fixed Tile Grid (fixed width AND height)
    // ========================================================================
    add_section_header(
        &mut tree,
        main_column,
        "Section 2 - Fixed Tile Grid (100x60)",
    );

    let section2_grid = tree.add_child(
        main_column,
        Box::new(
            Flex::row()
                .with_wrap()
                .with_spacing(GUTTER)
                .with_align_items(Alignment::Start),
        ),
        None,
        0,
    );

    for i in 1..=10 {
        add_fixed_tile(
            &mut tree,
            section2_grid,
            &format!("Tile {}", i),
            100.0,
            60.0,
            i,
        );
    }

    // ========================================================================
    // SECTION 3: Fixed Width Only (natural height from content)
    // ========================================================================
    add_section_header(
        &mut tree,
        main_column,
        "Section 3 - Fixed Width Only (120px)",
    );

    let section3_grid = tree.add_child(
        main_column,
        Box::new(
            Flex::row()
                .with_wrap()
                .with_spacing(GUTTER)
                .with_align_items(Alignment::Start),
        ),
        None,
        0,
    );

    for i in 1..=8 {
        add_fixed_width_button(&mut tree, section3_grid, &format!("Width {}", i), 120.0, i);
    }

    // ========================================================================
    // SECTION 4: Min Width Only (standard FlowGrid behavior)
    // ========================================================================
    add_section_header(
        &mut tree,
        main_column,
        "Section 4 - Min Width Only (80px basis)",
    );

    let section4_grid = tree.add_child(
        main_column,
        Box::new(FlowGrid::new(80.0).with_spacing(GUTTER)),
        None,
        0,
    );

    for i in 1..=12 {
        add_elastic_button(&mut tree, section4_grid, &format!("Min {}", i), i + 100);
    }

    // ========================================================================
    // SECTION 5: Mixed Constraints Grid
    // ========================================================================
    add_section_header(&mut tree, main_column, "Section 5 - Mixed Constraints");

    let section5_grid = tree.add_child(
        main_column,
        Box::new(
            Flex::row()
                .with_wrap()
                .with_spacing(GUTTER)
                .with_align_items(Alignment::Start),
        ),
        None,
        0,
    );

    // Fixed width items
    add_fixed_width_button(&mut tree, section5_grid, "FW 100", 100.0, 201);
    add_fixed_width_button(&mut tree, section5_grid, "FW 150", 150.0, 202);

    // Fixed height items (with grow)
    add_fixed_height_button(&mut tree, section5_grid, "FH 40", 40.0, 203);
    add_fixed_height_button(&mut tree, section5_grid, "FH 60", 60.0, 204);

    // Fixed tile items
    add_fixed_tile(&mut tree, section5_grid, "80x50", 80.0, 50.0, 205);
    add_fixed_tile(&mut tree, section5_grid, "120x70", 120.0, 70.0, 206);

    // Elastic items with basis
    add_elastic_with_basis(&mut tree, section5_grid, "Grow 1", 100.0, 1.0, 207);
    add_elastic_with_basis(&mut tree, section5_grid, "Grow 2", 100.0, 2.0, 208);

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

// Helper: Add section header label
fn add_section_header(tree: &mut WidgetTree, parent: NodeId, text: &str) {
    let header_container = tree.add_child(
        parent,
        Box::new(
            Container::new(NodeId(0), 8.0)
                .with_background(Color::from_hex(0x333333))
                .with_radius(4.0),
        ),
        None,
        0,
    );

    let header_label = tree.add_child(
        header_container,
        Box::new(
            Label::new(text)
                .with_size(16.0)
                .with_color(Color::from_hex(0xffffff)),
        ),
        None,
        0,
    );

    // Update container with correct child
    let (temp, _, _) = tree.take_widget(header_container).unwrap();
    drop(temp);
    tree.restore_widget(
        header_container,
        Box::new(
            Container::new(header_label, 8.0)
                .with_background(Color::from_hex(0x333333))
                .with_radius(4.0),
        ),
        RectF::zero(),
    );
}

// Helper: Add elastic button (for FlowGrid - stretches to fill)
fn add_elastic_button(tree: &mut WidgetTree, parent: NodeId, text: &str, id: usize) {
    let text_owned = text.to_string();
    let container = tree.add_child(parent, Box::new(Container::new(NodeId(0), 0.0)), None, 0);

    let button = tree.add_child(
        container,
        Box::new(Button::new(NodeId(0)).with_padding(8.0)),
        None,
        0,
    );

    let label = tree.add_child(
        button,
        Box::new(Label::new(text).with_size(12.0).with_color(Color::WHITE)),
        None,
        0,
    );

    // Update button with correct child
    let (temp, _, _) = tree.take_widget(button).unwrap();
    drop(temp);
    tree.restore_widget(
        button,
        Box::new(Button::new(label).with_padding(8.0).on_click(move || {
            println!("CLICK: {} (id={})", text_owned, id);
        })),
        RectF::zero(),
    );

    // Update container with button and fixed height for uniform look
    let (temp, _, _) = tree.take_widget(container).unwrap();
    drop(temp);
    tree.restore_widget(
        container,
        Box::new(Container::new(button, 0.0).with_height(40.0)),
        RectF::zero(),
    );
}

// Helper: Add fixed tile (fixed width AND height)
fn add_fixed_tile(
    tree: &mut WidgetTree,
    parent: NodeId,
    text: &str,
    width: f32,
    height: f32,
    id: usize,
) {
    let text_owned = text.to_string();
    let container = tree.add_child(parent, Box::new(Container::new(NodeId(0), 0.0)), None, 0);

    let button = tree.add_child(
        container,
        Box::new(Button::new(NodeId(0)).with_padding(4.0)),
        None,
        0,
    );

    let label = tree.add_child(
        button,
        Box::new(Label::new(text).with_size(11.0).with_color(Color::WHITE)),
        None,
        0,
    );

    // Update button with correct child
    let (temp, _, _) = tree.take_widget(button).unwrap();
    drop(temp);
    tree.restore_widget(
        button,
        Box::new(Button::new(label).with_padding(4.0).on_click(move || {
            println!("CLICK: {} (id={})", text_owned, id);
        })),
        RectF::zero(),
    );

    // Update container with fixed width AND height
    let (temp, _, _) = tree.take_widget(container).unwrap();
    drop(temp);
    tree.restore_widget(
        container,
        Box::new(
            Container::new(button, 0.0)
                .with_width(width)
                .with_height(height),
        ),
        RectF::zero(),
    );
}

// Helper: Add fixed width button (natural height)
fn add_fixed_width_button(
    tree: &mut WidgetTree,
    parent: NodeId,
    text: &str,
    width: f32,
    id: usize,
) {
    let text_owned = text.to_string();
    let container = tree.add_child(parent, Box::new(Container::new(NodeId(0), 0.0)), None, 0);

    let button = tree.add_child(
        container,
        Box::new(Button::new(NodeId(0)).with_padding(8.0)),
        None,
        0,
    );

    let label = tree.add_child(
        button,
        Box::new(Label::new(text).with_size(12.0).with_color(Color::WHITE)),
        None,
        0,
    );

    // Update button with correct child
    let (temp, _, _) = tree.take_widget(button).unwrap();
    drop(temp);
    tree.restore_widget(
        button,
        Box::new(Button::new(label).with_padding(8.0).on_click(move || {
            println!("CLICK: {} (id={})", text_owned, id);
        })),
        RectF::zero(),
    );

    // Update container with fixed width only
    let (temp, _, _) = tree.take_widget(container).unwrap();
    drop(temp);
    tree.restore_widget(
        container,
        Box::new(Container::new(button, 0.0).with_width(width)),
        RectF::zero(),
    );
}

// Helper: Add fixed height button (with grow for width)
fn add_fixed_height_button(
    tree: &mut WidgetTree,
    parent: NodeId,
    text: &str,
    height: f32,
    id: usize,
) {
    let text_owned = text.to_string();
    let container = tree.add_child(parent, Box::new(Container::new(NodeId(0), 0.0)), None, 0);

    let button = tree.add_child(
        container,
        Box::new(Button::new(NodeId(0)).with_padding(8.0)),
        None,
        0,
    );

    let label = tree.add_child(
        button,
        Box::new(Label::new(text).with_size(12.0).with_color(Color::WHITE)),
        None,
        0,
    );

    // Update button with correct child
    let (temp, _, _) = tree.take_widget(button).unwrap();
    drop(temp);
    tree.restore_widget(
        button,
        Box::new(Button::new(label).with_padding(8.0).on_click(move || {
            println!("CLICK: {} (id={})", text_owned, id);
        })),
        RectF::zero(),
    );

    // Update container with fixed height only
    let (temp, _, _) = tree.take_widget(container).unwrap();
    drop(temp);
    tree.restore_widget(
        container,
        Box::new(Container::new(button, 0.0).with_height(height)),
        RectF::zero(),
    );

    // Set flex params for grow behavior
    tree.set_flex(
        container,
        FlexParams {
            grow: 1.0,
            shrink: 1.0,
            basis: 80.0,
        },
    );
}

// Helper: Add elastic button with custom basis and grow
fn add_elastic_with_basis(
    tree: &mut WidgetTree,
    parent: NodeId,
    text: &str,
    basis: f32,
    grow: f32,
    id: usize,
) {
    let text_owned = text.to_string();
    let container = tree.add_child(parent, Box::new(Container::new(NodeId(0), 0.0)), None, 0);

    let button = tree.add_child(
        container,
        Box::new(Button::new(NodeId(0)).with_padding(8.0)),
        None,
        0,
    );

    let label = tree.add_child(
        button,
        Box::new(Label::new(text).with_size(12.0).with_color(Color::WHITE)),
        None,
        0,
    );

    // Update button with correct child
    let (temp, _, _) = tree.take_widget(button).unwrap();
    drop(temp);
    tree.restore_widget(
        button,
        Box::new(Button::new(label).with_padding(8.0).on_click(move || {
            println!("CLICK: {} (id={})", text_owned, id);
        })),
        RectF::zero(),
    );

    // Update container with fixed height
    let (temp, _, _) = tree.take_widget(container).unwrap();
    drop(temp);
    tree.restore_widget(
        container,
        Box::new(Container::new(button, 0.0).with_height(40.0)),
        RectF::zero(),
    );

    // Set custom flex params
    tree.set_flex(
        container,
        FlexParams {
            grow,
            shrink: 1.0,
            basis,
        },
    );
}
