use halcyon::prelude::*;
use std::sync::Arc;
use winit::event::{Event as WinitEvent, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

fn main() {
    tracing_subscriber::fmt::init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(&event_loop, "Halcyon Text Demo", 800, 600);
    let scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    let mut renderer = pollster::block_on(WgpuRenderer::new(window.clone(), 800, 600));

    let theme = Theme::dark();

    let mut widget_tree = WidgetTree::new();

    // Create a label widget to demonstrate text rendering
    let label = Box::new(
        Label::new("Hello, Halcyon!")
            .with_size(32.0)
            .with_color(Color::from_hex(0x5bc0ff)),
    );
    let root = widget_tree.create_root(label, None, 0);

    // Add another label as a child
    let label2 = Box::new(
        Label::new("Text rendering with glyphon backend")
            .with_size(18.0)
            .with_color(Color::from_hex(0xff4d4f)),
    );
    widget_tree.add_child(root, label2, None, 1);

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
                        let constraints = Constraints::loose(Size::new(800.0, 600.0));

                        {
                            let text_engine = renderer.text_engine_mut();
                            layout_tree(&mut widget_tree, root, constraints, &theme, text_engine);
                        }

                        // Position the labels manually for now
                        if let Some(root_node) = widget_tree.node_mut(root) {
                            root_node.rect =
                                RectF::new(50.0, 50.0, root_node.rect.width, root_node.rect.height);
                        }

                        let children = widget_tree.children(root);
                        if let Some(&child) = children.first() {
                            if let Some(child_node) = widget_tree.node_mut(child) {
                                child_node.rect = RectF::new(
                                    50.0,
                                    100.0,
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
