use super::*;
use crate::{
    core::{
        app::{RetainedSceneTestFrame, RetainedSceneTestHarness},
        event::{
            FusedInputEvent, InteractionDomains, KeyboardAuthorityMode, Modifiers, PointerButtonsState, PointerDevice, PointerEvent, PointerId, PointerType,
            WindowId,
        },
        event_router::EventRouter,
        icons::builtin_registry,
        math::Point,
        paint::Color,
        rect_authority::UpdateAuthorityGuard,
        scene::SceneNode,
        theme::Theme,
        widget_tree::WidgetTree,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::tabular_view::{
        column::Column,
        data_adapter::{
            AppliedSortSnapshot, BaselineOrderId, CellCapabilities, DataInvalidationEvent, Extent, OrderRevision, SortCapability, SortExactness, SortKey,
            SortRequest, SortRequestOutcome, SortSpec, UniverseMode,
        },
    },
};
use std::time::Instant;

struct HeaderSource {
    rows:     Vec<RowId>,
    requests: Rc<Cell<usize>>,
}

#[test]
fn subject_row_projection_is_independent_silent_and_paint_only() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = HeaderFixture::new(1200.0, true);
        f.click_row();
        let focus = f.list().focused_row();
        let selection = f.list().selection_count();
        let callbacks = Rc::new(Cell::new(0));
        let seen = callbacks.clone();
        f.list_mut().set_focused_row_callback(move |_| seen.set(seen.get() + 1));
        let before = f.tree.get_rect(f.root).unwrap();
        assert!(f.list_mut().set_subject_row(Some(RowId::from_raw(2))));
        assert!(!f.list_mut().set_subject_row(Some(RowId::from_raw(2))));
        assert_eq!(f.list().focused_row(), focus);
        assert_eq!(f.list().selection_count(), selection);
        assert_eq!(callbacks.get(), 0);
        assert_eq!(f.tree.get_rect(f.root), Some(before));
        assert_eq!(f.list().core.borrow().context_row, None);
        let body = f.tree.find_by_id(f.list().core.borrow().body_widget_id.unwrap()).unwrap();
        f.tree.mark_paint_dirty(body);
        let frame = f.frames.frame_with_appearance(
            &mut f.tree,
            f.root,
            Constraints::tight(Size::new(f.width, 192.0)),
            &theme,
            &mut f.text,
            &builtin_registry(),
            &f.domains,
            WindowId::PRIMARY,
        );
        fn cues(nodes: &[SceneNode], ink: Color) -> usize {
            nodes
                .iter()
                .map(|node| match node {
                    SceneNode::Rect(rect) if rect.rect.width == 3.0 && rect.color == ink.into() => {
                        assert!(rect.z_index > 2, "the cue survives the row-state overlay");
                        usize::from(rect.rect.height > 0.0)
                    }
                    SceneNode::Clip(node) => cues(&node.children, ink),
                    SceneNode::Scroll(node) => cues(&node.children, ink),
                    SceneNode::Layer(node) => cues(&node.children, ink),
                    SceneNode::RetainedFragment(node) => cues(&node.children, ink),
                    _ => 0,
                })
                .sum()
        }
        assert_eq!(cues(&frame.scene_root, theme.colors.typography.secondary), 1);
        assert!(f.list_mut().set_subject_row(Some(RowId::from_raw(u64::MAX - 7))));
        f.tree.mark_paint_dirty(body);
        let frame = f.frames.frame_with_appearance(
            &mut f.tree,
            f.root,
            Constraints::tight(Size::new(f.width, 192.0)),
            &theme,
            &mut f.text,
            &builtin_registry(),
            &f.domains,
            WindowId::PRIMARY,
        );
        assert_eq!(cues(&frame.scene_root, theme.colors.typography.secondary), 0, "an absent identity cannot mark another row");
        assert!(f.list_mut().set_subject_row(None));
        assert!(!f.list_mut().set_subject_row(None));
        assert_eq!((f.list().focused_row(), f.list().selection_count(), callbacks.get()), (focus, selection, 0));
    }
}

