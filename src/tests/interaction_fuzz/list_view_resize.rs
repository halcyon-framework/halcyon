//! SPEC-HAL-346 deterministic ListView resize fixture.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::core::scroll_container::HorizontalScrollLink;
use crate::widgets::tabular_view::{
    CellCapabilities, CellValue, Column, ColumnId, ColumnScrollDomain, DataInvalidationEvent,
    DataSource, Extent, RowId, UniverseMode, ValueState,
};

use crate::widgets::list_view::{ListView, ListViewBody, ListViewFooter};

pub const LIST_VIEW_RESIZE_ROW_COUNT: usize = 1_000;
pub const LIST_VIEW_RESIZE_WINDOW_WIDTH: f32 = 800.0;
pub const LIST_VIEW_RESIZE_WINDOW_HEIGHT: f32 = 800.0;
pub const LIST_VIEW_RESIZE_FOOTER_HEIGHT: f32 = 24.0;
pub const LIST_VIEW_RESIZE_COL_INDEX_WIDTH: f32 = 80.0;
pub const LIST_VIEW_RESIZE_COL_NAME_WIDTH: f32 = 200.0;
pub const LIST_VIEW_RESIZE_COL_DESCRIPTION_WIDTH: f32 = 400.0;
pub const LIST_VIEW_RESIZE_COL_STATUS_WIDTH: f32 = 150.0;
pub const LIST_VIEW_RESIZE_COL_CATEGORY_WIDTH: f32 = 200.0;
pub const LIST_VIEW_RESIZE_LV2_INITIAL_HORIZONTAL_SCROLL: f32 = 115.0;
pub const LIST_VIEW_RESIZE_SEPARATOR_HIT_HALF_WIDTH: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListViewResizeFixtureColumns {
    pub index: ColumnId,
    pub name: ColumnId,
    pub description: ColumnId,
    pub status: ColumnId,
    pub category: ColumnId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListViewResizeColumnProbe {
    pub column_id: ColumnId,
    pub label: &'static str,
    pub resolved_width: f32,
    pub preferred_width: f32,
    pub scroll_domain: ColumnScrollDomain,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListViewResizeSeparatorProbe {
    pub left_column_id: ColumnId,
    pub right_column_id: ColumnId,
    pub content_x: f32,
    pub viewport_x: f32,
    pub scroll_adjusted: bool,
    pub hit_half_width: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListViewResizeProbeSnapshot {
    pub horizontal_scroll: f32,
    pub columns: Vec<ListViewResizeColumnProbe>,
    pub separators: Vec<ListViewResizeSeparatorProbe>,
}

#[derive(Debug)]
pub struct ListViewResizeFixtureSource {
    rows: Vec<RowId>,
    index_by_id: HashMap<RowId, usize>,
    columns: Option<ListViewResizeFixtureColumns>,
    pending_events: Vec<DataInvalidationEvent>,
}

impl ListViewResizeFixtureSource {
    pub fn new(row_count: usize) -> Self {
        let rows: Vec<RowId> = (0..row_count)
            .map(|index| RowId::from_raw(index as u64 + 1))
            .collect();
        let index_by_id = rows
            .iter()
            .enumerate()
            .map(|(index, row_id)| (*row_id, index))
            .collect();

        Self {
            rows,
            index_by_id,
            columns: None,
            pending_events: Vec::new(),
        }
    }

    pub fn set_columns(&mut self, columns: ListViewResizeFixtureColumns) {
        self.columns = Some(columns);
    }

    pub fn columns(&self) -> Option<ListViewResizeFixtureColumns> {
        self.columns
    }

    pub fn row_index(&self, row_id: RowId) -> Option<usize> {
        self.index_by_id.get(&row_id).copied()
    }
}

impl DataSource for ListViewResizeFixtureSource {
    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }

    fn extent(&self) -> Extent {
        Extent::Exact(self.rows.len())
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        let Some(index) = self.row_index(row) else {
            return ValueState::Missing;
        };
        let Some(columns) = self.columns else {
            return ValueState::Missing;
        };

        if column == columns.index {
            ValueState::Ready(CellValue::Int(index as i64))
        } else if column == columns.name {
            ValueState::Ready(CellValue::String(format!("Item {index}")))
        } else if column == columns.description {
            ValueState::Ready(CellValue::String(format!(
                "Description for row {index} - resize fixture data"
            )))
        } else if column == columns.status {
            let status = match index % 3 {
                0 => "Active",
                1 => "Pending",
                _ => "Archived",
            };
            ValueState::Ready(CellValue::String(status.to_string()))
        } else if column == columns.category {
            let category = match index % 4 {
                0 => "Engineering",
                1 => "Marketing",
                2 => "Finance",
                _ => "Operations",
            };
            ValueState::Ready(CellValue::String(category.to_string()))
        } else {
            ValueState::Missing
        }
    }

    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        std::mem::take(&mut self.pending_events)
    }
}

pub struct ListViewResizeFixture {
    pub list_view: ListView<ListViewResizeFixtureSource>,
    pub body: ListViewBody<ListViewResizeFixtureSource>,
    pub footer: ListViewFooter<ListViewResizeFixtureSource>,
    pub horizontal_scroll_link: HorizontalScrollLink,
    pub horizontal_scroll_freeze: Rc<Cell<bool>>,
    pub columns: ListViewResizeFixtureColumns,
    pub window_width: f32,
    pub window_height: f32,
}

impl ListViewResizeFixture {
    pub fn new() -> Self {
        Self::with_row_count(LIST_VIEW_RESIZE_ROW_COUNT)
    }

    pub fn with_row_count(row_count: usize) -> Self {
        let source = ListViewResizeFixtureSource::new(row_count);
        let mut list_view = ListView::new(source);

        let columns = ListViewResizeFixtureColumns {
            index: list_view.add_column_raw(
                "Index",
                Column::new(LIST_VIEW_RESIZE_COL_INDEX_WIDTH)
                    .with_scroll_domain(ColumnScrollDomain::PinnedLeft),
            ),
            name: list_view.add_column("Name", LIST_VIEW_RESIZE_COL_NAME_WIDTH),
            description: list_view
                .add_column("Description", LIST_VIEW_RESIZE_COL_DESCRIPTION_WIDTH),
            status: list_view.add_column("Status", LIST_VIEW_RESIZE_COL_STATUS_WIDTH),
            category: list_view.add_column("Category", LIST_VIEW_RESIZE_COL_CATEGORY_WIDTH),
        };

        list_view.adapter_mut().source_mut().set_columns(columns);
        list_view.set_footer_height(LIST_VIEW_RESIZE_FOOTER_HEIGHT);

        let horizontal_scroll_link = HorizontalScrollLink::new();
        let horizontal_scroll_freeze = Rc::new(Cell::new(false));
        list_view.set_horizontal_scroll_link(
            horizontal_scroll_link.clone(),
            horizontal_scroll_freeze.clone(),
        );

        let body = list_view.create_body_widget();
        let footer = list_view.create_footer_widget();

        Self {
            list_view,
            body,
            footer,
            horizontal_scroll_link,
            horizontal_scroll_freeze,
            columns,
            window_width: LIST_VIEW_RESIZE_WINDOW_WIDTH,
            window_height: LIST_VIEW_RESIZE_WINDOW_HEIGHT,
        }
    }
}

pub fn list_view_resize_probe_snapshot(
    list_view: &ListView<ListViewResizeFixtureSource>,
    columns: ListViewResizeFixtureColumns,
    horizontal_scroll: f32,
) -> ListViewResizeProbeSnapshot {
    let columns = list_view_resize_probe_columns(list_view, columns);
    let mut separators = Vec::new();
    let mut content_x = 0.0;

    for index in 0..columns.len().saturating_sub(1) {
        let left = &columns[index];
        let right = &columns[index + 1];
        content_x += left.resolved_width;
        let separator_content_x = content_x - 1.0;
        let scroll_adjusted = left.scroll_domain == ColumnScrollDomain::Scrollable;
        let viewport_x = if scroll_adjusted {
            separator_content_x - horizontal_scroll
        } else {
            separator_content_x
        };

        separators.push(ListViewResizeSeparatorProbe {
            left_column_id: left.column_id,
            right_column_id: right.column_id,
            content_x: separator_content_x,
            viewport_x,
            scroll_adjusted,
            hit_half_width: LIST_VIEW_RESIZE_SEPARATOR_HIT_HALF_WIDTH,
        });
    }

    ListViewResizeProbeSnapshot {
        horizontal_scroll,
        columns,
        separators,
    }
}

fn list_view_resize_probe_columns(
    list_view: &ListView<ListViewResizeFixtureSource>,
    columns: ListViewResizeFixtureColumns,
) -> Vec<ListViewResizeColumnProbe> {
    let specs = [
        (columns.index, "Index", ColumnScrollDomain::PinnedLeft),
        (columns.name, "Name", ColumnScrollDomain::Scrollable),
        (
            columns.description,
            "Description",
            ColumnScrollDomain::Scrollable,
        ),
        (columns.status, "Status", ColumnScrollDomain::Scrollable),
        (columns.category, "Category", ColumnScrollDomain::Scrollable),
    ];

    specs
        .into_iter()
        .map(
            |(column_id, label, scroll_domain)| ListViewResizeColumnProbe {
                column_id,
                label,
                resolved_width: list_view
                    .test_column_width(column_id)
                    .expect("laid-out fixture column must expose resolved width"),
                preferred_width: list_view
                    .test_column_preferred_width(column_id)
                    .expect("fixture column must expose preferred width"),
                scroll_domain,
            },
        )
        .collect()
}

impl Default for ListViewResizeFixture {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::app::layout_tree;
    use crate::core::event::{
        Event, EventPhase, FusedInputEvent, InteractionDomainState, KeyboardAuthorityMode,
        Modifiers, PointerButton, PointerEvent, PointerEventKind, PointerId, PointerType,
    };
    use crate::core::event_router::EventRouter;
    use crate::core::interaction_fuzz::{InteractionCommand, InteractionDriver};
    use crate::core::layout::Constraints;
    use crate::core::math::{Point, Size};
    use crate::core::rect_authority::LayoutAuthorityGuard;
    use crate::core::theme::Theme;
    use crate::core::widget::EventContext;
    use crate::core::widget_tree::{NodeId, WidgetTree};
    use crate::platform::font_manager_text_engine::FontManagerTextEngine;
    use crate::runtime::binding_registry::BindingRegistry;
    use crate::widgets::scroll_area::ScrollArea;

    #[test]
    fn resize_fixture_builds_authoritative_columns() {
        let mut fixture = ListViewResizeFixture::with_row_count(3);

        assert_eq!(fixture.list_view.row_count(), 3);
        assert_eq!(fixture.window_width, LIST_VIEW_RESIZE_WINDOW_WIDTH);
        assert_eq!(fixture.window_height, LIST_VIEW_RESIZE_WINDOW_HEIGHT);
        assert_ne!(fixture.columns.index, fixture.columns.name);
        assert_ne!(fixture.columns.name, fixture.columns.description);

        let (index_cell, name_cell, columns) = {
            let adapter = fixture.list_view.adapter_mut();
            let source = adapter.source();
            let row = source
                .row_ids()
                .first()
                .copied()
                .expect("fixture must create at least one row");

            (
                source.read_cell(row, fixture.columns.index),
                source.read_cell(row, fixture.columns.name),
                source.columns(),
            )
        };

        assert_eq!(index_cell, ValueState::Ready(CellValue::Int(0)));
        assert_eq!(
            name_cell,
            ValueState::Ready(CellValue::String("Item 0".to_string()))
        );
        assert_eq!(columns, Some(fixture.columns));
    }

    #[test]
    fn resize_fixture_wires_horizontal_scroll_link() {
        let fixture = ListViewResizeFixture::new();

        assert_eq!(fixture.horizontal_scroll_link.get(), 0.0);
        assert!(!fixture.horizontal_scroll_freeze.get());

        fixture.horizontal_scroll_link.set(128.0);
        assert_eq!(fixture.horizontal_scroll_link.get(), 128.0);
    }

    #[test]
    fn resize_fixture_probe_exposes_widths_and_separator_positions() {
        let (snapshot, columns) = laid_out_resize_probe_snapshot(0.0);

        assert_eq!(snapshot.horizontal_scroll, 0.0);
        assert_eq!(snapshot.columns.len(), 5);
        assert_eq!(snapshot.separators.len(), 4);
        assert_eq!(
            snapshot.columns[0].resolved_width,
            LIST_VIEW_RESIZE_COL_INDEX_WIDTH
        );
        assert_eq!(
            snapshot.columns[1].resolved_width,
            LIST_VIEW_RESIZE_COL_NAME_WIDTH
        );
        assert_eq!(
            snapshot.columns[0].preferred_width,
            LIST_VIEW_RESIZE_COL_INDEX_WIDTH
        );
        assert_eq!(
            snapshot.columns[1].preferred_width,
            LIST_VIEW_RESIZE_COL_NAME_WIDTH
        );
        assert_eq!(snapshot.separators[0].left_column_id, columns.index);
        assert_eq!(snapshot.separators[0].right_column_id, columns.name);
        assert_eq!(
            snapshot.separators[0].content_x,
            LIST_VIEW_RESIZE_COL_INDEX_WIDTH - 1.0
        );
        assert_eq!(
            snapshot.separators[0].viewport_x,
            LIST_VIEW_RESIZE_COL_INDEX_WIDTH - 1.0
        );
        assert!(!snapshot.separators[0].scroll_adjusted);
        assert_eq!(
            snapshot.separators[1].content_x,
            LIST_VIEW_RESIZE_COL_INDEX_WIDTH + LIST_VIEW_RESIZE_COL_NAME_WIDTH - 1.0
        );
        assert_eq!(
            snapshot.separators[1].viewport_x,
            LIST_VIEW_RESIZE_COL_INDEX_WIDTH + LIST_VIEW_RESIZE_COL_NAME_WIDTH - 1.0
        );
        assert!(snapshot.separators[1].scroll_adjusted);
    }

    #[test]
    fn resize_fixture_probe_adjusts_scrollable_separator_viewport_positions() {
        let (snapshot, _) =
            laid_out_resize_probe_snapshot(LIST_VIEW_RESIZE_LV2_INITIAL_HORIZONTAL_SCROLL);

        assert_eq!(
            snapshot.horizontal_scroll,
            LIST_VIEW_RESIZE_LV2_INITIAL_HORIZONTAL_SCROLL
        );
        assert_eq!(
            snapshot.separators[0].viewport_x,
            LIST_VIEW_RESIZE_COL_INDEX_WIDTH - 1.0
        );
        assert_eq!(
            snapshot.separators[1].viewport_x,
            LIST_VIEW_RESIZE_COL_INDEX_WIDTH + LIST_VIEW_RESIZE_COL_NAME_WIDTH
                - LIST_VIEW_RESIZE_LV2_INITIAL_HORIZONTAL_SCROLL
                - 1.0
        );
        assert_eq!(
            snapshot.separators[2].viewport_x,
            LIST_VIEW_RESIZE_COL_INDEX_WIDTH
                + LIST_VIEW_RESIZE_COL_NAME_WIDTH
                + LIST_VIEW_RESIZE_COL_DESCRIPTION_WIDTH
                - LIST_VIEW_RESIZE_LV2_INITIAL_HORIZONTAL_SCROLL
                - 1.0
        );
    }

    #[test]
    fn interaction_driver_resizes_first_list_view_column() {
        let _guard = LayoutAuthorityGuard::enter();
        let fixture = ListViewResizeFixture::new();
        let columns = fixture.columns;
        let hscroll_link = fixture.horizontal_scroll_link.clone();
        let hscroll_freeze = fixture.horizontal_scroll_freeze.clone();
        let mut tree = WidgetTree::new();
        let theme = Theme::default();
        let mut text_engine = FontManagerTextEngine::new();

        let root = tree.create_root(Box::new(fixture.list_view), None, 0);
        let scroll_area = ScrollArea::new_unwired()
            .enable_horizontal_scrollbar(true)
            .with_horizontal_scroll_link(hscroll_link)
            .with_horizontal_freeze(hscroll_freeze.clone());
        let scroll_area_id = tree.add_child(root, Box::new(scroll_area), None, 0);
        let body_id = tree.add_child(scroll_area_id, Box::new(fixture.body), None, 0);
        tree.node_mut(scroll_area_id)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body_id);
        tree.add_child(root, Box::new(fixture.footer), None, 0);

        layout_tree(
            &mut tree,
            root,
            Constraints::tight(Size::new(
                LIST_VIEW_RESIZE_WINDOW_WIDTH,
                LIST_VIEW_RESIZE_WINDOW_HEIGHT,
            )),
            &theme,
            &mut text_engine,
            None,
        );

        let initial_width = list_view_column_width(&tree, root, columns.index);
        assert_eq!(initial_width, LIST_VIEW_RESIZE_COL_INDEX_WIDTH);

        let separator_x = initial_width - 1.0;
        let y = 12.0;
        let drag_dx = 25.0;
        let mut driver = InteractionDriver::new();
        let fused = driver.execute_all([
            InteractionCommand::pointer_down(separator_x, y),
            InteractionCommand::pointer_move(separator_x + drag_dx, y),
            InteractionCommand::pointer_up(separator_x + drag_dx, y),
        ]);
        assert!(
            fused
                .iter()
                .any(|event| matches!(event, FusedInputEvent::DragUpdate { .. }))
        );

        let list_view_id = tree.node(root).unwrap().id;
        let mut has_pointer_capture = false;
        let mut handled = Vec::new();
        for event in fused {
            let Some(event) = pointer_event_from_fused(event) else {
                continue;
            };
            let result =
                dispatch_to_list_view(&mut tree, root, list_view_id, event, has_pointer_capture);
            if result.capture_requested {
                has_pointer_capture = true;
            }
            if result.release_requested {
                has_pointer_capture = false;
            }
            handled.push(result.handled);
        }

        assert_eq!(handled, vec![true, true, true]);
        assert!(!has_pointer_capture);
        assert!(!hscroll_freeze.get());

        let resized_width = list_view_preferred_column_width(&tree, root, columns.index);
        assert_eq!(resized_width, initial_width + drag_dx);
    }

    #[test]
    fn routed_interaction_driver_resizes_first_list_view_column() {
        let _guard = LayoutAuthorityGuard::enter();
        let fixture = ListViewResizeFixture::new();
        let columns = fixture.columns;
        let hscroll_link = fixture.horizontal_scroll_link.clone();
        let hscroll_freeze = fixture.horizontal_scroll_freeze.clone();
        let mut tree = WidgetTree::new();
        let theme = Theme::default();
        let mut text_engine = FontManagerTextEngine::new();

        let root = tree.create_root(Box::new(fixture.list_view), None, 0);
        let scroll_area = ScrollArea::new_unwired()
            .enable_horizontal_scrollbar(true)
            .with_horizontal_scroll_link(hscroll_link)
            .with_horizontal_freeze(hscroll_freeze.clone());
        let scroll_area_id = tree.add_child(root, Box::new(scroll_area), None, 0);
        let body_id = tree.add_child(scroll_area_id, Box::new(fixture.body), None, 0);
        tree.node_mut(scroll_area_id)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body_id);
        tree.add_child(root, Box::new(fixture.footer), None, 0);

        layout_tree(
            &mut tree,
            root,
            Constraints::tight(Size::new(
                LIST_VIEW_RESIZE_WINDOW_WIDTH,
                LIST_VIEW_RESIZE_WINDOW_HEIGHT,
            )),
            &theme,
            &mut text_engine,
            None,
        );

        let initial_width = list_view_column_width(&tree, root, columns.index);
        assert_eq!(initial_width, LIST_VIEW_RESIZE_COL_INDEX_WIDTH);

        let separator_x = initial_width - 1.0;
        let y = 12.0;
        let drag_dx = 25.0;
        let mut driver = InteractionDriver::new();
        let fused = driver.execute_all([
            InteractionCommand::pointer_down(separator_x, y),
            InteractionCommand::pointer_move(separator_x + drag_dx, y),
            InteractionCommand::pointer_up(separator_x + drag_dx, y),
        ]);
        assert!(
            fused
                .iter()
                .any(|event| matches!(event, FusedInputEvent::DragStart { .. }))
        );
        assert!(
            fused
                .iter()
                .any(|event| matches!(event, FusedInputEvent::DragUpdate { .. }))
        );

        let mut router = EventRouter::new();
        let mut domain_state = InteractionDomainState::new();
        let mut binding_registry = BindingRegistry::new();
        for event in fused {
            router.route_input_event(
                &mut tree,
                event,
                Some(root),
                &mut text_engine,
                None,
                &mut domain_state,
                &mut binding_registry,
            );
        }

        assert!(
            !domain_state
                .pointer_capture_manager
                .is_captured(PointerId::MOUSE)
        );
        assert!(!hscroll_freeze.get());

        let resized_width = list_view_preferred_column_width(&tree, root, columns.index);
        assert_eq!(resized_width, initial_width + drag_dx);
    }

    struct DispatchResult {
        handled: bool,
        capture_requested: bool,
        release_requested: bool,
    }

    fn laid_out_resize_probe_snapshot(
        initial_horizontal_scroll: f32,
    ) -> (ListViewResizeProbeSnapshot, ListViewResizeFixtureColumns) {
        let _guard = LayoutAuthorityGuard::enter();
        let fixture = ListViewResizeFixture::new();
        let columns = fixture.columns;
        let hscroll_link = fixture.horizontal_scroll_link.clone();
        let hscroll_freeze = fixture.horizontal_scroll_freeze.clone();
        hscroll_link.set(initial_horizontal_scroll);
        let mut tree = WidgetTree::new();
        let theme = Theme::default();
        let mut text_engine = FontManagerTextEngine::new();

        let root = tree.create_root(Box::new(fixture.list_view), None, 0);
        let scroll_area = ScrollArea::new_unwired()
            .enable_horizontal_scrollbar(true)
            .with_horizontal_scroll_link(hscroll_link.clone())
            .with_horizontal_freeze(hscroll_freeze);
        let scroll_area_id = tree.add_child(root, Box::new(scroll_area), None, 0);
        let body_id = tree.add_child(scroll_area_id, Box::new(fixture.body), None, 0);
        tree.node_mut(scroll_area_id)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body_id);
        tree.add_child(root, Box::new(fixture.footer), None, 0);

        layout_tree(
            &mut tree,
            root,
            Constraints::tight(Size::new(
                LIST_VIEW_RESIZE_WINDOW_WIDTH,
                LIST_VIEW_RESIZE_WINDOW_HEIGHT,
            )),
            &theme,
            &mut text_engine,
            None,
        );

        let list_view = tree
            .node(root)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<ListView<ListViewResizeFixtureSource>>()
            .unwrap();
        (
            list_view_resize_probe_snapshot(list_view, columns, hscroll_link.get()),
            columns,
        )
    }

    fn list_view_column_width(tree: &WidgetTree, root: NodeId, column_id: ColumnId) -> f32 {
        tree.node(root)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<ListView<ListViewResizeFixtureSource>>()
            .unwrap()
            .test_column_width(column_id)
            .unwrap()
    }

    fn list_view_preferred_column_width(
        tree: &WidgetTree,
        root: NodeId,
        column_id: ColumnId,
    ) -> f32 {
        tree.node(root)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<ListView<ListViewResizeFixtureSource>>()
            .unwrap()
            .test_column_preferred_width(column_id)
            .unwrap()
    }

    fn dispatch_to_list_view(
        tree: &mut WidgetTree,
        root: NodeId,
        widget_id: crate::utils::id::TreeWidgetId,
        event: Event,
        has_pointer_capture: bool,
    ) -> DispatchResult {
        let tree_ptr = tree as *mut WidgetTree;
        let mut cx = EventContext::new(
            widget_id,
            tree_ptr,
            0,
            std::ptr::null_mut(),
            None,
            None,
            has_pointer_capture,
            false,
            KeyboardAuthorityMode::Navigation,
        );
        let handled =
            tree.node_mut(root)
                .unwrap()
                .widget
                .handle_event(&mut cx, &event, EventPhase::Target);

        DispatchResult {
            handled,
            capture_requested: cx.is_capture_requested().is_some(),
            release_requested: cx.is_release_requested(),
        }
    }

    fn pointer_event_from_fused(event: FusedInputEvent) -> Option<Event> {
        match event {
            FusedInputEvent::PointerDown { pos, button, .. } => {
                Some(pointer_event(PointerEventKind::Down, Some(button), pos))
            }
            FusedInputEvent::DragUpdate { current, .. } => {
                Some(pointer_event(PointerEventKind::Move, None, current))
            }
            FusedInputEvent::PointerUp { pos, button, .. } => {
                Some(pointer_event(PointerEventKind::Up, Some(button), pos))
            }
            _ => None,
        }
    }

    fn pointer_event(kind: PointerEventKind, button: Option<PointerButton>, pos: Point) -> Event {
        Event::Pointer(PointerEvent {
            id: PointerId::MOUSE,
            global_pos: (pos.x, pos.y),
            local_pos: (pos.x, pos.y),
            kind,
            button,
            modifiers: Modifiers::default(),
            pointer_type: PointerType::Mouse,
        })
    }
}
