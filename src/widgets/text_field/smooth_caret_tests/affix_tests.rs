use super::*;
use std::{cell::RefCell, rc::Rc};

fn texts(nodes: &[SceneNode], clip: Option<RectF>, output: &mut Vec<(crate::core::scene::TextNode, RectF)>) {
    for node in nodes {
        match node {
            SceneNode::Text(text) => output.push((text.clone(), clip.expect("field text has an actual clip"))),
            SceneNode::Clip(node) => texts(&node.children, clip.map_or(Some(node.rect), |clip| clip.intersection(&node.rect)), output),
            SceneNode::RetainedFragment(node) => texts(&node.children, clip, output),
            _ => {}
        }
    }
}

fn click(f: &mut Fixture, position: crate::core::math::Point) {
    use crate::core::event::PointerDevice;

    f.route(FusedInputEvent::PointerDown {
        window_id:   WindowId::PRIMARY,
        time:        f.time,
        pos:         position,
        device:      PointerDevice::Mouse,
        button:      PointerButton::Primary,
        click_count: 1,
    });
    f.route(FusedInputEvent::PointerUp {
        window_id: WindowId::PRIMARY,
        time:      f.time,
        pos:       position,
        device:    PointerDevice::Mouse,
        button:    PointerButton::Primary,
    });
}

fn composition(f: &mut Fixture, event: ImeEvent) {
    use crate::core::event_router::browser_text::{BrowserTextAction, BrowserTextTarget};

    let (target, projection) = BrowserTextTarget::qualify(&f.tree, &f.domains, WindowId::PRIMARY, f.root).unwrap();
    assert!(
        f.router
            .route_browser_text(&mut f.tree, &mut f.domains, f.root, &target, &projection, &BrowserTextAction::Composition(event), &mut f.text)
            .is_some()
    );
}

#[test]
fn text_field_affix_storage_is_absent_and_reuses_its_optional_runs() {
    use std::mem::size_of;

    assert_eq!(size_of::<Option<Box<AffixRuns>>>(), size_of::<usize>());
    assert!(size_of::<AffixGeometry>() <= size_of::<usize>() + size_of::<[f32; 4]>());
    assert!(size_of::<AffixGeometry>() < size_of::<GlyphRun>());
    println!("affix geometry={} bytes, GlyphRun={} bytes", size_of::<AffixGeometry>(), size_of::<GlyphRun>());

    let mut f = Fixture::with_field(TextField::new().with_text("4.2"));
    assert!(f.field().affix_geometry.runs.is_none());
    f.tick(0.01);
    assert!(f.field().affix_geometry.runs.is_none());
    assert!(!f.field_mut().set_affixes(TextAffixes::default()).unwrap());
    assert!(f.field().affix_geometry.runs.is_none());

    assert!(f.field_mut().set_affixes(TextAffixes::new("≈", "ms").unwrap()).unwrap());
    f.tick(0.02);
    let storage = f.field().affix_geometry.runs.as_deref().unwrap() as *const AffixRuns;
    let prefix = f.field().affixes().prefix.as_ptr();
    assert!(!f.field_mut().set_affixes(TextAffixes::new("≈", "ms").unwrap()).unwrap());
    f.tick(0.03);
    assert_eq!(f.field().affix_geometry.runs.as_deref().unwrap() as *const AffixRuns, storage);
    assert_eq!(f.field().affixes().prefix.as_ptr(), prefix);
    f.width += 20.0;
    f.tree.mark_subtree_dirty(f.root);
    f.tick(0.04);
    assert_eq!(f.field().affix_geometry.runs.as_deref().unwrap() as *const AffixRuns, storage);
    assert!(f.field_mut().clear_affixes());
    f.tick(0.05);
    assert!(f.field().affix_geometry.runs.is_none());
}

