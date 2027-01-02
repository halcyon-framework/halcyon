use super::{
    super::{
        commands::{NumericKey, NumericOrigin},
        model::{Model, Page},
        ui::Ui,
    },
    *,
};
use halcyon::{
    core::{app::EngineTicker, layout::Constraints, math::Size, theme::Theme, widget_tree::WidgetTree},
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::flex::Flex,
};
use std::rc::Rc;

#[derive(Clone, Copy)]
enum ReadAdmission {
    Ready,
    Denied,
    Pending,
}

struct ReadFixture {
    source:    PointSource,
    rows:      Vec<RowId>,
    admission: ReadAdmission,
}

impl DataSource for ReadFixture {
    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }

    fn extent(&self) -> halcyon::widgets::tabular_view::data_adapter::Extent {
        halcyon::widgets::tabular_view::data_adapter::Extent::Exact(self.rows.len())
    }

    fn mode(&self) -> halcyon::widgets::tabular_view::data_adapter::UniverseMode {
        halcyon::widgets::tabular_view::data_adapter::UniverseMode::Snapshot
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        match self.admission {
            ReadAdmission::Pending => ValueState::Pending,
            _ => self.source.read_cell(row, column),
        }
    }

    fn capabilities(&self, row: RowId, column: ColumnId) -> CellCapabilities {
        CellCapabilities {
            editable: false,
            committable: false,
            readable: !matches!(self.admission, ReadAdmission::Denied),
            ..self.source.capabilities(row, column)
        }
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        Vec::new()
    }
}

fn reading_scene(model: &Model, theme: &Theme, admission: ReadAdmission) -> halcyon::core::scene::SceneGraph {
    let shared = Model::shared(Page::Console);
    *shared.lock().unwrap() = model.clone();
    let source = ReadFixture {
        source: PointSource::new(shared),
        rows: [4, 6, 1, 9].map(RowId::from_raw).to_vec(),
        admission,
    };
    let mut list = halcyon::widgets::list_view::ListView::new(source);
    let mut columns = HashMap::new();
    for (name, width, kind) in [
        ("Value", 100.0, PointColumn::Value),
        ("Range", 160.0, PointColumn::Range),
        ("Trend", 160.0, PointColumn::Trend),
        ("Quality", 100.0, PointColumn::Quality),
    ] {
        let id = list.add_column(name, width);
        columns.insert(id, kind);
    }
    list.adapter_mut().source_mut().source.columns = columns.clone();
    list.set_cell_painter(Box::new(super::paint::PointPainter {
        columns,
        prepared: Rc::new(std::cell::RefCell::new(super::paint::Prepared::new(model))),
    }));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    halcyon::core::composition::mount(&mut tree, root, halcyon::core::composition::list_view(list)).unwrap();
    EngineTicker::new(web_time::Instant::now()).begin_frame();

    halcyon::core::app::build_scene(
        &mut tree,
        root,
        Constraints::tight(Size::new(520.0, 200.0)),
        theme,
        &mut FontManagerTextEngine::new(),
        &halcyon::core::icons::builtin_registry(),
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
    )
}

fn reading_leaves<'a>(nodes: &'a [halcyon::core::scene::SceneNode], output: &mut Vec<&'a halcyon::core::scene::SceneNode>) {
    use halcyon::core::scene::SceneNode;
    for node in nodes {
        match node {
            SceneNode::Clip(node) => reading_leaves(&node.children, output),
            SceneNode::Scroll(node) => reading_leaves(&node.children, output),
            SceneNode::Layer(node) => reading_leaves(&node.children, output),
            SceneNode::RetainedFragment(node) => reading_leaves(&node.children, output),
            _ => output.push(node),
        }
    }
}

