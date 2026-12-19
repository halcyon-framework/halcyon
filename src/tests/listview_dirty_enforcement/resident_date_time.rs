use super::*;
use crate::{
    core::appearance::CellEditorPresentation,
    engines::{
        cell_mechanics::{ResidentCellFamily, ResidentCellTarget},
        cell_source::{DateTimeCellPresentation, Severity},
    },
    model::{
        date_time::{DateTimeSelection, DateTimeValue},
        date_value::DateValue,
        time_value::TimeValue,
    },
    widgets::DateTimePicker,
};

fn date(day: u8) -> DateValue {
    DateValue::new(2026, 11, day).unwrap()
}
fn value() -> DateTimeSelection {
    DateTimeSelection::Date(date(20))
}

fn mounted(value: DateTimeSelection) -> (MountedList, ColumnId) {
    mounted_with_policy(value, None)
}

fn mounted_with_policy(value: DateTimeSelection, policy: Option<CellCapabilities>) -> (MountedList, ColumnId) {
    let mut mounted = MountedList::new();
    let column = add_date_column(&mut mounted, value, policy);
    (mounted, column)
}

fn add_date_column(mounted: &mut MountedList, value: DateTimeSelection, policy: Option<CellCapabilities>) -> ColumnId {
    let column;
    {
        let list = mounted
            .tree
            .node_mut(mounted.root)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ListView<Provider>>()
            .unwrap();
        column = list.add_column("Date", 120.0);
        let mut adapter = list.adapter_mut();
        let source = adapter.source_mut();
        source.date_column = Some(column);
        source.date_value = ValueState::Ready(CellValue::DateTime(value));
        source.date_capabilities = policy;
        source.date_caption = Some(DateTimeCellPresentation {
            caption:  "Prepared due date".into(),
            severity: Severity::Warning,
            subdued:  false,
        });
    }
    mounted.tree.mark_layout_dirty(mounted.root);
    mounted.tree.mark_layout_dirty(mounted.body);
    mounted.settle();
    column
}

fn target(mounted: &MountedList, column: ColumnId, row: RowId) -> (NodeId, TreeWidgetId) {
    let core = mounted.list().test_core_weak().upgrade().unwrap();
    let targets = core.borrow().cms.mounted_composite_choice_targets();
    let (_, target) = targets.into_iter().find(|(key, _)| key.row_id == row.raw() && key.column_id == column).unwrap();
    assert!(matches!(target, ResidentCellTarget::DateTime(_)), "single-widget token, no fake composite child");
    assert!(target.valid(&mounted.tree));
    let owner = target.owner();
    (mounted.tree.find_by_id(owner).unwrap(), owner)
}

fn picker(mounted: &MountedList, node: NodeId) -> &DateTimePicker {
    mounted.tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
}

fn presentation_reads(mounted: &MountedList) -> usize {
    let core = mounted.list().test_core_weak().upgrade().unwrap();
    let count = core.borrow().adapter.source().date_presentation_reads.get();
    count
}

fn input_ready(mounted: &MountedList, node: NodeId) -> bool {
    mounted.tree.composite_choice_input_ready(mounted.tree.node(node).unwrap())
}

fn key(mounted: &mut MountedList, key: KeyCode, physical: PhysicalKeyCode) {
    let time = Instant::now();
    mounted.route(FusedInputEvent::KeyDown {
        window_id: WindowId::PRIMARY,
        time,
        key_code: key,
        physical_key: physical,
        reservation: None,
        modifiers: Modifiers::default(),
        repeat: false,
    });
    mounted.route(FusedInputEvent::KeyUp {
        window_id: WindowId::PRIMARY,
        time,
        key_code: key,
        physical_key: physical,
        reservation: None,
        modifiers: Modifiers::default(),
    });
}

