// ScrollArea Stress Test - 100 Buttons
// Tests scroll offset correctness, event routing, hover/press/click while scrolling

use halcyon::core::event::Event as HalcyonEvent;
use halcyon::core::event_router::EventRouter;
use halcyon::platform::window::convert_window_event;
use halcyon::prelude::*;
use std::sync::Arc;
use winit::event::{Event as WinitEvent, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

const WINDOW_WIDTH: f32 = 800.0;
const WINDOW_HEIGHT: f32 = 600.0;
const BUTTONS_PER_ROW: usize = 5;
const NUM_ROWS: usize = 20;
const GUTTER: f32 = 8.0;
const BUTTON_HEIGHT: f32 = 50.0;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(
        &event_loop,
        "ScrollArea Stress Test - 100 Buttons",
        WINDOW_WIDTH as u32,
        WINDOW_HEIGHT as u32,
    );
    let scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    // RFC-HAL-030: Pass physical size to renderer
    let physical_size = window.inner_size();
    let mut renderer = pollster::block_on(WgpuRenderer::new(
        window.clone(),
        physical_size.width,
        physical_size.height,
    ));

    let theme = Theme::dark();

    let mut widget_tree = build_button_grid();
    let root = widget_tree.root.unwrap();

    let mut event_router = EventRouter::new();
    let mut last_cursor_pos = (0.0, 0.0);

    println!("=== ScrollArea Stress Test ===");
    println!(
        "100 buttons in {} rows x {} columns",
        NUM_ROWS, BUTTONS_PER_ROW
    );
    println!(
        "Full window ScrollArea ({}x{})",
        WINDOW_WIDTH, WINDOW_HEIGHT
    );
    println!("Scroll with mouse wheel");
    println!("Hover/click buttons while scrolling");
    println!("Watch logs for abs_rect and state changes");
    println!("==============================");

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
                            renderer.resize(size.width, size.height);

                            // Recompute logical constraints from new physical size
                            let scale = renderer.scale_factor();
                            let logical_w = size.width as f32 / scale;
                            let logical_h = size.height as f32 / scale;
                            let constraints = Constraints::loose(Size::new(logical_w, logical_h));

                            // Re-run layout with new constraints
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

                            window.request_redraw();
                        }
                        WinitWindowEvent::RedrawRequested => {
                            // Use actual window size for constraints
                            let physical_size = window.inner_size();
                            let scale = renderer.scale_factor();
                            let logical_w = physical_size.width as f32 / scale;
                            let logical_h = physical_size.height as f32 / scale;
                            let constraints = Constraints::loose(Size::new(logical_w, logical_h));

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

fn build_button_grid() -> WidgetTree {
    let mut tree = WidgetTree::new();

    // Create a placeholder root first
    let root = tree.create_root(Box::new(Label::new("")), None, 0);

    // Create ScrollArea - no fixed viewport, will use constraints
    let scroll_area = tree.add_child(root, Box::new(ScrollArea::new(NodeId(0))), None, 0);

    // Create content column using Flex for responsive layout
    let content_column = tree.add_child(
        scroll_area,
        Box::new(Flex::column().with_spacing(GUTTER)),
        None,
        0,
    );

    // Create rows with buttons
    let mut button_count = 0;

    for row_idx in 0..NUM_ROWS {
        // Create row using FlexRow with wrapping for responsive layout
        let row = tree.add_child(
            content_column,
            Box::new(Flex::row().with_spacing(GUTTER).with_wrap()),
            None,
            0,
        );

        for col_idx in 0..BUTTONS_PER_ROW {
            button_count += 1;
            let button_num = button_count;

            // Create container to hold button with fixed height only
            let container = tree.add_child(row, Box::new(Container::new(NodeId(0), 0.0)), None, 0);

            // Set flex to grow equally (responsive width)
            tree.set_flex(container, FlexParams::flexible(1.0));

            // Create button with label child
            let button = tree.add_child(
                container,
                Box::new(Button::new(NodeId(0)).with_padding(8.0)),
                None,
                0,
            );

            // Create label for button text
            let label = tree.add_child(
                button,
                Box::new(
                    Label::new(&format!("Button {}", button_num))
                        .with_size(14.0)
                        .with_color(Color::WHITE),
                ),
                None,
                0,
            );

            // Update button with correct child
            let (temp, _, _) = tree.take_widget(button).unwrap();
            drop(temp);
            tree.restore_widget(
                button,
                Box::new(Button::new(label).with_padding(8.0).on_click(move || {
                    println!(
                        "CLICK: Button {} (row {}, col {})",
                        button_num, row_idx, col_idx
                    );
                })),
                RectF::zero(),
            );

            // Update container with button and fixed height (width is flexible)
            let (temp, _, _) = tree.take_widget(container).unwrap();
            drop(temp);
            tree.restore_widget(
                container,
                Box::new(Container::new(button, 0.0).with_height(BUTTON_HEIGHT)),
                RectF::zero(),
            );
        }
    }

    // Update scroll_area with correct content NodeId
    let (temp, _, _) = tree.take_widget(scroll_area).unwrap();
    drop(temp);
    tree.restore_widget(
        scroll_area,
        Box::new(ScrollArea::new(content_column)),
        RectF::zero(),
    );

    // Replace root with scroll area container
    let (temp, _, _) = tree.take_widget(root).unwrap();
    drop(temp);
    tree.restore_widget(
        root,
        Box::new(Container::new(scroll_area, 0.0).with_background(Color::from_hex(0x1a1a1a))),
        RectF::new(0.0, 0.0, WINDOW_WIDTH, WINDOW_HEIGHT),
    );

    tree
}
