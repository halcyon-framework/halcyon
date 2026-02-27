use crate::core::icon::*;
use crate::core::icon_builder::IconBuilder;
use crate::core::icons::builtin_registry;
use crate::renderer::path::Path;

// ============================================================================
// Test 1: line produces non-empty mesh
// ============================================================================

#[test]
fn test_builder_line() {
    let def = IconBuilder::new(24.0)
        .line(2.0, 2.0, 20.0, 20.0, 1.5)
        .build(
            IconId(100),
            "test-line",
            IconRole::Action,
            IconRenderMode::Stroke,
        );
    let mesh = def.path.to_mesh();
    assert!(
        !mesh.vertices.is_empty(),
        "line should produce non-empty mesh"
    );
    assert!(!mesh.indices.is_empty(), "line mesh should have triangles");
}

// ============================================================================
// Test 2: circle bounds
// ============================================================================

#[test]
fn test_builder_circle() {
    let def = IconBuilder::new(24.0).circle(12.0, 12.0, 5.0).build(
        IconId(101),
        "test-circle",
        IconRole::Action,
        IconRenderMode::Fill,
    );
    let bounds = def.path.bounds();
    assert!(
        (bounds.x - 7.0).abs() < 0.5,
        "circle min_x should be ~7, got {}",
        bounds.x
    );
    assert!(
        (bounds.y - 7.0).abs() < 0.5,
        "circle min_y should be ~7, got {}",
        bounds.y
    );
    assert!(
        (bounds.width - 10.0).abs() < 0.5,
        "circle width should be ~10, got {}",
        bounds.width
    );
    assert!(
        (bounds.height - 10.0).abs() < 0.5,
        "circle height should be ~10, got {}",
        bounds.height
    );
}

// ============================================================================
// Test 3: ring has cubic commands for both circles
// ============================================================================

#[test]
fn test_builder_ring() {
    let def = IconBuilder::new(24.0).ring(12.0, 12.0, 3.0, 6.0).build(
        IconId(102),
        "test-ring",
        IconRole::Action,
        IconRenderMode::Fill,
    );
    let cubic_count = def
        .path
        .commands
        .iter()
        .filter(|c| matches!(c, crate::renderer::path::PathCommand::CubicTo(..)))
        .count();
    // Outer circle: 4 cubics, inner circle: 4 cubics = 8 total
    assert!(
        cubic_count >= 8,
        "ring should have >=8 cubic commands, got {}",
        cubic_count
    );
}

// ============================================================================
// Test 4: polygon bounds
// ============================================================================

#[test]
fn test_builder_polygon() {
    let def = IconBuilder::new(24.0)
        .polygon(&[(5.0, 5.0), (20.0, 5.0), (12.5, 20.0)])
        .build(
            IconId(103),
            "test-polygon",
            IconRole::Status,
            IconRenderMode::Fill,
        );
    let bounds = def.path.bounds();
    assert!(
        (bounds.x - 5.0).abs() < 0.1,
        "polygon min_x should be ~5, got {}",
        bounds.x
    );
    assert!(
        (bounds.y - 5.0).abs() < 0.1,
        "polygon min_y should be ~5, got {}",
        bounds.y
    );
    assert!(
        (bounds.width - 15.0).abs() < 0.1,
        "polygon width should be ~15, got {}",
        bounds.width
    );
    assert!(
        (bounds.height - 15.0).abs() < 0.1,
        "polygon height should be ~15, got {}",
        bounds.height
    );
}

// ============================================================================
// Test 5: rounded_rect bounds
// ============================================================================

#[test]
fn test_builder_rounded_rect() {
    let def = IconBuilder::new(24.0)
        .rounded_rect(4.0, 4.0, 16.0, 12.0, 3.0)
        .build(
            IconId(104),
            "test-rrect",
            IconRole::Action,
            IconRenderMode::Fill,
        );
    let bounds = def.path.bounds();
    assert!(
        (bounds.x - 4.0).abs() < 0.5,
        "rrect min_x should be ~4, got {}",
        bounds.x
    );
    assert!(
        (bounds.y - 4.0).abs() < 0.5,
        "rrect min_y should be ~4, got {}",
        bounds.y
    );
    assert!(
        (bounds.width - 16.0).abs() < 0.5,
        "rrect width should be ~16, got {}",
        bounds.width
    );
    assert!(
        (bounds.height - 12.0).abs() < 0.5,
        "rrect height should be ~12, got {}",
        bounds.height
    );
}

