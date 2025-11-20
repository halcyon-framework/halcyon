use halcyon::prelude::*;
use std::sync::Arc;
use winit::event::{Event as WinitEvent, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

fn main() {
    tracing_subscriber::fmt::init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(&event_loop, "Halcyon UI Framework", 1280, 720);
    let scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    let mut renderer = pollster::block_on(WgpuRenderer::new(window.clone(), 1280, 720));

    let theme = Theme::dark();

    let mut widget_tree = WidgetTree::new();

    // Demonstrate text rendering with Label widgets
    let title_label = Box::new(
        Label::new("Halcyon UI Framework")
            .with_size(32.0)
            .with_color(Color::from_hex(0x5bc0ff)),
    );
    let root = widget_tree.create_root(title_label, None, 0);

    let subtitle_label = Box::new(
        Label::new("GPU-accelerated text rendering with glyphon")
            .with_size(18.0)
            .with_color(Color::from_hex(0xff4d4f)),
    );
    widget_tree.add_child(root, subtitle_label, None, 1);

    let info_label = Box::new(
        Label::new("Phase 2: Text System - COMPLETE!")
            .with_size(14.0)
            .with_color(Color::WHITE),
    );
    widget_tree.add_child(root, info_label, None, 2);

    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Wait);

            match event {
                WinitEvent::WindowEvent {
                    event: win_event, ..
                } => match win_event {
                    WinitWindowEvent::CloseRequested => {
                        elwt.exit();
                    }
                    WinitWindowEvent::Resized(size) => {
                        // Convert physical → logical before passing to renderer
                        let logical_width = (size.width as f32 / scale_factor).round() as u32;
                        let logical_height = (size.height as f32 / scale_factor).round() as u32;
                        renderer.resize(logical_width, logical_height);
                    }
                    WinitWindowEvent::RedrawRequested => {
                        let constraints = Constraints::loose(Size::new(1280.0, 720.0));

                        {
                            let text_engine = renderer.text_engine_mut();
                            layout_tree(&mut widget_tree, root, constraints, &theme, text_engine);
                        }

                        // Position widgets - red box with white text on top
                        if let Some(root_node) = widget_tree.node_mut(root) {
                            root_node.rect = RectF::new(100.0, 100.0, 200.0, 50.0);
                        }

                        let children = widget_tree.children(root);
                        if let Some(&child) = children.first() {
                            if let Some(child_node) = widget_tree.node_mut(child) {
                                child_node.rect = RectF::new(
                                    110.0,
                                    110.0,
                                    child_node.rect.width,
                                    child_node.rect.height,
                                );
                            }
                        }

                        let scene = {
                            let text_engine = renderer.text_engine_mut();
                            paint_tree(&widget_tree, root, &theme, text_engine)
                        };

                        if let Err(e) = renderer.render(&scene) {
                            tracing::error!("Render error: {:?}", e);
                        }
                    }
                    _ => {}
                },
                WinitEvent::AboutToWait => {
                    window.request_redraw();
                }
                _ => {}
            }
        })
        .unwrap();
}
