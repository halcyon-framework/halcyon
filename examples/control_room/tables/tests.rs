use super::{
    super::model::{Group, Page, Rule},
    *,
};

#[test]
fn control_room_clinical_readings_keep_the_same_value_font_in_warning() {
    use halcyon::{
        core::{
            event::KeyboardAuthorityMode,
            icons::builtin_registry,
            math::RectF,
            scene::{SceneBuilder, SceneNode, TextNode},
            text_engine::TextEngine,
            theme::Theme,
            widget::PaintContext,
            widget_tree::WidgetTree,
        },
        platform::{font_manager::DesktopFont, font_manager_text_engine::FontManagerTextEngine},
        widgets::list_view::cell_painter::CellPainter,
    };

    fn texts(nodes: &[SceneNode]) -> Vec<TextNode> {
        nodes
            .iter()
            .flat_map(|node| match node {
                SceneNode::Text(text) => vec![text.clone()],
                SceneNode::Clip(clip) => texts(&clip.children),
                _ => Vec::new(),
            })
            .collect()
    }

    let (model, _, rows, column) = provider();
    let current = FieldKey("table.quantity.a");
    let limit = FieldKey("table.quantity.b");
    let entry = Entry::GoalReading {
        current,
        limit,
        at_least: true,
    };
    let entries = std::rc::Rc::new([(rows[0], vec![entry.clone()])].into());
    let facts = std::rc::Rc::new(std::cell::RefCell::new(paint::Facts::new(entries, vec![column])));
    let painter = paint::Painter::new(facts.clone());
    let mut engine = FontManagerTextEngine::new();
    for theme in [Theme::dark(), Theme::light()] {
        let mut reference = None;
        for goal in [19.4, 20.0, 19.4] {
            let value = {
                let mut state = model.lock().unwrap();
                state.set_value(current, Value::Number(19.4)).unwrap();
                state.set_value(limit, Value::Number(goal)).unwrap();
                facts.borrow_mut().project(&state);
                entry.value(&state).unwrap()
            };
            let tree = WidgetTree::new();
            let mut scene = SceneBuilder::new();
            let icons = builtin_registry();
            let timeline = Default::default();
            let animations = Default::default();
            let mut overlays = Vec::new();
            let mut tooltips = Vec::new();
            let mut cx = PaintContext::new(
                &tree,
                &mut scene,
                &theme,
                &mut engine,
                &icons,
                0,
                &timeline,
                &animations,
                &mut overlays,
                &mut tooltips,
                2.0,
                None,
                KeyboardAuthorityMode::Navigation,
            );
            let rect = RectF::new(31.5, 47.25, 140.0, 24.0);
            painter.paint_cell(&mut cx, rect, rows[0], column, ValueState::Ready(value), None, false, 13.0, 6.0);
            let output = texts(&scene.build().root);
            let number = output.iter().find(|text| text.text == "19.4 Gy").unwrap();
            let run = engine
                .shape_bound_text(&number.text, number.font_size, number.binding.as_ref().unwrap())
                .unwrap();
            let medium = theme.ui_text(13.0, DesktopFont::Medium).binding(&engine.font_face_catalog().unwrap()).unwrap();
            assert_eq!(number.binding.as_ref(), Some(&medium));
            assert!((number.position.x + run.width - rect.right() + 6.0).abs() < 0.01);
            let actual = (number.binding.clone(), number.font_size, number.position.y + run.ascent);
            assert_eq!(reference.get_or_insert_with(|| actual.clone()), &actual);

            let marker = output.iter().find(|text| text.text == "▼ ");
            assert_eq!(marker.is_some(), goal > 19.4);
            if let Some(marker) = marker {
                assert_ne!(marker.binding, number.binding);
                let run = engine
                    .shape_bound_text(&marker.text, marker.font_size, marker.binding.as_ref().unwrap())
                    .unwrap();
                assert!((marker.position.x + run.width - number.position.x).abs() < 0.01);
                assert_eq!(format!("{}{}", marker.text, number.text), "▼ 19.4 Gy");
            }
        }
    }
}

