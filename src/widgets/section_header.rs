// SPEC-HAL-214: SectionHeader Primitive
// Visual label for grouped content. Descriptive only — not operative.
// Read-only selection only; no children, no hierarchy, no navigation.
// HAL-214 stock Dark: the primary caption carries its own trailing rule.
// INV-E3: Primary text emphasized by case/role, secondary regular.

use crate::{
    core::{
        event::{Event, EventPhase},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        text_selection::TextSelectionPolicy,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
    widgets::{auxiliary_text::AuxiliaryText, text_block::TextBlock},
};

/// Theme-owned visual emphasis for a descriptive section label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionHeaderEmphasis {
    /// Primary section marker with uppercase display and current section ink.
    #[default]
    Primary,
    /// Dense subsection marker: caller-authored case and secondary color.
    Subtle,
}

/// Visual section label. Owns primary text and optional secondary text directly.
/// Stock Dark adds a rule beside a primary caption when the line has room.
/// The header does not allocate child controls.
pub struct SectionHeader {
    id:              WidgetInternalId,
    primary_text:    String,
    primary_block:   TextBlock,
    secondary_block: Option<AuxiliaryText>,
    primary_size:    Size,
    primary_rule:    Option<(f32, f32)>,
    secondary_y:     f32,
    emphasis:        SectionHeaderEmphasis,
}

impl SectionHeader {
    pub fn new(primary: impl Into<String>) -> Self {
        let primary = primary.into();
        Self {
            id:              WidgetInternalId::new(),
            primary_block:   TextBlock::new(primary.to_ascii_uppercase()).with_selection_policy(TextSelectionPolicy::Enabled),
            primary_text:    primary,
            secondary_block: None,
            primary_size:    Size::zero(),
            primary_rule:    None,
            secondary_y:     0.0,
            emphasis:        SectionHeaderEmphasis::Primary,
        }
    }

    /// Select the visual emphasis for this descriptive header.
    pub fn with_emphasis(mut self, emphasis: SectionHeaderEmphasis) -> Self {
        self.emphasis = emphasis;
        let displayed = match emphasis {
            SectionHeaderEmphasis::Primary => self.primary_text.to_ascii_uppercase(),
            SectionHeaderEmphasis::Subtle => self.primary_text.clone(),
        };
        self.primary_block = TextBlock::new(displayed).with_selection_policy(TextSelectionPolicy::Enabled);
        self
    }

    /// Read the configured visual emphasis.
    pub fn emphasis(&self) -> SectionHeaderEmphasis {
        self.emphasis
    }

    pub fn with_secondary(mut self, secondary: impl Into<String>) -> Self {
        self.secondary_block = Some(AuxiliaryText::new(secondary.into()));
        self
    }

    /// INV-E3: Primary text font size — compact hierarchy marker.
    fn primary_font_size(base: f32) -> f32 {
        (base - 1.0).max(10.0).round()
    }

    #[cfg(test)]
    pub(crate) fn test_primary_text(&self) -> &str {
        self.primary_block.text()
    }

    #[cfg(test)]
    pub(crate) fn test_resolved_primary_font_size(&self, base: f32) -> f32 {
        Self::primary_font_size(base)
    }

    /// Gap between primary and secondary text — theme-proportional.
    fn text_gap(line_height: f32) -> f32 {
        (line_height * 0.2).round()
    }

    fn shifted_event(event: &Event, y_offset: f32) -> Event {
        match event {
            Event::Pointer(pe) => {
                let mut pe = pe.clone();
                pe.local_pos.1 -= y_offset;
                Event::Pointer(pe)
            }
            _ => event.clone(),
        }
    }
}

impl WidgetDowncast for SectionHeader {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{app::RetainedSceneTestHarness, icons::builtin_registry, scene::SceneNode, theme::Theme, widget_tree::WidgetTree},
        platform::font_manager_text_engine::FontManagerTextEngine,
    };

    #[test]
    fn desktop_chrome_section_rule_follows_the_real_caption_and_width() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(SectionHeader::new("Station status")), None, 0);
        let handle = tree.widget_handle::<SectionHeader>(root).unwrap();
        let owner = tree.widget_id_for_node(root).unwrap();
        let mut harness = RetainedSceneTestHarness::new();
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let theme = Theme::dark();
        let icons = builtin_registry();

        harness.frame(&mut tree, root, Constraints::new(0.0, 200.0, 0.0, 200.0), &theme, &mut text, &icons);
        assert_eq!(tree.get_rect(root).unwrap().height, 18.0);
        let (rule_x, _) = tree.read_widget(&handle, |header| header.primary_rule.unwrap()).unwrap();
        let fragment = harness.local_fragment(owner).unwrap();
        assert!(
            fragment
                .iter()
                .any(|node| matches!(node, SceneNode::Rect(rule) if (rule.rect.x - rule_x).abs() <= 0.5
            && rule.rect.right() == 200.0 && rule.rect.height == 1.0 && rule.color == theme.colors.borders.default.into()))
        );
        assert_eq!(tree.read_widget(&handle, |header| header.primary_text.clone()).unwrap(), "Station status");

        harness.frame(&mut tree, root, Constraints::new(0.0, 26.0, 0.0, 200.0), &theme, &mut text, &icons);
        assert!(tree.get_rect(root).unwrap().height > 18.0);
        assert!(tree.read_widget(&handle, |header| header.primary_rule).unwrap().is_none());
        tree.mark_subtree_dirty(root);
        harness.frame(&mut tree, root, Constraints::new(0.0, 200.0, 0.0, 200.0), &Theme::light(), &mut text, &icons);
        assert!(tree.read_widget(&handle, |header| header.primary_rule).unwrap().is_none());
        assert_eq!(tree.resolve_widget(&handle), Ok(root));
    }
}

