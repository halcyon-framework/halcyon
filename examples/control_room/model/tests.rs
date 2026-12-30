use super::*;

#[test]
fn control_room_numeric_undo_exact_return_preserves_spelling_and_other_subjects() {
    use super::super::commands::{NumericKey, NumericOrigin};

    for origin in [NumericOrigin::Inspector, NumericOrigin::PointRow] {
        for field in [PointField::Setpoint, PointField::High] {
            let mut model = Model::new(Page::Console);
            let key = NumericKey {
                point:    PointId(6),
                property: InspectorProperty::Point(field),
            };
            let other = NumericKey {
                point:    PointId(2),
                property: InspectorProperty::Point(PointField::Low),
            };
            assert!(model.submit_numeric(other, NumericOrigin::PointRow, "-".into()).is_err());
            let pending = model.pending_points();
            let initial_draft = model.point(PointId(7)).unwrap().draft.clone();
            let accepted = model.inspector_text(key.point, key.property);
            let typed_value = model.point(key.point).unwrap().number(field);
            let changed = format!("{accepted}6");
            let revision = model.data_revision;
            model.input_numeric(key, origin, accepted.clone()).unwrap();
            assert_eq!(model.data_revision, revision, "an identical initial projection is inert");

            model.input_numeric(key, origin, changed.clone()).unwrap();
            assert_eq!(model.inspector_text(key.point, key.property), changed);
            assert!(model.numeric_pending(key));
            assert_eq!(model.pending_points(), pending + 1);
            model.point_filter = Filter::Edited;
            assert!(model.visible_points().contains(&key.point));

            model.input_numeric(key, origin, accepted.clone()).unwrap();
            assert!(!model.inspector.raw.contains_key(&(key.point, key.property)));
            assert!(!model.numeric_pending(key));
            assert_eq!(model.pending_points(), pending);
            assert!(!model.visible_points().contains(&key.point));
            assert_eq!(model.point(key.point).unwrap().number(field), typed_value);
            let revision = model.data_revision;
            model.input_numeric(key, origin, accepted.clone()).unwrap();
            assert_eq!(model.data_revision, revision, "an identical Undo echo is inert");

            model.input_numeric(key, origin, changed.clone()).unwrap();
            assert!(model.numeric_pending(key), "Redo is an ordinary distinct raw change");
            assert!(model.visible_points().contains(&key.point));
            let revision = model.data_revision;
            model.input_numeric(key, origin, changed).unwrap();
            assert_eq!(model.data_revision, revision, "a repeated raw echo is inert");
            for raw in [typed_value.to_string(), format!("{accepted}0"), "-".into()] {
                model.input_numeric(key, origin, raw.clone()).unwrap();
                assert_eq!(model.inspector_text(key.point, key.property), raw);
                assert!(model.numeric_pending(key), "alternate spellings and partial input stay raw");
                assert_eq!(model.point(key.point).unwrap().number(field), typed_value);
            }

            assert!(model.submit_numeric(key, origin, "bad".into()).is_err());
            let rejection = model.numeric_error(key).unwrap().to_owned();
            let revision = (model.revision, model.data_revision);
            model.input_numeric(key, origin, "bad".into()).unwrap();
            assert_eq!(model.numeric_error(key), Some(rejection.as_str()), "an unchanged rejected spelling keeps its current rejection");
            assert!(model.numeric_pending(key));
            assert_eq!(model.pending_points(), pending + 1);
            assert_eq!((model.revision, model.data_revision), revision, "an identical rejected raw echo is inert");

            model.input_numeric(key, origin, "different".into()).unwrap();
            assert!(model.numeric_error(key).is_none(), "a different spelling clears the stale rejection");
            assert!(model.numeric_pending(key));
            assert!(model.submit_numeric(key, origin, "bad".into()).is_err());
            model.input_numeric(key, origin, accepted.clone()).unwrap();
            assert!(model.numeric_error(key).is_none());
            assert!(!model.numeric_pending(key));
            assert_eq!(model.inspector_text(key.point, key.property), accepted);
            assert_eq!(model.pending_points(), pending);
            assert_eq!(model.inspector_text(other.point, other.property), "-");
            assert!(model.numeric_error(other).is_some());
            assert_eq!(model.point(PointId(7)).unwrap().draft, initial_draft);
        }
    }
}

