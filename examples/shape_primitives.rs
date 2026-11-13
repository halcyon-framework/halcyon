//! SPEC-R-003: Shape Primitives Example
//!
//! Demonstrates creating shape nodes (circles, ellipses, lines, polylines).
//! Shape primitives propagate through scene → batcher and render through
//! the existing path fill/stroke pipeline.
//!
//! Run with: cargo run --example shape_primitives

use halcyon::prelude::*;

fn main() {
    println!("\n========================================");
    println!("SPEC-R-003: Shape Primitives Example");
    println!("Path-backed shape rendering");
    println!("========================================\n");

    // Create a scene builder
    let mut builder = SceneBuilder::new();

    // Colors for demonstration
    let red = Color::from_srgb(1.0, 0.3, 0.3, 1.0);
    let green = Color::from_srgb(0.3, 1.0, 0.3, 1.0);
    let blue = Color::from_srgb(0.3, 0.3, 1.0, 1.0);
    let yellow = Color::from_srgb(1.0, 1.0, 0.3, 1.0);

    // ========================================
    // Circle example
    // ========================================
    let circle_center = Point::new(100.0, 100.0);
    let circle_radius = 50.0;
    builder.push_circle(circle_center, circle_radius, red, 1, None);
    println!(
        "Created circle: center=({}, {}), radius={}",
        circle_center.x, circle_center.y, circle_radius
    );

    // Using CircleNode directly
    let circle_node = CircleNode::new(Point::new(200.0, 100.0), 30.0, green).with_z_index(2);
    println!(
        "Created CircleNode: center=({}, {}), radius={}, z_index={}",
        circle_node.center.x, circle_node.center.y, circle_node.radius, circle_node.z_index
    );

    // ========================================
    // Ellipse example
    // ========================================
    let ellipse_center = Point::new(350.0, 100.0);
    let ellipse_radii = Point::new(60.0, 30.0); // horizontal, vertical
    builder.push_ellipse(ellipse_center, ellipse_radii, blue, 1, None);
    println!(
        "Created ellipse: center=({}, {}), radii=({}, {})",
        ellipse_center.x, ellipse_center.y, ellipse_radii.x, ellipse_radii.y
    );

    // Using EllipseNode directly
    let ellipse_node =
        EllipseNode::new(Point::new(500.0, 100.0), Point::new(40.0, 60.0), yellow).with_z_index(2);
    println!(
        "Created EllipseNode: center=({}, {}), radii=({}, {})",
        ellipse_node.center.x, ellipse_node.center.y, ellipse_node.radii.x, ellipse_node.radii.y
    );

    // ========================================
    // Line example
    // ========================================
    let line_a = Point::new(50.0, 200.0);
    let line_b = Point::new(250.0, 250.0);
    let line_width = 3.0;
    builder.push_line(line_a, line_b, line_width, green, 1, None);
    println!(
        "Created line: ({}, {}) -> ({}, {}), width={}",
        line_a.x, line_a.y, line_b.x, line_b.y, line_width
    );

    // Using LineNode directly
    let line_node =
        LineNode::new(Point::new(300.0, 200.0), Point::new(500.0, 280.0), 5.0, red).with_z_index(2);
    println!(
        "Created LineNode: ({}, {}) -> ({}, {}), width={}",
        line_node.a.x, line_node.a.y, line_node.b.x, line_node.b.y, line_node.width
    );

    // ========================================
    // Polyline example
    // ========================================
    let polyline_points = vec![
        Point::new(50.0, 350.0),
        Point::new(100.0, 300.0),
        Point::new(150.0, 380.0),
        Point::new(200.0, 320.0),
        Point::new(250.0, 400.0),
    ];
    let polyline_width = 2.0;
    builder.push_polyline(polyline_points.clone(), polyline_width, blue, 1, None);
    println!(
        "Created polyline: {} points, width={}",
        polyline_points.len(),
        polyline_width
    );

    // Using PolylineNode directly
    let polyline_node = PolylineNode::new(
        vec![
            Point::new(300.0, 350.0),
            Point::new(350.0, 300.0),
            Point::new(400.0, 380.0),
            Point::new(450.0, 320.0),
            Point::new(500.0, 400.0),
        ],
        4.0,
        yellow,
    )
    .with_z_index(2);
    println!(
        "Created PolylineNode: {} points, width={}",
        polyline_node.points.len(),
        polyline_node.width
    );

    // ========================================
    // Build the scene
    // ========================================
    let scene = builder.build();
    println!("\n--- Scene built with {} root nodes ---", scene.root.len());

    // Verify node types in scene
    for (i, node) in scene.root.iter().enumerate() {
        let node_type = match node {
            SceneNode::RetainedFragment(_) => "RetainedFragment",
            SceneNode::Circle(_) => "Circle",
            SceneNode::Ellipse(_) => "Ellipse",
            SceneNode::Line(_) => "Line",
            SceneNode::Polyline(_) => "Polyline",
            SceneNode::LuminousContour(_) => "LuminousContour",
            SceneNode::LocalAmbientGlow(_) => "LocalAmbientGlow",
            SceneNode::AnalyticSurface(_) => "AnalyticSurface",
            SceneNode::FrostedGlass(_) => "FrostedGlass",
            SceneNode::Rect(_) => "Rect",
            SceneNode::BorderRect(_) => "BorderRect",
            SceneNode::RoundedRect(_) => "RoundedRect",
            SceneNode::Text(_) => "Text",
            SceneNode::Image(_) => "Image",
            SceneNode::Clip(_) => "Clip",
            SceneNode::Layer(_) => "Layer",
            SceneNode::Path(_) => "Path",
            SceneNode::Scroll(_) => "Scroll",
            SceneNode::ScrollbarV(_) => "ScrollbarV",
            SceneNode::ScrollbarH(_) => "ScrollbarH",
            SceneNode::Shadow(_) => "Shadow",
            SceneNode::GradientRect(_) => "GradientRect",
            SceneNode::ColorPickerSv(_) => "ColorPickerSv",
            SceneNode::RadialGauge(_) => "RadialGauge",
        };
        println!("  Node {}: {}", i, node_type);
    }

    println!("\n========================================");
    println!("Shapes created and routed to renderer");
    println!("========================================\n");
}
