use super::*;
use crate::{
    core::{
        composition::{flex, mount, widget},
        layout::{Alignment, Padding},
        paint::Color,
        widget::{Widget, WidgetDowncast},
    },
    platform::{font_manager::DesktopFont, font_manager_text_engine::FontManagerTextEngine},
    utils::id::WidgetInternalId,
    widgets::{fixed_spacer::FixedSpacer, flex::Flex, label::Label},
};

#[path = "../../../examples/availability_support/managed_action.rs"]
mod managed_action;
use managed_action::{ControlSkin, ManagedActionAppearance, ManagedActionControl};

struct Mounted {
    app:       AppContext,
    published: Theme,
    tree:      WidgetTree,
    root:      NodeId,
    label:     crate::core::widget_tree::WidgetHandle<Label>,
    custom:    crate::core::widget_tree::WidgetHandle<ManagedActionControl>,
    retained:  RetainedSceneTestHarness,
    text:      FontManagerTextEngine,
    domains:   InteractionDomains,
}
impl Mounted {
    fn new() -> Self {
        Self::with_label(Label::new("Theme dependent text"))
    }

    fn with_label(label: Label) -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let (label, _, custom) = mount(
            &mut tree,
            root,
            flex(
                Flex::column().with_align_items(Alignment::Start),
                (widget(label).capture(), widget(FixedSpacer::vertical(8.0)).capture(), widget(ManagedActionControl::new(true)).capture()),
            ),
        )
        .unwrap();
        let mut f = Self {
            app: AppContext::new(Theme::light()),
            published: Theme::light(),
            tree,
            root,
            label,
            custom,
            retained: RetainedSceneTestHarness::new(),
            text: FontManagerTextEngine::new(),
            domains: InteractionDomains::new(),
        };
        f.frame();
        f.frame();
        f
    }
    fn publish(&mut self) -> bool {
        self.app.publish_pending_theme(&mut self.published, &mut self.tree, self.root)
    }
    fn frame(&mut self) -> RetainedSceneTestFrame {
        test_begin_frame_layout_tracking();
        self.retained.frame_with_appearance(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(500.0, 250.0)),
            &self.published,
            &mut self.text,
            &crate::core::icons::builtin_registry(),
            &self.domains,
            WindowId::PRIMARY,
        )
    }
    fn epochs(&self) -> Vec<(NodeId, u64)> {
        let mut nodes = vec![self.root];
        let mut result = Vec::new();
        while let Some(id) = nodes.pop() {
            result.push((id, self.tree.node(id).unwrap().layout_epoch));
            nodes.extend(self.tree.children(id));
        }
        result
    }
}

#[test]
fn hal425e_graphite_replacement_keeps_mounted_value_and_returns_to_idle() {
    let mut f = Mounted::new();
    let node = f.tree.resolve_widget(&f.label).unwrap();
    let owner = f.tree.widget_id_for_node(node).unwrap();
    assert!(f.tree.set_label_text(&f.label, "Edited value").unwrap());
    assert!(f.frame().scene_built);
    for theme in [Theme::default(), Theme::light(), Theme::dark()] {
        f.app.set_theme(theme.clone());
        assert!(f.publish());
        assert!(f.frame().scene_built);
        assert_eq!(f.published, theme);
        assert_eq!(f.tree.resolve_widget(&f.label).unwrap(), node);
        assert_eq!(f.tree.widget_id_for_node(node), Some(owner));
        assert!(f.tree.read_widget(&f.label, |label| label.text == "Edited value").unwrap());
        let fragment = f.retained.local_fragment(owner).unwrap();
        f.app.set_theme(theme);
        assert!(!f.publish());
        assert!(!f.frame().scene_built);
        assert!(Arc::ptr_eq(&fragment, &f.retained.local_fragment(owner).unwrap()));
    }
}