#[test]
fn control_room_numeric_undo_to_staged_point_and_setting_keeps_real_pending() {
    use super::super::commands::{NumericKey, NumericOrigin};

    let mut model = Model::new(Page::Console);
    let point = NumericKey {
        point:    PointId(6),
        property: InspectorProperty::Point(PointField::Setpoint),
    };
    let setting = NumericKey {
        point:    PointId(6),
        property: InspectorProperty::Setting(Setting::Output),
    };
    model.submit_numeric(point, NumericOrigin::PointRow, "420.123".into()).unwrap();
    model.submit_numeric(setting, NumericOrigin::Inspector, "52.567".into()).unwrap();
    for (key, origin, accepted) in [(point, NumericOrigin::PointRow, "420.12"), (setting, NumericOrigin::Inspector, "52.6")] {
        assert_eq!(model.inspector_text(key.point, key.property), accepted);
        assert!(model.numeric_pending(key));
        model.input_numeric(key, origin, format!("{accepted}7")).unwrap();
        model.input_numeric(key, origin, accepted.into()).unwrap();
        assert!(!model.inspector.raw.contains_key(&(key.point, key.property)));
        assert!(model.numeric_pending(key), "the accepted staged value still differs from committed data");
        let revision = model.data_revision;
        model.input_numeric(key, origin, accepted.into()).unwrap();
        assert_eq!(model.data_revision, revision);
    }

    model.point_filter = Filter::Edited;
    assert_eq!(model.visible_points(), [PointId(6), PointId(7)]);
    assert_eq!(model.pending_points(), 2);
    assert_eq!(model.apply_points().unwrap(), 2);
    assert_eq!(model.point(point.point).unwrap().setpoint, 420.123);
    assert_eq!(model.inspector.value(setting.point, Setting::Output), Value::Number(52.567));
    assert!(!model.numeric_pending(point));
    assert!(!model.numeric_pending(setting));
    assert_eq!(model.pending_points(), 0);
}

#[test]
fn control_room_numeric_undo_then_apply_keeps_hidden_accepted_precision() {
    use super::super::commands::{NumericKey, NumericOrigin};

    let mut model = Model::new(Page::Console);
    let point = NumericKey {
        point:    PointId(6),
        property: InspectorProperty::Point(PointField::High),
    };
    let setting = NumericKey {
        point:    PointId(6),
        property: InspectorProperty::Setting(Setting::Output),
    };
    model.submit_numeric(point, NumericOrigin::PointRow, "480.0031".into()).unwrap();
    model.submit_numeric(setting, NumericOrigin::Inspector, "52.567".into()).unwrap();
    model.apply_points().unwrap();
    for (key, origin, accepted) in [(point, NumericOrigin::PointRow, "480.00"), (setting, NumericOrigin::Inspector, "52.6")] {
        assert_eq!(model.inspector_text(key.point, key.property), accepted);
        model.input_numeric(key, origin, format!("{accepted}9")).unwrap();
        model.input_numeric(key, origin, accepted.into()).unwrap();
        assert!(!model.numeric_pending(key));
    }

    let revision = (model.revision, model.data_revision, model.point(point.point).unwrap().revision, model.events.len());
    assert_eq!(model.apply_points().unwrap(), 0);
    assert_eq!(model.point(point.point).unwrap().high.to_bits(), 480.0031_f64.to_bits());
    assert_eq!(model.inspector.value(setting.point, Setting::Output), Value::Number(52.567));
    assert_eq!((model.revision, model.data_revision, model.point(point.point).unwrap().revision, model.events.len()), revision);

    // Explicit submission retains its own authority to stage the displayed number.
    model.submit_numeric(point, NumericOrigin::PointRow, "480.00".into()).unwrap();
    assert_eq!(model.point(point.point).unwrap().number(PointField::High), 480.0);
    assert!(model.numeric_pending(point));
}

#[test]
fn control_room_restored_dialog_target_is_independent_of_the_table_point() {
    let mut model = Model::new(Page::Forms);
    let table_target = model.point(PointId(2)).unwrap().setpoint;
    assert_eq!(model.compressor_target, 62.0);
    for (key, value, rule) in [
        (
            "setpoint.target",
            Value::Number(66.5),
            Rule::Number {
                min:      40.0,
                max:      68.0,
                decimals: 1,
            },
        ),
        ("setpoint.approved", Value::Flag(false), Rule::Flag),
        ("setpoint.reason", Value::Text("Local review".into()), Rule::Text { required: true }),
    ] {
        model.register(FieldKey(key), Group::Setpoint, value, rule);
    }

    assert!(model.confirm_setpoint().is_err());
    assert_eq!(model.compressor_target, 62.0);
    model.set_value(FieldKey("setpoint.approved"), Value::Flag(true)).unwrap();
    model.confirm_setpoint().unwrap();
    assert_eq!(model.compressor_target, 66.5);
    assert_eq!(model.point(PointId(2)).unwrap().setpoint, table_target);
    assert_eq!(model.events.front().unwrap().source, "PIC-2041");
}

