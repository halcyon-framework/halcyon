// RFC-HAL-044/045: Threaded UI Architecture Demo
//
// This demonstrates the separation of:
// - UI thread: owns widget tree, layout, event routing, scene construction
// - Platform thread: owns winit event loop, GPU device, renders scenes
//
// RFC-HAL-045: Scene handoff via triple-buffer swapchain (SceneSwapchain)

use halcyon::core::app::{UiThreadConfig, spawn_ui_thread};
use halcyon::core::event::{Modifiers, WindowId};
use halcyon::core::scene::SceneSwapchain;
use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;
use halcyon::platform::window::{HalcyonEvent, convert_modifiers, convert_window_event};
use halcyon::prelude::*;
use halcyon::renderer::DrawPlanBuilder;
use halcyon::widgets::screen_host::ScreenHost;
use std::sync::Arc;
use std::sync::mpsc;
use winit::event::{Event as WinitEvent, StartCause, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

fn main() {
    tracing_subscriber::fmt::init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(
        &event_loop,
        "Halcyon UI Framework - RFC-044 Threaded",
        1280,
        720,
    );
    let mut scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    // RFC-HAL-024: Pass physical size to renderer
    let physical_size = window.inner_size();
    let mut renderer = pollster::block_on(WgpuRenderer::new(
        window.clone(),
        physical_size.width,
        physical_size.height,
    ));

    // RFC-HAL-084: DrawPlanBuilder owns Build phase (consumes SceneGraph, produces DrawPlan)
    let mut draw_plan_builder = DrawPlanBuilder::new();

    // ========================================================================
    // RFC-HAL-044/045: Channel and Swapchain Setup
    // ========================================================================
    // Input channel: unbounded (platform never blocks on send)
    let (input_tx, input_rx) = mpsc::channel::<RawInputEvent>();
    // RFC-HAL-045: Scene swapchain (triple-buffer, non-blocking)
    let scene_swapchain = SceneSwapchain::new();

    // ========================================================================
    // RFC-HAL-044: UI Thread Configuration (Send-able)
    // ========================================================================
    let logical_size = window.inner_size();
    let initial_constraints = Constraints::loose(Size::new(
        logical_size.width as f32 / scale_factor,
        logical_size.height as f32 / scale_factor,
    ));

    let config = UiThreadConfig {
        theme: Theme::light(),
        text_engine: Box::new(FontManagerTextEngine::new_with_system_ui()),
        initial_constraints,
        // No initial screen - this is a minimal harness.
        // For the full demo, run: cargo run --example rfc018_demo
        initial_screen: None,
    };

    // ========================================================================
    // RFC-HAL-044/045: Spawn UI Thread with Builder Closure
    // RFC-HAL-018 Stage 11: Builder now creates ScreenHost as root.
    // The actual UI content is built by MainScreen via rebuild_active_view().
    // ========================================================================
    let _ui_thread = spawn_ui_thread(
        config,
        || {
            // RFC-HAL-018 Stage 11: Create ScreenHost as the tree root.
            // MainScreen will mount its content under this ScreenHost each frame.
            let mut widget_tree = WidgetTree::new();
            let screen_host = Box::new(ScreenHost::new());
            let root = widget_tree.create_root(screen_host, None, 0);

            (widget_tree, root)
        },
        input_rx,
        scene_swapchain.clone(),
    );

    // ========================================================================
    // RFC-HAL-044/045: Platform Thread (winit event loop)
    // ========================================================================
    let mut last_cursor_pos = (0.0, 0.0);
    let mut current_modifiers = Modifiers::default();

    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Poll); // Use Poll for responsiveness

            match event {
                WinitEvent::WindowEvent {
                    event: win_event, ..
                } => {
                    // Track focus state for macOS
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

                        // Convert and send to UI thread
                        if let Some(halcyon_event) = convert_window_event(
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
                    } else if let Some(halcyon_event) = convert_window_event(
                        &win_event,
                        WindowId::PRIMARY,
                        scale_factor,
                        last_cursor_pos,
                        current_modifiers,
                    ) {
                        // RFC-HAL-044: Send raw input to UI thread
                        if let HalcyonEvent::RawInput(raw) = halcyon_event {
                            let _ = input_tx.send(raw);
                        }
                    }

                    match win_event {
                        WinitWindowEvent::CloseRequested => {
                            elwt.exit();
                        }
                        WinitWindowEvent::Resized(size) => {
                            renderer.resize(size.width, size.height);

                            // RFC-HAL-044: Send resize to UI thread for constraint update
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
                            // Update renderer scale factor (clears glyph atlas)
                            renderer.set_scale_factor(new_scale_factor);

                            // Update local scale factor for coordinate conversion
                            scale_factor = new_scale_factor as f32;

                            // Recompute logical size from current physical size
                            let physical_size = window.inner_size();
                            let logical_w = physical_size.width as f32 / scale_factor;
                            let logical_h = physical_size.height as f32 / scale_factor;

                            // Send resize to UI thread so layout updates
                            let _ = input_tx.send(RawInputEvent::Resize {
                                window_id: WindowId::PRIMARY,
                                width: logical_w,
                                height: logical_h,
                            });

                            // Request redraw to re-render at new scale
                            window.request_redraw();
                        }
                        WinitWindowEvent::RedrawRequested => {
                            // RFC-HAL-045: Get latest frame from swapchain
                            if let Some(frame) = scene_swapchain.latest() {
                                // RFC-HAL-084: Build phase — consume scene to produce DrawPlan
                                // RFC-HAL-081: Pass compositor surface stack for renderer consumption
                                let draw_plan = draw_plan_builder
                                    .build_with_surfaces(&frame.scene, frame.surface_stack.clone());
                                // RFC-HAL-084: Compile phase — GPU buffer uploads
                                match renderer.compile(&draw_plan) {
                                    Ok(Some(compiled)) => {
                                        // RFC-HAL-084: Execute phase — command encoding only
                                        let output = renderer.render(compiled);
                                        // Platform-layer submission (INV-RG-013)
                                        renderer
                                            .queue()
                                            .submit(std::iter::once(output.command_buffer));
                                        output.surface_output.present();
                                        renderer.advance_frame();
                                    }
                                    Ok(None) => {
                                        // Frame skipped (unfocused, timeout, etc.)
                                    }
                                    Err(e) => {
                                        tracing::error!("Compile error: {:?}", e);
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                WinitEvent::NewEvents(StartCause::Init) => {
                    // Request initial redraw immediately on startup
                    window.request_redraw();
                }
                WinitEvent::AboutToWait => {
                    // Request redraw if we might have new frames
                    window.request_redraw();
                }
                _ => {}
            }
        })
        .unwrap();
}