fn open(mounted: &mut MountedList, node: NodeId) {
    let rect = mounted.tree.get_absolute_paint_rect(node).unwrap();
    let point = Point::new(rect.x + 3.0, rect.y + rect.height * 0.5);
    mounted.pointer_down(point);
    mounted.pointer_up(point);
    mounted.frame();
    assert!(picker(mounted, node).window_popup_open());
    assert_eq!(mounted.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
}

#[test]
fn listview_choice_current_window_preserves_known_date_family_and_pending_truth() {
    let (mut f, column) = mounted(value());
    for offset in [720.0, 1440.0, 48.0, 1200.0] {
        f.request_scroll(offset);
        f.frame();
        let rows = f.list().test_realized_row_projections();
        assert!(!rows.is_empty());
        for row in rows {
            let (node, _) = target(&f, column, row.row_id);
            assert!(input_ready(&f, node));
            assert_eq!(picker(&f, node).value(), value());
            assert!(f.tree.get_rect(node).unwrap().height > 0.0);
        }
        assert!(!f.tree.has_pending_composite_choice_work());
    }
    f.change_provider(|source| {
        source.date_value = ValueState::Pending;
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    source.rows.clone(),
            columns: ColumnInvalidationScope::Specific(vec![column]),
        });
    });
    f.request_scroll(480.0);
    f.frame();
    let core = f.list().test_core_weak().upgrade().unwrap();
    for (key, target) in core.borrow().cms.mounted_composite_choice_targets() {
        if key.column_id == column {
            assert!(!input_ready(&f, f.tree.find_by_id(target.owner()).unwrap()));
        }
    }
    f.change_provider(|source| {
        source.date_value = ValueState::Ready(CellValue::DateTime(value()));
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    source.rows.clone(),
            columns: ColumnInvalidationScope::Specific(vec![column]),
        });
    });
    f.request_scroll(960.0);
    f.frame();
    for row in f.list().test_realized_row_projections() {
        assert!(input_ready(&f, target(&f, column, row.row_id).0));
    }
}

#[test]
fn listview_resident_date_time_all_five_modes_are_real_full_cell_mounts() {
    let time = TimeValue::new(10, 20, None);
    let start = DateTimeValue::new(date(20), time).unwrap();
    let end = DateTimeValue::new(date(21), time).unwrap();
    for value in [
        value(),
        DateTimeSelection::Time(time),
        DateTimeSelection::DateTime(start),
        DateTimeSelection::DateRange {
            start: date(20),
            end:   date(21),
        },
        DateTimeSelection::DateTimeRange { start, end },
    ] {
        let (mut mounted, column) = mounted(value);
        let row = mounted.rows[0];
        let (node, owner) = target(&mounted, column, row);
        assert_eq!(picker(&mounted, node).value(), value);
        assert_eq!(mounted.tree.children(node).len(), 0);
        assert_eq!(mounted.tree.node(node).unwrap().cell_editor_presentation, CellEditorPresentation::CellIntegrated);
        let rect = mounted.tree.get_rect(node).unwrap();
        assert_eq!(rect.width, 120.0);
        assert_eq!(rect.height, ROW_HEIGHT);
        assert_eq!(mounted.tree.node(node).unwrap().parent, Some(mounted.body));
        let count = presentation_reads(&mounted);
        let mut frame = mounted.compose();
        frame.scene_root = mounted.published_nodes(&frame);
        assert_eq!(presentation_reads(&mounted), count, "Paint must not query the source");
        assert!(scene_has_text(&frame, "Prepared due date"));
        assert!(
            !scene_has_text(&frame, &crate::widgets::tabular_view::data_adapter::date_time_cell_text(value)),
            "ready picker must not have a duplicate CMS caption"
        );
        mounted.frame();
        assert_eq!(target(&mounted, column, row), (node, owner));
        assert_eq!(picker(&mounted, node).value(), value);
        // Existing Choice siblings remain real composite editors.
        let choice = mounted.cells()[&row.raw().to_string()];
        assert!(mounted.tree.composite_editor_id(choice).is_ok());
    }
}