#[test]
fn control_room_inspector_keeps_raw_drafts_qualified_and_applies_settings_atomically() {
    use super::super::commands::{NumericKey, NumericOrigin};
    let mut model = Model::new(Page::Console);
    let subject = PointId(6);
    let input = |model: &mut Model, property, raw: &str| model.input_numeric(NumericKey { point: subject, property }, NumericOrigin::Inspector, raw.into());
    let target = InspectorProperty::Point(PointField::Setpoint);
    input(&mut model, target, "420.0").unwrap();
    assert_eq!(model.inspector_text(subject, target), "420.0");
    assert_eq!(model.point(subject).unwrap().number(PointField::Setpoint), 410.0);
    model.tick(0.25);
    assert_eq!(model.inspector_text(subject, target), "420.0");
    model
        .edit_inspector_value(subject, InspectorProperty::Setting(Setting::Output), Value::Number(52.5))
        .unwrap();
    assert_eq!(model.inspector.value(subject, Setting::Output), Value::Number(52.5));
    let low = InspectorProperty::Point(PointField::Low);
    input(&mut model, low, "bad").unwrap();
    assert!(
        model
            .submit_numeric(
                NumericKey {
                    point:    subject,
                    property: low,
                },
                NumericOrigin::Inspector,
                "bad".into()
            )
            .is_err()
    );
    assert_eq!(model.inspector_text(subject, low), "bad");
    assert!(model.apply_points().is_err());
    assert_eq!(model.point(subject).unwrap().setpoint, 410.0);
    input(&mut model, low, "310").unwrap();
    assert!(
        model
            .edit_inspector_value(subject, InspectorProperty::Setting(Setting::RawHigh), Value::Number(3.0))
            .is_err()
    );
    assert_eq!(model.inspector.value(subject, Setting::RawHigh), Value::Number(20.0));
    model.select_point(Some(PointId(2))).unwrap();
    assert!(input(&mut model, target, "430").is_err());
    assert_ne!(model.inspector_text(PointId(2), target), "420.0");
    model.select_point(Some(subject)).unwrap();
    assert_eq!(model.inspector_text(subject, target), "420.0");
    assert_eq!(model.apply_points().unwrap(), 2);
    assert_eq!(model.point(subject).unwrap().setpoint, 420.0);
    model
        .edit_inspector_value(subject, InspectorProperty::Setting(Setting::Output), Value::Number(70.0))
        .unwrap();
    model.revert_points();
    assert_eq!(model.inspector.value(subject, Setting::Output), Value::Number(52.5));
    model.remove_point(subject).unwrap();
    assert!(input(&mut model, target, "440").is_err());
    assert!(model.inspector.raw.keys().all(|(id, _)| *id != subject));
}

#[test]
fn control_room_asset_alarm_follows_subject_and_removed_point_has_no_fake_value() {
    let mut model = Model::new(Page::Console);
    assert_eq!(model.asset_alarm().unwrap().value, 86.4);
    model.selected_asset = 0;
    assert!(model.asset_alarm().is_none());
    assert_ne!(model.asset_readings(), model.asset_readings_at(1));
    model.selected_asset = 1;
    model.remove_point(PointId(4)).unwrap();
    assert!(model.asset_alarm().is_none());
    assert!(!model.acknowledge());
}

#[test]
fn control_room_validation_sample_has_real_pending_value_and_revert() {
    let mut model = Model::new(Page::Rows);
    model.register_validation_target();
    let key = FieldKey("validation.target");
    assert_eq!(model.fields[&key].value.number(), 58.5);
    assert_eq!(model.fields[&key].committed.number(), 55.0);
    assert_eq!(model.pending(Group::Parameters), 1);
    model.revert_group(Group::Parameters);
    model.register_validation_target();
    assert_eq!(model.fields[&key].raw, "55.0");
    assert_eq!(model.pending(Group::Parameters), 0);
}

