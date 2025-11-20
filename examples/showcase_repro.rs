// Reproduce tier1_showcase structure to isolate button height discrepancy
// Tests for: layout.height > painted.height causing ghost hit-test area

use halcyon::prelude::*;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .init();

    println!("\n========================================");
    println!("TIER1 SHOWCASE REPRODUCTION TEST");
    println!("========================================\n");

    let mut tree = build_showcase_structure();
    let root = tree.root.unwrap();

    let theme = Theme::dark();
    let mut text_engine_stub = StubTextEngine;

    println!("--- PHASE 1: LAYOUT ---\n");

    let window_size = Size::new(800.0, 600.0);
    let constraints = Constraints::loose(window_size);

    let size = layout_tree(&mut tree, root, constraints, &theme, &mut text_engine_stub);
    println!(
        "Root layout complete: size={}x{}\n",
        size.width, size.height
    );

    println!("Layout results (relative rects):");
    print_tree_rects(&tree, root, 0);
    println!();

    // Extract button rects for analysis
    println!("\n--- BUTTON ANALYSIS ---\n");
    analyze_button_heights(&tree);

    println!("\n--- PHASE 2: PAINT TRAVERSAL ---\n");
    let _scene = paint_tree(&tree, root, &theme, &mut text_engine_stub);
    println!("Paint complete\n");

    println!("\n--- PHASE 3: HIT-TEST CRITICAL ZONE ---\n");

    // Find first button's absolute position from logs
    // Based on showcase structure: Column(spacing=20) → Row → Button
    // Expected: Button around y=20-60 range

    let critical_tests = vec![
        (50.0, 30.0, "inside first button visual area"),
        (50.0, 50.0, "near bottom of first button visual"),
        (50.0, 55.0, "just below visual but maybe inside layout"),
        (50.0, 60.0, "clearly below visual, testing layout rect"),
        (50.0, 70.0, "in spacing gap between sections"),
    ];

    for (x, y, desc) in critical_tests {
        println!("Testing pointer at ({:.1}, {:.1}) - {}:", x, y, desc);

        if let Some(result) = tree.hit_test(x, y) {
            let node_type = identify_widget(&tree, result.widget_id);
            println!(
                "  HIT: {} WidgetId({}) local=({:.1}, {:.1}) abs=({:.1}, {:.1}, {:.1}x{:.1})",
                node_type,
                result.widget_id.0,
                result.local_pos.0,
                result.local_pos.1,
                result.absolute_bounds.0,
                result.absolute_bounds.1,
                result.absolute_bounds.2,
                result.absolute_bounds.3
            );
        } else {
            println!("  MISS");
        }
        println!();
    }

    println!("\n--- DIAGNOSIS ---");
    println!("If clicking at y=55-60 HITS the button but visually appears below it:");
    println!("  → Button's layout.height > visual painted height");
    println!("  → Ghost hit area exists between painted bottom and layout bottom");
    println!("  → Bug confirmed: layout and paint use different heights\n");
}

fn build_showcase_structure() -> WidgetTree {
    let mut tree = WidgetTree::new();

    // Root Column with spacing=20 (matches showcase)
    let root = tree.create_root(Box::new(Label::new("placeholder")), None, 0);

    // Title Label
    let title = tree.add_child(
        root,
        Box::new(Label::new("Tier-1 Showcase").with_size(28.0)),
        None,
        0,
    );

    // Divider
    let div1 = tree.add_child(root, Box::new(Divider::horizontal(1.0)), None, 0);

    // Button Row (matches showcase structure)
    let button_row = tree.add_child(root, Box::new(Row::new(vec![]).with_spacing(10.0)), None, 0);

    // First Button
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

    // Spacer
    let spacer = tree.add_child(button_row, Box::new(Spacer::flex()), None, 0);

    // Second Button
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

    // Update button_row
    let (temp, _, _) = tree.take_widget(button_row).unwrap();
    drop(temp);
    tree.restore_widget(
        button_row,
        Box::new(Row::new(vec![btn1, spacer, btn2]).with_spacing(10.0)),
        RectF::zero(),
    );

    // Second divider
    let div2 = tree.add_child(root, Box::new(Divider::horizontal(1.0)), None, 0);

    // Panel section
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

    // Replace root with Column
    let (temp, _, _) = tree.take_widget(root).unwrap();
    drop(temp);
    tree.restore_widget(
        root,
        Box::new(Column::new(vec![title, div1, button_row, div2, panel]).with_spacing(20.0)),
        RectF::zero(),
    );

    tree
}