fn provider() -> (Shared, FieldSource, [RowId; 2], ColumnId) {
    let model = Model::shared(Page::Forms);
    {
        let mut state = model.lock().unwrap();
        for (key, initial, group) in [("table.quantity.a", 7.5, Group::Loop), ("table.quantity.b", 12.0, Group::Plan)] {
            state.register(
                FieldKey(key),
                group,
                Value::Number(initial),
                Rule::Number {
                    min:      0.0,
                    max:      100.0,
                    decimals: 2,
                },
            );
        }
    }
    let rows = [RowId::from_raw(101), RowId::from_raw(900_007)];
    let column = ColumnId::new();
    let cells = std::rc::Rc::new(
        rows.into_iter()
            .zip([
                vec![Entry::editor(FieldKey("table.quantity.a"), "≥", "Gy")],
                vec![Entry::editor(FieldKey("table.quantity.b"), "", "s")],
            ])
            .collect::<HashMap<_, _>>(),
    );
    let dependencies = cells
        .iter()
        .map(|(row, cells)| (*row, cells.iter().flat_map(Entry::dependencies).flatten().collect()))
        .collect();
    let source = FieldSource {
        model: model.clone(),
        rows: rows.to_vec(),
        cells,
        columns: [(column, 0)].into(),
        dependencies,
        observed: BTreeMap::new(),
        revision: None,
        order_revision: OrderRevision(0),
        published_order: OrderRevision(0),
    };
    (model, source, rows, column)
}

#[test]
fn control_room_sheet_tables_keep_raw_submit_cancel_and_identity_separate() {
    let (model, mut source, rows, column) = provider();
    let key = FieldKey("table.quantity.a");
    let other = FieldKey("table.quantity.b");
    assert!(source.edit_text_cell(rows[1], column, TextCellEdit::Change("13.50".into())));
    assert!(source.edit_text_cell(rows[0], column, TextCellEdit::Change("4e".into())));
    let spec = source.text_cell_editor(rows[0], column).unwrap();
    assert_eq!((spec.text.as_str(), spec.validation, spec.pending), ("4e", ControlValidationState::Error, true));
    assert_eq!(source.text_cell_affixes(rows[0], column).unwrap(), TextAffixes::new("≥", "Gy").unwrap());
    assert_eq!(source.read_cell(rows[0], column), ValueState::Ready(CellValue::Float(7.5)));
    assert!(!source.edit_text_cell(rows[0], column, TextCellEdit::Submit("4e".into())));
    let revision = model.lock().unwrap().revision;
    assert!(source.edit_text_cell(rows[0], column, TextCellEdit::Change("4e".into())));
    assert_eq!(model.lock().unwrap().revision, revision, "an identical rejected echo preserves feedback");
    assert!(source.edit_text_cell(rows[0], column, TextCellEdit::Cancel));
    {
        let state = model.lock().unwrap();
        assert_eq!((state.fields[&key].raw.as_str(), state.fields[&key].value.number()), ("7.50", 7.5));
        assert!(state.fields[&key].error.is_none());
        assert_eq!(state.fields[&other].raw, "13.50");
        assert!(state.fields[&other].dirty());
    }
    source.rows.reverse();
    source.order_revision = OrderRevision(1);
    assert_eq!(source.locate_row(OrderRevision(1), rows[0]), ValueState::Ready(Some(1)));
    assert!(source.edit_text_cell(rows[0], column, TextCellEdit::Change("8.25".into())));
    let revision = model.lock().unwrap().revision;
    assert!(source.edit_text_cell(rows[0], column, TextCellEdit::Submit("8.25".into())));
    {
        let state = model.lock().unwrap();
        assert_eq!(state.revision, revision, "submit validates without duplicating Change");
        assert_eq!(state.fields[&key].committed.number(), 7.5, "submit never applies a group");
        assert_eq!(state.fields[&key].value.number(), 8.25);
        assert_eq!(state.fields[&other].value.number(), 13.5);
    }
    assert!(!source.edit_text_cell(RowId::from_raw(500_009), column, TextCellEdit::Change("99".into())));
    model.lock().unwrap().fields.remove(&key);
    assert!(!source.capabilities(rows[0], column).readable);
    assert!(source.text_cell_editor(rows[0], column).is_none());
    assert_eq!(source.read_cell(rows[0], column), ValueState::Missing);
    assert!(!source.edit_text_cell(rows[0], column, TextCellEdit::Submit("9.00".into())));
}

