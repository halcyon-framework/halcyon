// SPEC-HAL-226: TooltipSurface — Overlay-Only, Non-Action Informational Surface
//
// Binding invariants (mechanically true):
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
// INV-226-D5: Allocation discipline — no per-frame allocations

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

pub(crate) const TOOLTIP_PADDING_X: f32 = 8.0;
pub(crate) const TOOLTIP_PADDING_Y: f32 = 4.0;
pub(crate) const TOOLTIP_BORDER_WIDTH: f32 = 1.0;

pub struct TooltipSurface {
    id:      WidgetInternalId,
    visible: bool,
    anchor:  Point,
    payload: Option<TooltipPayload>,
}

impl TooltipSurface {
    pub fn new() -> Self {
        Self {
            id:      WidgetInternalId::new(),
            visible: false,
            anchor:  Point::zero(),
            payload: None,
        }
    }

    /// INV-226-C3: External dismissal — caller controls visibility.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// INV-226-D2: Explicit anchor fidelity.
    pub fn set_anchor(&mut self, anchor: Point) {
        self.anchor = anchor;
    }

    /// INV-226-A3: Explicit content injection.
    pub fn set_content(&mut self, payload: TooltipPayload) {
        self.payload = Some(payload);
    }

    /// SPEC-HAL-226A: Paint a tooltip overlay without requiring a widget instance.
    /// Used by the framework tooltip manager to paint directly into the scene.
    pub fn paint_standalone(cx: &mut PaintContext, anchor: Point, content: &TooltipPayload) {
        let text = match content {
            TooltipPayload::Text(s) => s.as_str(),
        };

        let font_size = cx.theme.typography.font_size;
        let bg_color = cx.theme.colors.surfaces.level3;
        let border_color = cx.theme.colors.borders.default;
        let text_color = cx.theme.colors.typography.primary;

        let run = cx.text_engine.shape(text, font_size);
        let tooltip_width = run.width + TOOLTIP_PADDING_X * 2.0;
        let tooltip_height = run.height + TOOLTIP_PADDING_Y * 2.0;

        let tooltip_rect = RectF {
            x:      anchor.x,
            y:      anchor.y,
            width:  tooltip_width,
            height: tooltip_height,
        };

        let recipe = cx.theme.tooltip_surface_recipe();
        let (offset_y, blur, alpha) = cx.theme.tooltip_shadow(recipe.is_some());
        let bounds = if recipe.is_some() {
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

        cx.scene
            .push_shadow(bounds, radius, ShadowMode::Drop, (0.0, offset_y), 0.0, blur, Color::from_srgb(0.0, 0.0, 0.0, alpha), LAYER_OVERLAY, None);

        let (text_layer, backgrounds) = if let Some(recipe) = recipe {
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