#[test]
fn control_room_live_value_high_low_clear_and_denied_use_admitted_stock_cell_content() {
    use halcyon::core::{paint::Color, scene::SceneNode};
    for theme in [Theme::dark(), Theme::light()] {
        let mut model = Model::new(Page::Console);
        model.points[8].available = false;
        for (reading, caption, quality, alarm) in [(86.4, "▲ 86.4", "High", true), (-2.0, "▼ -2.0", "Low", true), (78.2, "78.2", "Good", false)] {
            model.points[3].value = reading;
            model.points[3].acknowledged = false;
            let scene = reading_scene(&model, &theme, ReadAdmission::Ready);
            let mut leaves = Vec::new();
            reading_leaves(&scene.root, &mut leaves);
            let texts: Vec<_> = leaves
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Text(text) => Some(text),
                    _ => None,
                })
                .collect();
            let value = texts
                .iter()
                .find(|text| text.text == caption.trim_start_matches("▲ ").trim_start_matches("▼ "))
                .unwrap_or_else(|| panic!("missing {caption}: {:?}", texts.iter().map(|text| &text.text).collect::<Vec<_>>()));
            assert!(texts.iter().any(|text| text.text == "408.0"));
            assert!(texts.iter().any(|text| text.text == "12.40"));
            assert!(texts.iter().any(|text| text.text == "—"));
            assert!(texts.iter().any(|text| text.text == quality));
            assert!(!texts.iter().any(|text| text.text == "408.00"));
            assert_eq!(value.font_size, theme.typography.font_size);
            if alarm {
                assert!(texts.iter().any(|text| text.text == &caption[..4]));
            }
            if alarm {
                assert_eq!(value.color, Color::BLACK.into());
                assert!(
                    leaves
                        .iter()
                        .any(|node| matches!(node, SceneNode::Rect(face) if face.color == theme.colors.semantic.warning.into() && face.rect.height == 24.0))
                );
            } else {
                assert!(
                    !leaves
                        .iter()
                        .any(|node| matches!(node, SceneNode::Rect(face) if face.color == theme.colors.semantic.warning.into() && face.rect.height == 24.0))
                );
            }
            assert!(leaves.iter().any(|node| matches!(node, SceneNode::Polyline(_))), "real row traces remain vector strokes");
            if reading < 0.0 {
                model.points[3].acknowledged = true;
                assert_eq!(PointSource::value(&model.points[3], PointColumn::Quality), CellValue::String("Ack · low".into()));
            }
        }

        model.points[3].value = 86.4;
        for admission in [ReadAdmission::Denied, ReadAdmission::Pending] {
            let scene = reading_scene(&model, &theme, admission);
            let mut leaves = Vec::new();
            reading_leaves(&scene.root, &mut leaves);
            assert!(
                !leaves
                    .iter()
                    .any(|node| matches!(node, SceneNode::Text(text) if ["▲ 86.4", "408.0", "12.40"].contains(&text.text.as_str())))
            );
            assert!(!leaves.iter().any(|node| matches!(node, SceneNode::Polyline(_))), "a Ready Null placeholder also requires admitted read capability");
            assert!(!leaves.iter().any(|node| matches!(node, SceneNode::Rect(face) if face.rect.height == 10.0)), "cached ranges cannot leak behind fallback");
        }
    }
}

fn source() -> (Shared, PointSource, HashMap<PointColumn, ColumnId>) {
    let shared = Model::shared(Page::Console);
    let actions: Actions = Rc::new(|_| {});
    let mut ui = Ui::default();
    let mut table = point_table(&shared, &actions, &mut ui);
    let columns = table.adapter_mut().source().columns.iter().map(|(id, kind)| (*kind, *id)).collect();

    (shared.clone(), PointSource::new(shared), columns)
}