// ============================================================================
// Test 6: chaining multiple primitives
// ============================================================================

#[test]
fn test_builder_chaining() {
    let def = IconBuilder::new(24.0)
        .line(2.0, 2.0, 10.0, 10.0, 1.0)
        .circle(18.0, 18.0, 3.0)
        .rect(0.0, 0.0, 5.0, 5.0)
        .build(
            IconId(105),
            "test-chain",
            IconRole::Action,
            IconRenderMode::Fill,
        );
    // line: 5 commands (move, 3 line_to, close)
    // circle: 6 commands (move, 4 cubic_to, close)
    // rect: 6 commands (move, 4 line_to, close) — wait, rect is move+3 line_to+close = 5
    // Total: at least 15 commands
    assert!(
        def.path.commands.len() >= 15,
        "chained primitives should produce >=15 commands, got {}",
        def.path.commands.len()
    );
}

// ============================================================================
// Test 7: rebuilt icons match original path hashes
// ============================================================================

/// Reference implementation of `line_segment` — identical to the original
/// hand-authored helper that was in `icons/mod.rs` before the builder rewrite.
fn line_segment_ref(path: &mut Path, x0: f32, y0: f32, x1: f32, y1: f32) {
    const SW: f32 = 1.5;
    const HSW: f32 = SW / 2.0;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 0.001 {
        return;
    }
    let px = -dy / len * HSW;
    let py = dx / len * HSW;
    path.move_to(x0 + px, y0 + py);
    path.line_to(x1 + px, y1 + py);
    path.line_to(x1 - px, y1 - py);
    path.line_to(x0 - px, y0 - py);
    path.close();
}

