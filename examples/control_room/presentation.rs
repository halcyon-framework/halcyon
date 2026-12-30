//! Small application-owned annotations; live controls keep their normal input owners.

use super::{model::Model, ui::Ui};
use halcyon::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::Color,
        theme::Theme,
        widget::{LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetHandle},
    },
    utils::id::WidgetInternalId,
    widgets::{label::Label, text_field::TextField},
};

#[derive(Clone, Copy)]
pub(super) enum Tone {
    Error,
    Warning,
    Healthy,
    Pending,
}

impl Tone {
    pub fn text_color(self, theme: &Theme) -> Color {
        Color::from_hex(match (theme.is_dark(), self) {
            (true, Self::Error) => 0xf08078,
            (true, Self::Warning) => 0xeab648,
            (true, Self::Healthy) => 0x7cc48f,
            (true, Self::Pending) => 0x86c1dc,
            (false, Self::Error) => 0xa9231d,
            (false, Self::Warning) => 0x7a5100,
            (false, Self::Healthy) => 0x28733d,
            (false, Self::Pending) => 0x126b8f,
        })
    }

    pub fn color(self, theme: &Theme) -> Color {
        match self {
            Self::Error => theme.colors.semantic.error,
            Self::Warning => theme.colors.semantic.warning,
            Self::Healthy => theme.colors.semantic.success,
            Self::Pending => theme.colors.borders.focus,
        }
    }
}

pub(super) fn field_tone(ui: &mut Ui, handle: WidgetHandle<TextField>, tone: impl Fn(&Model) -> Option<Tone> + 'static) {
    ui.projections.push(Box::new(move |tree, model| {
        let tone = tone(model);
        let validation = match tone {
            Some(Tone::Error) => halcyon::core::theme::ControlValidationState::Error,
            Some(Tone::Warning) => halcyon::core::theme::ControlValidationState::Warning,
            Some(Tone::Healthy) => halcyon::core::theme::ControlValidationState::Success,
            _ => halcyon::core::theme::ControlValidationState::Neutral,
        };
        tree.update_widget(&handle, |field, effects| {
            if field.set_feedback(validation, matches!(tone, Some(Tone::Pending))) {
                effects.invalidate_paint();
            }
        })
        .expect("retained validation field appearance");
    }));
}

pub(super) fn line_tone(ui: &mut Ui, handle: WidgetHandle<Label>, tone: impl Fn(&Model) -> Tone + 'static) {
    ui.theme.push(Box::new(move |tree, theme, model| {
        let ink = tone(model).text_color(theme);
        tree.update_widget(&handle, |label, effects| {
            if label.color != Some(ink) {
                label.color = Some(ink);
                effects.invalidate_paint();
            }
        })
        .expect("retained semantic line");
    }));
}

/// A measured ordinary Label with an explicit trailing edge, also used in readouts.
pub(super) struct EndLabel {
    id:        WidgetInternalId,
    label:     Label,
    measured:  Size,
    pub text:  String,
    pub solid: Option<Tone>,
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
            solid: None,
            muted: false,
        }
    }

    fn ink(&self, theme: &Theme) -> Color {
        match self.solid {
            Some(Tone::Error) => Color::WHITE,
            Some(Tone::Warning) => Color::BLACK,
            _ if self.muted => theme.colors.typography.muted,
            _ => theme.colors.typography.primary,
        }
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
        if let Some(tone) = self.solid {
            cx.scene.push_rect(rect, tone.color(cx.theme), 1, None);
        }

        self.label.paint(
            cx,
            RectF::new(rect.right() - self.measured.width - 4.0, rect.center().y - self.measured.height * 0.5, self.measured.width, self.measured.height),
            &[],
        );
    }
}

/// The dimensions are the actual local line segments, rather than a spacing string.
pub(super) struct Dimension {
    id:       WidgetInternalId,
    vertical: bool,
}

impl Dimension {
    pub fn new(vertical: bool) -> Self {
        Self {
            id: WidgetInternalId::new(),
            vertical,
        }
    }
}

impl WidgetDowncast for Dimension {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Dimension {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, _: &mut LayoutContext, c: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(c.constrain(Size::new(1.0, 1.0)))
    }

    fn paint(&self, cx: &mut PaintContext, r: RectF, _: &[NodeId]) {
        let ink = cx.theme.colors.typography.secondary;
        let segments = if self.vertical {
            [
                RectF::new(r.center().x, r.y, 1.0, r.height),
                RectF::new(r.x, r.y, r.width, 1.0),
                RectF::new(r.x, r.bottom() - 1.0, r.width, 1.0),
            ]
        } else {
            [
                RectF::new(r.x, r.center().y, r.width, 1.0),
                RectF::new(r.x, r.y, 1.0, r.height),
                RectF::new(r.right() - 1.0, r.y, 1.0, r.height),
            ]
        };
        for segment in segments {
            cx.scene.push_rect(segment, ink, 3, None);
        }
    }
}