#[test]
fn control_room_template_is_an_undoable_draft_and_never_implicitly_saves() {
    let mut model = Model::new(Page::Forms);
    let key = FieldKey("template.name");
    model.register(key, Group::Plan, Value::Text("Template".into()), Rule::Text { required: true });
    model.edit_text(key, "Saved plan".into()).unwrap();
    model.apply_group(Group::Plan).unwrap();
    model.load_template(Group::Plan);
    assert_eq!(model.fields[&key].value, Value::Text("Template".into()));
    assert_eq!(model.fields[&key].committed, Value::Text("Saved plan".into()));
    assert_eq!(model.pending(Group::Plan), 1);
    model.undo_draft().unwrap();
    assert_eq!(model.fields[&key].raw, "Saved plan");
}

#[test]
fn control_room_pressure_range_preflights_both_endpoints_and_undoes_one_edit() {
    let mut model = Model::new(Page::Rows);
    for (key, value) in [("limits.min", 40.0), ("limits.max", 65.0)] {
        model.register(
            FieldKey(key),
            Group::Parameters,
            Value::Number(value),
            Rule::Number {
                min:      0.0,
                max:      100.0,
                decimals: 1,
            },
        );
    }

    let revision = model.revision;
    assert!(model.pressure_range(70.0, 60.0).is_err());
    assert_eq!(model.revision, revision);
    model.pressure_range(38.0, 68.0).unwrap();
    assert_eq!(model.pending(Group::Parameters), 2);
    model.undo_draft().unwrap();
    assert_eq!(model.fields[&FieldKey("limits.min")].value.number(), 40.0);
    assert_eq!(model.fields[&FieldKey("limits.max")].value.number(), 65.0);
    assert_eq!(model.pending(Group::Parameters), 0);
}

#[test]
fn control_room_plan_weights_refuse_atomically_and_can_recover() {
    let mut model = Model::new(Page::Forms);
    for key in ["beam.weight.1", "beam.weight.2", "beam.weight.3", "beam.weight.4"] {
        model.register(
            FieldKey(key),
            Group::Plan,
            Value::Number(25.0),
            Rule::Number {
                min:      0.0,
                max:      100.0,
                decimals: 1,
            },
        );
    }

    model.edit_text(FieldKey("beam.weight.1"), "40".into()).unwrap();
    assert!(model.apply_group(Group::Plan).is_err());
    assert_eq!(model.fields[&FieldKey("beam.weight.1")].committed.number(), 25.0);
    model.edit_text(FieldKey("beam.weight.2"), "10".into()).unwrap();
    assert_eq!(model.apply_group(Group::Plan).unwrap(), 2);
}

#[test]
fn control_room_gateway_check_is_local_and_tracks_the_tested_value() {
    let mut model = Model::new(Page::Rows);
    model.register(FieldKey("validation.gateway"), Group::Parameters, Value::Text("invalid".into()), Rule::Text { required: true });
    model.test_gateway();
    assert_eq!(model.gateway_check, Some(("invalid".into(), false)));
    model.edit_text(FieldKey("validation.gateway"), "192.0.2.7".into()).unwrap();
    model.test_gateway();
    assert_eq!(model.gateway_check, Some(("192.0.2.7".into(), true)));
}

#[test]
fn control_room_equipment_changes_readings_and_only_visible_trends_tick() {
    let mut model = Model::new(Page::Anatomy);
    let initial = model.asset_readings();
    model.selected_asset = 0;
    assert_ne!(model.asset_readings(), initial);
    let samples = model.telemetry.samples.clone();
    assert!(!model.tick(1.0));
    assert_eq!(model.telemetry.samples, samples);
    model.register(FieldKey("workbench.tab"), Group::Session, Value::Choice(0), Rule::Choice(4));
    model.set_value(FieldKey("workbench.tab"), Value::Choice(2)).unwrap();
    assert!(model.tick(1.0));
    model.page = Page::Rows;
    assert!(!model.tick(1.0));
}

#[test]
fn control_room_navigation_has_five_stable_pages_and_console_default() {
    let model = Model::new(Page::Console);
    assert_eq!(model.page.number(), 4);
    for (index, page) in Page::ALL.into_iter().enumerate() {
        assert_eq!(Page::from_number(index + 1), Some(page));
        assert!(!page.title().is_empty());
        assert!(!page.descriptor().is_empty());
    }

    assert_eq!(Page::from_number(0), None);
    assert_eq!(Page::from_number(6), None);
}

