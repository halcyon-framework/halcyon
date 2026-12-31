//! Crate-private shared card/layout owner for HAL137 section M and HAL408 section14.
//!
//! The closed composition installs one ordinary body subtree. This widget measures
//! and decorates it; mounting the frame does not open a modal. Screen/engine owners
//! retain actions, input, dismissal, Focus/Capture and central restoration.

use std::{any::Any, cell::RefCell};

mod inline;

use crate::{
    core::{
        icon::IconId,
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::{Color, ShadowMode},
        text_engine::{TextEngine, UiText},
        theme::Theme,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    platform::font_manager::DesktopFont,
    utils::id::WidgetInternalId,
};

// HAL-137 M.3: scoped modal geometry, independent of global Theme defaults.
/// Maximum ordinary card width in logical units under the scoped modal recipe.
pub(crate) const CARD_WIDTH: f32 = 360.0;

/// Logical margin reserved on each viewport edge when deriving card width.
pub(crate) const VIEWPORT_MARGIN: f32 = 16.0;

/// Normal logical inner padding, reduced for narrow supplied widths.
pub(crate) const CARD_PADDING: f32 = 16.0;

/// Scoped modal card corner radius in logical units.
pub(crate) const CARD_RADIUS: f32 = 0.0;

/// Logical heading-to-content gap used by the shared card owners.
pub(crate) const CONTENT_GAP: f32 = 12.0;

/// Dialog's logical body-to-action-row gap when a footer is present.
pub(crate) const FOOTER_GAP: f32 = 16.0;

/// Logical size of the optional bare heading icon.
const ICON_SIZE: f32 = 20.0;

/// Logical gap reserved between a configured icon and heading text.
const ICON_GAP: f32 = 10.0;

/// Minimum logical heading height when an icon is configured.
const HEADING_HEIGHT: f32 = 24.0;
const DESKTOP_HEADING_HEIGHT: f32 = 30.0;
pub(crate) const DESKTOP_CHROME_INSET: f32 = 12.0;

/// Shared card width, derived padding and usable content width; no input or modal lifetime owner.
pub(crate) struct CardMetrics {
    /// Supplied logical card width, retained by for_width without independent validation.
    pub width: f32,

    /// Normal inner padding limited to half the supplied width.
    pub padding: f32,

    /// Nonnegative derived width after subtracting both padding edges.
    pub content_width: f32,
}

impl CardMetrics {
    /// Derives a card width after both viewport margins, clamped to 0 through CARD_WIDTH.
    /// This is geometry calculation only; it performs no placement or modal construction.
    pub fn for_viewport(width: f32) -> Self {
        Self::for_width((width - 2.0 * VIEWPORT_MARGIN).clamp(0.0, CARD_WIDTH))
    }

    /// Retains the supplied width and derives padding/content width using the existing formulas.
    /// It does not independently validate finiteness or impose the viewport width cap.
    pub fn for_width(width: f32) -> Self {
        let padding = CARD_PADDING.min(width * 0.5);
        Self {
            width,
            padding,
            content_width: (width - 2.0 * padding).max(0.0),
        }
    }

    pub(crate) fn chrome_inset(&self, _theme: &Theme) -> f32 {
        DESKTOP_CHROME_INSET.min(self.width * 0.5)
    }

    pub(crate) fn heading_top(&self, _theme: &Theme) -> f32 {
        0.0
    }
}

/// Layout-published wrapped heading text and its reserved icon/text geometry.
#[derive(Default)]
pub(crate) struct HeadingLayout {
    /// Owned wrapped heading lines, read in order by Paint.
    pub lines: Vec<String>,

    /// Measured logical line height from the current TextEngine.
    pub line_height: f32,

    /// Wrapped text height with the configured icon's minimum heading height.
    pub height: f32,

    /// Reserved leading text offset for a configured icon, even if its registry definition is absent.
    pub text_offset: f32,

    /// Actual header text/icon clip after any real action reservation.
    pub clip_width: f32,
}

pub(crate) fn heading_font(theme: &Theme) -> UiText {
    let increment = 2.0;
    theme.ui_text(theme.typography.font_size + increment, DesktopFont::SemiBold)
}

/// Wraps the heading beside any configured icon reservation and measures its height.
/// Icon presence is configuration, not a registry lookup; missing definitions do not remove that reservation.
pub(crate) fn measure_heading(engine: &mut dyn TextEngine, theme: &Theme, title: &str, metrics: &CardMetrics, has_icon: bool) -> HeadingLayout {
    let width = (metrics.width - 2.0 * metrics.chrome_inset(theme)).max(0.0);
    measure_heading_in_width(engine, theme, title, width, has_icon)
}

fn measure_heading_in_width(engine: &mut dyn TextEngine, theme: &Theme, title: &str, width: f32, has_icon: bool) -> HeadingLayout {
    let font = heading_font(theme);
    let text_offset = if has_icon { (ICON_SIZE + ICON_GAP).min(width) } else { 0.0 };
    let lines = font.wrap(engine, title, (width - text_offset).max(0.0));
    let line_height = font.measure(engine, "Ag").1;
    let content_height = (lines.len() as f32 * line_height).max(if has_icon { HEADING_HEIGHT } else { 0.0 });
    let height = (content_height + 6.0).max(DESKTOP_HEADING_HEIGHT);

    HeadingLayout {
        lines,
        line_height,
        height,
        text_offset,
        clip_width: width,
    }
}

/// Paints current Theme scrim/card/shadow/borders/icon/heading at base through base+6.
/// Uses supplied measured geometry only; no actions, modal lifetime or input ownership is acquired.
pub(crate) fn paint_chrome(cx: &mut PaintContext, viewport: RectF, card: RectF, heading: &HeadingLayout, icon: Option<IconId>, destructive: bool, base: u32) {
    cx.scene.push_rect(viewport, Color::BLACK.with_alpha(0.30), base, None);
    paint_frame_chrome(cx, card, heading, icon, destructive, base);
}

fn paint_frame_chrome(cx: &mut PaintContext, card: RectF, heading: &HeadingLayout, icon: Option<IconId>, destructive: bool, base: u32) {
    let metrics = CardMetrics::for_width(card.width);
    let radius = CARD_RADIUS;
    let heading_top = card.y + metrics.heading_top(cx.theme);
    let heading_inset = metrics.chrome_inset(cx.theme);

    let elevation = cx.theme.shadows.elevation[2];
    for (offset, blur, alpha) in [
        (elevation.near_offset_y, elevation.near_blur, elevation.near_alpha),
        (elevation.far_offset_y, elevation.far_blur, elevation.far_alpha),
    ] {
        cx.scene
            .push_shadow(card, radius, ShadowMode::Drop, (0.0, offset), 0.0, blur, Color::BLACK.with_alpha(alpha), base + 1, None);
    }

    let border_width = cx.one_px();
    {
        // HAL-137 M.8. The band and seam stay inside the strong perimeter.
        let fill = cx.theme.colors.surfaces.level1.with_alpha(1.0);
        cx.scene.push_rect(card, fill, base + 2, None);
        let inner = card.expand(-border_width);
        let band_height = (heading.height - border_width).min(inner.height);
        if inner.width > 0.0 && band_height > 0.0 {
            let band = RectF::new(inner.x, inner.y, inner.width, band_height);
            cx.scene.push_rect(band, cx.theme.colors.surfaces.level2, base + 3, None);
            let seam = border_width.min(band.height);
            cx.scene
                .push_rect(RectF::new(band.x, band.bottom() - seam, band.width, seam), cx.theme.colors.borders.default, base + 4, None);
        }
        cx.scene.push_border_rect(card, cx.theme.colors.borders.strong, border_width, base + 4, None);
    }

    {
        let title_clip = RectF::new(
            card.x + heading_inset,
            heading_top,
            heading.clip_width.min((card.width - 2.0 * heading_inset).max(0.0)),
            heading.height.min(card.height),
        );
        cx.scene.begin_clip(title_clip, None);
    }

    if let Some(definition) = icon.and_then(|id| cx.icon_registry.get_for_size(id, ICON_SIZE)) {
        let color = if destructive { cx.theme.colors.semantic.error } else { cx.theme.colors.typography.secondary };
        cx.scene
            .push_icon(definition, card.x + heading_inset, heading_top + (heading.height - ICON_SIZE) * 0.5, ICON_SIZE, color, base + 5);
    }

    let font = heading_font(cx.theme);
    let title_height = heading.lines.len() as f32 * heading.line_height;

    for (i, line) in heading.lines.iter().enumerate() {
        let run = font.shape(cx.text_engine, line);
        cx.text_engine.draw(
            &run,
            card.x + heading_inset + heading.text_offset,
            heading_top + (heading.height - title_height) * 0.5 + i as f32 * heading.line_height,
            cx.theme.colors.typography.primary,
            base + 6,
            cx.scene,
        );
    }
    {
        cx.scene.end_clip();
    }
}

/// Private one-body layout/decorating widget installed by the closed ordinary modal-frame recipe.
/// The recipe retains installation, output and failure cleanup; this value opens no modal.
pub(crate) struct ModalFrame {
    /// Stable retained identity for this private frame.
    id: WidgetInternalId,

    /// Owned heading text measured by the shared heading helper.
    title: String,

    /// Optional registry identity whose configuration reserves heading space.
    icon: Option<IconId>,

    /// Latest layout-published local card rectangle and measured heading.
    geometry: RefCell<(RectF, HeadingLayout)>,

    inline_action: Option<bool>,
}

impl ModalFrame {
    /// Creates a private frame with empty layout geometry and the supplied title/icon.
    /// The closed recipe must install its sole body before Layout runs.
    pub(crate) fn new(title: String, icon: Option<IconId>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            title,
            icon,
            geometry: RefCell::new((RectF::zero(), HeadingLayout::default())),
            inline_action: None,
        }
    }

    pub(crate) fn inline(title: String, icon: Option<IconId>, action: bool) -> Self {
        let mut frame = Self::new(title, icon);
        frame.inline_action = Some(action);
        frame
    }
}

