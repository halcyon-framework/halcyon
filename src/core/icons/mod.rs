//! RFC-HAL-265 §7: Built-in icon set (10 core icons).
//!
//! Each icon is authored on a 24×24 viewbox using `Path` commands.
//! Stroke-style icons are authored as thin filled polygons (~1.5–2px width)
//! since the renderer fills paths.

use crate::core::icon::*;
use crate::renderer::path::Path;

// Magic number for circle approximation with cubic beziers.
// kappa = 4 * (sqrt(2) - 1) / 3 ≈ 0.5522847498
const KAPPA: f32 = 0.5522847498;

/// Stroke width for line-based icons authored as filled polygons.
const SW: f32 = 1.5;
const HSW: f32 = SW / 2.0;

// ============================================================================
// Helper: build a thin filled line segment between two points
// ============================================================================

/// Build a thin filled rectangle representing a line from (x0,y0) to (x1,y1).
/// The rectangle is `SW` pixels wide, offset perpendicular to the line direction.
fn line_segment(path: &mut Path, x0: f32, y0: f32, x1: f32, y1: f32) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 0.001 {
        return;
    }
    // Perpendicular unit vector
    let px = -dy / len * HSW;
    let py = dx / len * HSW;

    path.move_to(x0 + px, y0 + py);
    path.line_to(x1 + px, y1 + py);
    path.line_to(x1 - px, y1 - py);
    path.line_to(x0 - px, y0 - py);
    path.close();
}

// ============================================================================
// Icon definitions
// ============================================================================

fn def_close() -> IconDefinition {
    let mut path = Path::new();
    // X shape: two diagonal strokes
    line_segment(&mut path, 6.0, 6.0, 18.0, 18.0);
    line_segment(&mut path, 18.0, 6.0, 6.0, 18.0);
    let path_hash = path.content_hash();
    IconDefinition {
        id: IconId::CLOSE,
        name: "close",
        path,
        viewbox_width: 24.0,
        viewbox_height: 24.0,
        fill_rule: FillRule::NonZero,
        default_mode: IconRenderMode::Stroke,
        role: IconRole::Action,
        path_hash,
    }
}

fn def_chevron_right() -> IconDefinition {
    let mut path = Path::new();
    // > shape as thin filled polygon
    line_segment(&mut path, 9.0, 6.0, 15.0, 12.0);
    line_segment(&mut path, 15.0, 12.0, 9.0, 18.0);
    let path_hash = path.content_hash();
    IconDefinition {
        id: IconId::CHEVRON_RIGHT,
        name: "chevron-right",
        path,
        viewbox_width: 24.0,
        viewbox_height: 24.0,
        fill_rule: FillRule::NonZero,
        default_mode: IconRenderMode::Stroke,
        role: IconRole::Navigation,
        path_hash,
    }
}

fn def_chevron_down() -> IconDefinition {
    let mut path = Path::new();
    // v shape as thin filled polygon
    line_segment(&mut path, 6.0, 9.0, 12.0, 15.0);
    line_segment(&mut path, 12.0, 15.0, 18.0, 9.0);
    let path_hash = path.content_hash();
    IconDefinition {
        id: IconId::CHEVRON_DOWN,
        name: "chevron-down",
        path,
        viewbox_width: 24.0,
        viewbox_height: 24.0,
        fill_rule: FillRule::NonZero,
        default_mode: IconRenderMode::Stroke,
        role: IconRole::Navigation,
        path_hash,
    }
}

fn def_plus() -> IconDefinition {
    let mut path = Path::new();
    // Horizontal bar: centered at y=12, from x=5 to x=19
    path.move_to(5.0, 12.0 - HSW);
    path.line_to(19.0, 12.0 - HSW);
    path.line_to(19.0, 12.0 + HSW);
    path.line_to(5.0, 12.0 + HSW);
    path.close();
    // Vertical bar: centered at x=12, from y=5 to y=19
    path.move_to(12.0 - HSW, 5.0);
    path.line_to(12.0 + HSW, 5.0);
    path.line_to(12.0 + HSW, 19.0);
    path.line_to(12.0 - HSW, 19.0);
    path.close();
    let path_hash = path.content_hash();
    IconDefinition {
        id: IconId::PLUS,
        name: "plus",
        path,
        viewbox_width: 24.0,
        viewbox_height: 24.0,
        fill_rule: FillRule::NonZero,
        default_mode: IconRenderMode::Fill,
        role: IconRole::Action,
        path_hash,
    }
}

fn def_minus() -> IconDefinition {
    let mut path = Path::new();
    // Horizontal bar centered at y=12
    path.move_to(5.0, 12.0 - HSW);
    path.line_to(19.0, 12.0 - HSW);
    path.line_to(19.0, 12.0 + HSW);
    path.line_to(5.0, 12.0 + HSW);
    path.close();
    let path_hash = path.content_hash();
    IconDefinition {
        id: IconId::MINUS,
        name: "minus",
        path,
        viewbox_width: 24.0,
        viewbox_height: 24.0,
        fill_rule: FillRule::NonZero,
        default_mode: IconRenderMode::Fill,
        role: IconRole::Action,
        path_hash,
    }
}

fn def_check() -> IconDefinition {
    let mut path = Path::new();
    // Checkmark: two line segments
    line_segment(&mut path, 6.0, 12.0, 10.0, 17.0);
    line_segment(&mut path, 10.0, 17.0, 18.0, 7.0);
    let path_hash = path.content_hash();
    IconDefinition {
        id: IconId::CHECK,
        name: "check",
        path,
        viewbox_width: 24.0,
        viewbox_height: 24.0,
        fill_rule: FillRule::NonZero,
        default_mode: IconRenderMode::Stroke,
        role: IconRole::Status,
        path_hash,
    }
}

