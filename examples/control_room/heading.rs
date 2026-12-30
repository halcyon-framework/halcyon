//! Measured content for the ordinary sheet-chooser Button.

use super::model::Page;
use halcyon::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paragraph::TextStyle,
        theme::Theme,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    platform::font_manager::FontWeight,
    utils::id::WidgetInternalId,
    widgets::label::{Label, LabelColorRole},
};

pub(super) struct Caption {
    id:       WidgetInternalId,
    number:   Label,
    title:    Label,
    measured: [Size; 2],
}

/// Text positions stay fixed while the real trigger reserves room for its cue.
pub(super) const TRIGGER_INSET_X: f32 = 5.0;
pub(super) const DESCRIPTOR_GAP: f32 = 14.0;

/// A full-allocation caption keeps its trailing glyph inside the ordinary clip.
pub(super) struct PaletteCaption {
    id:       WidgetInternalId,
    label:    Label,
    measured: Size,
}

impl PaletteCaption {
    pub fn new() -> Self {
        Self {
            id:       WidgetInternalId::new(),
            label:    Label::new("Halcyon · critical-systems concept")
                .with_size(12.0)
                .with_color_role(LabelColorRole::Secondary),
            measured: Size::zero(),
        }
    }

    pub fn set_dark(&mut self, dark: bool) -> bool {
        let text = if dark {
            "Halcyon · critical-systems concept"
        } else {
            "Halcyon · critical-systems concept · Light"
        };
        if self.label.text == text {
            return false;
        }

        self.label.set_text(text);
        true
    }
}

impl WidgetDowncast for PaletteCaption {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for PaletteCaption {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn theme_change_requires_layout(&self, before: &Theme, after: &Theme) -> bool {
        self.label.theme_change_requires_layout(before, after)
    }
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        self.measured = self
            .label
            .layout(cx, Constraints::new(0.0, (constraints.max_width - 7.0).max(0.0), 0.0, constraints.max_height), &[])
            .size;
        LayoutResult::fit(constraints.constrain(Size::new(constraints.max_width, self.measured.height)))
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        self.label.paint(
            cx,
            RectF::new(rect.right() - 7.0 - self.measured.width, rect.center().y - self.measured.height * 0.5, self.measured.width + 7.0, self.measured.height),
            &[],
        );
    }
}

impl Caption {
    pub fn new(page: Page) -> Self {
        Self {
            id:       WidgetInternalId::new(),
            number:   Label::new(format!("{:02}", page.number()))
                .with_size(13.0)
                .with_color_role(LabelColorRole::Secondary),
            title:    Label::new(page.title())
                .with_typography(TextStyle::default().with_size(15.0).with_weight(FontWeight::SemiBold))
                .expect("finite sheet heading typography"),
            measured: [Size::zero(); 2],
        }
    }