impl WidgetDowncast for ModalFrame {
    /// Exposes this private frame for immutable concrete-type inspection.
    fn as_any(&self) -> &dyn Any {
        self
    }

    /// Exposes this private frame for a scoped mutable downcast.
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Widget for ModalFrame {
    fn hit_testable(&self) -> bool {
        self.inline_action.is_none()
    }
    /// Returns the private frame's stable internal identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Checks the closed one-child invariant, measures that real body and centers the shared card.
    /// Publishes child placement and cached heading/card geometry without changing topology.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        if let Some(action) = self.inline_action {
            return self.layout_inline(cx, constraints, children, action);
        }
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
        let heading = measure_heading(cx.text_engine, cx.theme, &self.title, &metrics, self.icon.is_some());
        let body_top = metrics.heading_top(cx.theme) + heading.height + CONTENT_GAP;
        let remaining = (constraints.max_height - 2.0 * VIEWPORT_MARGIN - body_top - metrics.padding).max(0.0);

        let body_size = cx.layout_child(*body, Constraints::new(metrics.content_width, metrics.content_width, 0.0, remaining));

        let card_height = body_top + body_size.height + metrics.padding;
        let height = if constraints.max_height.is_finite() {
            constraints.max_height
        } else {
            card_height + 2.0 * VIEWPORT_MARGIN
        };
        let viewport = constraints.constrain(Size::new(width, height));
        let card = RectF::new((viewport.width - metrics.width) * 0.5, ((viewport.height - card_height) * 0.5).max(0.0), metrics.width, card_height);