#[test]
fn hal425e_desktop_density_remeasures_mounted_controls_and_keeps_draft() {
    use crate::{
        core::{text_engine::compute_control_line_height, theme::DensityMode},
        widgets::{button::Button, combo_box::ComboBox, control_alignment_group::ControlAlignmentGroup, spin_box::SpinBox, text_field::TextField},
    };

    let mut f = Mounted::new();
    let column = f.tree.children(f.root)[0];
    let (button, field, combo, spin) = mount(
        &mut f.tree,
        column,
        flex(
            Flex::row(),
            (
                widget(Button::with_text("Apply")).capture(),
                widget(TextField::new().with_text("Draft")).capture(),
                widget(ComboBox::simple(vec!["Choice".into()])).capture(),
                widget(SpinBox::new()).capture(),
            ),
        ),
    )
    .unwrap();
    let button = f.tree.resolve_widget(&button).unwrap();
    let combo = f.tree.resolve_widget(&combo).unwrap();
    let spin = f.tree.resolve_widget(&spin).unwrap();
    let field_node = f.tree.resolve_widget(&field).unwrap();
    let field_id = f.tree.widget_id_for_node(field_node).unwrap();
    assert!(f.tree.set_text_field_text(&field, "Edited value").unwrap());
    let group = f.tree.add_child(column, Box::new(ControlAlignmentGroup::column()), None, 0);
    let grouped_field = f.tree.add_child(group, Box::new(TextField::new().with_text("Endpoint")), None, 0);
    let grouped_combo = f.tree.add_child(group, Box::new(ComboBox::simple(vec!["Choice".into()])), None, 0);
    f.tree.set_control_alignment_member(grouped_field, true);
    f.tree.set_control_alignment_member(grouped_combo, true);

    for (density, nominal) in [(DensityMode::Compact, 22.0), (DensityMode::Regular, 26.0), (DensityMode::Comfortable, 30.0)] {
        let epoch = f.tree.node(field_node).unwrap().layout_epoch;
        let mut next = Theme::dark_with_density(f.published.density);
        next.set_density(density);
        f.app.set_theme(next.clone());
        assert!(f.publish());
        assert!(f.tree.node(field_node).unwrap().dirty_layout);
        assert!(f.frame().scene_built);
        assert_eq!(f.published, next);
        assert_eq!(next.geometry.button.height, nominal);
        assert_eq!(next.geometry.text_field.height, nominal);
        let catalog = f.text.font_face_catalog().unwrap();
        let medium = catalog.desktop_binding(DesktopFont::Medium, Default::default()).unwrap();
        let regular = catalog.desktop_binding(DesktopFont::Regular, Default::default()).unwrap();
        let button_metrics = f.text.metrics_bound_text(next.typography.font_size, &medium).unwrap();
        let field_metrics = f.text.metrics_bound_text(next.typography.input_font_size, &regular).unwrap();
        for metrics in [button_metrics, field_metrics] {
            let content = compute_control_line_height(next.typography.line_height, &metrics, next.typography.baseline_offset);
            assert!(content <= nominal, "the native font fits inside the {density:?} stock height");
        }
        for (node, control) in [(button, "Button"), (field_node, "TextField"), (combo, "ComboBox"), (spin, "SpinBox")] {
            assert_eq!(f.tree.get_rect(node).unwrap().height, nominal, "{density:?} mounted {control}");
        }
        assert_eq!(f.tree.get_rect(group).unwrap().height, nominal * 2.0);
        let grouped_field = f.tree.get_rect(grouped_field).unwrap();
        let grouped_combo = f.tree.get_rect(grouped_combo).unwrap();
        assert_eq!((grouped_field.height, grouped_combo.height, grouped_combo.y), (nominal, nominal, nominal));
        assert!(f.tree.node(field_node).unwrap().layout_epoch > epoch);
        assert_eq!(f.tree.widget_id_for_node(field_node), Some(field_id));
        assert_eq!(f.tree.resolve_widget(&field), Ok(field_node));
        assert!(f.tree.read_widget(&field, |field| field.text() == "Edited value").unwrap());
        assert!(!f.frame().scene_built);
    }
}

#[test]
fn hal425e_desktop_face_color_does_not_change_mounted_control_metrics() {
    use crate::{
        core::{icon::IconId, theme::DensityMode},
        model::tab_bar::tab_bar_sink,
        platform::font_manager::FontWeight,
        widgets::{
            button::{Button, ButtonPresentation},
            spin_box::SpinBox,
            tab_bar::{TabBar, TabDisplay, TabEntries, TabEntry, TabId},
            text_area::TextArea,
            text_field::TextField,
        },
    };

    let mut f = Mounted::new();
    let column = f.tree.children(f.root)[0];
    let area = TextArea::new().with_text("Notes").with_fixed_height(60.0);
    let area = f.tree.add_child(column, Box::new(area), None, 0);
    let area_handle = f.tree.widget_handle::<TextArea>(area).unwrap();
    let mut tab = TabEntry::new(TabId(1), "Settings");
    tab.icon = Some(IconId::GLOBE);
    tab.display = TabDisplay::Icon;
    let mut tabs = TabBar::new(tab_bar_sink());
    tabs.set_entries(TabEntries::try_new(vec![tab, TabEntry::new(TabId(2), "Details")]).unwrap());
    let tabs = f.tree.add_child(column, Box::new(tabs), None, 0);
    let tabs_handle = f.tree.widget_handle::<TabBar>(tabs).unwrap();
    let row = f.tree.add_child(column, Box::new(Flex::row()), None, 0);
    let icon = Button::with_text("Menu").try_with_presentation(ButtonPresentation::Icon).unwrap();
    let icon = f.tree.add_child(row, Box::new(icon), None, 0);
    let button = f.tree.add_child(row, Box::new(Button::with_text("Apply")), None, 0);
    let spin = f.tree.add_child(row, Box::new(SpinBox::new()), None, 0);
    let field = f.tree.add_child(row, Box::new(TextField::new().with_text("Draft")), None, 0);
    let button_owner = f.tree.widget_id_for_node(button).unwrap();

    for (density, height, tab_height) in [
        (DensityMode::Compact, 22.0, 24.0),
        (DensityMode::Regular, 26.0, 28.0),
        (DensityMode::Comfortable, 30.0, 32.0),
    ] {
        let stock = Theme::dark_with_density(density);
        let mut recolored = stock.clone();
        recolored.colors.controls.background = Color::from_hex(0x56362c);
        for (theme, stock_face) in [(stock, true), (recolored, false)] {
            f.app.set_theme(theme);
            assert!(f.publish());
            // Exercise the new theme in fresh layout even if publication kept cached rectangles.
            for node in [area, tabs, icon, button, spin, field] {
                f.tree.mark_layout_dirty(node);
            }
            assert!(f.frame().scene_built);

            assert_eq!(f.published.desktop_button(), stock_face);
            assert_eq!(f.published.desktop_input_colors(), stock_face);
            assert_eq!(f.published.ordinary_tab_bar(), stock_face);
            let viewport = f.tree.read_widget(&area_handle, TextArea::clip_rect_for_test).unwrap();
            assert_eq!((viewport.x, viewport.y), (7.0, 5.0));

            let font_size = f.published.typography.font_size;
            let catalog = f.text.font_face_catalog().unwrap();
            let medium = catalog.desktop_binding(DesktopFont::Medium, Default::default()).unwrap();
            assert_eq!(medium.face().weight(), FontWeight::Medium);
            let regular = catalog.desktop_binding(DesktopFont::Regular, Default::default()).unwrap();
            let semibold = catalog.desktop_binding(DesktopFont::SemiBold, Default::default()).unwrap();
            let tab_text = f.text.shape_bound_text("Details", font_size, &regular).unwrap().width;
            let tab_active = f.text.shape_bound_text("Details", font_size, &semibold).unwrap().width;
            let [icon_tab, text_tab] = f
                .tree
                .read_widget(&tabs_handle, |bar| [bar.primary_rect(TabId(1)).unwrap(), bar.primary_rect(TabId(2)).unwrap()])
                .unwrap();
            assert_eq!(icon_tab, RectF::new(0.0, 0.0, font_size + 28.0, tab_height));
            assert_eq!(text_tab, RectF::new(icon_tab.right(), 0.0, tab_text.max(tab_active) + 28.0, tab_height));

            assert_eq!(f.tree.get_rect(icon).unwrap().size(), Size::new(height, height));
            for node in [button, field, spin] {
                assert_eq!(f.tree.get_rect(node).unwrap().height, height);
            }
            let fragment = f.retained.local_fragment(button_owner).unwrap();
            assert!(
                fragment
                    .iter()
                    .any(|node| matches!(node, SceneNode::Text(text) if text.text == "Apply" && text.binding.as_ref() == Some(&medium)))
            );
        }
    }

    let mut authored = Theme::dark();
    authored.padding.m = 9.0;
    authored.geometry.button.padding_x = 19.0;
    authored.geometry.button.height = 31.0;
    authored.typography.font_size = 23.0;
    assert_eq!(authored.text_area_padding(), (9.0, 9.0));
    assert_eq!(authored.tab_padding_x(), 19.0);
    assert_eq!(authored.tab_height(), 31.0);
    assert!(!authored.desktop_square_icon_button());
    assert!(authored.button_control_fit().is_none());
}

