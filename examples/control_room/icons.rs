//! Small authored command symbols, prepared once and painted by the normal vector path.

use halcyon::{
    core::{
        icon::{IconDefinition, IconId, IconRenderMode, IconRole},
        icon_builder::IconBuilder,
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};

#[derive(Clone, Copy)]
pub(super) enum CommandIcon {
    Refresh,
    Filter,
    Pause,
    Add,
    Duplicate,
    Delete,
}

pub(super) fn definition(kind: CommandIcon) -> IconDefinition {
    let builder = IconBuilder::new(24.0);
    let (builder, id, name) = match kind {
        CommandIcon::Refresh => (
            builder
                .arc_stroke(12.0, 12.0, 7.0, 45.0, 320.0, 2.7)
                .polygon(&[(20.5, 5.0), (20.5, 12.0), (13.5, 5.0)]),
            21001,
            "control-room-refresh",
        ),
        CommandIcon::Filter => (
            builder.polyline(&[(4.0, 5.0), (20.0, 5.0), (14.0, 12.0), (14.0, 19.0), (10.0, 17.0), (10.0, 12.0), (4.0, 5.0)], 2.7),
            21002,
            "control-room-filter",
        ),
        CommandIcon::Pause => (builder.rect(5.5, 4.0, 4.0, 16.0).rect(14.5, 4.0, 4.0, 16.0), 21003, "control-room-pause"),
        CommandIcon::Add => (builder.line(12.0, 4.0, 12.0, 20.0, 2.7).line(4.0, 12.0, 20.0, 12.0, 2.7), 21004, "control-room-add"),
        CommandIcon::Duplicate => (
            builder
                .polyline(&[(7.0, 7.0), (17.0, 7.0), (17.0, 21.0), (3.0, 21.0), (3.0, 7.0), (7.0, 7.0)], 2.2)
                .polyline(&[(8.0, 3.0), (21.0, 3.0), (21.0, 16.0)], 2.2),
            21005,
            "control-room-duplicate",
        ),
        CommandIcon::Delete => (
            builder
                .polyline(&[(6.0, 8.0), (7.0, 21.0), (17.0, 21.0), (18.0, 8.0)], 2.2)
                .line(4.0, 5.0, 20.0, 5.0, 2.2)
                .line(9.0, 2.0, 15.0, 2.0, 2.2)
                .line(10.0, 9.0, 10.0, 18.0, 1.8)
                .line(14.0, 9.0, 14.0, 18.0, 1.8),
            21006,
            "control-room-delete",
        ),
    };
    builder.build(IconId(id), name, IconRole::Action, IconRenderMode::Fill)
}

pub(super) struct Caption {
    id:       WidgetInternalId,
    symbol:   IconDefinition,
    label:    Option<halcyon::widgets::label::Label>,
    measured: Size,
}

impl Caption {
    pub fn new(kind: CommandIcon) -> Self {
        Self {
            id:       WidgetInternalId::new(),
            symbol:   definition(kind),
            label:    None,
            measured: Size::zero(),
        }
    }

    pub fn with_text(kind: CommandIcon, text: &str) -> Self {
        let mut caption = Self::new(kind);
        caption.label = Some(halcyon::widgets::label::Label::new(text));
        caption
    }
}

impl WidgetDowncast for Caption {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Caption {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        if let Some(label) = &mut self.label {
            self.measured = label
                .layout(cx, Constraints::new(0.0, (constraints.max_width - 22.0).max(0.0), 0.0, constraints.max_height), &[])
                .size;
            return LayoutResult::fit(constraints.constrain(Size::new(22.0 + self.measured.width, 16.0_f32.max(self.measured.height))));
        }

        LayoutResult::fit(constraints.constrain(Size::new(16.0, 16.0)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        let size = rect.width.min(rect.height).min(16.0);
        let x = if self.label.is_some() { rect.x } else { rect.center().x - size * 0.5 };
        cx.scene
            .push_icon(&self.symbol, x, rect.center().y - size * 0.5, size, cx.theme.colors.icons.primary, 4);
        if let Some(label) = &self.label {
            label.paint(cx, RectF::new(rect.x + 22.0, rect.center().y - self.measured.height * 0.5, self.measured.width, self.measured.height), &[]);
        }
    }

    fn debug_type_name(&self) -> &'static str {
        "ControlRoomCommandSymbol"
    }
}
