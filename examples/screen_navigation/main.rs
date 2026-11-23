// Screen navigation with a main screen, a debug screen, and a modal.
//
// This example demonstrates:
// - ScreenHost as root widget
// - Screen-based UI with incremental rebuild
// - Navigation between screens (D key → DebugScreen)
// - Modal overlays (M key → SimpleModal)
// - Back navigation (Backspace/Esc)

#![allow(deprecated)]

mod screens;

use halcyon::core::app::{UiThreadConfig, spawn_ui_thread_with_cursor_output};
use halcyon::core::event::{Modifiers, WindowId};
use halcyon::core::scene::SceneSwapchain;
use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;
use halcyon::platform::window::{HalcyonEvent, convert_modifiers, convert_window_event};
use halcyon::prelude::*;
use halcyon::renderer::DrawPlanBuilder;
use halcyon::widgets::screen_host::ScreenHost;
use screens::MainScreen;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc;
use winit::event::{Event as WinitEvent, StartCause, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

fn main() {
    tracing_subscriber::fmt::init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(
        &event_loop,
        "Halcyon - Screen Navigation",
        1280,
        720,
    );
    let mut scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    // Create renderer
    let physical_size = window.inner_size();
    let mut renderer = pollster::block_on(WgpuRenderer::new(
        window.clone(),
        physical_size.width,
        physical_size.height,
    ));

    // SPEC-HAL-081B: Multi-surface setup
    // Create wgpu surface, but defer registration until we receive the first frame
    // from the UI thread to get the correct surface_id.
    let mut wgpu_surface = Some(renderer.create_surface_for_window(window.clone()));
    let mut render_target_registered = false;
    let mut base_surface_id = None;

    // SPEC-HAL-084: DrawPlanBuilder owns Build phase
    let mut draw_plan_builder = DrawPlanBuilder::new();

    // Channel and swapchain setup
    let (input_tx, input_rx) = mpsc::channel::<RawInputEvent>();
    let scene_swapchain = SceneSwapchain::new();

    // UI thread configuration
    let logical_size = window.inner_size();
    let initial_constraints = Constraints::loose(Size::new(
        logical_size.width as f32 / scale_factor,
        logical_size.height as f32 / scale_factor,
    ));

    let config = UiThreadConfig {
        ui_interaction_policy: Default::default(),
        theme: Theme::dark(),
        text_engine: Box::new(FontManagerTextEngine::new_with_system_ui()),
        initial_constraints,
        // SPEC-HAL-018: Provide initial screen via builder closure
        initial_screen: Some(Box::new(|| Box::new(MainScreen::new()))),
        // SPEC-HAL-266: Pass initial DPR from OS window
        initial_scale_factor: window_obj.scale_factor,
    };

    // Spawn UI thread with ScreenHost as root
    let (_ui_thread, mut cursor_output) = spawn_ui_thread_with_cursor_output(
        config,
        || {
            let mut widget_tree = WidgetTree::new();
            let screen_host = Box::new(ScreenHost::new());
            let root = widget_tree.create_root(screen_host, None, 0);
            (widget_tree, root)
        },
        input_rx,
        scene_swapchain.clone(),
    );

    // Platform thread (winit event loop)
    let mut last_cursor_pos = (0.0, 0.0);
    let mut current_modifiers = Modifiers::default();

    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Poll);
            cursor_output.apply_to_window(window.as_ref(), false);

            match event {
                WinitEvent::WindowEvent {
                    event: win_event, ..
                } => {
                    // Track focus state
                    if let WinitWindowEvent::Focused(focused) = &win_event {
                        renderer.set_focused(*focused);
                    }

                    // Track modifier key state
                    if let WinitWindowEvent::ModifiersChanged(mods) = &win_event {
                        current_modifiers = convert_modifiers(&mods.state());
                    }

                    // Track cursor position for delta calculation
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
                                let _ = input_tx.send(raw);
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
                            if let HalcyonEvent::RawInput(raw) = halcyon_event {
                                let _ = input_tx.send(raw);
                            }
                        }
                    }

                    match win_event {
                        WinitWindowEvent::CloseRequested => {
                            elwt.exit();
                        }
                        WinitWindowEvent::Resized(size) => {
                            // Resize render target if registered
                            if let Some(id) = base_surface_id {
                                let _ =
                                    renderer.resize_render_target(id, (size.width, size.height));
                            }

                            let logical_w = size.width as f32 / scale_factor;
                            let logical_h = size.height as f32 / scale_factor;
                            let _ = input_tx.send(RawInputEvent::Resize {
                                window_id: WindowId::PRIMARY,
                                width: logical_w,
                                height: logical_h,
                            });

                            window.request_redraw();
                        }
                        WinitWindowEvent::ScaleFactorChanged {
                            scale_factor: new_scale_factor,
                            ..
                        } => {
                            // INV-SCALE-001: Update per-target scale factor
                            if let Some(id) = base_surface_id {
                                renderer.set_scale_factor(id, new_scale_factor);
                            }
                            scale_factor = new_scale_factor as f32;

                            let physical_size = window.inner_size();
                            let logical_w = physical_size.width as f32 / scale_factor;
                            let logical_h = physical_size.height as f32 / scale_factor;

                            // SPEC-HAL-266: Send scale factor change to UI thread
                            let _ = input_tx.send(RawInputEvent::ScaleFactorChanged {
                                window_id: WindowId::PRIMARY,
                                scale_factor: new_scale_factor as f32,
                            });

                            let _ = input_tx.send(RawInputEvent::Resize {
                                window_id: WindowId::PRIMARY,
                                width: logical_w,
                                height: logical_h,
                            });

                            window.request_redraw();
                        }
                        WinitWindowEvent::RedrawRequested => {
                            if let Some(frame) = scene_swapchain.latest() {
                                // SPEC-HAL-081B: Register render target on first frame
                                // We use the surface_id from the UI thread's compositor to ensure IDs match.
                                if !render_target_registered {
                                    if let Some(first_surface) = frame.surface_stack.iter().next() {
                                        let id = first_surface.id;
                                        let physical_size = window.inner_size();
                                        renderer
                                            .register_render_target(
                                                id,
                                                wgpu_surface
                                                    .take()
                                                    .expect("wgpu_surface already consumed"),
                                                (physical_size.width, physical_size.height),
                                                scale_factor,
                                            )
                                            .expect(
                                                "SPEC-HAL-081B: Failed to register render target",
                                            );
                                        base_surface_id = Some(id);
                                        render_target_registered = true;
                                    }
                                }

                                // SPEC-HAL-084: Build phase
                                // SPEC-HAL-081B: Use frame's surface_stack (MultiSurfaceContract)
                                // SPEC-HAL-163: Create per-surface scene map
                                let surface_scenes: HashMap<_, _> = frame
                                    .surface_stack
                                    .iter()
                                    .filter_map(|s| Some((s.id, frame.scene.clone())))
                                    .collect();
                                let fc = renderer.frame_counter();
                                let surface_scale_factors: HashMap<_, _> = frame
                                    .surface_stack
                                    .iter()
                                    .map(|surface| (surface.id, renderer.scale_factor(surface.id)))
                                    .collect();
                                let draw_plan = draw_plan_builder
                                    .build_multi(
                                        &surface_scenes,
                                        frame.surface_stack.clone(),
                                        renderer.mesh_cache(),
                                        |surface_id| {
                                            surface_scale_factors
                                                .get(&surface_id)
                                                .copied()
                                                .unwrap_or(1.0)
                                        },
                                        fc,
                                    )
                                    .expect("scene must satisfy DrawPlan Build admission");
                                // SPEC-HAL-084: Compile phase (multi-target)
                                match renderer.compile_multi(&draw_plan) {
                                    Ok(halcyon::renderer::RendererCompileOutcome::Ready(compiled)) => {
                                        // SPEC-HAL-084: Execute phase (multi-target)
                                        let outputs = renderer.render_multi(compiled);
                                        for output in outputs {
                                            renderer.submit_and_present(output);
                                        }
                                        renderer.advance_frame();
                                    }
                                    Ok(halcyon::renderer::RendererCompileOutcome::NoTargets) => {
                                        // Frame skipped (no registered targets)
                                    }
                                    Ok(halcyon::renderer::RendererCompileOutcome::Pending(identity)) => {
                                        tracing::warn!(?identity, "Compile pending; no frame encoded by this native single-frame driver");
                                    }
                                    Err(e) => {
                                        tracing::error!("Multi-surface compile error: {:?}", e);
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                WinitEvent::NewEvents(StartCause::Init) => {
                    window.request_redraw();
                }
                WinitEvent::AboutToWait => {
                    window.request_redraw();
                }
                WinitEvent::LoopExiting => cursor_output.restore_window(window.as_ref()),
                _ => {}
            }
        })
        .unwrap();
}
