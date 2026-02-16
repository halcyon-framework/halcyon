// =============================================================================
// DisclosureToggle: Interactive expand/collapse control for tree nodes
// =============================================================================
//
// Real child widget reconciled by stable node_id during TreeViewBody layout.
// Paints a right-pointing (collapsed) or down-pointing (expanded) triangle
// using horizontal strip approximation. Handles pointer Down at Target phase
// to toggle, calling the provided callback which routes to HTS.toggle_by_id.
//
// INV-UI-IDENTITY-STABLE: Widget identity derived ONLY from VisibleRow.node_id.
// INV-NO-INDEX-IDENTITY: No row_index in identity or interaction paths.
// INV-CHILD-BOUNDED: Stale nodes removed when they leave the viewport.
// INV-COORD-CONTRACT: Rect set by parent in content-local coordinate space.
// =============================================================================

use std::any::Any;

use crate::core::event::{Event, EventPhase, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT, PaintSink, ZIndex};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::utils::id::WidgetInternalId;

/// Number of horizontal strips used to approximate disclosure triangles.
const TRIANGLE_STRIPS: usize = 5;

/// Disclosure toggle: interactive expand/collapse indicator for tree nodes.
pub(crate) struct DisclosureToggle {
    id: WidgetInternalId,
    expanded: bool,
    on_toggle: Option<Box<dyn FnMut()>>,
}

impl DisclosureToggle {
    pub fn new(expanded: bool) -> Self {
        Self {
            id: WidgetInternalId::new(),
            expanded,
            on_toggle: None,
        }
    }

    pub fn on_toggle<F: FnMut() + 'static>(mut self, f: F) -> Self {
        self.on_toggle = Some(Box::new(f));
        self
    }

    pub fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
    }
}

/// Paint a right-pointing triangle (collapsed disclosure indicator).
fn paint_right_triangle(
    scene: &mut dyn PaintSink,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: Color,
    z_index: ZIndex,
) {
    let sh = h / TRIANGLE_STRIPS as f32;
    let half = TRIANGLE_STRIPS as f32 * 0.5;
    for i in 0..TRIANGLE_STRIPS {
        let center_dist = ((i as f32 + 0.5) - half).abs();
        let t = 1.0 - center_dist / half;
        let sw = (w * t).max(1.0);
        scene.push_rect(
            RectF::new(x, y + i as f32 * sh, sw, sh),
            color,
            z_index,
            None,
        );
    }
}

/// Paint a down-pointing triangle (expanded disclosure indicator).
fn paint_down_triangle(
    scene: &mut dyn PaintSink,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: Color,
    z_index: ZIndex,
) {
    let sh = h / TRIANGLE_STRIPS as f32;
    for i in 0..TRIANGLE_STRIPS {
        let t = 1.0 - i as f32 / TRIANGLE_STRIPS as f32;
        let sw = (w * t).max(1.0);
        let sx = x + (w - sw) * 0.5;
        scene.push_rect(
            RectF::new(sx, y + i as f32 * sh, sw, sh),
            color,
            z_index,
            None,
        );
    }
}

impl Widget for DisclosureToggle {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[crate::core::widget_tree::NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
    }

    fn paint(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        _children: &[crate::core::widget_tree::NodeId],
    ) {
        let color = cx.theme.colors.list.text;
        let tri_size = (rect.height * 0.42).floor().max(4.0);
        let tri_w = (tri_size * 0.8).floor().max(3.0);

        if self.expanded {
            paint_down_triangle(
                cx.scene,
                rect.x + (rect.width - tri_size) / 2.0,
                rect.y + (rect.height - tri_size) / 2.0,
                tri_size,
                tri_size,
                color,
                LAYER_CONTENT,
            );
        } else {
            paint_right_triangle(
                cx.scene,
                rect.x + (rect.width - tri_w) / 2.0,
                rect.y + (rect.height - tri_size) / 2.0,
                tri_w,
                tri_size,
                color,
                LAYER_CONTENT,
            );
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }
        if let Event::Pointer(pe) = event {
            if pe.kind == PointerEventKind::Down {
                // Toggle local state for immediate visual feedback.
                self.expanded = !self.expanded;
                // Route to HTS via callback (toggle_by_id).
                if let Some(cb) = &mut self.on_toggle {
                    cb();
                }
                cx.invalidate_layout();
                return true;
            }
        }
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "DisclosureToggle"
    }
}

impl WidgetDowncast for DisclosureToggle {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
