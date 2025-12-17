//! Normative tests for RFC-HAL-110: Scroll Overlay & Viewport Contract
//!
//! These tests define specification truth for scrollbar geometry unification.
//! All scrollbar layout, hit-test, and hover behavior MUST comply with these invariants.

use halcyon::core::math::{Point, RectF};
use halcyon::widgets::scrollbar::{ScrollbarH, ScrollbarV};

// =============================================================================
// INV-G2: Geometry Determinism
// =============================================================================

/// RFC-HAL-110 INV-G2: layout() produces identical geometry for paint/hit-test.
/// Calling layout() multiple times with same params returns identical results.
#[test]
fn inv_g2_layout_v_is_deterministic() {
    let scrollbar = ScrollbarV::new();
    let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);
    let track_limit = 100.0;
    let content = 300.0;
    let viewport = 100.0;
    let scroll = 50.0;

    let layout1 = scrollbar.layout(widget_rect, track_limit, content, viewport, scroll);
    let layout2 = scrollbar.layout(widget_rect, track_limit, content, viewport, scroll);

    assert_eq!(layout1.track.x, layout2.track.x);
    assert_eq!(layout1.track.y, layout2.track.y);
    assert_eq!(layout1.track.width, layout2.track.width);
    assert_eq!(layout1.track.height, layout2.track.height);
    assert_eq!(layout1.thumb.x, layout2.thumb.x);
    assert_eq!(layout1.thumb.y, layout2.thumb.y);
    assert_eq!(layout1.thumb.width, layout2.thumb.width);
    assert_eq!(layout1.thumb.height, layout2.thumb.height);
    assert_eq!(layout1.hit_rect.x, layout2.hit_rect.x);
    assert_eq!(layout1.hit_rect.y, layout2.hit_rect.y);
}

#[test]
fn inv_g2_layout_h_is_deterministic() {
    let scrollbar = ScrollbarH::new();
    let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);
    let track_limit = 200.0;
    let content = 400.0;
    let viewport = 200.0;
    let scroll = 50.0;

    let layout1 = scrollbar.layout(widget_rect, track_limit, content, viewport, scroll);
    let layout2 = scrollbar.layout(widget_rect, track_limit, content, viewport, scroll);

    assert_eq!(layout1.track.x, layout2.track.x);
    assert_eq!(layout1.track.y, layout2.track.y);
    assert_eq!(layout1.track.width, layout2.track.width);
    assert_eq!(layout1.track.height, layout2.track.height);
    assert_eq!(layout1.thumb.x, layout2.thumb.x);
    assert_eq!(layout1.thumb.y, layout2.thumb.y);
}

// =============================================================================
// INV-C1: Corner Exclusion
// =============================================================================

/// RFC-HAL-110 INV-C1: Corner exclusion area is inert.
/// When both scrollbars are visible, the bottom-right corner must not respond
/// to hover, drag, scroll, or pointer capture from either scrollbar.
#[test]
fn inv_c1_corner_exclusion_area_is_inert() {
    let scrollbar_v = ScrollbarV::new();
    let scrollbar_h = ScrollbarH::new();

    // Widget is 200x100, both scrollbars visible
    let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);
    let v_thickness = scrollbar_v.config.thickness; // typically 10.0
    let h_thickness = scrollbar_h.config.thickness; // typically 10.0

    // V scrollbar track_limit excludes H scrollbar area
    let v_track_limit = widget_rect.height - h_thickness;
    // H scrollbar track_limit excludes V scrollbar area
    let h_track_limit = widget_rect.width - v_thickness;

    let v_layout = scrollbar_v.layout(widget_rect, v_track_limit, 300.0, 100.0, 0.0);
    let h_layout = scrollbar_h.layout(widget_rect, h_track_limit, 400.0, 200.0, 0.0);

    // Pick a point in the bottom-right corner (where both scrollbars would overlap)
    let corner_point = Point::new(
        widget_rect.width - v_thickness / 2.0, // Inside V scrollbar X range
        widget_rect.height - h_thickness / 2.0, // Inside H scrollbar Y range
    );

    // V scrollbar hit_rect should NOT contain the corner point
    // (because track was limited to exclude H scrollbar area)
    assert!(
        !v_layout.hit_rect.contains(corner_point),
        "V-scrollbar hit_rect should not contain corner point ({}, {}). hit_rect: {:?}",
        corner_point.x,
        corner_point.y,
        v_layout.hit_rect
    );

    // H scrollbar hit_rect should NOT contain the corner point
    // (because track was limited to exclude V scrollbar area)
    assert!(
        !h_layout.hit_rect.contains(corner_point),
        "H-scrollbar hit_rect should not contain corner point ({}, {}). hit_rect: {:?}",
        corner_point.x,
        corner_point.y,
        h_layout.hit_rect
    );

    // Additionally verify that thumb regions don't extend into the corner
    assert!(
        !v_layout.thumb.contains(corner_point),
        "V-scrollbar thumb should not contain corner point"
    );
    assert!(
        !h_layout.thumb.contains(corner_point),
        "H-scrollbar thumb should not contain corner point"
    );
}

