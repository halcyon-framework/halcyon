// =============================================================================
// DisclosureToggle: Interactive expand/collapse control for tree nodes
// =============================================================================
//
// Real child widget reconciled by stable node_id during TreeViewBody layout.
// Paints a [+]/[-] box indicator (collapsed: +, expanded: -).
// Handles pointer Down at Target phase to toggle, calling the provided
// callback which routes to HTS.toggle_by_id.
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
use crate::core::paint::LAYER_CONTENT;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::utils::id::WidgetInternalId;

/// Inset from box border to +/- sign strokes (px).
const SIGN_INSET: f32 = 2.0;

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

        // Derive box size from row height; force odd for centered + sign.
        let raw = (rect.height * 0.5).floor().clamp(9.0, 13.0);
        let box_size = if raw as i32 % 2 == 0 { raw - 1.0 } else { raw };

        // Center box in widget rect, snap to integer grid for crisp 1px borders.
        let bx = (rect.x + (rect.width - box_size) * 0.5).floor();
        let by = (rect.y + (rect.height - box_size) * 0.5).floor();

        // Solid background fill to mask guide lines underneath.
        let bg_color = cx.theme.colors.list.row_background;
        cx.scene.push_rect(
            RectF::new(bx, by, box_size, box_size),
            bg_color,
            LAYER_CONTENT,
            None,
        );

        // Border: 4 edge rects (1px each).
        cx.scene.push_rect(
            RectF::new(bx, by, box_size, 1.0),
            color,
            LAYER_CONTENT,
            None,
        );
        cx.scene.push_rect(
            RectF::new(bx, by + box_size - 1.0, box_size, 1.0),
            color,
            LAYER_CONTENT,
            None,
        );
        cx.scene.push_rect(
            RectF::new(bx, by, 1.0, box_size),
            color,
            LAYER_CONTENT,
            None,
        );
        cx.scene.push_rect(
            RectF::new(bx + box_size - 1.0, by, 1.0, box_size),
            color,
            LAYER_CONTENT,
            None,
        );

        // Horizontal bar (both states: minus sign).
        let h_x = bx + SIGN_INSET;
        let h_y = by + (box_size * 0.5).floor();
        let h_w = box_size - SIGN_INSET * 2.0;
        cx.scene
            .push_rect(RectF::new(h_x, h_y, h_w, 1.0), color, LAYER_CONTENT, None);

        // Vertical bar (collapsed only: plus sign).
        if !self.expanded {
            let v_x = bx + (box_size * 0.5).floor();
            let v_y = by + SIGN_INSET;
            let v_h = box_size - SIGN_INSET * 2.0;
            cx.scene
                .push_rect(RectF::new(v_x, v_y, 1.0, v_h), color, LAYER_CONTENT, None);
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
