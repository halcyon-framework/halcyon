use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::core::animation::Timeline;
use crate::core::app::{
    RetainedSceneTestHarness, current_layout_epoch, layout_tree, paint_tree,
    pre_layout_sync_scroll_to_lists, test_begin_frame_layout_tracking,
};
use crate::core::event::{
    Event, EventPhase, KeyCode, KeyEvent, KeyboardAuthorityMode, Modifiers, PointerButton,
    PointerEvent, PointerEventKind, PointerId, PointerType,
};
use crate::core::icons::builtin_registry;
use crate::core::layout::{Constraints, FlexParams};
use crate::core::math::{Point, RectF, Size};
use crate::core::paint::LAYER_SCROLLBAR;
use crate::core::rect_authority::{
    LayoutAuthorityGuard, PaintAuthorityGuard, UpdateAuthorityGuard,
};
use crate::core::scene::{RectNode, SceneNode, TextNode};
use crate::core::scroll_container::{HorizontalScrollLink, VerticalScrollLink};
use crate::core::theme::Theme;
use crate::core::widget::{EventContext, Widget};
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::widgets::flex::Flex;
use crate::widgets::list_view::{ListView, RowId};
use crate::widgets::scroll_area::ScrollArea;
use crate::widgets::tabular_view::column::{Column, ColumnId, ColumnScrollDomain};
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

fn approx_eq(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.001
}

fn collect_rects<'a>(nodes: &'a [SceneNode], out: &mut Vec<&'a RectNode>) {
    for node in nodes {
        match node {
            SceneNode::Rect(rect) => out.push(rect),
            SceneNode::RetainedFragment(fragment) => collect_rects(&fragment.children, out),
            SceneNode::Clip(clip) => collect_rects(&clip.children, out),
            SceneNode::Layer(layer) => collect_rects(&layer.children, out),
            SceneNode::Scroll(scroll) => collect_rects(&scroll.children, out),
            _ => {}
        }
    }
}

fn dispatch_primary_pointer(
    tree: &mut WidgetTree,
    node: NodeId,
    kind: PointerEventKind,
    position: Point,
) -> bool {
    let widget_id = tree.node(node).unwrap().id;
    let tree_ptr = tree as *mut WidgetTree;
    let mut cx = EventContext::new(
        widget_id,
        tree_ptr,
        0,
        std::ptr::null_mut(),
        None,
        None,
        false,
        false,
        KeyboardAuthorityMode::Navigation,
    );
    let event = Event::Pointer(PointerEvent {
        id: PointerId::MOUSE,
        global_pos: (position.x, position.y),
        local_pos: (position.x, position.y),
        kind,
        button: Some(PointerButton::Primary),
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
    });
    tree.node_mut(node)
        .unwrap()
        .widget
        .handle_event(&mut cx, &event, EventPhase::Target)
}

fn dispatch_key(tree: &mut WidgetTree, node: NodeId, key_code: KeyCode) -> bool {
    let widget_id = tree.node(node).unwrap().id;
    let tree_ptr = tree as *mut WidgetTree;
    let mut cx = EventContext::new(
        widget_id,
        tree_ptr,
        0,
        std::ptr::null_mut(),
        None,
        None,
        false,
        false,
        KeyboardAuthorityMode::Navigation,
    );
    let event = Event::Key(KeyEvent {
        key_code,
        is_down: true,
        is_repeat: false,
        modifiers: Modifiers::default(),
        text: None,
    });
    tree.node_mut(node)
        .unwrap()
        .widget
        .handle_event(&mut cx, &event, EventPhase::Target)
}

fn collect_texts<'a>(nodes: &'a [SceneNode], out: &mut Vec<&'a TextNode>) {
    for node in nodes {
        match node {
            SceneNode::Text(text) => out.push(text),
            SceneNode::RetainedFragment(fragment) => collect_texts(&fragment.children, out),
            SceneNode::Clip(clip) => collect_texts(&clip.children, out),
            SceneNode::Layer(layer) => collect_texts(&layer.children, out),
            SceneNode::Scroll(scroll) => collect_texts(&scroll.children, out),
            _ => {}
        }
    }
}