#[test]
fn control_room_invalid_numeric_draft_preserves_committed_value_and_can_recover() {
    let mut model = Model::new(Page::Rows);
    let key = FieldKey("test.target");
    model.register(
        key,
        Group::Parameters,
        Value::Number(58.5),
        Rule::Number {
            min:      40.0,
            max:      68.0,
            decimals: 1,
        },
    );
    model.edit_text(key, "96.0".into()).unwrap();
    assert!(model.apply_group(Group::Parameters).is_err());
    assert_eq!(model.fields[&key].committed.number(), 58.5);
    assert_eq!(model.fields[&key].raw, "96.0");
    model.edit_text(key, "62.0".into()).unwrap();
    assert_eq!(model.apply_group(Group::Parameters).unwrap(), 1);
    assert_eq!(model.fields[&key].committed.number(), 62.0);
}

#[test]
fn control_room_registration_on_navigation_does_not_replace_an_existing_draft() {
    let mut model = Model::new(Page::Forms);
    let key = FieldKey("test.notes");
    model.register(key, Group::Plan, Value::Text("Initial".into()), Rule::Text { required: false });
    model.edit_text(key, "Retained draft".into()).unwrap();
    model.page = Page::Console;
    model.page = Page::Forms;
    model.register(key, Group::Plan, Value::Text("Initial".into()), Rule::Text { required: false });
    assert_eq!(model.fields[&key].raw, "Retained draft");
}

#[test]
fn control_room_form_apply_preflights_every_field_and_revert_is_local() {
    let mut model = Model::new(Page::Forms);
    for key in ["test.a", "test.b"] {
        model.register(FieldKey(key), Group::Plan, Value::Text("Saved".into()), Rule::Text { required: true });
    }

    model.edit_text(FieldKey("test.a"), "Draft".into()).unwrap();
    model.edit_text(FieldKey("test.b"), "".into()).unwrap();
    assert!(model.apply_group(Group::Plan).is_err());
    assert_eq!(model.fields[&FieldKey("test.a")].committed, Value::Text("Saved".into()));
    model.revert_group(Group::Plan);
    assert_eq!(model.pending(Group::Plan), 0);
}

#[test]
fn control_room_point_table_and_inspector_use_one_typed_draft() {
    let mut model = Model::new(Page::Console);
    model.edit_point(PointId(6), PointField::Setpoint, Edit::Number(420.0)).unwrap();
    assert_eq!(model.point(PointId(6)).unwrap().number(PointField::Setpoint), 420.0);
    assert_eq!(model.point(PointId(6)).unwrap().setpoint, 410.0);
    assert!(model.edit_point(PointId(6), PointField::Low, Edit::Number(500.0)).is_err());
    assert_eq!(model.point(PointId(6)).unwrap().low, 300.0);
    model.apply_points().unwrap();
    assert_eq!(model.point(PointId(6)).unwrap().setpoint, 420.0);
}

#[test]
fn control_room_point_filter_empty_add_duplicate_and_remove_recover() {
    let mut model = Model::new(Page::Console);
    assert_eq!(model.points.len(), 64);
    model.point_search = "not-present".into();
    assert!(model.visible_points().is_empty());
    model.point_search.clear();
    let id = model.add_point(false).unwrap();
    let duplicate = model.add_point(true).unwrap();
    assert_ne!(id, duplicate);
    assert_eq!(model.points.len(), 66);
    model.remove_point(id).unwrap();
    assert!(model.edit_point(id, PointField::Value, Edit::Number(1.0)).is_err());
    assert!(model.point(duplicate).is_some());

    let remaining: Vec<_> = model.points.iter().map(|point| point.id).collect();
    for id in remaining {
        model.remove_point(id).unwrap();
    }

    assert!(model.points.is_empty());
    assert_eq!(model.selected_point, None);
    assert!(model.add_point(true).is_err());
    let fresh = model.add_point(false).unwrap();
    assert_eq!(model.visible_points(), vec![fresh]);
    assert_eq!(model.selected_point, Some(fresh));
    assert!(fresh.0 > duplicate.0);
    assert_eq!(model.point(fresh).unwrap().description, "New local point");
    model.point(fresh).unwrap().validate().unwrap();
}

#[test]
fn control_room_alarm_acknowledgment_retains_the_condition_and_logs_once() {
    let mut model = Model::new(Page::Console);
    assert!(model.acknowledge());
    let count = model.events.len();
    assert!(!model.acknowledge());
    assert_eq!(model.events.len(), count);
    let point = model.point(PointId(4)).unwrap();
    assert!(point.alarm());
    assert!(point.acknowledged);
}