#[test]
fn hal425e_desktop_authored_fonts_and_padding_keep_actual_control_fit() {
    use crate::{
        core::text_engine::{compute_control_line_height, compute_control_text_baseline_y},
        widgets::{button::Button, text_field::TextField},
    };

    let mut f = Mounted::new();
    let column = f.tree.children(f.root)[0];
    // Give each control the row's cross-axis budget for the natural-height check.
    let row = f.tree.add_child(column, Box::new(Flex::row()), None, 0);
    let button = f.tree.add_child(row, Box::new(Button::with_text("Apply")), None, 0);
    let padded = f.tree.add_child(row, Box::new(Button::with_text("Confirm").with_padding(8.0)), None, 0);
    let field = f.tree.add_child(row, Box::new(TextField::new().with_text("Edited value")), None, 0);

    let mut theme = Theme::dark();
    f.app.set_theme(theme.clone());
    assert!(f.publish());
    assert!(f.frame().scene_built);
    assert_eq!(f.tree.get_rect(button).unwrap().height, 26.0);
    assert_eq!(f.tree.get_rect(field).unwrap().height, 26.0);
    let catalog = f.text.font_face_catalog().unwrap();
    let medium = catalog.desktop_binding(DesktopFont::Medium, Default::default()).unwrap();
    let regular = catalog.desktop_binding(DesktopFont::Regular, Default::default()).unwrap();
    let metrics = f.text.metrics_bound_text(theme.typography.font_size, &medium).unwrap();
    let content = compute_control_line_height(theme.typography.line_height, &metrics, theme.typography.baseline_offset);
    assert_eq!(f.tree.get_rect(padded).unwrap().height, content + 16.0);

    theme.typography.font_size = 32.0;
    theme.typography.input_font_size = 34.0;
    f.app.set_theme(theme.clone());
    assert!(f.publish());
    assert!(f.frame().scene_built);
    for (node, caption, size, padding, face) in [
        (button, "Apply", 32.0, theme.geometry.button.padding_y, &medium),
        (field, "Edited value", 34.0, theme.geometry.text_field.padding_y, &regular),
    ] {
        let metrics = f.text.metrics_bound_text(size, face).unwrap();
        let content = compute_control_line_height(theme.typography.line_height, &metrics, theme.typography.baseline_offset);
        assert!(content > 26.0);
        let bounds = f.tree.get_absolute_paint_rect(node).unwrap();
        assert_eq!(bounds.height, content + 2.0 * padding);
        let fragment = f.retained.local_fragment(f.tree.widget_id_for_node(node).unwrap()).unwrap();
        let (text, clip) = fragment
            .iter()
            .find_map(|part| match part {
                SceneNode::Text(text) if text.text == caption => Some((text, bounds)),
                SceneNode::Clip(clip) => clip.children.iter().find_map(|part| match part {
                    SceneNode::Text(text) if text.text == caption => Some((text, clip.rect)),
                    _ => None,
                }),
                _ => None,
            })
            .expect("mounted control paints the authored value");
        let expected =
            bounds.y + compute_control_text_baseline_y(bounds.height, metrics.ascent, metrics.descent, theme.typography.baseline_offset) - metrics.ascent;
        assert_eq!(text.font_size, size);
        assert_eq!(text.binding.as_ref().map(|binding| binding.face()), Some(face.face()));
        assert!((text.position.y - expected).abs() < 0.001);
        assert!(text.position.y >= clip.y);
        assert!(text.position.y + metrics.ascent + metrics.descent <= clip.bottom());
    }
}

