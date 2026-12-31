use super::*;
use crate::widgets::control_preview::{ControlPreview, PreviewContent, PreviewError, PreviewState, TextPreview};

fn marked_rects(nodes: &[SceneNode], color: Color, clip: Option<RectF>, output: &mut Vec<(RectF, RectF)>) {
    for node in nodes {
        match node {
            SceneNode::Text(run) => {
                for mark in run.backgrounds.iter().filter(|mark| mark.color == color.into()) {
                    output.push((
                        RectF::new(run.position.x + mark.x_offset, run.position.y + mark.y_offset, mark.width, mark.height),
                        clip.expect("editor marks have an actual viewport clip"),
                    ));
                }
            }
            SceneNode::Clip(group) => marked_rects(&group.children, color, clip.map_or(Some(group.rect), |clip| clip.intersection(&group.rect)), output),
            SceneNode::RetainedFragment(group) => marked_rects(&group.children, color, clip, output),
            SceneNode::Layer(group) => marked_rects(&group.children, color, clip, output),
            _ => {}
        }
    }
}

fn marks(f: &Fixture, color: Color) -> Vec<(RectF, RectF)> {
    let mut result = Vec::new();
    marked_rects(&f.harness.local_fragment(f.owner).unwrap(), color, None, &mut result);

    result
}

fn expected_text_origin(f: &Fixture, advance: f32, viewport: RectF) -> f32 {
    let field = f.field();
    let caret = field.state.layout_cache.caret_thickness();
    if advance + caret > viewport.width {
        return viewport.x - field.state.scroll_x;
    }
    let rect = f.tree.get_absolute_paint_rect(f.field).unwrap();
    let inset = if field.affix_geometry.active() { field.affix_geometry.inset } else { field.padding_x };
    let anchor = rect.right() - inset - field.affix_geometry.suffix_extent;
    let nominal = match field.text_align {
        TextAlign::Left => viewport.x,
        TextAlign::Center => viewport.x + (anchor - viewport.x - advance) * 0.5,
        TextAlign::Right => anchor - advance,
    };

    nominal.clamp(viewport.x, viewport.x + (viewport.width - (advance + caret)).max(0.0))
}

fn move_to(f: &mut Fixture, position: usize, extend: bool) {
    while f.field().cursor_pos() != position {
        let before = f.field().cursor_pos();
        f.key(
            if before < position { KeyCode::Right } else { KeyCode::Left },
            Modifiers {
                shift: extend,
                ..Default::default()
            },
        );
        assert_ne!(f.field().cursor_pos(), before, "the requested endpoint is reachable through ordinary routed keys");
    }
}