#[test]
fn tabular_caption_alignment_list_titles_custom_cells_drag_and_clipping() {
    use super::super::cell_painter::{CellPainter, DefaultCellPainter};
    fn captions(nodes: &[SceneNode], out: &mut Vec<(String, Point, u32)>) {
        for node in nodes {
            match node {
                SceneNode::Text(n) => out.push((n.text.clone(), n.position, n.z_index)),
                SceneNode::RetainedFragment(n) => captions(&n.children, out),
                SceneNode::Clip(n) => captions(&n.children, out),
                SceneNode::Scroll(n) => captions(&n.children, out),
                SceneNode::Layer(n) => captions(&n.children, out),
                _ => {}
            }
        }
    }
    struct Painter(Rc<RefCell<Vec<f32>>>);
    impl CellPainter for Painter {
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
            self.0.borrow_mut().push(padding);
            DefaultCellPainter.paint_cell(cx, rect, row, column, value, shaped, selected, size, padding);
        }
    }
    for theme in [Theme::light(), Theme::dark()] {
        let mut f = HeaderFixture::new(1200.0, false);
        let seen = Rc::new(RefCell::new(Vec::new()));
        f.list_mut().set_cell_painter(Box::new(Painter(seen.clone())));
        for id in 1..=4 {
            f.list().core.borrow_mut().column_titles.insert(ColumnId::from_raw(id), format!("Title{id}"));
        }
        f.tree.mark_subtree_dirty(f.root);
        let draw = |f: &mut HeaderFixture| {
            f.frames.frame_with_appearance(
                &mut f.tree,
                f.root,
                Constraints::tight(Size::new(f.width, 192.0)),
                &theme,
                &mut f.text,
                &builtin_registry(),
                &f.domains,
                WindowId::PRIMARY,
            )
        };
        let frame = draw(&mut f);
        let padding = 8.0;
        let mut ink = Vec::new();
        captions(&frame.scene_root, &mut ink);
        for id in 1..=4 {
            let column = ColumnId::from_raw(id);
            let slot = f
                .list()
                .core
                .borrow()
                .cms
                .hts()
                .column_layout()
                .body_slots()
                .find(|s| s.column_id == column)
                .unwrap();
            let title = ink.iter().find(|(s, _, _)| s == &format!("Title{id}")).unwrap();
            let body = ink.iter().find(|(s, _, _)| s == &format!("Body {id}")).unwrap();
            assert_eq!(title.1.x, slot.x + padding);
            assert_eq!(body.1.x, title.1.x);
            let view = f.tree.node(f.root).unwrap().widget.as_any().downcast_ref::<ListView<HeaderSource>>().unwrap();
            let width = view.compute_auto_size_width(column, &mut f.text);
            let (run, _) = view.shape_header_title(&mut f.text, &format!("Title{id}"));
            assert!(width >= run.width + padding * 2.0);
        }
        assert!(!seen.borrow().is_empty());
        assert!(seen.borrow().iter().all(|p| *p == padding), "custom painter receives the actual editor lane");
        let slot = f.list().core.borrow().cms.hts().column_layout().body_slots().nth(1).unwrap();
        f.down(slot.x + 20.0);
        f.up(slot.x + 20.0);
        assert_eq!(f.requests.get(), 1, "ordinary sort activation is preserved");
        f.list_mut().drag_state = ColumnDragState::Active {
            column_id:        slot.column_id,
            start_global_x:   slot.x + 20.0,
            current_global_x: slot.x + 44.0,
            order_snapshot:   vec![],
        };
        f.tree.mark_paint_dirty(f.root);
        let dragged = draw(&mut f);
        let mut ghost = Vec::new();
        captions(&dragged.scene_root, &mut ghost);
        for caption in ["Title2", "Body 2"] {
            let (_, point, _) = ghost.iter().find(|(s, _, z)| s == caption && *z == DRAG_GHOST_TEXT_LAYER).unwrap();
            assert_eq!(point.x, slot.x + 24.0 + padding);
        }
        f.list_mut().set_column_combo_options(slot.column_id, vec![("Body 2".into(), "Body 2".into())]);
        assert!(
            f.list()
                .test_cell_uses_combo_box_drag_proxy(slot.column_id, &ValueState::Ready(CellValue::String("Body 2".into())))
        );
        f.tree.mark_paint_dirty(f.root);
        let choice_dragged = draw(&mut f);
        let mut choice_ghost = Vec::new();
        captions(&choice_dragged.scene_root, &mut choice_ghost);
        for caption in ["Title2", "Body 2"] {
            let (_, point, _) = choice_ghost.iter().find(|(s, _, z)| s == caption && *z == DRAG_GHOST_TEXT_LAYER).unwrap();
            assert_eq!(point.x, slot.x + 24.0 + padding, "the configured Choice proxy and plain ghost share one editor inset");
        }
        f.list_mut().drag_state = ColumnDragState::Idle;
        f.width = 136.0;
        f.tree.mark_layout_dirty(f.root);
        let narrow = draw(&mut f);
        let mut labels = Vec::new();
        let expected_band = 26.0;
        assert_eq!(f.tree.get_rect(f.scroll).unwrap().y, expected_band);
        assert_column_commands_exclude_settings(&narrow.scene_root, RectF::new(0.0, 0.0, 136.0, 192.0), 136.0, expected_band, &mut labels);
        let quiet = draw(&mut f);
        assert!(!quiet.scene_built && !quiet.needs_next_frame);
    }
}