#[test]
fn text_field_affix_range_replacement_uses_the_editable_width_and_tight_inset() {
    for width in [100.0, 8.0] {
        let source = "1234567";
        let field = TextField::new()
            .with_text(source)
            .with_text_align(TextAlign::Left)
            .with_affixes(TextAffixes::new("", "seconds").unwrap())
            .unwrap();
        let mut f = Fixture::with_field(field);
        f.width = width;
        f.tree.mark_subtree_dirty(f.root);
        f.tick(0.001);
        f.key(KeyCode::Home, Modifiers::default());
        f.key(
            KeyCode::End,
            Modifiers {
                shift: true,
                ..Default::default()
            },
        );
        f.tick(0.002);
        f.tick(0.003);
        let rect = f.tree.get_rect(f.field).unwrap();
        let viewport = f.field().text_viewport(rect);
        let space = f.field().smooth_caret.range_origin.expect("qualified selection origin").space;
        assert_eq!(space.viewport_width, viewport.width);
        assert!(viewport.width >= f.theme.typography.caret_thickness);
        let run = f.theme.ui_body(f.field().state.layout_cache.font_size()).shape(&mut f.text, source);
        assert!(run.width > viewport.width, "the value actually overflows its own viewport");
        if width == 100.0 {
            assert!(f.field().affix_geometry.suffix().is_some());
            assert!(space.viewport_width < rect.width - f.field().padding_x * 2.0);
        } else {
            assert!(f.field().affix_geometry.inset < f.field().padding_x);
            assert!(rect.width - f.field().padding_x * 2.0 < 0.0);
        }

        f.key(KeyCode::Backspace, Modifiers::default());
        assert_eq!(f.field().text(), "");
        f.tick(0.01);
        f.tick(0.2);
        f.insert("23.5");
        assert_eq!(f.field().text(), "23.5");
        f.tick(0.21);
        f.tick(0.4);
        assert_eq!(f.field().affixes().suffix, "seconds");
        assert!(f.painted_x().is_finite());
        assert!((f.painted_x() - f.canonical_x()).abs() < 0.01);
    }
}

#[test]
fn text_field_affix_routed_replacement_keeps_document_selection_history_and_ime() {
    for theme in [Theme::dark(), Theme::light()] {
        let changed = Rc::new(RefCell::new(Vec::new()));
        let sink = changed.clone();
        let mut field = TextField::new()
            .with_text("12.5")
            .with_text_align(TextAlign::Right)
            .with_affixes(TextAffixes::new("≈", "ms").unwrap())
            .unwrap();
        field.set_on_change(move |text| sink.borrow_mut().push(text.to_owned()));
        let mut f = Fixture::with_field(field);
        f.theme = theme;
        f.width = 180.0;
        f.tree.mark_subtree_dirty(f.root);
        f.tick(0.01);
        f.insert("6");
        f.tick(0.02);
        f.key(
            KeyCode::Left,
            Modifiers {
                shift: true,
                ..Default::default()
            },
        );
        let before = (f.field().state.document.version(), f.field().selection().clone(), f.field().cursor_pos());
        let mount = f.tree.concrete_mount(f.owner).unwrap();
        assert!(f.field().state.undo_history.can_undo());
        assert_eq!(f.field().browser_text_projection().unwrap().value, "12.56");
        assert_eq!(f.field().browser_clipboard_selection(false), Some("6"));

        assert!(f.field_mut().set_affixes(TextAffixes::new("about", "seconds").unwrap()).unwrap());
        assert!(f.field().affix_content_dirty);
        f.tick(0.03);
        assert_eq!((f.field().state.document.version(), f.field().selection().clone(), f.field().cursor_pos()), before);
        assert_eq!(f.tree.concrete_mount(f.owner), Some(mount));
        assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        assert_eq!(changed.borrow().as_slice(), ["12.56"]);
        assert!(!f.field_mut().set_affixes(TextAffixes::new("about", "seconds").unwrap()).unwrap());
        assert!(!f.field().affix_content_dirty);
        for invalid in ["\n", "\r", "\t", "\u{2028}", "\u{2029}"] {
            let pair = TextAffixes {
                prefix: "valid".into(),
                suffix: invalid.into(),
            };
            assert!(f.field_mut().set_affixes(pair).is_err());
            assert_eq!(f.field().affixes().suffix, "seconds");
            assert!(!f.field().affix_content_dirty);
        }

        composition(
            &mut f,
            ImeEvent::PreEdit {
                text:   "x".into(),
                cursor: None,
            },
        );
        assert!(f.field().state.is_composing());
        assert!(f.field_mut().set_affixes(TextAffixes::new("", "s").unwrap()).unwrap());
        f.tick(0.04);
        assert!(f.field().state.is_composing());
        composition(&mut f, ImeEvent::Cancel);
        assert_eq!(f.field().text(), "12.56");

        for (redo, expected, time) in [(false, "12.5", 0.05), (true, "12.56", 0.06)] {
            f.route(FusedInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time:      f.time,
                text:      "z".into(),
                modifiers: Modifiers {
                    meta: cfg!(target_os = "macos"),
                    ctrl: !cfg!(target_os = "macos"),
                    shift: redo,
                    ..Default::default()
                },
            });
            assert_eq!(f.field().text(), expected);
            assert_eq!(f.field().affixes().suffix, "s");
            f.tick(time);
            assert!((f.painted_x() - f.canonical_x()).abs() < 0.01);
        }
        assert_eq!(changed.borrow().as_slice(), ["12.56", "12.5", "12.56"]);

        assert!(f.field_mut().clear_affixes());
        f.tick(0.07);
        assert!(!f.field_mut().clear_affixes());
        assert_eq!(f.field().text(), "12.56");
    }
}

