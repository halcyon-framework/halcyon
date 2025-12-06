// FlowGrid Layouts - Demonstrates horizontal section arrangements
// Tests FlowGrids appearing side-by-side using Flex row + wrap

use halcyon::core::app::{
    EngineTicker, FrameReason, compute_absolute_paint_rects, compute_absolute_positions,
    run_single_frame,
};
use halcyon::core::event::Modifiers;
use halcyon::core::event_router::EventRouter;
use halcyon::core::input_fusion::InputFusion;
use halcyon::core::layout::{FlexParams, Justification};
use halcyon::platform::window::{HalcyonEvent, convert_modifiers, convert_window_event};
use halcyon::prelude::*;
use halcyon::utils::math::Point;
use std::sync::Arc;
use std::time::Instant;
use winit::event::{Event as WinitEvent, StartCause, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

const WINDOW_WIDTH: f32 = 1000.0;
const WINDOW_HEIGHT: f32 = 900.0;
const GUTTER: f32 = 8.0;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(
        &event_loop,
        "FlowGrid Layouts - Horizontal Arrangements",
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

    let mut widget_tree = build_layouts();
    let root = widget_tree.root.unwrap();

    let mut event_router = EventRouter::new();
    let mut input_fusion = InputFusion::new();
    let mut ticker = EngineTicker::new(Instant::now());
    let mut fused_events = Vec::new();
    let mut last_cursor_pos = (0.0, 0.0);
    let mut current_modifiers = Modifiers::default();

    println!("=== FlowGrid Layouts ===");
    println!("Demonstrates horizontal FlowGrid arrangements:");
    println!("1. Two FlowGrids side-by-side");
    println!("2. Triple section row (wraps when narrow)");
    println!("3. One wide + one narrow (proportional)");
    println!("4. Nested FlowGrid inside row");
    println!("5. FlowGrid-of-FlowGrids");
    println!("Resize window to see wrap behavior");
    println!("=========================");

    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Wait);

            match event {
                WinitEvent::WindowEvent {
                    event: win_event, ..
                } => {
                    // Track focus state in renderer to skip rendering when unfocused
                    // (avoids macOS/Metal 1-second throttle on get_current_texture)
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
                        // Convert event first, then update position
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

fn build_layouts() -> WidgetTree {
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
    // SECTION 1: Two FlowGrids Side-by-Side
    // ========================================================================
    add_section_header(&mut tree, main_column, "Section 1 - Horizontal Pair");

    let section1_row = tree.add_child(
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

    // Left: Elastic FlowGrid
    let left_container = tree.add_child(
        section1_row,
        Box::new(
            Container::new(NodeId(0), 4.0)
                .with_background(Color::from_hex(0x2a2a2a))
                .with_radius(4.0),
        ),
        None,
        0,
    );

    let left_grid = tree.add_child(
        left_container,
        Box::new(FlowGrid::new(80.0).with_spacing(4.0)),
        None,
        0,
    );

    for i in 1..=6 {
        add_elastic_button(&mut tree, left_grid, &format!("L{}", i), i);
    }

    // Update left container
    let (temp, _, _) = tree.take_widget(left_container).unwrap();
    drop(temp);
    tree.restore_widget(
        left_container,
        Box::new(
            Container::new(left_grid, 4.0)
                .with_background(Color::from_hex(0x2a2a2a))
                .with_radius(4.0),
        ),
        RectF::zero(),
    );

    // Set flex params for elastic left
    tree.set_flex(
        left_container,
        FlexParams {
            grow: 1.0,
            shrink: 1.0,
            basis: 200.0,
        },
    );

    // Right: Fixed tile grid
    let right_container = tree.add_child(
        section1_row,
        Box::new(
            Container::new(NodeId(0), 4.0)
                .with_background(Color::from_hex(0x2a3a2a))
                .with_radius(4.0),
        ),
        None,
        0,
    );

    let right_grid = tree.add_child(
        right_container,
        Box::new(
            Flex::row()
                .with_wrap()
                .with_spacing(4.0)
                .with_justify_content(Justification::Center),
        ),
        None,
        0,
    );

    for i in 1..=4 {
        add_fixed_tile(
            &mut tree,
            right_grid,
            &format!("R{}", i),
            80.0,
            50.0,
            100 + i,
        );
    }

    // Update right container
    let (temp, _, _) = tree.take_widget(right_container).unwrap();
    drop(temp);
    tree.restore_widget(
        right_container,
        Box::new(
            Container::new(right_grid, 4.0)
                .with_background(Color::from_hex(0x2a3a2a))
                .with_radius(4.0),
        ),
        RectF::zero(),
    );

    // Right is fixed width
    tree.set_flex(
        right_container,
        FlexParams {
            grow: 0.0,
            shrink: 0.0,
            basis: 180.0,
        },
    );

    // ========================================================================
    // SECTION 2: Triple Section Row (wraps when narrow)
    // ========================================================================
    add_section_header(&mut tree, main_column, "Section 2 - Triple Row (Wraps)");

    let section2_row = tree.add_child(
        main_column,
        Box::new(
            Flex::row()
                .with_wrap()
                .with_spacing(GUTTER)
                .with_align_items(Alignment::Stretch),
        ),
        None,
        0,
    );

    // Three FlowGrids with min width 250px each
    let colors = [0x2a2a3a, 0x3a2a2a, 0x2a3a3a];
    for (idx, &bg_color) in colors.iter().enumerate() {
        let panel = tree.add_child(
            section2_row,
            Box::new(
                Container::new(NodeId(0), 4.0)
                    .with_background(Color::from_hex(bg_color))
                    .with_radius(4.0),
            ),
            None,
            0,
        );

        let grid = tree.add_child(
            panel,
            Box::new(FlowGrid::new(70.0).with_spacing(4.0)),
            None,
            0,
        );

        for i in 1..=4 {
            add_elastic_button(
                &mut tree,
                grid,
                &format!("P{}-{}", idx + 1, i),
                200 + idx * 10 + i,
            );
        }

        // Update panel
        let (temp, _, _) = tree.take_widget(panel).unwrap();
        drop(temp);
        tree.restore_widget(
            panel,
            Box::new(
                Container::new(grid, 4.0)
                    .with_background(Color::from_hex(bg_color))
                    .with_radius(4.0),
            ),
            RectF::zero(),
        );

        // Each panel has min width 250px and grows equally
        tree.set_flex(
            panel,
            FlexParams {
                grow: 1.0,
                shrink: 1.0,
                basis: 250.0,
            },
        );
    }

    // ========================================================================
    // SECTION 3: One Wide + One Narrow
    // ========================================================================
    add_section_header(&mut tree, main_column, "Section 3 - Wide + Narrow");

    let section3_row = tree.add_child(
        main_column,
        Box::new(
            Flex::row()
                .with_wrap()
                .with_spacing(GUTTER)
                .with_align_items(Alignment::Stretch),
        ),
        None,
        0,
    );

    // Wide section: grows to fill
    let wide_container = tree.add_child(
        section3_row,
        Box::new(
            Container::new(NodeId(0), 4.0)
                .with_background(Color::from_hex(0x3a3a2a))
                .with_radius(4.0),
        ),
        None,
        0,
    );

    let wide_grid = tree.add_child(
        wide_container,
        Box::new(FlowGrid::new(90.0).with_spacing(4.0)),
        None,
        0,
    );

    for i in 1..=8 {
        add_elastic_button(&mut tree, wide_grid, &format!("Wide {}", i), 300 + i);
    }

    let (temp, _, _) = tree.take_widget(wide_container).unwrap();
    drop(temp);
    tree.restore_widget(
        wide_container,
        Box::new(
            Container::new(wide_grid, 4.0)
                .with_background(Color::from_hex(0x3a3a2a))
                .with_radius(4.0),
        ),
        RectF::zero(),
    );

    tree.set_flex(
        wide_container,
        FlexParams {
            grow: 1.0,
            shrink: 1.0,
            basis: 300.0,
        },
    );

    // Narrow section: fixed 200px width
    let narrow_container = tree.add_child(
        section3_row,
        Box::new(
            Container::new(NodeId(0), 4.0)
                .with_background(Color::from_hex(0x2a3a4a))
                .with_radius(4.0)
                .with_width(200.0),
        ),
        None,
        0,
    );

    let narrow_grid = tree.add_child(
        narrow_container,
        Box::new(FlowGrid::new(80.0).with_spacing(4.0)),
        None,
        0,
    );

    for i in 1..=3 {
        add_elastic_button(&mut tree, narrow_grid, &format!("N{}", i), 350 + i);
    }

    let (temp, _, _) = tree.take_widget(narrow_container).unwrap();
    drop(temp);
    tree.restore_widget(
        narrow_container,
        Box::new(
            Container::new(narrow_grid, 4.0)
                .with_background(Color::from_hex(0x2a3a4a))
                .with_radius(4.0)
                .with_width(200.0),
        ),
        RectF::zero(),
    );

    // ========================================================================
    // SECTION 4: Nested FlowGrid inside Row
    // ========================================================================
    add_section_header(&mut tree, main_column, "Section 4 - Nested FlowGrids");

    let section4_row = tree.add_child(
        main_column,
        Box::new(
            Flex::row()
                .with_wrap()
                .with_spacing(GUTTER)
                .with_align_items(Alignment::Stretch),
        ),
        None,
        0,
    );

    // Two nested FlowGrid containers
    for outer_idx in 1..=2 {
        let outer_container = tree.add_child(
            section4_row,
            Box::new(
                Container::new(NodeId(0), 8.0)
                    .with_background(Color::from_hex(if outer_idx == 1 {
                        0x2a2a4a
                    } else {
                        0x4a2a2a
                    }))
                    .with_radius(6.0),
            ),
            None,
            0,
        );

        // Inner column with label + FlowGrid
        let inner_column = tree.add_child(
            outer_container,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            0,
        );

        // Add inner label
        tree.add_child(
            inner_column,
            Box::new(
                Label::new(&format!("Nested {}", outer_idx))
                    .with_size(12.0)
                    .with_color(Color::from_hex(0xaaaaaa)),
            ),
            None,
            0,
        );

        let inner_grid = tree.add_child(
            inner_column,
            Box::new(FlowGrid::new(60.0).with_spacing(4.0)),
            None,
            0,
        );

        for i in 1..=6 {
            add_elastic_button(
                &mut tree,
                inner_grid,
                &format!("{}-{}", outer_idx, i),
                400 + outer_idx * 10 + i,
            );
        }

        // Update outer container
        let (temp, _, _) = tree.take_widget(outer_container).unwrap();
        drop(temp);
        tree.restore_widget(
            outer_container,
            Box::new(
                Container::new(inner_column, 8.0)
                    .with_background(Color::from_hex(if outer_idx == 1 {
                        0x2a2a4a
                    } else {
                        0x4a2a2a
                    }))
                    .with_radius(6.0),
            ),
            RectF::zero(),
        );

        tree.set_flex(
            outer_container,
            FlexParams {
                grow: 1.0,
                shrink: 1.0,
                basis: 200.0,
            },
        );
    }

    // ========================================================================
    // SECTION 5: FlowGrid-of-FlowGrids
    // ========================================================================
    add_section_header(&mut tree, main_column, "Section 5 - FlowGrid of FlowGrids");

    let section5_grid = tree.add_child(
        main_column,
        Box::new(FlowGrid::new(200.0).with_spacing(GUTTER)),
        None,
        0,
    );

    // Each item in the outer FlowGrid is itself a FlowGrid container
    for outer_idx in 1..=4 {
        let item_container = tree.add_child(
            section5_grid,
            Box::new(
                Container::new(NodeId(0), 6.0)
                    .with_background(Color::from_hex(0x3a3a3a))
                    .with_radius(4.0),
            ),
            None,
            0,
        );

        let inner_column = tree.add_child(
            item_container,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            0,
        );

        // Label for inner grid
        tree.add_child(
            inner_column,
            Box::new(
                Label::new(&format!("Grid {}", outer_idx))
                    .with_size(11.0)
                    .with_color(Color::from_hex(0x888888)),
            ),
            None,
            0,
        );

        let inner_grid = tree.add_child(
            inner_column,
            Box::new(FlowGrid::new(50.0).with_spacing(2.0)),
            None,
            0,
        );

        for i in 1..=4 {
            add_small_button(
                &mut tree,
                inner_grid,
                &format!("{}", i),
                500 + outer_idx * 10 + i,
            );
        }

        // Update item container
        let (temp, _, _) = tree.take_widget(item_container).unwrap();
        drop(temp);
        tree.restore_widget(
            item_container,
            Box::new(
                Container::new(inner_column, 6.0)
                    .with_background(Color::from_hex(0x3a3a3a))
                    .with_radius(4.0),
            ),
            RectF::zero(),
        );
    }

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
        Box::new(Label::new(text).with_size(10.0).with_color(Color::WHITE)),
        None,
        0,
    );

    let (temp, _, _) = tree.take_widget(button).unwrap();
    drop(temp);
    tree.restore_widget(
        button,
        Box::new(Button::new(label).with_padding(4.0).on_click(move || {
            println!("CLICK: {} (id={})", text_owned, id);
        })),
        RectF::zero(),
    );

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

// Helper: Add small button for nested grids
fn add_small_button(tree: &mut WidgetTree, parent: NodeId, text: &str, id: usize) {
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
        Box::new(Label::new(text).with_size(10.0).with_color(Color::WHITE)),
        None,
        0,
    );

    let (temp, _, _) = tree.take_widget(button).unwrap();
    drop(temp);
    tree.restore_widget(
        button,
        Box::new(Button::new(label).with_padding(4.0).on_click(move || {
            println!("CLICK: {} (id={})", text_owned, id);
        })),
        RectF::zero(),
    );

    let (temp, _, _) = tree.take_widget(container).unwrap();
    drop(temp);
    tree.restore_widget(
        container,
        Box::new(Container::new(button, 0.0).with_height(28.0)),
        RectF::zero(),
    );
}
