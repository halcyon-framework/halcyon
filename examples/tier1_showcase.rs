// RFC-HAL-011: Tier-1 Widget Showcase
// Demonstrates all 9 tier-1 widgets with full interactivity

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
    let window = Arc::new(window_obj.winit_window);

    let mut renderer = pollster::block_on(WgpuRenderer::new(window.clone(), 800, 600));

    let theme = Theme::dark();

    let mut widget_tree = build_showcase_tree(&theme);
    let root = widget_tree.root.unwrap();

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
                        renderer.resize(size.width, size.height);
                    }
                    WinitWindowEvent::RedrawRequested => {
                        let constraints = Constraints::loose(Size::new(800.0, 600.0));

                        {
                            let text_engine = renderer.text_engine_mut();
                            layout_tree(&mut widget_tree, root, constraints, &theme, text_engine);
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

fn build_showcase_tree(theme: &Theme) -> WidgetTree {
    let mut tree = WidgetTree::new();

    // Create dummy parent for widgets (they shouldn't be tree children of root Column
    // since Column paints its logical children explicitly)
    let dummy = tree.create_root(Box::new(Label::new("")), None, 0);

    // ========================================
    // Section 1: Title Label
    // ========================================
    let title_label = tree.add_child(
        dummy,
        Box::new(
            Label::new("Tier-1 Showcase")
                .with_size(28.0)
                .with_color(theme.colors.primary),
        ),
        None,
        0,
    );

    let div1 = tree.add_child(dummy, Box::new(Divider::horizontal(1.0)), None, 0);

    // ========================================
    // Section 2: Row with Buttons and Spacer
    // ========================================
    let btn1_label = tree.add_child(dummy, Box::new(Label::new("Click Me")), None, 0);

    let btn1 = tree.add_child(
        dummy,
        Box::new(Button::new(btn1_label).on_click(|| {
            println!("Button clicked!");
        })),
        None,
        0,
    );

    let spacer = tree.add_child(dummy, Box::new(Spacer::flex()), None, 0);

    let btn2_label = tree.add_child(dummy, Box::new(Label::new("Another")), None, 0);

    let btn2 = tree.add_child(
        dummy,
        Box::new(Button::new(btn2_label).on_click(|| {
            println!("Another clicked!");
        })),
        None,
        0,
    );

    let button_row = tree.add_child(
        dummy,
        Box::new(Row::new(vec![btn1, spacer, btn2]).with_spacing(10.0)),
        None,
        0,
    );

    let div2 = tree.add_child(dummy, Box::new(Divider::horizontal(1.0)), None, 0);

    // ========================================
    // Section 3: Panel with Column
    // ========================================
    let panel_label1 = tree.add_child(dummy, Box::new(Label::new("Inside Panel")), None, 0);

    let panel_label2 = tree.add_child(
        dummy,
        Box::new(Label::new("With padding and border")),
        None,
        0,
    );

    let panel_column = tree.add_child(
        dummy,
        Box::new(Column::new(vec![panel_label1, panel_label2]).with_spacing(5.0)),
        None,
        0,
    );

    let panel = tree.add_child(
        dummy,
        Box::new(
            Panel::new(panel_column)
                .with_padding(20.0)
                .with_border(Color::from_hex(0x5bc0ff), 2.0),
        ),
        None,
        0,
    );

    let div3 = tree.add_child(dummy, Box::new(Divider::horizontal(1.0)), None, 0);

    // ========================================
    // Section 4: ScrollArea with 50 labels
    // ========================================
    let mut scroll_labels = Vec::new();
    for i in 0..50 {
        let label = tree.add_child(dummy, Box::new(Label::new(&format!("Row #{}", i))), None, 0);
        scroll_labels.push(label);
    }

    let scroll_column = tree.add_child(
        dummy,
        Box::new(Column::new(scroll_labels).with_spacing(2.0)),
        None,
        0,
    );

    let scroll_area = tree.add_child(dummy, Box::new(ScrollArea::new(scroll_column)), None, 0);

    // Wrap ScrollArea in fixed-height Container to demonstrate scrolling
    // Without height constraint, ScrollArea expands to fit all content
    let scroll_area_box = tree.add_child(
        dummy,
        Box::new(Container::new(scroll_area, 0.0).with_height(150.0)),
        None,
        0,
    );

    let div4 = tree.add_child(dummy, Box::new(Divider::horizontal(1.0)), None, 0);

    // ========================================
    // Section 5: Container with Label
    // ========================================
    let container_label = tree.add_child(
        dummy,
        Box::new(Label::new("Inside Container with padding")),
        None,
        0,
    );

    let container = tree.add_child(
        dummy,
        Box::new(Container::new(container_label, 20.0).with_background(Color::from_hex(0x333333))),
        None,
        0,
    );

    let div5 = tree.add_child(dummy, Box::new(Divider::horizontal(1.0)), None, 0);

    // ========================================
    // Create Root Column (replaces dummy)
    // ========================================
    // Column paints its logical children explicitly, so they should NOT be tree children
    tree.create_root(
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
            .with_spacing(10.0),
        ),
        None,
        0,
    );

    tree
}
