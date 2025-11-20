// ScrollArea Clipping Test
// Demonstrates that clipping is applied by paint traversal via clip_bounds()
// Not by ScrollArea widget directly

use halcyon::core::event::Event as HalcyonEvent;
use halcyon::core::event_router::EventRouter;
use halcyon::platform::window::convert_window_event;
use halcyon::prelude::*;
use std::sync::Arc;
use winit::event::{Event as WinitEvent, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

fn main() {
    tracing_subscriber::fmt::init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(&event_loop, "ScrollArea Clipping Test", 400, 300);
    let scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    let mut renderer = pollster::block_on(WgpuRenderer::new(window.clone(), 400, 300));

    let theme = Theme::dark();

    let mut widget_tree = build_scroll_test();
    let root = widget_tree.root.unwrap();

    let mut event_router = EventRouter::new();
    let mut last_cursor_pos = (0.0, 0.0);

    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Wait);

            match event {
                WinitEvent::WindowEvent {
                    event: win_event, ..
                } => {
                    // Update cursor position
                    if let WinitWindowEvent::CursorMoved { position, .. } = &win_event {
                        last_cursor_pos = (
                            position.x as f32 / scale_factor,
                            position.y as f32 / scale_factor,
                        );
                    }

                    // Convert and route events
                    if let Some(halcyon_event) =
                        convert_window_event(&win_event, scale_factor, last_cursor_pos)
                    {
                        match &halcyon_event {
                            HalcyonEvent::Pointer(pointer_event) => {
                                event_router
                                    .route_pointer_event(&mut widget_tree, pointer_event.clone());
                                window.request_redraw();
                            }
                            _ => {}
                        }
                    }

                    match win_event {
                        WinitWindowEvent::CloseRequested => {
                            elwt.exit();
                        }
                        WinitWindowEvent::Resized(size) => {
                            let logical_width = (size.width as f32 / scale_factor).round() as u32;
                            let logical_height = (size.height as f32 / scale_factor).round() as u32;
                            renderer.resize(logical_width, logical_height);
                            window.request_redraw();
                        }
                        WinitWindowEvent::RedrawRequested => {
                            let constraints = Constraints::loose(Size::new(400.0, 300.0));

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
                    window.request_redraw();
                }
                _ => {}
            }
        })
        .unwrap();
}

fn build_scroll_test() -> WidgetTree {
    let mut tree = WidgetTree::new();

    // Create a Column with large colored blocks that exceed viewport
    // Root will be a Container that constrains viewport to 150x100
    let root = tree.create_root(Box::new(Label::new("")), None, 0);

    // Create ScrollArea first, then add column as its child
    // This ensures paint traversal sees column as child of scroll_area
    // Use small 120x60 viewport so clipping is clearly visible on 200x200 blocks
    let scroll_area = tree.add_child(
        root,
        Box::new(ScrollArea::new(NodeId(0)).with_viewport_size(120.0, 60.0)),
        None,
        0,
    );

    // Create content: Column with three big colored rectangles (200x200 each)
    // Column is child of scroll_area, not root
    let column = tree.add_child(
        scroll_area,
        Box::new(Column::new(vec![]).with_spacing(10.0)),
        None,
        0,
    );

    // Red block - 200x200 (will be clipped)
    let red_container = tree.add_child(column, Box::new(Container::new(NodeId(0), 0.0)), None, 0);
    let red_label = tree.add_child(red_container, Box::new(Label::new("RED BLOCK")), None, 0);
    let (temp, _, _) = tree.take_widget(red_container).unwrap();
    drop(temp);
    tree.restore_widget(
        red_container,
        Box::new(
            Container::new(red_label, 20.0)
                .with_background(Color::from_hex(0xff4444))
                .with_width(200.0)
                .with_height(200.0),
        ),
        RectF::zero(),
    );

    // Green block - 200x200 (will be fully clipped initially)
    let green_container = tree.add_child(column, Box::new(Container::new(NodeId(0), 0.0)), None, 0);
    let green_label = tree.add_child(
        green_container,
        Box::new(Label::new("GREEN BLOCK")),
        None,
        0,
    );
    let (temp, _, _) = tree.take_widget(green_container).unwrap();
    drop(temp);
    tree.restore_widget(
        green_container,
        Box::new(
            Container::new(green_label, 20.0)
                .with_background(Color::from_hex(0x44ff44))
                .with_width(200.0)
                .with_height(200.0),
        ),
        RectF::zero(),
    );

    // Blue block - 200x200
    let blue_container = tree.add_child(column, Box::new(Container::new(NodeId(0), 0.0)), None, 0);
    let blue_label = tree.add_child(blue_container, Box::new(Label::new("BLUE BLOCK")), None, 0);
    let (temp, _, _) = tree.take_widget(blue_container).unwrap();
    drop(temp);
    tree.restore_widget(
        blue_container,
        Box::new(
            Container::new(blue_label, 20.0)
                .with_background(Color::from_hex(0x4444ff))
                .with_width(200.0)
                .with_height(200.0),
        ),
        RectF::zero(),
    );

    // Update column with children
    let (temp, _, _) = tree.take_widget(column).unwrap();
    drop(temp);
    tree.restore_widget(
        column,
        Box::new(
            Column::new(vec![red_container, green_container, blue_container]).with_spacing(10.0),
        ),
        RectF::zero(),
    );

    // Update scroll_area with correct content NodeId
    let (temp, _, _) = tree.take_widget(scroll_area).unwrap();
    drop(temp);
    tree.restore_widget(
        scroll_area,
        Box::new(ScrollArea::new(column).with_viewport_size(120.0, 60.0)),
        RectF::zero(),
    );

    // Replace root with a positioned container that holds the scroll area
    let (temp, _, _) = tree.take_widget(root).unwrap();
    drop(temp);

    tree.restore_widget(
        root,
        Box::new(Container::new(scroll_area, 0.0).with_background(Color::from_hex(0x333333))),
        RectF::new(50.0, 50.0, 120.0, 60.0),
    );

    println!("=== ScrollArea Clipping Test ===");
    println!("Viewport: 120x60 at position (50, 50)");
    println!("Content: Three 200x200 colored blocks (Red, Green, Blue)");
    println!("Expected: Only top-left 120x60 slice of red block visible");
    println!("Scroll with mouse wheel to see other blocks");
    println!("If clipping works, content NEVER escapes the 120x60 viewport");
    println!("================================");

    tree
}
