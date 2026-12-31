use super::*;
use crate::core::event_router::browser_text::{BrowserTextAction, BrowserTextTarget};

fn caret_marks(f: &Fixture) -> Vec<(RectF, RectF)> {
    fn collect(nodes: &[SceneNode], color: Color, clip: Option<RectF>, output: &mut Vec<(RectF, RectF)>) {
        for node in nodes {
            match node {
                SceneNode::Text(run) => {
                    for mark in run.backgrounds.iter().filter(|mark| mark.color == color.into()) {
                        output.push((
                            RectF::new(run.position.x + mark.x_offset, run.position.y + mark.y_offset, mark.width, mark.height),
                            clip.expect("the actual caret has an effective value clip"),
                        ));
                    }
                }
                SceneNode::Clip(group) => collect(&group.children, color, clip.map_or(Some(group.rect), |clip| clip.intersection(&group.rect)), output),
                SceneNode::RetainedFragment(group) => collect(&group.children, color, clip, output),
                SceneNode::Layer(group) => collect(&group.children, color, clip, output),
                _ => {}
            }
        }
    }
    let mut result = Vec::new();
    let owner = f
        .tree
        .composite_editor_id(f.owner)
        .ok()
        .and_then(|relation| f.tree.composite_child(&relation))
        .map_or(f.owner, |child| f.tree.node(child).unwrap().id);
    collect(&f.harness.local_fragment(owner).unwrap(), f.theme.input_chrome(ControlChromeState::Idle).caret, None, &mut result);

    result
}

fn select(f: &mut Fixture, anchor: usize, head: usize) {
    let (target, before) = BrowserTextTarget::qualify(&f.tree, &f.domains, WindowId::PRIMARY, f.root).unwrap();
    assert!(
        f.router
            .route_browser_text(&mut f.tree, &mut f.domains, f.root, &target, &before, &BrowserTextAction::Select { anchor, head }, &mut f.text,)
            .is_some()
    );
}

fn text_positions(f: &Fixture) -> Vec<(String, crate::core::math::Point, f32)> {
    input_surface_leaves(&f.harness.local_fragment(f.owner).unwrap())
        .into_iter()
        .filter_map(|node| match node {
            // The empty editor's zero-width carrier is a caret, not visible content.
            SceneNode::Text(run) if !run.text.is_empty() && run.text != "\u{200B}" => Some((run.text.clone(), run.position, run.font_size)),
            _ => None,
        })
        .collect()
}

fn history(f: &mut Fixture, redo: bool) {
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
}

fn visible_caret(f: &Fixture) -> (RectF, RectF) {
    let marks = caret_marks(f);
    assert_eq!(marks.len(), 1, "actual caret at frame {} with {:?}", f.now, f.domains.primary_state().keyboard_mode);
    let visible = marks[0].0.intersection(&marks[0].1);
    assert!(visible.is_some_and(|rect| rect.width > 0.0 && rect.height > 0.0), "caret {:?} is excluded by its actual clip {:?}", marks[0].0, marks[0].1);

    marks[0]
}

