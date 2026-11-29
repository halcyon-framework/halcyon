use super::*;
use crate::core::app::app_root_overlay_input_tests::dispatch_physical_raw;
use crate::core::app::{AppContext, AppRoot};
use crate::core::event::{
    InteractionDomains, PointerDevice, RawButtonState, RawInputEvent, WindowId,
};
use crate::core::event_router::EventRouter;
use crate::core::input_fusion::InputFusion;
use crate::engines::cell_source::{Cell, CellSource, PropertyValue};
use crate::utils::id::TreeWidgetId;
use crate::widgets::checkbox::Checkbox;
use crate::widgets::property_editor::{
    PropertyDataSource, PropertyEditor, PropertyNode, PropertyNodeKind,
};
use crate::widgets::tabular_view::data_adapter::{
    OrderAccess, OrderRevision, OrderWindow, OrderWindowRequest,
};
use std::time::Instant;

const BOOL_COLUMN: ColumnId = ColumnId::from_raw(1);

struct BoolRows {
    rows: Vec<(RowId, bool)>,
    extent: Extent,
    ready: bool,
    remove_on_commit: bool,
    revision: u64,
    events: Vec<DataInvalidationEvent>,
    commits: Vec<(RowId, bool)>,
}

impl BoolRows {
    fn new() -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self {
            rows: vec![(RowId::from_raw(11), false), (RowId::from_raw(24), true)],
            extent: Extent::Exact(2),
            ready: true,
            remove_on_commit: false,
            revision: 1,
            events: Vec::new(),
            commits: Vec::new(),
        }))
    }

    fn replace(&mut self, rows: Vec<(RowId, bool)>, extent: Extent) {
        self.rows = rows;
        self.extent = extent;
        self.revision += 1;
        self.events.push(DataInvalidationEvent::BaseOrderReplaced);
    }
}

struct BoolSource(Rc<RefCell<BoolRows>>);

impl DataSource for BoolSource {
    fn order_access(&self) -> OrderAccess {
        OrderAccess::Windowed
    }
    fn order_revision(&self) -> OrderRevision {
        OrderRevision(self.0.borrow().revision)
    }
    fn extent(&self) -> Extent {
        self.0.borrow().extent
    }
    fn mode(&self) -> UniverseMode {
        UniverseMode::Live
    }

    fn order_window(&self, request: OrderWindowRequest) -> ValueState<OrderWindow> {
        let state = self.0.borrow();
        if !state.ready {
            return ValueState::Pending;
        }
        assert_eq!(request.revision, OrderRevision(state.revision));
        ValueState::Ready(OrderWindow {
            revision: request.revision,
            start: request.start,
            row_ids: state
                .rows
                .iter()
                .skip(request.start)
                .take(request.length)
                .map(|(id, _)| *id)
                .collect(),
        })
    }

    fn read_cell(&self, row: RowId, _column: ColumnId) -> ValueState<CellValue> {
        self.0
            .borrow()
            .rows
            .iter()
            .find(|(id, _)| *id == row)
            .map(|(_, value)| ValueState::Ready(CellValue::Bool(*value)))
            .unwrap_or(ValueState::Missing)
    }

    fn capabilities(&self, row: RowId, _column: ColumnId) -> CellCapabilities {
        let present = self.0.borrow().rows.iter().any(|(id, _)| *id == row);
        CellCapabilities {
            visible: present,
            readable: present,
            editable: present,
            committable: present,
            ..CellCapabilities::default()
        }
    }

    fn commit_cell(&mut self, row: RowId, _column: ColumnId, value: CellValue) -> bool {
        let CellValue::Bool(value) = value else {
            return false;
        };
        let mut state = self.0.borrow_mut();
        let Some(index) = state.rows.iter().position(|(id, _)| *id == row) else {
            return false;
        };
        state.commits.push((row, value));
        if state.remove_on_commit {
            state.rows.remove(index);
            let rows = state.rows.clone();
            let len = rows.len();
            state.replace(rows, Extent::Exact(len));
        } else {
            state.rows[index].1 = value;
        }
        true
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        std::mem::take(&mut self.0.borrow_mut().events)
    }
}

struct BoolProperties {
    state: Rc<RefCell<BoolRows>>,
    column: ColumnId,
}

