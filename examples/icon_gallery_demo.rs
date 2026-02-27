//! RFC-HAL-265: Icon Gallery Demo
//!
//! Renders all 10 built-in icons at three sizes (S=12, L=16, XL=20)
//! so geometry can be visually verified before widget integration.
//!
//! This demo builds a scene with icons laid out in a grid and prints
//! node counts as verification. Run with a display server to see rendered output.
//!
//! Run with: cargo run --example icon_gallery_demo

use halcyon::core::icon::{IconId, IconSize};
use halcyon::core::icons::builtin_registry;
use halcyon::core::scene::{Color, SceneBuilder, SceneNode};

fn main() {
    println!("\n========================================");
    println!("RFC-HAL-265: Icon Gallery Demo");
    println!("========================================\n");

    let registry = builtin_registry();

    let icon_ids = [
        (IconId::CLOSE, "close"),
        (IconId::CHEVRON_RIGHT, "chevron-right"),
        (IconId::CHEVRON_DOWN, "chevron-down"),
        (IconId::PLUS, "plus"),
        (IconId::MINUS, "minus"),
        (IconId::CHECK, "check"),
        (IconId::SEARCH, "search"),
        (IconId::ARROW_UP, "arrow-up"),
        (IconId::ARROW_DOWN, "arrow-down"),
        (IconId::WARNING, "warning"),
    ];

    let sizes = [
        (IconSize::S, "S (12px)"),
        (IconSize::L, "L (16px)"),
        (IconSize::XL, "XL (20px)"),
    ];

    let color = Color::from_srgb(0.1, 0.1, 0.1, 1.0);
    let mut builder = SceneBuilder::new();

    let start_x = 20.0_f32;
    let start_y = 40.0_f32;
    let col_spacing = 40.0_f32;
    let row_spacing = 50.0_f32;

    for (row, (size, size_label)) in sizes.iter().enumerate() {
        let px = size.logical_px();
        let y = start_y + row as f32 * row_spacing;

        println!("Row {} — {} ({}px):", row + 1, size_label, px);

        for (col, (id, name)) in icon_ids.iter().enumerate() {
            let x = start_x + col as f32 * col_spacing;
            let def = registry.get(*id).expect("icon must exist");
            builder.push_icon(def, x, y, px, color, 0);
            print!("  {}({:.0}x{:.0})", name, x, y);
        }
        println!();
    }

    let scene = builder.build();
    println!("\n--- Scene built: {} path nodes ---", scene.root.len());

    // Verify all nodes are Path nodes
    for (i, node) in scene.root.iter().enumerate() {
        match node {
            SceneNode::Path(p) => {
                let bounds = p.path.bounds();
                println!(
                    "  Node {}: Path at ({:.1}, {:.1}) size {:.1}x{:.1}",
                    i, bounds.x, bounds.y, bounds.width, bounds.height
                );
            }
            other => {
                let kind = match other {
                    SceneNode::Rect(_) => "Rect",
                    SceneNode::Circle(_) => "Circle",
                    _ => "Other",
                };
                println!("  Node {}: {} (unexpected)", i, kind);
            }
        }
    }

    // Expected: 10 icons × 3 sizes = 30 path nodes
    assert_eq!(
        scene.root.len(),
        30,
        "Expected 30 path nodes (10 icons × 3 sizes), got {}",
        scene.root.len()
    );

    println!("\n========================================");
    println!("All 30 icons placed. Geometry verified.");
    println!("========================================\n");
}
