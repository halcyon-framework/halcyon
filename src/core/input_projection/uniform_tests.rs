use super::*;
use crate::{
    core::{
        app::{RetainedSceneTestHarness, post_layout_populate_input_projections},
        event::{FusedInputEvent, InteractionDomains, KeyCode, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, WindowId},
        event_router::EventRouter,
        layout::{Constraints, LayoutResult},
        math::{Point, Size},
        theme::Theme,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetTree},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    utils::id::WidgetInternalId,
};
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
};

fn order(count: usize) -> LogicalItemOrder {
    LogicalItemOrder::new((0..count).map(|index| LogicalItemId::new((1_u64 << 56) + index as u64 * 97 + 7))).unwrap()
}

fn signature(entry: InputProjectionEntry) -> (LogicalItemId, usize, RectF, Option<TreeWidgetId>) {
    (entry.logical_id, entry.logical_index, entry.content_bounds, entry.realized_widget)
}

#[test]
fn uniform_projection_complete_queries_edges_validation_and_frozen_order() {
    let order = order(64);
    let snapshot = UniformProjection::new(order.clone(), RectF::new(5.25, 3.5, 120.5, 24.5)).unwrap();
    assert!(std::ptr::eq(order.ids(), snapshot.order().ids()), "geometry shares the checked order and reverse index");
    assert!(matches!(LogicalItemOrder::new([LogicalItemId(9), LogicalItemId(9)]), Err(UniformProjectionError::DuplicateIdentity)));
    for bad in [
        RectF::new(0.0, 0.0, -1.0, 24.0),
        RectF::new(0.0, 0.0, 50.0, 0.0),
        RectF::new(f32::MAX, 0.0, f32::MAX, 24.0),
        RectF::new(0.0, 0.0, 50.0, f32::MAX),
    ] {
        assert!(matches!(UniformProjection::new(order.clone(), bad), Err(UniformProjectionError::InvalidGeometry)));
    }

    let mut projection = InputProjection::new();
    let mut ordinary = InputProjection::new();
    for index in 0..order.len() {
        let mut entry = snapshot.entry(index).unwrap();
        if index == 3 {
            entry.realized_widget = Some(TreeWidgetId(80));
        }
        ordinary.add_entry(entry.clone());
        if (2..5).contains(&index) {
            projection.add_entry(entry);
        }
    }
    projection.set_logical_coverage(64, Some(snapshot.clone()));
    projection.set_scroll_offset(6.5, 23.75);
    ordinary.set_scroll_offset(6.5, 23.75);
    assert_eq!(projection.entries().len(), 3);
    assert_eq!(projection.logical_item_count(), 64);
    assert_eq!(projection.last_logical_index(), Some(63));
    let absent = order.id_at(31).unwrap();
    assert!(projection.find_by_id(absent).is_none());
    assert!(projection.find_by_index(31).is_none());
    assert_eq!(signature(projection.logical_entry_by_id(absent).unwrap()), signature(ordinary.logical_entry_by_id(absent).unwrap()));
    assert_eq!(projection.logical_entry_by_index(3).unwrap().realized_widget, Some(TreeWidgetId(80)));
    assert_eq!(projection.logical_entry_by_index(31).unwrap().realized_widget, None);
    let bounds = snapshot.bounds(31).unwrap();
    for x in [bounds.x, bounds.right(), bounds.x - 0.25, bounds.right() + 0.25] {
        for y in [bounds.y - 0.25, bounds.y, bounds.y + 0.25, bounds.bottom(), bounds.bottom() + 0.25] {
            assert_eq!(projection.logical_hit_test(x - 6.5, y - 23.75).map(signature), ordinary.logical_hit_test(x - 6.5, y - 23.75).map(signature));
        }
    }
    assert_eq!(projection.logical_hit_test_content(bounds.x, bounds.y).unwrap().logical_index, 31, "the later row wins a shared inclusive edge");

    let old = projection.clone();
    let changed = LogicalItemOrder::new(order.ids().iter().rev().copied()).unwrap();
    projection.clear();
    projection.set_logical_coverage(64, Some(UniformProjection::new(changed, RectF::new(0.0, 0.0, 80.0, 20.0)).unwrap()));
    assert_eq!(old.logical_entry_by_id(absent).unwrap().logical_index, 31);
    assert_eq!(projection.logical_entry_by_id(absent).unwrap().logical_index, 32);
    assert_eq!(old.logical_entry_by_index(31).unwrap().content_bounds, bounds);
    let mut manual = old.clone();
    manual.add_entry(InputProjectionEntry {
        logical_id:      LogicalItemId(9000),
        content_bounds:  bounds,
        realized_widget: None,
        logical_index:   900,
    });
    assert_eq!(manual.logical_item_count(), 4);
    assert!(manual.logical_entry_by_id(absent).is_none(), "manual insertion retires uniform coverage");
    assert_eq!(manual.last_logical_index(), Some(900));
    manual.clear();
    assert_eq!(manual.logical_item_count(), 0);
    assert!(manual.logical_entry_by_id(absent).is_none());
    assert!(manual.logical_hit_test_content(bounds.x, bounds.y).is_none());

    let mut sparse = InputProjection::new();
    for (id, index) in [(7, 12), (7, 40)] {
        sparse.add_entry(InputProjectionEntry {
            logical_id:      LogicalItemId(id),
            content_bounds:  bounds,
            realized_widget: None,
            logical_index:   index,
        });
    }
    assert_eq!(sparse.logical_entry_by_id(LogicalItemId(7)).unwrap().logical_index, 12);
    assert_eq!(sparse.logical_hit_test_content(bounds.x, bounds.y).unwrap().logical_index, 40);
    assert_eq!(sparse.last_logical_index(), Some(40));
    assert!(sparse.logical_entry_by_index(0).is_none());
}

