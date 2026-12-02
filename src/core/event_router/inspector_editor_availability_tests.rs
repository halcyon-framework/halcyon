use super::*;
use crate::core::event::{PointerButtonsState, TouchPhase};
use crate::core::paint::{Color, LAYER_OVERLAY};
use crate::core::scene::SceneNode;
use crate::core::widget::Widget;
use crate::widgets::{
    color_picker_field::ColorPickerField,
    spin_box::SpinBox,
    tag_input::{TagEntry, TagInput, TagInputPolicy, TagItem},
};

const POLICIES: [UiInteractionPolicy; 2] = [
    UiInteractionPolicy::NavigationAndCapture,
    UiInteractionPolicy::PointerDriven,
];

fn mounted<W: Widget + 'static>(f: &Fixture, node: NodeId) -> &W {
    f.tree
        .node(node)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref()
        .unwrap()
}

fn pointer_at(f: &mut Fixture, position: Point, state: RawButtonState) {
    f.input_time += Duration::from_secs(1);
    f.raw(RawInputEvent::PointerButton {
        window_id: WindowId::PRIMARY,
        time: f.input_time,
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        state,
        position,
    });
    f.drain();
}

fn contact(f: &mut Fixture, pos: Point, contact_id: u64, phase: TouchPhase) {
    f.input_time += Duration::from_millis(16);
    f.raw(RawInputEvent::Touch {
        window_id: WindowId::PRIMARY,
        time: f.input_time,
        contact_id,
        phase,
        pos,
    });
    f.drain();
}

fn availability(f: &mut Fixture, node: NodeId, enabled: bool) {
    let owner = f.owner(node);
    let mount = f.tree.concrete_mount(owner).unwrap();
    let rect = f.tree.get_absolute_paint_rect(node).unwrap();
    let peer_rect = f.tree.get_absolute_paint_rect(f.peer);
    f.tree.request_widget_enabled(node, enabled).unwrap();
    assert_eq!(f.settle(), [owner]);
    f.frame();
    let widget = f.tree.node(node).unwrap().widget.as_ref();
    assert_eq!(effective(widget).unwrap().enabled, enabled);
    assert_eq!(f.tree.concrete_mount(owner).as_ref(), Some(&mount));
    assert_eq!(f.tree.get_absolute_paint_rect(node), Some(rect));
    assert_eq!(f.tree.get_absolute_paint_rect(f.peer), peer_rect);
    assert_ne!(
        f.domains.primary_state().focus_manager.focused(),
        Some(owner)
    );
    assert_eq!(
        f.domains.primary_state().keyboard_mode,
        KeyboardAuthorityMode::Navigation
    );
    assert!(
        f.domains
            .primary_state()
            .pointer_capture_manager
            .active_pointers()
            .is_empty()
    );
    assert!(f.tree.active_composite_text_session(owner).is_none());
    let local = f.retained.local_fragment(owner).unwrap();
    let peer = f.retained.local_fragment(f.owner(f.peer)).unwrap();
    f.tree.request_widget_enabled(node, enabled).unwrap();
    assert!(f.settle().is_empty());
    f.frame();
    assert!(Arc::ptr_eq(
        &local,
        &f.retained.local_fragment(owner).unwrap()
    ));
    assert!(Arc::ptr_eq(
        &peer,
        &f.retained.local_fragment(f.owner(f.peer)).unwrap()
    ));
}