impl CellSource for BoolProperties {
    fn cell(&self, row: u64, column: ColumnId) -> Option<Cell> {
        if column != self.column {
            return None;
        }
        self.state
            .borrow()
            .rows
            .iter()
            .find(|(id, _)| id.raw() == row)
            .map(|(_, value)| Cell::new(PropertyValue::Bool(*value), true))
    }
    fn commit_cell(&mut self, row: u64, column: ColumnId, value: PropertyValue) -> bool {
        let PropertyValue::Bool(value) = value else {
            return false;
        };
        BoolSource(Rc::clone(&self.state)).commit_cell(
            RowId::from_raw(row),
            column,
            CellValue::Bool(value),
        )
    }
    fn revision(&self) -> u64 {
        self.state.borrow().revision
    }
}

impl PropertyDataSource for BoolProperties {
    fn nodes(&self) -> Vec<PropertyNode> {
        self.state
            .borrow()
            .rows
            .iter()
            .map(|(id, _)| PropertyNode {
                node_id: id.raw(),
                label: format!("Row {}", id.raw()),
                parent_id: None,
                kind: PropertyNodeKind::Data,
            })
            .collect()
    }
}

struct BoolFixture {
    tree: WidgetTree,
    root: NodeId,
    body: NodeId,
    retained: RetainedSceneTestHarness,
    text: FontManagerTextEngine,
    router: EventRouter,
    domains: InteractionDomains,
    fusion: InputFusion,
    app: AppRoot,
}

#[test]
fn listview_full_cell_bool_keeps_natural_mark_and_uses_entire_allocation() {
    let theme = Theme::light();
    let size = theme.geometry.checkbox.size;
    for width in [size, 38.0, 240.0] {
        let state = BoolRows::new();
        let mut list = ListView::new(BoolSource(state.clone()));
        list.add_column_raw("Done", Column::with_id(BOOL_COLUMN, width));
        let scroll = list.take_body_scroll_area();
        let body = list.create_body_widget();
        let mut fixture = BoolFixture::mount(Box::new(list), scroll, Box::new(body));
        let editor = fixture
            .editors()
            .into_iter()
            .find(|(row, _, _)| *row == 11)
            .unwrap();
        let rect = fixture.tree.get_rect(editor.1).unwrap();
        assert_eq!(rect.x, 0.0);
        assert_eq!(rect.width, width);
        let core = fixture.tree.node(fixture.root).unwrap().widget.as_any()
            .downcast_ref::<ListView<BoolSource>>().unwrap().test_core_weak().upgrade().unwrap();
        assert_eq!(rect.height, core.borrow().item_height);
        assert!(rect.right() <= width);
        let bounds = fixture.tree.get_absolute_paint_rect(editor.1).unwrap();
        let point = Point::new(bounds.x + width - 1.0, bounds.y + 1.0);
        assert_eq!(fixture.tree.hit_test(point.x, point.y).unwrap().widget_id, editor.2);
        fixture.button(point, true);
        fixture.frame();
        fixture.button(point, false);
        fixture.frame();
        assert_eq!(state.borrow().commits, vec![(RowId::from_raw(11), true)]);
        fixture.button(point, true);
        fixture.button(Point::new(bounds.right() + 3.0, point.y), false);
        fixture.frame();
        assert_eq!(state.borrow().commits.len(), 1, "drag-out release must cancel");
        assert_eq!(
            fixture
                .editors()
                .into_iter()
                .find(|(row, _, _)| *row == 11)
                .unwrap()
                .1,
            editor.1
        );
    }
}

impl BoolFixture {
    fn list(state: Rc<RefCell<BoolRows>>) -> Self {
        let mut list = ListView::new(BoolSource(state));
        list.add_column_raw("Done", Column::with_id(BOOL_COLUMN, 240.0));
        list.finalize_config();
        let scroll = list.take_body_scroll_area();
        let body = list.create_body_widget();
        Self::mount(Box::new(list), scroll, Box::new(body))
    }

    fn properties(state: Rc<RefCell<BoolRows>>) -> Self {
        let mut editor = PropertyEditor::new();
        editor.add_name_column("Property");
        let column = editor.add_value_column("Value");
        editor.set_data_source(Rc::new(RefCell::new(BoolProperties { state, column })));
        let body = editor.create_body_widget();
        Self::mount(Box::new(editor), ScrollArea::new_unwired(), Box::new(body))
    }

