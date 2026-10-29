// Focused boundary test for Button 5 vertical edge
// Tests exact pixel boundaries to detect off-by-one errors
// SPEC-HAL-087: Updated to use NodeId-based lookup instead of WidgetId

use halcyon::prelude::*;
use halcyon::replace_widget;

/// Holds the key NodeIds we need for testing
struct ShowcaseNodes {
    root: NodeId,
    button_row: NodeId,
    btn1: NodeId,
}

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .init();

    println!("\n========================================");
    println!("BUTTON BOUNDARY TEST - EXACT PIXEL PRECISION");
    println!("========================================\n");

    let (mut tree, nodes) = build_showcase_structure();
    let root = tree.root().unwrap();

    let theme = Theme::dark();
    let mut text_engine_stub = StubTextEngine;

    // Layout
    let window_size = Size::new(800.0, 600.0);
    let constraints = Constraints::loose(window_size);
    layout_tree(
        &mut tree,
        root,
        constraints,
        &theme,
        &mut text_engine_stub,
        None,
    );

    // Extract Button 5 exact coordinates from layout
    println!("--- BUTTON 1 COORDINATES ---\n");

    // Use NodeIds directly instead of WidgetId lookup
    let column_node_id = nodes.root;
    let row_node_id = nodes.button_row;
    let button1_node_id = nodes.btn1;

    let (button_abs_x, button_abs_y, button_width, button_height) = {
        // Use tree accessor methods for private rect field (SPEC-HAL-141)
        let column_rect = tree.get_rect(column_node_id).unwrap();
        let row_rect = tree.get_rect(row_node_id).unwrap();
        let button_rect = tree.get_rect(button1_node_id).unwrap();

        // Accumulate absolute positions exactly as hit-test does:
        // Column is root at (0, 0)
        let column_abs_x = 0.0;
        let column_abs_y = 0.0;

        // Row absolute = column_abs + row.rect
        let row_abs_x = column_abs_x + row_rect.x;
        let row_abs_y = column_abs_y + row_rect.y;

        // Button absolute = row_abs + button.rect
        let button_abs_x = row_abs_x + button_rect.x;
        let button_abs_y = row_abs_y + button_rect.y;

        println!("FlexColumn (root):");
        println!(
            "  Relative rect: ({:.1}, {:.1}, {:.1}x{:.1})",
            column_rect.x, column_rect.y, column_rect.width, column_rect.height
        );
        println!(
            "  Absolute position: ({:.1}, {:.1})",
            column_abs_x, column_abs_y
        );
        println!();

        println!("FlexRow:");
        println!(
            "  Relative rect: ({:.1}, {:.1}, {:.1}x{:.1})",
            row_rect.x, row_rect.y, row_rect.width, row_rect.height
        );
        println!("  Absolute position: ({:.1}, {:.1})", row_abs_x, row_abs_y);
        println!();

        println!("Button-1:");
        println!(
            "  Relative rect: ({:.1}, {:.1}, {:.1}x{:.1})",
            button_rect.x, button_rect.y, button_rect.width, button_rect.height
        );
        println!(
            "  Absolute position: ({:.1}, {:.1})",
            button_abs_x, button_abs_y
        );
        println!("  Absolute width: {:.1}", button_rect.width);
        println!("  Absolute height: {:.1}", button_rect.height);
        println!();

        (
            button_abs_x,
            button_abs_y,
            button_rect.width,
            button_rect.height,
        )
    };

    let button_tree_id = tree.node(button1_node_id).unwrap().id();

    let button_top = button_abs_y;
    let button_bottom = button_abs_y + button_height;
    let button_center_x = button_abs_x + button_width / 2.0;

    println!("Button 1 vertical bounds:");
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
            let hit_widget = format!("TreeWidgetId({})", result.widget_id.0);
            println!("  HIT: {}", hit_widget);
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

            // Check if Button 1 was hit when it shouldn't be
            if result.widget_id == button_tree_id && y >= button_bottom {
                println!(
                    "     ERROR: Button 1 hit at y={:.1} but bottom={:.1}",
                    y, button_bottom
                );
                println!(
                    "     Button should NOT be hit {:.1}px below its bottom edge!",
                    y - button_bottom
                );
            }
        } else {
            println!("  MISS: no widget hit");
        }
        println!();
    }

    println!("\n--- DIAGNOSIS ---");
    println!("Expected behavior:");
    println!(
        "  bottom - 1px ({:.1}): SHOULD hit Button 1",
        button_bottom - 1.0
    );
    println!(
        "  bottom ({:.1}):      SHOULD NOT hit Button 1 (exclusive upper bound)",
        button_bottom
    );
    println!(
        "  bottom + 1px ({:.1}): SHOULD NOT hit Button 1",
        button_bottom + 1.0
    );
    println!();
    println!("Hit-test uses: pointer_y >= abs_y && pointer_y < abs_bottom");
    println!(
        "So at exact bottom ({:.1}), pointer_y < abs_bottom is FALSE -> MISS",
        button_bottom
    );
    println!();
}

