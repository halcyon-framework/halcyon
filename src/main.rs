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

// DIAGNOSTIC: macOS live resize detection via NSWindow.inLiveResize
#[cfg(target_os = "macos")]
#[link(name = "objc")]
unsafe extern "C" {
    fn objc_msgSend(
        receiver: *mut std::ffi::c_void,
        sel: *const std::ffi::c_void,
    ) -> *mut std::ffi::c_void;
    fn sel_registerName(name: *const std::ffi::c_char) -> *const std::ffi::c_void;
}

#[cfg(target_os = "macos")]
fn is_in_live_resize(ns_view: *mut std::ffi::c_void) -> bool {
    if ns_view.is_null() {
        return false;
    }
    unsafe {
        let sel_window = sel_registerName(b"window\0".as_ptr() as *const _);
        let ns_window = objc_msgSend(ns_view, sel_window);
        if ns_window.is_null() {
            return false;
        }
        let sel_in_live_resize = sel_registerName(b"inLiveResize\0".as_ptr() as *const _);
        !objc_msgSend(ns_window, sel_in_live_resize).is_null()
    }
}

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

    // RFC-HAL-081B: Multi-surface setup
    // Create wgpu surface, but defer registration until we receive the first frame
    // from the UI thread to get the correct surface_id.
    let mut wgpu_surface = Some(renderer.create_surface_for_window(window.clone()));
    let mut render_target_registered = false;
    let mut base_surface_id = None;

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

    // DIAGNOSTIC: Freeze render target during live resize
    let mut pending_resize: Option<(u32, u32)> = None;
    let mut last_resize_instant = std::time::Instant::now();

    // DIAGNOSTIC: macOS live resize state
    #[cfg(target_os = "macos")]
    let ns_view_ptr: *mut std::ffi::c_void = {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        match window.window_handle().unwrap().as_raw() {
            RawWindowHandle::AppKit(handle) => handle.ns_view.as_ptr(),
            _ => std::ptr::null_mut(),
        }
    };
    let mut live_resizing = false;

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
                            // DIAGNOSTIC: Defer render target resize until resize settles
                            pending_resize = Some((size.width, size.height));
                            last_resize_instant = std::time::Instant::now();

                            // RFC-HAL-044: Send resize to UI thread for constraint update
                            // INV-SCALE-001: Use per-target scale_factor from registry
                            let sf = if let Some(id) = base_surface_id {
                                renderer.scale_factor(id)
                            } else {
                                scale_factor
                            };
                            let logical_w = size.width as f32 / sf;
                            let logical_h = size.height as f32 / sf;
                            let _ = input_tx.send(RawInputEvent::Resize {
                                window_id: WindowId::PRIMARY,
                                width: logical_w,
                                height: logical_h,
                            });

                            // Probe A — winit-delivered size
                            eprintln!(
                                "[RESIZE_ZOOM] A.winit: physical=({},{}) logical=({:.1},{:.1}) sf={:.4}",
                                size.width, size.height, logical_w, logical_h, sf,
                            );

                            // INV-RSZ-002: Do NOT request_redraw() here. The UI thread must
                            // process the resize event and update compositor bounds before
                            // rendering. AboutToWait will trigger the next frame.
                        }
                        WinitWindowEvent::ScaleFactorChanged {
                            scale_factor: new_scale_factor,
                            ..
                        } => {
                            // INV-SCALE-001: Update per-target scale factor (clears glyph atlas)
                            if let Some(id) = base_surface_id {
                                renderer.set_scale_factor(id, new_scale_factor);
                            }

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
                            // DIAGNOSTIC: Gate rendering during live resize
                            #[cfg(target_os = "macos")]
                            {
                                let currently_resizing = is_in_live_resize(ns_view_ptr);
                                if currently_resizing && !live_resizing {
                                    eprintln!("[LIVE_RESIZE] START");
                                    live_resizing = true;
                                } else if !currently_resizing && live_resizing {
                                    eprintln!("[LIVE_RESIZE] END");
                                    live_resizing = false;
                                    window.request_redraw();
                                }
                            }
                            if live_resizing {
                                return;
                            }

                            // RFC-HAL-045: Get latest frame from swapchain
                            if let Some(frame) = scene_swapchain.latest() {
                                // RFC-HAL-081B: Register render target on first frame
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
                                                "RFC-HAL-081B: Failed to register render target",
                                            );
                                        base_surface_id = Some(id);
                                        render_target_registered = true;
                                    }
                                }

                                // RFC-HAL-084 + RFC-HAL-163: Build phase — consume scene to produce DrawPlan
                                // RFC-HAL-081B: Use frame's surface_stack (MultiSurfaceContract)
                                // RFC-HAL-163: Convert single scene to per-surface HashMap
                                let mut surface_scenes = std::collections::HashMap::new();
                                for surface_desc in frame.surface_stack.iter() {
                                    surface_scenes.insert(surface_desc.id, frame.scene.clone());
                                }
                                let draw_plan = draw_plan_builder
                                    .build_multi(&surface_scenes, frame.surface_stack.clone());
                                // RFC-HAL-084: Compile phase (multi-target) — GPU buffer uploads
                                match renderer.compile_multi(&draw_plan) {
                                    Ok(Some(compiled)) => {
                                        // RFC-HAL-084: Execute phase (multi-target) — command encoding
                                        let outputs = renderer.render_multi(compiled);
                                        // Platform-layer submission (INV-RG-013) for each target
                                        for output in outputs {
                                            renderer
                                                .queue()
                                                .submit(std::iter::once(output.command_buffer));
                                            output.surface_output.present();
                                        }
                                        renderer.advance_frame();
                                    }
                                    Ok(None) => {
                                        // Frame skipped (no registered targets)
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
                    // Request initial redraw immediately on startup
                    window.request_redraw();
                }
                WinitEvent::AboutToWait => {
                    // DIAGNOSTIC: Apply deferred resize after settle (200ms no resize events)
                    if let Some(pending) = pending_resize {
                        if last_resize_instant.elapsed().as_millis() > 200 {
                            if let Some(id) = base_surface_id {
                                let _ = renderer.resize_render_target(id, pending);
                            }
                            pending_resize = None;
                        }
                    }
                    // Request redraw if we might have new frames
                    window.request_redraw();
                }
                _ => {}
            }
        })
        .unwrap();
}
