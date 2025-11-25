// Minimal 2×3 Button Grid Showcase
// Tests hit-testing with only Column + Row + Button

use halcyon::core::event::Modifiers;
use halcyon::core::event_router::EventRouter;
use halcyon::core::input_fusion::InputFusion;
use halcyon::platform::window::{HalcyonEvent, convert_modifiers, convert_window_event};
use halcyon::prelude::*;
use std::sync::Arc;
use winit::event::{Event as WinitEvent, WindowEvent as WinitWindowEvent};
use winit::event_loop::ControlFlow;

fn main() {
    tracing_subscriber::fmt::init();

    let event_loop = create_event_loop();
    let window_obj = Window::new(&event_loop, "Button Grid", 400, 300);
    let scale_factor = window_obj.scale_factor;
    let window = Arc::new(window_obj.winit_window);

    // RFC-HAL-024: Pass physical size to renderer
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
    let mut input_fusion = InputFusion::new();
    let mut fused_events = Vec::new();
    let mut last_cursor_pos = (0.0, 0.0);
    let mut current_modifiers = Modifiers::default();

    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Wait);

            match event {
                WinitEvent::WindowEvent {
                    event: win_event, ..
                } => {
                    // Track modifier key state
                    if let WinitWindowEvent::ModifiersChanged(mods) = &win_event {
                        current_modifiers = convert_modifiers(&mods.state());
                    }

                    // Update cursor position for delta calculation
                    if let WinitWindowEvent::CursorMoved { position, .. } = &win_event {
                        let new_pos = (
                            position.x as f32 / scale_factor,
                            position.y as f32 / scale_factor,
                        );
                        // Convert event first, then update position
                        if let Some(halcyon_event) = convert_window_event(
                            &win_event,
                            scale_factor,
                            last_cursor_pos,
                            current_modifiers,
                        ) {
                            match halcyon_event {
                                HalcyonEvent::RawInput(raw) => {
                                    input_fusion.process_raw(raw, &mut fused_events);
                                    for fused in fused_events.drain(..) {
                                        event_router.route_input_event(&mut widget_tree, fused);
                                    }
                                    window.request_redraw();
                                }
                                HalcyonEvent::Window(_) => {}
                            }
                        }
                        last_cursor_pos = new_pos;
                    } else if let Some(halcyon_event) = convert_window_event(
                        &win_event,
                        scale_factor,
                        last_cursor_pos,
                        current_modifiers,
                    ) {
                        match halcyon_event {
                            HalcyonEvent::RawInput(raw) => {
                                input_fusion.process_raw(raw, &mut fused_events);
                                for fused in fused_events.drain(..) {
                                    event_router.route_input_event(&mut widget_tree, fused);
                                }
                                window.request_redraw();
                            }
                            HalcyonEvent::Window(_) => {}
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

fn build_button_grid() -> WidgetTree {
    let mut tree = WidgetTree::new();

    // Root placeholder - will be replaced with Column
    let root = tree.create_root(Box::new(Label::new("")), None, 0);

    // Row 1: Button 1 and Button 2
    let row1 = tree.add_child(root, Box::new(Row::new(vec![]).with_spacing(10.0)), None, 0);

    let btn1_container = tree.add_child(row1, Box::new(Container::new(NodeId(0), 0.0)), None, 0);
    let btn1_label = tree.add_child(btn1_container, Box::new(Label::new("Button 1")), None, 0);
    let (temp, _, _) = tree.take_widget(btn1_container).unwrap();
    drop(temp);
    tree.restore_widget(
        btn1_container,
        Box::new(Button::new(btn1_label).with_padding(12.0).on_click(|| {
            println!("Button 1 clicked");
        })),
        RectF::zero(),
    );
    let btn1 = btn1_container;

    let btn2_container = tree.add_child(row1, Box::new(Container::new(NodeId(0), 0.0)), None, 0);
    let btn2_label = tree.add_child(btn2_container, Box::new(Label::new("Button 2")), None, 0);
    let (temp, _, _) = tree.take_widget(btn2_container).unwrap();
    drop(temp);
    tree.restore_widget(
        btn2_container,
        Box::new(Button::new(btn2_label).with_padding(12.0).on_click(|| {
            println!("Button 2 clicked");
        })),
        RectF::zero(),
    );
    let btn2 = btn2_container;

    let (temp, _, _) = tree.take_widget(row1).unwrap();
    drop(temp);
    tree.restore_widget(
        row1,
        Box::new(Row::new(vec![btn1, btn2]).with_spacing(10.0)),
        RectF::zero(),
    );

    // Row 2: Button 3 and Button 4
    let row2 = tree.add_child(root, Box::new(Row::new(vec![]).with_spacing(10.0)), None, 0);

    let btn3_container = tree.add_child(row2, Box::new(Container::new(NodeId(0), 0.0)), None, 0);
    let btn3_label = tree.add_child(btn3_container, Box::new(Label::new("Button 3")), None, 0);
    let (temp, _, _) = tree.take_widget(btn3_container).unwrap();
    drop(temp);
    tree.restore_widget(
        btn3_container,
        Box::new(Button::new(btn3_label).with_padding(12.0).on_click(|| {
            println!("Button 3 clicked");
        })),
        RectF::zero(),
    );
    let btn3 = btn3_container;

    let btn4_container = tree.add_child(row2, Box::new(Container::new(NodeId(0), 0.0)), None, 0);
    let btn4_label = tree.add_child(btn4_container, Box::new(Label::new("Button 4")), None, 0);
    let (temp, _, _) = tree.take_widget(btn4_container).unwrap();
    drop(temp);
    tree.restore_widget(
        btn4_container,
        Box::new(Button::new(btn4_label).with_padding(12.0).on_click(|| {
            println!("Button 4 clicked");
        })),
        RectF::zero(),
    );
    let btn4 = btn4_container;

    let (temp, _, _) = tree.take_widget(row2).unwrap();
    drop(temp);
    tree.restore_widget(
        row2,
        Box::new(Row::new(vec![btn3, btn4]).with_spacing(10.0)),
        RectF::zero(),
    );

    // Row 3: Button 5 and Button 6
    let row3 = tree.add_child(root, Box::new(Row::new(vec![]).with_spacing(10.0)), None, 0);

    let btn5_container = tree.add_child(row3, Box::new(Container::new(NodeId(0), 0.0)), None, 0);
    let btn5_label = tree.add_child(btn5_container, Box::new(Label::new("Button 5")), None, 0);
    let (temp, _, _) = tree.take_widget(btn5_container).unwrap();
    drop(temp);
    tree.restore_widget(
        btn5_container,
        Box::new(Button::new(btn5_label).with_padding(12.0).on_click(|| {
            println!("Button 5 clicked");
        })),
        RectF::zero(),
    );
    let btn5 = btn5_container;

    let btn6_container = tree.add_child(row3, Box::new(Container::new(NodeId(0), 0.0)), None, 0);
    let btn6_label = tree.add_child(btn6_container, Box::new(Label::new("Button 6")), None, 0);
    let (temp, _, _) = tree.take_widget(btn6_container).unwrap();
    drop(temp);
    tree.restore_widget(
        btn6_container,
        Box::new(Button::new(btn6_label).with_padding(12.0).on_click(|| {
            println!("Button 6 clicked");
        })),
        RectF::zero(),
    );
    let btn6 = btn6_container;

    let (temp, _, _) = tree.take_widget(row3).unwrap();
    drop(temp);
    tree.restore_widget(
        row3,
        Box::new(Row::new(vec![btn5, btn6]).with_spacing(10.0)),
        RectF::zero(),
    );

    // Replace root with Column containing all rows
    let (temp, _, _) = tree.take_widget(root).unwrap();
    drop(temp);
    tree.restore_widget(
        root,
        Box::new(Column::new(vec![row1, row2, row3]).with_spacing(10.0)),
        RectF::zero(),
    );

    tree
}