    fn mount(owner: Box<dyn Widget>, scroll: ScrollArea, body: Box<dyn Widget>) -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(owner, None, 0);
        let scroll = tree.add_child(root, Box::new(scroll), None, 0);
        let body = tree.add_child(scroll, body, None, 0);
        tree.node_mut(scroll)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body);
        let mut fixture = Self {
            tree,
            root,
            body,
            retained: RetainedSceneTestHarness::new(),
            text: FontManagerTextEngine::new(),
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            fusion: InputFusion::new(),
            app: AppRoot::new(AppContext::new(Theme::light()), root),
        };
        fixture.frame();
        fixture
    }

    fn editors(&self) -> Vec<(u64, NodeId, TreeWidgetId)> {
        self.tree
            .children(self.body)
            .into_iter()
            .filter_map(|id| {
                let node = self.tree.node(id)?;
                if !node.widget.as_any().is::<Checkbox>() {
                    return None;
                }
                let Some(crate::core::widget_tree::WidgetKey::U64(key)) = node.key else {
                    return None;
                };
                Some((key >> 16, id, node.id))
            })
            .collect()
    }

    fn frame(&mut self) -> RetainedSceneTestFrame {
        let frame = self.retained.frame(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(320.0, 192.0)),
            &Theme::light(),
            &mut self.text,
            &builtin_registry(),
        );
        let removed = self.tree.drain_pending_removals();
        self.router
            .on_widgets_destroyed(&removed, self.domains.primary_state_mut());
        frame
    }

    fn invalidate(&mut self) {
        self.tree.mark_layout_dirty(self.root);
        self.tree.mark_layout_dirty(self.body);
    }

    fn point(&self, node: NodeId) -> Point {
        let rect = self.tree.get_absolute_paint_rect(node).unwrap();
        Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5)
    }

    fn button(&mut self, point: Point, down: bool) {
        dispatch_physical_raw(
            &mut self.app,
            &mut self.tree,
            &mut self.router,
            self.domains.primary_state_mut(),
            &mut self.fusion,
            &mut self.text,
            RawInputEvent::PointerButton {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: if down {
                    RawButtonState::Pressed
                } else {
                    RawButtonState::Released
                },
                position: point,
            },
        );
    }

    fn measure_empty(&mut self) {
        let _authority = LayoutAuthorityGuard::enter();
        test_begin_frame_layout_tracking();
        layout_tree(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(320.0, 0.0)),
            &Theme::light(),
            &mut self.text,
            None,
        );
    }

    fn assert_retired(&self, old: &[(u64, NodeId, TreeWidgetId)], point: Point) {
        assert!(self.editors().is_empty());
        for (_, node, owner) in old {
            assert!(self.tree.node(*node).is_none());
            assert!(self.tree.find_by_id(*owner).is_none());
            assert!(
                self.retained.local_fragment(*owner).is_none(),
                "old paint retained"
            );
            assert_ne!(
                self.tree
                    .hit_test(point.x, point.y)
                    .map(|hit| hit.widget_id),
                Some(*owner)
            );
        }
        assert!(
            !self
                .domains
                .primary_state()
                .pointer_capture_manager
                .is_captured(PointerId::MOUSE)
        );
    }
}

#[test]
fn listview_confirmed_empty_order_retires_bool_editors() {
    let state = BoolRows::new();
    let mut fixture = BoolFixture::list(Rc::clone(&state));
    for extent in [
        Extent::Exact(0),
        Extent::UpperBound(0),
        Extent::Bounded { lower: 0, upper: 0 },
    ] {
        let old = fixture.editors();
        assert_eq!(old.len(), 2);
        let point = fixture.point(old[0].1);
        assert!(
            !fixture
                .retained
                .local_fragment(old[0].2)
                .unwrap()
                .is_empty()
        );
        fixture.button(point, true);
        assert_eq!(
            fixture
                .domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE),
            Some(old[0].2)
        );

        state.borrow_mut().replace(Vec::new(), extent);
        fixture.invalidate();
        let first = fixture.frame();
        assert!(first.scene_built && first.visual_changed);
        fixture.assert_retired(&old, point);
        fixture.button(point, false);
        assert!(
            state.borrow().commits.is_empty(),
            "release committed a retired row"
        );
        fixture.invalidate();
        fixture.frame();
        fixture.assert_retired(&old, point);

        state.borrow_mut().replace(
            vec![(RowId::from_raw(11), false), (RowId::from_raw(24), true)],
            Extent::Exact(2),
        );
        fixture.invalidate();
        fixture.frame();
        assert_eq!(
            fixture
                .editors()
                .iter()
                .map(|(row, _, _)| *row)
                .collect::<Vec<_>>(),
            [11, 24]
        );
        let editors = fixture.editors();
        for (index, expected) in [false, true].into_iter().enumerate() {
            assert_eq!(
                fixture
                    .tree
                    .node(editors[index].1)
                    .unwrap()
                    .widget
                    .as_any()
                    .downcast_ref::<Checkbox>()
                    .unwrap()
                    .is_checked(),
                expected
            );
        }
    }

    state
        .borrow_mut()
        .replace(vec![(RowId::from_raw(11), false)], Extent::Exact(1));
    state.borrow_mut().remove_on_commit = true;
    fixture.invalidate();
    fixture.frame();
    let old = fixture.editors();
    let point = fixture.point(old[0].1);
    fixture.button(point, true);
    fixture.button(point, false);
    assert_eq!(state.borrow().commits, [(RowId::from_raw(11), true)]);
    fixture.invalidate();
    assert!(fixture.frame().scene_built);
    fixture.assert_retired(&old, point);
}

