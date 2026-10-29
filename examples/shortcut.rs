// SPEC-HAL-033: Shortcut Demo Example
// Demonstrates keyboard shortcut registration and detection

#![allow(deprecated)]

use halcyon::compositor::{Compositor, SceneKey};
use halcyon::core::app::{EngineTicker, FrameReason, run_single_frame};
use halcyon::core::event::{
    FusedInputEvent, InteractionDomainState, KeyCode, Modifiers, ShortcutScope, WindowId,
};
use halcyon::core::event_router::EventRouter;
use halcyon::core::input_fusion::{InputFusion, KeyChord};
use halcyon::core::math::RectF;
use halcyon::platform::window::{HalcyonEvent, convert_modifiers, convert_window_event};
use halcyon::prelude::*;
use halcyon::renderer::DrawPlanBuilder;
use std::sync::Arc;
use std::time::Instant;
use winit::event::{Event as WinitEvent, StartCause, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(&event_loop, "Shortcut Demo", 500, 400);
    let scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    let physical_size = window.inner_size();
    let mut renderer = pollster::block_on(WgpuRenderer::new(
        window.clone(),
        physical_size.width,
        physical_size.height,
    ));

    // SPEC-HAL-081B: Multi-surface setup
    let wgpu_surface = renderer.create_surface_for_window(window.clone());
    let viewport = RectF::new(
        0.0,
        0.0,
        physical_size.width as f32 / scale_factor,
        physical_size.height as f32 / scale_factor,
    );
    let mut compositor = Compositor::new(viewport);
    let base_surface_id = compositor.create_surface(0, viewport, SceneKey::BASE);
    renderer
        .register_render_target(
            base_surface_id,
            wgpu_surface,
            (physical_size.width, physical_size.height),
            scale_factor,
        )
        .expect("SPEC-HAL-081B: Failed to register render target");

    // SPEC-HAL-084: DrawPlanBuilder owns Build phase
    let mut draw_plan_builder = DrawPlanBuilder::new();

    let theme = Theme::dark();

    let mut widget_tree = build_demo_widget();
    let root = widget_tree.root().unwrap();

    let mut event_router = EventRouter::new();
    let mut input_fusion = InputFusion::new();
    let mut ticker = EngineTicker::new(Instant::now());
    let mut fused_events = Vec::new();
    let mut last_cursor_pos = (0.0, 0.0);
    let mut current_modifiers = Modifiers::default();
    let mut domain_state = InteractionDomainState::new();
    let icon_registry = halcyon::core::icons::builtin_registry();

    // Register shortcuts
    let ctrl_s_id = input_fusion.register_shortcut(
        ShortcutScope::Global,
        KeyChord::new(
            KeyCode::Character('s'),
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
        ),
    );

    let ctrl_shift_p_id = input_fusion.register_shortcut(
        ShortcutScope::Global,
        KeyChord::new(
            KeyCode::Character('p'),
            Modifiers {
                ctrl: true,
                shift: true,
                ..Default::default()
            },
        ),
    );

    let ctrl_n_id = input_fusion.register_shortcut(
        ShortcutScope::Global,
        KeyChord::new(
            KeyCode::Character('n'),
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
        ),
    );

    let ctrl_o_id = input_fusion.register_shortcut(
        ShortcutScope::Global,
        KeyChord::new(
            KeyCode::Character('o'),
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
        ),
    );

    println!("=== Shortcut Demo ===");
    println!("Registered shortcuts:");
    println!("  Ctrl+S (id={:?}) - Save", ctrl_s_id);
    println!(
        "  Ctrl+Shift+P (id={:?}) - Command Palette",
        ctrl_shift_p_id
    );
    println!("  Ctrl+N (id={:?}) - New", ctrl_n_id);
    println!("  Ctrl+O (id={:?}) - Open", ctrl_o_id);
    println!();
    println!("Press shortcuts to see them fire. Press Escape to exit.");
    println!("=====================");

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

                    if let WinitWindowEvent::CursorMoved { position, .. } = &win_event {
                        let new_pos = (
                            position.x as f32 / scale_factor,
                            position.y as f32 / scale_factor,
                        );
                        for halcyon_event in convert_window_event(&win_event, WindowId::PRIMARY, scale_factor, last_cursor_pos, current_modifiers) {
                            if let HalcyonEvent::RawInput(raw) = halcyon_event {
                                input_fusion.process_raw(raw, &mut fused_events);
                                for fused in fused_events.drain(..) {
                                    // SPEC-HAL-021 Stage 4: Pass None for animation (examples don't need it)
                                    event_router.route_input_event(&mut widget_tree, fused, Some(root), renderer.text_engine_mut(), None, &mut domain_state, &mut halcyon::runtime::binding_registry::BindingRegistry::new());
                                }
                            }
                        }
                        last_cursor_pos = new_pos;
                    } else {
                        for halcyon_event in convert_window_event(&win_event, WindowId::PRIMARY, scale_factor, last_cursor_pos, current_modifiers) {
                            match halcyon_event {
                                HalcyonEvent::RawInput(raw) => {
                                    input_fusion.process_raw(raw, &mut fused_events);
                                    for fused in fused_events.drain(..) {
                                        // Handle shortcut events
                                        if let FusedInputEvent::Shortcut { id, .. } = &fused {
                                            if *id == ctrl_s_id {
                                                println!("[SHORTCUT] Ctrl+S fired - SAVE action!");
                                            } else if *id == ctrl_shift_p_id {
                                                println!(
                                                    "[SHORTCUT] Ctrl+Shift+P fired - COMMAND PALETTE action!"
                                                );
                                            } else if *id == ctrl_n_id {
                                                println!("[SHORTCUT] Ctrl+N fired - NEW action!");
                                            } else if *id == ctrl_o_id {
                                                println!("[SHORTCUT] Ctrl+O fired - OPEN action!");
                                            }
                                        }

                                        // Exit on Escape
                                        if let FusedInputEvent::KeyDown { key_code, .. } = &fused {
                                            if matches!(key_code, KeyCode::Escape) {
                                                println!("Escape pressed, exiting...");
                                                elwt.exit();
                                                return;
                                            }
                                        }

                                        // SPEC-HAL-021 Stage 4: Pass None for animation (examples don't need it)
                                        event_router.route_input_event(&mut widget_tree, fused, Some(root), renderer.text_engine_mut(), None, &mut domain_state, &mut halcyon::runtime::binding_registry::BindingRegistry::new());
                                    }
                                    window.request_redraw();
                                }
                                HalcyonEvent::Window(_) => {}
                            }
                        }
                    }

                    match win_event {
                        WinitWindowEvent::CloseRequested => {
                            elwt.exit();
                        }
                        WinitWindowEvent::Resized(size) => {
                            let _ = renderer.resize_render_target(
                                base_surface_id,
                                (size.width, size.height),
                            );
                            // Update compositor viewport
                            let logical_w = size.width as f32 / scale_factor;
                            let logical_h = size.height as f32 / scale_factor;
                            compositor.set_surface_bounds(
                                base_surface_id,
                                RectF::new(0.0, 0.0, logical_w, logical_h),
                            );
                            ticker.notify_reason(FrameReason::Forced); // Resize always forces a frame
                            window.request_redraw();
                        }
                        WinitWindowEvent::RedrawRequested => {
                            let constraints = Constraints::loose(Size::new(500.0, 400.0));

                            // SPEC-HAL-041/042: Canonical frame timing (begin_frame calls Instant::now internally)
                            let frame_time = ticker.begin_frame();
                            input_fusion.process_frame(&frame_time, &mut ticker, &mut fused_events);
                            for fused in fused_events.drain(..) {
                                // SPEC-HAL-021 Stage 4: Pass None for animation (examples don't need it)
                                event_router.route_input_event(&mut widget_tree, fused, Some(root), renderer.text_engine_mut(), None, &mut domain_state, &mut halcyon::runtime::binding_registry::BindingRegistry::new());
                            }

                            // SPEC-HAL-043 Phase 4: Skip render when throttled (idle + interval not met)
                            if ticker.should_throttle(frame_time.now) {
                                return;
                            }

                            // SPEC-HAL-042 Phase-2: Canonical layout + paint + render
                            run_single_frame(&mut widget_tree, root, constraints, &theme, &icon_registry, &mut renderer, &mut draw_plan_builder, &compositor);

                            // SPEC-HAL-043: Mark that we actually rendered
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

fn build_demo_widget() -> WidgetTree {
    let mut tree = WidgetTree::new();

    // Create a simple column with shortcut info (Flex::column per SPEC-HAL-011 v2.0)
    let col = Box::new(Flex::column().with_spacing(8.0));
    let root = tree.create_root(col, None, 0);

    // Add labels for each shortcut - tree structure provides children to Flex
    tree.add_child(root, Box::new(Label::new("Shortcuts Demo")), None, 0);
    tree.add_child(root, Box::new(Label::new("")), None, 1);
    tree.add_child(root, Box::new(Label::new("Ctrl+S: Save")), None, 2);
    tree.add_child(
        root,
        Box::new(Label::new("Ctrl+Shift+P: Command Palette")),
        None,
        3,
    );
    tree.add_child(root, Box::new(Label::new("Ctrl+N: New")), None, 4);
    tree.add_child(root, Box::new(Label::new("Ctrl+O: Open")), None, 5);
    tree.add_child(root, Box::new(Label::new("")), None, 6);
    tree.add_child(root, Box::new(Label::new("Press Escape to exit")), None, 7);

    tree
}
