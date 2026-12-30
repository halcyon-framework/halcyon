use super::*;
use crate::{
    core::{
        app::RetainedSceneTestHarness,
        event::{FusedInputEvent, InteractionDomains, KeyCode, Modifiers, PhysicalKeyCode, PointerDevice, WindowId},
        event_router::EventRouter,
        theme::Theme,
        widget_tree::WidgetTree,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::scroll_area::ScrollArea,
};
use std::{cell::RefCell, rc::Rc};

fn painted_text(nodes: &[crate::core::scene::SceneNode]) -> Vec<crate::core::scene::TextNode> {
    use crate::core::scene::SceneNode;

    nodes
        .iter()
        .flat_map(|node| match node {
            SceneNode::Text(text) => vec![text.clone()],
            SceneNode::Clip(node) => painted_text(&node.children),
            SceneNode::Scroll(node) => painted_text(&node.children),
            SceneNode::Layer(node) => painted_text(&node.children),
            SceneNode::RetainedFragment(node) => painted_text(&node.children),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn prepared_list_stock_one_and_two_line_content_protects_readings_in_both_palettes() {
    use crate::{core::text_engine::TextEngine, engines::cell_source::Severity};

    for theme in [Theme::dark(), Theme::light()] {
        let mut rows = offer();
        rows.truncate(2);
        rows[0].leading = Some(ListDecoration::Status(StatusMarkerPresentation::new(Severity::Warning)));
        rows[1].secondary = None;
        rows[1].trailing = None;
        let mut list = List::new(SelectionMode::Single);
        list.set_item_height(42.0);
        list.set_items(rows.clone()).unwrap();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(list), None, 0);
        let mut harness = RetainedSceneTestHarness::new();
        let mut text = FontManagerTextEngine::new();
        let icons = crate::core::icons::builtin_registry();
        let identity = tree.widget_id_for_node(root).unwrap();
        for width in [260.0, 100.0] {
            tree.mark_layout_dirty(root);
            harness.frame(&mut tree, root, Constraints::tight(Size::new(width, 84.0)), &theme, &mut text, &icons);
            let texts = painted_text(&harness.local_fragment(identity).unwrap());
            for caption in ["North", "South", "Independent local record", "10 kPa"] {
                assert!(texts.iter().any(|node| node.text == caption), "actual prepared content: {caption}");
            }
            let primary = texts.iter().find(|node| node.text == "North").unwrap();
            let trailing = texts.iter().find(|node| node.text == "10 kPa").unwrap();
            let secondary = texts.iter().find(|node| node.text == "Independent local record").unwrap();
            let plain = texts.iter().find(|node| node.text == "South").unwrap();
            assert!((plain.position.x - theme.list_geom.padding_x).abs() < 0.01, "no empty leading gutter");
            assert!((primary.position.x - plain.position.x - 14.0).abs() < 0.01, "eight-pixel mark and six-pixel gap");
            assert_eq!(secondary.position.x, primary.position.x);
            assert!(secondary.position.y > primary.position.y);
            let reading = text
                .shape_bound_text(&trailing.text, trailing.font_size, trailing.binding.as_ref().unwrap())
                .unwrap();
            assert!((trailing.position.x + reading.width - (width - theme.list_geom.padding_x)).abs() < 0.01);
            assert!((trailing.position.y - primary.position.y).abs() < 0.01, "common primary/readout baseline");
        }

        let handle = tree.widget_handle::<List>(root).unwrap();
        tree.update_widget(&handle, |list, effects| {
            list.set_disabled(true);
            effects.invalidate_paint();
        })
        .unwrap();
        harness.frame(&mut tree, root, Constraints::tight(Size::new(260.0, 84.0)), &theme, &mut text, &icons);
        assert!(
            painted_text(&harness.local_fragment(identity).unwrap())
                .iter()
                .all(|node| node.color == theme.disabled_control_ink().into())
        );

        tree.update_widget(&handle, |list, effects| {
            list.set_disabled(false);
            assert_eq!(list.set_items(Vec::new()), Ok(ListContentChange::Layout));
            effects.invalidate_layout();
        })
        .unwrap();
        harness.frame(&mut tree, root, Constraints::tight(Size::new(260.0, 84.0)), &theme, &mut text, &icons);
        assert!(painted_text(&harness.local_fragment(identity).unwrap()).is_empty());
        assert!(tree.get_input_projection(root).is_none());

        tree.update_widget(&handle, |list, effects| {
            list.set_items(rows).unwrap();
            effects.invalidate_layout();
        })
        .unwrap();
        harness.frame(&mut tree, root, Constraints::tight(Size::zero()), &theme, &mut text, &icons);
        assert_eq!(tree.get_rect(root).unwrap().height, 0.0);
        tree.mark_layout_dirty(root);
        harness.frame(&mut tree, root, Constraints::tight(Size::new(260.0, 84.0)), &theme, &mut text, &icons);
        assert!(painted_text(&harness.local_fragment(identity).unwrap()).iter().any(|node| node.text == "North"));
        assert_eq!(tree.widget_id_for_node(root), Some(identity));
    }
}

fn offer() -> Vec<ListItem> {
    [7, (1_u64 << 56) + 7, 90001]
        .into_iter()
        .enumerate()
        .map(|(index, id)| {
            let mut item = ListItem::new(RowId::from_raw(id), ["North", "South", "West"][index]);
            item.secondary = Some("Independent local record".into());
            item.trailing = Some(format!("{} kPa", index + 10));
            item
        })
        .collect()
}

#[test]
fn prepared_list_atomic_order_content_selection_transactions_and_count_path() {
    let rows = offer();
    let mut list = List::new(SelectionMode::Single);
    let calls = Rc::new(RefCell::new(Vec::new()));
    let sink = calls.clone();
    list.set_on_choice(move |id| sink.borrow_mut().push(id));
    assert_eq!(list.set_items(rows.clone()), Ok(ListContentChange::Layout));
    let shared_order = list.uniform_projection().unwrap().order().ids().as_ptr();
    assert_eq!(list.set_items(rows.clone()), Ok(ListContentChange::Unchanged));
    assert_eq!(list.set_selected_item(Some(rows[1].id)), Ok(true));
    assert_eq!(list.set_selected_item(Some(rows[1].id)), Ok(false));
    assert!(!list.has_focus());
    assert!(calls.borrow().is_empty());
    let mut duplicate = rows.clone();
    duplicate[2].id = rows[0].id;
    assert_eq!(list.set_items(duplicate), Err(ListContentError::DuplicateIdentity));
    assert_eq!(list.item(2), Some(&rows[2]));
    assert_eq!(list.set_selected_item(Some(RowId::from_raw(300))), Err(ListContentError::UnknownIdentity));
    assert_eq!(list.update_item(ListItem::new(RowId::from_raw(300), "Missing")), Err(ListContentError::UnknownIdentity));
    let mut changed = rows[1].clone();
    changed.trailing = Some("12.8 kPa".into());
    assert!(list.update_item(changed.clone()).unwrap());
    assert!(!list.update_item(changed.clone()).unwrap());
    assert_eq!(list.item(1), Some(&changed));
    let mut same_order = rows.clone();
    same_order[1] = changed.clone();
    same_order[1].trailing = Some("13.4 kPa".into());
    assert_eq!(list.set_items(same_order), Ok(ListContentChange::Paint));
    assert_eq!(list.uniform_projection().unwrap().order().ids().as_ptr(), shared_order);
    list.set_item_height(42.0);
    assert_eq!(list.uniform_projection().unwrap().order().ids().as_ptr(), shared_order, "row height does not rebuild identity data");

    list.set_focus(1);
    let mut reordered = rows.clone();
    reordered.rotate_left(1);
    list.set_items(reordered.clone()).unwrap();
    assert_eq!(list.focused_index(), Some(0));
    assert!(list.is_selected(0));
    assert_eq!(list.tabular.focus_state().focused().unwrap().row_id, rows[1].id);
    assert_eq!(list.tabular.ordered_selection().anchor_key(), Some(rows[1].id));
    list.set_items(vec![rows[0].clone()]).unwrap();
    assert_eq!(list.focused_index(), None);
    assert!(!list.has_selection());
    assert_eq!(list.tabular.ordered_selection().anchor_key(), None);
    list.set_items(Vec::new()).unwrap();
    assert_eq!(list.item_count(), 0);
    list.set_items(rows.clone()).unwrap();
    list.set_disabled(true);
    assert_eq!(list.set_selected_item(Some(rows[0].id)), Err(ListContentError::SelectionUnavailable));
    list.set_disabled(false);
    list.set_interaction_model(SelectionInteractionModel::Transactional);
    assert!(list.begin_transaction());
    assert_eq!(list.set_items(reordered), Err(ListContentError::TransactionOpen));
    assert_eq!(list.item(0), Some(&rows[0]));
    assert!(list.cancel_transaction());
    list.set_item_count(4);
    assert!(list.item(0).is_none());
    assert!(list.uniform_projection().is_none(), "count-only List retains ordinary projection semantics");
    assert_eq!(list.item_count(), 4);
    assert!(!list.has_selection());
    assert!(calls.borrow().is_empty());
}

#[test]
fn prepared_list_mode_transitions_clear_subjects_and_reject_stale_projected_actions() {
    let theme = Theme::dark();
    let choices = Rc::new(RefCell::new(Vec::new()));
    let activations = Rc::new(RefCell::new(Vec::new()));
    let positional = Rc::new(RefCell::new(Vec::new()));
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(2);
    list.set_item_height(24.0);
    let count_subject = list.index_to_row_id(0).unwrap();
    let sink = choices.clone();
    list.set_on_choice(move |id| sink.borrow_mut().push(id));
    let sink = activations.clone();
    list.set_on_item_activated(move |id| sink.borrow_mut().push(id));
    let sink = positional.clone();
    list.set_on_activate(move |index| sink.borrow_mut().push(index));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(list), None, 0);
    let handle = tree.widget_handle::<List>(root).unwrap();
    let mut harness = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new();
    let mut domains = InteractionDomains::new();
    let mut router = EventRouter::new();
    let mut bindings = BindingRegistry::new();
    let icons = crate::core::icons::builtin_registry();
    let constraints = Constraints::tight(Size::new(230.0, 48.0));
    harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
    let count_hit = tree.hit_test_projected(20.0, 12.0).unwrap();
    assert_eq!(count_hit.logical_item_id, Some(LogicalItemId::new(1)), "the ordinary count-only logical identity is unchanged");
    router.route_input_event(
        &mut tree,
        FusedInputEvent::PointerDown {
            window_id:   WindowId::PRIMARY,
            time:        web_time::Instant::now(),
            pos:         Point::new(20.0, 12.0),
            device:      PointerDevice::Mouse,
            button:      PointerButton::Primary,
            click_count: 1,
        },
        Some(root),
        &mut text,
        None,
        domains.primary_state_mut(),
        &mut bindings,
    );
    assert!(router.dispatch_projected_input(&mut tree, &count_hit, ProjectedAction::Activate, domains.primary_state_mut()));
    tree.read_widget(&handle, |list| {
        assert!(list.is_selected(0));
        assert_eq!(list.focused_index(), Some(0));
        assert_eq!(list.pressed_index, Some(0));
    })
    .unwrap();

    tree.update_widget(&handle, |list, effects| {
        list.set_items(vec![ListItem::new(RowId::from_raw(count_subject.raw()), "Different authored subject")])
            .unwrap();
        assert!(!list.has_selection());
        assert_eq!(list.tabular.ordered_selection().anchor_key(), None);
        assert_eq!(list.focused_index(), None);
        assert_eq!(list.hovered_index, None);
        assert_eq!(list.pressed_index, None);
        assert!(!list.drag_active);
        effects.invalidate_layout();
    })
    .unwrap();
    assert!(choices.borrow().is_empty(), "a numeric alias is not a surviving subject or a choice request");
    assert!(activations.borrow().is_empty());

    let authored = RowId::from_raw(90001);
    tree.update_widget(&handle, |list, effects| {
        list.set_items(vec![ListItem::new(authored, "Prepared record")]).unwrap();
        effects.invalidate_layout();
    })
    .unwrap();
    for action in [
        ProjectedAction::Select {
            shift:       false,
            ctrl_or_cmd: false,
        },
        ProjectedAction::Activate,
    ] {
        assert!(
            !router.dispatch_projected_input(&mut tree, &count_hit, action, domains.primary_state_mut()),
            "the old count-only occupant cannot address the prepared one"
        );
    }
    harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
    let prepared_hit = tree.hit_test_projected(20.0, 12.0).unwrap();
    assert_eq!(prepared_hit.logical_item_id, Some(LogicalItemId::new(authored.raw())));
    for action in [
        ProjectedAction::Select {
            shift:       false,
            ctrl_or_cmd: false,
        },
        ProjectedAction::Activate,
    ] {
        assert!(router.dispatch_projected_input(&mut tree, &prepared_hit, action, domains.primary_state_mut()));
    }
    assert_eq!(&*choices.borrow(), &[authored]);
    assert_eq!(&*activations.borrow(), &[authored]);

    tree.update_widget(&handle, |list, effects| {
        list.set_item_count(2);
        assert!(!list.has_selection());
        assert_eq!(list.tabular.ordered_selection().anchor_key(), None);
        assert_eq!(list.focused_index(), None);
        assert_eq!(list.hovered_index, None);
        assert_eq!(list.pressed_index, None);
        effects.invalidate_layout();
    })
    .unwrap();
    for action in [
        ProjectedAction::Select {
            shift:       false,
            ctrl_or_cmd: false,
        },
        ProjectedAction::Activate,
    ] {
        assert!(
            !router.dispatch_projected_input(&mut tree, &prepared_hit, action, domains.primary_state_mut()),
            "the old prepared hit cannot select or activate a count-only replacement"
        );
    }
    tree.read_widget(&handle, |list| {
        assert!(!list.has_selection());
        assert_eq!(list.focused_index(), None);
    })
    .unwrap();
    harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
    let current_count_hit = tree.hit_test_projected(20.0, 12.0).unwrap();
    assert_eq!(current_count_hit.logical_item_id, Some(LogicalItemId::new(1)));
    for action in [
        ProjectedAction::Select {
            shift:       false,
            ctrl_or_cmd: false,
        },
        ProjectedAction::Activate,
    ] {
        assert!(router.dispatch_projected_input(&mut tree, &current_count_hit, action, domains.primary_state_mut()));
    }
    tree.read_widget(&handle, |list| {
        assert!(list.is_selected(0));
        assert_eq!(list.focused_index(), Some(0));
    })
    .unwrap();
    assert_eq!(&*choices.borrow(), &[authored]);
    assert_eq!(&*activations.borrow(), &[authored]);
    assert_eq!(&*positional.borrow(), &[0, 0, 0], "count-only and prepared activations retain the positional callback");
}

#[test]
fn prepared_list_fallback_bindings_own_primary_trailing_and_secondary_baselines() {
    use crate::{
        core::{
            paint::{PaintSink, TextBackgroundSpan, ZIndex},
            text_engine::{GlyphRun, TextBinding, TextEngine, TextInputError, TextMetrics, UiText},
        },
        platform::font_manager::DesktopFont,
    };

    struct SelectiveFallback {
        inner:    FontManagerTextEngine,
        captions: &'static [&'static str],
    }

    impl TextEngine for SelectiveFallback {
        fn font_face_catalog(&self) -> Option<crate::platform::font_manager::FontFaceCatalog> {
            self.inner.font_face_catalog()
        }

        fn shape_bound_text(&mut self, text: &str, size: f32, binding: &TextBinding) -> Result<GlyphRun, TextInputError> {
            if self.captions.contains(&text) {
                return Err(TextInputError::UnsupportedTypography);
            }

            self.inner.shape_bound_text(text, size, binding)
        }

        fn metrics_bound_text(&mut self, size: f32, binding: &TextBinding) -> Result<TextMetrics, TextInputError> {
            self.inner.metrics_bound_text(size, binding)
        }

        fn measure(&mut self, text: &str, size: f32) -> (f32, f32) {
            self.inner.measure(text, size)
        }

        fn metrics(&mut self, text: &str, size: f32) -> TextMetrics {
            self.inner.metrics(text, size)
        }

        fn shape(&mut self, text: &str, size: f32) -> GlyphRun {
            self.inner.shape(text, size)
        }

        fn draw(&mut self, run: &GlyphRun, x: f32, y: f32, color: Color, layer: ZIndex, sink: &mut dyn PaintSink) {
            self.inner.draw(run, x, y, color, layer, sink);
        }

        fn draw_with_backgrounds(
            &mut self,
            run: &GlyphRun,
            x: f32,
            y: f32,
            color: Color,
            backgrounds: Vec<TextBackgroundSpan>,
            layer: ZIndex,
            sink: &mut dyn PaintSink,
        ) {
            self.inner.draw_with_backgrounds(run, x, y, color, backgrounds, layer, sink);
        }
    }

    for mut theme in [Theme::dark(), Theme::light()] {
        theme.typography.baseline_offset += 0.75;
        for captions in [
            &["North"][..],
            &["10 kPa"][..],
            &["Independent local record"][..],
            &["North", "10 kPa", "Independent local record"][..],
        ] {
            let mut list = List::new(SelectionMode::Single);
            list.set_item_height(42.0);
            list.set_items(vec![offer().remove(0)]).unwrap();
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(list), None, 0);
            let mut harness = RetainedSceneTestHarness::new();
            let mut text = SelectiveFallback {
                inner: FontManagerTextEngine::new(),
                captions,
            };
            harness.frame(&mut tree, root, Constraints::tight(Size::new(260.0, 42.0)), &theme, &mut text, &crate::core::icons::builtin_registry());
            let texts = painted_text(&harness.local_fragment(tree.widget_id_for_node(root).unwrap()).unwrap());
            let primary = texts.iter().find(|node| node.text == "North").unwrap();
            let trailing = texts.iter().find(|node| node.text == "10 kPa").unwrap();
            let secondary = texts.iter().find(|node| node.text == "Independent local record").unwrap();
            let actual: Vec<_> = [primary, trailing, secondary]
                .into_iter()
                .map(|node| {
                    let binding = node.binding.as_ref().unwrap();
                    let run = text.inner.shape_bound_text(&node.text, node.font_size, binding).unwrap();
                    let metrics = text.inner.metrics_bound_text(node.font_size, binding).unwrap();
                    if captions.contains(&node.text.as_str()) {
                        let font = UiText::new(node.font_size, Some(if node.text == secondary.text { DesktopFont::Regular } else { DesktopFont::SemiBold }));
                        let preferred = font.binding(&text.font_face_catalog().unwrap()).unwrap();
                        assert_ne!(binding, &preferred);
                        let preferred_metrics = text.inner.metrics_bound_text(node.font_size, &preferred).unwrap();
                        assert!((preferred_metrics.ascent - metrics.ascent).abs() > 0.01);
                    }

                    (run, metrics)
                })
                .collect();
            let shared_baseline = compute_control_text_baseline_y(
                21.0,
                actual[0].1.ascent.max(actual[1].1.ascent),
                actual[0].1.descent.max(actual[1].1.descent),
                theme.typography.baseline_offset,
            );
            for (index, node) in [primary, trailing].into_iter().enumerate() {
                assert!(
                    (node.position.y + actual[index].0.ascent - shared_baseline).abs() < 0.01,
                    "the primary and reading share the actual admitted baseline"
                );
            }
            let secondary_baseline = 21.0 + compute_control_text_baseline_y(21.0, actual[2].1.ascent, actual[2].1.descent, theme.typography.baseline_offset);
            assert!((secondary.position.y + actual[2].0.ascent - secondary_baseline).abs() < 0.01);
            assert!((trailing.position.x + actual[1].0.width - (260.0 - theme.list_geom.padding_x)).abs() < 0.01);
        }
    }
}