#[test]
fn text_field_affix_layout_paint_pointer_and_pressure_share_one_viewport() {
    for theme in [Theme::dark(), Theme::light()] {
        for alignment in [TextAlign::Left, TextAlign::Center, TextAlign::Right] {
            let field = TextField::new()
                .with_text("12.5")
                .with_text_align(alignment)
                .with_leading_icon(crate::core::icon::IconId::SEARCH)
                .with_affixes(TextAffixes::new("≈", "ms").unwrap())
                .unwrap();
            let mut f = Fixture::with_field(field);
            f.theme = theme.clone();
            f.width = 180.5;
            f.harness = RetainedSceneTestHarness::new_at_scale(1.25);
            f.tree.mark_subtree_dirty(f.root);
            f.tick(0.01);
            let local = f.tree.get_rect(f.field).unwrap();
            let viewport = f.field().text_viewport(RectF::new(0.0, 0.0, local.width, local.height));
            assert!(viewport.width > 0.0 && viewport.x > f.field().leading_width);
            let mut painted = Vec::new();
            texts(&f.harness.local_fragment(f.owner).unwrap(), None, &mut painted);
            let value = painted.iter().find(|(text, _)| text.text == "12.5").expect("actual value run");
            let unit = painted.iter().find(|(text, _)| text.text == "ms").expect("complete suffix run");
            let prefix = painted.iter().find(|(text, _)| text.text == "≈").expect("complete prefix run");
            let unit_run = f.theme.ui_body((f.theme.typography.font_size - 1.0).max(10.0)).shape(&mut f.text, "ms");
            let value_run = f
                .theme
                .ui_text(f.theme.typography.input_font_size, f.field().editor_font)
                .shape(&mut f.text, "12.5");
            assert!(prefix.1.right() <= viewport.x && viewport.right() <= unit.1.x);
            assert!(unit.0.position.x + unit_run.width <= unit.1.right() + 0.02);
            assert!((value.0.position.y + value_run.ascent - unit.0.position.y - unit_run.ascent).abs() < 0.02);
            assert!(unit.1.intersection(&viewport).is_none());

            let rect = f.tree.get_absolute_paint_rect(f.field).unwrap();
            click(&mut f, crate::core::math::Point::new(rect.x + 1.0, rect.center().y));
            assert_eq!(f.field().cursor_pos(), 0);
            click(&mut f, crate::core::math::Point::new(rect.right() - 1.0, rect.center().y));
            assert_eq!(f.field().cursor_pos(), 4);
            assert_eq!(f.field().text(), "12.5");
            assert!(
                f.field_mut()
                    .set_affixes(TextAffixes::new("a deliberately long prefix", "ms").unwrap())
                    .unwrap()
            );
            f.width = f.field().padding_x * 2.0
                + f.field().leading_width
                + unit_run.width
                + f.theme.geometry.text_field.padding_x
                + f.theme.typography.caret_thickness
                + 0.5;
            f.tree.mark_subtree_dirty(f.root);
            f.tick(0.02);
            assert!(f.field().affix_geometry.prefix().is_none());
            assert!(f.field().affix_geometry.suffix().is_some());
            f.width = 8.0;
            f.tree.mark_subtree_dirty(f.root);
            f.tick(0.03);
            assert!(f.field().affix_geometry.prefix().is_none() && f.field().affix_geometry.suffix().is_none());
            assert!(f.field().text_viewport(RectF::new(0.0, 0.0, 8.0, 26.0)).width >= f.theme.typography.caret_thickness);
            assert_eq!(f.field().affixes().suffix, "ms");
        }
    }
}

