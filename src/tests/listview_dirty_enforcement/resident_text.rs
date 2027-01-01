use super::*;
use crate::{
    engines::{cell_mechanics::ResidentCellTarget, cell_source::TextCellEdit},
    widgets::text_field::TextField,
};

fn mounted() -> (MountedList, ColumnId) {
    let mut f = MountedList::new();
    let column = {
        let list = f
            .tree
            .node_mut(f.root)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ListView<Provider>>()
            .unwrap();
        let column = list.add_column("Quantity", 120.0);
        list.adapter_mut().source_mut().text_column = Some(column);
        column
    };
    f.view_width = 360.0;
    f.tree.mark_layout_dirty(f.root);
    f.tree.mark_layout_dirty(f.body);
    f.settle();
    (f, column)
}

fn targets(f: &MountedList, column: ColumnId) -> HashMap<RowId, (NodeId, TreeWidgetId)> {
    let core = f.list().test_core_weak().upgrade().unwrap();
    core.borrow()
        .cms
        .mounted_composite_choice_targets()
        .into_iter()
        .filter_map(|(key, target)| {
            if key.column_id != column {
                return None;
            }
            assert!(matches!(target, ResidentCellTarget::Text(_)));
            assert!(target.valid(&f.tree));
            let node = f.tree.find_by_id(target.owner()).unwrap();
            assert!(f.tree.node(node).unwrap().widget.as_any().is::<TextField>());
            assert!(f.tree.children(node).is_empty(), "a direct field has no composite child");
            Some((RowId::from_raw(key.row_id), (node, target.owner())))
        })
        .collect()
}

fn field(f: &MountedList, node: NodeId) -> &TextField {
    f.tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
}

fn capture(f: &mut MountedList, owner: TreeWidgetId) {
    f.focus(owner);
    assert!(
        f.router
            .handle_engine_action(&mut f.tree, ActionId::ENTER_WIDGET, Some(f.root), f.domains.primary_state_mut(), &mut f.text, None)
    );
    assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
}

fn input(f: &mut MountedList, text: &str) {
    f.route(FusedInputEvent::TextInput {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        text:      text.into(),
        modifiers: Modifiers::default(),
    });
}

fn requests(f: &MountedList) -> Vec<(RowId, ColumnId, TextCellEdit)> {
    let core = f.list().test_core_weak().upgrade().unwrap();
    let result = core.borrow().adapter.source().text_requests.clone();
    result
}

#[test]
fn resident_text_affixes_decline_both_revision_interleavings_without_extra_reads() {
    use crate::widgets::tabular_view::data_adapter::{DataAdapter, TextAffixes};

    for editor_revises in [true, false] {
        let column = ColumnId::new();
        let mut source = Provider::new();
        source.text_column = Some(column);
        source.text_affixes = Some(TextAffixes::new("≈", "ms").unwrap());
        source.text_editor_revises = editor_revises;
        source.text_affix_revises = !editor_revises;
        let row = source.rows[0];
        let adapter = DataAdapter::new(source);
        let caps = CellCapabilities {
            visible: true,
            readable: true,
            editable: true,
            committable: true,
            ..Default::default()
        };

        assert!(
            adapter
                .prepare_observed_text_cell(row, column, OrderRevision(1), caps, &ValueState::Ready(CellValue::Float(18.25)))
                .is_none()
        );
        let source = adapter.source();
        assert_eq!(source.order_revision(), OrderRevision(2));
        assert_eq!(source.text_offer_reads.get(), 1);
        assert_eq!(source.text_affix_reads.get(), usize::from(!editor_revises));
        assert_eq!(source.text_input_mode_reads.get(), 0, "an obsolete offer cannot supply its input mode");
        assert_eq!((source.read_count.get(), source.policy_count.get(), source.locate_count.get()), (0, 0, 0));
    }
}