impl Widget for SectionHeader {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let desktop = cx.theme.is_dark();
        let primary_font_size = if cx.theme.stock_dark_body_size() {
            11.0
        } else {
            Self::primary_font_size(cx.theme.typography.font_size)
        };
        let stock_font = desktop.then(|| cx.theme.desktop_section_font(primary_font_size));
        self.primary_block.set_font_size(primary_font_size);
        self.primary_block.set_section_caption(stock_font);
        let primary_color = match self.emphasis {
            SectionHeaderEmphasis::Primary if desktop => cx.theme.desktop_section_ink(),
            SectionHeaderEmphasis::Primary => cx.theme.colors.typography.primary,
            SectionHeaderEmphasis::Subtle => cx.theme.colors.typography.secondary,
        };
        self.primary_block.set_color(Some(primary_color));
        self.primary_block.set_selection_policy(TextSelectionPolicy::Enabled);

        let primary_result = self.primary_block.layout(cx, constraints, &[]);
        self.primary_size = primary_result.size;

        let mut width = self.primary_size.width;
        let rule = desktop && self.emphasis == SectionHeaderEmphasis::Primary;
        let mut height = if rule { self.primary_size.height.max(18.0) } else { self.primary_size.height };
        self.primary_rule = if rule && !self.primary_text.is_empty() {
            self.primary_block.single_line_size().map(|line| (line.width + 8.0, height * 0.5))
        } else {
            None
        };
        self.secondary_y = height;

        if let Some(ref mut secondary) = self.secondary_block {
            let gap = Self::text_gap(self.primary_size.height);
            self.secondary_y = height + gap;
            let secondary_max_h = (constraints.max_height - self.secondary_y).max(0.0);
            let secondary_result = secondary.layout(cx, Constraints::new(constraints.min_width, constraints.max_width, 0.0, secondary_max_h), &[]);
            width = width.max(secondary_result.size.width);
            height = self.secondary_y + secondary_result.size.height;
        }

        LayoutResult::fit(Size::new(width.clamp(constraints.min_width, constraints.max_width), height.clamp(constraints.min_height, constraints.max_height)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if cx.theme.is_dark() {
            let caption = RectF::new(rect.x, rect.y, rect.width, self.primary_size.height.min(rect.height));
            cx.scene.begin_clip(caption, None);
        }
        self.primary_block
            .paint(cx, RectF::new(rect.x, rect.y, rect.width, self.primary_size.height), &[]);
        if cx.theme.is_dark() {
            cx.scene.end_clip();
        }

        if let Some((x, center)) = self.primary_rule {
            let rule = snap_to_physical(1.0, cx.scale_factor).max(cx.one_px()).min(rect.height);
            let left = snap_to_physical(rect.x + x, cx.scale_factor);
            let right = snap_to_physical(rect.right(), cx.scale_factor);
            if right > left && center <= rect.height && rule > 0.0 {
                let y = snap_to_physical(rect.y + center - rule * 0.5, cx.scale_factor);
                cx.scene
                    .push_rect(RectF::new(left, y.min(rect.bottom() - rule), right - left, rule), cx.theme.colors.borders.default, 0, None);
            }
        }

        if let Some(ref secondary) = self.secondary_block {
            secondary.paint(cx, RectF::new(rect.x, rect.y + self.secondary_y, rect.width, (rect.height - self.secondary_y).max(0.0)), &[]);
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if let Event::Pointer(pe) = event {
            if pe.local_pos.1 >= self.secondary_y {
                if let Some(ref mut secondary) = self.secondary_block {
                    let shifted = Self::shifted_event(event, self.secondary_y);
                    return secondary.handle_event(cx, &shifted, phase);
                }
            }
            return self.primary_block.handle_event(cx, event, phase);
        }

        if self.primary_block.handle_event(cx, event, phase) {
            return true;
        }
        if let Some(ref mut secondary) = self.secondary_block {
            return secondary.handle_event(cx, event, phase);
        }
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn focusable(&self) -> bool {
        true
    }

    fn capture_eligible(&self) -> bool {
        true
    }

    fn on_capture_leave(&mut self, cx: &mut EventContext) {
        self.primary_block.on_capture_leave(cx);
        if let Some(ref mut secondary) = self.secondary_block {
            secondary.on_capture_leave(cx);
        }
    }

    fn debug_type_name(&self) -> &'static str {
        "SectionHeader"
    }
}