#[test]
fn disabled_input_foreground_tracks_effective_availability() {
    use crate::core::icon::IconId;
    use crate::core::theme::{ControlChromeState, Theme};
    use crate::widgets::combo_box::ComboBox;

    let icon = IconId::GLOBE;
    let icon_layers = crate::core::icons::builtin_registry().get(icon).unwrap().layers.len();
    for theme in [Theme::light(), Theme::dark()] {
        let mut f = Fixture::new(UiInteractionPolicy::NavigationAndCapture, false);
        let field = f.tree.add_child(
            f.root,
            Box::new(TextField::new().with_text("Name").with_leading_icon(icon).with_enabled(false)),
            None,
            0,
        );
        let mut add_combo = |value: &str, editable| {
            let mut combo = ComboBox::simple_with_values(vec![(value.into(), value.into())])
                .with_leading_icon(icon);
            combo.set_text_input_enabled(editable);
            combo.set_input_text(value.into()).unwrap();
            f.tree.add_child(f.root, Box::new(combo), None, 0)
        };
        let editable = add_combo("Project", true);
        let choice = add_combo("Priority", false);
        for node in [editable, choice] {
            f.tree.request_widget_enabled(node, false).unwrap();
        }
        assert_eq!(f.settle(), [f.owner(editable), f.owner(choice)]);
        let editor = mounted::<ComboBox>(&f, editable).composite_id().unwrap();
        let child = f.tree.composite_child(editor).unwrap();
        f.frame_with_theme(&theme);

        let owners = [field, editable, child, choice];
        let mounted_geometry = |f: &Fixture| {
            owners.map(|node| {
                let owner = f.owner(node);
                (f.tree.concrete_mount(owner).unwrap(), f.tree.get_absolute_paint_rect(node).unwrap())
            })
        };
        let initial_geometry = mounted_geometry(&f);
        let check = |f: &Fixture, enabled| {
            let (state, expected_color) = if enabled {
                (ControlChromeState::Idle, theme.colors.typography.primary)
            } else {
                (ControlChromeState::Disabled, theme.colors.typography.muted)
            };
            let color = theme.input_chrome(state).chrome.content_color;
            assert_eq!(color, expected_color);
            assert_eq!(mounted_geometry(f), initial_geometry);
            for node in owners {
                let widget = f.tree.node(node).unwrap().widget.as_ref();
                assert_eq!(
                    effective(widget).unwrap().enabled,
                    enabled,
                    "{} availability",
                    widget.debug_type_name(),
                );
            }
            assert_eq!(mounted::<TextField>(f, field).text(), "Name");
            assert_eq!(mounted::<TextField>(f, child).text(), "Project");
            assert_eq!(mounted::<ComboBox>(f, editable).input_text(), "Project");
            assert_eq!(mounted::<ComboBox>(f, choice).input_text(), "Priority");
            for (node, value, icons, chevrons) in [
                (field, Some("Name"), icon_layers, 0),
                (editable, None, icon_layers, 1),
                (child, Some("Project"), 0, 0),
                (choice, Some("Priority"), icon_layers, 1),
            ] {
                let (mut text, mut filled, mut stroked) = (0, 0, 0);
                visit(&f.retained.local_fragment(f.owner(node)).unwrap(), &mut |node| match node {
                    SceneNode::Text(run) if !run.text.is_empty() => {
                        assert_eq!(Some(run.text.as_str()), value);
                        assert_eq!(run.color, color.into(), "value color: {:?}", run.text);
                        text += 1;
                    }
                    SceneNode::Path(path) => {
                        assert_eq!(path.color, color.into(), "icon or chevron color for {value:?}");
                        if path.is_stroke {
                            stroked += 1;
                        } else {
                            filled += 1;
                        }
                    }
                    _ => {}
                });
                assert_eq!(
                    (text, filled, stroked),
                    (usize::from(value.is_some()), icons, chevrons),
                );
            }
        };
        check(&f, false);
        for enabled in [true, false, true] {
            for node in [field, editable, choice] {
                f.tree.request_widget_enabled(node, enabled).unwrap();
            }
            assert_eq!(f.settle(), [f.owner(field), f.owner(editable), f.owner(choice)]);
            f.frame_with_theme(&theme);
            check(&f, enabled);
        }
    }
}