#[test]
fn listview_resident_date_time_equal_sync_retains_working_capture_and_explicit_commit() {
    let (mut mounted, column) = mounted(value());
    let row = mounted.rows[0];
    let (node, owner) = target(&mounted, column, row);
    open(&mut mounted, node);
    key(&mut mounted, KeyCode::Down, PhysicalKeyCode::ArrowDown);
    let working = picker(&mounted, node).working();
    assert_ne!(working, value());
    assert!(mounted.writes().is_empty());
    mounted.change_provider(|source| source.date_caption.as_mut().unwrap().caption = "Changed presentation".into());
    mounted.frame();
    mounted.frame();
    assert_eq!(picker(&mounted, node).working(), working);
    assert_eq!(picker(&mounted, node).value(), value());
    assert_eq!(mounted.domains.primary_state().focus_manager.focused(), Some(owner));
    assert_eq!(mounted.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
    // This owner harness routes fused widget input, not App/session semantic
    // intake. Use the existing engine Capture-release action here; the actual
    // App Escape path is exercised by its session tests and product witness.
    assert!(mounted.router.handle_engine_action(
        &mut mounted.tree,
        ActionId::RELEASE_CAPTURE,
        Some(mounted.root),
        mounted.domains.primary_state_mut(),
        &mut mounted.text,
        None,
    ));
    mounted.frame();
    assert_eq!(picker(&mounted, node).working(), working);
    assert!(mounted.writes().is_empty());
    open(&mut mounted, node);
    mounted.enter();
    mounted.frame();
    assert_eq!(mounted.writes(), [(row, column, CellValue::DateTime(working))]);
    assert_eq!(picker(&mounted, node).value(), working);
    mounted.frame();
    assert_eq!(mounted.writes().len(), 1);
}

#[test]
fn listview_resident_date_time_refusal_modes_policy_and_retirement_stay_non_ready() {
    let (mut mounted, column) = mounted(value());
    let row = mounted.rows[0];
    let (node, owner) = target(&mounted, column, row);
    mounted.change_provider(|source| source.refuse_date = true);
    mounted.frame();
    open(&mut mounted, node);
    key(&mut mounted, KeyCode::Down, PhysicalKeyCode::ArrowDown);
    mounted.enter();
    mounted.frame();
    assert!(mounted.writes().is_empty());
    assert_eq!(picker(&mounted, node).value(), value(), "provider refusal restores committed value");
    mounted.change_provider(|source| source.date_value = ValueState::Ready(CellValue::DateTime(DateTimeSelection::Time(TimeValue::new(12, 0, None)))));
    mounted.frame();
    let core = mounted.list().test_core_weak().upgrade().unwrap();
    let role = CompositeChoiceRoleKey {
        row_id:    row.raw(),
        column_id: column,
    };
    assert!(
        !core
            .borrow()
            .cms
            .resident_commit_is_current(role, ResidentCellFamily::DateTime, OrderRevision(1))
    );
    assert!(!input_ready(&mounted, node));
    assert_eq!(target(&mounted, column, row), (node, owner));
    assert_eq!(picker(&mounted, node).value(), value());
    mounted.change_provider(|source| source.date_value = ValueState::Ready(CellValue::DateTime(value())));
    mounted.frame();
    assert!(input_ready(&mounted, node));
    mounted.change_provider(|source| source.denied = Some(row));
    let frame = mounted.frame();
    assert!(scene_has_text(&frame, "Prepared due date"), "readable nonediting date retains its prepared caption");
    core.borrow_mut().commit_resident_date(role, DateTimeSelection::Date(date(22)));
    assert!(mounted.writes().is_empty());
    assert!(!input_ready(&mounted, node));
    mounted.change_provider(|source| {
        source.rows.clear();
        source.extent = Extent::Exact(0);
        source.revision = OrderRevision(2);
        source.events.push(DataInvalidationEvent::BaseOrderReplaced);
    });
    mounted.settle();
    assert!(mounted.tree.find_by_id(owner).is_none());
    core.borrow_mut().commit_resident_date(role, DateTimeSelection::Date(date(23)));
    assert!(mounted.writes().is_empty());
    mounted.change_provider(|source| {
        source.rows.push(row);
        source.extent = Extent::Exact(1);
        source.denied = None;
        source.revision = OrderRevision(3);
        source.events.push(DataInvalidationEvent::BaseOrderReplaced);
    });
    mounted.settle();
    assert_ne!(target(&mounted, column, row).1, owner);
}

#[test]
fn listview_resident_date_time_scroll_pins_exact_mount_then_retires_without_rebinding() {
    let (mut mounted, column) = mounted(value());
    let row = mounted.rows[0];
    let (node, owner) = target(&mounted, column, row);
    open(&mut mounted, node);
    key(&mut mounted, KeyCode::Down, PhysicalKeyCode::ArrowDown);
    let working = picker(&mounted, node).working();
    mounted.scroll_to(720.0);
    assert_eq!(target(&mounted, column, row), (node, owner));
    assert_eq!(picker(&mounted, node).working(), working);
    assert!(!mounted.tree.composite_presentation_visible(node));
    assert_eq!(mounted.tree.get_rect(node), Some(RectF::zero()));
    assert!(mounted.writes().is_empty());
    mounted.clear_focus();
    mounted.frame();
    assert!(mounted.tree.find_by_id(owner).is_none());
    mounted.scroll_to(0.0);
    let (restored, new_owner) = target(&mounted, column, row);
    assert_ne!(new_owner, owner);
    assert_eq!(picker(&mounted, restored).value(), value());
    assert_eq!(picker(&mounted, restored).working(), value());
}

#[test]
fn listview_resident_date_time_scrolled_editors_share_body_geometry_and_input() {
    let mut mounted = MountedList::with_columns_unsettled(ColumnScrollDomain::Scrollable, true);
    // Admit all three full cell widths without a horizontal clip or scroll rail.
    mounted.view_width = 480.0;
    let column = add_date_column(&mut mounted, value(), None);
    let choice_column = mounted.choice_column;
    let bool_column = mounted.bool_column.unwrap();
    let rows = [mounted.rows[2], mounted.rows[4]];
    let owners = rows.map(|row| {
        [
            (choice_column, mounted.cells()[&row.raw().to_string()]),
            (bool_column, mounted.bool_owner(row)),
            (column, target(&mounted, column, row).1),
        ]
    });
    let stationary = mounted.assert_editor_allocation(rows[1], column, owners[1][2].1).unwrap();
    mounted.route(FusedInputEvent::PointerMove {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        pos:       stationary,
        delta:     (0.0, 0.0),
        device:    PointerDevice::Mouse,
        buttons:   Default::default(),
    });

    let check = |mounted: &MountedList| {
        for (row, cells) in rows.into_iter().zip(owners) {
            assert_eq!(mounted.cells()[&row.raw().to_string()], cells[0].1);
            assert_eq!(mounted.bool_owner(row), cells[1].1);
            assert_eq!(target(mounted, column, row).1, cells[2].1);
            for (column, owner) in cells {
                mounted.assert_editor_allocation(row, column, owner);
            }
        }
    };
    for offset in [ROW_HEIGHT - 0.25, ROW_HEIGHT, ROW_HEIGHT + 0.25, ROW_HEIGHT * 3.0 + 0.5] {
        mounted.scroll_to(offset);
        assert_eq!(mounted.tree.cumulative_scroll_offset(mounted.body).1, offset);
        check(&mounted);
    }
    assert!(mounted.assert_editor_allocation(rows[0], column, owners[0][2].1).is_none(), "the leading overscan row retains the correct offscreen allocation");

    mounted.change_provider(|source| {
        source.rows.swap(2, 4);
        source.revision = OrderRevision(2);
        source.events.push(DataInvalidationEvent::BaseOrderReplaced);
    });
    mounted.settle();
    check(&mounted);
    let row = rows[0];
    let (node, owner) = target(&mounted, column, row);
    let point = mounted.assert_editor_allocation(row, column, owner).unwrap();
    mounted.pointer_down(point);
    mounted.pointer_up(point);
    mounted.frame();
    assert!(picker(&mounted, node).window_popup_open());
    key(&mut mounted, KeyCode::Down, PhysicalKeyCode::ArrowDown);
    let working = picker(&mounted, node).working();
    assert_ne!(working, value());
    mounted.enter();
    mounted.frame();
    assert_eq!(mounted.writes(), [(row, column, CellValue::DateTime(working))]);

    let point = mounted.assert_editor_allocation(row, bool_column, owners[0][1].1).unwrap();
    mounted.pointer_down(point);
    mounted.pointer_up(point);
    mounted.frame();
    assert_eq!(mounted.writes(), [(row, column, CellValue::DateTime(working)), (row, bool_column, CellValue::Bool(true)),]);

    mounted.scroll_to(0.0);
    check(&mounted);
}

#[test]
fn listview_resident_date_time_invalid_and_pending_values_never_fabricate_editor_values() {
    let (mut mounted, column) = mounted(value());
    let row = mounted.rows[0];
    let (node, _) = target(&mounted, column, row);
    for next in [
        ValueState::Pending,
        ValueState::Missing,
        ValueState::Denied { reason: None },
        ValueState::Ready(CellValue::DateTime(DateTimeSelection::Date(DateValue {
            year:  2026,
            month: 2,
            day:   30,
        }))),
    ] {
        mounted.change_provider(|source| source.date_value = next);
        mounted.frame();
        assert!(!input_ready(&mounted, node));
        assert_eq!(picker(&mounted, node).value(), value());
        assert!(mounted.writes().is_empty());
    }
}

fn wide_frame(mounted: &mut MountedList) -> RetainedSceneTestFrame {
    mounted.phase_two();
    mounted.frames.frame_with_appearance(
        &mut mounted.tree,
        mounted.root,
        Constraints::tight(Size::new(1080.0, 660.0)),
        &Theme::light(),
        &mut mounted.text,
        &builtin_registry(),
        &mounted.domains,
        WindowId::PRIMARY,
    )
}

#[test]
fn listview_readonly_date_policy_withdraws_popup_and_all_capture_before_paint() {
    let (mut mounted, column) = mounted(value());
    wide_frame(&mut mounted);
    wide_frame(&mut mounted);
    let row = mounted.rows[0];
    let (node, owner) = target(&mounted, column, row);
    let rect = mounted.tree.get_absolute_paint_rect(node).unwrap();
    let trigger = Point::new(rect.x + 12.0, rect.y + rect.height * 0.5);
    mounted.pointer_down(trigger);
    mounted.pointer_up(trigger);
    wide_frame(&mut mounted);
    key(&mut mounted, KeyCode::Down, PhysicalKeyCode::ArrowDown);
    let working = picker(&mounted, node).working();
    let frame = wide_frame(&mut mounted);
    let apply = std::cell::Cell::new(None);
    scene_contains(&frame.scene_root, &|node| {
        if let SceneNode::Text(text) = node
            && text.text == "Apply"
        {
            apply.set(Some(Point::new(text.position.x + 5.0, text.position.y + 5.0)));
        }
        false
    });
    let apply = apply.get().expect("actual popup Apply text");
    mounted.pointer_down(apply);
    assert_eq!(mounted.mouse_capture(), Some(owner), "real Apply press owns capture");
    mounted.change_provider(|source| {
        source.denied = Some(row);
        source.date_caption = Some(DateTimeCellPresentation {
            caption:  "Read-only due".into(),
            severity: Severity::Neutral,
            subdued:  true,
        });
        source.events.push(DataInvalidationEvent::PolicyInvalidated {
            scope: PolicyInvalidationScope::Cells(vec![(row, column)]),
        });
        source.events.push(DataInvalidationEvent::CellsInvalidated {
            rows:    vec![row],
            columns: ColumnInvalidationScope::Specific(vec![column]),
        });
    });
    let withdrawn = wide_frame(&mut mounted);
    assert_eq!(mounted.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
    assert_eq!(mounted.mouse_capture(), None);
    assert!(!picker(&mounted, node).window_popup_open());
    assert!(!input_ready(&mounted, node));
    assert!(!scene_has_text(&withdrawn, "Apply"));
    assert!(scene_has_text(&withdrawn, "Read-only due"));
    assert_ne!(mounted.tree.hit_test(apply.x, apply.y).map(|hit| hit.widget_id), Some(owner));
    mounted.pointer_up(apply);
    assert!(mounted.writes().is_empty());
    assert_eq!(picker(&mounted, node).value(), value());
    assert_eq!(picker(&mounted, node).working(), working, "withdrawal is not implicit Cancel");
    mounted.change_provider(|source| source.denied = None);
    wide_frame(&mut mounted);
    assert_eq!(target(&mounted, column, row), (node, owner));
    assert!(input_ready(&mounted, node));
    assert_eq!(picker(&mounted, node).value(), value());
}

#[test]
fn listview_resident_date_policy_masks_default_and_custom_realized_content() {
    use crate::{
        core::{text_engine::GlyphRun, widget::PaintContext},
        widgets::list_view::{CellPainter, DefaultCellPainter},
    };
    struct Observe {
        column: ColumnId,
        values: std::rc::Rc<std::cell::RefCell<Vec<ValueState<CellValue>>>>,
    }
    impl CellPainter for Observe {
        fn paint_cell(
            &self,
            cx: &mut PaintContext,
            rect: RectF,
            row: RowId,
            column: ColumnId,
            value: ValueState<CellValue>,
            shaped: Option<&GlyphRun>,
            selected: bool,
            size: f32,
            padding: f32,
        ) {
            if column == self.column {
                self.values.borrow_mut().push(value.clone());
            }
            DefaultCellPainter.paint_cell(cx, rect, row, column, value, shaped, selected, size, padding);
        }
    }
    let base = CellCapabilities {
        editable: true,
        committable: true,
        ..Default::default()
    };
    for policy in [
        CellCapabilities { redacted: true, ..base },
        CellCapabilities { readable: false, ..base },
        CellCapabilities { visible: false, ..base },
    ] {
        let (mut mounted, column) = mounted_with_policy(value(), Some(policy));
        let frame = wide_frame(&mut mounted);
        let core = mounted.list().test_core_weak().upgrade().unwrap();
        let expected = if policy.visible { ValueState::Denied { reason: None } } else { ValueState::Missing };
        assert_eq!(core.borrow().realized_cell_value_state(mounted.rows[0].raw(), column), expected);
        assert!(
            core.borrow()
                .cms
                .mounted_composite_choice_targets()
                .iter()
                .all(|(key, _)| key.column_id != column)
        );
        assert_eq!(presentation_reads(&mounted), 0);
        assert!(!scene_has_text(&frame, "2026-11-20"));
        assert!(!scene_has_text(&frame, "Prepared due date"));
        let observed = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        mounted
            .tree
            .node_mut(mounted.root)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ListView<Provider>>()
            .unwrap()
            .set_cell_painter(Box::new(Observe {
                column,
                values: observed.clone(),
            }));
        mounted.tree.mark_paint_dirty(mounted.body);
        let custom = wide_frame(&mut mounted);
        assert_eq!(observed.borrow().is_empty(), !policy.visible, "visible masked content reaches the painter, invisible cells do not");
        assert!(observed.borrow().iter().all(|value| *value == expected));
        assert!(!scene_has_text(&custom, "2026-11-20"));
        assert_eq!(presentation_reads(&mounted), 0, "Paint never asks the provider for a masked caption");
    }
}

#[test]
fn listview_date_redaction_withdraws_active_popup_without_display_or_commit() {
    let (mut mounted, column) = mounted(value());
    wide_frame(&mut mounted);
    wide_frame(&mut mounted);
    let row = mounted.rows[0];
    let (node, owner) = target(&mounted, column, row);
    open(&mut mounted, node);
    mounted.change_provider(|source| {
        source.date_capabilities = Some(CellCapabilities {
            editable: true,
            committable: true,
            redacted: true,
            ..Default::default()
        });
        source.events.push(DataInvalidationEvent::PolicyInvalidated {
            scope: PolicyInvalidationScope::Cells(vec![(row, column)]),
        });
    });
    let frame = wide_frame(&mut mounted);
    assert!(!input_ready(&mounted, node));
    assert!(!picker(&mounted, node).window_popup_open());
    assert_eq!(mounted.mouse_capture(), None);
    assert_eq!(mounted.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
    assert!(!scene_has_text(&frame, "Apply"));
    assert!(!scene_has_text(&frame, "Prepared due date"));
    assert!(!scene_has_text(&frame, "2026-11-20"));
    let core = mounted.list().test_core_weak().upgrade().unwrap();
    core.borrow_mut().commit_resident_date(
        CompositeChoiceRoleKey {
            row_id:    row.raw(),
            column_id: column,
        },
        DateTimeSelection::Date(date(23)),
    );
    assert!(mounted.writes().is_empty());
    mounted.change_provider(|source| source.date_capabilities = None);
    wide_frame(&mut mounted);
    assert_eq!(target(&mounted, column, row), (node, owner));
    assert!(input_ready(&mounted, node));
    assert_eq!(picker(&mounted, node).value(), value());
}