#[test]
fn text_field_affix_unbounded_password_measurement_uses_only_visible_mask_slots() {
    use crate::core::rect_authority::LayoutAuthorityGuard;

    for theme in [Theme::dark(), Theme::light()] {
        let mut text = FontManagerTextEngine::new();
        let mut tree = WidgetTree::new();

        for password in [true, false] {
            let make_field = || {
                TextField::new()
                    .with_password(password)
                    .with_text_align(TextAlign::Right)
                    .with_leading_icon(crate::core::icon::IconId::SEARCH)
                    .with_affixes(TextAffixes::new("Lead", "units").unwrap())
                    .unwrap()
            };
            let mut narrow = make_field();
            let mut wide = make_field();
            let mut previous_width = None;

            for count in [16, 24] {
                let raw = ["i".repeat(count), "W".repeat(count)];
                let font = theme.ui_text(theme.typography.input_font_size, narrow.editor_font);
                let raw_widths = [font.shape(&mut text, &raw[0]).width, font.shape(&mut text, &raw[1]).width];
                assert!(raw_widths[1] > raw_widths[0] * 2.0, "different raw glyph advances are real");
                let mask_width = font.shape(&mut text, PASSWORD_MASK_TEXT).width * count as f32;
                let mut widths = Vec::new();

                for (index, field) in [&mut narrow, &mut wide].into_iter().enumerate() {
                    let version = field.state.document.version();
                    field.set_text(&raw[index]);
                    assert!(field.state.document.version() > version);
                    assert!(field.layout_dirty.get());
                    let natural = {
                        let _guard = LayoutAuthorityGuard::enter();
                        let mut cx = LayoutContext::new(&mut tree, &mut text, &theme);
                        field.layout(&mut cx, Constraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY), &[]).size
                    };
                    assert!(!field.layout_dirty.get());
                    assert!(!field.state.layout_cache.needs_rebuild(field.state.document.version(), field.last_layout_width));
                    assert!(field.state.layout_cache.is_fresh_for_doc_len(raw[index].len()));
                    assert_eq!(field.password_cluster_count(), count);
                    assert!(natural.width.is_finite() && natural.height.is_finite());
                    assert!(field.leading_width > 0.0, "the complete icon has its reservation");
                    assert_eq!(field.affix_geometry.prefix().unwrap().text, "Lead");
                    assert_eq!(field.affix_geometry.suffix().unwrap().text, "units");
                    let value_width = if password { mask_width } else { raw_widths[index] };
                    let viewport = field.text_viewport(RectF::new(0.0, 0.0, natural.width, natural.height));
                    assert!(viewport.width + 0.02 >= value_width + theme.typography.caret_thickness);
                    let reserved = field.padding_x * 2.0
                        + field.leading_width
                        + field.affix_geometry.prefix().unwrap().width
                        + field.affix_geometry.suffix().unwrap().width
                        + theme.geometry.text_field.padding_x * 2.0;
                    assert!((natural.width - reserved - value_width - theme.typography.caret_thickness).abs() < 0.02);
                    widths.push(natural.width);
                }

                if password {
                    assert!((widths[0] - widths[1]).abs() < 0.02, "identical outward masks have equal natural allowances");
                } else {
                    assert!(widths[1] > widths[0], "unmasked text keeps its full natural advance");
                }

                if let Some(previous) = previous_width {
                    assert!(widths[0] > previous, "a second unbounded layout measures the changed document");
                }
                previous_width = Some(widths[0]);
            }
        }
    }
}

#[test]
fn text_affix_natural_placeholder_mask_and_disabled_are_passive() {
    use crate::core::rect_authority::LayoutAuthorityGuard;

    for theme in [Theme::dark(), Theme::light()] {
        let mut text = FontManagerTextEngine::new();
        let mut tree = WidgetTree::new();
        let mut field = TextField::new().with_affixes(TextAffixes::new("Lead", "units").unwrap()).unwrap();
        {
            let _guard = LayoutAuthorityGuard::enter();
            let mut cx = LayoutContext::new(&mut tree, &mut text, &theme);
            let natural = field.layout(&mut cx, Constraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY), &[]).size;
            assert!(natural.width.is_finite() && natural.height.is_finite());
            assert!(field.affix_geometry.prefix().is_some() && field.affix_geometry.suffix().is_some());
        }

        for password in [false, true] {
            let field = TextField::new()
                .with_text(if password { "secret" } else { "" })
                .with_password(password)
                .with_placeholder("Value")
                .with_enabled(false)
                .with_affixes(TextAffixes::new("Lead", "units").unwrap())
                .unwrap();
            let mut f = Fixture::unfocused_widget_and_text(Box::new(field), FontManagerTextEngine::new());
            f.theme = theme.clone();
            f.tree.mark_subtree_dirty(f.root);
            f.tick(0.01);
            let mut painted = Vec::new();
            texts(&f.harness.local_fragment(f.owner).unwrap(), None, &mut painted);
            assert!(painted.iter().any(|(node, _)| node.text == "Lead"));
            assert!(painted.iter().any(|(node, _)| node.text == "units"));
            assert!(!painted.iter().any(|(node, _)| node.text == "secret"));
            assert_eq!(f.field().text(), if password { "secret" } else { "" });
            if !password {
                assert!(painted.iter().any(|(node, _)| node.text == "Value"));
            }
        }
    }
}
