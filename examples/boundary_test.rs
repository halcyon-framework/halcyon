// Focused boundary test for Button 5 vertical edge
// Tests exact pixel boundaries to detect off-by-one errors

use halcyon::prelude::*;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .init();

    println!("\n========================================");
    println!("BUTTON BOUNDARY TEST - EXACT PIXEL PRECISION");
    println!("========================================\n");

    let mut tree = build_showcase_structure();
    let root = tree.root.unwrap();

    let theme = Theme::dark();
    let mut text_engine_stub = StubTextEngine;

    // Layout
    let window_size = Size::new(800.0, 600.0);
    let constraints = Constraints::loose(window_size);
    layout_tree(&mut tree, root, constraints, &theme, &mut text_engine_stub);

    // Extract Button 5 exact coordinates from layout
    println!("--- BUTTON 5 COORDINATES ---\n");

    // Use WidgetId to find the correct NodeId
    let column_node_id = tree.find_by_id(WidgetId(1)).unwrap();
    let row_node_id = tree.find_by_id(WidgetId(4)).unwrap();
    let button5_node_id = tree.find_by_id(WidgetId(5)).unwrap();

    let (button_abs_x, button_abs_y, button_width, button_height) = {
        let column = tree.node(column_node_id).unwrap();
        let row = tree.node(row_node_id).unwrap();
        let button = tree.node(button5_node_id).unwrap();

        // Accumulate absolute positions exactly as hit-test does:
        // Column is root at (0, 0)
        let column_abs_x = 0.0;
        let column_abs_y = 0.0;

        // Row absolute = column_abs + row.rect
        let row_abs_x = column_abs_x + row.rect.x;
        let row_abs_y = column_abs_y + row.rect.y;

        // Button absolute = row_abs + button.rect
        let button_abs_x = row_abs_x + button.rect.x;
        let button_abs_y = row_abs_y + button.rect.y;

        println!("Column WidgetId(1):");
        println!(
            "  Relative rect: ({:.1}, {:.1}, {:.1}x{:.1})",
            column.rect.x, column.rect.y, column.rect.width, column.rect.height
        );
        println!(
            "  Absolute position: ({:.1}, {:.1})",
            column_abs_x, column_abs_y
        );
        println!();

        println!("Row WidgetId(4):");
        println!(
            "  Relative rect: ({:.1}, {:.1}, {:.1}x{:.1})",
            row.rect.x, row.rect.y, row.rect.width, row.rect.height
        );
        println!("  Absolute position: ({:.1}, {:.1})", row_abs_x, row_abs_y);
        println!();

        println!("Button WidgetId(5):");
        println!(
            "  Relative rect: ({:.1}, {:.1}, {:.1}x{:.1})",
            button.rect.x, button.rect.y, button.rect.width, button.rect.height
        );
        println!(
            "  Absolute position: ({:.1}, {:.1})",
            button_abs_x, button_abs_y
        );
        println!("  Absolute width: {:.1}", button.rect.width);
        println!("  Absolute height: {:.1}", button.rect.height);
        println!();

        (
            button_abs_x,
            button_abs_y,
            button.rect.width,
            button.rect.height,
        )
    };

    let button_top = button_abs_y;
    let button_bottom = button_abs_y + button_height;
    let button_center_x = button_abs_x + button_width / 2.0;

    println!("Button 5 vertical bounds:");
    println!("  Top:    {:.1}", button_top);
    println!("  Bottom: {:.1}", button_bottom);
    println!();

    // Test points at exact boundaries
    let test_positions = vec![
        (
            button_center_x,
            button_bottom - 1.0,
            "bottom - 1px (inside)",
        ),
        (button_center_x, button_bottom, "bottom (exact edge)"),
        (
            button_center_x,
            button_bottom + 1.0,
            "bottom + 1px (outside)",
        ),
        (
            button_center_x,
            button_bottom + 2.0,
            "bottom + 2px (outside)",
        ),
        (
            button_center_x,
            button_bottom + 5.0,
            "bottom + 5px (outside)",
        ),
    ];

    println!("\n--- BOUNDARY HIT-TESTS ---\n");

    for (x, y, desc) in test_positions {
        println!("Testing at ({:.1}, {:.1}) - {}:", x, y, desc);

        if let Some(result) = tree.hit_test(x, y) {
            let hit_widget = identify_widget_name(&tree, result.widget_id);
            println!("  ✓ HIT: {} WidgetId({})", hit_widget, result.widget_id.0);
            println!(
                "     local=({:.3}, {:.3})",
                result.local_pos.0, result.local_pos.1
            );
            println!(
                "     abs_bounds=({:.1}, {:.1}, {:.1}x{:.1})",
                result.absolute_bounds.0,
                result.absolute_bounds.1,
                result.absolute_bounds.2,
                result.absolute_bounds.3
            );

            // Check if Button 5 was hit when it shouldn't be
            if result.widget_id.0 == 5 && y >= button_bottom {
                println!(
                    "     ⚠️  ERROR: Button 5 hit at y={:.1} but bottom={:.1}",
                    y, button_bottom
                );
                println!(
                    "     ⚠️  Button should NOT be hit {:.1}px below its bottom edge!",
                    y - button_bottom
                );
            }
        } else {
            println!("  ✗ MISS: no widget hit");
        }
        println!();
    }

    println!("\n--- DIAGNOSIS ---");
    println!("Expected behavior:");
    println!(
        "  • bottom - 1px ({:.1}): SHOULD hit Button 5",
        button_bottom - 1.0
    );
    println!(
        "  • bottom ({:.1}):      SHOULD NOT hit Button 5 (exclusive upper bound)",
        button_bottom
    );
    println!(
        "  • bottom + 1px ({:.1}): SHOULD NOT hit Button 5",
        button_bottom + 1.0
    );
    println!();
    println!("Hit-test uses: pointer_y >= abs_y && pointer_y < abs_bottom");
    println!(
        "So at exact bottom ({:.1}), pointer_y < abs_bottom is FALSE → MISS ✓",
        button_bottom
    );
    println!();
}

