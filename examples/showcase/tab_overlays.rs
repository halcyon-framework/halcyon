// Showcase — Overlays & Surfaces tab.
//
// Dedicated home for Halcyon's transient-surface family. Each section
// exercises one surface type behind its own trigger. Built up surface by
// surface; this revision establishes the tab shell and the Tooltips section.
//
// Tooltips — SPEC-HAL-226 / 226A. A Display-only target registers a tooltip
// trigger for its painted rect via `cx.register_tooltip`; the framework
// TooltipManager (AppRoot) owns timing, placement, and dismissal. The target
// accepts no input (hit_testable = false) — tooltip hover is the only legal
// interaction for a Display element.

use halcyon::core::app::ScreenFrameContext;
use halcyon::core::event::{Event, EventPhase};
use halcyon::core::layout::{Constraints, EdgeInsets, FlexParams, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::model::tooltip::TooltipPayload;
use halcyon::prelude::*;
use halcyon::utils::id::WidgetInternalId;
use halcyon::widgets::groupbox::GroupBox;

use super::*;

/// Display-only tooltip target. Renders as a flat control cell and registers a
/// tooltip trigger over its painted rect (SPEC-HAL-226A). No input handling.
struct TooltipTarget {
    id: WidgetInternalId,
    label: String,
    tip: String,
}

impl TooltipTarget {
    fn new(label: &str, tip: &str) -> Self {
        Self {
            id: WidgetInternalId::new(),
            label: label.to_string(),
            tip: tip.to_string(),
        }
    }
}

impl WidgetDowncast for TooltipTarget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TooltipTarget {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let font_size = cx.theme.typography.font_size;
        let run = cx.text_engine.shape(&self.label, font_size);
        let w = (run.width + 24.0).min(constraints.max_width);
        let h = (run.height + 10.0).min(constraints.max_height);
        LayoutResult::fit(Size::new(w, h))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene
            .push_rect(rect, cx.theme.colors.surfaces.level2, 1, None);

        let font_size = cx.theme.typography.font_size;
        let run = cx.text_engine.shape(&self.label, font_size);
        let tx = rect.x + (rect.width - run.width) / 2.0;
        let ty = rect.y + (rect.height - run.height) / 2.0;
        cx.scene.push_text_with_backgrounds(
            &run,
            tx,
            ty,
            cx.theme.colors.typography.primary,
            Vec::new(),
            2,
            None,
        );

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

impl ShowcaseScreen {
    pub(super) fn build_overlays(&mut self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let outer = cx.tree.add_child(
            parent,
            Box::new(
                Flex::column()
                    .with_spacing(12.0)
                    .with_padding(EdgeInsets::all(12.0)),
            ),
            None,
            0,
        );
        cx.tree.set_flex(outer, FlexParams::flexible(1.0));

        cx.tree.add_child(
            outer,
            Box::new(Label::new("Overlays & Surfaces").with_size(15.0)),
            None,
            0,
        );
        cx.tree.add_child(
            outer,
            Box::new(
                Label::new(
                    "Halcyon's transient-surface family. Each section exercises one surface type.",
                )
                .with_size(11.0),
            ),
            None,
            1,
        );

        // ── Tooltips (SPEC-HAL-226 / 226A) ───────────────────────
        let tips = cx
            .tree
            .add_child(outer, Box::new(GroupBox::empty("Tooltips")), None, 2);
        cx.tree.add_child(
            tips,
            Box::new(
                Label::new(
                    "Hover a control to reveal its tooltip (500 ms show delay, instant dismiss).",
                )
                .with_size(11.0),
            ),
            None,
            0,
        );
        let row = cx
            .tree
            .add_child(tips, Box::new(Flex::row().with_spacing(8.0)), None, 1);
        for (i, &(label, tip)) in [
            (
                "Render Queue",
                "Submit the active batch to the GPU render queue",
            ),
            (
                "Color Pipeline",
                "Open the color-management pipeline for this source",
            ),
            ("Cache", "Inspect and purge the on-disk frame cache"),
            (
                "Diagnostics",
                "Show frame timing, allocations, and pipeline counters",
            ),
        ]
        .iter()
        .enumerate()
        {
            cx.tree
                .add_child(row, Box::new(TooltipTarget::new(label, tip)), None, i as i16);
        }
    }
}
