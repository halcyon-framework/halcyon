//! Private shared card/layout owner for HAL-137 M and HAL-408 section 14.
//! Screen/modal owners retain all input, focus, dismissal and lifecycle authority.

use std::{any::Any, cell::RefCell};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    core::{
        icon::IconId,
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::{Color, ColorStop, GradientDef, GradientKind, RoundedCorners, ShadowMode},
        text_engine::TextEngine,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};

// HAL-137 M.3: scoped modal geometry, independent of global Theme defaults.
pub(crate) const CARD_WIDTH: f32 = 360.0;
pub(crate) const VIEWPORT_MARGIN: f32 = 16.0;
pub(crate) const CARD_PADDING: f32 = 16.0;
pub(crate) const CARD_RADIUS: f32 = 4.0;
pub(crate) const CONTENT_GAP: f32 = 12.0;
pub(crate) const FOOTER_GAP: f32 = 16.0;
const ICON_SIZE: f32 = 20.0;
const ICON_GAP: f32 = 10.0;
const HEADING_HEIGHT: f32 = 24.0;

pub(crate) struct CardMetrics {
    pub width:         f32,
    pub padding:       f32,
    pub content_width: f32,
}

impl CardMetrics {
    pub fn for_viewport(width: f32) -> Self {
        Self::for_width((width - 2.0 * VIEWPORT_MARGIN).clamp(0.0, CARD_WIDTH))
    }

    pub fn for_width(width: f32) -> Self {
        let padding = CARD_PADDING.min(width * 0.5);
        Self {
            width,
            padding,
            content_width: (width - 2.0 * padding).max(0.0),
        }
    }
}

#[derive(Default)]
pub(crate) struct HeadingLayout {
    pub lines:       Vec<String>,
    pub line_height: f32,
    pub height:      f32,
    pub text_offset: f32,
}

/// Basic TextEngine measurement only; long tokens split at grapheme boundaries.
pub(crate) fn wrap_text(engine: &mut dyn TextEngine, text: &str, size: f32, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    if text.is_empty() {
        return lines;
    }
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if engine.measure(&candidate, size).0 <= width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            for grapheme in word.graphemes(true) {
                let candidate = format!("{line}{grapheme}");
                if !line.is_empty() && engine.measure(&candidate, size).0 > width {
                    lines.push(std::mem::take(&mut line));
                }
                line.push_str(grapheme);
            }
        }
        lines.push(line);
    }
    lines
}

pub(crate) fn measure_heading(engine: &mut dyn TextEngine, title: &str, font_size: f32, width: f32, has_icon: bool) -> HeadingLayout {
    let text_offset = if has_icon { (ICON_SIZE + ICON_GAP).min(width) } else { 0.0 };
    let lines = wrap_text(engine, title, font_size, (width - text_offset).max(0.0));
    let line_height = engine.measure("Ag", font_size).1;
    let height = (lines.len() as f32 * line_height).max(if has_icon { HEADING_HEIGHT } else { 0.0 });
    HeadingLayout {
        lines,
        line_height,
        height,
        text_offset,
    }
}

pub(crate) fn paint_chrome(cx: &mut PaintContext, viewport: RectF, card: RectF, heading: &HeadingLayout, icon: Option<IconId>, destructive: bool, base: u32) {
    let metrics = CardMetrics::for_width(card.width);
    let fill = cx.theme.colors.surfaces.level2.with_alpha(1.0);
    let upper = cx.theme.colors.surfaces.level3.with_alpha(1.0);
    cx.scene.push_rect(viewport, Color::BLACK.with_alpha(0.30), base, None);

    let elevation = cx.theme.shadows.elevation[2];
    for (offset, blur, alpha) in [
        (elevation.near_offset_y, elevation.near_blur, elevation.near_alpha),
        (elevation.far_offset_y, elevation.far_blur, elevation.far_alpha),
    ] {
        cx.scene
            .push_shadow(card, CARD_RADIUS, ShadowMode::Drop, (0.0, offset), 0.0, blur, Color::BLACK.with_alpha(alpha), base + 1, None);
    }
    cx.scene.push_gradient_rect(
        card,
        CARD_RADIUS,
        &GradientDef {
            kind:  GradientKind::Linear,
            stops: vec![
                ColorStop {
                    offset: 0.0,
                    color:  fill.lerp(upper, 0.15),
                },
                ColorStop { offset: 1.0, color: fill },
            ],
            p0:    (0.0, 0.0),
            p1:    (0.0, 1.0),
        },
        base + 2,
        None,
    );
    let border_width = cx.one_px();
    cx.scene
        .push_border_rounded_rect(card, cx.theme.colors.borders.strong, border_width, RoundedCorners::uniform(CARD_RADIUS), base + 3, None);
    let inset = border_width.min(card.width.max(0.0) * 0.5).min(card.height.max(0.0) * 0.5);
    let inner = RectF::new(card.x + inset, card.y + inset, (card.width - 2.0 * inset).max(0.0), (card.height - 2.0 * inset).max(0.0));
    let radius = (CARD_RADIUS - inset).max(0.0).min(inner.width * 0.5).min(inner.height * 0.5);
    cx.scene
        .push_border_rounded_rect(inner, fill.lerp(upper, 0.5), border_width, RoundedCorners::uniform(radius), base + 4, None);

    if let Some(definition) = icon.and_then(|id| cx.icon_registry.get(id)) {
        let color = if destructive { cx.theme.colors.semantic.error } else { cx.theme.colors.accents.primary };
        cx.scene
            .push_icon(definition, card.x + metrics.padding, card.y + metrics.padding + (heading.height - ICON_SIZE) * 0.5, ICON_SIZE, color, base + 5);
    }

    let font_size = cx.theme.typography.font_size + 3.0;
    let title_height = heading.lines.len() as f32 * heading.line_height;
    for (i, line) in heading.lines.iter().enumerate() {
        let run = cx.text_engine.shape(line, font_size);
        cx.text_engine.draw(
            &run,
            card.x + metrics.padding + heading.text_offset,
            card.y + metrics.padding + (heading.height - title_height) * 0.5 + i as f32 * heading.line_height,
            cx.theme.colors.typography.primary,
            base + 6,
            cx.scene,
        );
    }
}