/// Build original icon paths inline and return their content hashes.
/// This duplicates the pre-builder hand-authored code for regression testing.
fn original_hashes() -> [(IconId, u64); 10] {
    const KAPPA: f32 = 0.5522847498;
    const SW: f32 = 1.5;
    const HSW: f32 = SW / 2.0;

    // close
    let close_hash = {
        let mut p = Path::new();
        line_segment_ref(&mut p, 6.0, 6.0, 18.0, 18.0);
        line_segment_ref(&mut p, 18.0, 6.0, 6.0, 18.0);
        p.content_hash()
    };

    // chevron_right
    let chevron_right_hash = {
        let mut p = Path::new();
        line_segment_ref(&mut p, 9.0, 6.0, 15.0, 12.0);
        line_segment_ref(&mut p, 15.0, 12.0, 9.0, 18.0);
        p.content_hash()
    };

    // chevron_down
    let chevron_down_hash = {
        let mut p = Path::new();
        line_segment_ref(&mut p, 6.0, 9.0, 12.0, 15.0);
        line_segment_ref(&mut p, 12.0, 15.0, 18.0, 9.0);
        p.content_hash()
    };

    // plus (manual rects, NOT line_segment)
    let plus_hash = {
        let mut p = Path::new();
        p.move_to(5.0, 12.0 - HSW);
        p.line_to(19.0, 12.0 - HSW);
        p.line_to(19.0, 12.0 + HSW);
        p.line_to(5.0, 12.0 + HSW);
        p.close();
        p.move_to(12.0 - HSW, 5.0);
        p.line_to(12.0 + HSW, 5.0);
        p.line_to(12.0 + HSW, 19.0);
        p.line_to(12.0 - HSW, 19.0);
        p.close();
        p.content_hash()
    };

    // minus (manual rect)
    let minus_hash = {
        let mut p = Path::new();
        p.move_to(5.0, 12.0 - HSW);
        p.line_to(19.0, 12.0 - HSW);
        p.line_to(19.0, 12.0 + HSW);
        p.line_to(5.0, 12.0 + HSW);
        p.close();
        p.content_hash()
    };

    // check
    let check_hash = {
        let mut p = Path::new();
        line_segment_ref(&mut p, 6.0, 12.0, 10.0, 17.0);
        line_segment_ref(&mut p, 10.0, 17.0, 18.0, 7.0);
        p.content_hash()
    };

    // search (ring + handle)
    let search_hash = {
        let mut p = Path::new();
        let cx = 10.0_f32;
        let cy = 10.0_f32;
        let r_outer = 5.0 + HSW;
        let r_inner = 5.0 - HSW;
        let ko = KAPPA * r_outer;
        p.move_to(cx + r_outer, cy);
        p.cubic_to(
            cx + r_outer,
            cy + ko,
            cx + ko,
            cy + r_outer,
            cx,
            cy + r_outer,
        );
        p.cubic_to(
            cx - ko,
            cy + r_outer,
            cx - r_outer,
            cy + ko,
            cx - r_outer,
            cy,
        );
        p.cubic_to(
            cx - r_outer,
            cy - ko,
            cx - ko,
            cy - r_outer,
            cx,
            cy - r_outer,
        );
        p.cubic_to(
            cx + ko,
            cy - r_outer,
            cx + r_outer,
            cy - ko,
            cx + r_outer,
            cy,
        );
        p.close();
        let ki = KAPPA * r_inner;
        p.move_to(cx + r_inner, cy);
        p.cubic_to(
            cx + r_inner,
            cy - ki,
            cx + ki,
            cy - r_inner,
            cx,
            cy - r_inner,
        );
        p.cubic_to(
            cx - ki,
            cy - r_inner,
            cx - r_inner,
            cy - ki,
            cx - r_inner,
            cy,
        );
        p.cubic_to(
            cx - r_inner,
            cy + ki,
            cx - ki,
            cy + r_inner,
            cx,
            cy + r_inner,
        );
        p.cubic_to(
            cx + ki,
            cy + r_inner,
            cx + r_inner,
            cy + ki,
            cx + r_inner,
            cy,
        );
        p.close();
        line_segment_ref(&mut p, 14.0, 14.0, 19.0, 19.0);
        p.content_hash()
    };

    // arrow_up
    let arrow_up_hash = {
        let mut p = Path::new();
        line_segment_ref(&mut p, 12.0, 19.0, 12.0, 7.0);
        line_segment_ref(&mut p, 12.0, 5.0, 7.0, 10.0);
        line_segment_ref(&mut p, 12.0, 5.0, 17.0, 10.0);
        p.content_hash()
    };

    // arrow_down
    let arrow_down_hash = {
        let mut p = Path::new();
        line_segment_ref(&mut p, 12.0, 5.0, 12.0, 17.0);
        line_segment_ref(&mut p, 12.0, 19.0, 7.0, 14.0);
        line_segment_ref(&mut p, 12.0, 19.0, 17.0, 14.0);
        p.content_hash()
    };

    // warning
    let warning_hash = {
        let mut p = Path::new();
        p.move_to(12.0, 4.0);
        p.line_to(21.0, 20.0);
        p.line_to(3.0, 20.0);
        p.close();
        p.content_hash()
    };

    [
        (IconId::CLOSE, close_hash),
        (IconId::CHEVRON_RIGHT, chevron_right_hash),
        (IconId::CHEVRON_DOWN, chevron_down_hash),
        (IconId::PLUS, plus_hash),
        (IconId::MINUS, minus_hash),
        (IconId::CHECK, check_hash),
        (IconId::SEARCH, search_hash),
        (IconId::ARROW_UP, arrow_up_hash),
        (IconId::ARROW_DOWN, arrow_down_hash),
        (IconId::WARNING, warning_hash),
    ]
}

#[test]
fn test_rebuilt_icons_match() {
    let registry = builtin_registry();
    let originals = original_hashes();

    for (id, expected_hash) in &originals {
        let def = registry
            .get(*id)
            .unwrap_or_else(|| panic!("missing icon {:?}", id));
        assert_eq!(
            def.path_hash, *expected_hash,
            "icon {:?} ({}) hash mismatch: builder={:#018x}, original={:#018x}",
            id, def.name, def.path_hash, expected_hash
        );
    }
}