impl DataSource for HeaderSource {
    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }
    fn extent(&self) -> Extent {
        Extent::Exact(self.rows.len())
    }
    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }
    fn read_cell(&self, _row: RowId, column: ColumnId) -> ValueState<CellValue> {
        ValueState::Ready(CellValue::String(format!("Body {}", column.raw())))
    }
    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        Vec::new()
    }
    fn sort_capability(&self, _key: &SortKey) -> SortCapability {
        SortCapability::exact()
    }
    fn applied_sort(&self) -> Option<AppliedSortSnapshot> {
        Some(AppliedSortSnapshot {
            spec:           SortSpec::baseline(BaselineOrderId::new("header.settings.test")),
            exactness:      SortExactness::Exact,
            order_revision: OrderRevision(1),
        })
    }
    fn request_sort(&mut self, request: SortRequest) -> SortRequestOutcome {
        self.requests.set(self.requests.get() + 1);
        SortRequestOutcome::Applied {
            request_id: request.request_id,
            snapshot:   self.applied_sort().unwrap(),
        }
    }
}

struct HeaderFixture {
    tree:     WidgetTree,
    root:     NodeId,
    scroll:   NodeId,
    frames:   RetainedSceneTestHarness,
    text:     FontManagerTextEngine,
    router:   EventRouter,
    domains:  InteractionDomains,
    bindings: BindingRegistry,
    width:    f32,
    requests: Rc<Cell<usize>>,
}

impl HeaderFixture {
    fn clear_rows_on_escape(&mut self) -> bool {
        let owner = self.tree.widget_id_for_node(self.root).unwrap();
        let tree = &mut self.tree as *mut WidgetTree;
        let mut cx = EventContext::new(owner, tree, 0, std::ptr::null_mut(), None, None, false, false, KeyboardAuthorityMode::Navigation);
        self.list_mut().clear_row_selection_on_escape(&mut cx)
    }

    fn key(&mut self, key_code: KeyCode) -> bool {
        let owner = self.tree.widget_id_for_node(self.root).unwrap();
        let tree = &mut self.tree as *mut WidgetTree;
        let mut cx = EventContext::new(owner, tree, 0, std::ptr::null_mut(), None, None, false, false, KeyboardAuthorityMode::Navigation);
        self.list_mut().handle_event(
            &mut cx,
            &Event::Key(KeyEvent {
                key_code,
                physical_key: crate::core::event::PhysicalKeyCode::Unknown,
                is_down: true,
                is_repeat: false,
                modifiers: Modifiers::default(),
                text: None,
            }),
            EventPhase::Target,
        )
    }