fn collect_text_clip_stacks(
    nodes: &[SceneNode],
    text: &str,
    active_clips: &mut Vec<RectF>,
    out: &mut Vec<(Point, Vec<RectF>)>,
) {
    for node in nodes {
        match node {
            SceneNode::Text(text_node) if text_node.text == text => {
                out.push((text_node.position, active_clips.clone()));
            }
            SceneNode::RetainedFragment(fragment) => {
                collect_text_clip_stacks(&fragment.children, text, active_clips, out);
            }
            SceneNode::Clip(clip) => {
                active_clips.push(clip.rect);
                collect_text_clip_stacks(&clip.children, text, active_clips, out);
                active_clips.pop();
            }
            SceneNode::Layer(layer) => {
                collect_text_clip_stacks(&layer.children, text, active_clips, out);
            }
            SceneNode::Scroll(scroll) => {
                collect_text_clip_stacks(&scroll.children, text, active_clips, out);
            }
            _ => {}
        }
    }
}

fn clip_contains_point(rect: RectF, point: Point) -> bool {
    point.x >= rect.x
        && point.x <= rect.x + rect.width
        && point.y >= rect.y
        && point.y <= rect.y + rect.height
}

fn build_retained_scroll_list(
    link: VerticalScrollLink,
    row_count: usize,
) -> (WidgetTree, NodeId, NodeId, NodeId) {
    let (source, handle) = DynamicSource::new();
    let rows: Vec<RowId> = (0..row_count).map(|_| RowId::new()).collect();
    handle.replace_rows(rows);

    let mut list_view = ListView::new(source);
    list_view.add_column("Symbol", 280.0);
    list_view.refresh_visible_cells();
    let body = list_view.create_body_widget();
    let footer = list_view.create_footer_widget();

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let list = tree.add_child(root, Box::new(list_view), None, 0);
    tree.set_flex(list, FlexParams::fixed(120.0));
    let scroll = tree.add_child(
        list,
        Box::new(
            ScrollArea::new_unwired()
                .enable_vertical_scrollbar(true)
                .with_vertical_scroll_link(link),
        ),
        None,
        0,
    );
    let body = tree.add_child(scroll, Box::new(body), None, 0);
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(body);
    tree.add_child(list, Box::new(footer), None, 0);

    (tree, root, scroll, body)
}

