use super::{
    super::super::super::model::{GOALS, Model, Page},
    *,
};
use halcyon::{
    core::{
        app::EngineTicker,
        layout::Constraints,
        math::Size,
        scene::SceneNode,
        theme::Theme,
        widget_tree::{NodeId, WidgetTree},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{checkbox::Checkbox, flex::Flex, list_view::ListView, text_field::TextField},
};
use std::rc::Rc;

fn mounted() -> (Shared, WidgetTree, Ui, halcyon::core::widget_tree::NodeId) {
    let shared = Model::shared(Page::Forms);
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::row().with_spacing(24.0).with_align_items(halcyon::core::layout::Alignment::Stretch)), None, 0);
    let actions: Actions = Rc::new(|_| {});
    let mut ui = Ui::default();
    let alarm_column = super::super::super::super::compose::column(&mut tree, root, halcyon::core::layout::FlexParams::fixed(536.0), 0.0);
    let goal_column = super::super::super::super::compose::column(&mut tree, root, halcyon::core::layout::FlexParams::fixed(786.0), 0.0);
    alarms(
        &mut tree,
        alarm_column,
        &mut Fields {
            shared:  &shared,
            actions: &actions,
            ui:      &mut ui,
            group:   Group::Loop,
        },
    );
    goals(
        &mut tree,
        goal_column,
        &mut Fields {
            shared:  &shared,
            actions: &actions,
            ui:      &mut ui,
            group:   Group::Plan,
        },
    );
    (shared, tree, ui, root)
}

#[allow(dead_code)] // Called by the feature-selected native library fixture.
pub(crate) fn assert_sheet03_numeric_rows(mut frame: impl FnMut(&mut WidgetTree, NodeId, &Theme)) {
    let (shared, mut tree, mut ui, root) = mounted();
    let mut fields = Vec::new();
    let mut inputs = Vec::new();
    for (index, &(_, _, _, value, _, delay)) in ALARMS.iter().enumerate() {
        inputs.push((FieldKey(value), format!("{}.{index}", 73 - index * 6)));
        inputs.push((FieldKey(delay), format!("3.{index}")));
    }

    for (index, goal) in GOALS.iter().enumerate() {
        inputs.push((FieldKey(goal.limit_key), format!("{}.{index}1", 51 + index)));
    }

    for (key, raw) in &inputs {
        shared.lock().unwrap().edit_text(*key, raw.clone()).unwrap();
    }

    let mut initial = Vec::new();
    for (index, theme) in [Theme::dark(), Theme::light(), Theme::dark()].into_iter().enumerate() {
        let model = shared.lock().unwrap().clone();
        ui.project(&mut tree, &model);
        ui.project_theme(&mut tree, &theme, &model);
        for _ in 0..if index == 0 { 2 } else { 1 } {
            frame(&mut tree, root, &theme);
        }

        let current: Vec<_> = tree
            .iter_nodes()
            .filter_map(|(id, node)| node.widget().as_any().is::<TextField>().then_some((id, tree.widget_id_for_node(id))))
            .collect();
        assert_eq!(current.len(), 18, "five Values, five Delays and eight Limits are actual resident fields after Layout");
        let checks: Vec<_> = tree
            .iter_nodes()
            .filter_map(|(id, node)| node.widget().as_any().is::<Checkbox>().then_some(id))
            .collect();
        assert_eq!(checks.len(), 5);
        for id in checks {
            let rect = tree.get_rect(id).unwrap();
            assert!(rect.width > 0.0);
            assert_eq!(rect.height, 24.0);
        }
        if fields.is_empty() {
            fields = current;
        } else {
            assert_eq!(fields, current, "the realized editor mounts survive palette changes");
        }

        for (_, raw) in &inputs {
            assert!(
                tree.iter_nodes()
                    .any(|(_, node)| node.widget().as_any().downcast_ref::<TextField>().is_some_and(|field| field.text() == raw))
            );
        }

        let geometry: Vec<_> = fields
            .iter()
            .map(|(id, identity)| {
                assert_eq!(tree.widget_id_for_node(*id), *identity);
                let rect = tree.get_rect(*id).unwrap();
                let content = tree.get_content_size(*id).unwrap();
                assert!(rect.width > 0.0 && rect.height > 0.0 && content.width.is_finite() && content.height.is_finite());
                assert_eq!(rect.height, 24.0, "the actual form row allocation");
                rect
            })
            .collect();
        if initial.is_empty() {
            initial = geometry;
        } else {
            assert_eq!(geometry, initial);
        }
    }
}