#[test]
fn control_room_ticks_are_bounded_and_do_not_replace_numeric_drafts() {
    let mut model = Model::new(Page::Console);
    model.edit_point(PointId(6), PointField::Value, Edit::Number(411.25)).unwrap();
    for _ in 0..500 {
        assert!(model.tick(1.0));
    }

    assert!(model.telemetry.samples.len() <= telemetry::CAPACITY);
    model.telemetry.window_seconds = 7200.0;
    let history = model.telemetry.visible();
    assert_eq!(history.last().unwrap().seconds - history.first().unwrap().seconds, 7200.0);
    assert_eq!(model.point(PointId(6)).unwrap().number(PointField::Value), 411.25);
    assert_eq!(model.selected_point, Some(PointId(6)));
    for point in &model.points {
        let history = model.point_history(point);
        assert!(history.len() <= 92);
        assert_eq!(history.last().unwrap().0 - history.first().unwrap().0, 1800.0);
    }

    let end = model.telemetry.samples.back().unwrap().seconds;
    model.telemetry.paused = true;
    assert!(!model.tick(1.0));
    assert_eq!(model.telemetry.samples.back().unwrap().seconds, end);
    model.page = Page::Rows;
    assert!(!model.tick(1.0));
}

#[test]
fn control_room_windows_select_real_contiguous_samples() {
    let mut model = Model::new(Page::Console);
    let visible = model.telemetry.visible();
    assert_eq!(visible.last().unwrap().values, [86.4, 64.3, 408.0, 2.84]);
    assert!(visible.first().unwrap().values[0] < 85.0);
    let vibration_min = visible.iter().map(|sample| sample.values[3]).fold(f64::INFINITY, f64::min);
    assert!(vibration_min < 2.5 && visible.last().unwrap().values[3] > vibration_min + 0.3);
    assert!(
        visible
            .iter()
            .all(|sample| (63.3..=65.0).contains(&sample.values[1]) && (407.1..=408.7).contains(&sample.values[2]))
    );
    assert!(visible.windows(2).all(|pair| pair[1].seconds > pair[0].seconds));
    assert_eq!(visible.last().unwrap().seconds - visible.first().unwrap().seconds, 1800.0);

    // Ten thousand fast updates must not replace two hours with a few minutes.
    for _ in 0..10_000 {
        assert!(model.tick(0.01));
        let samples = &model.telemetry.samples;
        let start = samples.back().unwrap().seconds - 7200.0;
        assert!(samples.front().unwrap().seconds <= start);
        assert!(samples[1].seconds > start);
        assert!(samples.len() <= telemetry::CAPACITY);
    }

    let retained = model.telemetry.samples.clone();
    for window in [300.0, 1800.0, 7200.0] {
        model.telemetry.window_seconds = window;
        let visible = model.telemetry.visible();
        assert_eq!(visible.last(), retained.back());
        assert_eq!(visible.first().unwrap().seconds, retained.back().unwrap().seconds - window);
        assert!(visible.windows(2).all(|pair| pair[1].seconds > pair[0].seconds));
    }

    assert_eq!(model.telemetry.samples, retained);

    model.telemetry.paused = true;
    assert!(!model.tick(120.0));
    assert_eq!(model.telemetry.samples, retained);
    model.telemetry.paused = false;
    assert!(model.tick(0.25));
    assert_eq!(model.telemetry.samples.back().unwrap().seconds, retained.back().unwrap().seconds + 0.25);
    assert!((model.telemetry.samples.back().unwrap().values[0] - retained.back().unwrap().values[0]).abs() < 0.02);

    // A long admitted interval still has a bounded, complete rolling horizon.
    assert!(model.tick(8000.0));
    let visible = model.telemetry.visible();
    assert_eq!(visible.last().unwrap().seconds - visible.first().unwrap().seconds, 7200.0);
    assert!(model.telemetry.samples.len() <= telemetry::CAPACITY);

    let mut batched = Telemetry::default();
    let mut partitioned = Telemetry::default();
    assert!(batched.tick(81.25));
    for _ in 0..325 {
        assert!(partitioned.tick(0.25));
    }

    assert_eq!(batched.samples, partitioned.samples);
}

