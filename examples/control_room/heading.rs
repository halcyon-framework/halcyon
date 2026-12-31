//! Mounted ordinary workspace and pane headings.

use super::{
    commands::{self, Actions, Command},
    model::Page,
};
use halcyon::{
    core::{
        appearance::{FocusCueModality, ToolbarButtonTone},
        composition::{Children, button, flex, mount, widget},
        layout::{Alignment, EdgeInsets, FlexParams, Padding},
        paragraph::TextStyle,
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    platform::font_manager::FontWeight,
    widgets::{
        button::Button,
        flex::{Flex, SurfaceEdge, SurfaceRole, SurfaceTreatment},
        label::{Label, LabelColorRole},
        tooltip_host::TooltipHost,
    },
};

pub(super) const TRIGGER_INSET_X: f32 = 5.0;
pub(super) const DESCRIPTOR_GAP: f32 = 14.0;

pub(super) struct WorkspaceHeading {
    pub trigger:         WidgetHandle<Button>,
    #[cfg(test)]
    pub number:          WidgetHandle<Label>,
    #[cfg(test)]
    pub title:           WidgetHandle<Label>,
    #[cfg(test)]
    pub descriptor:      WidgetHandle<Label>,
    pub palette:         WidgetHandle<Label>,
    #[cfg(test)]
    pub palette_content: WidgetHandle<Flex>,
}

pub(super) fn workspace_column() -> Flex {
    Flex::column().with_align_items(Alignment::Stretch)
}

pub(super) fn workspace_row() -> Flex {
    Flex::row()
        .with_spacing(DESCRIPTOR_GAP - TRIGGER_INSET_X)
        .with_padding(EdgeInsets {
            left:   11.0,
            right:  9.0,
            top:    0.0,
            bottom: 0.0,
        })
        .with_align_items(Alignment::Stretch)
        .with_surface(SurfaceTreatment::new(SurfaceRole::OuterChrome).with_seam(SurfaceEdge::Bottom))
}

pub(super) fn palette_text(dark: bool) -> &'static str {
    if dark {
        "Halcyon · critical-systems concept"
    } else {
        "Halcyon · critical-systems concept · Light"
    }
}