fn build_showcase_structure() -> WidgetTree {
    let mut tree = WidgetTree::new();

    let root = tree.create_root(Box::new(Label::new("placeholder")), None, 0);

    let title = tree.add_child(
        root,
        Box::new(Label::new("Tier-1 Showcase").with_size(28.0)),
        None,
        0,
    );

    let div1 = tree.add_child(root, Box::new(Divider::horizontal(1.0)), None, 0);

    let button_row = tree.add_child(root, Box::new(Row::new(vec![]).with_spacing(10.0)), None, 0);

    let btn1_container = tree.add_child(
        button_row,
        Box::new(Container::new(NodeId(0), 0.0)),
        None,
        0,
    );
    let btn1_label = tree.add_child(btn1_container, Box::new(Label::new("Click Me")), None, 0);

    let (temp, _, _) = tree.take_widget(btn1_container).unwrap();
    drop(temp);
    tree.restore_widget(
        btn1_container,
        Box::new(Button::new(btn1_label).with_padding(8.0)),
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

    let (temp, _, _) = tree.take_widget(btn2_container).unwrap();
    drop(temp);
    tree.restore_widget(
        btn2_container,
        Box::new(Button::new(btn2_label).with_padding(8.0)),
        RectF::zero(),
    );
    let btn2 = btn2_container;

    let (temp, _, _) = tree.take_widget(button_row).unwrap();
    drop(temp);
    tree.restore_widget(
        button_row,
        Box::new(Row::new(vec![btn1, spacer, btn2]).with_spacing(10.0)),
        RectF::zero(),
    );

    let div2 = tree.add_child(root, Box::new(Divider::horizontal(1.0)), None, 0);

    let panel = tree.add_child(
        root,
        Box::new(Panel::new(NodeId(0)).with_padding(20.0)),
        None,
        0,
    );
    let panel_label = tree.add_child(panel, Box::new(Label::new("Inside Panel")), None, 0);

    let (temp, _, _) = tree.take_widget(panel).unwrap();
    drop(temp);
    tree.restore_widget(
        panel,
        Box::new(Panel::new(panel_label).with_padding(20.0)),
        RectF::zero(),
    );

    let (temp, _, _) = tree.take_widget(root).unwrap();
    drop(temp);
    tree.restore_widget(
        root,
        Box::new(Column::new(vec![title, div1, button_row, div2, panel]).with_spacing(20.0)),
        RectF::zero(),
    );

    tree
}

fn identify_widget_name(tree: &WidgetTree, widget_id: WidgetId) -> String {
    match widget_id.0 {
        1 => "Column".to_string(),
        2 => "Title Label".to_string(),
        3 => "Divider".to_string(),
        4 => "Row".to_string(),
        5 => "Button-1".to_string(),
        6 => "Button-1 Label".to_string(),
        7 => "Spacer".to_string(),
        8 => "Button-2".to_string(),
        9 => "Button-2 Label".to_string(),
        10 => "Divider".to_string(),
        11 => "Panel".to_string(),
        12 => "Panel Label".to_string(),
        _ => format!("Unknown({})", widget_id.0),
    }
}

struct StubTextEngine;

impl halcyon::core::text_engine::TextEngine for StubTextEngine {
    fn measure(&mut self, text: &str, font_size: f32) -> (f32, f32) {
        let width = text.len() as f32 * font_size * 0.6;
        let height = font_size * 1.2;
        (width, height)
    }

    fn metrics(&mut self, _text: &str, font_size: f32) -> halcyon::core::text_engine::TextMetrics {
        halcyon::core::text_engine::TextMetrics {
            ascent: font_size * 0.8,
            descent: font_size * 0.2,
            line_gap: 0.0,
            line_height: font_size * 1.2,
        }
    }

    fn shape(&mut self, text: &str, font_size: f32) -> halcyon::core::text_engine::GlyphRun {
        let (width, height) = self.measure(text, font_size);
        halcyon::core::text_engine::GlyphRun {
            glyphs: vec![],
            width,
            height,
            text: text.to_string(),
            font_size,
        }
    }

    fn draw(
        &mut self,
        _run: &halcyon::core::text_engine::GlyphRun,
        _x: f32,
        _y: f32,
        _color: halcyon::core::scene::Color,
        _builder: &mut halcyon::core::scene::SceneBuilder,
    ) {
    }
}
