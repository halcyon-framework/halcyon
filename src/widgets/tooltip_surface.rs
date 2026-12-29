//! Shared passive tooltip painting with caller-supplied visibility, content and anchor.
//! Timing/placement remain external; the widget contributes zero layout size.

// SPEC-HAL-226: Draft design provenance for this existing informational surface.
//
// These labels describe passive source responsibilities, not whole-Draft adoption:
// INV-226-A1: Informational only — no actions, no selection, no commands
// INV-226-A2: No app state ownership
// INV-226-A3: Explicit content injection
// INV-226-B1: No timers inside tooltip
// INV-226-B2: Immediate rendering
// INV-226-C1: Non-interactive — no hit regions, no pointer/keyboard capture
// INV-226-C2: No input hijack — underlying UI remains interactive
// INV-226-C3: External dismissal policy — tooltip never decides when to hide
// INV-226-D1: Overlay-only rendering — no layout impact
// INV-226-D2: Explicit anchor fidelity
// INV-226-D3: Self-contained geometry — size = content + theme
// INV-226-D4: Deterministic — same inputs → same output
// INV-226-D5 (Draft): no-allocation compliance is not claimed; fallback builds a background Vec.

use crate::{
    core::{
        event::{Event, EventPhase},
        layout::{Constraints, LayoutResult},
        math::{Point, RectF, Size, snap_to_physical},
        paint::{Color, LAYER_OVERLAY, RoundedCorners, ShadowMode, TextBackgroundSpan},
        text_engine::compute_control_text_baseline_y,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::tooltip::TooltipPayload,
    utils::id::{TreeWidgetId, WidgetInternalId},
};

/// Fixed logical horizontal padding used by measurement and text/background placement.
pub(crate) const TOOLTIP_PADDING_X: f32 = 8.0;

/// Fixed logical vertical padding added to the shaped line height.
pub(crate) const TOOLTIP_PADDING_Y: f32 = 4.0;

/// Logical fallback border width, independent of the recipe's inset strokes.
pub(crate) const TOOLTIP_BORDER_WIDTH: f32 = 1.0;

/// Caller-controlled informational surface with no timer, hit region or input action.
///
/// Instance overlay paint requires both visibility and content. Layout is zero-size,
/// primary paint is empty and events remain unhandled. The same paint route is
/// available through [`Self::paint_standalone`] without an instance or its state.
pub struct TooltipSurface {
    /// Fresh widget identity, with no tooltip-manager or native-window ownership.
    id: WidgetInternalId,

    /// External paint gate; hiding leaves payload and anchor retained.
    visible: bool,

    /// Caller-supplied top-left point, retained independently of the paint gate.
    anchor: Point,

    /// Explicit owned content; no application state or behavior is inferred.
    payload: Option<TooltipPayload>,
}

impl TooltipSurface {
    /// Create a fresh invisible surface with a zero anchor and no payload.
    pub fn new() -> Self {
        Self {
            id:      WidgetInternalId::new(),
            visible: false,
            anchor:  Point::zero(),
            payload: None,
        }
    }

    /// Replace only the paint gate; hiding does not erase content or anchor.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Replace only the supplied top-left anchor, without changing content/visibility.
    pub fn set_anchor(&mut self, anchor: Point) {
        self.anchor = anchor;
    }

    /// Replace only the owned payload, without changing anchor or visibility.
    pub fn set_content(&mut self, payload: TooltipPayload) {
        self.payload = Some(payload);
    }

    /// Append the supplied tooltip directly to the scene, independently of instance state.
    ///
    /// The current text engine shapes plain text using theme typography. Width is
    /// shaped width plus 8 logical units per side; height is line height plus 4 per
    /// side. Only a recipe-backed surface snaps its rectangle and uses a radius
    /// capped at 4 logical units and half the smaller extent.
    ///
    /// Caption placement uses that painted rectangle, the actual run's ascent/descent
    /// and the theme's signed baseline offset through the shared metric helper
    /// (Binding HAL092A§13). Common renderer baseline snapping remains external;
    /// no string-ink centering or tooltip-specific displacement is introduced.
    ///
    /// Theme surface/border/text colors, recipe and shadow supply the existing
    /// overlay primitives. The shadow is at LAYER_OVERLAY; recipe edge/gradients
    /// precede text at +4. The fallback keeps its unsnapped border at the base layer
    /// and allocates a text-background Vec at +1, compensating its relative offset
    /// to preserve absolute fill geometry. No per-frame-allocation guarantee is made.
    /// This method owns no clock, viewport placement, focus, capture or visibility gate.
    pub fn paint_standalone(cx: &mut PaintContext, anchor: Point, content: &TooltipPayload) {
        let text = match content {
            TooltipPayload::Text(s) => s.as_str(),
        };

        let font_size = cx.theme.typography.font_size;
        let bg_color = cx.theme.colors.surfaces.level3;
        let border_color = cx.theme.colors.borders.default;
        let text_color = cx.theme.colors.typography.primary;

        let run = cx.theme.ui_body(font_size).shape(cx.text_engine, text);
        let tooltip_width = run.width + TOOLTIP_PADDING_X * 2.0;
        let tooltip_height = run.height + TOOLTIP_PADDING_Y * 2.0;

        let tooltip_rect = RectF {
            x:      anchor.x,
            y:      anchor.y,
            width:  tooltip_width,
            height: tooltip_height,
        };

        let desktop = cx.theme.desktop_tooltip_surface();
        let recipe = cx.theme.tooltip_surface_recipe();
        let (offset_y, blur, alpha) = cx.theme.tooltip_shadow(recipe.is_some());
        let bounds = if desktop.is_some() || recipe.is_some() {
            let scale = cx.scale_factor;
            let x = snap_to_physical(tooltip_rect.x, scale);
            let y = snap_to_physical(tooltip_rect.y, scale);
            RectF::new(x, y, snap_to_physical(tooltip_rect.right(), scale) - x, snap_to_physical(tooltip_rect.bottom(), scale) - y)
        } else {
            tooltip_rect
        };

        // INV-TYPO-TOOLTIP-PLACEMENT: use the painted run's metrics and actual surface bounds.
        let text_y = bounds.y + compute_control_text_baseline_y(bounds.height, run.ascent, run.descent, cx.theme.typography.baseline_offset) - run.ascent;

        let extent = bounds.width.min(bounds.height);
        let radius = if recipe.is_some() { 4.0_f32.min(extent * 0.5) } else { 0.0 };

        if alpha > 0.0 {
            cx.scene
                .push_shadow(bounds, radius, ShadowMode::Drop, (0.0, offset_y), 0.0, blur, Color::from_srgb(0.0, 0.0, 0.0, alpha), LAYER_OVERLAY, None);
        }

        let (text_layer, backgrounds) = if let Some((fill, edge)) = desktop {
            cx.scene.push_rect(bounds, fill, LAYER_OVERLAY + 1, None);
            cx.scene.push_border_rect(bounds, edge, cx.one_px(), LAYER_OVERLAY + 2, None);
            (LAYER_OVERLAY + 3, Vec::new())
        } else if let Some(recipe) = recipe {
            cx.scene
                .push_rounded_rect(bounds, recipe.edge, RoundedCorners::uniform(radius), LAYER_OVERLAY + 1, None);

            for (index, gradient) in [&recipe.inner_edge, &recipe.face].into_iter().enumerate() {
                let inset = cx.one_px() * (index as f32 + 1.0);
                if extent > 2.0 * inset {
                    cx.scene
                        .push_gradient_rect(bounds.expand(-inset), (radius - inset).max(0.0), gradient, LAYER_OVERLAY + 2 + index as u32, None);
                }
            }

            (LAYER_OVERLAY + 4, Vec::new())
        } else {
            cx.scene.push_border_rect(tooltip_rect, border_color, TOOLTIP_BORDER_WIDTH, LAYER_OVERLAY, None);

            (
                LAYER_OVERLAY + 1,
                vec![TextBackgroundSpan {
                    x_offset: -TOOLTIP_PADDING_X,
                    y_offset: tooltip_rect.y - text_y,
                    width:    tooltip_width,
                    height:   tooltip_height,
                    color:    bg_color,
                }],
            )
        };

        cx.scene
            .push_text_with_backgrounds(&run, tooltip_rect.x + TOOLTIP_PADDING_X, text_y, text_color, backgrounds, text_layer, None);
    }
}

impl WidgetDowncast for TooltipSurface {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TooltipSurface {
    // INV-226-D1: Zero-size layout — no layout participation, no reflow.
    fn layout(&mut self, _cx: &mut LayoutContext, _constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(Size::new(0.0, 0.0))
    }

    // INV-226-D1: No primary paint — overlay only.
    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    // INV-226-D1, D2, D3: Overlay-only rendering at explicit anchor.
    // No OverlayHitRegion registered (INV-226-C1: non-interactive).
    fn paint_overlay(&self, cx: &mut PaintContext, _rect: RectF, _tree_widget_id: TreeWidgetId) {
        if self.visible
            && let Some(payload) = &self.payload
        {
            Self::paint_standalone(cx, self.anchor, payload);
        }
    }

    // INV-226-C1: Non-interactive — always returns false.
    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    // INV-226-C1: No hit regions.
    fn hit_testable(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{
            animation::Timeline,
            event::KeyboardAuthorityMode,
            icons::builtin_registry,
            rect_authority::PaintAuthorityGuard,
            scene::{SceneBuilder, SceneNode},
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };

    #[test]
    fn desktop_chrome_tooltip_uses_one_outline_without_stock_dark_shadow() {
        let tree = WidgetTree::new();
        let icons = builtin_registry();
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let timeline = Timeline::new();
        let interpolated = Default::default();
        let payload = TooltipPayload::Text("Connection status".into());
        for scale in [1.0, 2.0] {
            for theme in [Theme::dark(), Theme::light()] {
                let mut scene = SceneBuilder::new();
                let mut hits = Vec::new();
                let mut tips = Vec::new();
                {
                    let mut cx = PaintContext::new(
                        &tree,
                        &mut scene,
                        &theme,
                        &mut text,
                        &icons,
                        0,
                        &timeline,
                        &interpolated,
                        &mut hits,
                        &mut tips,
                        scale,
                        None,
                        KeyboardAuthorityMode::Navigation,
                    );
                    let _paint = PaintAuthorityGuard::enter();
                    TooltipSurface::paint_standalone(&mut cx, Point::new(12.0, 24.0), &payload);
                }
                assert!(hits.is_empty());
                let scene = scene.build();
                assert_eq!(scene.root.iter().any(|node| matches!(node, SceneNode::Shadow(_))), !theme.is_dark());
                assert!(
                    scene
                        .root
                        .iter()
                        .any(|node| matches!(node, SceneNode::Text(label) if label.text == "Connection status"))
                );
                if theme.is_dark() {
                    assert_eq!(
                        scene
                            .root
                            .iter()
                            .filter(|node| matches!(node, SceneNode::Rect(well) if well.color == theme.colors.surfaces.content.into()))
                            .count(),
                        1
                    );
                    assert_eq!(
                        scene
                            .root
                            .iter()
                            .filter(|node| matches!(node, SceneNode::BorderRect(edge) if edge.border_width == 1.0 / scale && edge.radius == 0.0))
                            .count(),
                        1
                    );
                    assert!(!scene.root.iter().any(|node| matches!(node, SceneNode::GradientRect(_))));
                }
            }
        }
    }
}