#[test]
fn hal425e_label_foreground_follows_publication_without_relayout() {
    use crate::widgets::label::LabelColorRole;

    let literal = Color::from_hex(0x9358c3);
    for role in [LabelColorRole::Primary, LabelColorRole::Secondary, LabelColorRole::Muted] {
        let label = || Label::new("Caption");
        for (label, overridden) in [
            (label().with_color_role(role), false),
            (label().with_color(literal).with_color_role(role), true),
            (label().with_color_role(role).with_color(literal), true),
        ] {
            let mut f = Mounted::with_label(label);
            let node = f.tree.resolve_widget(&f.label).unwrap();
            let owner = f.tree.widget_id_for_node(node).unwrap();
            let bounds = f.tree.get_rect(node);
            let epoch = f.tree.node(node).unwrap().layout_epoch;
            let mut first = Theme::light();
            first.colors.typography.primary = Color::from_hex(0x2d4561);
            first.colors.typography.secondary = Color::from_hex(0x47535d);
            first.colors.typography.muted = Color::from_hex(0x5d6371);
            for theme in [first, Theme::light()] {
                let ink = &theme.colors.typography;
                let expected = match role {
                    _ if overridden => literal,
                    LabelColorRole::Primary => ink.primary,
                    LabelColorRole::Secondary => ink.secondary,
                    LabelColorRole::Muted => ink.muted,
                };
                f.app.set_theme(theme);
                assert!(f.publish());
                assert!(!f.tree.node(node).unwrap().dirty_layout);
                assert!(f.frame().scene_built);
                assert_eq!(f.tree.resolve_widget(&f.label), Ok(node));
                assert_eq!(f.tree.get_rect(node), bounds);
                assert_eq!(f.tree.node(node).unwrap().layout_epoch, epoch);
                let fragment = f.retained.local_fragment(owner).unwrap();
                assert!(
                    fragment
                        .iter()
                        .any(|item| matches!(item, SceneNode::Text(t) if t.text == "Caption" && t.color == expected.into()))
                );
                assert!(!f.frame().scene_built);
                assert!(Arc::ptr_eq(&fragment, &f.retained.local_fragment(owner).unwrap()));
            }
        }
    }
}

