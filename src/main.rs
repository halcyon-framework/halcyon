// RFC-HAL-044/045: Threaded UI Architecture Demo
//
// This demonstrates the separation of:
// - UI thread: owns widget tree, layout, event routing, scene construction
// - Platform thread: owns winit event loop, GPU device, renders scenes
//
// RFC-HAL-045: Scene handoff via triple-buffer swapchain (SceneSwapchain)

use halcyon::core::app::{UiThreadConfig, spawn_ui_thread};
use halcyon::core::event::Modifiers;
use halcyon::core::scene::SceneSwapchain;
use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;
use halcyon::platform::window::{HalcyonEvent, convert_modifiers, convert_window_event};
use halcyon::prelude::*;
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
        theme: Theme::dark(),
        text_engine: Box::new(FontManagerTextEngine::new()),
        initial_constraints,
    };

    // ========================================================================
    // RFC-HAL-044/045: Spawn UI Thread with Builder Closure
    // ========================================================================
    // Widget tree is built INSIDE the UI thread - widgets don't need Send
    let _ui_thread = spawn_ui_thread(
        config,
        || {
            // This closure runs inside the UI thread
            let mut widget_tree = WidgetTree::new();

            // Demonstrate text rendering with Label widgets
            let title_label = Box::new(
                Label::new("Halcyon UI Framework")
                    .with_size(32.0)
                    .with_color(Color::from_hex(0x5bc0ff)),
            );
            let root = widget_tree.create_root(title_label, None, 0);

            let subtitle_label = Box::new(
                Label::new("RFC-045: Triple-Buffer Scene Streaming")
                    .with_size(18.0)
                    .with_color(Color::from_hex(0xff4d4f)),
            );
            widget_tree.add_child(root, subtitle_label, None, 1);

            let info_label = Box::new(
                Label::new("UI thread separated from platform thread")
                    .with_size(14.0)
                    .with_color(Color::WHITE),
            );
            widget_tree.add_child(root, info_label, None, 2);

            // Position widgets for visual demo
            if let Some(root_node) = widget_tree.node_mut(root) {
                root_node.rect = RectF::new(100.0, 100.0, 800.0, 400.0);
            }

            let children = widget_tree.children(root);
            if let Some(&child1) = children.first() {
                if let Some(node) = widget_tree.node_mut(child1) {
                    node.rect = RectF::new(0.0, 50.0, 800.0, 30.0);
                }
            }
            if let Some(&child2) = children.get(1) {
                if let Some(node) = widget_tree.node_mut(child2) {
                    node.rect = RectF::new(0.0, 90.0, 800.0, 20.0);
                }
            }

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
                                width: logical_w,
                                height: logical_h,
                            });

                            // Request redraw to re-render at new scale
                            window.request_redraw();
                        }
                        WinitWindowEvent::RedrawRequested => {
                            // RFC-HAL-045: Get latest frame from swapchain
                            if let Some(frame) = scene_swapchain.latest() {
                                if let Err(e) = renderer.render(&frame.scene) {
                                    tracing::error!("Render error: {:?}", e);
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
