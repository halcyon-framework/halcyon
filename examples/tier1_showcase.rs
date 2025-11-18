// RFC-HAL-011: Tier-1 Widget Showcase
// Demonstrates all 9 tier-1 widgets with full interactivity

use halcyon::core::event::Event as HalcyonEvent;
use halcyon::core::event_router::EventRouter;
use halcyon::platform::window::convert_window_event;
use halcyon::prelude::*;
use std::sync::Arc;
use winit::event::{Event as WinitEvent, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

fn main() {
    run_tier1_showcase();
}

pub fn run_tier1_showcase() {
    tracing_subscriber::fmt::init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(&event_loop, "Tier-1 Showcase", 800, 600);
    let scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    let mut renderer = pollster::block_on(WgpuRenderer::new(window.clone(), 800, 600));

    let theme = Theme::dark();

    let mut widget_tree = build_showcase_tree(&theme);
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
                    // Convert winit event to Halcyon event
                    if let Some(halcyon_event) =
                        convert_window_event(&win_event, scale_factor, last_cursor_pos)
                    {
                        match &halcyon_event {
                            HalcyonEvent::Pointer(pointer_event) => {
                                // Update cursor position for Move events
                                if let halcyon::core::event::PointerEventKind::Move =
                                    pointer_event.kind
                                {
                                    last_cursor_pos =
                                        (pointer_event.global_pos.0, pointer_event.global_pos.1);
                                }
                                // Route pointer event through widget tree
                                event_router
                                    .route_pointer_event(&mut widget_tree, pointer_event.clone());
                                // Request redraw after event
                                window.request_redraw();
                            }
                            HalcyonEvent::Key(key_event) => {
                                event_router.route_key_event(&mut widget_tree, key_event.clone());
                                window.request_redraw();
                            }
                            _ => {}
                        }
                    }

                    // Handle window events
                    match win_event {
                        WinitWindowEvent::CloseRequested => {
                            elwt.exit();
                        }
                        WinitWindowEvent::Resized(size) => {
                            renderer.resize(size.width, size.height);
                            window.request_redraw();
                        }
                        WinitWindowEvent::RedrawRequested => {
                            let constraints = Constraints::loose(Size::new(800.0, 600.0));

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

fn build_showcase_tree(theme: &Theme) -> WidgetTree {
    let mut tree = WidgetTree::new();

    // Create root placeholder - will be replaced with Column at the end
    // All widgets must be tree children of root for hit-testing to work
    let root = tree.create_root(Box::new(Label::new("")), None, 0);

    // ========================================
    // Section 1: Title Label
    // ========================================
    let title_label = tree.add_child(
        root,
        Box::new(
            Label::new("Tier-1 Showcase")
                .with_size(28.0)
                .with_color(theme.colors.primary),
        ),
        None,
        0,
    );

    let div1 = tree.add_child(root, Box::new(Divider::horizontal(1.0)), None, 0);

    // ========================================
    // Section 2: Row with Buttons and Spacer
    // ========================================
    // Create button_row first, then add buttons as its children
    let button_row = tree.add_child(root, Box::new(Row::new(vec![]).with_spacing(10.0)), None, 0);

    // Button needs to own its label in tree hierarchy for proper hit-testing
    // Create buttons as children of button_row
    let btn1_container = tree.add_child(
        button_row,
        Box::new(Container::new(NodeId(0), 0.0)),
        None,
        0,
    );
    let btn1_label = tree.add_child(btn1_container, Box::new(Label::new("Click Me")), None, 0);

    // Now replace container with actual button
    let (container_widget, _, _) = tree.take_widget(btn1_container).unwrap();
    drop(container_widget);
    tree.restore_widget(
        btn1_container,
        Box::new(Button::new(btn1_label).on_click(|| {
            println!("Button clicked!");
        })),
        RectF::zero(),
    );
    let btn1 = btn1_container;

    let spacer = tree.add_child(button_row, Box::new(Spacer::flex()), None, 0);

    let btn2_container = tree.add_child(
        button_row,
        Box::new(Container::new(NodeId(0), 0.0)),
        None,
        0,
    );
    let btn2_label = tree.add_child(btn2_container, Box::new(Label::new("Another")), None, 0);

    let (container_widget, _, _) = tree.take_widget(btn2_container).unwrap();
    drop(container_widget);
    tree.restore_widget(
        btn2_container,
        Box::new(Button::new(btn2_label).on_click(|| {
            println!("Another clicked!");
        })),
        RectF::zero(),
    );
    let btn2 = btn2_container;

    // Now update button_row to have the correct children
    let (row_widget, _, _) = tree.take_widget(button_row).unwrap();
    drop(row_widget);
    tree.restore_widget(
        button_row,
        Box::new(Row::new(vec![btn1, spacer, btn2]).with_spacing(10.0)),
        RectF::zero(),
    );

    let div2 = tree.add_child(root, Box::new(Divider::horizontal(1.0)), None, 0);

    // ========================================
    // Section 3: Panel with Column
    // ========================================
    // Create panel first
    let panel = tree.add_child(
        root,
        Box::new(
            Panel::new(NodeId(0))
                .with_padding(20.0)
                .with_border(Color::from_hex(0x5bc0ff), 2.0),
        ),
        None,
        0,
    );

    // Create column as child of panel
    let panel_column = tree.add_child(
        panel,
        Box::new(Column::new(vec![]).with_spacing(5.0)),
        None,
        0,
    );

    // Add labels as children of panel_column
    let panel_label1 = tree.add_child(panel_column, Box::new(Label::new("Inside Panel")), None, 0);

    let panel_label2 = tree.add_child(
        panel_column,
        Box::new(Label::new("With padding and border")),
        None,
        0,
    );

    // Update panel_column to have the correct children
    let (col_widget, _, _) = tree.take_widget(panel_column).unwrap();
    drop(col_widget);
    tree.restore_widget(
        panel_column,
        Box::new(Column::new(vec![panel_label1, panel_label2]).with_spacing(5.0)),
        RectF::zero(),
    );

    // Update panel to have the correct child
    let (panel_widget, _, _) = tree.take_widget(panel).unwrap();
    drop(panel_widget);
    tree.restore_widget(
        panel,
        Box::new(
            Panel::new(panel_column)
                .with_padding(20.0)
                .with_border(Color::from_hex(0x5bc0ff), 2.0),
        ),
        RectF::zero(),
    );

    let div3 = tree.add_child(root, Box::new(Divider::horizontal(1.0)), None, 0);

    // ========================================
    // Section 4: ScrollArea with 50 labels
    // ========================================
    // Create container first
    let scroll_area_box = tree.add_child(
        root,
        Box::new(Container::new(NodeId(0), 0.0).with_height(350.0)),
        None,
        0,
    );

    // Create scroll_area as child of container
    let scroll_area = tree.add_child(
        scroll_area_box,
        Box::new(ScrollArea::new(NodeId(0))),
        None,
        0,
    );

    // Create scroll_column as child of scroll_area
    let scroll_column = tree.add_child(
        scroll_area,
        Box::new(Column::new(vec![]).with_spacing(2.0)),
        None,
        0,
    );

    // Add labels as children of scroll_column
    let mut scroll_labels = Vec::new();
    for i in 0..50 {
        let label = tree.add_child(
            scroll_column,
            Box::new(Label::new(&format!("Row #{}", i))),
            None,
            0,
        );
        scroll_labels.push(label);
    }

    // Update scroll_column to have the correct children
    let (col_widget, _, _) = tree.take_widget(scroll_column).unwrap();
    drop(col_widget);
    tree.restore_widget(
        scroll_column,
        Box::new(Column::new(scroll_labels).with_spacing(2.0)),
        RectF::zero(),
    );

    // Update scroll_area to have the correct child
    let (scroll_widget, _, _) = tree.take_widget(scroll_area).unwrap();
    drop(scroll_widget);
    tree.restore_widget(
        scroll_area,
        Box::new(ScrollArea::new(scroll_column)),
        RectF::zero(),
    );

    // Update container to have the correct child
    let (container_widget, _, _) = tree.take_widget(scroll_area_box).unwrap();
    drop(container_widget);
    tree.restore_widget(
        scroll_area_box,
        Box::new(Container::new(scroll_area, 0.0).with_height(350.0)),
        RectF::zero(),
    );

    let div4 = tree.add_child(root, Box::new(Divider::horizontal(1.0)), None, 0);

    // ========================================
    // Section 5: Container with Label
    // ========================================
    // Create container first
    let container = tree.add_child(
        root,
        Box::new(Container::new(NodeId(0), 20.0).with_background(Color::from_hex(0x333333))),
        None,
        0,
    );

    // Add label as child of container
    let container_label = tree.add_child(
        container,
        Box::new(Label::new("Inside Container with padding")),
        None,
        0,
    );

    // Update container to have the correct child
    let (container_widget, _, _) = tree.take_widget(container).unwrap();
    drop(container_widget);
    tree.restore_widget(
        container,
        Box::new(Container::new(container_label, 20.0).with_background(Color::from_hex(0x333333))),
        RectF::zero(),
    );

    let div5 = tree.add_child(root, Box::new(Divider::horizontal(1.0)), None, 0);

    // ========================================
    // Replace root placeholder with actual Column
    // ========================================
    // Now replace the placeholder root with the actual Column widget
    // All widgets are tree children AND logical children for proper hit-testing
    let (placeholder_widget, _, _) = tree.take_widget(root).unwrap();
    drop(placeholder_widget);
    tree.restore_widget(
        root,
        Box::new(
            Column::new(vec![
                title_label,
                div1,
                button_row,
                div2,
                panel,
                div3,
                scroll_area_box,
                div4,
                container,
                div5,
            ])
            .with_spacing(20.0),
        ),
        RectF::zero(),
    );

    tree
}