#[test]
fn desktop_type_retained_label_and_tabs_distinguish_face_changes_from_ink() {
    use crate::{
        core::paragraph::TextStyle,
        model::tab_bar::tab_bar_sink,
        widgets::{
            label::LabelColorRole,
            tab_bar::{TabBar, TabId},
        },
    };

    let caption = "Wide caption WMWM";
    let literal = Color::from_hex(0x9358c3);
    let label = Label::new(caption)
        .with_size(13.0)
        .with_color(literal)
        .with_color_role(LabelColorRole::Secondary);
    let mut f = Mounted::with_label(label);
    let parent = f.tree.children(f.root)[0];
    let explicit = Label::new("Explicit default").with_typography(TextStyle::default().with_size(13.0)).unwrap();
    let explicit = f.tree.add_child(parent, Box::new(explicit), None, 0);
    let mut tabs = TabBar::new(tab_bar_sink());
    tabs.set_tabs(&[(TabId(1), "Active title", true), (TabId(2), "Other title", true)]);
    tabs.set_active_tab(Some(TabId(1)));
    let tabs = f.tree.add_child(parent, Box::new(tabs), None, 0);
    f.frame();
    let node = f.tree.resolve_widget(&f.label).unwrap();
    let owner = f.tree.widget_id_for_node(node).unwrap();
    let tab_owner = f.tree.widget_id_for_node(tabs).unwrap();
    let explicit_owner = f.tree.widget_id_for_node(explicit).unwrap();
    let catalog = f.text.font_face_catalog().unwrap();
    let regular = catalog.desktop_binding(DesktopFont::Regular, Default::default()).unwrap();
    let semibold = catalog.desktop_binding(DesktopFont::SemiBold, Default::default()).unwrap();
    let default = f.text.font_id();
    let explicit_width = f.text.shape(caption, 13.0).width;
    let dark_width = f.text.shape_bound_text(caption, 13.0, &regular).unwrap().width;
    assert_ne!(explicit_width, dark_width);
    assert_eq!(f.tree.get_rect(node).unwrap().width, dark_width);
    let epoch = f.tree.node(node).unwrap().layout_epoch;

    let mut theme = Theme::dark();
    f.app.set_theme(theme.clone());
    assert!(f.publish());
    assert!(!f.tree.node(node).unwrap().dirty_layout);
    assert!(f.frame().scene_built);
    assert_eq!(f.tree.resolve_widget(&f.label), Ok(node));
    assert_eq!(f.tree.node(node).unwrap().layout_epoch, epoch);
    assert_eq!(f.tree.get_rect(node).unwrap().width, dark_width);
    let fragment = f.retained.local_fragment(owner).unwrap();
    assert!(fragment.iter().any(|part| matches!(part, SceneNode::Text(run)
        if run.text == caption && run.font_size == 13.0 && run.color == literal.into()
            && run.binding.as_ref().map(|binding| binding.face()) == Some(regular.face()))));
    let fragment = f.retained.local_fragment(explicit_owner).unwrap();
    assert!(fragment.iter().any(|part| matches!(part, SceneNode::Text(run)
        if run.text == "Explicit default" && run.binding.as_ref().unwrap().face().font_id() == default)));
    let tab_epoch = f.tree.node(tabs).unwrap().layout_epoch;
    let tab_bounds = f.tree.get_rect(tabs);
    let label_epoch = f.tree.node(node).unwrap().layout_epoch;
    let ink = Color::from_hex(0xa6c8cf);
    theme.colors.typography.primary = ink;
    theme.colors.controls.text = ink;
    theme.colors.controls.background = Color::from_hex(0x56362c);
    f.app.set_theme(theme);
    assert!(f.publish());
    assert!(!f.tree.node(tabs).unwrap().dirty_layout);
    assert!(!f.tree.node(node).unwrap().dirty_layout);
    assert!(f.frame().scene_built);
    assert_eq!(f.tree.node(node).unwrap().layout_epoch, label_epoch);
    assert_eq!(f.tree.node(tabs).unwrap().layout_epoch, tab_epoch);
    assert_eq!(f.tree.get_rect(tabs), tab_bounds);
    fn contains_tab(nodes: &[SceneNode], face: &crate::core::text_engine::FontFaceBinding, ink: Color) -> bool {
        nodes.iter().any(|node| match node {
            SceneNode::Clip(clip) => contains_tab(&clip.children, face, ink),
            SceneNode::Text(run) => run.text == "Active title" && run.color == ink.into() && run.binding.as_ref().map(|binding| binding.face()) == Some(face),
            _ => false,
        })
    }
    assert!(contains_tab(&f.retained.local_fragment(tab_owner).unwrap(), semibold.face(), ink));

    f.app.set_theme(Theme::light());
    assert!(f.publish());
    assert!(f.frame().scene_built);
    assert_eq!(f.tree.resolve_widget(&f.label), Ok(node));
    assert_eq!(f.tree.get_rect(node).unwrap().width, dark_width);

    // A real same-size family request still excludes the old measurements.
    let change_style = |f: &mut Mounted, style| {
        let _phase = crate::core::rect_authority::UpdateAuthorityGuard::enter();
        let mut cx = crate::core::widget::UpdateContext::new(None);
        let node = f.tree.resolve_widget(&f.label).unwrap();
        cx.begin_widget_update_for_owner(f.tree.widget_id_for_node(node).unwrap());
        let changed = f
            .tree
            .node_mut(node)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<Label>()
            .unwrap()
            .set_typography(style, &mut cx)
            .unwrap();
        assert_eq!(cx.take_widget_invalidations(), (changed, false, changed));
        if changed {
            f.tree.mark_layout_dirty(node);
            f.tree.mark_paint_dirty(node);
        }
        changed
    };
    assert!(change_style(&mut f, Some(TextStyle::default().with_size(13.0))));
    assert!(f.frame().scene_built);
    assert_eq!(f.tree.resolve_widget(&f.label), Ok(node));
    assert_eq!(f.tree.get_rect(node).unwrap().width, explicit_width);
    assert!(f.tree.node(node).unwrap().layout_epoch > label_epoch);
    assert!(change_style(&mut f, None));
    f.frame();
    assert_eq!(f.tree.get_rect(node).unwrap().width, dark_width);
}

#[test]
fn hal425e_equal_and_round_trip_selection_preserve_all_retained_work() {
    let mut f = Mounted::new();
    let epochs = f.epochs();
    let owner = f.tree.widget_id_for_node(f.tree.resolve_widget(&f.custom).unwrap()).unwrap();
    let fragment = f.retained.local_fragment(owner).unwrap();
    f.app.set_theme(f.published.clone());
    assert!(!f.publish());
    let mut other = f.published.clone();
    other.geometry.root_inset += 4.0;
    f.app.set_theme(other);
    f.app.set_theme(f.published.clone());
    assert!(!f.publish());
    assert!(!f.app.theme_changed);
    assert!(!f.tree.node(f.root).unwrap().dirty_composition);
    assert!(!f.frame().scene_built);
    assert_eq!(f.epochs(), epochs);
    assert!(Arc::ptr_eq(&fragment, &f.retained.local_fragment(owner).unwrap()));
    assert!(!f.publish(), "idle checks do not compare or traverse Theme dependencies");
    // Authoring the currently selected value is not publication. Explicitly
    // submitting that copy must still compare against the last published value.
    f.app.theme.colors.typography.primary = Color::from_hex(0x592B71);
    assert!(!f.publish(), "there is no idle full-theme polling");
    f.app.set_theme(f.app.theme.clone());
    assert!(f.publish());
    assert_eq!(f.published.colors.typography.primary, Color::from_hex(0x592B71));
}