fn build_showcase_structure() -> (WidgetTree, ShowcaseNodes) {
    let mut tree = WidgetTree::new();

    // SPEC-HAL-011 v2.0: Use Flex::column() instead of Column
    let root = tree.create_root(Box::new(Flex::column().with_spacing(20.0)), None, 0);

    let _title = tree.add_child(
        root,
        Box::new(Label::new("Tier-1 Showcase").with_size(28.0)),
        None,
        0,
    );

    let _div1 = tree.add_child(root, Box::new(Divider::horizontal()), None, 0);

    // SPEC-HAL-011 v2.0: Use Flex::row() instead of Row
    let button_row = tree.add_child(root, Box::new(Flex::row().with_spacing(10.0)), None, 0);

    // Button 1: Create placeholder, add label child, then replace with Button
    let btn1_container = tree.add_child(button_row, Box::new(Label::new("placeholder")), None, 0);
    let btn1_label = tree.add_child(btn1_container, Box::new(Label::new("Click Me")), None, 0);

    replace_widget!(
        tree,
        btn1_container,
        Button::new(btn1_label).with_padding(8.0)
    );
    let btn1 = btn1_container;

    // SPEC-HAL-011 v2.0: FlexSpacer with flex grow
    let spacer = tree.add_child(button_row, Box::new(FlexSpacer::new()), None, 0);
    tree.set_flex(spacer, FlexParams::flexible(1.0));

    // Button 2: Create placeholder, add label child, then replace with Button
    let btn2_container = tree.add_child(button_row, Box::new(Label::new("placeholder")), None, 0);
    let btn2_label = tree.add_child(btn2_container, Box::new(Label::new("Another")), None, 0);

    replace_widget!(
        tree,
        btn2_container,
        Button::new(btn2_label).with_padding(8.0)
    );
    let _btn2 = btn2_container;

    let _div2 = tree.add_child(root, Box::new(Divider::horizontal()), None, 0);

    // Panel: Create placeholder, add label child, then replace with Panel
    let panel = tree.add_child(root, Box::new(Label::new("placeholder")), None, 0);
    let panel_label = tree.add_child(panel, Box::new(Label::new("Inside Panel")), None, 0);

    replace_widget!(tree, panel, Panel::new(panel_label).with_padding(20.0));

    let nodes = ShowcaseNodes {
        root,
        button_row,
        btn1,
    };

    (tree, nodes)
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
            binding: None,
            clusters: vec![],
            glyphs: vec![],
            width,
            height,
            text: text.to_string(),
            font_size,
            ascent: font_size * 0.8,
            descent: font_size * 0.2,
        }
    }

    fn draw(
        &mut self,
        _run: &halcyon::core::text_engine::GlyphRun,
        _x: f32,
        _y: f32,
        _color: halcyon::core::paint::Color,
        _z_index: halcyon::core::paint::ZIndex,
        _sink: &mut dyn halcyon::core::paint::PaintSink,
    ) {
    }

    fn draw_with_backgrounds(
        &mut self,
        _run: &halcyon::core::text_engine::GlyphRun,
        _x: f32,
        _y: f32,
        _color: halcyon::core::paint::Color,
        _backgrounds: Vec<halcyon::core::paint::TextBackgroundSpan>,
        _z_index: halcyon::core::paint::ZIndex,
        _sink: &mut dyn halcyon::core::paint::PaintSink,
    ) {
    }
}
