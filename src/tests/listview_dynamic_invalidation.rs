use std::cell::RefCell;
use std::rc::Rc;

use crate::core::app::{layout_tree, test_begin_frame_layout_tracking};
use crate::core::layout::{Constraints, FlexParams};
use crate::core::math::Size;
use crate::core::rect_authority::LayoutAuthorityGuard;
use crate::core::theme::Theme;
use crate::core::widget_tree::WidgetTree;
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::widgets::flex::Flex;
use crate::widgets::list_view::{ListView, RowId};
use crate::widgets::scroll_area::ScrollArea;
use crate::widgets::tabular_view::column::ColumnId;
use crate::widgets::tabular_view::data_adapter::{
    CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode,
    ValueState,
};

#[derive(Default)]
struct DynamicSourceState {
    rows: Vec<RowId>,
    pending_events: Vec<DataInvalidationEvent>,
}

#[derive(Clone)]
struct DynamicSourceHandle(Rc<RefCell<DynamicSourceState>>);

impl DynamicSourceHandle {
    fn replace_rows(&self, rows: Vec<RowId>) {
        let mut state = self.0.borrow_mut();
        state.rows = rows;
        state
            .pending_events
            .push(DataInvalidationEvent::BaseOrderReplaced);
    }
}

struct DynamicSource {
    shared: Rc<RefCell<DynamicSourceState>>,
    cached_rows: Vec<RowId>,
}

impl DynamicSource {
    fn new() -> (Self, DynamicSourceHandle) {
        let shared = Rc::new(RefCell::new(DynamicSourceState::default()));
        (
            Self {
                shared: Rc::clone(&shared),
                cached_rows: Vec::new(),
            },
            DynamicSourceHandle(shared),
        )
    }
}

impl DataSource for DynamicSource {
    fn row_ids(&self) -> &[RowId] {
        &self.cached_rows
    }

    fn extent(&self) -> Extent {
        Extent::Exact(self.shared.borrow().rows.len())
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Live
    }

    fn read_cell(&self, row: RowId, _column: ColumnId) -> ValueState<CellValue> {
        if self.shared.borrow().rows.contains(&row) {
            ValueState::Ready(CellValue::String(format!("Row {}", row.raw())))
        } else {
            ValueState::Missing
        }
    }

    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        let mut state = self.shared.borrow_mut();
        self.cached_rows = state.rows.clone();
        std::mem::take(&mut state.pending_events)
    }
}

#[test]
fn consumer_contract_listview_natural_height_uses_owned_band_and_row_geometry() {
    let (source, handle) = DynamicSource::new();
    let mut list_view = ListView::new(source);

    assert_eq!(list_view.natural_height(), 24.0);

    let rows: Vec<RowId> = (0..3).map(|_| RowId::new()).collect();
    handle.replace_rows(rows);
    list_view.refresh_visible_cells();
    assert_eq!(list_view.natural_height(), 96.0);

    list_view.set_footer_height(8.0);
    assert_eq!(list_view.natural_height(), 104.0);
}

#[test]
fn consumer_contract_hidden_listview_header_updates_owned_natural_height() {
    let (source, handle) = DynamicSource::new();
    let mut list_view = ListView::new(source);

    assert!(list_view.header_visible());
    assert_eq!(list_view.natural_height(), 24.0);

    list_view.set_header_visible(false);
    assert!(!list_view.header_visible());
    assert_eq!(list_view.natural_height(), 0.0);

    let rows: Vec<RowId> = (0..3).map(|_| RowId::new()).collect();
    handle.replace_rows(rows);
    list_view.refresh_visible_cells();
    assert_eq!(list_view.natural_height(), 72.0);

    list_view.set_header_visible(true);
    assert!(list_view.header_visible());
    assert_eq!(list_view.natural_height(), 96.0);
}

#[test]
fn hidden_listview_header_moves_owned_body_to_top_edge() {
    let _guard = LayoutAuthorityGuard::enter();
    let (source, _) = DynamicSource::new();
    let mut list_view = ListView::new(source);
    list_view.set_header_visible(false);
    list_view.add_column("Value", 240.0);
    let body = list_view.create_body_widget();
    let footer = list_view.create_footer_widget();

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let list = tree.add_child(root, Box::new(list_view), None, 0);
    tree.set_flex(list, FlexParams::fixed(240.0));
    let scroll = tree.add_child(list, Box::new(ScrollArea::new_unwired()), None, 0);
    let body = tree.add_child(scroll, Box::new(body), None, 0);
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(body);
    tree.add_child(list, Box::new(footer), None, 0);

    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    test_begin_frame_layout_tracking();
    layout_tree(
        &mut tree,
        root,
        Constraints::tight(Size::new(320.0, 240.0)),
        &theme,
        &mut text_engine,
        None,
    );

    let scroll_rect = tree.get_rect(scroll).unwrap();
    assert_eq!(scroll_rect.y, 0.0);
    assert_eq!(scroll_rect.height, 240.0);
}

#[test]
fn empty_listview_realizes_rows_after_flex_height_growth() {
    let _guard = LayoutAuthorityGuard::enter();
    let (source, handle) = DynamicSource::new();
    let mut list_view = ListView::new(source);
    list_view.add_column("Value", 240.0);
    let body = list_view.create_body_widget();
    let footer = list_view.create_footer_widget();

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let list = tree.add_child(root, Box::new(list_view), None, 0);
    tree.set_flex(list, FlexParams::fixed(24.0));
    let scroll = tree.add_child(list, Box::new(ScrollArea::new_unwired()), None, 0);
    let body = tree.add_child(scroll, Box::new(body), None, 0);
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(body);
    tree.add_child(list, Box::new(footer), None, 0);

    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    let constraints = Constraints::tight(Size::new(320.0, 240.0));
    test_begin_frame_layout_tracking();
    layout_tree(&mut tree, root, constraints, &theme, &mut text_engine, None);

    assert_eq!(tree.get_rect(list).unwrap().height, 24.0);
    assert_eq!(tree.get_rect(scroll).unwrap().height, 0.0);
    assert_eq!(tree.get_content_size(body).unwrap().height, 0.0);
    assert!(!tree.node(root).unwrap().dirty_layout);

    tree.set_flex(list, FlexParams::fixed(24.0));
    assert!(!tree.node(list).unwrap().dirty_layout);
    assert!(!tree.node(root).unwrap().dirty_layout);

    let rows: Vec<RowId> = (0..3).map(|_| RowId::new()).collect();
    handle.replace_rows(rows);
    tree.set_flex(list, FlexParams::fixed(24.0 + 3.0 * 24.0));

    assert!(tree.node(list).unwrap().dirty_layout);
    assert!(tree.node(root).unwrap().dirty_layout);

    tree.node_mut(list)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ListView<DynamicSource>>()
        .unwrap()
        .refresh_visible_cells();

    test_begin_frame_layout_tracking();
    layout_tree(&mut tree, root, constraints, &theme, &mut text_engine, None);

    assert_eq!(tree.get_rect(list).unwrap().height, 96.0);
    assert_eq!(tree.get_content_size(body).unwrap().height, 72.0);
}