#[test]
fn desktop_light_live_palette_keeps_controls_and_resident_editor_geometry() {
    use crate::{
        core::theme::DensityMode,
        model::tab_bar::tab_bar_sink,
        runtime::actions::ActionId,
        widgets::{
            button::Button,
            checkbox::Checkbox,
            combo_box::ComboBox,
            range_slider::RangeSlider,
            slider::Slider,
            spin_box::SpinBox,
            switch::Switch,
            tab_bar::{TabBar, TabId},
            text_field::TextField,
        },
    };
    let mut f = Mounted::new();
    let column = f.tree.children(f.root)[0];
    let mut field = TextField::new().with_text("10.42.18.77:9443");
    field.set_select_all_on_capture(true);
    let field = f.tree.add_child(column, Box::new(field), None, 0);
    let handle = f.tree.widget_handle::<TextField>(field).unwrap();
    let row = f.tree.add_child(column, Box::new(Flex::row()), None, 0);
    let spin = f.tree.add_child(row, Box::new(SpinBox::new().with_value(9443)), None, 0);
    let combo = f.tree.add_child(row, Box::new(ComboBox::simple(vec!["Choice".into()])), None, 0);
    let button = f.tree.add_child(row, Box::new(Button::with_text("Apply")), None, 0);
    let checks = f.tree.add_child(column, Box::new(Flex::row()), None, 0);
    let check = f.tree.add_child(checks, Box::new(Checkbox::new().with_label("Keep value")), None, 0);
    let switch = f.tree.add_child(checks, Box::new(Switch::new()), None, 0);
    let slider = f.tree.add_child(column, Box::new(Slider::new(0.0, 100.0).with_value(42.0)), None, 0);
    let range = f.tree.add_child(column, Box::new(RangeSlider::new(0.0, 100.0, 20.0, 80.0)), None, 0);
    let mut tabs = TabBar::new(tab_bar_sink());
    tabs.set_tabs(&[(TabId(1), "Settings", true), (TabId(2), "Details", true)]);
    tabs.set_active_tab(Some(TabId(1)));
    let tabs = f.tree.add_child(column, Box::new(tabs), None, 0);
    f.tree.set_text_field_text(&handle, "10.42.18.77:9443 draft").unwrap();
    f.frame();
    let owner = f.tree.widget_id_for_node(field).unwrap();
    let mut router = EventRouter::new();
    router.request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
    assert!(router.handle_engine_action(&mut f.tree, ActionId::ENTER_WIDGET, Some(f.root), f.domains.primary_state_mut(), &mut f.text, None));
    let snapshot = |f: &Mounted| {
        f.tree
            .read_widget(&handle, |field| {
                let saved = field.capture_edit_handoff().unwrap();
                (saved.text().to_owned(), saved.cursor_byte(), saved.selection_anchor_byte(), saved.selection_head_byte())
            })
            .unwrap()
    };
    let draft = snapshot(&f);
    let spin_owner = f.tree.widget_id_for_node(spin).unwrap();
    let spin_editor = f.tree.composite_child(&f.tree.composite_editor_id(spin_owner).unwrap()).unwrap();
    let nodes = [field, spin, spin_editor, combo, button, check, switch, slider, range, tabs];
    let mounts: Vec<_> = nodes
        .iter()
        .map(|&node| f.tree.concrete_mount(f.tree.widget_id_for_node(node).unwrap()))
        .collect();
    for density in [
        DensityMode::Compact,
        DensityMode::Regular,
        DensityMode::Comfortable,
        DensityMode::Intermediate30,
    ] {
        f.app.set_theme(Theme::dark_with_density(density));
        f.publish();
        f.frame();
        let geometry: Vec<_> = nodes
            .iter()
            .map(|&node| (f.tree.get_rect(node), f.tree.node(node).unwrap().layout_epoch))
            .collect();
        for theme in [Theme::light_with_density(density), Theme::dark_with_density(density)] {
            f.app.set_theme(theme);
            assert!(f.publish());
            for &node in &nodes {
                assert!(!f.tree.node(node).unwrap().dirty_layout, "palette-only change dirtied {node:?}");
            }
            assert!(f.frame().scene_built);
            assert_eq!(
                nodes
                    .iter()
                    .map(|&node| (f.tree.get_rect(node), f.tree.node(node).unwrap().layout_epoch))
                    .collect::<Vec<_>>(),
                geometry
            );
            assert_eq!(
                nodes
                    .iter()
                    .map(|&node| f.tree.concrete_mount(f.tree.widget_id_for_node(node).unwrap()))
                    .collect::<Vec<_>>(),
                mounts
            );
            assert_eq!(snapshot(&f), draft);
            assert_eq!(f.tree.resolve_widget(&handle), Ok(field));
            assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(owner));
            assert_eq!(f.domains.primary_state().keyboard_mode, crate::core::event::KeyboardAuthorityMode::Capture);
            assert_eq!(f.tree.composite_child(&f.tree.composite_editor_id(spin_owner).unwrap()), Some(spin_editor));
        }
    }
}