// =============================================================================
// Track Limit Compliance
// =============================================================================

/// Track limit reduces track height/width for corner exclusion.
#[test]
fn track_limit_reduces_v_track_height() {
    let scrollbar = ScrollbarV::new();
    let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);

    // Without corner exclusion
    let layout_full = scrollbar.layout(widget_rect, 100.0, 300.0, 100.0, 0.0);
    // With corner exclusion (track_limit = 90, simulating h_scrollbar taking 10px)
    let layout_reduced = scrollbar.layout(widget_rect, 90.0, 300.0, 100.0, 0.0);

    assert_eq!(layout_full.track.height, 100.0);
    assert_eq!(layout_reduced.track.height, 90.0);
    // Hit rect should also respect track limit
    assert_eq!(layout_full.hit_rect.height, 100.0);
    assert_eq!(layout_reduced.hit_rect.height, 90.0);
}

#[test]
fn track_limit_reduces_h_track_width() {
    let scrollbar = ScrollbarH::new();
    let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);

    // Without corner exclusion
    let layout_full = scrollbar.layout(widget_rect, 200.0, 400.0, 200.0, 0.0);
    // With corner exclusion (track_limit = 190, simulating v_scrollbar taking 10px)
    let layout_reduced = scrollbar.layout(widget_rect, 190.0, 400.0, 200.0, 0.0);

    assert_eq!(layout_full.track.width, 200.0);
    assert_eq!(layout_reduced.track.width, 190.0);
    // Hit rect should also respect track limit
    assert_eq!(layout_full.hit_rect.width, 200.0);
    assert_eq!(layout_reduced.hit_rect.width, 190.0);
}

// =============================================================================
// Thumb Bounds Invariant
// =============================================================================

/// Thumb is always contained within track bounds.
#[test]
fn thumb_contained_within_v_track() {
    let scrollbar = ScrollbarV::new();
    let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);

    // Test at various scroll positions
    for scroll in [0.0, 50.0, 100.0, 200.0] {
        let layout = scrollbar.layout(widget_rect, 100.0, 300.0, 100.0, scroll);
        assert!(
            layout.thumb.y >= layout.track.y,
            "Thumb top should be >= track top at scroll={scroll}"
        );
        assert!(
            layout.thumb.y + layout.thumb.height <= layout.track.y + layout.track.height,
            "Thumb bottom should be <= track bottom at scroll={scroll}"
        );
    }
}

#[test]
fn thumb_contained_within_h_track() {
    let scrollbar = ScrollbarH::new();
    let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);

    for scroll in [0.0, 50.0, 100.0, 200.0] {
        let layout = scrollbar.layout(widget_rect, 200.0, 400.0, 200.0, scroll);
        assert!(
            layout.thumb.x >= layout.track.x,
            "Thumb left should be >= track left at scroll={scroll}"
        );
        assert!(
            layout.thumb.x + layout.thumb.width <= layout.track.x + layout.track.width,
            "Thumb right should be <= track right at scroll={scroll}"
        );
    }
}