    fn click_row(&mut self) {
        let pos = Point::new(140.0, 40.0);
        self.route(FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 1,
        });
        self.route(FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
        });
    }

    fn new(width: f32, pinned: bool) -> Self {
        let requests = Rc::new(Cell::new(0));
        let mut list = ListView::new(HeaderSource {
            rows:     vec![RowId::from_raw(1), RowId::from_raw(2)],
            requests: requests.clone(),
        });
        for (index, width) in [90.0, 440.0, 300.0, 120.0].into_iter().enumerate() {
            let mut column = Column::with_id(ColumnId::from_raw(index as u64 + 1), width);
            if pinned && index == 0 {
                column.scroll_domain = ColumnScrollDomain::PinnedLeft;
            } else if pinned && index == 3 {
                column.scroll_domain = ColumnScrollDomain::PinnedRight;
            }
            list.add_column_raw(&format!("Long column {index} WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW"), column);
        }
        let horizontal = HorizontalScrollLink::new();
        let freeze = Rc::new(Cell::new(false));
        list.set_horizontal_scroll_link(horizontal.clone(), freeze.clone());
        let scroll_area = list
            .take_body_scroll_area()
            .enable_horizontal_scrollbar(true)
            .with_horizontal_scroll_link(horizontal)
            .with_horizontal_freeze(freeze);
        let body = list.create_body_widget();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(list), None, 0);
        let scroll = tree.add_child(root, Box::new(scroll_area), None, 0);
        let body = tree.add_child(scroll, Box::new(body), None, 0);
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
            scroll,
            frames: RetainedSceneTestHarness::new(),
            text: FontManagerTextEngine::new(),
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            bindings: BindingRegistry::new(),
            width,
            requests,
        };
        fixture.frame();
        fixture
    }

    fn list(&self) -> &ListView<HeaderSource> {
        self.tree.node(self.root).unwrap().widget.as_any().downcast_ref().unwrap()
    }
    fn list_mut(&mut self) -> &mut ListView<HeaderSource> {
        self.tree.node_mut(self.root).unwrap().widget.as_any_mut().downcast_mut().unwrap()
    }
    fn frame(&mut self) -> RetainedSceneTestFrame {
        self.frames.frame_with_appearance(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(self.width, 192.0)),
            &Theme::light(),
            &mut self.text,
            &builtin_registry(),
            &self.domains,
            WindowId::PRIMARY,
        )
    }
    fn scroll_to(&mut self, x: f32) -> RetainedSceneTestFrame {
        {
            let _update = UpdateAuthorityGuard::enter();
            self.tree
                .node_mut(self.scroll)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<ScrollArea>()
                .unwrap()
                .scroll_to(x, 0.0);
        }
        self.frame()
    }
    fn route(&mut self, event: FusedInputEvent) {
        self.router.route_input_event(
            &mut self.tree,
            event,
            Some(self.root),
            &mut self.text,
            Some(self.frames.animation_context()),
            self.domains.primary_state_mut(),
            &mut self.bindings,
        );
    }
    fn down(&mut self, x: f32) {
        self.route(FusedInputEvent::PointerDown {
            window_id:   WindowId::PRIMARY,
            time:        Instant::now(),
            pos:         Point::new(x, 12.0),
            device:      PointerDevice::Mouse,
            button:      PointerButton::Primary,
            click_count: 1,
        });
    }
    fn up(&mut self, x: f32) {
        self.route(FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            pos:       Point::new(x, 12.0),
            device:    PointerDevice::Mouse,
            button:    PointerButton::Primary,
        });
    }
    fn move_to(&mut self, x: f32, down: bool) {
        self.route(FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            pos:       Point::new(x, 12.0),
            delta:     (0.0, 0.0),
            device:    PointerDevice::Mouse,
            buttons:   PointerButtonsState {
                primary: down,
                ..PointerButtonsState::default()
            },
        });
    }
}

fn intersect(a: RectF, b: RectF) -> RectF {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    RectF::new(x, y, (a.right().min(b.right()) - x).max(0.0), (a.bottom().min(b.bottom()) - y).max(0.0))
}

// Inspect actual retained header commands and their complete clip ancestry.
fn assert_column_commands_exclude_settings<'a>(nodes: &'a [SceneNode], clip: RectF, width: f32, band_height: f32, texts: &mut Vec<&'a str>) {
    let header = RectF::new(0.0, 0.0, width, band_height);
    let column_right = width - 28.0;
    for node in nodes {
        let bounds = match node {
            SceneNode::RetainedFragment(fragment) => {
                assert_column_commands_exclude_settings(&fragment.children, clip, width, band_height, texts);
                continue;
            }
            SceneNode::Clip(child) => {
                assert_column_commands_exclude_settings(&child.children, intersect(clip, child.rect), width, band_height, texts);
                continue;
            }
            SceneNode::Layer(layer) => {
                assert_column_commands_exclude_settings(&layer.children, clip, width, band_height, texts);
                continue;
            }
            SceneNode::Text(text) if text.position.y < header.bottom() && (text.z_index == HEADER_TEXT_LAYER || text.z_index == DRAG_GHOST_TEXT_LAYER) => {
                if text.text == "Progress" {
                    let face = text.binding.as_ref().unwrap().face();
                    assert_eq!(ttf_parser::Face::parse(face.data(), 0).unwrap().weight().to_number(), 475);
                }
                texts.push(text.text.as_str());
                // Text ink may exceed its cell; the effective clip must still reserve settings.
                assert!(clip.width == 0.0 || clip.right() <= column_right, "header text {:?} can paint through settings: {clip:?}", text.text);
                continue;
            }
            SceneNode::Rect(rect)
                if rect.z_index == HEADER_INTERACTION_LAYER
                    || (rect.z_index == HEADER_SEPARATOR_LAYER && rect.rect.height >= band_height)
                    || (DRAG_GHOST_SHADOW_LAYER..=DRAG_GHOST_BORDER_LAYER).contains(&rect.z_index) =>
            {
                rect.rect
            }
            SceneNode::BorderRect(border) if border.z_index == DRAG_GHOST_BORDER_LAYER => border.rect,
            _ => continue,
        };
        let visible = intersect(intersect(bounds, clip), header);
        assert!(
            visible.width == 0.0 || visible.height == 0.0 || visible.right() <= column_right,
            "column adornment can paint through settings: bounds={bounds:?}, clip={clip:?}"
        );
    }
}