#[test]
fn desktop_light_selector_and_slider_cue_regions_match_in_both_authority_states() {
    use crate::{
        core::scene::Color as SceneColor,
        widgets::{checkbox::Checkbox, radio_group::RadioId, radio_group_widget::RadioGroup, slider::Slider, switch::Switch},
    };

    fn cues(nodes: &[SceneNode], colors: &[SceneColor], clips: &mut Vec<RectF>, result: &mut Vec<(RectF, f32, f32, Vec<RectF>)>) {
        for node in nodes {
            match node {
                SceneNode::RetainedFragment(fragment) => cues(&fragment.children, colors, clips, result),
                SceneNode::Clip(clip) => {
                    clips.push(clip.rect);
                    cues(&clip.children, colors, clips, result);
                    clips.pop();
                }
                SceneNode::BorderRect(border) if colors.contains(&border.border_color) => {
                    result.push((border.rect, border.border_width, border.radius, clips.clone()));
                }
                _ => {}
            }
        }
    }

    for scale in [1.0, 1.25, 1.5, 2.0] {
        let mut f = Mounted::new();
        f.retained = RetainedSceneTestHarness::new_at_scale(scale);
        let column = f.tree.children(f.root)[0];
        let row = f.tree.add_child(column, Box::new(Flex::row().with_spacing(12.0)), None, 0);
        let controls = [
            f.tree.add_child(row, Box::new(Checkbox::new()), None, 0),
            f.tree.add_child(row, Box::new(Switch::new()), None, 0),
            f.tree.add_child(row, Box::new(RadioGroup::new(&[RadioId(1)])), None, 0),
            f.tree.add_child(row, Box::new(Slider::new(0.0, 100.0)), None, 0),
        ];
        let mut router = EventRouter::new();
        f.frame();
        for control in controls {
            let owner = f.tree.widget_id_for_node(control).unwrap();
            router.request_focus_with_text_engine(&mut f.tree, owner, f.domains.primary_state_mut(), Some(&mut f.text));
            for captured in [false, true] {
                if captured {
                    router.enter_capture_with_text_engine(&mut f.tree, owner, control, f.domains.primary_state_mut(), Some(&mut f.text));
                }
                let mut reference = None;
                for theme in [Theme::dark(), Theme::light(), Theme::dark()] {
                    f.app.set_theme(theme);
                    f.publish();
                    f.frame();
                    let colors = [f.published.control_focus_color(false).into(), f.published.control_focus_color(true).into()];
                    let mut actual = Vec::new();
                    cues(&f.retained.local_fragment(owner).unwrap(), &colors, &mut Vec::new(), &mut actual);
                    assert!(!actual.is_empty(), "{control:?} at {scale}x has a real indicator cue");
                    if let Some(reference) = &reference {
                        assert_eq!(&actual, reference, "{control:?}, captured={captured}, scale={scale}");
                    } else {
                        reference = Some(actual);
                    }
                }
            }
            router.clear_focus_with_text_engine(&mut f.tree, f.domains.primary_state_mut(), Some(&mut f.text));
        }
    }
}

#[test]
fn hal425e_complete_theme_values_and_system_policy_are_independent() {
    let changes: &[fn(&mut Theme)] = &[
        |t| t.set_density(crate::core::theme::DensityMode::Compact),
        |t| t.button_material_policy = crate::core::appearance::ButtonMaterialPolicy::SdfV3,
        |t| t.geometry.button.padding_x += 1.0,
        |t| t.typography.selection_alpha += 0.1,
        |t| t.colors.plot.background = Color::from_hex(0x112233),
        |t| t.interaction.hover_delay_ms += 1,
        |t| t.styles.hover.max_alpha += 0.1,
        |t| t.spacing.s += 1.0,
        |t| t.padding.m += 1.0,
        |t| t.borders.b1 += 1.0,
        |t| t.radii.m += 1.0,
        |t| t.scrollbar_geom.hit_expansion += 1.0,
        |t| t.list_geom.row_height += 1.0,
        |t| t.shadows.elevation[2].far_alpha += 0.1,
        |t| t.focus_ring.alpha += 0.1,
        |t| t.tooltip.gap += 1.0,
    ];
    let mut f = Mounted::new();
    for change in changes {
        let mut next = f.published.clone();
        change(&mut next);
        assert_ne!(next, f.published);
        f.app.set_theme(next.clone());
        assert!(f.publish());
        assert_eq!(f.published, next);
        f.frame();
    }
    let same = f.published.clone();
    f.app.follow_system_theme(same.clone(), same.clone());
    assert!(f.app.is_system_theme());
    assert!(!f.publish());
    assert_eq!(f.app.system_color_scheme(), None);
    assert!(!f.app.observe_system_color_scheme(SystemColorScheme::Dark));
    assert!(!f.app.observe_system_color_scheme(SystemColorScheme::Light));
    let mut authored_dark = same.clone();
    authored_dark.colors.typography.primary = Color::from_hex(0x481C73);
    f.app.follow_system_theme(same.clone(), authored_dark.clone());
    assert!(!f.publish(), "changing only the unselected authored slot has no visual effect");
    assert!(!f.tree.node(f.root).unwrap().dirty_composition);
    assert!(f.app.observe_system_color_scheme(SystemColorScheme::Dark));
    assert!(f.publish());
    assert_eq!(f.published, authored_dark);
    assert!(!f.app.observe_system_color_scheme(SystemColorScheme::Dark));
    assert!(f.app.observe_system_color_scheme(SystemColorScheme::Light));
    assert!(f.publish());
    assert_eq!(f.published, same);
    f.app.set_theme(same);
    assert!(!f.app.is_system_theme());
    assert!(!f.publish());
    assert!(!f.app.observe_system_color_scheme(SystemColorScheme::Dark));
}