#[test]
fn prepared_list_routed_selection_activation_stale_projection_and_fractional_scroll() {
    for theme in [Theme::dark(), Theme::light()] {
        let selected = Rc::new(RefCell::new(Vec::new()));
        let activated = Rc::new(RefCell::new(Vec::new()));
        let rows: Vec<_> = (0..1000)
            .map(|i| ListItem::new(RowId::from_raw((i as u64 + 9) * 97), format!("Record {i}")))
            .collect();
        let mut list = List::new(SelectionMode::Single);
        list.set_item_height(24.0);
        list.set_items(rows.clone()).unwrap();
        let sink = selected.clone();
        list.set_on_choice(move |id| sink.borrow_mut().push(id));
        let sink = activated.clone();
        list.set_on_item_activated(move |id| sink.borrow_mut().push(id));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScrollArea::new_unwired()), None, 0);
        let child = tree.add_child(root, Box::new(list), None, 0);
        tree.node_mut(root)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(child);
        let mut harness = RetainedSceneTestHarness::new();
        let mut text = FontManagerTextEngine::new();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let icons = crate::core::icons::builtin_registry();
        let constraints = Constraints::tight(Size::new(230.0, 100.0));
        harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        let hit = tree.hit_test_projected(20.0, 35.0).unwrap();
        assert_eq!(hit.logical_item_id, Some(LogicalItemId::new(rows[1].id.raw())));
        let identity = tree.widget_id_for_node(child).unwrap();
        let point = Point::new(20.0, 35.0);
        for down in [true, false] {
            let event = if down {
                FusedInputEvent::PointerDown {
                    window_id:   WindowId::PRIMARY,
                    time:        web_time::Instant::now(),
                    pos:         point,
                    device:      PointerDevice::Mouse,
                    button:      PointerButton::Primary,
                    click_count: 1,
                }
            } else {
                FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time:      web_time::Instant::now(),
                    pos:       point,
                    device:    PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                }
            };
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        }
        assert_eq!(&*selected.borrow(), &[rows[1].id]);
        assert!(activated.borrow().is_empty());
        for down in [true, false] {
            let event = if down {
                FusedInputEvent::KeyDown {
                    window_id:    WindowId::PRIMARY,
                    time:         web_time::Instant::now(),
                    key_code:     KeyCode::Enter,
                    physical_key: PhysicalKeyCode::Unknown,
                    reservation:  None,
                    modifiers:    Modifiers::default(),
                    repeat:       false,
                }
            } else {
                FusedInputEvent::KeyUp {
                    window_id:    WindowId::PRIMARY,
                    time:         web_time::Instant::now(),
                    key_code:     KeyCode::Enter,
                    physical_key: PhysicalKeyCode::Unknown,
                    reservation:  None,
                    modifiers:    Modifiers::default(),
                }
            };
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        }
        assert_eq!(&*activated.borrow(), &[rows[1].id]);
        let handle = tree.widget_handle::<List>(child).unwrap();
        let mut reordered = rows.clone();
        reordered.swap(0, 1);
        tree.update_widget(&handle, |list, effects| {
            list.set_items(reordered).unwrap();
            effects.invalidate_layout();
        })
        .unwrap();
        assert!(!router.dispatch_projected_input(
            &mut tree,
            &hit,
            ProjectedAction::Select {
                shift:       false,
                ctrl_or_cmd: false,
            },
            domains.primary_state_mut()
        ));
        assert_eq!(selected.borrow().len(), 1);
        tree.node_mut(root)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .jump_to_y(239.5);
        tree.mark_layout_dirty(root);
        harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        let projection_count = tree.get_input_projection(child).unwrap().entries().len();
        let hit = tree.hit_test_projected(20.0, 35.0).unwrap();
        let index = hit.logical_index.unwrap();
        assert!(index > 5);
        assert_eq!(hit.logical_item_id, Some(LogicalItemId::new(rows[index].id.raw())));
        assert_eq!(tree.widget_id_for_node(child), Some(identity));
        let anchor = ScrollAnchor::new(AnchorId::new(rows[index].id.raw()), Point::zero(), Point::zero());
        assert_eq!(tree.read_widget(&handle, |list| list.resolve_anchor(&anchor)).unwrap().unwrap().y, index as f32 * 24.0);
        let projection = tree.get_input_projection(child).unwrap();
        assert_eq!(projection.logical_item_count(), rows.len());
        assert_eq!(projection.last_logical_index(), Some(rows.len() - 1));
        let distant = projection.logical_entry_by_index(900).unwrap();
        assert_eq!(distant.logical_id, LogicalItemId::new(rows[900].id.raw()));
        assert!(projection.find_by_id(distant.logical_id).is_none());
        assert_eq!(projection.logical_entry_by_id(distant.logical_id).unwrap().logical_index, 900);
        assert!(distant.realized_widget.is_none());
        assert!(projection_count < 30, "projection stays bounded by the current window: {projection_count}");
    }
}
