// SPEC-HAL-224: DisclosureIndicator — Passive Visual Primitive
// Renders an expand/collapse indicator reflecting externally provided state.
// Strictly visual. No state ownership, no interaction, no layout authority.
//
// INV-A1: No state ownership — expanded flag is an explicit input.
// INV-A2: No control authority — caller owns all semantics.
// INV-B1: Non-interactive — no pointer, keyboard, or focus handling.
// INV-B2: No implicit actions — paint output only.
// INV-C1: Deterministic visual mapping — identical inputs produce identical output.
// INV-C2: Theme-driven — color and size resolved from PaintContext theme.
// INV-C3: No animation state — visual is immediate from inputs.
// INV-D1: Always embedded — no standalone widget, no layout authority.
// INV-D2: Caller provides bounding rect — no intrinsic size computation.
// INV-E1: Deterministic — pure function of (rect, expanded, layer, theme).
// INV-E2: Zero allocation steady state — no stored allocations across frames.
// INV-E3: Invariant supremacy — these constraints override convenience.
//
// No references to MenuSurface, MenuItem, TreeView, ComboBox, DropdownMenu.

use crate::core::math::RectF;
use crate::core::widget::PaintContext;

/// Right-pointing small triangle (collapsed). Unicode BLACK RIGHT-POINTING SMALL TRIANGLE.
const GLYPH_COLLAPSED: &str = "\u{25B8}";
/// Down-pointing small triangle (expanded). Unicode BLACK DOWN-POINTING SMALL TRIANGLE.
const GLYPH_EXPANDED: &str = "\u{25BE}";

/// Paint a disclosure indicator (triangle glyph) centered within the given rect.
///
/// - `expanded = false`: right-pointing triangle (collapsed).
/// - `expanded = true`: down-pointing triangle (expanded).
///
/// Glyph is centered in the provided rect. Caller controls positioning via rect.
/// Color is `theme.colors.icons.primary`. Font size from theme. Layer is caller-specified.
pub fn paint_disclosure_indicator(cx: &mut PaintContext, rect: RectF, expanded: bool, layer: u32) {
    let color = cx.theme.colors.icons.primary;
    let font_size = cx.theme.typography.font_size;
    let glyph = if expanded {
        GLYPH_EXPANDED
    } else {
        GLYPH_COLLAPSED
    };

    let run = cx.text_engine.shape(glyph, font_size);
    let glyph_x = rect.x + (rect.width - run.width) * 0.5;
    let glyph_y = rect.y + (rect.height - run.height) * 0.5;

    cx.scene
        .push_text_with_backgrounds(&run, glyph_x, glyph_y, color, vec![], layer, None);
}
