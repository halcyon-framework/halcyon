//! Mounted ordinary workspace and pane headings.

use super::{
    commands::{self, Actions, Command},
    model::Page,
    navigation,
    theme_menu::ThemeMenu,
};
use halcyon::{
    core::{
        appearance::ToolbarButtonTone,
        composition::{Children, flex, mount, widget},
        icon::{IconId, IconSize},
        layout::{Alignment, EdgeInsets, FlexParams, Padding},
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    model::tab_bar::{TabBarSink, tab_bar_sink},
    widgets::{
        button::{Button, ButtonPresentation},
        dropdown_menu::DropdownMenu,
        flex::{Flex, SurfaceEdge, SurfaceRole, SurfaceTreatment},
        label::{Label, LabelColorRole},
        tab_bar::TabBar,
        tooltip_host::TooltipHost,
    },
};

pub(super) const DESCRIPTOR_GAP: f32 = 14.0;

pub(super) struct WorkspaceHeading {
    pub trigger:    WidgetHandle<Button>,
    pub selection:  TabBarSink,
    #[cfg(test)]
    pub tabs:       WidgetHandle<TabBar>,
    #[cfg(test)]
    pub descriptor: WidgetHandle<Label>,
    pub theme:      WidgetHandle<DropdownMenu>,
    pub theme_menu: ThemeMenu,
}

pub(super) fn workspace_column() -> Flex {
    Flex::column().with_align_items(Alignment::Stretch)
}

pub(super) fn workspace_row() -> Flex {
    Flex::row()
        .with_spacing(DESCRIPTOR_GAP)
        .with_padding(EdgeInsets {
            left:   11.0,
            right:  9.0,
            top:    0.0,
            bottom: 0.0,
        })
        .with_align_items(Alignment::Center)
        .with_surface(SurfaceTreatment::new(SurfaceRole::OuterChrome).with_seam(SurfaceEdge::Bottom))
}

pub(super) fn mount_workspace(tree: &mut WidgetTree, parent: NodeId, page: Page, actions: &Actions) -> WorkspaceHeading {
    let selection = tab_bar_sink();
    let mut tabs = TabBar::new(selection.clone()).with_entry_hints(true);
    tabs.set_entries(navigation::view_entries());
    tabs.set_active_tab(Some(navigation::tab_id(page)));
    let (((_tabs,), page_tip, _descriptor), palette_tip) = mount(
        tree,
        parent,
        flex(
            workspace_row(),
            (
                flex(
                    Flex::row().without_self_hit().with_spacing(DESCRIPTOR_GAP).with_align_items(Alignment::Center),
                    (
                        flex(Flex::column().without_self_hit().with_align_items(Alignment::Stretch), (widget(tabs).capture(),))
                            .with_flex(FlexParams::new(0.0, 1.0, 0.0)),
                        widget(TooltipHost::new("All sheets · Ctrl+Shift+1–5"))
                            .with_flex(FlexParams::new(0.0, 0.0, 0.0))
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
                    ),
                )
                .with_flex(FlexParams::new(1.0, 1.0, 1.0)),
                widget(TooltipHost::new("Theme")).with_flex(FlexParams::new(0.0, 0.0, 0.0)).capture(),
            ),
        )
        .with_flex(FlexParams::fixed(40.0)),
    )
    .expect("ordinary workspace heading");
    let page_parent = tree.resolve_widget(&page_tip).expect("chooser tooltip");
    let trigger = mount(
        tree,
        page_parent,
        widget(
            Button::with_text("All sheets")
                .try_with_icon(IconId::CHEVRON_DOWN, IconSize::L)
                .expect("registered sheet chooser symbol")
                .try_with_presentation(ButtonPresentation::Icon)
                .expect("named sheet chooser")
                .on_click(commands::click(actions, Command::ChooseSheet)),
        )
        .capture(),
    )
    .expect("ordinary sheet chooser");
    quiet_button(tree, &trigger);

    let palette_parent = tree.resolve_widget(&palette_tip).expect("palette tooltip");
    let theme_menu = ThemeMenu::new();
    let theme = mount(tree, palette_parent, widget(theme_menu.trigger()).capture()).expect("ordinary theme menu");

    WorkspaceHeading {
        trigger,
        selection,
        #[cfg(test)]
        tabs: _tabs,
        #[cfg(test)]
        descriptor: _descriptor.0,
        theme,
        theme_menu,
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

fn pane_allocation() -> FlexParams {
    // Stock controls are at most 30 logical units across the offered densities.
    FlexParams::fixed(30.0)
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
        .with_flex(pane_allocation()),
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
        )
        .with_flex(pane_allocation()),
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
    fn control_room_concluding_heading_measures_title_and_preserves_named_theme_trigger() {
        let mut ticker = EngineTicker::new(web_time::Instant::now());
        let mut text = FontManagerTextEngine::new();
        for page in [Page::Anatomy, Page::Rows, Page::Forms, Page::Console, Page::Density] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(workspace_column()), None, 0);
            let actions: Actions = std::rc::Rc::new(|_| {});
            let WorkspaceHeading {
                trigger,
                tabs,
                descriptor,
                theme: theme_trigger,
                mut theme_menu,
                ..
            } = mount_workspace(&mut tree, root, page, &actions);

            let mut previous = None;
            for theme in [Theme::dark(), Theme::light(), Theme::dark()] {
                let app = halcyon::core::app::AppContext::new(theme.clone());
                let selected = super::super::theme_menu::ThemeChoice::selected(&app);
                let items = theme_menu.prepare(selected).unwrap();
                let marked: Vec<_> = items
                    .iter()
                    .filter_map(|row| match row {
                        halcyon::model::menu_item::MenuItem::ActionRow {
                            label,
                            icon: Some(IconId::CHECK),
                            ..
                        } => Some(label.as_str()),
                        _ => None,
                    })
                    .collect();
                assert_eq!(marked, [if theme.is_dark() { "Dark" } else { "Light" }]);

                tree.update_widget(&theme_trigger, |menu, effects| {
                    menu.set_actions(items);
                    effects.invalidate_paint();
                })
                .unwrap();
                ticker.begin_frame();
                {
                    let _layout = LayoutAuthorityGuard::enter();
                    layout_tree(&mut tree, root, Constraints::tight(Size::new(1920.0, 40.0)), &theme, &mut text, None);
                    compute_absolute_positions(&mut tree, root, Point::zero());
                }

                let tab_rect = tree.get_absolute_paint_rect(tree.resolve_widget(&tabs).unwrap()).unwrap();
                assert_eq!((tab_rect.x, tab_rect.y, tab_rect.height), (11.0, 6.0, 28.0));
                tree.read_widget(&tabs, |bar| {
                    assert_eq!(
                        bar.entries().iter().map(|entry| entry.label.as_str()).collect::<Vec<_>>(),
                        ["01 Widgets", "02 Fields", "03 Forms", "04 Composition", "05 Density"]
                    );
                    for ((entry, sheet), shortcut) in
                        bar.entries()
                            .iter()
                            .zip(Page::ALL)
                            .zip(["Ctrl+Shift+1", "Ctrl+Shift+2", "Ctrl+Shift+3", "Ctrl+Shift+4", "Ctrl+Shift+5"])
                    {
                        let description = entry.description.as_deref().unwrap();
                        assert_eq!(description, format!("{:02} {} · {} · {}", sheet.number(), sheet.title(), sheet.descriptor(), shortcut));
                    }
                })
                .unwrap();
                let chooser = tree.get_absolute_paint_rect(tree.resolve_widget(&trigger).unwrap()).unwrap();
                assert_eq!(chooser.center().y, 20.0);
                assert_eq!(chooser.x, tab_rect.right() + DESCRIPTOR_GAP);
                let descriptor_node = tree.resolve_widget(&descriptor).unwrap();
                let descriptor_rect = tree.get_absolute_paint_rect(descriptor_node).unwrap();
                assert_eq!(descriptor_rect.x, chooser.right() + DESCRIPTOR_GAP);
                assert_eq!(descriptor_rect.center().y, 20.0);
                let metrics = (tab_rect.width, descriptor_rect.x);
                if let Some(previous) = previous {
                    assert_eq!(metrics, previous, "a palette swap keeps the measured heading");
                }

                previous = Some(metrics);

                let theme_node = tree.resolve_widget(&theme_trigger).unwrap();
                let theme_rect = tree.get_absolute_paint_rect(theme_node).unwrap();
                assert_eq!((theme_rect.width, theme_rect.height), (26.0, 26.0));
                assert_eq!((theme_rect.right(), theme_rect.center().y), (1911.0, 20.0));

                // The same named control paints a registry icon or its real text fallback.
                for icons in [halcyon::core::icons::builtin_registry(), halcyon::core::icon::IconRegistry::new(&[])] {
                    let mut frames = halcyon::core::app::RetainedSceneTestHarness::new();
                    frames.frame(&mut tree, root, Constraints::tight(Size::new(1920.0, 40.0)), &theme, &mut text, &icons);
                    let fragment = frames.local_fragment(tree.widget_id_for_node(theme_node).unwrap()).unwrap();
                    fn has_name(nodes: &[halcyon::core::scene::SceneNode]) -> bool {
                        use halcyon::core::scene::SceneNode;
                        nodes.iter().any(|node| match node {
                            SceneNode::Text(text) => text.text == "Theme",
                            SceneNode::Clip(clip) => has_name(&clip.children),
                            SceneNode::Layer(layer) => has_name(&layer.children),
                            _ => false,
                        })
                    }
                    assert_eq!(has_name(&fragment), icons.get(if theme.is_dark() { IconId::MOON } else { IconId::SUN }).is_none());
                    assert!(!fragment.is_empty());
                }
            }
        }
    }

    #[test]
    fn control_room_view_tabs_render_distinct_hints_and_route_once_at_both_widths() {
        use halcyon::{
            core::{
                app::{compute_absolute_paint_rects, paint_tree},
                event::{FusedInputEvent, InteractionDomains, KeyCode, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, WindowId},
                event_router::EventRouter,
                icons::builtin_registry,
                math::RectF,
                rect_authority::PaintAuthorityGuard,
            },
            model::tooltip::{TooltipPayload, TooltipTrigger},
            runtime::binding_registry::BindingRegistry,
        };

        fn frame(
            tree: &mut WidgetTree,
            root: NodeId,
            width: f32,
            theme: &Theme,
            text: &mut FontManagerTextEngine,
            domains: &InteractionDomains,
        ) -> Vec<TooltipTrigger> {
            {
                let _layout = LayoutAuthorityGuard::enter();
                layout_tree(tree, root, Constraints::tight(Size::new(width, 40.0)), theme, text, None);
                compute_absolute_positions(tree, root, Point::zero());
                compute_absolute_paint_rects(tree, root, Point::zero());
                tree.compute_viewports(root);
            }
            tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, width, 40.0));
            let _paint = PaintAuthorityGuard::enter();
            let mut tips = Vec::new();
            let state = domains.primary_state();
            let _ = paint_tree(
                tree,
                root,
                theme,
                text,
                &builtin_registry(),
                0,
                &Default::default(),
                &Default::default(),
                1.0,
                None,
                &mut tips,
                None,
                state.focus_manager.focused(),
                state.keyboard_mode,
            );
            tips
        }

        for theme in [Theme::dark(), Theme::light()] {
            let requests = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
            let actions: Actions = {
                let requests = requests.clone();
                std::rc::Rc::new(move |command| requests.borrow_mut().push(command))
            };
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(workspace_column()), None, 0);
            let heading = mount_workspace(&mut tree, root, Page::Anatomy, &actions);
            let node = tree.resolve_widget(&heading.tabs).unwrap();
            let owner = tree.widget_id_for_node(node).unwrap();
            let identity = tree.node(node).unwrap().widget().id();
            let mut text = FontManagerTextEngine::new();
            let mut domains = InteractionDomains::new();
            let mut router = EventRouter::new();
            let mut bindings = BindingRegistry::new();
            let mut ticker = EngineTicker::new(web_time::Instant::now());

            for width in [1920.0, 640.0] {
                ticker.begin_frame();
                let tips = frame(&mut tree, root, width, &theme, &mut text, &domains);
                let tab_tips = tips.iter().filter(|tip| tip.widget_id == owner).collect::<Vec<_>>();
                assert_eq!(tree.node(node).unwrap().widget().id(), identity);
                assert!(!tab_tips.is_empty());
                assert_eq!(tab_tips.len(), 5, "the compact theme trigger leaves all five tabs visible at both offers");
                let strip = tree.get_absolute_paint_rect(node).unwrap();
                for tip in &tab_tips {
                    assert_eq!(tip.trigger_rect.intersection(&strip), Some(tip.trigger_rect));
                    let TooltipPayload::Text(description) = &tip.content;
                    assert!(
                        Page::ALL
                            .iter()
                            .any(|page| description.contains(page.title()) && description.ends_with(&navigation::shortcut_label(*page)))
                    );
                }
                for pair in tab_tips.windows(2) {
                    assert!(!pair[0].trigger_rect.intersects(&pair[1].trigger_rect));
                }
                let target = tab_tips
                    .iter()
                    .find(|tip| matches!(&tip.content, TooltipPayload::Text(value) if value.contains(Page::Rows.title())))
                    .unwrap();
                let pos = target.trigger_rect.center();
                for event in [
                    FusedInputEvent::PointerDown {
                        window_id: WindowId::PRIMARY,
                        time: web_time::Instant::now(),
                        pos,
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                        click_count: 1,
                    },
                    FusedInputEvent::PointerUp {
                        window_id: WindowId::PRIMARY,
                        time: web_time::Instant::now(),
                        pos,
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                    },
                ] {
                    router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
                }
                assert_eq!(navigation::take_tab_page(&heading.selection), Some(Page::Rows));
                assert_eq!(navigation::take_tab_page(&heading.selection), None);
                tree.update_widget(&heading.tabs, |bar, effects| {
                    bar.set_active_tab(Some(navigation::tab_id(Page::Rows)));
                    effects.invalidate_paint();
                })
                .unwrap();

                let key = |key_code, physical_key| FusedInputEvent::KeyDown {
                    window_id: WindowId::PRIMARY,
                    time: web_time::Instant::now(),
                    key_code,
                    physical_key,
                    reservation: None,
                    modifiers: Modifiers::default(),
                    repeat: false,
                };
                let release = |key_code, physical_key| FusedInputEvent::KeyUp {
                    window_id: WindowId::PRIMARY,
                    time: web_time::Instant::now(),
                    key_code,
                    physical_key,
                    reservation: None,
                    modifiers: Modifiers::default(),
                };
                for (key_code, physical_key) in [(KeyCode::Enter, PhysicalKeyCode::Enter), (KeyCode::Right, PhysicalKeyCode::ArrowRight)] {
                    for event in [key(key_code, physical_key), release(key_code, physical_key)] {
                        router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
                    }
                    assert_eq!(navigation::take_tab_page(&heading.selection), None, "reselection and roving alone do not navigate");
                }
                for event in [key(KeyCode::Enter, PhysicalKeyCode::Enter), release(KeyCode::Enter, PhysicalKeyCode::Enter)] {
                    router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
                }
                assert_eq!(navigation::take_tab_page(&heading.selection), Some(Page::Forms));
                assert_eq!(navigation::take_tab_page(&heading.selection), None);
                for _ in 0..2 {
                    for event in [
                        key(KeyCode::Right, PhysicalKeyCode::ArrowRight),
                        release(KeyCode::Right, PhysicalKeyCode::ArrowRight),
                    ] {
                        router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
                    }
                }
                let reached = frame(&mut tree, root, width, &theme, &mut text, &domains);
                assert!(
                    reached
                        .iter()
                        .any(|tip| tip.widget_id == owner && matches!(&tip.content, TooltipPayload::Text(value) if value.contains(Page::Density.title())))
                );
                for handle in [&heading.trigger] {
                    let rect = tree.get_absolute_paint_rect(tree.resolve_widget(handle).unwrap()).unwrap();
                    assert!(rect.width > 0.0 && rect.x >= strip.right() && rect.right() <= width);
                    let pos = rect.center();
                    for event in [
                        FusedInputEvent::PointerDown {
                            window_id: WindowId::PRIMARY,
                            time: web_time::Instant::now(),
                            pos,
                            device: PointerDevice::Mouse,
                            button: PointerButton::Primary,
                            click_count: 1,
                        },
                        FusedInputEvent::PointerUp {
                            window_id: WindowId::PRIMARY,
                            time: web_time::Instant::now(),
                            pos,
                            device: PointerDevice::Mouse,
                            button: PointerButton::Primary,
                        },
                    ] {
                        router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
                    }
                }
                assert!(matches!(requests.borrow_mut().pop(), Some(Command::ChooseSheet)));

                let theme_node = tree.resolve_widget(&heading.theme).unwrap();
                let rect = tree.get_absolute_paint_rect(theme_node).unwrap();
                let theme_owner = tree.widget_id_for_node(theme_node).unwrap();
                let theme_tip_node = tree.parent(theme_node).unwrap();
                assert!(tree.node(theme_tip_node).unwrap().widget().as_any().is::<TooltipHost>());
                let theme_tip_owner = tree.widget_id_for_node(theme_tip_node).unwrap();
                let theme_tip_rect = tree.get_absolute_paint_rect(theme_tip_node).unwrap();

                assert!(rect.x.is_finite() && rect.y.is_finite() && rect.width.is_finite() && rect.height.is_finite());
                assert!(rect.width > 0.0 && rect.width == rect.height && rect.x >= strip.right() && rect.right() <= width);
                assert!(rect.y >= 0.0 && rect.bottom() <= 40.0);
                assert_eq!(tree.hit_test(rect.center().x, rect.center().y).map(|hit| hit.widget_id), Some(theme_owner));

                let theme_tip = tips
                    .iter()
                    .find(|tip| tip.widget_id == theme_tip_owner && matches!(&tip.content, TooltipPayload::Text(name) if name == "Theme"))
                    .expect("the actual Theme TooltipHost publishes its own identity");
                assert_eq!(theme_tip.trigger_rect, theme_tip_rect);
                assert_eq!(theme_tip.trigger_rect.intersection(&rect), Some(rect), "the wrapper's actual trigger contains its DropdownMenu");

                let pos = rect.center();
                for event in [
                    FusedInputEvent::PointerDown {
                        window_id: WindowId::PRIMARY,
                        time: web_time::Instant::now(),
                        pos,
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                        click_count: 1,
                    },
                    FusedInputEvent::PointerUp {
                        window_id: WindowId::PRIMARY,
                        time: web_time::Instant::now(),
                        pos,
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                    },
                ] {
                    router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
                }

                assert!(requests.borrow().is_empty(), "opening a theme menu chooses no palette");
                for event in [key(KeyCode::Escape, PhysicalKeyCode::Escape), release(KeyCode::Escape, PhysicalKeyCode::Escape)] {
                    router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
                }

                assert!(requests.borrow().is_empty(), "dismissal chooses no palette");
                assert_eq!(navigation::take_tab_page(&heading.selection), None);
                tree.update_widget(&heading.tabs, |bar, effects| {
                    bar.set_active_tab(Some(navigation::tab_id(Page::Anatomy)));
                    effects.invalidate_paint();
                })
                .unwrap();
            }
        }
    }
}
