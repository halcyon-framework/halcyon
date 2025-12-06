// FlowGrid Stress Test - 100 Buttons in a responsive grid
// Tests FlowGrid wrapping behavior as window width changes

use halcyon::core::app::{
    EngineTicker, FrameReason, compute_absolute_paint_rects, compute_absolute_positions,
    run_single_frame,
};
use halcyon::core::event::Modifiers;
use halcyon::core::event_router::EventRouter;
use halcyon::core::input_fusion::InputFusion;
use halcyon::platform::window::{HalcyonEvent, convert_modifiers, convert_window_event};
use halcyon::prelude::*;
use halcyon::utils::math::Point;
use std::sync::Arc;
use std::time::Instant;
use winit::event::{Event as WinitEvent, StartCause, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

const WINDOW_WIDTH: f32 = 800.0;
const WINDOW_HEIGHT: f32 = 600.0;
const NUM_BUTTONS: usize = 100;
const MIN_BUTTON_WIDTH: f32 = 120.0;
const GUTTER: f32 = 8.0;
const BUTTON_HEIGHT: f32 = 50.0;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(
        &event_loop,
        "FlowGrid Stress Test - 100 Buttons",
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

    let mut widget_tree = build_flow_grid();
    let root = widget_tree.root.unwrap();

    let mut event_router = EventRouter::new();
    let mut input_fusion = InputFusion::new();
    let mut ticker = EngineTicker::new(Instant::now());
    let mut fused_events = Vec::new();
    let mut last_cursor_pos = (0.0, 0.0);
    let mut current_modifiers = Modifiers::default();

    println!("=== FlowGrid Stress Test ===");
    println!(
        "{} buttons with min width {}px",
        NUM_BUTTONS, MIN_BUTTON_WIDTH
    );
    println!("Window: {}x{}", WINDOW_WIDTH, WINDOW_HEIGHT);
    println!("Resize window to see buttons reflow into different column counts");
    println!("==============================");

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

fn build_flow_grid() -> WidgetTree {
    let mut tree = WidgetTree::new();

    // Create a placeholder root first
    let root = tree.create_root(Box::new(Label::new("")), None, 0);

    // Create ScrollArea - no fixed viewport, will use constraints
    let scroll_area = tree.add_child(root, Box::new(ScrollArea::new(NodeId(0))), None, 0);

    // Create FlowGrid as the scrollable content
    let flow_grid = tree.add_child(
        scroll_area,
        Box::new(FlowGrid::new(MIN_BUTTON_WIDTH).with_spacing(GUTTER)),
        None,
        0,
    );

    // Create buttons directly in the FlowGrid
    for button_num in 1..=NUM_BUTTONS {
        // Create container to hold button with fixed height
        let container =
            tree.add_child(flow_grid, Box::new(Container::new(NodeId(0), 0.0)), None, 0);

        // Create button with label child
        let button = tree.add_child(
            container,
            Box::new(Button::new(NodeId(0)).with_padding(8.0)),
            None,
            0,
        );

        // Create label for button text
        let label = tree.add_child(
            button,
            Box::new(
                Label::new(&format!("Button {}", button_num))
                    .with_size(14.0)
                    .with_color(Color::WHITE),
            ),
            None,
            0,
        );

        // Update button with correct child
        let (temp, _, _) = tree.take_widget(button).unwrap();
        drop(temp);
        tree.restore_widget(
            button,
            Box::new(Button::new(label).with_padding(8.0).on_click(move || {
                println!("CLICK: Button {}", button_num);
            })),
            RectF::zero(),
        );

        // Update container with button and fixed height
        let (temp, _, _) = tree.take_widget(container).unwrap();
        drop(temp);
        tree.restore_widget(
            container,
            Box::new(Container::new(button, 0.0).with_height(BUTTON_HEIGHT)),
            RectF::zero(),
        );
    }

    // Update scroll_area with correct content NodeId
    let (temp, _, _) = tree.take_widget(scroll_area).unwrap();
    drop(temp);
    tree.restore_widget(
        scroll_area,
        Box::new(ScrollArea::new(flow_grid)),
        RectF::zero(),
    );

    // Replace root with scroll area container
    let (temp, _, _) = tree.take_widget(root).unwrap();
    drop(temp);
    tree.restore_widget(
        root,
        Box::new(Container::new(scroll_area, 0.0).with_background(Color::from_hex(0x1a1a1a))),
        RectF::new(0.0, 0.0, WINDOW_WIDTH, WINDOW_HEIGHT),
    );

    tree
}