#[test]
fn resident_text_explicit_numeric_mode_preserves_the_mount_and_unrestricted_default() {
    use crate::core::text_edit_policy::TextInputMode;

    let (mut f, column) = mounted();
    let row = f.rows[0];
    let (node, owner) = targets(&f, column)[&row];
    capture(&mut f, owner);
    input(&mut f, "free words");
    f.frame();
    assert_eq!(field(&f, node).text(), "free words", "a Float read does not infer a numeric constraint");
    let before = (field(&f, node).selection().clone(), field(&f, node).cursor_pos());

    f.change_provider(|source| {
        source.text_input_mode = TextInputMode::Decimal;
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    vec![row],
            columns: ColumnInvalidationScope::Specific(vec![column]),
        });
    });
    f.settle();
    assert_eq!(targets(&f, column)[&row], (node, owner));
    assert_eq!(field(&f, node).text(), "free words", "a mode-only projection preserves an authoritative invalid raw draft");
    assert_eq!((field(&f, node).selection(), field(&f, node).cursor_pos()), (&before.0, before.1));

    let select_all = |f: &mut MountedList| {
        f.route(FusedInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            text:      "a".into(),
            modifiers: Modifiers {
                ctrl: !cfg!(target_os = "macos"),
                meta: cfg!(target_os = "macos"),
                ..Default::default()
            },
        });
    };
    select_all(&mut f);
    let selection = field(&f, node).selection().clone();
    let count = requests(&f).len();
    input(&mut f, "12word");
    f.frame();
    assert_eq!(field(&f, node).text(), "free words");
    assert_eq!(field(&f, node).selection(), &selection);
    assert_eq!(requests(&f).len(), count);

    input(&mut f, "-1.25e-");
    f.frame();
    assert_eq!(field(&f, node).text(), "-1.25e-");
    assert_eq!(targets(&f, column)[&row], (node, owner));
    let selection = field(&f, node).selection().clone();
    f.frame();
    assert_eq!(field(&f, node).selection(), &selection, "equal provider echo does not reset a live numeric draft");

    f.change_provider(|source| {
        source.text_policy = Some(CellCapabilities {
            readable: false,
            redacted: true,
            ..Default::default()
        });
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    vec![row],
            columns: ColumnInvalidationScope::Specific(vec![column]),
        });
    });
    let core = f.list().test_core_weak().upgrade().unwrap();
    let reads = core.borrow().adapter.source().text_input_mode_reads.get();
    f.settle();
    assert_eq!(core.borrow().adapter.source().text_input_mode_reads.get(), reads, "denied cells never supply numeric declarations");
}