#[test]
fn control_room_sheet_tables_goal_comparison_keeps_direction_equality_and_absence() {
    use super::super::model::{GoalComparison, compare_goal};
    use halcyon::{
        core::{
            animation::Timeline,
            event::KeyboardAuthorityMode,
            icons::builtin_registry,
            math::RectF,
            scene::{SceneBuilder, SceneNode},
            theme::Theme,
            widget::PaintContext,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::list_view::cell_painter::CellPainter,
    };

    fn captions(nodes: &[SceneNode]) -> Vec<String> {
        nodes
            .iter()
            .flat_map(|node| match node {
                SceneNode::Text(node) => vec![node.text.clone()],
                SceneNode::Clip(node) => captions(&node.children),
                _ => Vec::new(),
            })
            .collect()
    }

    let (model, _, rows, column) = provider();
    let current = FieldKey("table.quantity.a");
    let limit = FieldKey("table.quantity.b");
    for (number, at_least, expected, caption, result) in [
        (7.5, true, GoalComparison::Below, "▼ 7.5 Gy", "Not met"),
        (20.0, false, GoalComparison::Above, "▲ 20.0 Gy", "Not met"),
        (12.0, true, GoalComparison::Met, "12.0 Gy", "Met"),
        (12.0, false, GoalComparison::Met, "12.0 Gy", "Met"),
    ] {
        model.lock().unwrap().set_value(current, Value::Number(number)).unwrap();
        let reading = Entry::GoalReading { current, limit, at_least };
        let outcome = Entry::GoalResult { current, limit, at_least };
        let columns = [column, ColumnId::new()];
        let entries = std::rc::Rc::new([(rows[0], vec![reading.clone(), outcome.clone()])].into());
        let facts = std::rc::Rc::new(std::cell::RefCell::new(paint::Facts::new(entries, columns.to_vec())));
        let values = {
            let state = model.lock().unwrap();
            assert_eq!(compare_goal(&state, current, limit, at_least), Some(expected));
            facts.borrow_mut().project(&state);
            [reading.value(&state).unwrap(), outcome.value(&state).unwrap()]
        };
        let painter = paint::Painter::new(facts.clone());
        for theme in [Theme::dark(), Theme::light()] {
            let tree = WidgetTree::new();
            let mut scene = SceneBuilder::new();
            let mut text = FontManagerTextEngine::new();
            let icons = builtin_registry();
            let timeline = Timeline::default();
            let animations = Default::default();
            let mut overlays = Vec::new();
            let mut tooltips = Vec::new();
            let mut cx = PaintContext::new(
                &tree,
                &mut scene,
                &theme,
                &mut text,
                &icons,
                0,
                &timeline,
                &animations,
                &mut overlays,
                &mut tooltips,
                2.0,
                None,
                KeyboardAuthorityMode::Navigation,
            );
            for (index, value) in values.iter().enumerate() {
                painter.paint_cell(
                    &mut cx,
                    RectF::new(31.5 + index as f32 * 140.0, 47.25, 140.0, 24.0),
                    rows[0],
                    columns[index],
                    ValueState::Ready(value.clone()),
                    None,
                    false,
                    13.0,
                    6.0,
                );
            }
            let output = captions(&scene.build().root);
            let expected = caption.trim_start_matches("▲ ").trim_start_matches("▼ ");
            assert!(output.iter().any(|text| text == expected));
            if caption.starts_with("▲ ") || caption.starts_with("▼ ") {
                assert!(output.iter().any(|text| text == &caption[..4]));
            }
            assert!(output.iter().any(|text| text == result));
        }

        let mut state = model.lock().unwrap();
        state.fields.remove(&limit);
        assert_eq!(compare_goal(&state, current, limit, at_least), None);
        assert!(outcome.value(&state).is_none());
        assert!(facts.borrow_mut().project(&state));
        drop(state);
        model.lock().unwrap().register(
            limit,
            Group::Plan,
            Value::Number(12.0),
            Rule::Number {
                min:      0.0,
                max:      100.0,
                decimals: 2,
            },
        );
    }
}