#[test]
fn terminal_caret_fitted_right_post_edit_remains_visible() {
    for theme in [Theme::dark(), Theme::light()] {
        for scale in [1.0, 2.0] {
            let mut f = Fixture::with_field(TextField::new().with_text("e\u{301}Z").with_text_align(TextAlign::Right));
            f.theme = theme.clone();
            f.width = 180.25;
            f.tree.mark_subtree_dirty(f.root);
            input_surface_frame(&mut f, 0.01, scale);
            select(&mut f, 4, 1);
            f.insert("q");
            assert_eq!(f.field().text(), "eq");
            assert_eq!(f.field().cursor_pos(), 2);
            assert!(f.field().selection().is_empty());
            input_surface_frame(&mut f, 0.03, scale);
            assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(f.owner));
            assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
            let caret = caret_marks(&f);
            assert_eq!(caret.len(), 1);
            let visible = caret[0].0.intersection(&caret[0].1);
            println!(
                "TERMINAL_CARET dark={} scale={scale} text={:?} cursor={} scroll={} caret={:?} clip={:?} visible={visible:?}",
                theme.is_dark(),
                f.field().text(),
                f.field().cursor_pos(),
                f.field().state.scroll_x,
                caret[0].0,
                caret[0].1
            );
            assert!(visible.is_some_and(|rect| rect.width > 0.0 && rect.height > 0.0), "the real post-edit terminal caret is fully clipped");
            let rect = f.tree.get_absolute_paint_rect(f.field).unwrap();
            assert!((caret[0].0.x - (rect.right() - theme.geometry.text_field.padding_x)).abs() < 0.001, "the stock trailing text anchor is unchanged");
            history(&mut f, false);
            assert_eq!(f.field().text(), "e\u{301}Z");
            assert_eq!((f.field().selection().anchor, f.field().selection().head, f.field().cursor_pos()), (4, 1, 1));
            input_surface_frame(&mut f, 0.04, scale);
            visible_caret(&f);
            history(&mut f, true);
            assert_eq!(f.field().text(), "eq");
            assert_eq!(f.field().cursor_pos(), 2);
            input_surface_frame(&mut f, 0.05, scale);
            visible_caret(&f);
            f.key(KeyCode::Home, Modifiers::default());
            f.key(
                KeyCode::End,
                Modifiers {
                    shift: true,
                    ..Default::default()
                },
            );
            assert_eq!((f.field().selection().anchor, f.field().selection().head), (0, 2));
            f.key(KeyCode::Right, Modifiers::default());
            assert!(f.field().selection().is_empty());
            assert_eq!(f.field().cursor_pos(), 2);
            input_surface_frame(&mut f, 0.2, scale);
            let (mark, _) = visible_caret(&f);
            let point = crate::core::math::Point::new(mark.x + mark.width * 0.25, mark.center().y);
            for event in [
                FusedInputEvent::PointerDown {
                    window_id:   WindowId::PRIMARY,
                    time:        f.time,
                    pos:         point,
                    device:      crate::core::event::PointerDevice::Mouse,
                    button:      PointerButton::Primary,
                    click_count: 1,
                },
                FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time:      f.time,
                    pos:       point,
                    device:    crate::core::event::PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                },
            ] {
                f.route(event);
            }
            assert_eq!(f.field().cursor_pos(), 2, "the shared allowance still hits the real terminal boundary");
            f.insert("7");
            assert_eq!(f.field().text(), "eq7");
            input_surface_frame(&mut f, 0.3, scale);
            let (mark, _) = visible_caret(&f);
            assert!((mark.x - (rect.right() - theme.geometry.text_field.padding_x)).abs() < 0.001);
            let text = text_positions(&f);
            // TextField's ordinary paint boundary advances blink every 530 ms.
            let blink = 0.530;
            let hidden_at = f.now + blink;
            input_surface_frame(&mut f, hidden_at, scale);
            assert_eq!(text_positions(&f), text, "blink never changes text placement or baseline");
            assert!(caret_marks(&f).is_empty());
            input_surface_frame(&mut f, hidden_at + blink + 0.001, scale);
            visible_caret(&f);
            assert_eq!(text_positions(&f), text);
        }
    }
}

#[test]
fn terminal_caret_shared_geometry_preserves_alignment_icons_units_and_masks() {
    use crate::widgets::control_preview::{ControlPreview, PreviewContent, PreviewState, TextPreview};
    for theme in [Theme::dark(), Theme::light()] {
        for scale in [1.0, 2.0] {
            for alignment in [TextAlign::Left, TextAlign::Center, TextAlign::Right] {
                for (value, suffix, icon, masked, width) in [
                    ("72.0", "", false, false, 180.25),
                    ("72.0", "ms", false, false, 180.25),
                    ("72.0", "ms", true, false, 180.25),
                    ("", "ms", true, false, 180.25),
                    ("A long value that needs ordinary horizontal reveal", "ms", true, false, 100.25),
                    ("e\u{301}Z", "ms", false, true, 180.25),
                    ("a long masked value", "ms", true, true, 100.25),
                ] {
                    let affixes = TextAffixes::new("", suffix).unwrap();
                    let mut field = TextField::new()
                        .with_text(value)
                        .with_text_align(alignment)
                        .with_affixes(affixes.clone())
                        .unwrap();
                    field.set_password(masked);
                    if icon {
                        field = field.with_leading_icon(crate::core::icon::IconId::SEARCH);
                    }
                    let mut f = Fixture::with_field(field);
                    f.theme = theme.clone();
                    f.width = width;
                    f.tree.mark_subtree_dirty(f.root);
                    input_surface_frame(&mut f, 0.3, scale);
                    let (caret, clip) = visible_caret(&f);
                    let rect = f.tree.get_absolute_paint_rect(f.field).unwrap();
                    assert!(clip.right() <= rect.right() && clip.x >= rect.x);
                    assert_eq!(f.field().cursor_pos(), value.len());
                    assert_eq!(f.field().text(), value);
                    assert!(f.field().state.scroll_x.is_finite());
                    let positions = text_positions(&f);
                    if !suffix.is_empty() {
                        let label = positions.iter().find(|(text, _, _)| text == suffix).unwrap();
                        assert!(clip.right() <= label.1.x, "caret cannot overlap the actual unit run");
                    }
                    if masked {
                        assert!(
                            positions.iter().all(|(text, _, _)| text == PASSWORD_MASK_TEXT || text == suffix),
                            "password paint contains only mask slots and authored labels"
                        );
                    } else {
                        let mut content = TextPreview::new(value);
                        content.alignment = alignment;
                        content.affixes = affixes;
                        content.leading_icon = icon.then_some(crate::core::icon::IconId::SEARCH);
                        content.caret = Some(value.len());
                        let preview = ControlPreview::new(PreviewContent::Text(content), PreviewState::Focus).unwrap();
                        let mut illustration = Fixture::unfocused_widget_and_text(Box::new(preview), FontManagerTextEngine::new());
                        illustration.theme = theme.clone();
                        illustration.width = width;
                        illustration.tree.mark_subtree_dirty(illustration.root);
                        input_surface_frame(&mut illustration, 0.3, scale);
                        assert_eq!(caret_marks(&illustration), caret_marks(&f), "same terminal geometry and effective clip");
                        assert_eq!(text_positions(&illustration), positions, "shared text anchors, baseline, icons and units");
                    }
                    assert!(caret.intersection(&clip).is_some_and(|visible| visible.width > 0.0));
                    let before = text_positions(&f);
                    assert!(f.router.handle_engine_action(
                        &mut f.tree,
                        ActionId::RELEASE_CAPTURE,
                        Some(f.root),
                        f.domains.primary_state_mut(),
                        &mut f.text,
                        None
                    ));
                    input_surface_frame(&mut f, 0.4, scale);
                    assert_eq!(text_positions(&f), before, "leaving Capture never shifts the value");
                    assert!(caret_marks(&f).is_empty());
                }
            }
        }
    }
}

