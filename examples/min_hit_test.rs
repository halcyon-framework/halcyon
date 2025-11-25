// Minimal deterministic test for coordinate propagation
// Tests: Column → Container (padding=20) → Row → Button → Label
// Container positioned at y=100 in Column
// No GUI - pure layout/paint/hit-test verification

use halcyon::prelude::*;

fn main() {
    // Enable logging
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .init();

    println!("\n========================================");
    println!("EXTENDED HIT-TEST COORDINATE VERIFICATION");
    println!("========================================\n");

    // Build extended tree: Column → [Spacer, Container(padding=20) → Row → Button → Label]
    let mut tree = build_extended_tree();
    let root = tree.root.unwrap();

    // Create minimal context for layout
    let theme = Theme::dark();
    let mut text_engine_stub = StubTextEngine;

    println!("--- PHASE 1: LAYOUT ---\n");

    // Run layout with fixed window size
    let window_size = Size::new(800.0, 600.0);
    let constraints = Constraints::loose(window_size);

    // Use the layout_tree helper
    let size = layout_tree(&mut tree, root, constraints, &theme, &mut text_engine_stub);
    println!(
        "Root layout complete: size={}x{}\n",
        size.width, size.height
    );

    // Print all node rects after layout
    println!("Layout results (relative rects stored in tree):");
    print_tree_rects(&tree, root, 0);
    println!();

    println!("\n--- PHASE 2: PAINT TRAVERSAL ---\n");

    // Paint traversal (logs will show absolute coordinate computation)
    let _scene = paint_tree(&tree, root, &theme, &mut text_engine_stub);
    println!("Paint complete\n");

    println!("\n--- PHASE 3: HIT-TESTING ---\n");

    // Test several pointer positions
    let test_positions = vec![
        (25.0, 125.0, "inside button (should be at abs y=120)"),
        (25.0, 160.0, "below button, above bottom of container"),
        (25.0, 200.0, "far below everything"),
    ];

    for (x, y, desc) in test_positions {
        println!("Testing pointer at ({}, {}) - {}:", x, y, desc);

        if let Some(result) = tree.hit_test(x, y) {
            println!(
                "  HIT: WidgetId({}) local=({:.1}, {:.1}) abs_bounds=({:.1}, {:.1}, {:.1}x{:.1})",
                result.widget_id.0,
                result.local_pos.0,
                result.local_pos.1,
                result.absolute_bounds.0,
                result.absolute_bounds.1,
                result.absolute_bounds.2,
                result.absolute_bounds.3
            );
        } else {
            println!("  MISS: no widget at this position");
        }
        println!();
    }

    println!("--- EXPECTED RESULTS ---\n");
    println!("Layout relative positions:");
    println!("  Root Column: (0, 0)");
    println!("  First child (Spacer): (0, 0) with height 100");
    println!("  Container: (0, 100) - positioned by Column after 100px spacer");
    println!("  Row (inside Container): (20, 20) - offset by Container padding");
    println!("  Button (inside Row): (0, 0) - relative to Row");
    println!();
    println!("Paint absolute positions:");
    println!("  Container: (0, 100)");
    println!("  Row: (0+20, 100+20) = (20, 120)");
    println!("  Button: (20+0, 120+0) = (20, 120)");
    println!();
    println!("Hit-test expectations:");
    println!("  (25, 125): Button at (20, 120) with height ~38 → inside (120 to 158) → HIT");
    println!("  (25, 160): Below button (>158) → MISS");
    println!("  (25, 200): Far below → MISS");
    println!();
    println!("--- VERIFICATION ---");
    println!("Compare PAINT child_abs and HIT_TEST abs for same WidgetId - must match!\n");
}

fn build_extended_tree() -> WidgetTree {
    let mut tree = WidgetTree::new();

    // Create root Column placeholder
    let root = tree.create_root(Box::new(Label::new("placeholder")), None, 0);

    // Create first spacer (will position at y=0, height=100)
    let spacer1 = tree.add_child(root, Box::new(Spacer::fixed(100.0)), None, 0);

    // Create Container with padding=20
    let container = tree.add_child(root, Box::new(Container::new(NodeId(0), 20.0)), None, 0);

    // Create Row inside Container
    let row = tree.add_child(
        container,
        Box::new(Row::new(vec![]).with_spacing(10.0)),
        None,
        0,
    );

    // Create Button container (will be replaced)
    let button_container = tree.add_child(row, Box::new(Container::new(NodeId(0), 0.0)), None, 0);

    // Create Label inside Button
    let button_label = tree.add_child(button_container, Box::new(Label::new("Click Me")), None, 0);

    // Replace button_container with actual Button
    let (temp_container, _, _) = tree.take_widget(button_container).unwrap();
    drop(temp_container);
    tree.restore_widget(
        button_container,
        Box::new(Button::new(button_label).with_padding(8.0)),
        RectF::zero(),
    );
    let button = button_container;

    // Update Row to reference Button
    let (row_widget, _, _) = tree.take_widget(row).unwrap();
    drop(row_widget);
    tree.restore_widget(
        row,
        Box::new(Row::new(vec![button]).with_spacing(10.0)),
        RectF::zero(),
    );

    // Update Container to reference Row
    let (container_widget, _, _) = tree.take_widget(container).unwrap();
    drop(container_widget);
    tree.restore_widget(
        container,
        Box::new(Container::new(row, 20.0)),
        RectF::zero(),
    );

    // Create second spacer below container
    let spacer2 = tree.add_child(root, Box::new(Spacer::fixed(50.0)), None, 0);

    // Replace root with actual Column containing: spacer1, container, spacer2
    let (placeholder, _, _) = tree.take_widget(root).unwrap();
    drop(placeholder);
    tree.restore_widget(
        root,
        Box::new(Column::new(vec![spacer1, container, spacer2]).with_spacing(0.0)),
        RectF::zero(),
    );

    tree
}

fn print_tree_rects(tree: &WidgetTree, node_id: NodeId, depth: usize) {
    if let Some(node) = tree.node(node_id) {
        let indent = "  ".repeat(depth);
        println!(
            "{}WidgetId({}) rect=({:.1}, {:.1}, {:.1}x{:.1})",
            indent, node.id.0, node.rect.x, node.rect.y, node.rect.width, node.rect.height
        );

        let children = tree.children(node_id);
        for child_id in children {
            print_tree_rects(tree, child_id, depth + 1);
        }
    }
}

// Stub text engine for testing
struct StubTextEngine;

impl halcyon::core::text_engine::TextEngine for StubTextEngine {
    fn measure(&mut self, text: &str, font_size: f32) -> (f32, f32) {
        // Simple estimation: 0.6 * font_size per character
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
        // No-op for testing
    }
}
