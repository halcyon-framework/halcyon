// RFC-HAL-101 Stage-4: TextField Demo
// Validates: proper caret timing via EngineTicker, vertical alignment
// NO selection, NO editing

use halcyon::core::app::{EngineTicker, FrameReason, run_single_frame};
use halcyon::core::event::KeyCode;
use halcyon::core::event_router::EventRouter;
use halcyon::core::input_fusion::InputFusion;
use halcyon::platform::window::{HalcyonEvent, convert_modifiers, convert_window_event};
use halcyon::prelude::*;
use std::sync::Arc;
use std::time::Instant;
use winit::event::{Event as WinitEvent, StartCause, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== TextField Stage-4 Demo ===");
    println!("Click the TextField to focus it (caret visible, blinking)");
    println!("Caret blink driven by EngineTicker, not Instant in paint");
    println!("Press Escape to exit");
    println!("==============================\n");

    let event_loop = create_event_loop();
    let window_obj = Window::new(&event_loop, "TextField Demo", 600, 200);
    let scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    let physical_size = window.inner_size();
    let mut renderer = pollster::block_on(WgpuRenderer::new(
        window.clone(),
        physical_size.width,
        physical_size.height,
    ));

    let theme = Theme::dark();
    let window_width = 600.0;
    let window_height = 200.0;

    let mut widget_tree = build_demo_tree();
    let root = widget_tree.root.unwrap();

    let mut event_router = EventRouter::new();
    let mut input_fusion = InputFusion::new();
    let mut ticker = EngineTicker::new(Instant::now());
    let mut fused_events = Vec::new();
    let mut last_cursor_pos = (0.0, 0.0);
    let mut current_modifiers = Modifiers::default();

    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Wait);

            match event {
                WinitEvent::WindowEvent {
                    event: win_event, ..
                } => {
                    // Track focus state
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

                    // Handle cursor movement
                    if let WinitWindowEvent::CursorMoved { position, .. } = &win_event {
                        let new_pos = (
                            position.x as f32 / scale_factor,
                            position.y as f32 / scale_factor,
                        );
                        if let Some(HalcyonEvent::RawInput(raw)) = convert_window_event(
                            &win_event,
                            scale_factor,
                            last_cursor_pos,
                            current_modifiers,
                        ) {
                            input_fusion.process_raw(raw, &mut fused_events);
                            // RFC-HAL-101 Stage-4: Set frame time for caret blinking
                            event_router.set_frame_time_ms(ticker.frame_time_ms(Instant::now()));
                            for fused in fused_events.drain(..) {
                                event_router.route_input_event(&mut widget_tree, fused, Some(root));
                            }
                        }
                        last_cursor_pos = new_pos;
                        window.request_redraw();
                    } else if let Some(halcyon_event) = convert_window_event(
                        &win_event,
                        scale_factor,
                        last_cursor_pos,
                        current_modifiers,
                    ) {
                        match halcyon_event {
                            HalcyonEvent::RawInput(raw) => {
                                input_fusion.process_raw(raw, &mut fused_events);
                                // RFC-HAL-101 Stage-4: Set frame time for caret blinking
                                event_router
                                    .set_frame_time_ms(ticker.frame_time_ms(Instant::now()));
                                for fused in fused_events.drain(..) {
                                    // Exit on Escape
                                    if let FusedInputEvent::KeyDown { key_code, .. } = &fused {
                                        if matches!(key_code, KeyCode::Escape) {
                                            println!("Escape pressed, exiting...");
                                            elwt.exit();
                                            return;
                                        }
                                    }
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
                            ticker.notify_reason(FrameReason::Forced);
                            window.request_redraw();
                        }
                        WinitWindowEvent::RedrawRequested => {
                            let constraints =
                                Constraints::loose(Size::new(window_width, window_height));

                            let frame_time = ticker.begin_frame();
                            input_fusion.process_frame(&frame_time, &mut ticker, &mut fused_events);
                            // RFC-HAL-101 Stage-4: Set frame time for caret blinking
                            event_router.set_frame_time_ms(ticker.frame_time_ms(frame_time.now));
                            for fused in fused_events.drain(..) {
                                event_router.route_input_event(&mut widget_tree, fused, Some(root));
                            }

                            if ticker.should_throttle(frame_time.now) {
                                return;
                            }

                            run_single_frame(
                                &mut widget_tree,
                                root,
                                constraints,
                                &theme,
                                &mut renderer,
                            );
                            ticker.mark_rendered(frame_time.now);
                        }
                        _ => {}
                    }
                }
                WinitEvent::NewEvents(StartCause::Init) => {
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

fn build_demo_tree() -> WidgetTree {
    let mut tree = WidgetTree::new();

    // Root: vertical Flex column with padding
    let col = Box::new(Flex::column().with_spacing(16.0));
    let root = tree.create_root(col, None, 0);

    // Top spacer for vertical centering
    tree.add_child(root, Box::new(FlexSpacer::new()), None, 0);

    // Create a row to hold the text field with horizontal margins
    let row = Box::new(Flex::row().with_spacing(0.0));
    let row_node = tree.add_child(root, row, None, 1);

    // Left margin
    tree.add_child(row_node, Box::new(FixedSpacer::horizontal(32.0)), None, 0);

    // TextField
    let text_field = Box::new(TextField::new().with_placeholder("Enter text..."));
    tree.add_child(row_node, text_field, None, 1);

    // Right margin
    tree.add_child(row_node, Box::new(FixedSpacer::horizontal(32.0)), None, 2);

    // Bottom spacer for vertical centering
    tree.add_child(root, Box::new(FlexSpacer::new()), None, 2);

    // Info label at bottom
    tree.add_child(
        root,
        Box::new(Label::new(
            "Stage-4: Caret via EngineTicker | Escape to exit",
        )),
        None,
        3,
    );

    // Bottom padding
    tree.add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 4);

    tree
}
