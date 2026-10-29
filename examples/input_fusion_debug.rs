// SPEC-HAL-033: Input Fusion Debug Example
// Logs all FusedInputEvent values to stdout for debugging

#![allow(deprecated)]

use halcyon::compositor::{Compositor, SceneKey};
use halcyon::core::app::{EngineTicker, FrameReason, run_single_frame};
use halcyon::core::event::{FusedInputEvent, InteractionDomainState, Modifiers, WindowId};
use halcyon::core::event_router::EventRouter;
use halcyon::core::input_fusion::InputFusion;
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
        .with_max_level(tracing::Level::DEBUG)
        .init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(&event_loop, "Input Fusion Debug", 400, 300);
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

    // Create minimal widget tree with a single label
    let mut widget_tree = build_debug_widget();
    let root = widget_tree.root().unwrap();

    let mut event_router = EventRouter::new();
    let mut input_fusion = InputFusion::new();
    let mut ticker = EngineTicker::new(Instant::now());
    let mut fused_events = Vec::new();
    let mut last_cursor_pos = (0.0, 0.0);
    let mut current_modifiers = Modifiers::default();
    let mut domain_state = InteractionDomainState::new();
    let icon_registry = halcyon::core::icons::builtin_registry();

    println!("=== Input Fusion Debug ===");
    println!("Move mouse, click, scroll, and press keys to see fused events");
    println!("Press Escape to exit");
    println!("==========================");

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

                    // Track cursor position
                    if let WinitWindowEvent::CursorMoved { position, .. } = &win_event {
                        let new_pos = (
                            position.x as f32 / scale_factor,
                            position.y as f32 / scale_factor,
                        );
                        for halcyon_event in convert_window_event(
                            &win_event,
                            WindowId::PRIMARY,
                            scale_factor,
                            last_cursor_pos,
                            current_modifiers,
                        ) {
                            if let HalcyonEvent::RawInput(raw) = halcyon_event {
                                input_fusion.process_raw(raw, &mut fused_events);
                                for fused in fused_events.drain(..) {
                                    log_fused_event(&fused);
                                    // SPEC-HAL-021 Stage 4: Pass None for animation (examples don't need it)
                                    event_router.route_input_event(
                                        &mut widget_tree,
                                        fused,
                                        Some(root),
                                        renderer.text_engine_mut(),
                                        None,
                                        &mut domain_state,
                                        &mut halcyon::runtime::binding_registry::BindingRegistry::new(),
                                    );
                                }
                                window.request_redraw();
                            }
                        }
                        last_cursor_pos = new_pos;
                    } else {
                        for halcyon_event in convert_window_event(
                            &win_event,
                            WindowId::PRIMARY,
                            scale_factor,
                            last_cursor_pos,
                            current_modifiers,
                        ) {
                            match halcyon_event {
                                HalcyonEvent::RawInput(raw) => {
                                    input_fusion.process_raw(raw, &mut fused_events);
                                    for fused in fused_events.drain(..) {
                                        log_fused_event(&fused);

                                        // Exit on Escape
                                        if let FusedInputEvent::KeyDown { key_code, .. } = &fused {
                                            if matches!(key_code, KeyCode::Escape) {
                                                elwt.exit();
                                                return;
                                            }
                                        }

                                        // SPEC-HAL-021 Stage 4: Pass None for animation (examples don't need it)
                                        event_router.route_input_event(
                                            &mut widget_tree,
                                            fused,
                                            Some(root),
                                            renderer.text_engine_mut(),
                                            None,
                                            &mut domain_state,
                                            &mut halcyon::runtime::binding_registry::BindingRegistry::new(),
                                        );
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
                            let _ = renderer
                                .resize_render_target(base_surface_id, (size.width, size.height));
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
                            let constraints = Constraints::loose(Size::new(400.0, 300.0));

                            // SPEC-HAL-041/042: Canonical frame timing (begin_frame calls Instant::now internally)
                            let frame_time = ticker.begin_frame();
                            input_fusion.process_frame(&frame_time, &mut ticker, &mut fused_events);
                            for fused in fused_events.drain(..) {
                                log_fused_event(&fused);
                                // SPEC-HAL-021 Stage 4: Pass None for animation (examples don't need it)
                                event_router.route_input_event(
                                    &mut widget_tree,
                                    fused,
                                    Some(root),
                                    renderer.text_engine_mut(),
                                    None,
                                    &mut domain_state,
                                    &mut halcyon::runtime::binding_registry::BindingRegistry::new(),
                                );
                            }

                            // SPEC-HAL-043 Phase 4: Skip render when throttled (idle + interval not met)
                            if ticker.should_throttle(frame_time.now) {
                                return;
                            }

                            // SPEC-HAL-042 Phase-2: Canonical layout + paint + render
                            run_single_frame(
                                &mut widget_tree,
                                root,
                                constraints,
                                &theme,
                                &icon_registry,
                                &mut renderer,
                                &mut draw_plan_builder,
                                &compositor,
                            );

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

fn log_fused_event(event: &FusedInputEvent) {
    match event {
        FusedInputEvent::TouchDown {
            window_id,
            pointer_id,
            pos,
            button,
            click_count,
            ..
        } => {
            println!(
                "[TouchDown] window={:?} pointer={:?} pos=({:.1}, {:.1}) button={:?} click_count={}",
                window_id, pointer_id, pos.x, pos.y, button, click_count
            );
        }
        FusedInputEvent::TouchMove {
            window_id,
            pointer_id,
            pos,
            delta,
            buttons,
            ..
        } => {
            println!(
                "[TouchMove] window={:?} pointer={:?} pos=({:.1}, {:.1}) delta=({:.1}, {:.1}) buttons={:?}",
                window_id, pointer_id, pos.x, pos.y, delta.0, delta.1, buttons
            );
        }
        FusedInputEvent::TouchUp {
            window_id,
            pointer_id,
            pos,
            button,
            ..
        } => {
            println!(
                "[TouchUp] window={:?} pointer={:?} pos=({:.1}, {:.1}) button={:?}",
                window_id, pointer_id, pos.x, pos.y, button
            );
        }
        FusedInputEvent::TouchCancel {
            window_id,
            pointer_id,
            pos,
            ..
        } => {
            println!(
                "[TouchCancel] window={:?} pointer={:?} pos=({:.1}, {:.1})",
                window_id, pointer_id, pos.x, pos.y
            );
        }
        FusedInputEvent::RelativePointerMotion {
            lease_id,
            pointer_id,
            delta,
            ..
        } => {
            println!(
                "[RelativePointerMotion] lease={:?} pointer={:?} delta=({:.1}, {:.1})",
                lease_id,
                pointer_id,
                delta.x(),
                delta.y()
            );
        }
        FusedInputEvent::PointerMove {
            pos,
            delta,
            buttons,
            ..
        } => {
            if buttons.any_pressed() {
                println!(
                    "[PointerMove] pos=({:.1}, {:.1}) delta=({:.1}, {:.1}) buttons={:?}",
                    pos.x, pos.y, delta.0, delta.1, buttons
                );
            }
        }
        FusedInputEvent::PointerDown {
            pos,
            button,
            click_count,
            ..
        } => {
            println!(
                "[PointerDown] pos=({:.1}, {:.1}) button={:?} click_count={}",
                pos.x, pos.y, button, click_count
            );
        }
        FusedInputEvent::PointerUp { pos, button, .. } => {
            println!(
                "[PointerUp] pos=({:.1}, {:.1}) button={:?}",
                pos.x, pos.y, button
            );
        }
        FusedInputEvent::DragStart { origin, button, .. } => {
            println!(
                "[DragStart] origin=({:.1}, {:.1}) button={:?}",
                origin.x, origin.y, button
            );
        }
        FusedInputEvent::DragUpdate {
            origin,
            current,
            delta,
            button,
            ..
        } => {
            println!(
                "[DragUpdate] origin=({:.1}, {:.1}) current=({:.1}, {:.1}) delta=({:.1}, {:.1}) button={:?}",
                origin.x, origin.y, current.x, current.y, delta.0, delta.1, button
            );
        }
        FusedInputEvent::DragEnd {
            origin,
            current,
            button,
            cancelled,
            ..
        } => {
            println!(
                "[DragEnd] origin=({:.1}, {:.1}) current=({:.1}, {:.1}) button={:?} cancelled={}",
                origin.x, origin.y, current.x, current.y, button, cancelled
            );
        }
        FusedInputEvent::Scroll {
            pos, delta, source, ..
        } => {
            println!(
                "[Scroll] pos=({:.1}, {:.1}) delta=({:.1}, {:.1}) source={:?}",
                pos.x, pos.y, delta.0, delta.1, source
            );
        }
        FusedInputEvent::KeyDown {
            key_code,
            modifiers,
            repeat,
            ..
        } => {
            println!(
                "[KeyDown] key={:?} modifiers={:?} repeat={}",
                key_code, modifiers, repeat
            );
        }
        FusedInputEvent::KeyUp {
            key_code,
            modifiers,
            ..
        } => {
            println!("[KeyUp] key={:?} modifiers={:?}", key_code, modifiers);
        }
        FusedInputEvent::TextInput { text, .. } => {
            println!("[TextInput] text={:?}", text);
        }
        FusedInputEvent::Shortcut { id, scope, .. } => {
            println!("[Shortcut] id={:?} scope={:?}", id, scope);
        }
        FusedInputEvent::FocusChanged { focused, .. } => {
            println!("[FocusChanged] focused={}", focused);
        }
        FusedInputEvent::Tick { dt, .. } => {
            println!("[Tick] dt={:?}", dt);
        }
        FusedInputEvent::Resize { width, height, .. } => {
            println!("[Resize] width={} height={}", width, height);
        }
    }
}

fn build_debug_widget() -> WidgetTree {
    let mut tree = WidgetTree::new();

    let label = Box::new(Label::new("Input Fusion Debug - See console for events"));
    tree.create_root(label, None, 0);

    tree
}
