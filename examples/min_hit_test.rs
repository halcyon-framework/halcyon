// Minimal deterministic test for coordinate propagation
// Tests: FlexColumn → Container (padding=20) → FlexRow → Button → Label
// Container positioned at y=100 in FlexColumn via fixed-height spacer
// No GUI - pure layout/paint/hit-test verification

use halcyon::core::animation::Timeline;
use halcyon::core::math::RectF;
use halcyon::prelude::*;
use halcyon::replace_widget;
use halcyon::utils::id::TreeWidgetId;
use std::collections::HashMap;

fn main() {
    // Enable logging
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .init();

    println!("\n========================================");
    println!("EXTENDED HIT-TEST COORDINATE VERIFICATION");
    println!("========================================\n");

    // Build extended tree: FlexColumn → [Spacer(Container), Container(padding=20) → FlexRow → Button → Label]
    let mut tree = build_extended_tree();
    let root = tree.root().unwrap();

    // Create minimal context for layout
    let theme = Theme::dark();
    let mut text_engine_stub = StubTextEngine;

    println!("--- PHASE 1: LAYOUT ---\n");

    // Run layout with fixed window size
    let window_size = Size::new(800.0, 600.0);
    let constraints = Constraints::loose(window_size);

    // Use the layout_tree helper
    let size = layout_tree(
        &mut tree,
        root,
        constraints,
        &theme,
        &mut text_engine_stub,
        None,
    );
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
    // SPEC-HAL-021 Stage 3: Create a timeline for paint (no animations in this example)
    let timeline = Timeline::new();
    // SPEC-HAL-078 Stage 3: Empty interpolated rects for single-frame paint
    let interpolated_rects: HashMap<TreeWidgetId, RectF> = HashMap::new();
    let icon_registry = halcyon::core::icons::builtin_registry();
    let mut tooltip_triggers = Vec::new();
    let _scene = paint_tree(
        &tree,
        root,
        &theme,
        &mut text_engine_stub,
        &icon_registry,
        0,
        &timeline,
        &interpolated_rects,
        1.0,
        None,
        &mut tooltip_triggers,
        None,
        None,
        KeyboardAuthorityMode::Navigation,
    );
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
    println!("  Root FlexColumn: (0, 0)");
    println!("  First child (fixed-height Container): (0, 0) with height 100");
    println!("  Container: (0, 100) - positioned by FlexColumn after 100px spacer");
    println!("  FlexRow (inside Container): (20, 20) - offset by Container padding");
    println!("  Button (inside FlexRow): (0, 0) - relative to FlexRow");
    println!();
    println!("Paint absolute positions:");
    println!("  Container: (0, 100)");
    println!("  FlexRow: (0+20, 100+20) = (20, 120)");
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

    // Create root FlexColumn (SPEC-HAL-011 v2.0)
    let root = tree.create_root(Box::new(Flex::column().with_spacing(0.0)), None, 0);

    // Fixed vertical spacer (100px) - SPEC-HAL-011 v2.0 FixedSpacer
    tree.add_child(root, Box::new(FixedSpacer::vertical(100.0)), None, 0);

    // Create Container with padding=20 (child will be the row)
    let container = tree.add_child(root, Box::new(Label::new("placeholder")), None, 0);

    // Create FlexRow inside Container (SPEC-HAL-011 v2.0)
    let row = tree.add_child(container, Box::new(Flex::row().with_spacing(10.0)), None, 0);

    // Create Button with Label child
    let button_container = tree.add_child(row, Box::new(Label::new("placeholder")), None, 0);
    let button_label = tree.add_child(button_container, Box::new(Label::new("Click Me")), None, 0);

    // Replace button_container with actual Button
    replace_widget!(
        tree,
        button_container,
        Button::new(button_label).with_padding(8.0)
    );

    // Update Container to reference Row
    replace_widget!(tree, container, Container::new(row, 20.0));

    // Fixed vertical spacer (50px) - SPEC-HAL-011 v2.0 FixedSpacer
    tree.add_child(root, Box::new(FixedSpacer::vertical(50.0)), None, 0);

    tree
}

fn print_tree_rects(tree: &WidgetTree, node_id: NodeId, depth: usize) {
    if let Some(node) = tree.node(node_id) {
        let indent = "  ".repeat(depth);
        let rect = tree.get_rect(node_id).unwrap_or_default();
        println!(
            "{}WidgetId({}) rect=({:.1}, {:.1}, {:.1}x{:.1})",
            indent,
            node.id().0,
            rect.x,
            rect.y,
            rect.width,
            rect.height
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
        // No-op for testing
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
        // No-op for testing
    }
}