#[test]
fn resident_text_affixes_keep_real_drafts_identity_and_qualified_visibility() {
    use crate::engines::cell_source::TextAffixes;

    let (mut f, column) = mounted();
    let row = f.rows[0];
    let (node, owner) = targets(&f, column)[&row];
    f.change_provider(|source| {
        source.text_affixes = Some(TextAffixes::new("≈", "ms").unwrap());
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    source.rows.clone(),
            columns: ColumnInvalidationScope::All,
        });
    });
    f.settle();
    assert_eq!(targets(&f, column)[&row], (node, owner));
    capture(&mut f, owner);
    input(&mut f, "3.");
    f.frame();
    let selection = field(&f, node).selection().clone();
    let cursor = field(&f, node).cursor_pos();
    f.change_provider(|source| {
        source.text_affixes = Some(TextAffixes::new("about", "s").unwrap());
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    source.rows.clone(),
            columns: ColumnInvalidationScope::All,
        });
    });
    f.settle();
    assert_eq!(field(&f, node).text(), "3.");
    assert_eq!((field(&f, node).selection(), field(&f, node).cursor_pos()), (&selection, cursor));
    assert_eq!(field(&f, node).affixes().suffix, "s");
    assert_eq!(requests(&f), [(row, column, TextCellEdit::Change("3.".into()))]);
    let core = f.list().test_core_weak().upgrade().unwrap();
    core.borrow_mut().reorder_columns(&[column, f.choice_column]);
    f.tree.mark_layout_dirty(f.root);
    f.tree.mark_layout_dirty(f.body);
    f.settle();
    assert_eq!(targets(&f, column)[&row], (node, owner));
    for theme in [Theme::dark(), Theme::light()] {
        f.phase_two();
        let mut scene = f.compose_with_theme(&theme);
        scene.scene_root = f.published_nodes(&scene);
        assert!(scene_has_text(&scene, "about") && scene_has_text(&scene, "s") && scene_has_text(&scene, "3."));
    }

    f.scroll_to(VIEW_HEIGHT + 0.5);
    assert_eq!(targets(&f, column)[&row], (node, owner));
    assert_eq!(field(&f, node).affixes().suffix, "s");
    assert!(
        f.router
            .handle_engine_action(&mut f.tree, ActionId::RELEASE_CAPTURE, Some(f.root), f.domains.primary_state_mut(), &mut f.text, None)
    );
    f.clear_focus();
    f.frame();
    assert!(!targets(&f, column).contains_key(&row));
    assert_eq!(requests(&f).len(), 1, "ordinary eviction neither submits nor cancels");
    f.scroll_to(0.0);
    let (node, owner) = targets(&f, column)[&row];
    assert_eq!(field(&f, node).text(), "3.");
    assert_eq!(field(&f, node).affixes(), &TextAffixes::new("about", "s").unwrap());

    f.change_provider(|source| {
        source.text_affixes = Some(TextAffixes {
            prefix: "unavailable-label".into(),
            suffix: "\n".into(),
        });
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    source.rows.clone(),
            columns: ColumnInvalidationScope::All,
        });
    });
    f.settle();
    assert!(!f.tree.composite_choice_input_ready(f.tree.node(node).unwrap()));
    let mut scene = f.compose();
    scene.scene_root = f.published_nodes(&scene);
    assert!(!scene_has_text(&scene, "about") && !scene_has_text(&scene, "unavailable-label"));
    f.change_provider(|source| {
        source.text_affixes = None;
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    source.rows.clone(),
            columns: ColumnInvalidationScope::All,
        });
    });
    f.settle();
    assert_eq!(targets(&f, column)[&row], (node, owner));
    assert!(field(&f, node).affixes().is_empty());
    assert_eq!(field(&f, node).text(), "3.");
    assert_eq!(requests(&f).len(), 1, "label projection and ordinary retirement do not edit the document");

    f.change_provider(|source| {
        source.text_affixes = Some(TextAffixes::new("private", "private-unit").unwrap());
        source.text_policy = Some(CellCapabilities {
            readable: false,
            redacted: true,
            ..Default::default()
        });
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    source.rows.clone(),
            columns: ColumnInvalidationScope::All,
        });
    });
    f.settle();
    let reads = core.borrow().adapter.source().text_affix_reads.get();
    f.frame();
    assert_eq!(core.borrow().adapter.source().text_affix_reads.get(), reads);
    let mut scene = f.compose();
    scene.scene_root = f.published_nodes(&scene);
    assert!(!scene_has_text(&scene, "private") && !scene_has_text(&scene, "private-unit") && !scene_has_text(&scene, "3."));

    f.change_provider(|source| {
        source.text_policy = None;
        source.text_affixes = Some(TextAffixes::new("", "ms").unwrap());
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    source.rows.clone(),
            columns: ColumnInvalidationScope::All,
        });
    });
    f.settle();
    let (node, owner) = targets(&f, column)[&row];
    capture(&mut f, owner);
    assert!(
        f.router
            .handle_structural_capture_escape(&mut f.tree, Some(f.root), f.domains.primary_state_mut(), &mut f.text, None)
    );
    f.frame();
    assert_eq!(requests(&f), [(row, column, TextCellEdit::Change("3.".into())), (row, column, TextCellEdit::Cancel)]);
    assert_eq!(field(&f, node).text(), "18.25");
    assert_eq!(field(&f, node).affixes().suffix, "ms");
}