#[test]
fn inspector_spin_box_availability_retires_delegation_and_touch() {
    for policy in POLICIES {
        let mut f = Fixture::new(policy, false);
        let emissions = Rc::new(Cell::new(0));
        let sink = Rc::clone(&emissions);
        let spin = SpinBox::new()
            .with_value(30)
            .with_step(15)
            .on_value_changed(move |_| sink.set(sink.get() + 1));
        let node = f.tree.add_child(f.root, Box::new(spin), None, 0);
        f.frame();
        let owner = f.owner(node);
        let rect = f.tree.get_absolute_paint_rect(node).unwrap();
        let center = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
        let increment = Point::new(rect.right() - 4.0, center.y);
        f.route(FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: center,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 2,
        });
        f.route(FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: center,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
        });
        f.text("145");
        let (editor, _) = f.tree.active_composite_text_session(owner).unwrap();
        assert_eq!(
            f.tree.composite_editor_snapshot(&editor).unwrap().text,
            "145"
        );
        f.tree
            .node_mut(node)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<SpinBox>()
            .unwrap()
            .set_value(60);
        let sessions = f
            .domains
            .primary_state()
            .gesture_registry
            .active_pointers()
            .len();
        contact(&mut f, increment, 1, TouchPhase::Started);
        assert_eq!(
            f.domains
                .primary_state()
                .gesture_registry
                .active_pointers()
                .len(),
            sessions + 1
        );
        availability(&mut f, node, false);
        assert_eq!(mounted::<SpinBox>(&f, node).value(), 60);
        assert!(!mounted::<SpinBox>(&f, node).focusable());
        assert!(!mounted::<SpinBox>(&f, node).capture_eligible());
        pointer_at(&mut f, increment, RawButtonState::Pressed);
        pointer_at(&mut f, increment, RawButtonState::Released);
        f.wheel(node);
        f.text("denied");
        f.key(KeyCode::Enter, KeyState::Down, false);
        f.key(KeyCode::Enter, KeyState::Up, false);
        assert_eq!(emissions.get(), 0);
        availability(&mut f, node, true);
        contact(&mut f, increment, 1, TouchPhase::Ended);
        assert_eq!(mounted::<SpinBox>(&f, node).value(), 60);
        assert_eq!(emissions.get(), 0);
        contact(&mut f, increment, 2, TouchPhase::Started);
        contact(&mut f, increment, 2, TouchPhase::Ended);
        assert_eq!(mounted::<SpinBox>(&f, node).value(), 75);
        assert_eq!(emissions.get(), 1);
    }
}

#[test]
fn inspector_tag_input_availability_retires_popup_scrollbar_and_preserves_entries() {
    use crate::core::theme::Theme;

    for policy in POLICIES {
        let mut f = Fixture::new(policy, false);
        let changes = Rc::new(Cell::new(0));
        let sink = Rc::clone(&changes);
        let tags = TagInput::new()
            .with_items(
                (1..=24)
                    .map(|id| TagItem {
                        id,
                        label: format!("Tag {id}"),
                        group: None,
                        enabled: true,
                    })
                    .collect(),
            )
            .with_selection(&[2])
            .with_policy(TagInputPolicy::ToggleOnly)
            .on_change(move |_| sink.set(sink.get() + 1));
        let node = f.tree.add_child(f.root, Box::new(tags), None, 0);
        f.frame();
        f.click(node);
        f.frame();
        let owner = f.owner(node);
        assert!(mounted::<TagInput>(&f, node).wants_scroll());
        assert!(f.tree.active_composite_text_session(owner).is_some());
        let mut thumb = None;
        visit(&f.retained.overlay_fragment(owner).unwrap(), &mut |node| {
            if let SceneNode::Rect(node) = node
                && node.z_index == LAYER_OVERLAY + 4
                && node.color == Theme::light().colors.scrollbars.thumb.into()
            {
                thumb = Some(node.rect);
            }
        });
        let thumb = thumb.expect("live TagInput scrollbar thumb");
        let press = Point::new(thumb.x + thumb.width * 0.5, thumb.y + thumb.height * 0.5);
        pointer_at(&mut f, press, RawButtonState::Pressed);
        assert_eq!(
            f.domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE),
            Some(owner)
        );
        availability(&mut f, node, false);
        assert!(f.retained.overlay_fragment(owner).unwrap().is_empty());
        assert!(!mounted::<TagInput>(&f, node).focusable());
        assert!(!mounted::<TagInput>(&f, node).capture_eligible());
        f.click(node);
        f.wheel(node);
        f.text("denied");
        assert_eq!(
            mounted::<TagInput>(&f, node).committed_entries(),
            [TagEntry::Item(2)]
        );
        assert_eq!(changes.get(), 0);
        availability(&mut f, node, true);
        pointer_at(&mut f, press, RawButtonState::Released);
        assert!(f.retained.overlay_fragment(owner).unwrap().is_empty());
        f.click(node);
        f.frame();
        assert!(mounted::<TagInput>(&f, node).wants_scroll());
        let rect = f.tree.get_absolute_paint_rect(node).unwrap();
        // ToggleOnly still uses the single dropdown affordance after re-enable.
        let content = Point::new(rect.right() - 30.0, rect.y + rect.height * 0.5);
        pointer_at(&mut f, content, RawButtonState::Pressed);
        pointer_at(&mut f, content, RawButtonState::Released);
        assert_eq!(
            mounted::<TagInput>(&f, node).committed_entries(),
            [TagEntry::Item(2)]
        );
        assert_eq!(changes.get(), 0);
    }
}