fn def_search() -> IconDefinition {
    let mut path = Path::new();

    // Circle at center (10, 10) with radius 5, approximated with 4 cubic arcs.
    // Outer circle (radius 5 + HSW) and inner circle (radius 5 - HSW) for filled ring.
    let cx = 10.0_f32;
    let cy = 10.0_f32;
    let r_outer = 5.0 + HSW;
    let r_inner = 5.0 - HSW;

    // Outer circle (clockwise)
    let ko = KAPPA * r_outer;
    path.move_to(cx + r_outer, cy);
    path.cubic_to(
        cx + r_outer,
        cy + ko,
        cx + ko,
        cy + r_outer,
        cx,
        cy + r_outer,
    );
    path.cubic_to(
        cx - ko,
        cy + r_outer,
        cx - r_outer,
        cy + ko,
        cx - r_outer,
        cy,
    );
    path.cubic_to(
        cx - r_outer,
        cy - ko,
        cx - ko,
        cy - r_outer,
        cx,
        cy - r_outer,
    );
    path.cubic_to(
        cx + ko,
        cy - r_outer,
        cx + r_outer,
        cy - ko,
        cx + r_outer,
        cy,
    );
    path.close();

    // Inner circle (counter-clockwise for cutout via NonZero fill)
    let ki = KAPPA * r_inner;
    path.move_to(cx + r_inner, cy);
    path.cubic_to(
        cx + r_inner,
        cy - ki,
        cx + ki,
        cy - r_inner,
        cx,
        cy - r_inner,
    );
    path.cubic_to(
        cx - ki,
        cy - r_inner,
        cx - r_inner,
        cy - ki,
        cx - r_inner,
        cy,
    );
    path.cubic_to(
        cx - r_inner,
        cy + ki,
        cx - ki,
        cy + r_inner,
        cx,
        cy + r_inner,
    );
    path.cubic_to(
        cx + ki,
        cy + r_inner,
        cx + r_inner,
        cy + ki,
        cx + r_inner,
        cy,
    );
    path.close();

    // Handle: diagonal line from ~(14, 14) to ~(19, 19)
    line_segment(&mut path, 14.0, 14.0, 19.0, 19.0);

    let path_hash = path.content_hash();
    IconDefinition {
        id: IconId::SEARCH,
        name: "search",
        path,
        viewbox_width: 24.0,
        viewbox_height: 24.0,
        fill_rule: FillRule::NonZero,
        default_mode: IconRenderMode::Stroke,
        role: IconRole::Action,
        path_hash,
    }
}

fn def_arrow_up() -> IconDefinition {
    let mut path = Path::new();
    // Vertical shaft: centered at x=12, from y=19 to y=7
    line_segment(&mut path, 12.0, 19.0, 12.0, 7.0);
    // Chevron top: two segments forming arrowhead
    line_segment(&mut path, 12.0, 5.0, 7.0, 10.0);
    line_segment(&mut path, 12.0, 5.0, 17.0, 10.0);
    let path_hash = path.content_hash();
    IconDefinition {
        id: IconId::ARROW_UP,
        name: "arrow-up",
        path,
        viewbox_width: 24.0,
        viewbox_height: 24.0,
        fill_rule: FillRule::NonZero,
        default_mode: IconRenderMode::Stroke,
        role: IconRole::Navigation,
        path_hash,
    }
}

fn def_arrow_down() -> IconDefinition {
    let mut path = Path::new();
    // Vertical shaft: centered at x=12, from y=5 to y=17
    line_segment(&mut path, 12.0, 5.0, 12.0, 17.0);
    // Chevron bottom: two segments forming arrowhead
    line_segment(&mut path, 12.0, 19.0, 7.0, 14.0);
    line_segment(&mut path, 12.0, 19.0, 17.0, 14.0);
    let path_hash = path.content_hash();
    IconDefinition {
        id: IconId::ARROW_DOWN,
        name: "arrow-down",
        path,
        viewbox_width: 24.0,
        viewbox_height: 24.0,
        fill_rule: FillRule::NonZero,
        default_mode: IconRenderMode::Stroke,
        role: IconRole::Navigation,
        path_hash,
    }
}

fn def_warning() -> IconDefinition {
    let mut path = Path::new();
    // Filled equilateral-ish triangle
    path.move_to(12.0, 4.0);
    path.line_to(21.0, 20.0);
    path.line_to(3.0, 20.0);
    path.close();
    let path_hash = path.content_hash();
    IconDefinition {
        id: IconId::WARNING,
        name: "warning",
        path,
        viewbox_width: 24.0,
        viewbox_height: 24.0,
        fill_rule: FillRule::NonZero,
        default_mode: IconRenderMode::Fill,
        role: IconRole::Status,
        path_hash,
    }
}

// ============================================================================
// Registry
// ============================================================================

/// Construct the built-in icon registry containing all 10 core icons.
/// Called once at startup; the backing slice is leaked for `&'static` lifetime.
pub fn builtin_registry() -> IconRegistry {
    let defs: &'static [IconDefinition] = Box::leak(Box::new([
        def_close(),
        def_chevron_right(),
        def_chevron_down(),
        def_plus(),
        def_minus(),
        def_check(),
        def_search(),
        def_arrow_up(),
        def_arrow_down(),
        def_warning(),
    ]));
    IconRegistry::new(defs)
}