#[test]
fn hal425e_qualified_color_paint_and_real_metrics_use_existing_layout_owner() {
    let mut f = Mounted::new();
    let epochs = f.epochs();
    let custom_node = f.tree.resolve_widget(&f.custom).unwrap();
    let label_node = f.tree.resolve_widget(&f.label).unwrap();
    let allocation = f.tree.get_rect(custom_node).unwrap();
    let mut next = f.published.clone();
    next.colors.typography.primary = Color::from_hex(0xAB3921);
    let appearance = ManagedActionAppearance::from_theme(&next, ControlSkin::Outline, Padding::symmetric(12.0, 10.0), 40).unwrap();
    f.tree.update_widget(&f.custom, |widget, _| widget.set_appearance(appearance)).unwrap().unwrap();
    f.app.set_theme(next);
    assert!(f.publish());
    for (node, _) in &epochs {
        assert!(!f.tree.node(*node).unwrap().dirty_layout);
    }
    let frame = f.frame();
    assert!(frame.scene_built && frame.visual_changed);
    assert_eq!(f.epochs(), epochs, "no owner remeasured on the qualified geometry path");
    assert_eq!(f.tree.get_rect(custom_node).unwrap(), allocation);
    assert_eq!(
        f.tree
            .read_widget(&f.custom, |widget| widget.appearance_snapshot().unwrap().body().content_color())
            .unwrap(),
        Color::from_hex(0xAB3921)
    );
    fn has_text(nodes: &[SceneNode], color: Color) -> bool {
        nodes.iter().any(|node| match node {
            SceneNode::Text(value) => value.text == "Theme dependent text" && value.color == color.into(),
            SceneNode::Clip(value) => has_text(&value.children, color),
            SceneNode::Layer(value) => has_text(&value.children, color),
            SceneNode::RetainedFragment(value) => has_text(&value.children, color),
            _ => false,
        })
    }
    assert!(has_text(&frame.scene_root, Color::from_hex(0xAB3921)));
    let label_before = f.tree.get_rect(label_node).unwrap();
    let mut larger = f.published.clone();
    larger.typography.font_size *= 1.5;
    f.app.set_theme(larger);
    assert!(f.publish());
    assert!(f.tree.node(label_node).unwrap().dirty_layout);
    assert!(f.tree.node(f.root).unwrap().dirty_layout, "child requirements propagate through qualified ancestors");
    f.frame();
    assert!(f.tree.get_rect(label_node).unwrap().height > label_before.height);
    assert!(f.tree.node(custom_node).unwrap().layout_epoch > epochs.iter().find(|(node, _)| *node == custom_node).unwrap().1);
    f.tree.mark_layout_dirty(label_node);
    let mut paint = f.published.clone();
    paint.colors.typography.muted = Color::from_hex(0x143948);
    f.app.set_theme(paint);
    f.publish();
    assert!(f.tree.node(label_node).unwrap().dirty_layout, "the declaration cannot clear unrelated dirty work");
    f.frame();
}

struct UnqualifiedColorLayout {
    id:       WidgetInternalId,
    measures: Rc<Cell<u32>>,
}
impl WidgetDowncast for UnqualifiedColorLayout {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
impl Widget for UnqualifiedColorLayout {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> crate::core::layout::LayoutResult {
        self.measures.set(self.measures.get() + 1);
        crate::core::layout::LayoutResult::fit(
            constraints.constrain(Size::new(if cx.theme.colors.typography.primary == Color::from_hex(0x123456) { 180.0 } else { 60.0 }, 24.0)),
        )
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
}

#[test]
fn hal425e_unqualified_color_layout_and_adaptive_clearance_remain_conservative() {
    let mut f = Mounted::new();
    let parent = f.tree.parent(f.tree.resolve_widget(&f.label).unwrap()).unwrap();
    let measures = Rc::new(Cell::new(0));
    let node = f.tree.add_child(
        parent,
        Box::new(UnqualifiedColorLayout {
            id:       WidgetInternalId::new(),
            measures: measures.clone(),
        }),
        None,
        0,
    );
    let clearance = f.tree.add_child(parent, Box::new(Flex::row().with_scrollbar_content_clearance()), None, 0);
    f.frame();
    let before = measures.get();
    let old_width = f.tree.get_rect(node).unwrap().width;
    let mut theme = f.published.clone();
    theme.colors.typography.primary = Color::from_hex(0x123456);
    theme.scrollbar_geom.thickness += 12.0;
    f.app.set_theme(theme);
    f.publish();
    assert!(f.tree.node(node).unwrap().dirty_layout && f.tree.node(clearance).unwrap().dirty_layout);
    f.frame();
    assert!(measures.get() > before);
    assert!(f.tree.get_rect(node).unwrap().width > old_width);
    assert_eq!(f.tree.get_rect(clearance).unwrap().width, 2.0 * (f.published.scrollbar_geom.thickness + f.published.scrollbar_geom.hit_expansion));
}

#[test]
fn hal425e_legacy_toggle_uses_publication_and_pending_work_survives_idle_admission() {
    let mut f = Mounted::new();
    crate::runtime::builtins::register_builtin_actions(&mut f.app.registry);
    let handler = f.app.registry.legacy_action(crate::runtime::actions::ActionId(1)).unwrap().handler;
    handler(&mut f.app);
    assert!(f.app.theme_changed && f.app.theme.is_dark());
    assert!(f.publish());
    assert!(f.published.is_dark());
    let start = Instant::now();
    let mut ticker = EngineTicker::new(start);
    for elapsed in [0, 34, 68] {
        let frame = ticker.begin_frame_at(start + Duration::from_millis(elapsed));
        ticker.mark_rendered(frame.now);
    }
    let now = start + Duration::from_millis(69);
    assert!(ticker.should_throttle(now));
    f.app.set_theme(f.published.clone());
    if f.app.theme_changed {
        ticker.notify_reason(FrameReason::Forced);
    }
    assert!(!ticker.should_throttle(now));
    assert!(!f.publish());
    for source in [include_str!("run.rs"), include_str!("ui_loop.rs")] {
        assert!(source.contains("publish_pending_theme(&mut theme, &mut widget_tree"));
        let gate = source
            .find("if should_throttle_native_frame(")
            .or_else(|| source.rfind("if ticker.should_throttle(frame_time.now)"))
            .unwrap();
        assert!(source[..gate].rfind("app_root.context.theme_changed").is_some());
    }
}