#[derive(Default)]
struct Reads {
    bounds: Cell<usize>,
    ids:    Cell<usize>,
    ranges: Cell<usize>,
    hints:  RefCell<Vec<usize>>,
}

impl Reads {
    fn reset(&self) {
        self.bounds.set(0);
        self.ids.set(0);
        self.ranges.set(0);
        self.hints.borrow_mut().clear();
    }
}

struct Provider {
    id:       WidgetInternalId,
    geometry: UniformProjection,
    range:    Range<usize>,
    offered:  bool,
    reads:    Rc<Reads>,
    actions:  Rc<RefCell<Vec<(LogicalItemId, usize, ProjectedAction)>>>,
}

impl WidgetDowncast for Provider {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Provider {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn focusable(&self) -> bool {
        true
    }
    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::new(230.0, 120.0)))
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
    fn as_input_projection_provider(&self) -> Option<&dyn InputProjectionProvider> {
        Some(self)
    }
    fn handle_projected_action(&mut self, _: &mut EventContext, id: LogicalItemId, index: usize, action: ProjectedAction) -> bool {
        if self.geometry.order().id_at(index) != Some(id) {
            return false;
        }
        self.actions.borrow_mut().push((id, index, action));
        true
    }
}

impl InputProjectionProvider for Provider {
    fn logical_item_count(&self) -> usize {
        self.geometry.order().len()
    }
    fn uniform_projection(&self) -> Option<UniformProjection> {
        self.offered.then(|| self.geometry.clone())
    }
    fn logical_item_bounds(&self, index: usize) -> Option<RectF> {
        self.reads.bounds.set(self.reads.bounds.get() + 1);
        self.geometry.bounds(index)
    }
    fn logical_item_id(&self, index: usize) -> Option<LogicalItemId> {
        self.reads.ids.set(self.reads.ids.get() + 1);
        self.geometry.order().id_at(index)
    }
    fn realized_widget_for_item(&self, index: usize) -> Option<TreeWidgetId> {
        self.reads.hints.borrow_mut().push(index);
        None
    }
    fn realized_range(&self) -> Range<usize> {
        self.reads.ranges.set(self.reads.ranges.get() + 1);
        self.range.clone()
    }
    fn content_width(&self) -> f32 {
        230.0
    }
}