#[test]
fn control_room_sheet03_tables_publish_authored_data_and_rows() {
    fn captions(nodes: &[SceneNode]) -> Vec<&str> {
        nodes
            .iter()
            .flat_map(|node| match node {
                SceneNode::Text(node) => vec![node.text.as_str()],
                SceneNode::Clip(node) => captions(&node.children),
                SceneNode::Layer(node) => captions(&node.children),
                SceneNode::Scroll(node) => captions(&node.children),
                SceneNode::RetainedFragment(node) => captions(&node.children),
                _ => Vec::new(),
            })
            .collect()
    }

    let (shared, mut tree, mut ui, root) = mounted();
    let snapshot = shared.lock().unwrap().clone();
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    let mut text = FontManagerTextEngine::new();
    for theme in [Theme::dark(), Theme::light()] {
        ui.project(&mut tree, &snapshot);
        ui.project_theme(&mut tree, &theme, &snapshot);
        ticker.begin_frame();
        let scene = halcyon::core::app::build_scene(
            &mut tree,
            root,
            Constraints::tight(Size::new(1400.0, 240.0)),
            &theme,
            &mut text,
            &halcyon::core::icons::builtin_registry(),
            0,
            0.016,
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
        let mut tables: Vec<_> = tree
            .iter_nodes()
            .filter_map(|(id, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<ListView<tables::FieldSource>>()
                    .map(|table| (table.row_count(), tree.get_rect(id).unwrap()))
            })
            .collect();
        tables.sort_by_key(|(rows, _)| *rows);
        assert_eq!(tables.len(), 2);
        for ((rows, bounds), (expected, width, height)) in tables.iter().zip([(5, 536.0, 160.0), (8, 786.0, 218.0)]) {
            assert_eq!(*rows, expected);
            assert_eq!(bounds.width, width);
            assert_eq!(bounds.height, height);
        }

        let content = captions(&scene.root);
        for &(name, _, _, key, enabled, delay) in &ALARMS {
            assert!(content.contains(&name), "published alarm row {name}");
            assert!(snapshot.fields.contains_key(&FieldKey(key)));
            assert!(snapshot.fields.contains_key(&FieldKey(enabled)));
            assert!(snapshot.fields.contains_key(&FieldKey(delay)));
        }
        for goal in &GOALS {
            assert!(content.contains(&goal.structure), "published goal row {}", goal.structure);
            assert!(snapshot.fields.contains_key(&FieldKey(goal.limit_key)));
            assert!(snapshot.fields.contains_key(&FieldKey(goal.key)));
        }
        for header in ["Limit", "On", "Value bar", "Priority", "Delay s", "Structure", "Current"] {
            assert!(content.contains(&header), "published table heading {header}");
        }
    }
}

#[test]
fn control_room_sheet03_apply_revert_and_plan_save_cancel_validate_independent_drafts() {
    let (shared, _, _, _) = mounted();
    let mut model = shared.lock().unwrap();
    assert_eq!(
        ["alarm.hh.delay", "alarm.h.delay", "alarm.l.delay", "alarm.ll.delay", "alarm.dev.delay"].map(|key| model.fields[&FieldKey(key)].value.number()),
        [0.0, 5.0, 5.0, 0.0, 30.0]
    );
    assert!(!model.fields[&FieldKey("alarm.dev.on")].value.flag());
    assert_eq!(
        GOALS.map(|goal| (goal.structure, goal.limit, goal.current)),
        [
            ("PTV 60", 57.0, 57.6),
            ("Spinal cord", 45.0, 38.2),
            ("Parotid L", 26.0, 27.4),
            ("Parotid R", 26.0, 22.9),
            ("Brainstem", 54.0, 41.6),
            ("Mandible", 70.0, 51.3),
            ("Larynx", 40.0, 31.6),
            ("Oral cavity", 35.0, 29.8)
        ]
    );
    let value = FieldKey("alarm.hh");
    let delay = FieldKey("alarm.hh.delay");
    let enabled = FieldKey("alarm.hh.on");
    let goal = &GOALS[2];
    let limit = FieldKey(goal.limit_key);
    assert!(!goal.met(&model));
    model.edit_text(value, "73.1".into()).unwrap();
    model.edit_text(delay, "-1".into()).unwrap();
    model.set_value(enabled, Value::Flag(false)).unwrap();
    assert!(model.apply_group(Group::Loop).is_err());
    assert_eq!(model.fields[&value].committed.number(), 72.0);
    assert!(model.fields[&enabled].committed.flag());
    assert_eq!(model.fields[&delay].raw, "-1");
    model.edit_text(delay, "3.1".into()).unwrap();
    assert_eq!(model.apply_group(Group::Loop).unwrap(), 3);
    model.edit_text(limit, "28.30".into()).unwrap();
    assert!(goal.met(&model), "same comparison uses the edited limit");
    model.apply_group(Group::Plan).unwrap();
    model.edit_text(value, "74.0".into()).unwrap();
    model.edit_text(delay, "4e".into()).unwrap();
    model.edit_text(limit, "200".into()).unwrap();
    assert!(model.apply_group(Group::Plan).is_err());
    assert_eq!(model.fields[&limit].committed.number(), 28.3);
    model.revert_group(Group::Loop);
    assert_eq!(model.fields[&value].raw, "73.1");
    assert_eq!(model.fields[&delay].raw, "3.1");
    assert!(!model.fields[&enabled].value.flag());
    assert_eq!(model.fields[&limit].raw, "200", "Loop Revert preserves the independent plan draft");
    model.revert_group(Group::Plan);
    assert_eq!(model.fields[&limit].raw, "28.30");
    assert_eq!(model.pending(Group::Loop), 0);
    assert_eq!(model.pending(Group::Plan), 0);
}
