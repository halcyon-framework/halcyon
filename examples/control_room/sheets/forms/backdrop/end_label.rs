//! Legacy dimmed backdrop caption; the live surfaces use ordinary mounted Labels.

use halcyon::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::Color,
        theme::Theme,
        widget::{LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
    widgets::label::Label,
};

pub(super) struct EndLabel {
    id:        WidgetInternalId,
    label:     Label,
    measured:  Size,
    pub text:  String,
    pub muted: bool,
}

impl EndLabel {
    pub fn with_size(mut self, size: f32) -> Self {
        self.label = self.label.with_size(size);
        self
    }

    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            id: WidgetInternalId::new(),
            label: Label::new(&text),
            measured: Size::zero(),
            text,
            muted: false,
        }
    }

    fn ink(&self, theme: &Theme) -> Color {
        if self.muted { theme.colors.typography.muted } else { theme.colors.typography.primary }
    }
}

impl WidgetDowncast for EndLabel {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for EndLabel {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn update(&mut self, _: f32, cx: &mut UpdateContext) {
        if let Some(theme) = cx.theme() {
            let ink = self.ink(theme);
            if self.label.color != Some(ink) {
                self.label.color = Some(ink);
                cx.invalidate_paint();
            }
        }
    }

    fn layout(&mut self, cx: &mut LayoutContext, c: Constraints, _: &[NodeId]) -> LayoutResult {
        let size = c.constrain(Size::new(100.0, 26.0));
        self.label.set_text(&self.text);
        self.label.color = Some(self.ink(cx.theme));
        self.measured = self
            .label
            .layout(cx, Constraints::new(0.0, (size.width - 8.0).max(0.0), 0.0, size.height), &[])
            .size;

        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        self.label.paint(
            cx,
            RectF::new(rect.right() - self.measured.width - 4.0, rect.center().y - self.measured.height * 0.5, self.measured.width, self.measured.height),
            &[],
        );
    }
}
