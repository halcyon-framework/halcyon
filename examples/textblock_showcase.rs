// RFC-HAL-025: TextBlock Multi-line Text Showcase
// Demonstrates text wrapping, paragraphs, and alignment

use halcyon::prelude::*;
use std::sync::Arc;
use winit::event::{Event as WinitEvent, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

fn main() {
    tracing_subscriber::fmt::init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(&event_loop, "TextBlock Showcase", 800, 600);
    let scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    let physical_size = window.inner_size();
    let mut renderer = pollster::block_on(WgpuRenderer::new(
        window.clone(),
        physical_size.width,
        physical_size.height,
    ));

    // Track current logical size for constraints
    let mut logical_width = physical_size.width as f32 / scale_factor;
    let mut logical_height = physical_size.height as f32 / scale_factor;

    let theme = Theme::dark();

    let mut widget_tree = build_showcase();
    let root = widget_tree.root.unwrap();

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

                    match win_event {
                        WinitWindowEvent::CloseRequested => {
                            elwt.exit();
                        }
                        WinitWindowEvent::Resized(size) => {
                            renderer.resize(size.width, size.height);
                            // Update logical size for constraints
                            logical_width = size.width as f32 / scale_factor;
                            logical_height = size.height as f32 / scale_factor;
                            window.request_redraw();
                        }
                        WinitWindowEvent::RedrawRequested => {
                            // Use current window size for constraints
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

fn build_showcase() -> WidgetTree {
    let mut tree = WidgetTree::new();

    // Root Column with all examples
    let root = tree.create_root(Box::new(Label::new("")), None, 0);

    // Example 1: Basic wrapping text
    let text1 = tree.add_child(
        root,
        Box::new(
            TextBlock::new(
                "This is a long piece of text that should wrap automatically when it reaches the edge of its container. \
                 The TextBlock widget handles line breaking and respects word boundaries.",
            )
            .with_size(26.0)
            .with_color(Color::WHITE)
            .with_align(TextAlign::Left),
        ),
        None,
        0,
    );

    // Example 2: Multiple paragraphs
    let text2 = tree.add_child(
        root,
        Box::new(
            TextBlock::new(
                "First paragraph with some content.\n\n\
                 Second paragraph starts here after a blank line.\n\n\
                 Third paragraph demonstrates hard line breaks.",
            )
            .with_size(21.0)
            .with_color(Color::from_hex(0x5bc0ff))
            .with_align(TextAlign::Left),
        ),
        None,
        0,
    );

    // Example 3: Center aligned
    let text3 = tree.add_child(
        root,
        Box::new(
            TextBlock::new("Center aligned text\nwith multiple lines\nthat should be centered.")
                .with_size(24.0)
                .with_color(Color::from_hex(0xff9f43))
                .with_align(TextAlign::Center),
        ),
        None,
        0,
    );

    // Example 4: Right aligned
    let text4 = tree.add_child(
        root,
        Box::new(
            TextBlock::new("Right aligned text\naligned to the right edge.")
                .with_size(22.0)
                .with_color(Color::from_hex(0x10ac84))
                .with_align(TextAlign::Right),
        ),
        None,
        0,
    );

    // Example 5: No wrapping
    let text5 = tree.add_child(
        root,
        Box::new(
            TextBlock::new("This text has wrapping disabled. It will extend beyond its container if necessary.")
                .with_size(16.0)
                .with_color(Color::from_hex(0xee5a24))
                .with_wrap(false),
        ),
        None,
        0,
    );

    // Replace root with Column
    let (temp, _, _) = tree.take_widget(root).unwrap();
    drop(temp);
    tree.restore_widget(
        root,
        Box::new(Column::new(vec![text1, text2, text3, text4, text5]).with_spacing(20.0)),
        RectF::zero(),
    );

    tree
}