fn collect_scroll_offsets(nodes: &[SceneNode], out: &mut Vec<(f32, f32)>) {
    for node in nodes {
        match node {
            SceneNode::Clip(clip) => collect_scroll_offsets(&clip.children, out),
            SceneNode::Layer(layer) => collect_scroll_offsets(&layer.children, out),
            SceneNode::Scroll(scroll) => {
                out.push(scroll.offset);
                collect_scroll_offsets(&scroll.children, out);
            }
            _ => {}
        }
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
fn listview_body_layout_size_stays_viewport_sized_after_hydration() {
    let _guard = LayoutAuthorityGuard::enter();
    let (source, handle) = DynamicSource::new();
    let rows: Vec<RowId> = (0..100).map(|_| RowId::new()).collect();
    handle.replace_rows(rows);

    let mut list_view = ListView::new(source);
    list_view.add_column("Symbol", 160.0);
    list_view.add_column("Venue", 160.0);
    list_view.refresh_visible_cells();
    let body = list_view.create_body_widget();
    let footer = list_view.create_footer_widget();

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let list = tree.add_child(root, Box::new(list_view), None, 0);
    tree.set_flex(list, FlexParams::fixed(120.0));
    let scroll = tree.add_child(
        list,
        Box::new(
            ScrollArea::new_unwired()
                .enable_vertical_scrollbar(true)
                .enable_horizontal_scrollbar(true),
        ),
        None,
        0,
    );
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
        Constraints::tight(Size::new(320.0, 120.0)),
        &theme,
        &mut text_engine,
        None,
    );

    let scroll_rect = tree.get_rect(scroll).unwrap();
    let body_rect = tree.get_rect(body).unwrap();
    let body_content = tree.get_content_size(body).unwrap();

    assert_eq!(scroll_rect.y, 24.0);
    assert_eq!(scroll_rect.height, 96.0);
    assert_eq!(body_rect.height, 96.0);
    assert_eq!(body_content.height, 2400.0);
}

#[test]
fn listview_scroll_area_reconstruction_restores_first_paint_and_thumb() {
    let _guard = LayoutAuthorityGuard::enter();
    let link = VerticalScrollLink::new();
    let constraints = Constraints::tight(Size::new(320.0, 120.0));
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    let (mut old_tree, old_root, old_scroll, _) = build_retained_scroll_list(link.clone(), 100);
    pre_layout_sync_scroll_to_lists(&mut old_tree);
    test_begin_frame_layout_tracking();
    layout_tree(
        &mut old_tree,
        old_root,
        constraints,
        &theme,
        &mut text_engine,
        None,
    );
    old_tree
        .node_mut(old_scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .jump_to_y(1200.0);

    let (mut rebuilt_tree, rebuilt_root, rebuilt_scroll, _) = build_retained_scroll_list(link, 100);
    drop(old_tree);

    pre_layout_sync_scroll_to_lists(&mut rebuilt_tree);
    test_begin_frame_layout_tracking();
    layout_tree(
        &mut rebuilt_tree,
        rebuilt_root,
        constraints,
        &theme,
        &mut text_engine,
        None,
    );

    let scroll = rebuilt_tree
        .node(rebuilt_scroll)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<ScrollArea>()
        .unwrap();
    assert!(approx_eq(scroll.logical_offset().y, 1200.0));
    assert!(approx_eq(scroll.visual_scroll_y(), 1200.0));
    assert_eq!(Widget::scroll_offset(scroll), Some((0.0, 1200.0)));

    let scroll_rect = rebuilt_tree.get_rect(rebuilt_scroll).unwrap();
    let content_height = scroll.content_extent_height();
    let viewport_height = scroll_rect.height;
    let max_scroll = content_height - viewport_height;
    let track_height = scroll_rect.height;
    let thumb_height = (track_height * (track_height / content_height))
        .max(theme.scrollbar_geom.min_thumb_size)
        .min(track_height);
    let expected_thumb_y = scroll_rect.y + (track_height - thumb_height) * (1200.0 / max_scroll);

    let icon_registry = builtin_registry();
    let timeline = Timeline::new();
    let interpolated_rects = HashMap::new();
    let mut tooltip_triggers = Vec::new();
    let _paint_guard = PaintAuthorityGuard::enter();
    let (graph, _) = paint_tree(
        &rebuilt_tree,
        rebuilt_root,
        &theme,
        &mut text_engine,
        &icon_registry,
        0,
        &timeline,
        &interpolated_rects,
        2.0,
        None,
        &mut tooltip_triggers,
        None,
        None,
        KeyboardAuthorityMode::Navigation,
    );

    let mut offsets = Vec::new();
    collect_scroll_offsets(&graph.root, &mut offsets);
    assert!(offsets.iter().any(|(_, y)| approx_eq(*y, 1200.0)));

    let mut rects = Vec::new();
    collect_rects(&graph.root, &mut rects);
    let thumb = rects
        .iter()
        .find(|node| {
            node.z_index == LAYER_SCROLLBAR
                && approx_eq(
                    node.rect.x,
                    scroll_rect.x + scroll_rect.width - theme.scrollbar_geom.thickness,
                )
                && approx_eq(node.rect.width, theme.scrollbar_geom.thickness)
                && approx_eq(node.rect.height, thumb_height)
        })
        .expect("first painted vertical scrollbar thumb");
    assert!(approx_eq(thumb.rect.y, expected_thumb_y));
    assert!(!approx_eq(thumb.rect.y, scroll_rect.y));
}

#[test]
fn fresh_listview_scroll_intent_cancels_pending_reconstruction_restore() {
    let _guard = LayoutAuthorityGuard::enter();
    let link = VerticalScrollLink::new();
    let constraints = Constraints::tight(Size::new(320.0, 120.0));
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    let (mut old_tree, old_root, old_scroll, _) = build_retained_scroll_list(link.clone(), 100);
    pre_layout_sync_scroll_to_lists(&mut old_tree);
    test_begin_frame_layout_tracking();
    layout_tree(
        &mut old_tree,
        old_root,
        constraints,
        &theme,
        &mut text_engine,
        None,
    );
    old_tree
        .node_mut(old_scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .jump_to_y(1200.0);

    let (mut rebuilt_tree, rebuilt_root, rebuilt_scroll, _) = build_retained_scroll_list(link, 100);
    drop(old_tree);
    rebuilt_tree
        .node_mut(rebuilt_scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .jump_to_y(0.0);

    pre_layout_sync_scroll_to_lists(&mut rebuilt_tree);
    test_begin_frame_layout_tracking();
    layout_tree(
        &mut rebuilt_tree,
        rebuilt_root,
        constraints,
        &theme,
        &mut text_engine,
        None,
    );

    let scroll = rebuilt_tree
        .node(rebuilt_scroll)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<ScrollArea>()
        .unwrap();
    assert!(approx_eq(scroll.logical_offset().y, 0.0));
    assert!(approx_eq(scroll.visual_scroll_y(), 0.0));
}

#[test]
fn listview_scrollable_cells_remain_inside_content_clip_after_scroll() {
    let _guard = LayoutAuthorityGuard::enter();
    let (source, handle) = DynamicSource::new();
    let rows: Vec<RowId> = (0..100).map(|_| RowId::new()).collect();
    let target_text = format!("Row {}", rows[52].raw());
    handle.replace_rows(rows);

    let mut list_view = ListView::new(source);
    list_view.add_column_raw(
        "Pinned",
        Column::new(120.0).with_scroll_domain(ColumnScrollDomain::PinnedLeft),
    );
    list_view.add_column("Scrollable", 180.0);
    list_view.refresh_visible_cells();
    let body = list_view.create_body_widget();
    let footer = list_view.create_footer_widget();

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let list = tree.add_child(root, Box::new(list_view), None, 0);
    tree.set_flex(list, FlexParams::fixed(120.0));
    let scroll = tree.add_child(
        list,
        Box::new(ScrollArea::new_unwired().enable_vertical_scrollbar(true)),
        None,
        0,
    );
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
    let constraints = Constraints::tight(Size::new(320.0, 120.0));
    test_begin_frame_layout_tracking();
    layout_tree(&mut tree, root, constraints, &theme, &mut text_engine, None);

    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .scroll_to_y(1200.0);

    tree.node_mut(body).unwrap().widget.sync_scroll(1200.0);
    tree.mark_layout_dirty(body);
    test_begin_frame_layout_tracking();
    layout_tree(&mut tree, root, constraints, &theme, &mut text_engine, None);

    let icon_registry = builtin_registry();
    let timeline = Timeline::new();
    let interpolated_rects = HashMap::new();
    let mut tooltip_triggers = Vec::new();
    let (graph, _) = paint_tree(
        &tree,
        root,
        &theme,
        &mut text_engine,
        &icon_registry,
        0,
        &timeline,
        &interpolated_rects,
        2.0,
        None,
        &mut tooltip_triggers,
        None,
        None,
        KeyboardAuthorityMode::Navigation,
    );

    let mut text_clip_stacks = Vec::new();
    collect_text_clip_stacks(
        &graph.root,
        &target_text,
        &mut Vec::new(),
        &mut text_clip_stacks,
    );

    assert!(
        text_clip_stacks.iter().any(|(position, clips)| {
            position.x >= 120.0
                && clips.iter().any(|clip| {
                    (clip.x - 120.0).abs() <= 0.5
                        && (clip.y - 24.0).abs() <= 0.5
                        && clip.width >= 199.0
                        && clip.height >= 2399.0
                        && clip_contains_point(*clip, *position)
                })
        }),
        "scrolled scrollable cell text `{}` must remain inside a content-height scrollable body clip: {:?}",
        target_text,
        text_clip_stacks
    );
}

#[test]
fn retained_listview_horizontal_scroll_repaints_linked_body_without_layout() {
    let (source, handle) = DynamicSource::new();
    let row_id = RowId::new();
    let target_text = format!("Row {}", row_id.raw());
    handle.replace_rows(vec![row_id]);

    let horizontal = HorizontalScrollLink::new();
    let freeze = Rc::new(std::cell::Cell::new(false));
    let mut list_view = ListView::new(source);
    list_view.add_column_raw(
        "Pinned",
        Column::new(80.0).with_scroll_domain(ColumnScrollDomain::PinnedLeft),
    );
    list_view.add_column("Near", 160.0);
    list_view.add_column("Far", 160.0);
    list_view.set_horizontal_scroll_link(horizontal.clone(), freeze.clone());
    list_view.refresh_visible_cells();
    let body = list_view.create_body_widget();
    let footer = list_view.create_footer_widget();

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let list = tree.add_child(root, Box::new(list_view), None, 0);
    tree.set_flex(list, FlexParams::fixed(72.0));
    let scroll = tree.add_child(
        list,
        Box::new(
            ScrollArea::new_unwired()
                .enable_horizontal_scrollbar(true)
                .with_horizontal_scroll_link(horizontal.clone())
                .with_horizontal_freeze(freeze),
        ),
        None,
        0,
    );
    let body = tree.add_child(scroll, Box::new(body), None, 0);
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(body);
    tree.add_child(list, Box::new(footer), None, 0);

    let constraints = Constraints::tight(Size::new(260.0, 72.0));
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    let icons = builtin_registry();
    let mut harness = RetainedSceneTestHarness::new();

    let first = harness.frame(
        &mut tree,
        root,
        constraints,
        &theme,
        &mut text_engine,
        &icons,
    );
    assert!(first.scene_built);
    let completed_layout_epoch = current_layout_epoch();

    {
        let _update = UpdateAuthorityGuard::enter();
        tree.node_mut(scroll)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .scroll_to(120.0, 0.0);
    }

    let scrolled = harness.frame(
        &mut tree,
        root,
        constraints,
        &theme,
        &mut text_engine,
        &icons,
    );

    assert!(scrolled.scene_built);
    assert!(scrolled.visual_changed);
    assert!(approx_eq(horizontal.get(), 120.0));
    assert_eq!(current_layout_epoch(), completed_layout_epoch);

    let mut text_clip_stacks = Vec::new();
    collect_text_clip_stacks(
        &scrolled.scene_root,
        &target_text,
        &mut Vec::new(),
        &mut text_clip_stacks,
    );
    assert!(
        text_clip_stacks.iter().any(|(position, clips)| {
            position.x >= 240.0
                && clips.iter().any(|clip| {
                    approx_eq(clip.x, 200.0)
                        && clip.width >= 179.0
                        && clip_contains_point(*clip, *position)
                })
        }),
        "the newly exposed far-column cell must be inside the repainted horizontal content clip: {:?}",
        text_clip_stacks
    );
}

#[test]
fn retained_listview_pointer_and_keyboard_selection_repaint_body_without_layout() {
    let (source, handle) = DynamicSource::new();
    let rows: Vec<RowId> = (0..5).map(|_| RowId::new()).collect();
    handle.replace_rows(rows.clone());

    let mut list_view = ListView::new(source);
    list_view.add_column("Value", 240.0);
    list_view.refresh_visible_cells();
    let body_widget = list_view.create_body_widget();
    let footer = list_view.create_footer_widget();

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let list = tree.add_child(root, Box::new(list_view), None, 0);
    tree.set_flex(list, FlexParams::fixed(168.0));
    let scroll = tree.add_child(list, Box::new(ScrollArea::new_unwired()), None, 0);
    let body = tree.add_child(scroll, Box::new(body_widget), None, 0);
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(body);
    tree.add_child(list, Box::new(footer), None, 0);

    let constraints = Constraints::tight(Size::new(320.0, 168.0));
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    let icons = builtin_registry();
    let mut harness = RetainedSceneTestHarness::new();

    let first = harness.frame(
        &mut tree,
        root,
        constraints,
        &theme,
        &mut text_engine,
        &icons,
    );
    assert!(first.scene_built);
    let completed_layout_epoch = current_layout_epoch();
    let body_rect = tree.get_absolute_paint_rect(body).unwrap();
    let second_row = Point::new(body_rect.x + 12.0, body_rect.y + 36.0);

    dispatch_primary_pointer(&mut tree, body, PointerEventKind::Down, second_row);

    assert!(
        tree.node(body).unwrap().dirty_paint,
        "selection intent must dirty the retained ListViewBody fragment"
    );

    let selected = harness.frame(
        &mut tree,
        root,
        constraints,
        &theme,
        &mut text_engine,
        &icons,
    );
    assert!(selected.scene_built);
    assert!(selected.visual_changed);
    assert_eq!(current_layout_epoch(), completed_layout_epoch);

    let mut rects = Vec::new();
    collect_rects(&selected.scene_root, &mut rects);
    assert!(
        rects.iter().any(|rect| {
            rect.color == theme.colors.list.row_selected_inactive.into()
                && approx_eq(rect.rect.y, body_rect.y + 24.0)
                && approx_eq(rect.rect.height, 24.0)
        }),
        "the repainted retained body must present the newly selected second row"
    );

    let focused_row = tree
        .node(list)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<ListView<DynamicSource>>()
        .unwrap()
        .focused_row();
    assert_eq!(focused_row, Some(rows[1]));

    assert!(dispatch_key(&mut tree, list, KeyCode::Down));
    assert!(
        tree.node(body).unwrap().dirty_paint,
        "keyboard selection intent must dirty the retained ListViewBody fragment"
    );

    let keyboard_selected = harness.frame(
        &mut tree,
        root,
        constraints,
        &theme,
        &mut text_engine,
        &icons,
    );
    assert!(keyboard_selected.scene_built);
    assert!(keyboard_selected.visual_changed);
    assert_eq!(current_layout_epoch(), completed_layout_epoch);

    let mut rects = Vec::new();
    collect_rects(&keyboard_selected.scene_root, &mut rects);
    assert!(
        rects.iter().any(|rect| {
            rect.color == theme.colors.list.row_selected_inactive.into()
                && approx_eq(rect.rect.y, body_rect.y + 48.0)
                && approx_eq(rect.rect.height, 24.0)
        }),
        "the repainted retained body must present the keyboard-selected third row"
    );
    let mut texts = Vec::new();
    collect_texts(&keyboard_selected.scene_root, &mut texts);
    for row_id in &rows {
        let expected = format!("Row {}", row_id.raw());
        assert!(
            texts.iter().any(|text| text.text == expected),
            "selection repaint must retain the complete five-row body; missing {expected}"
        );
    }

    let focused_row = tree
        .node(list)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<ListView<DynamicSource>>()
        .unwrap()
        .focused_row();
    assert_eq!(focused_row, Some(rows[2]));

    dispatch_primary_pointer(&mut tree, body, PointerEventKind::Down, second_row);
    assert!(
        tree.node(body).unwrap().dirty_paint,
        "changing the selection back to the second row must repaint"
    );
    let _ = harness.frame(
        &mut tree,
        root,
        constraints,
        &theme,
        &mut text_engine,
        &icons,
    );
    dispatch_primary_pointer(&mut tree, body, PointerEventKind::Down, second_row);
    assert!(
        !tree.node(body).unwrap().dirty_paint,
        "reselecting the already selected row must not dirty retained paint"
    );
}

#[test]
fn listview_paints_fixed_header_chrome_above_hydrated_body() {
    let (source, handle) = DynamicSource::new();
    let row_id = RowId::new();
    let target_text = format!("Row {}", row_id.raw());
    let rows = vec![row_id];
    handle.replace_rows(rows);

    let mut list_view = ListView::new(source);
    list_view.add_column("Symbol", 160.0);
    list_view.add_column("Venue", 160.0);
    list_view.refresh_visible_cells();
    let body = list_view.create_body_widget();
    let footer = list_view.create_footer_widget();

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let list = tree.add_child(root, Box::new(list_view), None, 0);
    tree.set_flex(list, FlexParams::fixed(48.0));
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
    {
        let _guard = LayoutAuthorityGuard::enter();
        layout_tree(
            &mut tree,
            root,
            Constraints::tight(Size::new(320.0, 48.0)),
            &theme,
            &mut text_engine,
            None,
        );
    }

    assert_eq!(tree.get_rect(list).unwrap().height, 48.0);
    assert_eq!(tree.get_rect(scroll).unwrap().y, 24.0);

    let icon_registry = builtin_registry();
    let timeline = Timeline::new();
    let interpolated_rects = HashMap::new();
    let mut tooltip_triggers = Vec::new();
    let (graph, _) = paint_tree(
        &tree,
        root,
        &theme,
        &mut text_engine,
        &icon_registry,
        0,
        &timeline,
        &interpolated_rects,
        2.0,
        None,
        &mut tooltip_triggers,
        None,
        None,
        KeyboardAuthorityMode::Navigation,
    );

    let mut rects = Vec::new();
    collect_rects(&graph.root, &mut rects);
    let mut texts = Vec::new();
    collect_texts(&graph.root, &mut texts);

    let row_color = theme.colors.list.row_background.into();
    let row_index = rects.iter().position(|node| {
        node.color == row_color
            && approx_eq(node.rect.x, 0.0)
            && approx_eq(node.rect.y, 24.0)
            && approx_eq(node.rect.width, 320.0)
            && approx_eq(node.rect.height, 24.0)
    });
    let header_color = theme.colors.list.header_background.into();
    let header_index = rects.iter().position(|node| {
        node.color == header_color
            && approx_eq(node.rect.x, 0.0)
            && approx_eq(node.rect.y, 0.0)
            && approx_eq(node.rect.width, 320.0)
            && approx_eq(node.rect.height, 24.0)
    });
    let boundary_color = theme.colors.borders.strong.into();
    let boundary_index = rects.iter().position(|node| {
        node.color == boundary_color
            && node.z_index > LAYER_SCROLLBAR
            && approx_eq(node.rect.x, 0.0)
            && approx_eq(node.rect.y, 23.5)
            && approx_eq(node.rect.width, 320.0)
            && approx_eq(node.rect.height, 0.5)
    });
    let header_text = texts
        .iter()
        .find(|node| node.text == "Symbol" && node.position.y < 24.0)
        .expect("header text");
    let row_text = texts
        .iter()
        .find(|node| node.text == target_text)
        .expect("hydrated row text");

    assert!(row_index.is_some());
    assert!(header_index.is_some());
    assert!(boundary_index.is_some());
    assert!(header_index.unwrap() > row_index.unwrap());
    assert!(boundary_index.unwrap() > row_index.unwrap());
    assert!(header_text.z_index > row_text.z_index);
    assert!(rects[header_index.unwrap()].z_index > LAYER_SCROLLBAR);
    assert!(rects[boundary_index.unwrap()].z_index > LAYER_SCROLLBAR);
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