#[test]
fn resident_text_ordered_raw_submit_refusal_and_real_cell_paint() {
    let (mut f, column) = mounted();
    let row = f.rows[0];
    let (node, owner) = targets(&f, column)[&row];
    assert_eq!(f.tree.node(node).unwrap().cell_editor_presentation, crate::core::appearance::CellEditorPresentation::CellIntegrated);
    assert_eq!(f.tree.get_rect(node).unwrap().height, ROW_HEIGHT);
    capture(&mut f, owner);
    input(&mut f, "4e");
    f.enter();
    assert!(requests(&f).is_empty(), "callbacks queue owned proposals until the ordinary cut");
    f.frame();
    assert_eq!(
        requests(&f),
        [
            (row, column, TextCellEdit::Change("4e".into())),
            (row, column, TextCellEdit::Submit("4e".into()))
        ]
    );
    assert_eq!(field(&f, node).text(), "4e");
    assert!(f.tree.composite_choice_input_ready(f.tree.node(node).unwrap()), "an invalid draft remains a real editable field");
    let mut scene = f.compose();
    scene.scene_root = f.published_nodes(&scene);
    assert!(scene_has_text(&scene, "4e"));

    capture(&mut f, owner);
    input(&mut f, "42.5");
    f.enter();
    f.frame();
    assert_eq!(
        requests(&f)
            .iter()
            .filter(|(_, _, edit)| matches!(edit, TextCellEdit::Submit(text) if text == "42.5"))
            .count(),
        1
    );
    assert_eq!(targets(&f, column)[&row], (node, owner));
    assert_eq!(field(&f, node).text(), "42.5");
    assert!(f.writes().is_empty(), "raw input never falls through to commit_cell");

    capture(&mut f, owner);
    input(&mut f, "pending-");
    f.frame();
    let before = (field(&f, node).cursor_pos(), field(&f, node).selection().clone());
    f.phase_two();
    f.compose_with_theme(&Theme::dark());
    f.phase_two();
    f.compose_with_theme(&Theme::light());
    assert_eq!((field(&f, node).cursor_pos(), field(&f, node).selection().clone()), before);
    assert_eq!(field(&f, node).text(), "pending-");
    assert_eq!(targets(&f, column)[&row], (node, owner));

    assert!(
        f.router
            .handle_structural_capture_escape(&mut f.tree, Some(f.root), f.domains.primary_state_mut(), &mut f.text, None)
    );
    f.frame();
    assert_eq!(requests(&f).iter().filter(|(_, _, edit)| matches!(edit, TextCellEdit::Cancel)).count(), 1);
    assert_eq!(field(&f, node).text(), "42.50");
    assert!(
        f.router
            .handle_structural_capture_escape(&mut f.tree, Some(f.root), f.domains.primary_state_mut(), &mut f.text, None)
    );
    f.frame();
    assert_eq!(requests(&f).iter().filter(|(_, _, edit)| matches!(edit, TextCellEdit::Cancel)).count(), 1);
}

