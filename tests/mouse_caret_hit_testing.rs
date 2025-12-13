// RFC-HAL-107 §6 — Mouse Hit-Testing & Caret Placement Invariants
// Skeletons only. No logic. No assertions.
// Do not implement until explicitly instructed.

use halcyon::core::editing::{ClusterBoundary, Selection, TextCursor};

#[allow(dead_code)]
struct MouseClick {
    pub x: f32,
    pub y: f32,
    pub shift: bool,
}

// -----------------------------------------------------------------------------
// Placeholders
// -----------------------------------------------------------------------------

fn make_boundaries_placeholder() -> Vec<ClusterBoundary> {
    Vec::new()
}

fn resolve_mouse_click_placeholder(
    _click: MouseClick,
    _boundaries: &[ClusterBoundary],
    _cursor: &mut TextCursor,
    _selection: &mut Selection,
) {
    // intentionally empty
}

// -----------------------------------------------------------------------------
// RFC-HAL-107 §6.1 — Coordinate → Boundary Mapping
// -----------------------------------------------------------------------------

#[test]
fn mouse_click_resolves_to_single_boundary_rfc_107_6_1() {
    // TODO
}

#[test]
fn mouse_click_never_lands_between_boundaries_rfc_107_6_1() {
    // TODO
}

// -----------------------------------------------------------------------------
// RFC-HAL-107 §6.2 — Horizontal Resolution (X axis)
// -----------------------------------------------------------------------------

#[test]
fn mouse_click_x_maps_to_nearest_boundary_rfc_107_6_2() {
    // TODO
}

#[test]
fn mouse_click_x_clamps_left_of_line_start_rfc_107_6_2() {
    // TODO
}

#[test]
fn mouse_click_x_clamps_right_of_line_end_rfc_107_6_2() {
    // TODO
}

// -----------------------------------------------------------------------------
// RFC-HAL-107 §6.3 — Vertical Resolution (Y axis)
// -----------------------------------------------------------------------------

#[test]
fn mouse_click_y_resolves_to_single_line_rfc_107_6_3() {
    // TODO
}

#[test]
fn mouse_click_y_clamps_above_first_line_rfc_107_6_3() {
    // TODO
}

#[test]
fn mouse_click_y_clamps_below_last_line_rfc_107_6_3() {
    // TODO
}

// -----------------------------------------------------------------------------
// RFC-HAL-107 §6.4 — Combined X/Y Resolution
// -----------------------------------------------------------------------------

#[test]
fn mouse_click_resolves_line_before_x_rfc_107_6_4() {
    // TODO
}

#[test]
fn mouse_click_never_crosses_lines_rfc_107_6_4() {
    // TODO
}

// -----------------------------------------------------------------------------
// RFC-HAL-107 §6.5 — Newline Semantics
// -----------------------------------------------------------------------------

#[test]
fn mouse_click_after_line_end_places_caret_before_newline_rfc_107_6_5() {
    // TODO
}

#[test]
fn mouse_click_on_newline_boundary_is_legal_rfc_107_6_5() {
    // TODO
}

// -----------------------------------------------------------------------------
// RFC-HAL-107 §6.6 — Empty / Short Line Handling
// -----------------------------------------------------------------------------

#[test]
fn mouse_click_on_empty_line_places_caret_at_start_rfc_107_6_6() {
    // TODO
}

#[test]
fn mouse_click_past_short_line_clamps_to_last_boundary_rfc_107_6_6() {
    // TODO
}

// -----------------------------------------------------------------------------
// RFC-HAL-107 §6.7 — Selection Reset Rules
// -----------------------------------------------------------------------------

#[test]
fn mouse_plain_click_collapses_selection_rfc_107_6_7() {
    // TODO
}

#[test]
fn mouse_shift_click_preserves_anchor_rfc_107_6_7() {
    // TODO
}

#[test]
fn mouse_click_clears_preferred_x_rfc_107_6_7() {
    // TODO
}

// -----------------------------------------------------------------------------
// RFC-HAL-107 §6.8 — Stability & Determinism
// -----------------------------------------------------------------------------

#[test]
fn identical_clicks_produce_identical_results_rfc_107_6_8() {
    // TODO
}

// -----------------------------------------------------------------------------
// RFC-HAL-107 §6.9 — UTF-8 Safety
// -----------------------------------------------------------------------------

#[test]
fn mouse_click_never_lands_inside_utf8_codepoint_rfc_107_6_9() {
    // TODO
}

// -----------------------------------------------------------------------------
// RFC-HAL-107 §6.10 — Boundary Authority
// -----------------------------------------------------------------------------

#[test]
fn mouse_hit_testing_uses_only_existing_boundaries_rfc_107_6_10() {
    // TODO
}