        cx.set_child_rect(*body, RectF::new(card.x + metrics.padding, card.y + body_top, metrics.content_width, body_size.height));

        *self.geometry.borrow_mut() = (card, heading);

        LayoutResult::fit(viewport)
    }

    /// Paints shared chrome from cached layout geometry; the real body keeps its Main16 composition.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let geometry = self.geometry.borrow();
        if self.inline_action.is_some() {
            if rect.width > 0.0 && rect.height > 0.0 {
                paint_frame_chrome(cx, geometry.0.translate(rect.x, rect.y), &geometry.1, self.icon, false, 0);
            }
        } else {
            paint_chrome(cx, rect, geometry.0.translate(rect.x, rect.y), &geometry.1, self.icon, false, 0);
        }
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
        for (width, theme) in [(320.0, Theme::light()), (390.0, Theme::light()), (320.0, Theme::dark()), (390.0, Theme::dark())] {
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
            let (card, heading_height) = {
                let geometry = frame.geometry.borrow();
                (geometry.0, geometry.1.height)
            };
            let content = tree.get_absolute_paint_rect(body_node).unwrap();
            assert!(card.x >= VIEWPORT_MARGIN && card.right() <= width - VIEWPORT_MARGIN);
            assert_eq!(card.width, (width - 2.0 * VIEWPORT_MARGIN).min(CARD_WIDTH));
            assert!(content.x >= card.x + CARD_PADDING && content.right() <= card.right() - CARD_PADDING + 0.001);
            assert_eq!(content.y, card.y + CardMetrics::for_width(card.width).heading_top(&theme) + heading_height + CONTENT_GAP);
            assert!(content.bottom() <= card.bottom() - CARD_PADDING + 0.001);

            let nodes = harness.local_fragment(owner).unwrap();
            assert!(
                nodes
                    .iter()
                    .any(|n| matches!(n, SceneNode::Rect(r) if r.z_index == 0 && r.rect.width == width && r.color.a == 0.30))
            );
            assert!(nodes.iter().any(|n| matches!(n, SceneNode::Shadow(s) if s.z_index == 1)));
            let heading = {
                assert_eq!(heading_height, 30.0);
                assert!(
                    nodes
                        .iter()
                        .any(|n| matches!(n, SceneNode::Rect(r) if r.z_index == 2 && r.rect == card && r.color == theme.colors.surfaces.level1.into()))
                );
                assert!(
                    nodes
                        .iter()
                        .any(|n| matches!(n, SceneNode::Rect(r) if r.z_index == 3 && r.rect.width == card.width - 2.0 && r.rect.bottom() == card.y + 30.0))
                );
                assert!(
                    nodes
                        .iter()
                        .any(|n| matches!(n, SceneNode::Rect(r) if r.z_index == 4 && r.rect.bottom() == card.y + 30.0))
                );
                assert!(
                    nodes
                        .iter()
                        .any(|n| matches!(n, SceneNode::BorderRect(r) if r.z_index == 4 && r.rect == card && r.radius == 0.0))
                );
                assert!(!nodes.iter().any(|n| matches!(n, SceneNode::GradientRect(_))));
                nodes
                    .iter()
                    .find_map(|node| match node {
                        SceneNode::Clip(clip) => Some(clip.children.as_slice()),
                        _ => None,
                    })
                    .unwrap()
            };
            assert!(!nodes.iter().any(|n| matches!(n, SceneNode::RoundedRect(_))), "the heading has no decorative badge");
            assert!(heading.iter().any(|n| matches!(n, SceneNode::Path(r) if r.z_index == 5)));
            let title_size = theme.typography.font_size + 2.0;
            assert!(
                heading
                    .iter()
                    .any(|n| matches!(n, SceneNode::Text(t) if t.z_index == 6 && t.text == "New task" && t.font_size == title_size))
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
        let lines = UiText::new(14.0, None).wrap(&mut text, &value, 70.0);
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
