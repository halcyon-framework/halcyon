use super::*;
use crate::{
    commands::{NumericKey, NumericOrigin},
    model::Page,
};
use halcyon::{
    core::{
        app::{EngineTicker, layout_tree},
        layout::Constraints,
        math::Size,
        rect_authority::LayoutAuthorityGuard,
        theme::Theme,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::text_field::TextField,
};

#[test]
fn control_room_series_unrelated_edits_retain_graphs_and_extreme_limits_project() {
    use crate::{
        model::{FieldKey, Setting, Value},
        sheets,
    };
    use halcyon::{core::widget::Widget, widgets::sparkline::LineChart};

    let shared = Model::shared(Page::Console);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
    let snapshot = shared.lock().unwrap().clone();
    ui.project(&mut tree, &snapshot);
    let mut graph_tree = WidgetTree::new();
    let graph_root = graph_tree.create_root(Box::new(Flex::column()), None, 0);
    let mut graph_ui = Ui::default();
    for channel in 0..4 {
        let handle = halcyon::core::composition::mount(
            &mut graph_tree,
            graph_root,
            halcyon::core::composition::widget(LineChart::new(crate::charts::presentation(&snapshot, channel, snapshot.telemetry.window_seconds))).capture(),
        )
        .unwrap();
        crate::charts::bind(&mut graph_ui, handle, channel, |model| model.telemetry_visible());
    }
    let range = ui.point_form.as_ref().unwrap().prepared.borrow().range(6).unwrap().clone();
    let range = halcyon::core::composition::mount(
        &mut graph_tree,
        graph_root,
        halcyon::core::composition::widget(halcyon::widgets::linear_gauge::RangeIndicator::new(range)).capture(),
    )
    .unwrap();
    graph_ui.project(&mut graph_tree, &snapshot);
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    let mut text = FontManagerTextEngine::new();
    let mut settle = |tree: &mut WidgetTree| {
        ticker.begin_frame();
        halcyon::core::app::build_scene(
            tree,
            graph_root,
            Constraints::tight(Size::new(640.0, 350.0)),
            &Theme::dark(),
            &mut text,
            &halcyon::core::icon::IconRegistry::new(&[]),
            0,
            0.0,
            &mut Default::default(),
            &mut Default::default(),
            None,
            2.0,
            None,
            None,
            false,
            &mut Vec::new(),
            None,
            None,
            halcyon::core::event::KeyboardAuthorityMode::Navigation,
        );
    };
    settle(&mut graph_tree);
    let presentations = |tree: &WidgetTree| {
        tree.iter_nodes()
            .filter_map(|(id, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<LineChart>()
                    .map(|chart| (id, chart.id(), chart.presentation().clone()))
            })
            .collect::<Vec<_>>()
    };
    let initial = presentations(&tree);
    assert_eq!(initial.len(), 68, "four actual telemetry widgets and 64 retained row histories");
    let builds = ui.point_form.as_ref().unwrap().prepared.borrow().history_builds;
    let ranges = ui.point_form.as_ref().unwrap().prepared.borrow().range_builds;
    let samples = shared.lock().unwrap().telemetry.samples.clone();
    let graph_ids: Vec<_> = graph_tree
        .iter_nodes()
        .filter_map(|(id, node)| node.widget().as_any().is::<LineChart>().then_some(id))
        .collect();
    let dirty = |tree: &WidgetTree| {
        graph_ids
            .iter()
            .map(|id| {
                let node = tree.node(*id).unwrap();
                (node.dirty_layout, node.dirty_paint)
            })
            .collect::<Vec<_>>()
    };
    let clean = dirty(&graph_tree);
    assert!(clean.iter().filter(|(_, paint)| !paint).count() >= 4, "ordinary Build settles visible chart paints");

    for step in 0..8 {
        let snapshot = {
            let mut model = shared.lock().unwrap();
            model.set_value(FieldKey("console.bias"), Value::Number(5.0 + f64::from(step))).unwrap();
            model
                .edit_inspector_value(PointId(6), InspectorProperty::Setting(Setting::Output), Value::Number(48.0 + f64::from(step)))
                .unwrap();
            model.clone()
        };
        ui.project(&mut tree, &snapshot);
        graph_ui.project(&mut graph_tree, &snapshot);
        assert_eq!(presentations(&tree), initial);
        assert_eq!(ui.point_form.as_ref().unwrap().prepared.borrow().history_builds, builds);
        assert_eq!(ui.point_form.as_ref().unwrap().prepared.borrow().range_builds, ranges);
        assert!(std::sync::Arc::ptr_eq(&samples, &snapshot.telemetry.samples));
        assert_eq!(dirty(&graph_tree), clean, "unrelated edits do not invalidate graph layout or paint");
        settle(&mut graph_tree);
    }

    // The real finite numeric ingress accepts these limits. Presentation padding
    // must not change their values, overflow, or reject an otherwise valid edit.
    for (field, raw) in [(PointField::High, "1.7e308"), (PointField::Low, "-1.7e308")] {
        let key = NumericKey {
            point:    PointId(6),
            property: InspectorProperty::Point(field),
        };
        let snapshot = {
            let mut model = shared.lock().unwrap();
            model.submit_numeric(key, NumericOrigin::PointRow, raw.into()).unwrap();
            assert_eq!(model.point(PointId(6)).unwrap().number(field), raw.parse::<f64>().unwrap());
            model.clone()
        };
        ui.project(&mut tree, &snapshot);
        let presentation = ui.point_form.as_ref().unwrap().prepared.borrow().range(6).unwrap().clone();
        graph_tree
            .update_widget(&range, |range, effects| {
                if range.set_presentation(presentation) {
                    effects.invalidate_paint();
                }
            })
            .unwrap();
        settle(&mut graph_tree);
        let cache = ui.point_form.as_ref().unwrap().prepared.borrow();
        let range = cache.range(6).unwrap();
        assert_eq!(range.interval(), Some((snapshot.point(PointId(6)).unwrap().number(PointField::Low), 1.7e308)));
        assert!(range.domain().0.is_finite() && range.domain().1.is_finite());
        assert_eq!(range.value(), Some(408.0));
        assert_eq!(cache.history_builds, builds);
    }

    let snapshot = {
        let mut model = shared.lock().unwrap();
        assert!(model.telemetry.tick(0.25));
        model.data_changed();
        model.clone()
    };
    ui.project(&mut tree, &snapshot);
    assert_ne!(presentations(&tree), initial);
    assert_eq!(ui.point_form.as_ref().unwrap().prepared.borrow().history_builds, builds + 64);

    let before = presentations(&tree);
    let snapshot = {
        let mut model = shared.lock().unwrap();
        model.edit_point(PointId(4), PointField::High, crate::model::Edit::Number(90.0)).unwrap();
        model.apply_points().unwrap();
        assert!(!model.point(PointId(4)).unwrap().alarm());
        model.clone()
    };
    ui.project(&mut tree, &snapshot);
    assert_ne!(presentations(&tree), before, "accepted alarm and limit changes update their presentation");
    assert_eq!(ui.point_form.as_ref().unwrap().prepared.borrow().history_builds, builds + 64);
    graph_ui.project(&mut graph_tree, &snapshot);
    settle(&mut graph_tree);
    assert!(!std::sync::Arc::ptr_eq(&samples, &snapshot.telemetry.samples));

    let before = presentations(&tree);
    let snapshot = {
        let mut model = shared.lock().unwrap();
        model.telemetry.window_seconds = 300.0;
        model.changed();
        model.clone()
    };
    ui.project(&mut tree, &snapshot);
    let after = presentations(&tree);
    assert_eq!(before.iter().zip(&after).filter(|(before, after)| before != after).count(), 4, "window selection changes telemetry only");
    assert_eq!(ui.point_form.as_ref().unwrap().prepared.borrow().history_builds, builds + 64);
}

fn inside_row(tree: &WidgetTree, mut node: halcyon::core::widget_tree::NodeId, root: halcyon::core::widget_tree::NodeId) -> bool {
    while let Some(parent) = tree.parent(node) {
        if parent == root {
            return true;
        }
        node = parent;
    }
    false
}

#[test]
fn control_room_numeric_real_rows_keep_fields_across_palette_filter_and_columns() {
    let shared = Model::shared(Page::Console);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut grid = GridBuilder::new(&mut tree, root, 1540.0, 464.0, Surface::Pane);
    let mut ui = Ui::default();
    let mut form = PointForm::mount(&mut grid, &shared, &actions, &mut ui);
    grid.finish();
    let rows: Vec<_> = form.rows.values().map(|row| tree.resolve_widget(&row.root).unwrap()).collect();
    let initial: Vec<_> = tree
        .iter_nodes()
        .filter_map(|(id, node)| {
            (node.widget().as_any().is::<TextField>()
                && tree.parent(id).is_some_and(|parent| tree.node(parent).unwrap().widget().as_any().is::<Grid>())
                && rows.iter().any(|&row| inside_row(&tree, id, row)))
            .then_some((id, tree.widget_id_for_node(id)))
        })
        .collect();
    assert_eq!(initial.len(), 64 * 3);
    assert_eq!(shared.lock().unwrap().selected_point, Some(PointId(6)));
    let key = NumericKey {
        point:    PointId(6),
        property: InspectorProperty::Point(PointField::Setpoint),
    };
    shared.lock().unwrap().input_numeric(key, NumericOrigin::PointRow, "420".into()).unwrap();
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    let mut text = FontManagerTextEngine::new();
    for theme in [Theme::dark(), Theme::light(), Theme::dark()] {
        let snapshot = shared.lock().unwrap().clone();
        form.project(&mut tree, &snapshot);
        form.project_theme(&mut tree, &theme, &snapshot);
        ticker.begin_frame();
        {
            let _layout = LayoutAuthorityGuard::enter();
            layout_tree(&mut tree, root, Constraints::tight(Size::new(1540.0, 464.0)), &theme, &mut text, None);
        }

        assert!(
            tree.iter_nodes()
                .any(|(_, node)| node.widget().as_any().downcast_ref::<TextField>().is_some_and(|field| field.text() == "420"))
        );
        assert_eq!(shared.lock().unwrap().point(PointId(6)).unwrap().number(PointField::Setpoint), 410.0);
        for &(id, identity) in &initial {
            assert_eq!(tree.widget_id_for_node(id), identity);
            assert_eq!(tree.get_rect(id).unwrap().height, 24.0, "point editors fit their real row allocation");
        }

        for row in form.rows.values() {
            let row = tree.resolve_widget(&row.root).unwrap();
            let column = tree.children(row)[0];
            let content = tree.children(column)[0];
            let holder = tree.children(content)[0];
            let allocation = tree.children(holder)[0];
            let check = tree.children(allocation)[0];
            assert!(tree.node(check).unwrap().widget().as_any().is::<Checkbox>());
            let rect = tree.get_rect(check).unwrap();
            assert_eq!((rect.x, rect.width, rect.height), (8.0, 14.0, 24.0));
            assert_eq!(rect.center().x, 15.0, "selection stays centered in the 30px identity column");
        }
    }

    let low = form.columns.iter().find(|(_, kind, _)| *kind == PointColumn::Low).unwrap().0;
    let low_index = form.columns.iter().position(|(id, _, _)| *id == low).unwrap();
    let low_slot = tree.children(rows[0])[low_index];
    let low_owner = tree
        .iter_nodes()
        .find_map(|(id, node)| (inside_row(&tree, id, low_slot) && node.widget().as_any().is::<TextField>()).then_some(node.id()))
        .unwrap();
    form.toggle(low);
    let snapshot = shared.lock().unwrap().clone();
    form.project(&mut tree, &snapshot);
    let mut focus = halcyon::core::event::FocusManager::new();
    focus.rebuild_focus_chain(&tree, root);
    assert!(!focus.focus_chain().contains(&low_owner), "a hidden column excludes its actual editor before another layout");
    {
        let mut model = shared.lock().unwrap();
        model.point_search = "no match".into();
        model.data_changed();
    }
    let snapshot = shared.lock().unwrap().clone();
    form.project(&mut tree, &snapshot);
    assert!(form.rows.values().all(|row| !tree.read_widget(&row.root, |row| row.visible).unwrap()));
    form.toggle(low);
    {
        let mut model = shared.lock().unwrap();
        model.point_search.clear();
        model.data_changed();
    }
    let snapshot = shared.lock().unwrap().clone();
    form.project(&mut tree, &snapshot);
    assert_eq!(form.rows.len(), 64);
    focus.rebuild_focus_chain(&tree, root);
    assert!(focus.focus_chain().contains(&low_owner), "the same shown column resumes ordinary eligibility");
    for &(id, identity) in &initial {
        assert_eq!(tree.widget_id_for_node(id), identity);
    }

    let target = form.rows.get(&PointId(11)).unwrap();
    let row = tree.resolve_widget(&target.root).unwrap();
    let low_field = tree
        .iter_nodes()
        .filter(|(id, _)| inside_row(&tree, *id, row))
        .find_map(|(_, node)| node.widget().as_any().downcast_ref::<TextField>().filter(|field| field.text() == "1.80"));
    assert!(low_field.is_some(), "PI-2151 has an actual visible numeric Low control");
}

#[test]
fn control_room_numeric_capture_leave_keeps_the_original_field_subject() {
    use halcyon::{
        core::{
            event::{InteractionDomainState, KeyboardAuthorityMode},
            event_router::EventRouter,
        },
        runtime::actions::ActionId,
    };
    let shared = Model::shared(Page::Console);
    let key = NumericKey {
        point:    PointId(6),
        property: InspectorProperty::Point(PointField::Setpoint),
    };
    shared.lock().unwrap().submit_numeric(key, NumericOrigin::PointRow, "420".into()).unwrap();
    shared.lock().unwrap().input_numeric(key, NumericOrigin::PointRow, "4e".into()).unwrap();
    let observed = Rc::new(RefCell::new(Vec::new()));
    let output = observed.clone();
    let actions: Actions = Rc::new(move |command| output.borrow_mut().push(command));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut grid = GridBuilder::new(&mut tree, root, 1540.0, 464.0, Surface::Pane);
    let mut ui = Ui::default();
    let form = PointForm::mount(&mut grid, &shared, &actions, &mut ui);
    grid.finish();
    let row = tree.resolve_widget(&form.rows[&key.point].root).unwrap();
    let field = tree
        .iter_nodes()
        .find_map(|(id, node)| {
            (inside_row(&tree, id, row) && node.widget().as_any().downcast_ref::<TextField>().is_some_and(|field| field.text() == "4e")).then_some(id)
        })
        .unwrap();
    let identity = tree.widget_id_for_node(field).unwrap();
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    ticker.begin_frame();
    let mut text = FontManagerTextEngine::new();
    {
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut tree, root, Constraints::tight(Size::new(1540.0, 464.0)), &Theme::dark(), &mut text, None);
    }

    let mut state = InteractionDomainState::new();
    let mut router = EventRouter::new();
    router.request_focus_for_widget(&mut tree, identity, &mut state);
    assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(root), &mut state, &mut text, None));
    assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Capture);
    assert!(router.handle_engine_action(&mut tree, ActionId::RELEASE_CAPTURE, Some(root), &mut state, &mut text, None));
    assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
    let commands = observed.borrow();
    assert_eq!(commands.len(), 1);
    let Command::NumericLeave(subject, origin, owner) = &commands[0] else {
        panic!("the actual cancel callback")
    };
    assert_eq!(*subject, key);
    assert_eq!(*origin, NumericOrigin::PointRow);
    assert!(!numeric::leave_preserves_draft(&tree, owner));
    shared.lock().unwrap().cancel_numeric(*subject, *origin).unwrap();
    assert_eq!(shared.lock().unwrap().inspector_text(key.point, key.property), "420.00");
    assert_eq!(tree.widget_id_for_node(field), Some(identity));
}

#[test]
fn control_room_numeric_only_added_and_removed_rows_change_mounts() {
    let shared = Model::shared(Page::Console);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut grid = GridBuilder::new(&mut tree, root, 1540.0, 464.0, Surface::Pane);
    let mut ui = Ui::default();
    let mut form = PointForm::mount(&mut grid, &shared, &actions, &mut ui);
    grid.finish();
    let retained = form.rows[&PointId(6)].root.clone();
    let node = tree.resolve_widget(&retained).unwrap();
    let added = shared.lock().unwrap().add_point(false).unwrap();
    let snapshot = shared.lock().unwrap().clone();
    form.project(&mut tree, &snapshot);
    assert_eq!(form.rows.len(), 65);
    let retired = form.rows[&added].root.clone();
    shared.lock().unwrap().remove_point(added).unwrap();
    let snapshot = shared.lock().unwrap().clone();
    form.project(&mut tree, &snapshot);
    assert!(tree.resolve_widget(&retired).is_err());
    assert_eq!(tree.resolve_widget(&retained).unwrap(), node);
    assert_eq!(form.rows.len(), 64);
}