pub(crate) struct ModalFrame {
    id:       WidgetInternalId,
    title:    String,
    icon:     Option<IconId>,
    geometry: RefCell<(RectF, HeadingLayout)>,
}

impl ModalFrame {
    pub(crate) fn new(title: String, icon: Option<IconId>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            title,
            icon,
            geometry: RefCell::new((RectF::zero(), HeadingLayout::default())),
        }
    }
}

impl WidgetDowncast for ModalFrame {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Widget for ModalFrame {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        // NOTE: The closed recipe installs the complete single body before layout can run.
        let [body] = children else {
            panic!("HAL-408: modal frame requires its one installed body")
        };
        let width = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            CARD_WIDTH + 2.0 * VIEWPORT_MARGIN
        };
        let metrics = CardMetrics::for_viewport(width);
        let heading = measure_heading(cx.text_engine, &self.title, cx.theme.typography.font_size + 3.0, metrics.content_width, self.icon.is_some());
        let remaining = (constraints.max_height - 2.0 * VIEWPORT_MARGIN - 2.0 * metrics.padding - heading.height - CONTENT_GAP).max(0.0);
        let body_size = cx.layout_child(*body, Constraints::new(metrics.content_width, metrics.content_width, 0.0, remaining));

        let card_height = 2.0 * metrics.padding + heading.height + CONTENT_GAP + body_size.height;
        let height = if constraints.max_height.is_finite() {
            constraints.max_height
        } else {
            card_height + 2.0 * VIEWPORT_MARGIN
        };
        let viewport = constraints.constrain(Size::new(width, height));
        let card = RectF::new((viewport.width - metrics.width) * 0.5, ((viewport.height - card_height) * 0.5).max(0.0), metrics.width, card_height);
        cx.set_child_rect(
            *body,
            RectF::new(card.x + metrics.padding, card.y + metrics.padding + heading.height + CONTENT_GAP, metrics.content_width, body_size.height),
        );
        *self.geometry.borrow_mut() = (card, heading);
        LayoutResult::fit(viewport)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let geometry = self.geometry.borrow();
        paint_chrome(cx, rect, geometry.0.translate(rect.x, rect.y), &geometry.1, self.icon, false, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            composition::{modal_frame, mount, widget},
            scene::SceneNode,
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::{label::Label, screen_host::ScreenHost},
    };

    #[test]
    fn shared_frame_uses_real_narrow_layout_and_strict_chrome_layers_in_current_theme() {
        for (width, theme) in [(320.0, Theme::light()), (390.0, Theme::dark())] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
            let body = mount(&mut tree, root, modal_frame("New task", widget(Label::new("Actual body")).capture()).with_header_icon(IconId::PLUS)).unwrap();
            let body_node = tree.resolve_widget(&body).unwrap();
            let host = tree.parent(body_node).unwrap();
            let owner = tree.widget_id_for_node(host).unwrap();
            let mut harness = RetainedSceneTestHarness::new();
            let mut text = FontManagerTextEngine::new();
            let icons = crate::core::icons::builtin_registry();
            let constraints = Constraints::tight(Size::new(width, 600.0));
            assert!(harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons).scene_built);