#[test]
fn resident_text_current_window_pins_reentry_and_population_bound() {
    let (mut f, column) = mounted();
    let original = targets(&f, column);
    let row = f.rows[0];
    let (node, owner) = original[&row];
    capture(&mut f, owner);
    input(&mut f, "3.");
    f.frame();
    f.scroll_to(VIEW_HEIGHT + 0.5);
    assert_eq!(targets(&f, column)[&row], (node, owner), "the actual captured mount is a valid pin");
    assert_eq!(field(&f, node).text(), "3.");
    for (row, identity) in &original {
        if let Some(after) = targets(&f, column).get(row) {
            assert_eq!(after, identity);
        }
    }
    assert!(
        f.router
            .handle_engine_action(&mut f.tree, ActionId::RELEASE_CAPTURE, Some(f.root), f.domains.primary_state_mut(), &mut f.text, None)
    );
    f.clear_focus();
    f.frame();
    assert!(!targets(&f, column).contains_key(&row));
    assert!(
        requests(&f)
            .iter()
            .all(|(_, _, edit)| !matches!(edit, TextCellEdit::Submit(_) | TextCellEdit::Cancel))
    );
    f.scroll_to(0.0);
    let replacement = targets(&f, column)[&row];
    assert_eq!(field(&f, replacement.0).text(), "3.");

    let small_count = targets(&f, column).len();
    let core = f.list().test_core_weak().upgrade().unwrap();
    let realized_count = core.borrow_mut().visible_rows_for_viewport(VIEW_HEIGHT).len();
    assert!(small_count <= realized_count, "only the real visible/overscan window remains after release");
    f.change_provider(|source| {
        source.rows = (0..800).map(|i| RowId::from_raw(10_000 + i * 17)).collect();
        source.extent = Extent::Exact(source.rows.len());
        source.revision = OrderRevision(2);
        source.events.push(DataInvalidationEvent::BaseOrderReplaced);
    });
    f.settle();
    assert_eq!(targets(&f, column).len(), small_count, "equal viewport has equal residency at 80 and 800 rows");
    assert_eq!(targets(&f, column)[&row], replacement, "surviving identities retain their mount across order revision");
    let body = f.tree.get_rect(f.body).unwrap();
    println!(
        "resident_text populations=80/800 body={}x{} mounted={small_count}/{} realized_window={realized_count}",
        body.width,
        body.height,
        targets(&f, column).len()
    );

    let core = f.list().test_core_weak().upgrade().unwrap();
    core.borrow_mut().set_column_visible(column, false);
    f.tree.mark_layout_dirty(f.root);
    f.tree.mark_layout_dirty(f.body);
    f.settle();
    assert!(targets(&f, column).is_empty());
    core.borrow_mut().set_column_visible(column, true);
    f.tree.mark_layout_dirty(f.root);
    f.tree.mark_layout_dirty(f.body);
    f.settle();
    assert_eq!(field(&f, targets(&f, column)[&row].0).text(), "3.");
}

#[test]
fn resident_text_denial_pending_and_retired_mount_drop_owned_proposals() {
    let (mut f, column) = mounted();
    let row = f.rows[0];
    let (node, owner) = targets(&f, column)[&row];
    capture(&mut f, owner);
    input(&mut f, "secret-draft");
    f.change_provider(|source| {
        source.text_policy = Some(CellCapabilities {
            visible:     true,
            readable:    false,
            editable:    false,
            committable: false,
            redacted:    true,
        });
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    source.rows.clone(),
            columns: ColumnInvalidationScope::All,
        });
    });
    f.settle();
    assert!(requests(&f).is_empty());
    assert!(!f.tree.composite_choice_input_ready(f.tree.node(node).unwrap()));
    let mut scene = f.compose();
    scene.scene_root = f.published_nodes(&scene);
    assert!(!scene_has_text(&scene, "secret-draft"));
    let core = f.list().test_core_weak().upgrade().unwrap();
    let reads = core.borrow().adapter.source().text_offer_reads.get();
    f.frame();
    assert_eq!(core.borrow().adapter.source().text_offer_reads.get(), reads, "denied cells never ask for a draft");

    f.change_provider(|source| {
        source.text_policy = None;
        source.text_value = ValueState::Pending;
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    source.rows.clone(),
            columns: ColumnInvalidationScope::All,
        });
    });
    f.settle();
    assert!(!f.tree.composite_choice_input_ready(f.tree.node(node).unwrap()));
    f.change_provider(|source| {
        source.text_value = ValueState::Ready(CellValue::Int(18));
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    source.rows.clone(),
            columns: ColumnInvalidationScope::All,
        });
    });
    f.settle();
    assert_eq!(targets(&f, column)[&row], (node, owner));
    capture(&mut f, owner);
    input(&mut f, "stale");
    f.tree.remove_node(node);
    f.settle();
    assert!(requests(&f).is_empty(), "an old concrete mount cannot address its successor");
    assert_eq!(field(&f, targets(&f, column)[&row].0).text(), "18");
}