#[test]
fn color_picker_field_swatch_tracks_density_and_constraints() {
    use crate::core::icon::IconRegistry;
    use crate::core::theme::{DensityMode, Theme};

    for density in [DensityMode::Compact, DensityMode::Regular,
        DensityMode::Intermediate30, DensityMode::Comfortable]
    {
        let theme = Theme::light_with_density(density);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::row()), None, 0);
        let field = tree.add_child(root, Box::new(TextField::new().with_text("Color")), None, 0);
        let color = Color::from_hex(0x527ba6);
        let swatch = tree.add_child(root, Box::new(ColorPickerField::new().with_color(color)), None, 0);
        let mut text = FontManagerTextEngine::new();
        let domains = InteractionDomains::new();
        let icons = IconRegistry::new(&[]);
        let mut frame = RetainedSceneTestHarness::new();
        frame.frame_with_appearance(&mut tree, root, Constraints::loose(Size::new(300.0, 100.0)),
            &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        let height = tree.get_absolute_paint_rect(field).unwrap().height;
        assert_eq!(height, theme.geometry.button.height);
        assert_eq!(tree.get_absolute_paint_rect(swatch).unwrap().height, height);

        let mut custom = theme.clone();
        custom.geometry.color_picker.swatch_height = 37.0;
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ColorPickerField::new().with_color(color)), None, 0);
        let owner = tree.widget_id_for_node(root).unwrap();
        let mut frame = RetainedSceneTestHarness::new();
        for expected in [37.0, 19.0] {
            frame.frame_with_appearance(&mut tree, root, Constraints::loose(Size::new(300.0, expected)),
                &custom, &mut text, &icons, &domains, WindowId::PRIMARY);
            let rect = tree.get_absolute_paint_rect(root).unwrap();
            assert_eq!(rect.height, expected);
            let widget = tree.node(root).unwrap().widget().as_any().downcast_ref::<ColorPickerField>().unwrap();
            assert!(widget.hex_string().eq_ignore_ascii_case("#527BA6"));
            let local = frame.local_fragment(owner).unwrap();
            assert!(local.iter().any(|node| matches!(node, SceneNode::RoundedRect(fill)
                if fill.rect == rect && fill.color == widget.color().into())));
        }
    }
}