#[test]
fn terminal_caret_custom_clearance_and_tiny_offers_use_one_geometry() {
    for (padding, caret, anchor) in [(7.0, 1.0, 53.0), (0.0, 1.0, 59.0), (0.25, 1.0, 59.0), (7.0, 3.0, 53.0)] {
        let value = visual::viewport(RectF::new(0.0, 0.0, 60.0, 26.0), padding, 3.0, 0.0, None, &AffixGeometry::default(), caret, TextAlign::Right);
        let origin = visual::aligned_x(value, 10.0, caret, TextAlign::Right, 0.0);
        assert_eq!(origin + 10.0, anchor);
        assert!(origin + 10.0 + caret <= value.rect.right());
        assert!(value.rect.right() <= 60.0);
        let centre = visual::aligned_x(value, 10.0, caret, TextAlign::Center, 0.0);
        assert_eq!(centre, 25.0, "centre stays on the ordinary line centre when it fits");
    }
    let left = visual::viewport(RectF::new(0.0, 0.0, 60.0, 26.0), 7.0, 3.0, 0.0, None, &AffixGeometry::default(), 1.0, TextAlign::Left);
    assert_eq!(left.rect.right(), 53.0, "Left retains its original trailing padding");
    assert_eq!(left.rect.width, 46.0);
    assert!(left.fitted_offset(46.0, 1.0, TextAlign::Left).is_none(), "a caret-inclusive overflow uses ordinary reveal");
    let scroll = visual::reveal_scroll(0.0, left.rect.width, 47.0, 1.0, 46.0, 0.0);
    assert_eq!(scroll, 1.0);
    assert_eq!(visual::aligned_x(left, 46.0, 1.0, TextAlign::Left, scroll), 6.0);
    let tiny = visual::viewport(RectF::new(0.0, 0.0, 0.25, 26.0), 0.0, 3.0, 0.0, None, &AffixGeometry::default(), 1.0, TextAlign::Right);
    assert_eq!(tiny.rect.width, 0.25);
    assert!(tiny.fitted_offset(0.0, 1.0, TextAlign::Right).is_none());
    assert_eq!(visual::aligned_x(tiny, 0.0, 1.0, TextAlign::Right, 0.0), 0.0);
}

#[test]
fn terminal_caret_embedded_numeric_host_keeps_its_stock_trailing_anchor() {
    use crate::widgets::spin_box::SpinBox;
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::with_widget(Box::new(SpinBox::new().with_value(42)));
        f.theme = theme;
        f.tree.mark_subtree_dirty(f.root);
        input_surface_frame(&mut f, 0.2, 1.0);
        let relation = f.tree.composite_editor_id(f.owner).unwrap();
        let child = f.tree.composite_child(&relation).unwrap();
        let rect = f.tree.get_absolute_paint_rect(child).unwrap();
        let (caret, clip) = visible_caret(&f);
        assert!((caret.x - (rect.right() - 7.0)).abs() < 0.001);
        assert!(caret.right() <= clip.right());
        assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(f.owner));
        assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        assert_eq!(f.tree.composite_editor_snapshot(&relation).unwrap().text, "42");
        input_surface_frame(&mut f, 0.3, 1.0);
        assert_eq!(f.tree.composite_editor_id(f.owner).unwrap(), relation);
        assert_eq!(f.tree.composite_child(&relation), Some(child));
    }
}
