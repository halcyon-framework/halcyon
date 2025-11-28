// Text Quality Test — Visual debugging for font rendering
// Renders 50 lines of pangram text from size 6 to 55

use halcyon::prelude::*;
use std::sync::Arc;
use winit::event::{Event as WinitEvent, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

fn main() {
    tracing_subscriber::fmt::init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(&event_loop, "Text Quality Test", 1200, 1600);
    let scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    let physical_size = window.inner_size();
    let mut renderer = pollster::block_on(WgpuRenderer::new(
        window.clone(),
        physical_size.width,
        physical_size.height,
    ));

    let mut logical_width = physical_size.width as f32 / scale_factor;
    let mut logical_height = physical_size.height as f32 / scale_factor;

    // Pure black theme
    let theme = Theme::dark();

    let mut widget_tree = build_text_lines();
    let root = widget_tree.root.unwrap();

    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Wait);

            match event {
                WinitEvent::WindowEvent {
                    event: win_event, ..
                } => {
                    if let WinitWindowEvent::Focused(focused) = &win_event {
                        renderer.set_focused(*focused);
                        if *focused {
                            window.request_redraw();
                        }
                    }

                    match win_event {
                        WinitWindowEvent::CloseRequested => {
                            elwt.exit();
                        }
                        WinitWindowEvent::Resized(size) => {
                            renderer.resize(size.width, size.height);
                            logical_width = size.width as f32 / scale_factor;
                            logical_height = size.height as f32 / scale_factor;
                            window.request_redraw();
                        }
                        WinitWindowEvent::RedrawRequested => {
                            let constraints =
                                Constraints::loose(Size::new(logical_width, logical_height));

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

                            let scene = {
                                let text_engine = renderer.text_engine_mut();
                                paint_tree(&widget_tree, root, &theme, text_engine)
                            };

                            if let Err(e) = renderer.render(&scene) {
                                tracing::error!("Render error: {:?}", e);
                            }
                        }
                        _ => {}
                    }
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

fn build_text_lines() -> WidgetTree {
    let mut tree = WidgetTree::new();

    let root = tree.create_root(Box::new(Label::new("")), None, 0);

    // Create 50 text blocks, sizes 6 through 55
    let mut children = Vec::with_capacity(50);

    for size in 6..=55 {
        let text = format!(
            "The quick brown fox jumps over the lazy dog — SIZE: {}",
            size
        );
        let child = tree.add_child(
            root,
            Box::new(
                TextBlock::new(&text)
                    .with_size(size as f32)
                    .with_color(Color::WHITE)
                    .with_align(TextAlign::Left)
                    .with_wrap(false),
            ),
            None,
            0,
        );
        children.push(child);
    }

    // Replace root with Column
    let (temp, _, _) = tree.take_widget(root).unwrap();
    drop(temp);
    tree.restore_widget(
        root,
        Box::new(Column::new(children).with_spacing(20.0)),
        RectF::zero(),
    );

    tree
}