#[test]
fn control_room_signal_histories_share_archive_time_and_have_irregular_visible_travel() {
    let mut model = Model::new(Page::Console);
    let samples = model.telemetry.visible();
    assert_eq!(samples.len(), 91);
    for (channel, minimum) in [40.0, 24.0, 12.0, 24.0].into_iter().enumerate() {
        let min = samples.iter().map(|sample| sample.values[channel]).fold(f64::INFINITY, f64::min);
        let max = samples.iter().map(|sample| sample.values[channel]).fold(f64::NEG_INFINITY, f64::max);
        let domain = DISPLAY_DOMAINS[channel];
        assert!(min >= domain.0 && max <= domain.1, "channel {channel}: {min}..{max}");
        let travel = (max - min) / (domain.1 - domain.0) * 82.4;
        assert!(travel >= minimum, "channel {channel}: {travel}");
        // The intermediate samples must carry local irregularity, not a few
        // straight knot segments or a phase-shifted shared wave.
        let bends = samples
            .windows(3)
            .filter(|triple| {
                let a = triple[1].values[channel] - triple[0].values[channel];
                let b = triple[2].values[channel] - triple[1].values[channel];
                (a - b).abs() > (domain.1 - domain.0) * 0.001
            })
            .count();
        assert!(bends > 50, "channel {channel}: {bends} bends");
        let point = model.point(CHANNEL_POINTS[channel]).unwrap();
        assert_eq!(model.point_history(point), samples.iter().map(|sample| (sample.seconds, sample.values[channel])).collect::<Vec<_>>());
    }

    assert_eq!(model.point(PointId(8)).unwrap().high, 4.5);
    assert_eq!(model.points.iter().filter(|point| point.alarm()).count(), 1);
    assert_eq!(model.pending_points(), 1);
    assert_eq!((0..6).map(|asset| model.asset_readings_at(asset)[7]).collect::<Vec<_>>(), [1420.0, 1385.0, 1410.0, 0.0, 1398.0, 1377.0]);
    assert_eq!((model.asset_summary(6), model.asset_summary(7), model.asset_summary(8)), ("Run".into(), "Stby".into(), "38.1 °C".into()));
    let a = model.point_history(model.point(PointId(1)).unwrap());
    let b = model.point_history(model.point(PointId(15)).unwrap());
    assert!(a.windows(2).zip(b.windows(2)).any(|(a, b)| (a[1].1 - a[0].1) * (b[1].1 - b[0].1) < 0.0));
    let retained = a[10];
    model.tick(0.25);
    assert!(model.point_history(model.point(PointId(1)).unwrap()).contains(&retained));
    let cutoff = InspectorProperty::Setting(Setting::Cutoff);
    assert!(model.edit_inspector_value(PointId(6), cutoff, Value::Number(1.0)).is_err());
    model.edit_inspector_value(PointId(6), cutoff, Value::Flag(true)).unwrap();
    assert_eq!(model.inspector.value(PointId(6), Setting::Cutoff), Value::Flag(true));
    model.revert_points();
    assert_eq!(model.inspector.value(PointId(6), Setting::Cutoff), Value::Flag(false));
}

#[test]
fn control_room_initial_point_rows_match_the_console_sample() {
    let model = Model::new(Page::Console);
    let expected = [
        ("PT-2101", "Suction pressure", 12.40, 10.0, 16.0, "Auto", Some(12.50)),
        ("PT-2102", "Discharge pressure", 64.30, 40.0, 68.0, "Auto", Some(64.00)),
        ("TI-2102A", "Bearing temp. NDE", 78.2, 0.0, 85.0, "Monitor", None),
        ("TI-2102B", "Bearing temp. DE", 86.4, 0.0, 85.0, "Monitor", None),
        ("TT-2103", "Aftercooler outlet", 112.4, 60.0, 125.0, "Auto", Some(110.0)),
        ("FI-2102", "Export flow", 408.0, 300.0, 480.0, "Cascade", Some(410.0)),
        ("FI-2104", "Recycle flow", 31.2, 0.0, 220.0, "Auto", Some(0.0)),
        ("VI-2102A", "Vibration DE", 2.84, 0.0, 4.5, "Monitor", None),
        ("VI-2102B", "Vibration NDE", 2.51, 0.0, 4.5, "Monitor", None),
        ("PDI-2106", "Seal gas ΔP", 6.85, 4.0, 10.0, "Auto", Some(7.0)),
        ("PI-2151", "Lube oil pressure", 2.38, 1.80, 3.20, "Monitor", None),
        ("TI-2152", "Lube oil temp.", 52.7, 40.0, 65.0, "Auto", Some(50.0)),
        ("LI-2155", "Oil reservoir level", 71.5, 40.0, 90.0, "Auto", Some(70.0)),
        ("ZI-2102", "Axial displacement", 0.12, -0.40, 0.40, "Monitor", None),
    ];
    assert_eq!(model.points.len(), 64);
    for (point, expected) in model.points.iter().zip(expected) {
        assert_eq!(
            (
                point.tag.as_str(),
                point.description.as_str(),
                point.value,
                point.number(PointField::Low),
                point.number(PointField::High),
                point.mode(),
                point.has_setpoint().then(|| point.number(PointField::Setpoint))
            ),
            expected
        );
        point.validate().unwrap();
    }

    let recycle = model.point(PointId(7)).unwrap();
    assert_eq!(recycle.draft.len(), 1);
    assert_eq!(recycle.draft[&PointField::High], Edit::Number(220.0));
    assert!(!recycle.draft.contains_key(&PointField::Setpoint));
    assert_eq!(model.points.iter().filter(|point| !point.draft.is_empty()).count(), 1);
    let readings = model.asset_readings();
    assert_eq!((readings[4], readings[9], readings[11], readings[12], readings[13]), (31.2, 78.2, 2.51, 2.38, 6.85));
}

