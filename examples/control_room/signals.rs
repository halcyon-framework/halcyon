//! Explicit sample alarm priorities retain a distinct shape as well as color.

use halcyon::{
    core::{
        icon::{IconDefinition, IconId, IconRenderMode, IconRole},
        icon_builder::IconBuilder,
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::Color,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    engines::cell_source::Severity,
    utils::id::WidgetInternalId,
    widgets::label::Label,
};

pub(super) struct SeriesSquare {
    id:      WidgetInternalId,
    channel: usize,
}

impl SeriesSquare {
    pub fn new(channel: usize) -> Self {
        Self {
            id: WidgetInternalId::new(),
            channel,
        }
    }
}

pub(super) struct Symbol {
    id:        WidgetInternalId,
    pub icon:  IconId,
    pub shown: bool,
}

impl Symbol {
    pub fn new(icon: IconId) -> Self {
        Self {
            id: WidgetInternalId::new(),
            icon,
            shown: true,
        }
    }
}

impl WidgetDowncast for Symbol {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Symbol {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::new(14.0, 14.0)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        if self.shown
            && let Some(icon) = cx.icon_registry.get(self.icon)
        {
            let size = rect.width.min(rect.height).min(14.0);
            cx.scene
                .push_icon(icon, rect.center().x - size * 0.5, rect.center().y - size * 0.5, size, cx.theme.colors.typography.primary, 5);
        }
    }
}

pub(super) struct InlineStatus {
    id:       WidgetInternalId,
    severity: Severity,
    outline:  bool,
}

impl InlineStatus {
    pub fn new(severity: Severity, outline: bool) -> Self {
        Self {
            id: WidgetInternalId::new(),
            severity,
            outline,
        }
    }
}

impl WidgetDowncast for InlineStatus {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for InlineStatus {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::new(8.0, 8.0)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        let ink = match self.severity {
            Severity::Success => cx.theme.colors.semantic.success,
            Severity::Warning => cx.theme.colors.semantic.warning,
            Severity::Error => cx.theme.colors.semantic.error,
            Severity::Info => cx.theme.colors.semantic.info,
            _ => cx.theme.colors.typography.muted,
        };
        let mark = RectF::new(rect.center().x - 4.0, rect.center().y - 4.0, 8.0, 8.0);
        if self.outline {
            cx.scene.push_border_rect(mark, ink, 1.0, 2, None);
        } else {
            cx.scene.push_rect(mark, ink, 2, None);
        }
    }
}

pub(super) struct MenuShadow {
    id:    WidgetInternalId,
    sides: (f32, f32),
}

impl MenuShadow {
    pub fn new(left: f32, right: f32) -> Self {
        Self {
            id:    WidgetInternalId::new(),
            sides: (left, right),
        }
    }

    pub fn face_rect(&self, rect: RectF) -> RectF {
        RectF::new(rect.x + self.sides.0, rect.y + 12.0, (rect.width - self.sides.0 - self.sides.1).max(0.0), (rect.height - 26.0).max(0.0))
    }

    fn geometry(&self, rect: RectF, theme: &halcyon::core::theme::Theme) -> Option<(RectF, [RectF; 3], f32)> {
        let face = self.face_rect(rect);
        let offset = theme.shadows.popup_offset_y;
        let room = self.sides.0.min(self.sides.1).min(12.0 + offset).min(14.0 - offset);
        // The public shadow uses Gaussian sigma. Four sigmas fit before a 2px
        // clear margin, so adjacent specimens reach panel ink before their cut.
        let sigma = theme.shadows.popup_blur.min((room - 2.0).max(0.0) * 0.25);
        if sigma < 0.5 || face.width <= 0.0 || face.height <= 0.0 {
            return None;
        }

        Some((
            face,
            [
                RectF::new(rect.x, rect.y, self.sides.0, rect.height),
                RectF::new(face.right(), rect.y, self.sides.1, rect.height),
                RectF::new(face.x, face.bottom(), face.width, 14.0),
            ],
            sigma,
        ))
    }
}

impl WidgetDowncast for MenuShadow {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for MenuShadow {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::new(constraints.max_width, constraints.max_height)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        let Some((face, clips, sigma)) = self.geometry(rect, cx.theme) else { return };
        // The comparative menu owns a separate opaque face. Restrict its ordinary
        // shadow to the disjoint surround; equal-layer backgrounds cannot erase it.
        for clip in clips {
            cx.scene.begin_clip(clip, None);
            cx.scene.push_shadow(
                face,
                0.0,
                halcyon::core::paint::ShadowMode::Drop,
                (0.0, cx.theme.shadows.popup_offset_y),
                0.0,
                sigma,
                Color::BLACK.with_alpha(cx.theme.shadows.popup_alpha),
                1,
                None,
            );
            cx.scene.end_clip();
        }
    }
}

#[cfg(test)]
mod comparative_shadow_tests {
    use super::*;
    use crate::{
        commands::Actions,
        model::{Model, Page},
        sheets,
    };
    use halcyon::{
        core::{
            app::{EngineTicker, compute_absolute_positions, layout_tree},
            math::Point,
            rect_authority::LayoutAuthorityGuard,
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::flex::Flex,
    };
    use std::rc::Rc;

    #[test]
    fn control_room_window_fit_comparative_menu_surrounds_are_disjoint_and_fade_before_the_cut() {
        let model = Model::shared(Page::Anatomy);
        let actions: Actions = Rc::new(|_| {});
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let _ui = sheets::mount(&mut tree, root, &model, &actions);
        let mut ticker = EngineTicker::new(web_time::Instant::now());
        let mut text = FontManagerTextEngine::new();
        for theme in [Theme::dark(), Theme::light()] {
            ticker.begin_frame();
            {
                let _layout = LayoutAuthorityGuard::enter();
                layout_tree(&mut tree, root, Constraints::tight(Size::new(1920.0, 1016.0)), &theme, &mut text, None);
                compute_absolute_positions(&mut tree, root, Point::zero());
            }

            let mut shadows: Vec<_> = tree
                .iter_nodes()
                .filter_map(|(id, node)| {
                    let shadow = node.widget().as_any().downcast_ref::<MenuShadow>()?;
                    let xy = tree.get_absolute_xy(id).unwrap();
                    let rect = tree.get_rect(id).unwrap();
                    let allocation = RectF::new(xy.x, xy.y, rect.width, rect.height);
                    Some((allocation, shadow.geometry(allocation, &theme).unwrap()))
                })
                .collect();
            shadows.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
            assert_eq!(shadows.len(), 2);
            assert_eq!(shadows[0].0.right(), shadows[1].0.x);
            assert_eq!((shadows[0].1.0.x, shadows[0].1.0.width), (1113.0, 230.0));
            assert_eq!((shadows[1].1.0.x, shadows[1].1.0.width), (1363.0, 220.0));
            for (allocation, (_, clips, sigma)) in shadows {
                assert_eq!(sigma, 1.5);
                for clip in clips {
                    assert!(clip.x >= allocation.x && clip.right() <= allocation.right());
                }
                let alpha_at_clear_margin = (-0.5_f32 * (8.0 / sigma).powi(2)).exp() * theme.shadows.popup_alpha;
                assert!(alpha_at_clear_margin < 1.0 / 255.0);
            }
        }
    }
}

impl WidgetDowncast for SeriesSquare {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for SeriesSquare {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::new(6.0, 6.0)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        cx.scene.push_rect(rect, super::charts::series_color(cx.theme, self.channel), 2, None);
    }
}

/// A value and its unit share one measured baseline. Only an actual alarm
/// condition installs the sample's solid warning face.
pub(super) struct Metric {
    id:         WidgetInternalId,
    pub value:  String,
    pub alarm:  bool,
    label:      Label,
    unit:       Label,
    value_size: Size,
    unit_size:  Size,
}

impl Metric {
    pub fn new(value: &str, unit: &str, size: f32) -> Self {
        Self {
            id:         WidgetInternalId::new(),
            value:      value.into(),
            alarm:      false,
            label:      Label::new(value).with_size(size),
            unit:       Label::new(unit)
                .with_size(12.0)
                .with_color_role(halcyon::widgets::label::LabelColorRole::Secondary),
            value_size: Size::zero(),
            unit_size:  Size::zero(),
        }
    }
}

impl WidgetDowncast for Metric {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Metric {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let size = constraints.constrain(Size::new(150.0, 40.0));
        self.label.set_text(&self.value);
        self.label.color = self.alarm.then_some(Color::BLACK);
        self.value_size = self.label.layout(cx, Constraints::new(0.0, size.width, 0.0, size.height), &[]).size;
        self.unit_size = self.unit.layout(cx, Constraints::new(0.0, size.width, 0.0, size.height), &[]).size;
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        let value = RectF::new(rect.x, rect.center().y - self.value_size.height * 0.5, self.value_size.width, self.value_size.height);
        if self.alarm {
            cx.scene
                .push_rect(RectF::new(value.x - 3.0, value.y, value.width + 6.0, value.height), cx.theme.colors.semantic.warning, 1, None);
        }

        self.label.paint(cx, value, &[]);
        self.unit
            .paint(cx, RectF::new(value.right() + 6.0, value.bottom() - self.unit_size.height, self.unit_size.width, self.unit_size.height), &[]);
    }
}

pub(super) struct StateSquare {
    id:          WidgetInternalId,
    pub running: bool,
    pub warning: bool,
}

impl StateSquare {
    pub fn new(running: bool, warning: bool) -> Self {
        Self {
            id: WidgetInternalId::new(),
            running,
            warning,
        }
    }
}

impl WidgetDowncast for StateSquare {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for StateSquare {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, _: &mut LayoutContext, c: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(c.constrain(Size::new(8.0, 8.0)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        let color = if self.warning {
            cx.theme.colors.semantic.warning
        } else if self.running {
            cx.theme.colors.semantic.success
        } else {
            cx.theme.colors.typography.muted
        };
        cx.scene
            .push_rect(RectF::new(rect.center().x - 4.0, rect.center().y - 4.0, 8.0, 8.0), color, 2, None);
    }
}

pub(super) struct PriorityMark {
    id:          WidgetInternalId,
    priority:    u8,
    symbol:      IconDefinition,
    number:      Label,
    number_size: Size,
    on_solid:    bool,
}

impl PriorityMark {
    pub fn new(priority: u8) -> Self {
        assert!((1..=3).contains(&priority));
        let builder = IconBuilder::new(24.0);
        let builder = match priority {
            1 => builder.rect(3.0, 3.0, 18.0, 18.0),
            2 => builder.polygon(&[
                (8.0, 2.0),
                (16.0, 2.0),
                (22.0, 8.0),
                (22.0, 16.0),
                (16.0, 22.0),
                (8.0, 22.0),
                (2.0, 16.0),
                (2.0, 8.0),
            ]),
            _ => builder.ring(12.0, 12.0, 9.0, 11.0),
        };
        Self {
            id: WidgetInternalId::new(),
            priority,
            symbol: builder.build(IconId(21100 + priority as u32), "control-room-priority", IconRole::Status, IconRenderMode::Fill),
            number: Label::new(priority.to_string()).with_size(11.0),
            number_size: Size::zero(),
            on_solid: false,
        }
    }

    pub fn on_solid(mut self) -> Self {
        self.on_solid = true;
        self
    }

    pub fn severity(&self) -> Severity {
        match self.priority {
            1 => Severity::Error,
            2 => Severity::Warning,
            _ => Severity::Info,
        }
    }
}

impl WidgetDowncast for PriorityMark {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for PriorityMark {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn update(&mut self, _: f32, cx: &mut halcyon::core::widget::UpdateContext) {
        if let Some(theme) = cx.theme() {
            let ink = match self.priority {
                1 if self.on_solid => theme.colors.semantic.error,
                1 => Color::WHITE,
                2 => Color::BLACK,
                _ => theme.colors.semantic.info,
            };
            if self.number.color != Some(ink) {
                self.number.color = Some(ink);
                cx.invalidate_paint();
            }
        }
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let size = constraints.constrain(Size::new(20.0, 20.0));
        self.number.color = Some(match self.priority {
            1 if self.on_solid => cx.theme.colors.semantic.error,
            1 => Color::WHITE,
            2 => Color::BLACK,
            _ => cx.theme.colors.semantic.info,
        });
        self.number_size = self.number.layout(cx, Constraints::new(0.0, size.width, 0.0, size.height), &[]).size;
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        let color = if self.on_solid {
            Color::WHITE
        } else {
            match self.severity() {
                Severity::Error => cx.theme.colors.semantic.error,
                Severity::Warning => cx.theme.colors.semantic.warning,
                _ => cx.theme.colors.semantic.info,
            }
        };
        let size = rect.width.min(rect.height).min(20.0);
        cx.scene
            .push_icon(&self.symbol, rect.center().x - size * 0.5, rect.center().y - size * 0.5, size, color, 1);
        self.number.paint(
            cx,
            RectF::new(
                rect.center().x - self.number_size.width * 0.5,
                rect.center().y - self.number_size.height * 0.5,
                self.number_size.width,
                self.number_size.height,
            ),
            &[],
        );
    }
}