#[test]
fn control_room_numeric_point_table_exact_return_retires_edited_row_and_reprojects_pending() {
    let (shared, mut source, columns) = source();
    source.columns = columns.iter().map(|(kind, id)| (*id, *kind)).collect();
    let row = RowId::from_raw(6);
    let column = columns[&PointColumn::Setpoint];
    let key = NumericKey {
        point:    PointId(6),
        property: InspectorProperty::Point(PointField::Setpoint),
    };
    let initial = source.text_cell_editor(row, column).unwrap();
    assert_eq!(initial.text, "410.00");
    assert!(!initial.pending);
    assert!(source.edit_text_cell(row, column, TextCellEdit::Change("410.006".into())));
    source.drain_invalidation_events();
    let changed = source.text_cell_editor(row, column).unwrap();
    assert_eq!(changed.text, "410.006");
    assert!(changed.pending);

    {
        let mut model = shared.lock().unwrap();
        model.point_filter = super::super::model::Filter::Edited;
        model.data_changed();
    }
    source.drain_invalidation_events();
    assert_eq!(source.row_ids(), [row, RowId::from_raw(7)]);
    assert!(source.edit_text_cell(row, column, TextCellEdit::Change(initial.text.clone())));
    assert!(matches!(source.drain_invalidation_events().as_slice(), [DataInvalidationEvent::BaseOrderReplaced]));
    assert_eq!(source.row_ids(), [RowId::from_raw(7)]);
    assert!(source.text_cell_editor(row, column).is_none());
    assert!(!source.edit_text_cell(row, column, TextCellEdit::Submit("411".into())), "a retired role cannot address the new visible occupant");
    {
        let mut model = shared.lock().unwrap();
        assert_eq!(model.selected_point, Some(key.point));
        assert_eq!(model.pending_points(), 1);
        assert!(!model.numeric_pending(key));
        assert_eq!(model.inspector_text(key.point, key.property), initial.text);
        assert_eq!(model.point(key.point).unwrap().number(PointField::Setpoint), 410.0);
        model.input_numeric(key, NumericOrigin::Inspector, "410.006".into()).unwrap();
    }
    source.drain_invalidation_events();
    let restored = source.text_cell_editor(row, column).unwrap();
    assert_eq!(restored.text, "410.006");
    assert!(restored.pending, "Inspector Redo re-enters Edited with the same full subject");

    assert!(!source.edit_text_cell(row, column, TextCellEdit::Submit("-".into())));
    source.drain_invalidation_events();
    assert_eq!(source.text_cell_editor(row, column).unwrap().validation, halcyon::core::theme::ControlValidationState::Error);
    let revision = shared.lock().unwrap().data_revision;
    assert!(source.edit_text_cell(row, column, TextCellEdit::Change("-".into())));
    assert_eq!(shared.lock().unwrap().data_revision, revision);
    assert!(source.drain_invalidation_events().is_empty());
    let rejected = source.text_cell_editor(row, column).unwrap();
    assert_eq!(rejected.text, "-");
    assert!(rejected.pending);
    assert_eq!(rejected.validation, halcyon::core::theme::ControlValidationState::Error);

    assert!(source.edit_text_cell(row, column, TextCellEdit::Change(initial.text)));
    source.drain_invalidation_events();
    {
        let mut model = shared.lock().unwrap();
        model.point_filter = super::super::model::Filter::All;
        model.data_changed();
    }
    source.drain_invalidation_events();
    let accepted = source.text_cell_editor(row, column).unwrap();
    assert_eq!(accepted.text, "410.00");
    assert!(!accepted.pending);
    assert_eq!(accepted.validation, halcyon::core::theme::ControlValidationState::Neutral);
    let revision = shared.lock().unwrap().data_revision;
    assert!(source.edit_text_cell(row, column, TextCellEdit::Change(accepted.text)));
    assert_eq!(shared.lock().unwrap().data_revision, revision);
    assert!(source.drain_invalidation_events().is_empty());

    assert!(source.edit_text_cell(row, column, TextCellEdit::Submit("420.123".into())));
    source.drain_invalidation_events();
    assert!(source.edit_text_cell(row, column, TextCellEdit::Change("420.12".into())));
    source.drain_invalidation_events();
    let staged = source.text_cell_editor(row, column).unwrap();
    assert_eq!(staged.text, "420.12");
    assert!(staged.pending);
    assert!(shared.lock().unwrap().numeric_pending(key));
    assert_eq!(shared.lock().unwrap().point(key.point).unwrap().number(PointField::Setpoint), 420.123);
}

