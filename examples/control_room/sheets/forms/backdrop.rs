//! Dimmed equipment rows continue behind the two illustrated dialog faces.

use super::super::super::presentation::EndLabel;
use halcyon::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
    widgets::label::Label,
};

pub(crate) struct BackdropRow {
    id:           WidgetInternalId,
    caption:      Label,
    reading:      EndLabel,
    pub occluded: bool,
}

impl BackdropRow {
    pub fn new(caption: &str, reading: &str) -> Self {
        let mut reading = EndLabel::new(reading).with_size(12.0);
        reading.muted = true;
        Self {
            id: WidgetInternalId::new(),
            caption: Label::new(caption).with_size(12.0),
            reading,
            occluded: false,
        }
    }

    pub fn exposed_regions(&self, rect: RectF) -> Vec<RectF> {
        if self.occluded {
            vec![
                RectF::new(rect.x, rect.y, 12.0, rect.height),
                RectF::new(rect.right() - 12.0, rect.y, 12.0, rect.height),
            ]
        } else {
            vec![rect]
        }
    }
}

impl WidgetDowncast for BackdropRow {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for BackdropRow {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn update(&mut self, dt: f32, cx: &mut UpdateContext) {
        if let Some(theme) = cx.theme() {
            let ink = theme.colors.typography.muted.lerp(theme.colors.surfaces.content, 0.35);
            if self.caption.color != Some(ink) {
                self.caption.color = Some(ink);
                cx.invalidate_paint();
            }
        }

        self.reading.update(dt, cx);
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let size = constraints.constrain(Size::new(516.0, 24.0));
        self.caption.color = Some(cx.theme.colors.typography.muted.lerp(cx.theme.colors.surfaces.content, 0.35));
        self.caption.layout(cx, Constraints::tight(Size::new(320.0, size.height)), &[]);
        self.reading.layout(cx, Constraints::tight(Size::new(180.0, size.height)), &[]);
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        for clip in self.exposed_regions(rect) {
            cx.scene.begin_clip(clip, None);
            self.caption.paint(cx, RectF::new(rect.x, rect.y, 320.0, rect.height), &[]);
            self.reading.paint(cx, RectF::new(rect.right() - 180.0, rect.y, 180.0, rect.height), &[]);
            cx.scene.end_clip();
        }
    }

    fn theme_change_requires_layout(&self, before: &halcyon::core::theme::Theme, after: &halcyon::core::theme::Theme) -> bool {
        self.caption.theme_change_requires_layout(before, after) || self.reading.theme_change_requires_layout(before, after)
    }
}