#[test]
fn resident_text_initial_request_is_visible_once_and_empty_settlement_cannot_steal_later() {
    for empty in [false, true] {
        let mut f = MountedList::with_columns_unsettled(ColumnScrollDomain::Scrollable, false);
        let column = {
            let list = f
                .tree
                .node_mut(f.root)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<ListView<Provider>>()
                .unwrap();
            let column = list.add_column("Quantity", 120.0);
            let mut adapter = list.adapter_mut();
            let source = adapter.source_mut();
            source.text_column = Some(column);
            source.text_initial = true;
            if empty {
                source.rows.clear();
                source.extent = Extent::Exact(0);
                source.revision = OrderRevision(2);
                source.events.push(DataInvalidationEvent::BaseOrderReplaced);
            }
            column
        };
        f.view_width = 360.0;
        f.settle();
        let requests = f.tree.take_deferred_focus_requests();
        if empty {
            assert!(requests.is_empty());
            f.change_provider(|source| {
                source.rows = (0..80).map(|i| RowId::from_raw(10_000 + i * 17)).collect();
                source.extent = Extent::Exact(80);
                source.revision = OrderRevision(3);
                source.events.push(DataInvalidationEvent::BaseOrderReplaced);
            });
            f.settle();
            assert!(f.tree.take_deferred_focus_requests().is_empty());
        } else {
            assert_eq!(requests, [targets(&f, column)[&f.rows[0]].0], "one actual request in realized reading order");
            assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
            assert!(f.domains.primary_state().focus_manager.focused().is_none(), "a preparation request grants neither focus nor Capture");
        }
        f.scroll_to(VIEW_HEIGHT * 3.0);
        assert!(f.tree.take_deferred_focus_requests().is_empty(), "later realization never recreates startup intent");
    }
}

#[test]
fn resident_text_full_identity_tab_and_removed_subject_keep_qualified_draft_ownership() {
    let mut f = MountedList::with_columns_unsettled(ColumnScrollDomain::Scrollable, false);
    let rows = [RowId::from_raw(0x1_0000_0000_1234), RowId::from_raw(0x2_0000_0000_1234)];
    let column = ColumnId::from_raw(0x1_4321);
    {
        let list = f
            .tree
            .node_mut(f.root)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ListView<Provider>>()
            .unwrap();
        list.set_column_visible(f.choice_column, false);
        list.add_column_raw("Quantity", Column::with_id(column, 120.0));
        let mut adapter = list.adapter_mut();
        let source = adapter.source_mut();
        source.rows = rows.to_vec();
        source.extent = Extent::Exact(2);
        source.text_column = Some(column);
        source.text_value = ValueState::Ready(CellValue::String("18.25".into()));
        source.revision = OrderRevision(2);
        source.events.push(DataInvalidationEvent::BaseOrderReplaced);
    }
    f.settle();
    let before = targets(&f, column);
    assert_eq!(before.len(), 2);
    assert_ne!(before[&rows[0]].1, before[&rows[1]].1);
    capture(&mut f, before[&rows[0]].1);
    input(&mut f, "3.");
    f.route(FusedInputEvent::KeyDown {
        window_id:    WindowId::PRIMARY,
        time:         Instant::now(),
        key_code:     KeyCode::Tab,
        physical_key: PhysicalKeyCode::Tab,
        reservation:  None,
        modifiers:    Modifiers::default(),
        repeat:       false,
    });
    f.frame();
    assert_eq!(requests(&f), [(rows[0], column, TextCellEdit::Change("3.".into()))]);
    assert_eq!(field(&f, before[&rows[0]].0).text(), "3.");
    assert_eq!(field(&f, before[&rows[1]].0).text(), "18.25");

    capture(&mut f, before[&rows[0]].1);
    input(&mut f, "stale");
    f.change_provider(|source| {
        source.rows.remove(0);
        source.extent = Extent::Exact(1);
        source.revision = OrderRevision(3);
        source.events.push(DataInvalidationEvent::BaseOrderReplaced);
    });
    f.settle();
    assert!(!targets(&f, column).contains_key(&rows[0]));
    assert_eq!(targets(&f, column)[&rows[1]], before[&rows[1]]);
    assert_eq!(requests(&f).len(), 1, "a removed original subject cannot deliver to its successor");
}