pub(super) fn mount_workspace(tree: &mut WidgetTree, parent: NodeId, page: Page, actions: &Actions) -> WorkspaceHeading {
    let (page_tip, _descriptor, palette_tip) = mount(
        tree,
        parent,
        flex(
            workspace_row(),
            (
                widget(TooltipHost::new("Choose sheet · Ctrl+Shift+1–5"))
                    .with_flex(FlexParams::new(0.0, 1.0, 0.0))
                    .capture(),
                flex(
                    Flex::row().with_align_items(Alignment::Center),
                    (widget(
                        Label::new(page.descriptor())
                            .with_size(12.0)
                            .with_color_role(LabelColorRole::Secondary)
                            .with_omit_if_clipped(true),
                    )
                    .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                    .capture(),),
                )
                .with_flex(FlexParams::new(1.0, 1.0, 1.0)),
                widget(TooltipHost::new("Switch Light / Dark · keep the current sheet and drafts"))
                    .with_flex(FlexParams::new(0.0, 0.0, 0.0))
                    .capture(),
            ),
        )
        .with_flex(FlexParams::fixed(40.0)),
    )
    .expect("ordinary workspace heading");
    let page_parent = tree.resolve_widget(&page_tip).expect("chooser tooltip");
    let (caption, (_number, _title)) = mount(
        tree,
        page_parent,
        button(
            flex(
                Flex::row().without_self_hit().with_align_items(Alignment::Center).with_padding(EdgeInsets {
                    left:   5.0,
                    right:  5.0,
                    top:    0.0,
                    bottom: 0.0,
                }),
                (
                    widget(
                        Label::new(format!("{:02}", page.number()))
                            .with_size(13.0)
                            .with_color_role(LabelColorRole::Secondary),
                    )
                    .with_flex(FlexParams::fixed(30.0))
                    .capture(),
                    widget(
                        Label::new(page.title())
                            .with_typography(TextStyle::default().with_size(15.0).with_weight(FontWeight::SemiBold))
                            .expect("workspace title style"),
                    )
                    .with_flex(FlexParams::new(0.0, 0.0, 0.0))
                    .capture(),
                ),
            )
            .capture(),
        )
        .on_click(commands::click(actions, Command::ChooseSheet)),
    )
    .expect("ordinary sheet chooser");
    let caption_node = tree.resolve_widget(&caption).expect("chooser content");
    let trigger = tree
        .widget_handle::<Button>(tree.parent(caption_node).expect("caption's Button"))
        .expect("sheet chooser");
    quiet_button(tree, &trigger);

    let palette_parent = tree.resolve_widget(&palette_tip).expect("palette tooltip");
    let (palette_content, (palette,)) = mount(
        tree,
        palette_parent,
        button(
            flex(
                Flex::row().without_self_hit().with_align_items(Alignment::Center).with_padding(EdgeInsets {
                    left:   5.0,
                    right:  7.0,
                    top:    0.0,
                    bottom: 0.0,
                }),
                (widget(Label::new(palette_text(true)).with_size(12.0).with_color_role(LabelColorRole::Secondary)).capture(),),
            )
            .capture(),
        )
        .with_focus_cue_modality(FocusCueModality::KeyboardOnly)
        .on_click(commands::click(actions, Command::Palette)),
    )
    .expect("ordinary palette action");
    let content = tree.resolve_widget(&palette_content).expect("palette content");
    let palette_button = tree
        .widget_handle::<Button>(tree.parent(content).expect("palette Button"))
        .expect("palette action");
    quiet_button(tree, &palette_button);
    WorkspaceHeading {
        trigger,
        #[cfg(test)]
        number: _number,
        #[cfg(test)]
        title: _title,
        #[cfg(test)]
        descriptor: _descriptor.0,
        palette,
        #[cfg(test)]
        palette_content,
    }
}

fn quiet_button(tree: &mut WidgetTree, handle: &WidgetHandle<Button>) {
    tree.update_widget(handle, |button, effects| {
        button.padding = Some(Padding::all(0.0));
        button.set_toolbar_chrome(ToolbarButtonTone::Neutral, None);
        effects.invalidate_layout();
    })
    .expect("ordinary heading Button");
}

fn pane_row() -> Flex {
    Flex::row()
        .with_spacing(8.0)
        .with_align_items(Alignment::Center)
        .with_padding(EdgeInsets {
            left:   12.0,
            right:  12.0,
            top:    0.0,
            bottom: 0.0,
        })
        .with_surface(SurfaceTreatment::new(SurfaceRole::PaneHeader).with_seam(SurfaceEdge::Bottom))
}

fn title(text: &str) -> Label {
    Label::new(text).with_panel_heading()
}

pub(super) fn pane_header(tree: &mut WidgetTree, parent: NodeId, text: &str, subtitle: &str) -> WidgetHandle<Label> {
    mount_pane(tree, parent, text, subtitle)
}

pub(super) fn mount_pane(tree: &mut WidgetTree, parent: NodeId, text: &str, subtitle: &str) -> WidgetHandle<Label> {
    let (_title, descriptor) = mount(
        tree,
        parent,
        flex(
            pane_row(),
            (
                widget(title(text)).with_flex(FlexParams::new(0.0, 0.0, 0.0)).capture(),
                widget(
                    Label::new(subtitle)
                        .with_size(12.0)
                        .with_color_role(LabelColorRole::Secondary)
                        .with_omit_if_clipped(true),
                )
                .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                .capture(),
            ),
        )
        .with_flex(FlexParams::fixed(30.0)),
    )
    .expect("ordinary pane heading");
    descriptor
}