fn print_tree_rects(tree: &WidgetTree, node_id: NodeId, depth: usize) {
    if let Some(node) = tree.node(node_id) {
        let indent = "  ".repeat(depth);
        let widget_type = identify_widget(tree, node.id);
        println!(
            "{}{} WidgetId({}) rect=({:.1}, {:.1}, {:.1}x{:.1})",
            indent,
            widget_type,
            node.id.0,
            node.rect.x,
            node.rect.y,
            node.rect.width,
            node.rect.height
        );

        let children = tree.children(node_id);
        for child_id in children {
            print_tree_rects(tree, child_id, depth + 1);
        }
    }
}

fn analyze_button_heights(tree: &WidgetTree) {
    println!("Searching for Button widgets to analyze height discrepancies...\n");

    for node_id in 0..100 {
        if let Some(node) = tree.node(NodeId(node_id)) {
            let type_name = identify_widget(tree, node.id);
            if type_name.contains("Button") {
                println!("Button WidgetId({}):", node.id.0);
                println!(
                    "  Layout rect: ({:.1}, {:.1}, {:.1}x{:.1})",
                    node.rect.x, node.rect.y, node.rect.width, node.rect.height
                );
                println!("  Layout height: {:.1}", node.rect.height);

                // Check child (label)
                if let Some(child_id) = node.first_child {
                    if let Some(child_node) = tree.node(child_id) {
                        println!(
                            "  Child (Label) rect: ({:.1}, {:.1}, {:.1}x{:.1})",
                            child_node.rect.x,
                            child_node.rect.y,
                            child_node.rect.width,
                            child_node.rect.height
                        );
                        println!("  Child height: {:.1}", child_node.rect.height);

                        let expected_button_height = child_node.rect.height + 16.0; // padding * 2
                        println!(
                            "  Expected button height (child + 2*padding): {:.1}",
                            expected_button_height
                        );

                        if (node.rect.height - expected_button_height).abs() > 0.1 {
                            println!(
                                "  ⚠️  DISCREPANCY: Layout height {:.1} != Expected {:.1}",
                                node.rect.height, expected_button_height
                            );
                            println!(
                                "  ⚠️  Ghost area: {:.1}px between visual and layout bottom",
                                node.rect.height - expected_button_height
                            );
                        } else {
                            println!("  ✓ Heights match");
                        }
                    }
                }
                println!();
            }
        }
    }
}

fn identify_widget(tree: &WidgetTree, widget_id: WidgetId) -> &'static str {
    // This is a heuristic based on tree structure
    // In real code, we'd use type_name or a registry
    if let Some(node_id) = tree.find_by_id(widget_id) {
        if let Some(node) = tree.node(node_id) {
            // Check if it has children and padding to guess type
            if node.first_child.is_some() {
                if node.rect.width > 500.0 {
                    "Column"
                } else if node.rect.height > 100.0 {
                    "Panel"
                } else if node.rect.height < 5.0 {
                    "Divider"
                } else if node.rect.width > 200.0 {
                    "Row"
                } else {
                    "Button"
                }
            } else if node.rect.width < 10.0 || node.rect.height < 10.0 {
                "Divider"
            } else if node.rect.width > 100.0 && node.rect.height > 100.0 {
                "Spacer"
            } else {
                "Label"
            }
        } else {
            "Unknown"
        }
    } else {
        "Unknown"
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