#[test]
fn resident_text_initial_request_outside_horizontal_view_never_resurrects_on_grow() {
    let mut f = MountedList::with_columns_unsettled(ColumnScrollDomain::Scrollable, false);
    {
        let list = f
            .tree
            .node_mut(f.root)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ListView<Provider>>()
            .unwrap();
        let column = list.add_column("Quantity", 120.0);
        let mut adapter = list.adapter_mut();
        adapter.source_mut().text_column = Some(column);
        adapter.source_mut().text_initial = true;
    }
    f.view_width = 120.0;
    f.settle();
    assert!(f.tree.take_deferred_focus_requests().is_empty(), "the target begins at the excluded right edge");
    f.view_width = 360.0;
    f.tree.mark_layout_dirty(f.root);
    f.tree.mark_layout_dirty(f.body);
    f.settle();
    assert!(f.tree.take_deferred_focus_requests().is_empty());
}

#[test]
fn resident_text_initial_cut_waits_for_real_geometry_but_not_for_an_offscreen_request() {
    for offscreen in [false, true] {
        let mut f = MountedList::with_columns_unsettled(ColumnScrollDomain::Scrollable, false);
        let target = f.rows[if offscreen { 20 } else { 0 }];
        let column = {
            let list = f
                .tree
                .node_mut(f.root)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<ListView<Provider>>()
                .unwrap();
            let column = list.add_column("Quantity", 120.0);
            let mut adapter = list.adapter_mut();
            adapter.source_mut().text_column = Some(column);
            adapter.source_mut().text_initial = true;
            adapter.source_mut().text_initial_row = Some(target);
            column
        };
        f.phase_two();
        assert!(f.tree.take_deferred_focus_requests().is_empty(), "the pre-layout empty cut is not realization");
        f.view_width = 360.0;
        f.settle();
        let deferred = f.tree.take_deferred_focus_requests();
        if offscreen {
            assert!(deferred.is_empty());
            f.scroll_to(ROW_HEIGHT * 20.0);
            assert!(targets(&f, column).contains_key(&target));
            assert!(f.tree.take_deferred_focus_requests().is_empty());
        } else {
            assert_eq!(deferred, [targets(&f, column)[&target].0]);
        }
    }
}

#[test]
fn resident_text_full_keys_survive_pending_current_window_and_reordered_columns() {
    let mut f = MountedList::with_columns_unsettled(ColumnScrollDomain::Scrollable, false);
    let rows: Vec<_> = (1..=40).map(|id| RowId::from_raw((id << 48) | 0x1234)).collect();
    let column = ColumnId::from_raw(0x1_4321);
    let padding = ColumnId::from_raw(0x2_4321);
    {
        let list = f
            .tree
            .node_mut(f.root)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ListView<Provider>>()
            .unwrap();
        list.set_column_visible(f.choice_column, false);
        list.add_column_raw("Quantity", Column::with_id(column, 120.0));
        list.add_column_raw("Label", Column::with_id(padding, 120.0));
        let mut adapter = list.adapter_mut();
        let source = adapter.source_mut();
        source.rows = rows.clone();
        source.extent = Extent::Exact(rows.len());
        source.text_column = Some(column);
        source.revision = OrderRevision(2);
        source.events.push(DataInvalidationEvent::BaseOrderReplaced);
    }
    f.view_width = 360.0;
    f.settle();
    let before = targets(&f, column);
    let survivors: Vec<_> = rows[2..6].iter().map(|row| (*row, before[row])).collect();
    f.change_provider(|source| {
        source.text_value = ValueState::Pending;
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    source.rows.clone(),
            columns: ColumnInvalidationScope::All,
        });
    });
    f.scroll_to(ROW_HEIGHT);
    let core = f.list().test_core_weak().upgrade().unwrap();
    core.borrow_mut().reorder_columns(&[padding, column, f.choice_column]);
    f.tree.mark_layout_dirty(f.root);
    f.tree.mark_layout_dirty(f.body);
    f.settle();
    for (row, identity) in &survivors {
        assert_eq!(targets(&f, column)[row], *identity);
        assert!(!f.tree.composite_choice_input_ready(f.tree.node(identity.0).unwrap()));
    }
    f.change_provider(|source| {
        source.text_value = ValueState::Ready(CellValue::Float(18.25));
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    source.rows.clone(),
            columns: ColumnInvalidationScope::All,
        });
    });
    f.settle();
    for (row, identity) in &survivors {
        assert_eq!(targets(&f, column)[row], *identity);
    }
    capture(&mut f, survivors[0].1.1);
    input(&mut f, "3.");
    f.frame();
    assert_eq!(requests(&f), [(survivors[0].0, column, TextCellEdit::Change("3.".into()))]);
}

