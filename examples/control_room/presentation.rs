//! Small application-owned annotations; live controls keep their normal input owners.

use super::{model::Model, ui::Ui};
use halcyon::{
    core::{
        appearance::InputSurfaceAppearance,
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::{Color, ColorStop, GradientDef, GradientKind, SurfaceGradient},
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

fn input(fill: Color, edge: Color) -> InputSurfaceAppearance {
    let gradient = SurfaceGradient::new(GradientDef {
        kind:  GradientKind::Linear,
        stops: vec![ColorStop { offset: 0.0, color: fill }, ColorStop { offset: 1.0, color: fill }],
        p0:    (0.0, 0.0),
        p1:    (0.0, 1.0),
    })
    .expect("finite flat sample surface");

    InputSurfaceAppearance::try_new(gradient, edge, fill, edge, fill, edge, 2.0).expect("Theme-owned sample colors")
}

pub(super) fn transparent_input() -> InputSurfaceAppearance {
    input(Color::TRANSPARENT, Color::TRANSPARENT)
}

/// Prefix, editor and unit share a shell. Only the editor gives up width under
/// constraints; measured labels keep their real font size and complete units.
pub(super) struct UnitParts {
    id:     WidgetInternalId,
    width:  f32,
    height: f32,
}

impl UnitParts {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            id: WidgetInternalId::new(),
            width,
            height,
        }
    }
}

impl WidgetDowncast for UnitParts {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for UnitParts {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, cx: &mut LayoutContext, c: Constraints, children: &[NodeId]) -> LayoutResult {
        assert_eq!(children.len(), 3);
        let size = c.constrain(Size::new(self.width, self.height));
        let prefix = cx.layout_child(children[1], Constraints::new(0.0, size.width, 0.0, size.height));
        let unit = cx.layout_child(children[2], Constraints::new(0.0, size.width, 0.0, size.height));
        let left = if prefix.width > 0.0 { prefix.width + 10.0 } else { 0.0 };
        let right = if unit.width > 0.0 { unit.width + 7.0 } else { 0.0 };
        let width = (size.width - left - right).max(0.0);
        cx.layout_child(children[0], Constraints::tight(Size::new(width, size.height)));
        cx.set_child_rect(children[0], RectF::new(left, 0.0, width, size.height));
        cx.set_child_rect(children[1], RectF::new(7.0, (size.height - prefix.height) * 0.5, prefix.width, prefix.height));
        // The already reserved trailing inset belongs to the unit's allocation,
        // keeping its final glyph inside the resident clip at fractional widths.
        cx.set_child_rect(children[2], RectF::new((size.width - right).max(0.0), (size.height - unit.height) * 0.5, right, unit.height));

        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        cx.scene.push_rect(rect, cx.theme.colors.combo_box_input.browsing, 1, None);
        cx.scene
            .push_border_rounded_rect(rect, cx.theme.colors.borders.default, 1.0, halcyon::core::paint::RoundedCorners::uniform(2.0), 1, None);
    }
}

pub(super) fn field_tone(ui: &mut Ui, handle: WidgetHandle<TextField>, tone: impl Fn(&Model) -> Option<Tone> + 'static) {
    let mut previous = None;
    ui.theme.push(Box::new(move |tree, theme, model| {
        let tone = tone(model);
        let edge = tone.map(|tone| tone.color(theme)).unwrap_or(theme.colors.borders.default);
        let fill = match tone {
            Some(Tone::Error) => theme.colors.combo_box_input.no_match.lerp(theme.colors.semantic.error, 0.06),
            Some(Tone::Healthy) => theme.colors.combo_box_input.custom.lerp(theme.colors.semantic.success, 0.06),
            Some(Tone::Pending) => theme.colors.combo_box_input.loading.lerp(theme.colors.borders.focus, 0.06),
            Some(Tone::Warning) => theme.colors.surfaces.content.lerp(theme.colors.semantic.warning, 0.12),
            None => theme.colors.combo_box_input.browsing,
        };
        if previous == Some((fill, edge)) {
            return;
        }

        let appearance = input(fill, edge);

        tree.update_widget(&handle, |field, effects| {
            // The public surface request is a by-value builder. Move the same
            // widget through it: identity, editor state and registrations survive.
            let current = std::mem::replace(field, TextField::new());
            *field = current.with_input_surface_appearance(appearance.clone());
            effects.invalidate_paint();
        })
        .expect("retained validation field appearance");
        previous = Some((fill, edge));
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

pub(super) struct RangeMark {
    id:        WidgetInternalId,
    pub value: Option<f32>,
    pub tone:  Option<Tone>,
}

impl RangeMark {
    pub fn new(value: Option<f32>, tone: Option<Tone>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            value,
            tone,
        }
    }
}

impl WidgetDowncast for RangeMark {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for RangeMark {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, _: &mut LayoutContext, c: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(c.constrain(Size::new(132.0, 10.0)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        cx.scene.push_rect(rect, cx.theme.colors.gauge.track, 1, None);
        cx.scene
            .push_rect(RectF::new(rect.x, rect.y + 3.0, rect.width * 0.78, (rect.height - 6.0).max(0.0)), cx.theme.colors.borders.strong, 2, None);
        if let Some(value) = self.value {
            let x = rect.x + (rect.width - 3.0).max(0.0) * value.clamp(0.0, 1.0);
            cx.scene.push_rect(
                RectF::new(x, rect.y, 3.0, rect.height),
                self.tone.map(|tone| tone.color(cx.theme)).unwrap_or(cx.theme.colors.typography.primary),
                3,
                None,
            );
        }
    }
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