#[test]
fn text_field_browser_scalar_head_reveals_and_paints_real_cluster_boundary() {
    use crate::core::event_router::browser_text::{BrowserTextAction, BrowserTextTarget};
    use std::{cell::RefCell, rc::Rc};

    fn check_visual(f: &Fixture, visual_byte: usize, mask_index: usize) {
        let field = f.field();
        assert!(field.caret_geometry_fresh());
        let cache = &field.state.layout_cache;
        let boundaries = cache.boundaries();
        let expected = if field.config.is_password {
            mask_index as f32 * field.password_mask_advance.get()
        } else {
            boundaries.iter().find(|boundary| boundary.byte_start == visual_byte).unwrap().x_logical
        };
        let line_width = if field.config.is_password {
            boundaries.len().saturating_sub(1) as f32 * field.password_mask_advance.get()
        } else {
            cache.lines()[0].width
        };
        let viewport = field.text_viewport(f.tree.get_absolute_paint_rect(f.field).unwrap());
        let origin = expected_text_origin(f, line_width, viewport);
        let style = f.theme.input_chrome(ControlChromeState::Idle);
        let caret = marks(f, style.caret);
        assert_eq!(caret.len(), 1, "the actual captured field paints its caret");
        // The existing password painter snaps its final caret to a physical pixel.
        let expected_x = if field.config.is_password { (origin + expected).round() } else { origin + expected };
        assert!((caret[0].0.x - expected_x).abs() < 0.01, "actual caret {:?}, independent boundary {expected}, origin={origin}", caret[0].0);
        assert!(
            origin + expected >= viewport.x - 0.01 && origin + expected + caret[0].0.width <= viewport.right() + 0.01,
            "the full logical reveal target lies in the viewport: {viewport:?}"
        );
        if !field.config.is_password {
            assert!(caret[0].0.x >= viewport.x - 0.01 && caret[0].0.right() <= viewport.right() + 0.01);
        }
        // A physically snapped mask caret can straddle a fractional logical clip.
        let visible = caret[0].0.intersection(&caret[0].1).expect("the painted caret reaches the actual clip");
        assert!(visible.width > 0.0 && visible.height > 0.0);
        assert!(field.state.scroll_x.is_finite() && field.state.scroll_x >= 0.0);
        assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(f.owner));
        assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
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

    for theme in [Theme::dark(), Theme::light()] {
        for alignment in [TextAlign::Left, TextAlign::Center, TextAlign::Right] {
            for masked in [false, true] {
                for overflow in [false, true] {
                    // Keep the distinct trailing glyph through edits and history,
                    // so a fabricated jump to the end cannot satisfy this witness.
                    for (anchor, head) in [(1, 1), (0, 1), (3, 1)] {
                        let value = "e\u{301}Z";
                        let changes = Rc::new(RefCell::new(Vec::new()));
                        let sink = changes.clone();
                        let mut field = TextField::new().with_text(value).with_text_align(alignment);
                        field.set_password(masked);
                        if alignment == TextAlign::Right {
                            field = field.with_affixes(TextAffixes::new("≈", "ms").unwrap()).unwrap();
                        }
                        field.set_on_change(move |text| sink.borrow_mut().push(text.to_owned()));
                        let mut f = Fixture::with_field(field);
                        let mount = f.tree.concrete_mount(f.owner).unwrap();
                        f.theme = theme.clone();
                        f.tree.mark_subtree_dirty(f.root);
                        f.tick(0.01);
                        let cache = &f.field().state.layout_cache;
                        assert!(cache.boundaries().iter().any(|boundary| boundary.byte_start == 0 && boundary.byte_end == 3));
                        assert!(!cache.boundaries().iter().any(|boundary| boundary.byte_start == 1));
                        let edge = cache.boundaries().iter().find(|boundary| boundary.byte_start == 3).unwrap().x_logical;
                        assert!(edge > 0.0 && edge < cache.boundaries().last().unwrap().x_logical, "the real trailing Z has a distinct advance");
                        let rect = f.tree.get_absolute_paint_rect(f.field).unwrap();
                        let viewport = f.field().text_viewport(rect);
                        let advance = if masked { f.field().password_mask_advance.get() } else { edge };
                        f.width = if overflow {
                            rect.width - viewport.width + (advance * 0.5).max(2.0 * cache.caret_thickness())
                        } else {
                            180.25
                        };
                        f.tree.mark_subtree_dirty(f.root);
                        f.tick(0.02);
                        let old_scroll = f.field().state.scroll_x;
                        assert_eq!(old_scroll > 0.0, overflow);
                        let revision = f.field().state.document.version();
                        let (target, before) = BrowserTextTarget::qualify(&f.tree, &f.domains, WindowId::PRIMARY, f.root).unwrap();
                        assert!(
                            f.router
                                .route_browser_text(
                                    &mut f.tree,
                                    &mut f.domains,
                                    f.root,
                                    &target,
                                    &before,
                                    &BrowserTextAction::Select { anchor, head },
                                    &mut f.text,
                                )
                                .is_some()
                        );
                        assert_eq!(f.field().text(), value);
                        assert_eq!((f.field().selection().anchor, f.field().selection().head, f.field().cursor_pos()), (anchor, head, head));
                        assert_eq!(f.field().state.document.version(), revision);
                        assert!(!f.field().state.undo_history.can_undo());
                        assert!(changes.borrow().is_empty());
                        eprintln!(
                            "BROWSER_SCALAR_HEAD masked={masked} overflow={overflow} align={alignment:?} selection={anchor}..{head}: actual frame follows"
                        );
                        // This ordinary frame reached the former expect via reveal or Paint.
                        f.tick(0.03);
                        check_visual(&f, 3, 0);
                        assert_eq!((f.field().selection().anchor, f.field().selection().head, f.field().cursor_pos()), (anchor, head, head));
                        assert!(f.field().active_caret_destination().is_none(), "a scalar inside the cluster does not acquire a smooth destination");
                        if overflow {
                            assert!(f.field().state.scroll_x < old_scroll, "reveal follows the cluster edge before Z, never the end sentinel");
                        }
                        let selection = marks(&f, f.theme.input_chrome(ControlChromeState::Idle).selection);
                        assert_eq!(selection.len(), usize::from(anchor != head && (!masked || anchor == 3)));
                        if !masked && anchor != head {
                            let boundaries = f.field().state.layout_cache.boundaries();
                            let expected_end = boundaries.iter().find(|boundary| boundary.byte_start == 3).unwrap().x_logical;
                            assert!((selection[0].0.width - expected_end).abs() < 0.01, "half-open selection covers only intersecting real clusters");
                        }

                        let mut edited = value.to_owned();
                        edited.replace_range(anchor.min(head)..anchor.max(head), "q");
                        let edited_cursor = anchor.min(head) + 1;
                        let (visual_byte, mask_index) = match anchor {
                            0 => (3, 0),
                            1 => (4, 1),
                            3 => (2, 2),
                            _ => unreachable!(),
                        };
                        f.insert("q");
                        assert_eq!(f.field().text(), edited);
                        assert_eq!(f.field().cursor_pos(), edited_cursor);
                        assert!(f.field().selection().is_empty());
                        f.tick(0.04);
                        check_visual(&f, visual_byte, mask_index);
                        history(&mut f, false);
                        assert_eq!(f.field().text(), value);
                        assert_eq!((f.field().selection().anchor, f.field().selection().head, f.field().cursor_pos()), (anchor, head, head));
                        f.tick(0.05);
                        check_visual(&f, 3, 0);
                        history(&mut f, true);
                        assert_eq!(f.field().text(), edited);
                        assert_eq!(f.field().cursor_pos(), edited_cursor);
                        f.tick(0.06);
                        check_visual(&f, visual_byte, mask_index);
                        assert_eq!(&*changes.borrow(), &[edited.clone(), value.to_owned(), edited]);
                        assert_eq!(f.tree.concrete_mount(f.owner).as_ref(), Some(&mount));
                    }
                }
            }
        }
    }
}