#[test]
fn listview_transient_empty_window_preserves_bool_editor_capture() {
    let state = BoolRows::new();
    let mut fixture = BoolFixture::list(Rc::clone(&state));
    let old = fixture.editors();
    let point = fixture.point(old[0].1);
    fixture.button(point, true);
    fixture.measure_empty();
    assert_eq!(fixture.editors(), old);
    assert_eq!(
        fixture
            .domains
            .primary_state()
            .pointer_capture_manager
            .current_capture(PointerId::MOUSE),
        Some(old[0].2)
    );
    fixture.invalidate();
    fixture.frame();
    fixture.button(point, false);
    assert_eq!(state.borrow().commits, [(RowId::from_raw(11), true)]);

    let rows = state.borrow().rows.clone();
    state.borrow_mut().ready = false;
    state.borrow_mut().replace(rows, Extent::Exact(2));
    fixture.invalidate();
    fixture.frame();
    assert_eq!(
        fixture.editors(),
        old,
        "non-Ready window retired eligible owners"
    );

    for extent in [
        Extent::LowerBound(0),
        Extent::Unknown,
        Extent::Streaming,
        Extent::Bounded { lower: 0, upper: 2 },
    ] {
        let rows = state.borrow().rows.clone();
        state.borrow_mut().replace(rows, extent);
        fixture.invalidate();
        fixture.frame();
        assert_eq!(
            fixture.editors(),
            old,
            "unproven zero retired eligible owners"
        );
    }

    state.borrow_mut().ready = true;
    state
        .borrow_mut()
        .replace(vec![(RowId::from_raw(24), true)], Extent::Exact(1));
    fixture.invalidate();
    fixture.frame();
    let current = fixture.editors();
    assert_eq!(
        current,
        vec![old[1]],
        "subset did not reuse the still-eligible editor"
    );
    assert!(fixture.tree.find_by_id(old[0].2).is_none());
}

#[test]
fn property_editor_confirmed_empty_topology_retires_bool_editors() {
    let state = BoolRows::new();
    let mut fixture = BoolFixture::properties(Rc::clone(&state));
    let old = fixture.editors();
    assert_eq!(old.len(), 2);
    let point = fixture.point(old[0].1);
    fixture.button(point, true);
    fixture.measure_empty();
    assert_eq!(fixture.editors(), old);
    assert_eq!(
        fixture
            .domains
            .primary_state()
            .pointer_capture_manager
            .current_capture(PointerId::MOUSE),
        Some(old[0].2)
    );
    fixture.invalidate();
    fixture.frame();
    fixture.button(point, false);
    assert_eq!(state.borrow().commits.len(), 1);

    state.borrow_mut().replace(Vec::new(), Extent::Exact(0));
    fixture.invalidate();
    assert!(fixture.frame().scene_built);
    fixture.assert_retired(&old, point);
    fixture.invalidate();
    fixture.frame();
    fixture.assert_retired(&old, point);
    state
        .borrow_mut()
        .replace(vec![(RowId::from_raw(24), false)], Extent::Exact(1));
    fixture.invalidate();
    fixture.frame();
    let current = fixture.editors();
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].0, 24);
    assert!(
        !fixture
            .tree
            .node(current[0].1)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<Checkbox>()
            .unwrap()
            .is_checked()
    );
}