#[test]
fn inspector_color_picker_field_availability_cancels_drag_to_latest_projection() {
    for policy in POLICIES {
        let mut f = Fixture::new(policy, false);
        let commits = Rc::new(Cell::new(0));
        let sink = Rc::clone(&commits);
        let cancels = Rc::new(Cell::new(0));
        let mut color = ColorPickerField::new().with_color(Color::from_hex(0x527BA6));
        color.set_on_committed(move |_| sink.set(sink.get() + 1));
        let sink = cancels.clone(); color.set_on_cancelled(move || sink.set(sink.get() + 1));
        let node = f.tree.add_child(f.root, Box::new(color), None, 0);
        f.frame();
        f.click(node);
        f.frame();
        let owner = f.owner(node);
        assert_eq!(
            f.domains.primary_state().keyboard_mode,
            KeyboardAuthorityMode::Capture
        );
        let mut popup = None;
        visit(&f.retained.overlay_fragment(owner).unwrap(), &mut |node| {
            if let SceneNode::RoundedRect(node) = node
                && node.z_index == LAYER_OVERLAY + 1
            {
                popup = Some(node.rect);
            }
        });
        let popup = popup.expect("mounted color popup");
        let press = Point::new(popup.x + 24.0, popup.y + 24.0);
        pointer_at(&mut f, press, RawButtonState::Pressed);
        assert_eq!(
            f.domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE),
            Some(owner)
        );
        let projected = Color::from_hex(0x719E52);
        f.tree
            .node_mut(node)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ColorPickerField>()
            .unwrap()
            .set_color(projected);
        let projected_hex = mounted::<ColorPickerField>(&f, node).hex_string();
        f.route(FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: Point::new(press.x + 20.0, press.y + 20.0),
            delta: (20.0, 20.0),
            device: PointerDevice::Mouse,
            buttons: PointerButtonsState {
                primary: true,
                ..Default::default()
            },
        });
        assert_ne!(
            mounted::<ColorPickerField>(&f, node).hex_string(),
            projected_hex
        );
        availability(&mut f, node, false);
        assert_eq!(cancels.get(), 0, "availability retirement is silent");
        assert!(f.retained.overlay_fragment(owner).unwrap().is_empty());
        assert!(!mounted::<ColorPickerField>(&f, node).focusable());
        assert!(!mounted::<ColorPickerField>(&f, node).capture_eligible());
        pointer_at(&mut f, press, RawButtonState::Released);
        f.click(node);
        f.wheel(node);
        f.text("denied");
        assert_eq!(
            mounted::<ColorPickerField>(&f, node).hex_string(),
            projected_hex
        );
        assert_eq!(commits.get(), 0);
        availability(&mut f, node, true);
        f.frame();
        assert!(f.retained.overlay_fragment(owner).unwrap().is_empty());
        f.click(node);
        f.frame();
        assert!(!f.retained.overlay_fragment(owner).unwrap().is_empty());
        assert_eq!(
            mounted::<ColorPickerField>(&f, node).hex_string(),
            projected_hex
        );
        assert_eq!(commits.get(), 0);

        let swatch = Point::new(press.x + 47.0, press.y + 42.0);
        pointer_at(&mut f, swatch, RawButtonState::Pressed);
        pointer_at(&mut f, swatch, RawButtonState::Released);
        let chosen = mounted::<ColorPickerField>(&f, node).hex_string();
        assert_ne!(chosen, projected_hex);
        f.frame();
        let mut ok = None;
        visit(&f.retained.overlay_fragment(owner).unwrap(), &mut |node| {
            if let SceneNode::Text(text) = node && text.text == "OK" {
                assert!(text.backgrounds.is_empty());
                ok = Some(Point::new(text.position.x + 2.0, text.position.y + 2.0));
            }
        });
        let ok = ok.expect("the mounted popup has a real OK button");
        pointer_at(&mut f, ok, RawButtonState::Pressed);
        assert_eq!(commits.get(), 1, "OK retains immediate pointer-down commit");
        pointer_at(&mut f, ok, RawButtonState::Released);
        f.frame();
        assert_eq!(commits.get(), 1);
        assert_eq!(cancels.get(), 0);
        assert!(f.retained.overlay_fragment(owner).unwrap().is_empty());
        assert_eq!(mounted::<ColorPickerField>(&f, node).hex_string(), chosen);
    }
}