#[test]
fn control_room_numeric_input_survives_selection_and_stages_once() {
    use super::super::commands::{NumericKey, NumericOrigin};
    let mut model = super::Model::new(super::Page::Console);
    let key = NumericKey {
        point:    super::PointId(6),
        property: super::InspectorProperty::Point(super::PointField::Setpoint),
    };
    model.input_numeric(key, NumericOrigin::PointRow, "420".into()).unwrap();
    assert_eq!(model.point(key.point).unwrap().number(super::PointField::Setpoint), 410.0);
    assert_eq!(model.inspector_text(key.point, key.property), "420");
    model.select_point(Some(super::PointId(1))).unwrap();
    model.point_search = "pressure".into();
    assert_eq!(model.inspector_text(key.point, key.property), "420");
    assert!(model.input_numeric(key, NumericOrigin::Inspector, "430".into()).is_err());
    model.submit_numeric(key, NumericOrigin::PointRow, "420".into()).unwrap();
    let revision = model.point(key.point).unwrap().revision;
    assert_eq!(model.point(key.point).unwrap().number(super::PointField::Setpoint), 420.0);
    model.submit_numeric(key, NumericOrigin::PointRow, "420".into()).unwrap();
    assert_eq!(model.point(key.point).unwrap().revision, revision);
}

#[test]
fn control_room_numeric_apply_refuses_partial_input_atomically_and_recovers() {
    use super::super::commands::{NumericKey, NumericOrigin};
    let mut model = super::Model::new(super::Page::Console);
    let key = NumericKey {
        point:    super::PointId(6),
        property: super::InspectorProperty::Point(super::PointField::Setpoint),
    };
    model.input_numeric(key, NumericOrigin::PointRow, "4e".into()).unwrap();
    assert!(model.apply_points().is_err());
    assert_eq!(model.inspector_text(key.point, key.property), "4e");
    assert_eq!(model.point(key.point).unwrap().setpoint, 410.0);
    model.cancel_numeric(key, NumericOrigin::PointRow).unwrap();
    assert_eq!(model.inspector_text(key.point, key.property), "410.00");
    model.input_numeric(key, NumericOrigin::PointRow, "420".into()).unwrap();
    model.apply_points().unwrap();
    assert_eq!(model.point(key.point).unwrap().setpoint, 420.0);
    model.input_numeric(key, NumericOrigin::PointRow, "-".into()).unwrap();
    model.revert_points();
    assert_eq!(model.inspector_text(key.point, key.property), "420.00");
}

#[test]
fn control_room_numeric_removed_and_read_only_subjects_refuse() {
    use super::super::commands::{NumericKey, NumericOrigin};
    let mut model = super::Model::new(super::Page::Console);
    for (point, field) in [(6, super::PointField::Value), (4, super::PointField::Setpoint)] {
        assert!(
            model
                .input_numeric(
                    NumericKey {
                        point:    super::PointId(point),
                        property: super::InspectorProperty::Point(field),
                    },
                    NumericOrigin::PointRow,
                    "1".into()
                )
                .is_err()
        );
    }

    let key = NumericKey {
        point:    super::PointId(11),
        property: super::InspectorProperty::Point(super::PointField::Low),
    };
    model.input_numeric(key, NumericOrigin::PointRow, "1.".into()).unwrap();
    model.remove_point(key.point).unwrap();
    assert!(model.submit_numeric(key, NumericOrigin::PointRow, "1.9".into()).is_err());
    assert!(!model.inspector.raw.contains_key(&(key.point, key.property)));
}
