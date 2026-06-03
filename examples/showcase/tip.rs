// Showcase — Tip: a transparent single-child wrapper that attaches a tooltip to
// whatever control it hosts (SPEC-HAL-226A). Halcyon has no per-widget tooltip
// API and no attach wrapper — stock controls (Button, Checkbox,
// SegmentedControl, …) do not register tooltips themselves. Tip lays its single
// child out to fill, reports the child's size (layout-transparent), and in paint
// registers a tooltip trigger over its rect. It is non-hit-testable, so pointer
// events pass straight through to the hosted control — the same pattern GroupBox
// relies on for its interactive children.

use halcyon::core::event::{Event, EventPhase};
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::model::tooltip::TooltipPayload;
use halcyon::utils::id::WidgetInternalId;

pub(crate) struct Tip {
    id: WidgetInternalId,
    tip: String,
}

impl Tip {
    pub(crate) fn new(tip: &str) -> Self {
        Self {
            id: WidgetInternalId::new(),
            tip: tip.to_string(),
        }
    }
}

impl WidgetDowncast for Tip {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Tip {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        if let Some(&child) = children.first() {
            let r = cx.layout_child_full(child, constraints);
            cx.set_child_rect(child, RectF::new(0.0, 0.0, r.size.width, r.size.height));
            LayoutResult::new(r.size, r.content_size)
        } else {
            LayoutResult::fit(Size::zero())
        }
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.register_tooltip(rect, TooltipPayload::Text(self.tip.clone()));
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}