#[test]
fn color_picker_material_routed_preview_hover_commit_and_revert() {
    use crate::core::theme::Theme;
    for theme in [Theme::light(), Theme::dark()] {
        for policy in POLICIES {
            let mut f = Fixture::new(policy, false);
            let commits = Rc::new(Cell::new(0));
            let cancels = Rc::new(Cell::new(0));
            let mut color = ColorPickerField::new().with_color(Color::from_hex(0xe3a322));
            let sink = commits.clone(); color.set_on_committed(move |_| sink.set(sink.get() + 1));
            let sink = cancels.clone(); color.set_on_cancelled(move || sink.set(sink.get() + 1));
            let node = f.tree.add_child(f.root, Box::new(color), None, 0);
            f.frame_with_theme(&theme);
            let owner = f.owner(node);
            let mount = f.tree.concrete_mount(owner).unwrap();
            let trigger = f.tree.get_absolute_paint_rect(node).unwrap();
            let mut baseline = mounted::<ColorPickerField>(&f, node).hex_string();
            for operation in ["Cancel", "Escape", "Outside", "OK"] {
                f.click(node);
                f.frame_with_theme(&theme);
                let mut popup = None;
                let mut target = None;
                visit(&f.retained.overlay_fragment(owner).unwrap(), &mut |node| match node {
                    SceneNode::RoundedRect(n) if n.z_index == LAYER_OVERLAY + 1 => popup = Some(n.rect),
                    SceneNode::Text(n) if n.text == operation => {
                        assert!(n.backgrounds.is_empty());
                        target = Some(Point::new(n.position.x + 2.0, n.position.y + 2.0));
                    }
                    _ => {}
                });
                let popup = popup.unwrap();
                let geom = &theme.geometry.color_picker;
                let origin = Point::new(popup.x + geom.popup_padding, popup.y + geom.popup_padding);
                for pos in [Point::new(origin.x + geom.sv_size * 0.6, origin.y + geom.sv_size * 0.4),
                    Point::new(origin.x + geom.sv_size * 0.7, origin.y + geom.sv_size + geom.strip_gap + geom.hue_strip_height * 0.5)] {
                    pointer_at(&mut f, pos, RawButtonState::Pressed);
                    pointer_at(&mut f, pos, RawButtonState::Released);
                }
                let preview = mounted::<ColorPickerField>(&f, node).hex_string();
                assert_ne!(preview, baseline);
                assert_eq!(commits.get(), 0, "preview and release never commit");
                if let Some(target) = target {
                    f.route(FusedInputEvent::PointerMove {
                        window_id: WindowId::PRIMARY, time: Instant::now(), pos: target,
                        delta: (0.0, 0.0), device: PointerDevice::Mouse, buttons: PointerButtonsState::default(),
                    });
                    f.frame_with_theme(&theme);
                    assert_eq!(mounted::<ColorPickerField>(&f, node).hex_string(), preview);
                    let mut hovered_face = false;
                    let recipe = theme.date_time_popup_operation_recipe(operation == "OK", crate::core::theme::ControlChromeState::Hovered);
                    visit(&f.retained.overlay_fragment(owner).unwrap(), &mut |node| {
                        if let SceneNode::GradientRect(n) = node && n.rect.contains(target)
                            && n.gradient.stops == recipe.face.stops { hovered_face = true; }
                    });
                    assert!(hovered_face, "the actual operation owns its local hover face");
                    pointer_at(&mut f, target, RawButtonState::Pressed);
                    assert_eq!(commits.get(), usize::from(operation == "OK"), "immediate down semantics");
                    pointer_at(&mut f, target, RawButtonState::Released);
                } else if operation == "Escape" {
                    f.key(KeyCode::Escape, KeyState::Down, false);
                    f.key(KeyCode::Escape, KeyState::Up, false);
                } else {
                    let outside = Point::new(490.0, 440.0);
                    assert!(!popup.contains(outside));
                    pointer_at(&mut f, outside, RawButtonState::Pressed);
                    pointer_at(&mut f, outside, RawButtonState::Released);
                }
                f.frame_with_theme(&theme);
                assert!(f.retained.overlay_fragment(owner).unwrap().is_empty());
                assert_eq!(cancels.get(), if operation == "OK" { 3 } else {
                    ["Cancel", "Escape", "Outside"].iter().position(|v| *v == operation).unwrap() + 1
                });
                if operation == "OK" { baseline = preview; }
                assert_eq!(mounted::<ColorPickerField>(&f, node).hex_string(), baseline);
                assert_eq!(f.tree.concrete_mount(owner), Some(mount.clone()));
                assert_eq!(f.tree.get_absolute_paint_rect(node), Some(trigger));
                let quiet = f.frame_with_theme(&theme);
                assert!(!quiet.scene_built && !quiet.needs_next_frame);
            }
        }
    }
}