#[test]
fn uniform_projection_population_is_window_bounded_without_truncating_the_order() {
    for total in [10, 1000, 10000] {
        for offered in [false, true] {
            for range in [2..6, 4..4] {
                let reads = Rc::new(Reads::default());
                let geometry = UniformProjection::new(order(total), RectF::new(0.0, 0.0, 230.0, 24.0)).unwrap();
                let mut tree = WidgetTree::new();
                let root = tree.create_root(
                    Box::new(Provider {
                        id: WidgetInternalId::new(),
                        geometry: geometry.clone(),
                        range: range.clone(),
                        offered,
                        reads: reads.clone(),
                        actions: Rc::default(),
                    }),
                    None,
                    0,
                );
                let mut harness = RetainedSceneTestHarness::new();
                harness.frame(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(230.0, 120.0)),
                    &Theme::dark(),
                    &mut FontManagerTextEngine::new(),
                    &crate::core::icons::builtin_registry(),
                );
                reads.reset();
                post_layout_populate_input_projections(&mut tree);
                let projection = tree.get_input_projection(root).unwrap();
                assert_eq!(reads.ranges.get(), 1);
                assert_eq!(&*reads.hints.borrow(), &range.clone().collect::<Vec<_>>());
                assert_eq!(projection.logical_item_count(), total);
                if offered {
                    assert!(std::ptr::eq(projection.uniform.as_ref().unwrap().order().ids(), geometry.order().ids()));
                    assert_eq!(projection.entries().iter().map(|entry| entry.logical_index).collect::<Vec<_>>(), range.clone().collect::<Vec<_>>());
                    assert_eq!(reads.bounds.get(), 0);
                    assert_eq!(reads.ids.get(), 0);
                } else {
                    assert_eq!(projection.entries().len(), total);
                    assert_eq!(reads.bounds.get(), total + 1);
                    assert_eq!(reads.ids.get(), total);
                }
                let outside = projection.logical_entry_by_index(total - 1).unwrap();
                assert_eq!(outside.logical_id, geometry.order().id_at(total - 1).unwrap());
                assert!(outside.realized_widget.is_none());
                let hit = tree.hit_test_projected(20.0, 35.5).unwrap();
                assert_eq!(hit.logical_item_id, geometry.order().id_at(1));
                assert_eq!(reads.ranges.get(), 1, "input cannot call the provider");
                assert_eq!(&*reads.hints.borrow(), &range.clone().collect::<Vec<_>>());
            }
        }
    }
}

#[test]
fn uniform_projection_projected_keyboard_reaches_unmaterialized_destinations() {
    let geometry = UniformProjection::new(order(1000), RectF::new(0.0, 0.0, 230.0, 24.0)).unwrap();
    let actions = Rc::new(RefCell::new(Vec::new()));
    let reads = Rc::new(Reads::default());
    let mut tree = WidgetTree::new();
    let root = tree.create_root(
        Box::new(Provider {
            id:       WidgetInternalId::new(),
            geometry: geometry.clone(),
            range:    2..5,
            offered:  true,
            reads:    reads.clone(),
            actions:  actions.clone(),
        }),
        None,
        0,
    );
    let mut harness = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new();
    let mut domains = InteractionDomains::new();
    let mut router = EventRouter::new();
    let mut bindings = BindingRegistry::new();
    harness.frame_with_appearance(
        &mut tree,
        root,
        Constraints::tight(Size::new(230.0, 120.0)),
        &Theme::dark(),
        &mut text,
        &crate::core::icons::builtin_registry(),
        &domains,
        WindowId::PRIMARY,
    );
    for down in [true, false] {
        let event = if down {
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        web_time::Instant::now(),
                pos:         Point::new(20.0, 35.5),
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            }
        } else {
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       Point::new(20.0, 35.5),
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
            }
        };
        router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
    }
    assert_eq!(actions.borrow().last().unwrap().0, geometry.order().id_at(1).unwrap());
    let population_reads = (reads.bounds.get(), reads.ids.get(), reads.ranges.get(), reads.hints.borrow().clone());
    for (key, destination) in [
        (KeyCode::End, 999),
        (KeyCode::PageUp, 989),
        (KeyCode::Home, 0),
        (KeyCode::PageDown, 10),
        (KeyCode::Enter, 10),
    ] {
        let before = actions.borrow().len();
        router.route_input_event(
            &mut tree,
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         web_time::Instant::now(),
                key_code:     key,
                physical_key: PhysicalKeyCode::Unknown,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            },
            Some(root),
            &mut text,
            None,
            domains.primary_state_mut(),
            &mut bindings,
        );
        let events = actions.borrow();
        assert_eq!(events.len(), before + 1);
        let actual = events.last().unwrap();
        assert_eq!(actual.0, geometry.order().id_at(destination).unwrap());
        assert_eq!(actual.1, destination);
        assert_eq!(actual.2, if key == KeyCode::Enter { ProjectedAction::Activate } else { ProjectedAction::Focus });
    }
    assert_eq!((reads.bounds.get(), reads.ids.get(), reads.ranges.get(), reads.hints.borrow().clone()), population_reads);
    assert_eq!(tree.get_input_projection(root).unwrap().entries().len(), 3);
}