            let frame = tree.node(host).unwrap().widget().as_any().downcast_ref::<ModalFrame>().unwrap();
            let card = frame.geometry.borrow().0;
            let content = tree.get_absolute_paint_rect(body_node).unwrap();
            assert!(card.x >= VIEWPORT_MARGIN && card.right() <= width - VIEWPORT_MARGIN);
            assert_eq!(card.width, (width - 2.0 * VIEWPORT_MARGIN).min(CARD_WIDTH));
            assert!(content.x >= card.x + CARD_PADDING && content.right() <= card.right() - CARD_PADDING + 0.001);
            assert!(content.y >= card.y + CARD_PADDING + HEADING_HEIGHT + CONTENT_GAP);
            assert!(content.bottom() <= card.bottom() - CARD_PADDING + 0.001);

            let nodes = harness.local_fragment(owner).unwrap();
            assert!(
                nodes
                    .iter()
                    .any(|n| matches!(n, SceneNode::Rect(r) if r.z_index == 0 && r.rect.width == width && r.color.a == 0.30))
            );
            assert!(nodes.iter().any(|n| matches!(n, SceneNode::Shadow(s) if s.z_index == 1)));
            assert!(
                nodes
                    .iter()
                    .any(|n| matches!(n, SceneNode::GradientRect(r) if r.z_index == 2 && r.radius == CARD_RADIUS
                    && r.gradient.kind == GradientKind::Linear && r.gradient.p0 == (0.0, 0.0) && r.gradient.p1 == (0.0, 1.0)
                    && r.gradient.stops == [ColorStop { offset: 0.0, color: theme.colors.surfaces.level2.with_alpha(1.0).lerp(theme.colors.surfaces.level3.with_alpha(1.0), 0.15) },
                        ColorStop { offset: 1.0, color: theme.colors.surfaces.level2.with_alpha(1.0) }]))
            );
            assert!(
                nodes
                    .iter()
                    .any(|n| matches!(n, SceneNode::BorderRect(r) if r.z_index == 3 && r.radius == CARD_RADIUS))
            );
            assert!(
                nodes
                    .iter()
                    .any(|n| matches!(n, SceneNode::BorderRect(r) if r.z_index == 4 && r.rect.width < card.width && r.radius < CARD_RADIUS))
            );
            assert!(!nodes.iter().any(|n| matches!(n, SceneNode::RoundedRect(_))), "the heading has no decorative badge");
            assert!(nodes.iter().any(|n| matches!(n, SceneNode::Path(r) if r.z_index == 5)));
            assert!(
                nodes
                    .iter()
                    .any(|n| matches!(n, SceneNode::Text(t) if t.z_index == 6 && t.text == "New task" && t.font_size == theme.typography.font_size + 3.0))
            );

            let original_node = body_node;
            tree.update_widget(&body, |label, effects| {
                label.set_text("Retained update");
                effects.invalidate_layout();
            })
            .unwrap();
            assert!(harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons).scene_built);
            assert_eq!(tree.resolve_widget(&body), Ok(original_node));
            assert_eq!(tree.parent(original_node), Some(host));
            let quiet = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
            assert!(!quiet.scene_built && !quiet.needs_next_frame);
        }
    }

    #[test]
    fn shared_wrapping_keeps_graphemes_and_bounds_overlong_tokens() {
        let mut text = FontManagerTextEngine::new();
        let value = "e\u{301}".repeat(40);
        let lines = wrap_text(&mut text, &value, 14.0, 70.0);
        assert!(lines.len() > 1);
        assert_eq!(lines.concat(), value);
        for line in &lines {
            assert!(!line.starts_with('\u{301}'));
            assert!(text.measure(line, 14.0).0 <= 70.0);
        }
    }

    #[test]
    fn unknown_header_icon_emits_no_decorative_tile_or_icon() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let body = mount(&mut tree, root, modal_frame("Unknown icon", widget(Label::new("Body")).capture()).with_header_icon(IconId(u32::MAX))).unwrap();
        let host = tree.parent(tree.resolve_widget(&body).unwrap()).unwrap();
        let mut text = FontManagerTextEngine::new();
        let mut harness = RetainedSceneTestHarness::new();
        harness.frame(&mut tree, root, Constraints::tight(Size::new(390.0, 600.0)), &Theme::light(), &mut text, &crate::core::icons::builtin_registry());
        let nodes = harness.local_fragment(tree.widget_id_for_node(host).unwrap()).unwrap();
        assert!(!nodes.iter().any(|n| matches!(n, SceneNode::RoundedRect(r) if r.z_index == 4)));
        assert!(!nodes.iter().any(|n| matches!(n, SceneNode::Path(r) if r.z_index == 5)));
        assert!(nodes.iter().any(|n| matches!(n, SceneNode::Text(t) if t.z_index == 6)));
    }
}