#[test]
fn control_preview_text_selection_half_open_uses_actual_boundaries() {
    for theme in [Theme::dark(), Theme::light()] {
        for alignment in [TextAlign::Left, TextAlign::Center, TextAlign::Right] {
            for (value, range, reverse, illustrated_range, width) in [
                ("ABC", 0..1, false, 0..1, 180.25),
                ("ABC", 1..2, false, 1..2, 180.25),
                ("ABC", 1..2, true, 1..2, 180.25),
                ("ABC", 0..3, false, 0..3, 180.25),
                ("ABC", 1..1, false, 1..1, 180.25),
                ("Ae\u{301}BC", 1..4, false, 1..4, 180.25),
                ("Ae\u{301}BC", 1..4, true, 1..4, 180.25),
                // A valid UTF-8 position inside a shaping cluster still selects
                // that intersecting cluster, but never becomes a caret stop.
                ("Ae\u{301}BC", 1..4, false, 2..4, 180.25),
                ("Ae\u{301}BC", 1..4, false, 1..2, 180.25),
                ("ABCDEFGHIJKLMNO", 13..15, false, 13..15, 110.25),
            ] {
                let affixes = TextAffixes::new("≈", "ms").unwrap();
                let field = TextField::new()
                    .with_text(value)
                    .with_text_align(alignment)
                    .with_affixes(affixes.clone())
                    .unwrap();
                let mut live = Fixture::with_field(field);
                live.theme = theme.clone();
                live.width = width;
                live.tree.mark_subtree_dirty(live.root);
                live.tick(0.01);
                live.key(KeyCode::Home, Modifiers::default());
                let (anchor, head) = if reverse { (range.end, range.start) } else { (range.start, range.end) };
                move_to(&mut live, anchor, false);
                move_to(&mut live, head, true);
                live.tick(0.02);
                live.tick(0.3);
                assert_eq!((live.field().selection().anchor, live.field().selection().head), (anchor, head));
                assert_eq!(live.field().cursor_pos(), head);

                let field = live.field();
                assert!(field.caret_geometry_fresh());
                let cache = &field.state.layout_cache;
                let boundaries = cache.boundaries();
                let caret = boundaries.iter().find(|boundary| boundary.byte_start == head).unwrap().x_logical;
                let expected = if range.is_empty() {
                    None
                } else {
                    let first = boundaries
                        .iter()
                        .find(|boundary| boundary.byte_end > range.start && boundary.byte_start < range.end)
                        .unwrap();
                    let last = boundaries.iter().find(|boundary| boundary.byte_start >= range.end).unwrap();
                    Some((first.x_logical, last.x_logical))
                };
                if value.contains('\u{301}') {
                    assert!(boundaries.iter().any(|boundary| boundary.byte_start == 1 && boundary.byte_end == 4));
                    assert!(!boundaries.iter().any(|boundary| boundary.byte_start == 2));
                }

                let viewport = field.text_viewport(live.tree.get_rect(live.field).unwrap());
                let line_width = cache.lines()[0].width;
                let origin = expected_text_origin(&live, line_width, viewport);
                let style = theme.input_chrome(ControlChromeState::Idle);
                let selection = marks(&live, style.selection);
                assert_eq!(selection.len(), usize::from(expected.is_some()));
                if let Some((start, end)) = expected {
                    assert!((selection[0].0.x - origin - start).abs() < 0.01);
                    assert!(
                        (selection[0].0.right() - origin - end).abs() < 0.01,
                        "{value:?} {range:?} {alignment:?}: emitted={:?}, exclusive edge={}",
                        selection[0].0,
                        origin + end
                    );
                    assert!(selection[0].0.intersection(&selection[0].1).is_some());
                    if !reverse {
                        assert!((end - caret).abs() < 0.01, "the exclusive selection edge is the actual caret boundary");
                    }
                }
                let carets = marks(&live, style.caret);
                assert_eq!(carets.len(), 1);
                assert!((carets[0].0.x - origin - caret).abs() < 0.01);

                let mut content = TextPreview::new(value);
                content.affixes = affixes;
                content.alignment = alignment;
                content.selection = Some(illustrated_range);
                content.caret = Some(head);
                let preview = ControlPreview::new(PreviewContent::Text(content), PreviewState::Focus).unwrap();
                let mut illustration = Fixture::unfocused_widget_and_text(Box::new(preview), FontManagerTextEngine::new());
                illustration.theme = theme.clone();
                illustration.width = width;
                illustration.tree.mark_subtree_dirty(illustration.root);
                illustration.tick(0.3);
                assert_eq!(marks(&illustration, style.selection), selection, "same actual selected cluster span, {value:?} {range:?} {alignment:?}");
                assert_eq!(marks(&illustration, style.caret), carets, "same actual caret and viewport");
                assert_eq!(illustration.domains.primary_state().focus_manager.focused(), None);
            }
        }
    }
}