#[test]
fn control_room_text_cell_source_keeps_exact_subject_drafts_and_round_tripping_numbers() {
    let (shared, mut source, columns) = source();
    source.columns = columns.iter().map(|(kind, id)| (*id, *kind)).collect();
    let row = RowId::from_raw(6);
    let column = columns[&PointColumn::Setpoint];
    let key = NumericKey {
        point:    PointId(6),
        property: InspectorProperty::Point(PointField::Setpoint),
    };
    assert!(!source.capabilities(row, columns[&PointColumn::Value]).editable);
    assert_eq!(source.text_cell_editor(row, column).unwrap().text, "410.00");
    assert_eq!(shared.lock().unwrap().selected_point, Some(PointId(6)));
    let start = source.text_cell_editor(RowId::from_raw(11), columns[&PointColumn::Low]).unwrap();
    assert!(!start.initial_focus && start.select_all_on_capture);
    assert_eq!(start.text, "1.80");
    assert!(!source.text_cell_editor(row, column).unwrap().initial_focus);

    for &row in source.row_ids() {
        for kind in [PointColumn::Low, PointColumn::High, PointColumn::Setpoint] {
            if let Some(offer) = source.text_cell_editor(row, columns[&kind]) {
                assert!(!offer.initial_focus, "numeric offer {row:?} must wait for explicit entry");
                assert!(offer.select_all_on_capture, "numeric offer {row:?} retains ordinary capture selection");
            }
        }
    }

    for raw in ["420", "4e", "3."] {
        assert!(source.edit_text_cell(row, column, TextCellEdit::Change(raw.into())));
        source.drain_invalidation_events();
        assert_eq!(source.text_cell_editor(row, column).unwrap().text, raw);
        assert_eq!(shared.lock().unwrap().inspector_text(key.point, key.property), raw);
        assert_eq!(shared.lock().unwrap().point(key.point).unwrap().number(PointField::Setpoint), 410.0);
    }
    assert!(!source.edit_text_cell(row, column, TextCellEdit::Submit("4e".into())));
    source.drain_invalidation_events();
    let refused = source.text_cell_editor(row, column).unwrap();
    assert_eq!(refused.text, "4e");
    assert_eq!(refused.validation, halcyon::core::theme::ControlValidationState::Error);
    assert!(refused.pending);
    assert!(source.edit_text_cell(row, column, TextCellEdit::Submit("420".into())));
    source.drain_invalidation_events();
    assert_eq!(shared.lock().unwrap().point(key.point).unwrap().number(PointField::Setpoint), 420.0);
    assert!(source.edit_text_cell(row, column, TextCellEdit::Change("4e".into())));
    source.drain_invalidation_events();
    assert!(source.edit_text_cell(row, column, TextCellEdit::Cancel));
    source.drain_invalidation_events();
    assert_eq!(source.text_cell_editor(row, column).unwrap().text, "420.00");

    for (field, raw) in [
        (PointField::High, "1.7e308"),
        (PointField::Low, "-1.7e308"),
        (PointField::Low, "1e-120"),
        (PointField::High, "480"),
    ] {
        let kind = if field == PointField::Low { PointColumn::Low } else { PointColumn::High };
        let column = columns[&kind];
        assert!(source.edit_text_cell(row, column, TextCellEdit::Change(raw.into())));
        source.drain_invalidation_events();
        assert_eq!(source.text_cell_editor(row, column).unwrap().text, raw, "an explicit buffer retains its exact spelling before submission");
        assert!(source.edit_text_cell(row, column, TextCellEdit::Submit(raw.into())));
        source.drain_invalidation_events();
        let raw_offer = source.text_cell_editor(row, column).unwrap();
        assert_eq!(raw_offer.text.parse::<f64>().unwrap(), raw.parse::<f64>().unwrap());
        assert!(source.edit_text_cell(row, column, TextCellEdit::Cancel));
        source.drain_invalidation_events();
        let offer = source.text_cell_editor(row, column).unwrap();
        assert!(offer.text.len() <= offer.max_len_bytes.unwrap());
        assert_eq!(offer.text.parse::<f64>().unwrap(), raw.parse::<f64>().unwrap());
        assert_eq!(offer.text, shared.lock().unwrap().inspector_text(PointId(6), InspectorProperty::Point(field)));
    }
    assert_eq!(source.text_cell_editor(row, columns[&PointColumn::High]).unwrap().text, "480.00");

    shared.lock().unwrap().select_point(Some(PointId(2))).unwrap();
    source.drain_invalidation_events();
    assert!(source.edit_text_cell(row, column, TextCellEdit::Change("421".into())));
    source.drain_invalidation_events();
    assert_eq!(shared.lock().unwrap().inspector_text(PointId(6), key.property), "421");
    assert_eq!(shared.lock().unwrap().point(PointId(2)).unwrap().number(PointField::Setpoint), 64.0);
    shared.lock().unwrap().remove_point(PointId(6)).unwrap();
    source.drain_invalidation_events();
    assert!(source.text_cell_editor(row, column).is_none());
    assert!(!source.edit_text_cell(row, column, TextCellEdit::Submit("422".into())));
}