#[test]
fn resident_text_nonopting_large_legacy_source_reuses_the_realized_observation() {
    struct Ordinary {
        rows:        Vec<RowId>,
        row_reads:   std::cell::Cell<usize>,
        value_reads: std::cell::Cell<usize>,
        offers:      std::cell::Cell<usize>,
    }
    impl DataSource for Ordinary {
        fn row_ids(&self) -> &[RowId] {
            self.row_reads.set(self.row_reads.get() + 1);
            &self.rows
        }
        fn extent(&self) -> Extent {
            Extent::Exact(self.rows.len())
        }
        fn mode(&self) -> UniverseMode {
            UniverseMode::Snapshot
        }
        fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
            self.value_reads.set(self.value_reads.get() + 1);
            ValueState::Ready(match column.raw() % 3 {
                0 => CellValue::Float(row.raw() as f64),
                1 => CellValue::Int(row.raw() as i64),
                _ => CellValue::String(row.raw().to_string()),
            })
        }
        fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
            CellCapabilities {
                editable: true,
                committable: true,
                ..Default::default()
            }
        }
        fn text_cell_editor(&self, _: RowId, _: ColumnId) -> Option<crate::engines::cell_source::TextCellEditorSpec> {
            self.offers.set(self.offers.get() + 1);
            None
        }
        fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
            Vec::new()
        }
    }
    let mut list = ListView::new(Ordinary {
        rows:        (1..=20_000).map(RowId::from_raw).collect(),
        row_reads:   Default::default(),
        value_reads: Default::default(),
        offers:      Default::default(),
    });
    for label in ["A", "B", "C", "D", "E", "F", "G", "H"] {
        list.add_column(label, 70.0);
    }
    let core = list.test_core_weak().upgrade().unwrap();
    let scroll = list.take_body_scroll_area();
    let body = list.create_body_widget();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(list), None, 0);
    let scroll_node = tree.add_child(root, Box::new(scroll), None, 0);
    let body = tree.add_child(scroll_node, Box::new(body), None, 0);
    tree.node_mut(scroll_node)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(body);
    let mut frames = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new();
    frames.frame(&mut tree, root, Constraints::tight(Size::new(560.0, VIEW_HEIGHT)), &Theme::light(), &mut text, &builtin_registry());
    let mut core = core.borrow_mut();
    let visible = core.visible_rows_for_viewport(VIEW_HEIGHT);
    core.adapter.source().row_reads.set(0);
    core.adapter.source().value_reads.set(0);
    core.adapter.source().offers.set(0);
    core.realize_visible_cells(&visible);
    let expected = visible.len() * 8;
    assert_eq!(core.adapter.source().row_reads.get(), 0, "the provider's default linear locator was never entered");
    assert_eq!(core.adapter.source().value_reads.get(), expected, "one typed read per realized cell");
    assert_eq!(core.adapter.source().offers.get(), expected, "one default-declined offer per realized cell");
    assert!(!tree.iter_nodes().any(|(_, node)| node.widget().as_any().is::<TextField>()));
    println!("ordinary source: 20000 rows, {} realized, {expected} cell reads, 0 locator/full-order reads", visible.len());
}