#[test]
fn listview_header_settings_excludes_column_ink_and_drag_chrome() {
    let mut narrow = HeaderFixture::new(136.0, false);
    let progress = ColumnId::from_raw(2);
    narrow.list().core.borrow_mut().column_titles.insert(progress, "Progress".into());
    narrow.tree.mark_paint_dirty(narrow.root);

    let theme = Theme::light();
    let title_width = shape_stock_data_caption(&mut narrow.text, "Progress", theme.data_view_title_style().as_ref())
        .unwrap()
        .width;
    for (offset, readable) in [(0.0, false), (60.0, true)] {
        let frame = narrow.scroll_to(offset);
        assert!(frame.scene_built);
        let rect = narrow.tree.get_absolute_paint_rect(narrow.root).unwrap();
        let viewport = narrow.list().header_columns_rect(rect);
        let (slot, scroll_x) = {
            let core = narrow.list().core.borrow();
            let slot = core
                .cms
                .hts()
                .column_layout()
                .scrollable_slots()
                .find(|slot| slot.column_id == progress)
                .unwrap();
            (slot, core.horizontal_scroll_link.as_ref().unwrap().get())
        };
        let cell_left = rect.x + slot.x - scroll_x;
        let title_left = cell_left + theme.geometry.text_field.padding_x;
        assert!(title_left < viewport.right(), "the viewport exposes part of the title");
        assert!(cell_left + slot.width > viewport.right(), "the slot is clipped in both cases");
        assert_eq!(title_left + title_width <= viewport.right(), readable);
        let mut texts = Vec::new();
        assert_column_commands_exclude_settings(&frame.scene_root, rect, narrow.width, DEFAULT_HEADER_HEIGHT, &mut texts);
        assert_eq!(texts.contains(&"Progress"), readable);
    }

    for width in [320.0, 640.0, 1120.0] {
        for pinned in [false, true] {
            let mut fixture = HeaderFixture::new(width, pinned);
            for offset in [0.0, 90.0, 236.0, 240.0] {
                fixture.scroll_to(offset);
                {
                    let mut core = fixture.list().core.borrow_mut();
                    core.active_resize_separator = Some(ColumnId::from_raw(2));
                    core.hovered_separator = Some(ColumnId::from_raw(3));
                }
                for dragged in [false, true] {
                    if dragged {
                        fixture.list_mut().drag_state = ColumnDragState::Active {
                            column_id:        ColumnId::from_raw(2),
                            start_global_x:   110.0,
                            current_global_x: width - 10.0,
                            order_snapshot:   vec![],
                        };
                    }
                    fixture.tree.mark_paint_dirty(fixture.root);
                    let frame = fixture.frame();
                    let mut texts = Vec::new();
                    assert_column_commands_exclude_settings(&frame.scene_root, RectF::new(0.0, 0.0, width, 192.0), width, DEFAULT_HEADER_HEIGHT, &mut texts);
                    assert!(!texts.is_empty(), "real title/sort text must be present");
                    fixture.list_mut().drag_state = ColumnDragState::Idle;
                }
            }
        }
    }
}