pub(super) fn pane_header_with_controls<C: Children>(
    tree: &mut WidgetTree,
    parent: NodeId,
    text: &str,
    subtitle: &str,
    controls: C,
) -> (WidgetHandle<Label>, C::Output) {
    let (_title, descriptor, controls) = mount(
        tree,
        parent,
        flex(
            pane_row(),
            (
                widget(title(text)).with_flex(FlexParams::new(0.0, 0.0, 0.0)).capture(),
                widget(
                    Label::new(subtitle)
                        .with_size(12.0)
                        .with_color_role(LabelColorRole::Secondary)
                        .with_omit_if_clipped(true),
                )
                .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                .capture(),
                flex(Flex::row().with_spacing(5.0).with_align_items(Alignment::Center), controls).with_flex(FlexParams::new(0.0, 0.0, 0.0)),
            ),
        ),
    )
    .expect("ordinary pane heading commands");
    (descriptor, controls)
}

#[cfg(test)]
mod tests {
    use super::*;
    use halcyon::{
        core::{
            app::{EngineTicker, compute_absolute_positions, layout_tree},
            layout::Constraints,
            math::{Point, Size},
            rect_authority::LayoutAuthorityGuard,
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };

    #[test]
    fn control_room_concluding_heading_measures_title_and_preserves_complete_palette_caption() {
        let mut ticker = EngineTicker::new(web_time::Instant::now());
        let mut text = FontManagerTextEngine::new();
        for page in [Page::Anatomy, Page::Rows, Page::Forms, Page::Console, Page::Density] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(workspace_column()), None, 0);
            let actions: Actions = std::rc::Rc::new(|_| {});
            let WorkspaceHeading {
                trigger,
                number,
                title,
                descriptor,
                palette,
                palette_content,
            } = mount_workspace(&mut tree, root, page, &actions);

            let mut previous = None;
            for theme in [Theme::dark(), Theme::light(), Theme::dark()] {
                tree.set_label_text(&palette, palette_text(theme.is_dark())).unwrap();
                ticker.begin_frame();
                {
                    let _layout = LayoutAuthorityGuard::enter();
                    layout_tree(&mut tree, root, Constraints::tight(Size::new(1920.0, 40.0)), &theme, &mut text, None);
                    compute_absolute_positions(&mut tree, root, Point::zero());
                }

                let title_node = tree.resolve_widget(&title).unwrap();
                let button_node = tree.resolve_widget(&trigger).unwrap();
                let title_rect = tree.get_absolute_paint_rect(button_node).unwrap();
                assert_eq!((title_rect.x, title_rect.y, title_rect.height), (11.0, 0.0, 40.0));
                let glyphs = [
                    tree.get_absolute_paint_rect(tree.resolve_widget(&number).unwrap()).unwrap(),
                    tree.get_absolute_paint_rect(title_node).unwrap(),
                ];
                assert_eq!((glyphs[0].x, glyphs[1].x), (16.0, 46.0));
                assert!(glyphs[0].x >= title_rect.x + 5.0);
                assert!(glyphs[1].right() <= title_rect.right() - 5.0, "both runs clear the ordinary inset focus frame");
                let measured = tree.get_rect(title_node).unwrap();
                let descriptor_node = tree.resolve_widget(&descriptor).unwrap();
                let descriptor_rect = tree.get_absolute_paint_rect(descriptor_node).unwrap();
                assert_eq!(descriptor_rect.x, 46.0 + measured.width + 14.0);
                assert_eq!(descriptor_rect.center().y, 20.0);
                let metrics = (title_rect.width, descriptor_rect.x);
                if let Some(previous) = previous {
                    assert_eq!(metrics, previous, "a palette swap keeps the measured heading");
                }

                previous = Some(metrics);

                let palette_node = tree.resolve_widget(&palette_content).unwrap();
                let palette_xy = tree.get_absolute_xy(palette_node).unwrap();
                let palette_rect = tree.get_rect(palette_node).unwrap();
                tree.read_widget(&palette, |caption| {
                    assert_eq!(caption.text.ends_with(" · Light"), !theme.is_dark());
                    let measured = tree.get_rect(tree.resolve_widget(&palette).unwrap()).unwrap();
                    assert!(measured.width > 0.0 && measured.width + 7.0 <= palette_rect.width);
                    assert_eq!(palette_xy.x + palette_rect.width - 7.0, 1904.0);
                })
                .unwrap();
            }
        }
    }
}