    fn label_rects(&self, rect: RectF) -> [RectF; 2] {
        std::array::from_fn(|index| {
            let size = self.measured[index];
            RectF::new(rect.x + TRIGGER_INSET_X + index as f32 * 30.0, rect.center().y - size.height * 0.5, size.width, size.height)
        })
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

    fn theme_change_requires_layout(&self, before: &Theme, after: &Theme) -> bool {
        self.number.theme_change_requires_layout(before, after) || self.title.theme_change_requires_layout(before, after)
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        self.measured[0] = self.number.layout(cx, Constraints::new(0.0, 30.0, 0.0, 40.0), &[]).size;
        self.measured[1] = self
            .title
            .layout(cx, Constraints::new(0.0, (constraints.max_width - 30.0 - TRIGGER_INSET_X * 2.0).max(0.0), 0.0, 40.0), &[])
            .size;
        LayoutResult::fit(
            constraints.constrain(Size::new(30.0 + self.measured[1].width + TRIGGER_INSET_X * 2.0, self.measured[0].height.max(self.measured[1].height))),
        )
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        for (label, bounds) in [&self.number, &self.title].into_iter().zip(self.label_rects(rect)) {
            label.paint(cx, bounds, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Header;
    use halcyon::{
        core::{
            app::{EngineTicker, compute_absolute_positions, layout_tree},
            appearance::ToolbarButtonTone,
            composition::{button, mount, widget},
            layout::Padding,
            math::Point,
            rect_authority::LayoutAuthorityGuard,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::button::Button,
    };

    #[test]
    fn control_room_concluding_heading_measures_title_and_preserves_complete_palette_caption() {
        let mut ticker = EngineTicker::new(web_time::Instant::now());
        let mut text = FontManagerTextEngine::new();
        for page in [Page::Anatomy, Page::Rows, Page::Forms, Page::Console, Page::Density] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Header { id: WidgetInternalId::new() }), None, 0);
            let title = mount(&mut tree, root, button(widget(Caption::new(page)).capture())).unwrap();
            let descriptor = mount(&mut tree, root, widget(Label::new(page.descriptor()).with_size(12.0)).capture()).unwrap();
            let palette = mount(&mut tree, root, button(widget(PaletteCaption::new()).capture())).unwrap();
            for content in [tree.resolve_widget(&title).unwrap(), tree.resolve_widget(&palette).unwrap()] {
                let owner = tree.widget_handle::<Button>(tree.parent(content).unwrap()).unwrap();
                tree.update_widget(&owner, |button, effects| {
                    button.padding = Some(Padding::all(0.0));
                    button.set_toolbar_chrome(ToolbarButtonTone::Neutral, None);
                    effects.invalidate_layout();
                })
                .unwrap();
            }

            let mut previous = None;
            for theme in [Theme::dark(), Theme::light(), Theme::dark()] {
                tree.update_widget(&palette, |caption, effects| {
                    if caption.set_dark(theme.is_dark()) {
                        effects.invalidate_layout();
                    }
                })
                .unwrap();
                ticker.begin_frame();
                {
                    let _layout = LayoutAuthorityGuard::enter();
                    layout_tree(&mut tree, root, Constraints::tight(Size::new(1920.0, 40.0)), &theme, &mut text, None);
                    compute_absolute_positions(&mut tree, root, Point::zero());
                }

                let title_node = tree.resolve_widget(&title).unwrap();
                let button_node = tree.parent(title_node).unwrap();
                let title_rect = tree.get_rect(button_node).unwrap();
                assert_eq!((title_rect.x, title_rect.y, title_rect.height), (11.0, 0.0, 40.0));
                let xy = tree.get_absolute_xy(title_node).unwrap();
                let rect = tree.get_rect(title_node).unwrap();
                let glyphs = tree
                    .read_widget(&title, |caption| caption.label_rects(RectF::new(xy.x, xy.y, rect.width, rect.height)))
                    .unwrap();
                assert_eq!((glyphs[0].x, glyphs[1].x), (16.0, 46.0));
                assert!(glyphs[0].x >= title_rect.x + 5.0);
                assert!(glyphs[1].right() <= title_rect.right() - 5.0, "both runs clear the ordinary inset focus frame");
                let measured = tree.read_widget(&title, |caption| caption.measured[1]).unwrap();
                let descriptor_node = tree.resolve_widget(&descriptor).unwrap();
                let descriptor_rect = tree.get_rect(descriptor_node).unwrap();
                assert_eq!(descriptor_rect.x, 46.0 + measured.width + 14.0);
                assert_eq!(descriptor_rect.center().y, 20.0);
                let metrics = (title_rect.width, descriptor_rect.x);
                if let Some(previous) = previous {
                    assert_eq!(metrics, previous, "a palette swap keeps the measured heading");
                }

                previous = Some(metrics);

                let palette_node = tree.resolve_widget(&palette).unwrap();
                let palette_xy = tree.get_absolute_xy(palette_node).unwrap();
                let palette_rect = tree.get_rect(palette_node).unwrap();
                tree.read_widget(&palette, |caption| {
                    assert_eq!(caption.label.text.ends_with(" · Light"), !theme.is_dark());
                    assert!(caption.measured.width > 0.0 && caption.measured.width + 7.0 <= palette_rect.width);
                    assert_eq!(palette_xy.x + palette_rect.width - 7.0, 1904.0);
                })
                .unwrap();
            }
        }
    }
}