#[test]
fn listview_header_settings_owns_pointer_and_preserves_column_actions() {
    let mut fixture = HeaderFixture::new(320.0, false);
    // Place a real resizable separator inside the settings footprint.
    fixture.scroll_to(236.0);
    fixture.move_to(293.0, false);
    assert_eq!(fixture.list().core.borrow().hovered_separator, None);
    fixture.down(304.0);
    assert!(fixture.list().core.borrow().config_overlay_open);
    assert!(matches!(fixture.list().drag_state, ColumnDragState::Idle));
    assert!(matches!(fixture.list().resize_state, ResizeState::Idle));
    fixture.up(304.0);
    assert_eq!(fixture.requests.get(), 0);

    fixture.list_mut().core.borrow_mut().config_overlay_open = false;
    fixture.scroll_to(0.0);
    fixture.down(120.0);
    fixture.up(120.0);
    assert_eq!(fixture.requests.get(), 1, "ordinary title click still requests provider sort once");

    fixture.down(89.0);
    assert!(matches!(fixture.list().resize_state, ResizeState::Armed { .. }));
    fixture.move_to(109.0, true);
    assert!(matches!(fixture.list().resize_state, ResizeState::Dragging { .. }));
    fixture.up(109.0);
    fixture.frame();
    assert!(matches!(fixture.list().resize_state, ResizeState::Idle));
    assert_eq!(fixture.list().get_column_width(ColumnId::from_raw(1)), Some(110.0));

    fixture.down(140.0);
    fixture.move_to(310.0, true);
    assert!(matches!(fixture.list().drag_state, ColumnDragState::Active { .. }));
    let frame = fixture.frame();
    let mut texts = Vec::new();
    assert_column_commands_exclude_settings(&frame.scene_root, RectF::new(0.0, 0.0, 320.0, 192.0), 320.0, DEFAULT_HEADER_HEIGHT, &mut texts);
    fixture.up(310.0);
    assert!(matches!(fixture.list().drag_state, ColumnDragState::Idle));
    assert!(!fixture.list().core.borrow().config_overlay_open);
    assert_eq!(fixture.requests.get(), 1, "drag release over settings must not sort or activate settings");
}

#[test]
fn listview_header_settings_precedes_pin_modifier_and_autosize() {
    let mut fixture = HeaderFixture::new(320.0, false);
    let owner = fixture.tree.widget_id_for_node(fixture.root).unwrap();
    let tree = &mut fixture.tree as *mut WidgetTree;
    let mut cx = EventContext::new(owner, tree, 0, std::ptr::null_mut(), None, None, false, false, KeyboardAuthorityMode::Navigation);
    let mut modifiers = Modifiers::default();
    if cfg!(target_os = "macos") {
        modifiers.meta = true;
    } else {
        modifiers.ctrl = true;
    }
    let event = Event::Pointer(PointerEvent {
        id: PointerId::MOUSE,
        global_pos: (304.0, 12.0),
        local_pos: (304.0, 12.0),
        kind: PointerEventKind::Down,
        button: Some(PointerButton::Primary),
        modifiers,
        pointer_type: PointerType::Mouse,
    });
    assert!(fixture.list_mut().handle_event(&mut cx, &event, EventPhase::Target));
    assert!(fixture.list().core.borrow().config_overlay_open);
    assert!(
        fixture
            .list()
            .core
            .borrow()
            .column_model()
            .columns()
            .iter()
            .all(|column| column.scroll_domain == ColumnScrollDomain::Scrollable)
    );

    fixture.list_mut().core.borrow_mut().config_overlay_open = false;
    fixture.scroll_to(236.0);
    let rect = fixture.tree.get_absolute_paint_rect(fixture.root).unwrap();
    assert!(fixture.list().hit_test_separator_at(rect, (293.0, 80.0)).is_some(), "the same X remains a body separator");
    let before = fixture.list().get_column_width(ColumnId::from_raw(2));
    let double_click = Event::Pointer(PointerEvent {
        id:           PointerId::MOUSE,
        global_pos:   (293.0, 12.0),
        local_pos:    (293.0, 12.0),
        kind:         PointerEventKind::DoubleClick,
        button:       Some(PointerButton::Primary),
        modifiers:    Modifiers::default(),
        pointer_type: PointerType::Mouse,
    });
    assert!(!fixture.list_mut().handle_event(&mut cx, &double_click, EventPhase::Target));
    assert_eq!(fixture.list().get_column_width(ColumnId::from_raw(2)), before);
}