#[test]
fn control_preview_text_selection_empty_and_absent_caret_do_not_create_geometry() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut content = TextPreview::new("Ae\u{301}BC");
        content.selection = Some(2..2);
        let preview = ControlPreview::new(PreviewContent::Text(content), PreviewState::Focus).unwrap();
        let mut f = Fixture::unfocused_widget_and_text(Box::new(preview), FontManagerTextEngine::new());
        f.theme = theme;
        f.tree.mark_subtree_dirty(f.root);
        f.tick(0.01);
        let style = f.theme.input_chrome(ControlChromeState::Idle);
        assert!(marks(&f, style.selection).is_empty());
        assert!(marks(&f, style.caret).is_empty());

        for (selection, caret) in [(Some(3..4), None), (Some(0..7), None), (None, Some(2))] {
            let mut invalid = TextPreview::new("Ae\u{301}BC");
            invalid.selection = selection;
            invalid.caret = caret;
            assert!(matches!(ControlPreview::new(PreviewContent::Text(invalid), PreviewState::Focus), Err(PreviewError::InvalidValue)));
        }
    }
}

#[test]
fn control_preview_text_document_keeps_admitted_paste_selection_and_undo() {
    fn text_output(nodes: &[SceneNode], output: &mut Vec<String>) {
        for node in nodes {
            match node {
                SceneNode::Text(run) => output.push(format!(
                    "{:?}/{:?}/{:?}/{:?}/{:?}/{:?}",
                    run.text,
                    run.position,
                    run.font_size,
                    run.color,
                    run.binding.as_ref().map(|binding| (binding.face().font_id(), binding.cluster_gap())),
                    run.backgrounds
                )),
                SceneNode::Clip(group) => text_output(&group.children, output),
                SceneNode::RetainedFragment(group) => text_output(&group.children, output),
                _ => {}
            }
        }
    }

    for theme in [Theme::dark(), Theme::light()] {
        for value in ["A\tcafé e\u{301}", "X\u{2028}Y\u{2029}Z"] {
            let mut live = Fixture::with_field(TextField::new().with_text("Seed"));
            live.theme = theme.clone();
            live.tree.mark_subtree_dirty(live.root);
            live.tick(0.01);
            live.key(KeyCode::Home, Modifiers::default());
            live.key(
                KeyCode::End,
                Modifiers {
                    shift: true,
                    ..Default::default()
                },
            );
            let request = live.browser_paste_request(value);
            live.browser_paste(request).unwrap();
            assert_eq!(live.field().text(), value);

            let preview = ControlPreview::new(PreviewContent::Text(TextPreview::new("Seed")), PreviewState::Focus).unwrap();
            let mut illustration = Fixture::unfocused_widget_and_text(Box::new(preview), FontManagerTextEngine::new());
            illustration.theme = theme.clone();
            illustration.tree.mark_subtree_dirty(illustration.root);
            let handle = illustration.tree.widget_handle::<ControlPreview>(illustration.field).unwrap();

            for (step, expected) in [value, "Seed", value].into_iter().enumerate() {
                if step != 0 {
                    live.route(FusedInputEvent::TextInput {
                        window_id: WindowId::PRIMARY,
                        time:      live.time,
                        text:      "z".into(),
                        modifiers: Modifiers {
                            meta: cfg!(target_os = "macos"),
                            ctrl: !cfg!(target_os = "macos"),
                            shift: step == 2,
                            ..Default::default()
                        },
                    });
                }
                live.tick(0.02 + step as f64 * 0.02);
                assert_eq!(live.field().text(), expected);
                let selection = &live.field().state.selection;
                let mut content = TextPreview::new(expected);
                content.selection = Some(selection.anchor.min(selection.head)..selection.anchor.max(selection.head));
                content.caret = Some(live.field().state.cursor.pos);
                illustration
                    .tree
                    .update_widget(&handle, |preview, _| {
                        preview.set_content(PreviewContent::Text(content)).unwrap();
                    })
                    .unwrap();
                illustration.tick(0.02 + step as f64 * 0.02);
                let mut actual = Vec::new();
                let mut illustrated = Vec::new();
                text_output(&live.harness.local_fragment(live.owner).unwrap(), &mut actual);
                text_output(&illustration.harness.local_fragment(illustration.owner).unwrap(), &mut illustrated);
                assert!(!actual.is_empty());
                assert_eq!(actual, illustrated, "the same admitted document and selection: {expected:?}");
            }
        }
    }
}