#[test]
fn control_room_text_cell_filter_columns_and_membership_preserve_model_drafts() {
    let (shared, mut source, columns) = source();
    source.columns = columns.iter().map(|(kind, id)| (*id, *kind)).collect();
    let row = RowId::from_raw(6);
    let column = columns[&PointColumn::Setpoint];
    assert!(source.edit_text_cell(row, column, TextCellEdit::Change("420".into())));
    source.drain_invalidation_events();
    let revision = source.geometry_revision;
    for _ in 0..3 {
        assert_eq!(source.text_cell_editor(row, column).unwrap().text, "420");
        assert_eq!(source.geometry_revision, revision);
    }
    {
        let mut model = shared.lock().unwrap();
        model.point_search = "no match".into();
        model.data_changed();
    }
    source.drain_invalidation_events();
    assert!(source.row_ids().is_empty());
    assert!(source.text_cell_editor(row, column).is_none());
    assert!(!source.edit_text_cell(row, column, TextCellEdit::Cancel));
    {
        let mut model = shared.lock().unwrap();
        model.point_search.clear();
        model.data_changed();
    }
    source.drain_invalidation_events();
    assert_eq!(source.text_cell_editor(row, column).unwrap().text, "420");
    let added = shared.lock().unwrap().add_point(false).unwrap();
    source.drain_invalidation_events();
    assert_eq!(source.row_ids().len(), 65);
    assert!(matches!(source.locate_row(source.order_revision(), row), ValueState::Ready(Some(5))));
    shared.lock().unwrap().remove_point(added).unwrap();
    source.drain_invalidation_events();
    assert_eq!(source.row_ids().len(), 64);
    assert_eq!(source.text_cell_editor(row, column).unwrap().text, "420");
    shared.lock().unwrap().revert_points();
    source.drain_invalidation_events();
    assert_eq!(source.text_cell_editor(row, column).unwrap().text, "410.00");
}

#[test]
fn control_room_series_unrelated_edits_retain_graphs_and_extreme_limits_project() {
    use super::super::{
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
            halcyon::core::composition::widget(LineChart::new(super::super::charts::presentation(&snapshot, channel, snapshot.telemetry.window_seconds)))
                .capture(),
        )
        .unwrap();
        super::super::charts::bind(&mut graph_ui, handle, channel, |model| model.telemetry_visible());
    }
    let range = ui.point_presentations.as_ref().unwrap().borrow().range(6).unwrap().clone();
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
    assert_eq!(initial.len(), 4, "only the four telemetry charts are mounted");
    let rows = |ui: &Ui, model: &Model| {
        let cache = ui.point_presentations.as_ref().unwrap().borrow();
        model
            .points
            .iter()
            .map(|point| (point.id, cache.line(point.id.0).unwrap().clone()))
            .collect::<Vec<_>>()
    };
    let initial_rows = rows(&ui, &snapshot);
    assert_eq!(initial_rows.len(), 64, "row histories are immutable cell presentations");
    for (channel, point) in super::super::model::CHANNEL_POINTS.iter().enumerate() {
        assert_eq!(
            initial_rows.iter().find(|(id, _)| id == point).unwrap().1.series().samples().as_ptr(),
            snapshot.telemetry.series[channel].samples().as_ptr()
        );
    }
    let builds = ui.point_presentations.as_ref().unwrap().borrow().history_builds;
    let ranges = ui.point_presentations.as_ref().unwrap().borrow().range_builds;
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
        assert_eq!(rows(&ui, &snapshot), initial_rows);
        assert_eq!(ui.point_presentations.as_ref().unwrap().borrow().history_builds, builds);
        assert_eq!(ui.point_presentations.as_ref().unwrap().borrow().range_builds, ranges);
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
        let presentation = ui.point_presentations.as_ref().unwrap().borrow().range(6).unwrap().clone();
        graph_tree
            .update_widget(&range, |range, effects| {
                if range.set_presentation(presentation) {
                    effects.invalidate_paint();
                }
            })
            .unwrap();
        settle(&mut graph_tree);
        let cache = ui.point_presentations.as_ref().unwrap().borrow();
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
    assert_ne!(rows(&ui, &snapshot), initial_rows);
    assert_eq!(ui.point_presentations.as_ref().unwrap().borrow().history_builds, builds + 64);

    let before = presentations(&tree);
    let snapshot = {
        let mut model = shared.lock().unwrap();
        model.edit_point(PointId(4), PointField::High, super::super::model::Edit::Number(90.0)).unwrap();
        model.apply_points().unwrap();
        assert!(!model.point(PointId(4)).unwrap().alarm());
        model.clone()
    };
    ui.project(&mut tree, &snapshot);
    assert_ne!(presentations(&tree), before, "accepted alarm and limit changes update their presentation");
    assert_eq!(ui.point_presentations.as_ref().unwrap().borrow().history_builds, builds + 64);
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
    assert_eq!(ui.point_presentations.as_ref().unwrap().borrow().history_builds, builds + 64);
}