fn has_settings_border(nodes: &[SceneNode], expected: RectF) -> bool {
    nodes.iter().any(|node| match node {
        SceneNode::BorderRect(border) => border.z_index == HEADER_SEPARATOR_LAYER && border.rect == expected,
        SceneNode::RetainedFragment(fragment) => has_settings_border(&fragment.children, expected),
        SceneNode::Clip(clip) => has_settings_border(&clip.children, expected),
        SceneNode::Layer(layer) => has_settings_border(&layer.children, expected),
        _ => false,
    })
}

#[test]
fn listview_header_settings_visibility_tracks_header_not_column_hover() {
    let mut fixture = HeaderFixture::new(320.0, false);
    let rect = fixture.list().header_settings_rect(RectF::new(0.0, 0.0, 320.0, 192.0));
    assert!(!has_settings_border(&fixture.frame().scene_root, rect));
    fixture.move_to(120.0, false);
    assert!(has_settings_border(&fixture.frame().scene_root, rect));
    fixture.move_to(304.0, false);
    assert_eq!(fixture.list().header_hovered_column, None);
    assert!(has_settings_border(&fixture.frame().scene_root, rect));
    fixture.down(304.0);
    fixture.up(304.0);
    fixture.route(FusedInputEvent::PointerMove {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        pos:       Point::new(140.0, 80.0),
        delta:     (0.0, 68.0),
        device:    PointerDevice::Mouse,
        buttons:   PointerButtonsState::default(),
    });
    assert!(!fixture.list().header_pointer_present);
    assert!(has_settings_border(&fixture.frame().scene_root, rect));
    assert!(fixture.key(KeyCode::Escape));
    assert!(!fixture.list().core.borrow().config_overlay_open);
    assert!(!has_settings_border(&fixture.frame().scene_root, rect));

    // A non-hover pointer uses the same existing settings action while hidden.
    let owner = fixture.tree.widget_id_for_node(fixture.root).unwrap();
    let tree = &mut fixture.tree as *mut WidgetTree;
    let mut cx = EventContext::new(owner, tree, 0, std::ptr::null_mut(), None, None, false, false, KeyboardAuthorityMode::Navigation);
    assert!(fixture.list_mut().handle_event(
        &mut cx,
        &Event::Pointer(PointerEvent {
            id:           PointerId(9),
            global_pos:   (304.0, 12.0),
            local_pos:    (304.0, 12.0),
            kind:         PointerEventKind::Down,
            button:       Some(PointerButton::Primary),
            modifiers:    Modifiers::default(),
            pointer_type: PointerType::Touch,
        }),
        EventPhase::Target
    ));
    assert!(!fixture.list().header_pointer_present);
    assert!(has_settings_border(&fixture.frame().scene_root, rect));
}

#[test]
fn listview_escape_clears_row_state_and_notifies_after_borrow_then_reopens() {
    for focus_only in [false, true] {
        let mut fixture = HeaderFixture::new(320.0, false);
        fixture
            .list_mut()
            .set_intent_policy(if focus_only { TabularIntentPolicy::focus_only() } else { TabularIntentPolicy::single() });
        let observed = Rc::new(RefCell::new(Vec::new()));
        let output = observed.clone();
        let weak = Rc::downgrade(&fixture.list().core);
        fixture.list_mut().set_focused_row_callback(move |row| {
            assert_eq!(weak.upgrade().unwrap().borrow().focused_row(), row);
            output.borrow_mut().push(row);
        });
        fixture.click_row();
        assert_eq!(fixture.list().focused_row(), Some(RowId::from_raw(1)));
        assert_eq!(fixture.list().core.borrow().selection.is_selection_empty(), focus_only);
        assert!(!fixture.key(KeyCode::Escape), "raw Escape is not a second row owner");
        assert!(fixture.clear_rows_on_escape());
        assert!(fixture.list().core.borrow().selection.is_selection_empty());
        assert_eq!(fixture.list().focused_row(), None);
        assert_eq!(*observed.borrow(), vec![Some(RowId::from_raw(1)), None]);
        assert!(!fixture.clear_rows_on_escape());
        fixture.click_row();
        assert_eq!(fixture.list().focused_row(), Some(RowId::from_raw(1)));
        assert_eq!(observed.borrow().last(), Some(&Some(RowId::from_raw(1))));
    }
}
