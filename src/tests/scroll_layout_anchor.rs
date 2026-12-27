use crate::{
    core::{
        app::{layout_tree, post_layout_resolve_scroll_anchors, test_begin_frame_layout_tracking},
        event::ScrollAlign,
        layout::{Alignment, Constraints, FlexParams, LayoutResult},
        math::{RectF, Size},
        ordered_selection::SelectionMode,
        rect_authority::LayoutAuthorityGuard,
        theme::Theme,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetTree},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    utils::id::WidgetInternalId,
    widgets::{
        flex::Flex,
        list::List,
        scroll_area::{LayoutScrollAnchorIntent, ScrollArea},
    },
};

struct AnchorTestWidget {
    id:                 WidgetInternalId,
    logical_height:     f32,
    requested_scroll_y: Option<f32>,
}

impl AnchorTestWidget {
    fn new() -> Self {
        Self {
            id:                 WidgetInternalId::new(),
            logical_height:     0.0,
            requested_scroll_y: None,
        }
    }
}

impl WidgetDowncast for AnchorTestWidget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for AnchorTestWidget {
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let size = constraints.constrain(Size::zero());
        LayoutResult::new(size, Size::new(size.width, size.height.max(self.logical_height)))
    }

    fn take_requested_scroll_y(&mut self) -> Option<f32> {
        self.requested_scroll_y.take()
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}

fn build_tree(content_height: f32, scroll_y: f32, region_y: f32, region_height: f32) -> (WidgetTree, NodeId, NodeId, NodeId) {
    let mut tree = WidgetTree::new();
    let scroll_id = tree.create_root(Box::new(ScrollArea::new(NodeId(1))), None, 0);
    let region_id = tree.add_child(scroll_id, Box::new(AnchorTestWidget::new()), None, 0);
    let anchor_id = tree.add_child(region_id, Box::new(AnchorTestWidget::new()), None, 0);

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(scroll_id, RectF::new(0.0, 0.0, 300.0, 200.0));
        tree.set_rect(region_id, RectF::new(0.0, region_y, 300.0, region_height));
        tree.set_rect(anchor_id, RectF::new(0.0, 0.0, 300.0, 24.0));
    }

    let scroll = tree.node_mut(scroll_id).unwrap().widget.as_any_mut().downcast_mut::<ScrollArea>().unwrap();
    scroll.test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, content_height));
    scroll.jump_to_y(scroll_y);

    (tree, scroll_id, region_id, anchor_id)
}

fn scroll(tree: &WidgetTree, scroll_id: NodeId) -> &ScrollArea {
    tree.node(scroll_id).unwrap().widget.as_any().downcast_ref::<ScrollArea>().unwrap()
}

fn scroll_mut(tree: &mut WidgetTree, scroll_id: NodeId) -> &mut ScrollArea {
    tree.node_mut(scroll_id).unwrap().widget.as_any_mut().downcast_mut::<ScrollArea>().unwrap()
}

fn mount_scroll_content(content: Box<dyn Widget>) -> (WidgetTree, NodeId, NodeId) {
    let mut tree = WidgetTree::new();
    let scroll_id = tree.create_root(Box::new(ScrollArea::new_unwired()), None, 0);
    let content_id = tree.add_child(scroll_id, content, None, 0);
    scroll_mut(&mut tree, scroll_id).wire_content(content_id);
    (tree, scroll_id, content_id)
}

fn layout_scroll_fixture(tree: &mut WidgetTree, root: NodeId, size: Size) {
    test_begin_frame_layout_tracking();
    let _authority = LayoutAuthorityGuard::enter();
    layout_tree(tree, root, Constraints::tight(size), &Theme::default(), &mut FontManagerTextEngine::new(), None);
}

#[test]
fn root_layout_seals_scroll_area_before_paint_and_relayout() {
    use crate::core::{app::RetainedSceneTestHarness, icon::IconRegistry};

    let (mut tree, root, content) = mount_scroll_content(Box::new(AnchorTestWidget::new()));
    let content_identity = tree.node(content).unwrap().id();
    let owner = scroll(&tree, root);
    let wiring = owner.deferred_wiring().unwrap();
    assert!(wiring.is_fully_wired());
    assert!(!wiring.is_sealed());
    assert_eq!(owner.content(), content);

    let mut harness = RetainedSceneTestHarness::new();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    for size in [Size::new(240.0, 80.0), Size::new(220.0, 100.0)] {
        let frame = harness.frame(&mut tree, root, Constraints::tight(size), &theme, &mut text_engine, &icons);
        assert!(frame.scene_built);
        let owner = scroll(&tree, root);
        assert!(owner.deferred_wiring().unwrap().is_sealed());
        assert_eq!(owner.content(), content);
        assert_eq!(tree.node(content).unwrap().id(), content_identity);
        assert_eq!(tree.get_rect(root), Some(RectF::new(0.0, 0.0, size.width, size.height)));
    }
}

#[test]
#[should_panic(expected = "Layout called before deferred wiring complete")]
fn root_layout_refuses_incomplete_scroll_wiring() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScrollArea::new_unwired()), None, 0);
    layout_scroll_fixture(&mut tree, root, Size::new(240.0, 80.0));
}

#[test]
fn post_layout_realize_guard_zero_nonresolver_applies_direct_request() {
    let mut content = AnchorTestWidget::new();
    content.logical_height = 120.0;
    content.requested_scroll_y = Some(42.0);
    let (mut tree, scroll_id, content_id) = mount_scroll_content(Box::new(content));
    layout_scroll_fixture(&mut tree, scroll_id, Size::zero());
    assert_eq!(tree.get_rect(scroll_id), Some(RectF::zero()));
    assert_eq!(tree.get_rect(content_id), Some(RectF::zero()));
    assert_eq!(scroll(&tree, scroll_id).content_extent_height(), 120.0);
    assert_eq!(scroll(&tree, scroll_id).target_scroll_y(), 0.0);
    post_layout_resolve_scroll_anchors(&mut tree);
    assert_eq!(scroll(&tree, scroll_id).target_scroll_y(), 42.0);

    // Applying the direct request clears anchor mode. A later dirty anchor
    // distinguishes a repeated pass from reapplying that consumed request.
    scroll_mut(&mut tree, scroll_id).set_anchor_at_viewport_y(1, 0.0);
    scroll_mut(&mut tree, scroll_id).mark_anchor_dirty();
    post_layout_resolve_scroll_anchors(&mut tree);
    assert_eq!(tree.get_rect(content_id), Some(RectF::zero()));
    assert_eq!(scroll(&tree, scroll_id).target_scroll_y(), 42.0);
    assert!(scroll(&tree, scroll_id).is_anchor_dirty());
}

#[test]
fn post_layout_realize_guard_realized_nonresolver_applies_direct_request() {
    let mut content = AnchorTestWidget::new();
    content.logical_height = 120.0;
    content.requested_scroll_y = Some(36.0);
    let (mut tree, scroll_id, content_id) = mount_scroll_content(Box::new(content));
    layout_scroll_fixture(&mut tree, scroll_id, Size::new(240.0, 80.0));
    assert_eq!(tree.get_rect(content_id), Some(RectF::new(0.0, 0.0, 240.0, 80.0)));

    post_layout_resolve_scroll_anchors(&mut tree);
    assert_eq!(scroll(&tree, scroll_id).target_scroll_y(), 36.0);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "INV-REALIZE-ORDER-1 VIOLATION")]
fn post_layout_realize_guard_rejects_unrealized_list() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(1);
    let (mut tree, _, content_id) = mount_scroll_content(Box::new(list));
    assert_eq!(tree.get_rect(content_id), Some(RectF::zero()));
    post_layout_resolve_scroll_anchors(&mut tree);
}

#[test]
fn post_layout_realize_guard_resolves_realized_list() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(10);
    list.set_item_height(20.0);
    let (mut tree, scroll_id, content_id) = mount_scroll_content(Box::new(list));
    layout_scroll_fixture(&mut tree, scroll_id, Size::new(240.0, 80.0));
    assert_eq!(tree.get_rect(content_id), Some(RectF::new(0.0, 0.0, 240.0, 80.0)));
    scroll_mut(&mut tree, scroll_id).set_anchor_at_viewport_y(4, 10.0);
    scroll_mut(&mut tree, scroll_id).mark_anchor_dirty();

    for _ in 0..2 {
        post_layout_resolve_scroll_anchors(&mut tree);
        assert_eq!(scroll(&tree, scroll_id).logical_offset().y, 70.0);
        assert!(!scroll(&tree, scroll_id).is_anchor_dirty());
    }
}

#[test]
fn retained_frame_resolves_anchor_after_projection_before_paint() {
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            icon::IconRegistry,
            input_projection::{InputProjectionProvider, LogicalItemId},
            math::Point,
            scroll_state::{AnchorId, AnchorResolver, ScrollAnchor},
        },
        utils::id::TreeWidgetId,
    };
    use std::cell::RefCell;

    const TARGET: u64 = 4;
    const CONTENT_HEIGHT: f32 = 200.0;

    #[derive(Debug, PartialEq)]
    enum Observation {
        Layout,
        Projection(RectF),
        Resolve(Option<RectF>),
        Paint,
    }

    struct Probe {
        id:           WidgetInternalId,
        target:       Option<RectF>,
        observations: RefCell<Vec<Observation>>,
    }

    impl WidgetDowncast for Probe {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for Probe {
        fn id(&self) -> WidgetInternalId {
            self.id
        }

        fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
            let size = constraints.constrain(Size::new(240.0, CONTENT_HEIGHT));
            let extent = Size::new(size.width, size.height.max(CONTENT_HEIGHT));
            self.target = Some(RectF::new(0.0, extent.height * 2.0 / 5.0, extent.width, 20.0));
            self.observations.get_mut().push(Observation::Layout);
            LayoutResult::new(size, extent)
        }

        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
            self.observations.borrow_mut().push(Observation::Paint);
        }

        fn as_input_projection_provider(&self) -> Option<&dyn InputProjectionProvider> {
            Some(self)
        }

        fn as_anchor_resolver(&self) -> Option<&dyn AnchorResolver> {
            Some(self)
        }
    }

    impl InputProjectionProvider for Probe {
        fn logical_item_count(&self) -> usize {
            1
        }

        fn logical_item_bounds(&self, index: usize) -> Option<RectF> {
            if index != 0 {
                return None;
            }
            let bounds = self.target?;
            self.observations.borrow_mut().push(Observation::Projection(bounds));
            Some(bounds)
        }

        fn logical_item_id(&self, index: usize) -> Option<LogicalItemId> {
            (index == 0).then_some(LogicalItemId::new(TARGET))
        }

        fn realized_widget_for_item(&self, _index: usize) -> Option<TreeWidgetId> {
            None
        }

        fn realized_range(&self) -> std::ops::Range<usize> {
            0..0
        }

        fn content_width(&self) -> f32 {
            self.target.map_or(0.0, |bounds| bounds.width)
        }
    }

    impl AnchorResolver for Probe {
        fn resolve_anchor(&self, anchor: &ScrollAnchor) -> Option<Point> {
            self.observations.borrow_mut().push(Observation::Resolve(self.target));
            let bounds = self.target.filter(|_| anchor.target_id == AnchorId::new(TARGET))?;
            Some(Point::new(bounds.x + anchor.target_offset.x, bounds.y + anchor.target_offset.y))
        }

        fn find_nearest_anchor(&self, _anchor: &ScrollAnchor) -> Option<ScrollAnchor> {
            None
        }
    }

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
    let scroll_id = tree.add_child(root, Box::new(ScrollArea::new_unwired()), None, 0);
    tree.set_flex(scroll_id, FlexParams::fixed(80.0));
    let content = Box::new(Probe {
        id:           WidgetInternalId::new(),
        target:       None,
        observations: RefCell::new(Vec::new()),
    });
    let content_id = tree.add_child(scroll_id, content, None, 0);
    {
        let owner = scroll_mut(&mut tree, scroll_id);
        owner.wire_content(content_id);
        owner.set_anchor_at_viewport_y(TARGET, 10.0);
        owner.mark_anchor_dirty();
        assert!(owner.is_anchor_dirty());
        assert_eq!(owner.logical_offset().y, 0.0);
        assert!(!owner.deferred_wiring().unwrap().is_sealed());
    }

    let frame = RetainedSceneTestHarness::new().frame(
        &mut tree,
        root,
        Constraints::tight(Size::new(240.0, 80.0)),
        &Theme::default(),
        &mut FontManagerTextEngine::new(),
        &IconRegistry::new(&[]),
    );
    assert!(frame.scene_built);
    let owner = scroll(&tree, scroll_id);
    assert!(owner.deferred_wiring().unwrap().is_sealed());
    assert_eq!(owner.content_extent_height(), CONTENT_HEIGHT);
    assert_eq!(owner.logical_offset().y, 70.0);
    assert!(!owner.is_anchor_dirty());

    let bounds = RectF::new(0.0, 80.0, tree.get_rect(content_id).unwrap().width, 20.0);
    let snapshot = tree.get_input_projection(content_id).expect("frame installed the input projection");
    assert_eq!(snapshot.entries().len(), 1);
    let entry = &snapshot.entries()[0];
    assert_eq!(entry.logical_id, LogicalItemId::new(TARGET));
    assert_eq!(entry.logical_index, 0);
    assert_eq!(entry.content_bounds, bounds);

    let probe = tree.node(content_id).unwrap().widget.as_any().downcast_ref::<Probe>().unwrap();
    let observations = probe.observations.borrow();
    let mut resolutions = observations.iter().enumerate().filter(|(_, step)| matches!(step, Observation::Resolve(_)));
    let (resolve_index, resolved) = resolutions.next().expect("frame resolved the dirty anchor");
    assert_eq!(*resolved, Observation::Resolve(Some(bounds)));
    assert!(resolutions.next().is_none(), "{observations:?}");

    let last_layout = observations
        .iter()
        .rposition(|step| *step == Observation::Layout)
        .expect("content was laid out");
    let first_paint = observations.iter().position(|step| *step == Observation::Paint).expect("content was painted");
    assert!(last_layout < resolve_index && resolve_index < first_paint, "{observations:?}");
    assert!(observations[last_layout + 1..resolve_index].contains(&Observation::Projection(bounds)), "{observations:?}");
}

#[test]
fn resolved_list_anchor_drives_scroll_without_external_invalidation() {
    use crate::core::{app::RetainedSceneTestHarness, icon::IconRegistry, rect_authority::UpdateAuthorityGuard};

    let mut list = List::new(SelectionMode::Single);
    list.set_item_height(20.0);
    list.set_item_count(10);
    let (mut tree, scroll_id, content_id) = mount_scroll_content(Box::new(list));
    scroll_mut(&mut tree, scroll_id).set_anchor_at_viewport_y(4, 10.0);

    let mut harness = RetainedSceneTestHarness::new();
    let constraints = Constraints::tight(Size::new(240.0, 80.0));
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    let frame = harness.frame(&mut tree, scroll_id, constraints, &theme, &mut text_engine, &icons);
    assert!(frame.scene_built);
    let owner = scroll(&tree, scroll_id);
    assert!(owner.has_anchor());
    assert!(!owner.is_anchor_dirty());
    assert_eq!(owner.logical_offset().y, 70.0);
    assert_eq!(
        (owner.scroll_container().unwrap().target_offset().1, owner.visual_scroll_y(), tree.any_scroll_needs_animation()),
        (70.0, 0.0, true),
        "resolved anchor at logical Y {}",
        owner.logical_offset().y
    );

    let mut saw_intermediate = false;
    for _ in 0..64 {
        if !tree.any_scroll_needs_animation() {
            break;
        }
        {
            let _authority = UpdateAuthorityGuard::enter();
            tree.update_scroll_animations(1.0 / 60.0);
        }
        harness.frame(&mut tree, scroll_id, constraints, &theme, &mut text_engine, &icons);

        let visual_y = scroll(&tree, scroll_id).visual_scroll_y();
        let list = tree.node(content_id).unwrap().widget.as_any().downcast_ref::<List>().unwrap();
        assert_eq!(list.scroll_y(), visual_y);
        saw_intermediate |= visual_y > 0.0 && visual_y < 70.0;
    }

    assert!(saw_intermediate);
    assert_eq!(scroll(&tree, scroll_id).visual_scroll_y(), 70.0);
    assert!(!tree.any_scroll_needs_animation());
}

#[test]
fn projected_hit_tracks_the_visible_list() {
    use crate::core::{
        app::RetainedSceneTestHarness,
        icon::IconRegistry,
        input_projection::{InputProjectionEntry, LogicalItemId},
        rect_authority::UpdateAuthorityGuard,
    };

    let mut list = List::new(SelectionMode::Single);
    list.set_item_height(20.0);
    list.set_item_count(10);
    let (mut tree, scroll_id, content_id) = mount_scroll_content(Box::new(list));
    scroll_mut(&mut tree, scroll_id).set_anchor_at_viewport_y(4, 10.0);

    let mut harness = RetainedSceneTestHarness::new();
    let constraints = Constraints::tight(Size::new(240.0, 80.0));
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    let advance = |tree: &mut WidgetTree| {
        let _authority = UpdateAuthorityGuard::enter();
        tree.update_scroll_animations(1.0 / 60.0);
    };
    assert!(harness.frame(&mut tree, scroll_id, constraints, &theme, &mut text_engine, &icons).scene_built);
    advance(&mut tree);
    assert!(harness.frame(&mut tree, scroll_id, constraints, &theme, &mut text_engine, &icons).scene_built);

    let node = tree.node(content_id).unwrap();
    let widget_id = node.id();
    let presented_y = node.widget.as_any().downcast_ref::<List>().unwrap().scroll_y();
    let owner = scroll(&tree, scroll_id);
    assert_eq!(presented_y, owner.visual_scroll_y());
    let target_y = owner.scroll_container().unwrap().target_offset().1;
    assert_eq!(target_y, 70.0);
    assert!(presented_y > 0.0 && target_y - presented_y > 20.0);

    let rect = tree.get_absolute_paint_rect(content_id).unwrap();
    // Sample just inside a row so the next ordinary Update can cross its edge.
    let view_y = ((presented_y + 32.0) / 20.0).floor() * 20.0 + 19.0 - presented_y;
    let (x, y) = (rect.x + 12.0, rect.y + view_y);
    let index_at = |offset_y: f32| ((view_y + offset_y) / 20.0).floor() as usize;
    let presented_index = index_at(presented_y);
    assert!(view_y > 0.0 && view_y < 80.0);
    assert_ne!(presented_index, index_at(target_y));

    let check_hit = |tree: &WidgetTree, offset_y: f32| {
        let content_y = view_y + offset_y;
        let index = index_at(offset_y);
        let bounds = RectF::new(0.0, index as f32 * 20.0, rect.width, 20.0);
        let ordinary = tree.hit_test(x, y).expect("ordinary hit on the List");
        assert_eq!(ordinary.widget_id, widget_id);
        assert!((ordinary.local_pos.0 - 12.0).abs() < 0.001);
        assert!((ordinary.local_pos.1 - content_y).abs() < 0.001);

        let projected = tree.hit_test_projected(x, y).expect("projected hit on a logical row");
        assert_eq!(projected.logical_index, Some(index), "visible List content Y {content_y}, projected item-local point {:?}", projected.local_pos);
        assert_eq!(projected.logical_item_id, Some(LogicalItemId::new(index as u64 + 1)));
        assert_eq!(projected.container_id, widget_id);
        assert_eq!(projected.item_bounds, bounds);
        assert!((projected.local_pos.0 - 12.0).abs() < 0.001);
        assert!((projected.local_pos.1 - (content_y - bounds.y)).abs() < 0.001);
    };
    check_hit(&tree, presented_y);

    let published = tree.get_input_projection(content_id).unwrap().clone();
    assert_eq!(published.viewport_bounds, rect);
    assert_eq!(published.scroll_offset, (0.0, presented_y));
    let entry = published.hit_test(12.0, view_y).expect("published projection contains the displayed row");
    assert_eq!(entry.logical_index, presented_index);
    assert_eq!(entry.logical_id, LogicalItemId::new(presented_index as u64 + 1));

    advance(&mut tree);
    let live_y = scroll(&tree, scroll_id).visual_scroll_y();
    assert!(live_y > presented_y && live_y < target_y);
    assert_ne!(index_at(live_y), presented_index);
    check_hit(&tree, live_y);

    scroll_mut(&mut tree, scroll_id).scroll_to_y(95.0);
    let owner = scroll(&tree, scroll_id);
    assert_eq!(owner.scroll_container().unwrap().target_offset().1, 95.0);
    assert_eq!(owner.visual_scroll_y(), live_y);
    assert_ne!(index_at(95.0), index_at(live_y));
    for _ in 0..2 {
        check_hit(&tree, live_y);
    }

    let installed = tree.get_input_projection(content_id).unwrap();
    assert_eq!(installed.viewport_bounds, published.viewport_bounds);
    assert_eq!(installed.scroll_offset, published.scroll_offset);
    let fields = |entry: &InputProjectionEntry| (entry.logical_id, entry.content_bounds, entry.realized_widget, entry.logical_index);
    assert!(installed.entries().iter().map(fields).eq(published.entries().iter().map(fields)));
    assert_eq!(installed.hit_test(12.0, view_y).unwrap().logical_index, presented_index);
}

#[test]
fn projected_hit_accounts_for_outer_scroll() {
    use crate::{
        core::{app::RetainedSceneTestHarness, icon::IconRegistry, input_projection::LogicalItemId, rect_authority::UpdateAuthorityGuard},
        widgets::container::Container,
    };

    let mut tree = WidgetTree::new();
    let outer_id = tree.create_root(Box::new(ScrollArea::new_unwired()), None, 0);
    // Give the column a finite layout so its inner scroll area receives a tight viewport.
    let outer_content = tree.add_child(outer_id, Box::new(Container::empty().with_height(260.0)), None, 0);
    scroll_mut(&mut tree, outer_id).wire_content(outer_content);
    let column_id = tree.add_child(outer_content, Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
    let spacer = tree.add_child(column_id, Box::new(AnchorTestWidget::new()), None, 0);
    tree.set_flex(spacer, FlexParams::fixed(60.0));
    let inner_id = tree.add_child(column_id, Box::new(ScrollArea::new_unwired()), None, 0);
    tree.set_flex(inner_id, FlexParams::fixed(80.0));
    let tail = tree.add_child(column_id, Box::new(AnchorTestWidget::new()), None, 0);
    tree.set_flex(tail, FlexParams::fixed(120.0));

    let mut list = List::new(SelectionMode::Single);
    list.set_item_height(20.0);
    list.set_item_count(10);
    let content_id = tree.add_child(inner_id, Box::new(list), None, 0);
    scroll_mut(&mut tree, inner_id).wire_content(content_id);

    let mut harness = RetainedSceneTestHarness::new();
    let constraints = Constraints::tight(Size::new(240.0, 100.0));
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    assert!(harness.frame(&mut tree, outer_id, constraints, &theme, &mut text_engine, &icons).scene_built);
    scroll_mut(&mut tree, outer_id).scroll_to_y(30.0);
    scroll_mut(&mut tree, inner_id).scroll_to_y(23.0);
    assert!(tree.any_scroll_needs_animation());
    for _ in 0..64 {
        if !tree.any_scroll_needs_animation() {
            break;
        }
        {
            let _authority = UpdateAuthorityGuard::enter();
            tree.update_scroll_animations(1.0 / 60.0);
        }
        assert!(harness.frame(&mut tree, outer_id, constraints, &theme, &mut text_engine, &icons).scene_built);
    }
    assert!(!tree.any_scroll_needs_animation());

    let outer_y = scroll(&tree, outer_id).visual_scroll_y();
    let inner_y = scroll(&tree, inner_id).visual_scroll_y();
    assert_eq!((outer_y, inner_y), (30.0, 23.0));
    let node = tree.node(content_id).unwrap();
    let list_y = node.widget.as_any().downcast_ref::<List>().unwrap().scroll_y();
    assert_eq!(list_y, inner_y);
    let rect = tree.get_absolute_paint_rect(content_id).unwrap();
    let (x, y) = (rect.x + 12.0, rect.y - outer_y + 19.0);
    let content_y = (y + outer_y - rect.y) + list_y;
    assert!(y > 0.0 && y < 100.0);
    let ordinary = tree.hit_test(x, y).expect("ordinary hit inside the nested List");
    assert_eq!(ordinary.widget_id, node.id());
    assert!((ordinary.local_pos.1 - content_y).abs() < 0.001);

    let installed = tree.get_input_projection(content_id).unwrap();
    assert_eq!(installed.viewport_bounds, rect);
    assert_eq!(installed.scroll_offset, (0.0, inner_y));
    let index = (content_y / 20.0).floor() as usize;
    assert_ne!(index, ((content_y - outer_y) / 20.0).floor() as usize);
    assert_eq!(installed.hit_test(12.0, 19.0).unwrap().logical_index, index);

    let projected = tree.hit_test_projected(x, y).expect("projected hit inside the nested List");
    assert_eq!(projected.logical_index, Some(index), "nested List content Y {content_y}, projected item-local point {:?}", projected.local_pos);
    assert_eq!(projected.logical_item_id, Some(LogicalItemId::new(index as u64 + 1)));
    assert_eq!(projected.container_id, node.id());
    assert_eq!(projected.item_bounds, RectF::new(0.0, index as f32 * 20.0, rect.width, 20.0));
    assert!((projected.local_pos.0 - 12.0).abs() < 0.001);
    assert!((projected.local_pos.1 - (content_y - projected.item_bounds.y)).abs() < 0.001);
}

#[test]
fn projected_hit_preserves_explicit_offset() {
    use crate::core::{
        app::RetainedSceneTestHarness,
        icon::IconRegistry,
        input_projection::{InputProjection, InputProjectionEntry, LogicalItemId},
        rect_authority::UpdateAuthorityGuard,
    };

    let mut list = List::new(SelectionMode::Single);
    list.set_item_height(20.0);
    list.set_item_count(10);
    let (mut tree, scroll_id, content_id) = mount_scroll_content(Box::new(list));
    scroll_mut(&mut tree, scroll_id).set_anchor_at_viewport_y(4, 10.0);
    let mut harness = RetainedSceneTestHarness::new();
    assert!(
        harness
            .frame(
                &mut tree,
                scroll_id,
                Constraints::tight(Size::new(240.0, 80.0)),
                &Theme::default(),
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
            )
            .scene_built
    );

    let widget_id = tree.node(content_id).unwrap().id();
    let rect = tree.get_absolute_paint_rect(content_id).unwrap();
    let (x, y) = (rect.x + 12.0, rect.y + 32.0);
    let mut projection = InputProjection::new();
    // Give the snapshot metadata a different origin from the tree's stored rect.
    projection.set_container(widget_id, RectF::new(rect.x + 5.0, rect.y + 9.0, rect.width, rect.height));
    projection.set_scroll_offset(5.0, 8.0);
    let later_bounds = RectF::new(10.0, 40.0, 30.0, 20.0);
    for (index, id, bounds) in [(1, 41, RectF::new(10.0, 20.0, 30.0, 20.0)), (2, 42, later_bounds)] {
        projection.add_entry(InputProjectionEntry {
            logical_id:      LogicalItemId::new(id),
            content_bounds:  bounds,
            realized_widget: None,
            logical_index:   index,
        });
    }
    tree.set_input_projection(content_id, projection);

    let check_hit = |tree: &WidgetTree| {
        let hit = tree.hit_test_projected(x, y).expect("hit on both entries' shared edge");
        assert_eq!(hit.logical_item_id, Some(LogicalItemId::new(42)));
        assert_eq!(hit.logical_index, Some(2));
        assert_eq!(hit.container_id, widget_id);
        assert_eq!(hit.item_bounds, later_bounds);
        assert_eq!(hit.local_pos, (7.0, 0.0));
    };
    check_hit(&tree);
    {
        let _authority = UpdateAuthorityGuard::enter();
        tree.update_scroll_animations(1.0 / 60.0);
    }
    let visual_y = scroll(&tree, scroll_id).visual_scroll_y();
    assert!(visual_y > 0.0 && (visual_y - 8.0).abs() > 0.001);
    let ordinary = tree.hit_test(x, y).expect("ordinary hit on the moving List");
    assert_eq!(ordinary.widget_id, widget_id);
    assert!((ordinary.local_pos.1 - (32.0 + visual_y)).abs() < 0.001);
    check_hit(&tree);
    let installed = tree.get_input_projection(content_id).unwrap();
    assert_eq!(installed.scroll_offset, (5.0, 8.0));
    assert_eq!(installed.hit_test(12.0, 32.0).unwrap().logical_id, LogicalItemId::new(42));
}

struct FixedFlexViewportProbe {
    id:             WidgetInternalId,
    natural_size:   Size,
    needs_viewport: bool,
    offers:         Vec<Constraints>,
}

impl FixedFlexViewportProbe {
    fn new(natural_size: Size) -> Self {
        Self {
            id: WidgetInternalId::new(),
            natural_size,
            needs_viewport: false,
            offers: Vec::new(),
        }
    }

    fn from_tree(tree: &WidgetTree, node: NodeId) -> &Self {
        tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
    }
}

impl WidgetDowncast for FixedFlexViewportProbe {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for FixedFlexViewportProbe {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        self.offers.push(constraints);
        let size = constraints.constrain(self.natural_size);
        let content = Size::new(size.width.max(self.natural_size.width), size.height.max(self.natural_size.height));
        LayoutResult::new(size, content)
    }

    fn needs_viewport_constraint(&self) -> bool {
        self.needs_viewport
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}
}

fn mount_fixed_flex_viewport(tree: &mut WidgetTree, column: NodeId, content: Box<dyn Widget>) -> (NodeId, NodeId, NodeId) {
    tree.add_child(column, Box::new(FixedFlexViewportProbe::new(Size::new(240.0, 60.0))), None, 0);
    let inner = tree.add_child(column, Box::new(ScrollArea::new_unwired()), None, 0);
    tree.set_flex(inner, FlexParams::fixed(80.0));
    let content = tree.add_child(inner, content, None, 0);
    scroll_mut(tree, inner).wire_content(content);
    let tail = tree.add_child(column, Box::new(FixedFlexViewportProbe::new(Size::new(240.0, 120.0))), None, 0);
    (inner, content, tail)
}

#[test]
fn fixed_flex_viewport_scrolls_inside_an_unbounded_column() {
    use crate::core::{app::RetainedSceneTestHarness, icon::IconRegistry, input_projection::LogicalItemId, rect_authority::UpdateAuthorityGuard};

    let (mut tree, outer, column) = mount_scroll_content(Box::new(Flex::column().with_align_items(Alignment::Stretch)));
    let mut list = List::new(SelectionMode::Single);
    list.set_item_height(20.0);
    list.set_item_count(10);
    let (inner, content, tail) = mount_fixed_flex_viewport(&mut tree, column, Box::new(list));

    let mut harness = RetainedSceneTestHarness::new();
    let constraints = Constraints::tight(Size::new(240.0, 100.0));
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    let mut frame = |tree: &mut WidgetTree| {
        assert!(harness.frame(tree, outer, constraints, &theme, &mut text_engine, &icons).scene_built);
    };
    frame(&mut tree);
    scroll_mut(&mut tree, outer).scroll_to_y(30.0);
    scroll_mut(&mut tree, inner).scroll_to_y(23.0);
    for _ in 0..64 {
        if !tree.any_scroll_needs_animation() {
            break;
        }
        {
            let _authority = UpdateAuthorityGuard::enter();
            tree.update_scroll_animations(1.0 / 60.0);
        }
        frame(&mut tree);
    }
    assert!(!tree.any_scroll_needs_animation());

    let outer_y = scroll(&tree, outer).visual_scroll_y();
    let inner_y = scroll(&tree, inner).visual_scroll_y();
    assert_eq!((outer_y, inner_y), (30.0, 23.0), "the inner allocation must finalize its own scroll range");
    let inner_rect = RectF::new(0.0, 60.0, 240.0, 80.0);
    assert_eq!(tree.get_rect(inner), Some(inner_rect));
    assert_eq!(scroll(&tree, inner).clip_bounds(), Some(RectF::new(0.0, 0.0, 240.0, 80.0)));
    let inherited_viewport = Some(RectF::new(0.0, 60.0, 240.0, 40.0));
    assert_eq!(tree.get_viewport(inner), inherited_viewport);
    assert_eq!(tree.get_viewport(content), inherited_viewport);
    assert_eq!(scroll(&tree, inner).content_extent_height(), 200.0);
    assert_eq!(scroll(&tree, outer).content_extent_height(), 260.0);
    assert_eq!(tree.get_rect(tail), Some(RectF::new(0.0, 140.0, 240.0, 120.0)));

    let list_node = tree.node(content).unwrap();
    let list_id = list_node.id();
    assert_eq!(list_node.widget.as_any().downcast_ref::<List>().unwrap().scroll_y(), inner_y);
    let (x, y) = (inner_rect.x + 12.0, inner_rect.y - outer_y + 19.0);
    let ordinary = tree.hit_test(x, y).expect("hit inside both scrollports");
    assert_eq!(ordinary.widget_id, list_id);
    assert!((ordinary.local_pos.1 - 42.0).abs() < 0.001);

    let installed = tree.get_input_projection(content).unwrap();
    assert_eq!(installed.viewport_bounds, inner_rect);
    assert_eq!(installed.scroll_offset, (0.0, 23.0));
    let projected = tree.hit_test_projected(x, y).expect("hit inside the visible List row");
    assert_eq!((projected.container_id, projected.logical_index, projected.logical_item_id), (list_id, Some(2), Some(LogicalItemId::new(3))));
    assert_eq!(projected.item_bounds, RectF::new(0.0, 40.0, 240.0, 20.0));
    assert!((projected.local_pos.0 - 12.0).abs() < 0.001);
    assert!((projected.local_pos.1 - 2.0).abs() < 0.001);

    tree.set_flex(inner, FlexParams::fixed(120.0));
    frame(&mut tree);
    let resized = RectF::new(0.0, 60.0, 240.0, 120.0);
    assert_eq!(tree.get_rect(inner), Some(resized));
    assert_eq!(scroll(&tree, inner).clip_bounds(), Some(RectF::new(0.0, 0.0, 240.0, 120.0)));
    assert_eq!(tree.get_viewport(content), inherited_viewport);
    let installed = tree.get_input_projection(content).unwrap();
    assert_eq!(installed.viewport_bounds, resized);
    assert_eq!(installed.scroll_offset, (0.0, 23.0));
    assert_eq!(scroll(&tree, inner).content_extent_height(), 200.0);
    assert_eq!(scroll(&tree, inner).visual_scroll_y(), 23.0);
    assert_eq!(scroll(&tree, inner).target_scroll_y(), 23.0);
    assert_eq!(scroll(&tree, outer).content_extent_height(), 300.0);
    scroll_mut(&mut tree, outer).scroll_to_y(1000.0);
    assert_eq!(scroll(&tree, outer).target_scroll_y(), 200.0);
}

#[test]
fn fixed_flex_viewport_confines_its_own_scroll_extent() {
    let extents = [Size::new(320.0, 200.0), Size::new(420.0, 340.0)].map(|private_extent| {
        let mut tree = WidgetTree::new();
        let column = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
        let (inner, _, tail) = mount_fixed_flex_viewport(&mut tree, column, Box::new(FixedFlexViewportProbe::new(private_extent)));
        layout_scroll_fixture(&mut tree, column, Size::new(240.0, 260.0));

        assert_eq!(tree.get_rect(inner), Some(RectF::new(0.0, 60.0, 240.0, 80.0)));
        assert_eq!(tree.get_content_size(inner), Some(private_extent));
        assert_eq!(scroll(&tree, inner).content_extent_height(), private_extent.height);
        scroll_mut(&mut tree, inner).scroll_to_y(1000.0);
        assert_eq!(scroll(&tree, inner).target_scroll_y(), private_extent.height - 80.0);
        let tail = tree.get_rect(tail).unwrap();
        assert_eq!(tail, RectF::new(0.0, 140.0, 240.0, 120.0));
        (tree.get_content_size(column).unwrap(), Size::new(tail.width, tail.y + tail.height))
    });
    let parent_extent = Size::new(240.0, 260.0);
    assert_eq!(extents, [(parent_extent, parent_extent); 2], "only the visible slots contribute to the column's extent");
}

#[test]
fn fixed_flex_viewport_allocates_both_axes_without_tightening_auto() {
    let row_measure = Constraints::loose(Size::new(f32::INFINITY, 40.0));
    let column_measure = Constraints::loose(Size::new(80.0, f32::INFINITY));
    let row_sizes = [Size::new(60.0, 40.0), Size::new(25.0, 40.0), Size::new(0.0, 40.0)];
    let column_sizes = [Size::new(80.0, 50.0), Size::new(80.0, 25.0), Size::new(80.0, 0.0)];
    let offers = [
        (Flex::row().with_align_items(Alignment::Center), row_measure, 60.0, row_sizes),
        (Flex::column().with_align_items(Alignment::Stretch), column_measure, 50.0, column_sizes),
    ]
    .map(|(flex, measurement, basis, natural)| {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(flex), None, 0);
        let fixed = tree.add_child(root, Box::new(FixedFlexViewportProbe::new(natural[0])), None, 0);
        tree.set_flex(fixed, FlexParams::fixed(basis));
        let automatic = tree.add_child(root, Box::new(FixedFlexViewportProbe::new(natural[1])), None, 0);
        let mut fill = FixedFlexViewportProbe::new(natural[2]);
        fill.needs_viewport = true;
        let fill = tree.add_child(root, Box::new(fill), None, 0);
        tree.set_flex(fill, FlexParams::new(1.0, 0.0, 0.0));

        test_begin_frame_layout_tracking();
        {
            let _authority = LayoutAuthorityGuard::enter();
            layout_tree(&mut tree, root, measurement, &Theme::default(), &mut FontManagerTextEngine::new(), None);
        }

        for (node, expected) in [fixed, automatic, fill].into_iter().zip(natural) {
            let rect = tree.get_rect(node).unwrap();
            assert_eq!(Size::new(rect.width, rect.height), expected);
        }
        for node in [automatic, fill] {
            assert_eq!(FixedFlexViewportProbe::from_tree(&tree, node).offers, [measurement]);
        }
        FixedFlexViewportProbe::from_tree(&tree, fixed).offers.clone()
    });
    assert_eq!(
        offers,
        [
            vec![row_measure, Constraints::tight(Size::new(60.0, 40.0))],
            vec![column_measure, Constraints::tight(Size::new(80.0, 50.0))],
        ],
        "matching measured dimensions still need the tight fixed allocation",
    );
}

#[test]
fn fixed_flex_viewport_preserves_ordinary_overflow() {
    let mut tree = WidgetTree::new();
    let column = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
    let large = tree.add_child(column, Box::new(FixedFlexViewportProbe::new(Size::new(320.0, 140.0))), None, 0);
    tree.set_flex(large, FlexParams::fixed(60.0));
    let sibling = tree.add_child(column, Box::new(FixedFlexViewportProbe::new(Size::new(240.0, 40.0))), None, 0);
    layout_scroll_fixture(&mut tree, column, Size::new(240.0, 100.0));

    assert_eq!(tree.get_rect(large), Some(RectF::new(0.0, 0.0, 240.0, 60.0)));
    assert_eq!(tree.get_content_size(large), Some(Size::new(320.0, 140.0)));
    assert_eq!(tree.get_rect(sibling), Some(RectF::new(0.0, 60.0, 240.0, 40.0)));
    assert_eq!(tree.get_content_size(column), Some(Size::new(320.0, 180.0)));
}

#[test]
#[should_panic(expected = "post-layout anchors: invalid ScrollArea content pair")]
fn post_layout_realize_guard_rejects_missing_wired_content() {
    let (mut tree, scroll_id, content_id) = mount_scroll_content(Box::new(AnchorTestWidget::new()));
    // Remove during construction. After the first layout SPEC-HAL-154 INV-SEAL-2 blocks removal at the owner.
    assert!(!scroll(&tree, scroll_id).deferred_wiring().unwrap().is_sealed());
    tree.remove_node(content_id);
    post_layout_resolve_scroll_anchors(&mut tree);
}

#[test]
#[should_panic(expected = "post-layout anchors: wired content is not a child of its ScrollArea")]
fn post_layout_realize_guard_rejects_reused_content_slot_under_another_parent() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(AnchorTestWidget::new()), None, 0);
    let scroll_id = tree.add_child(root, Box::new(ScrollArea::new_unwired()), None, 0);
    let content_id = tree.add_child(scroll_id, Box::new(AnchorTestWidget::new()), None, 0);
    scroll_mut(&mut tree, scroll_id).wire_content(content_id);
    tree.remove_node(content_id);
    let reused = tree.add_child(root, Box::new(AnchorTestWidget::new()), None, 0);
    assert_eq!(reused, content_id);
    layout_scroll_fixture(&mut tree, reused, Size::new(240.0, 80.0));
    post_layout_resolve_scroll_anchors(&mut tree);
}

fn mount_scroll_removal_fixture() -> (WidgetTree, NodeId, NodeId, NodeId) {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
    let branch = tree.add_child(root, Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
    tree.set_flex(branch, FlexParams::fixed(80.0));
    let scroll_id = tree.add_child(branch, Box::new(ScrollArea::new_unwired()), None, 0);
    tree.set_flex(scroll_id, FlexParams::fixed(80.0));
    let content_id = tree.add_child(scroll_id, Box::new(AnchorTestWidget::new()), None, 0);
    scroll_mut(&mut tree, scroll_id).wire_content(content_id);
    (tree, branch, scroll_id, content_id)
}

fn layout_and_seal_scroll_fixture(tree: &mut WidgetTree, scroll_id: NodeId) {
    let root = tree.root().unwrap();
    layout_scroll_fixture(tree, root, Size::new(240.0, 80.0));
    assert!(scroll(tree, scroll_id).deferred_wiring().unwrap().is_sealed());
}

#[test]
fn sealed_scroll_content_removal_refuses_before_mutation() {
    let (mut tree, _, scroll_id, content_id) = mount_scroll_removal_fixture();
    layout_and_seal_scroll_fixture(&mut tree, scroll_id);
    let owner = tree.node(content_id).unwrap().id();
    let mount = tree.concrete_mount(owner).unwrap();
    let scroll_owner = tree.node(scroll_id).unwrap().id();
    let scroll_mount = tree.concrete_mount(scroll_owner).unwrap();
    let generation = tree.structure_generation();
    let rect = Some(RectF::new(0.0, 0.0, 240.0, 80.0));
    assert_eq!(tree.get_rect(content_id), rect);

    for _ in 0..2 {
        let refusal = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            tree.remove_node(content_id);
        }))
        .expect_err("sealed wired content removal must fail");
        let diagnostic = format!("HAL-154: cannot remove wired content {content_id:?} of sealed ScrollArea {scroll_id:?}");
        assert_eq!(refusal.downcast_ref::<String>(), Some(&diagnostic));
        assert_eq!(tree.structure_generation(), generation);
        assert_eq!(tree.find_by_id(owner), Some(content_id));
        assert_eq!(tree.node(content_id).unwrap().id(), owner);
        assert_eq!(tree.node(content_id).unwrap().parent(), Some(scroll_id));
        assert_eq!(tree.concrete_mount(owner).as_ref(), Some(&mount));
        assert!(mount.is_live());
        assert_eq!(tree.concrete_mount(scroll_owner).as_ref(), Some(&scroll_mount));
        assert!(scroll_mount.is_live());
        assert_eq!(tree.children(scroll_id), vec![content_id]);
        assert_eq!(tree.get_rect(content_id), rect);
        assert_eq!(scroll(&tree, scroll_id).content(), content_id);
        assert_eq!(tree.scroll_anchor_nodes(), &[scroll_id]);
        assert!(tree.drain_pending_removals().is_empty());
        assert!(tree.drain_pending_node_removals().is_empty());
    }

    let sibling = tree.add_child(scroll_id, Box::new(AnchorTestWidget::new()), None, 0);
    assert_ne!(sibling, content_id);
    tree.remove_node(sibling);
    assert!(tree.node(sibling).is_none());
    assert_eq!(tree.children(scroll_id), vec![content_id]);
    assert_eq!(tree.concrete_mount(owner).as_ref(), Some(&mount));
}

#[test]
fn sealed_scroll_content_removal_allows_subtree_teardown() {
    for remove_ancestor in [false, true] {
        let (mut tree, branch, scroll_id, content_id) = mount_scroll_removal_fixture();
        layout_and_seal_scroll_fixture(&mut tree, scroll_id);
        let scroll_owner = tree.node(scroll_id).unwrap().id();
        let content_owner = tree.node(content_id).unwrap().id();
        let scroll_mount = tree.concrete_mount(scroll_owner).unwrap();
        let content_mount = tree.concrete_mount(content_owner).unwrap();

        tree.remove_node(if remove_ancestor { branch } else { scroll_id });

        assert_eq!(tree.node(branch).is_none(), remove_ancestor);
        assert!(tree.node(scroll_id).is_none());
        assert!(tree.node(content_id).is_none());
        assert!(tree.find_by_id(scroll_owner).is_none());
        assert!(tree.find_by_id(content_owner).is_none());
        assert!(!scroll_mount.is_live());
        assert!(!content_mount.is_live());
        assert!(tree.scroll_anchor_nodes().is_empty());
    }
}

#[test]
fn sealed_scroll_content_removal_allows_unsealed_and_empty_hosts() {
    let (mut tree, branch, scroll_id, content_id) = mount_scroll_removal_fixture();
    assert!(!scroll(&tree, scroll_id).deferred_wiring().unwrap().is_sealed());
    assert_eq!(scroll(&tree, scroll_id).content(), content_id);
    tree.remove_node(content_id);
    assert!(tree.node(content_id).is_none());
    assert!(tree.children(scroll_id).is_empty());
    tree.remove_node(scroll_id);

    let empty = tree.add_child(branch, Box::new(ScrollArea::empty()), None, 0);
    tree.set_flex(empty, FlexParams::fixed(80.0));
    let child = tree.add_child(empty, Box::new(AnchorTestWidget::new()), None, 0);
    layout_and_seal_scroll_fixture(&mut tree, empty);
    assert_eq!(scroll(&tree, empty).sealed_wired_content(), None);
    tree.remove_node(child);
    assert!(tree.node(child).is_none());
    assert!(tree.children(empty).is_empty());
    tree.remove_node(empty);
    assert!(tree.node(empty).is_none());
}

#[test]
fn sealed_scroll_content_replacement_keeps_logical_child_and_resolves_anchor() {
    let (mut tree, _, scroll_id, content_id) = mount_scroll_removal_fixture();
    layout_and_seal_scroll_fixture(&mut tree, scroll_id);
    let owner = tree.node(content_id).unwrap().id();
    let previous_mount = tree.concrete_mount(owner).unwrap();

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(10);
    list.set_item_height(20.0);
    tree.replace_widget_only(content_id, Box::new(list));

    assert_eq!(tree.find_by_id(owner), Some(content_id));
    assert_eq!(tree.node(content_id).unwrap().id(), owner);
    assert_eq!(tree.node(content_id).unwrap().parent(), Some(scroll_id));
    assert_eq!(scroll(&tree, scroll_id).content(), content_id);
    let current_mount = tree.concrete_mount(owner).unwrap();
    assert_ne!(previous_mount, current_mount);
    assert!(!previous_mount.is_live());
    assert!(current_mount.is_live());

    layout_and_seal_scroll_fixture(&mut tree, scroll_id);
    assert_eq!(tree.get_rect(content_id), Some(RectF::new(0.0, 0.0, 240.0, 80.0)));
    scroll_mut(&mut tree, scroll_id).set_anchor_at_viewport_y(4, 10.0);
    scroll_mut(&mut tree, scroll_id).mark_anchor_dirty();
    post_layout_resolve_scroll_anchors(&mut tree);
    assert_eq!(scroll(&tree, scroll_id).logical_offset().y, 70.0);
    assert!(!scroll(&tree, scroll_id).is_anchor_dirty());
}

#[test]
fn collapse_preserves_header_with_transient_tail_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);

    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 450.0));

    post_layout_resolve_scroll_anchors(&mut tree);

    let scroll = scroll(&tree, scroll_id);
    assert!((scroll.target_scroll_y() - 250.0).abs() < 0.01);
    assert!((scroll.test_tail_slack_y() - 150.0).abs() < 0.01);
    assert!((scroll.visual_scroll_y() - 400.0).abs() < 0.01);
    assert!((scroll.content_extent_height() - 450.0).abs() < 0.01);
}

#[test]
fn expand_minimally_reveals_region_without_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(450.0, 250.0, 300.0, 24.0);

    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::ExpandRevealRegion,));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 300.0, 300.0, 200.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 550.0));

    post_layout_resolve_scroll_anchors(&mut tree);

    let scroll = scroll(&tree, scroll_id);
    assert!((scroll.target_scroll_y() - 300.0).abs() < 0.01);
    assert!(scroll.test_tail_slack_y().abs() < 0.01);
    assert!((scroll.visual_scroll_y() - 300.0).abs() < 0.01);
}

#[test]
fn content_growth_absorbs_slack_without_moving_effective_offset() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 450.0));
    post_layout_resolve_scroll_anchors(&mut tree);

    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 550.0));
    assert!((scroll(&tree, scroll_id).target_scroll_y() - 350.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).test_tail_slack_y() - 50.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 400.0).abs() < 0.01);

    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 600.0));
    assert!((scroll(&tree, scroll_id).target_scroll_y() - 400.0).abs() < 0.01);
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 400.0).abs() < 0.01);
}

#[test]
fn committed_programmatic_scroll_retires_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 450.0));
    post_layout_resolve_scroll_anchors(&mut tree);

    scroll_mut(&mut tree, scroll_id).scroll_to_y(200.0);
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 250.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).target_scroll_y() - 200.0).abs() < 0.01);
}

#[test]
fn collapse_with_true_range_available_needs_no_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(1_000.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 850.0));
    post_layout_resolve_scroll_anchors(&mut tree);

    assert!((scroll(&tree, scroll_id).target_scroll_y() - 400.0).abs() < 0.01);
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
}

#[test]
fn oversized_expand_keeps_header_at_scrollport_top_without_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 24.0);
    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::ExpandRevealRegion,));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 500.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 900.0));
    post_layout_resolve_scroll_anchors(&mut tree);

    assert!((scroll(&tree, scroll_id).target_scroll_y() - 400.0).abs() < 0.01);
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
}

#[test]
fn slack_does_not_change_true_extent_or_max_scroll() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 450.0));
    post_layout_resolve_scroll_anchors(&mut tree);

    let scroll = scroll(&tree, scroll_id);
    assert!((scroll.content_extent_height() - 450.0).abs() < 0.01);
    assert!((scroll.test_max_scroll_y() - 250.0).abs() < 0.01);
    assert!((scroll.target_scroll_y() - 250.0).abs() < 0.01);
    assert!((scroll.visual_scroll_y() - 400.0).abs() < 0.01);
    assert!((Widget::scroll_offset(scroll).unwrap().1 - 400.0).abs() < 0.01);
}

#[test]
fn no_op_focus_reveal_preserves_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 450.0));
    post_layout_resolve_scroll_anchors(&mut tree);

    scroll_mut(&mut tree, scroll_id).resolve_reveal_rect(RectF::new(0.0, 410.0, 100.0, 20.0), ScrollAlign::Nearest);
    assert!((scroll(&tree, scroll_id).test_tail_slack_y() - 150.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 400.0).abs() < 0.01);
}

#[test]
fn viewport_resize_retires_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 450.0));
    post_layout_resolve_scroll_anchors(&mut tree);
    assert!(scroll(&tree, scroll_id).test_tail_slack_y() > 0.0);

    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(320.0, 200.0), Size::new(320.0, 200.0), Size::new(320.0, 450.0));
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 250.0).abs() < 0.01);
}

#[test]
fn top_prepend_and_trim_compensate_preserved_effective_offset_once() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 450.0));
    post_layout_resolve_scroll_anchors(&mut tree);

    scroll_mut(&mut tree, scroll_id).prepend_content_height(50.0);
    assert!((scroll(&tree, scroll_id).target_scroll_y() - 300.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).test_tail_slack_y() - 150.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 450.0).abs() < 0.01);

    scroll_mut(&mut tree, scroll_id).trim_content_top(30.0);
    assert!((scroll(&tree, scroll_id).target_scroll_y() - 270.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).test_tail_slack_y() - 150.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 420.0).abs() < 0.01);
}

#[test]
fn active_scroll_motion_rejects_transaction_without_mutation() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    scroll_mut(&mut tree, scroll_id).scroll_to_y(350.0);

    assert!(!tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));
    assert!(!scroll(&tree, scroll_id).test_has_pending_layout_anchor());
    assert!((scroll(&tree, scroll_id).target_scroll_y() - 350.0).abs() < 0.01);
}

#[test]
fn missing_anchor_cancels_pending_transaction_cleanly() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));
    tree.remove_node(anchor_id);

    post_layout_resolve_scroll_anchors(&mut tree);
    assert!(!scroll(&tree, scroll_id).test_has_pending_layout_anchor());
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
}

#[test]
fn layout_transaction_retires_ordinary_anchor_authority() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    scroll_mut(&mut tree, scroll_id).set_anchor_at_viewport_y(42, 10.0);
    assert!(scroll(&tree, scroll_id).test_has_ordinary_anchor());

    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));
    assert!(!scroll(&tree, scroll_id).test_has_ordinary_anchor());
    assert!(scroll(&tree, scroll_id).test_has_pending_layout_anchor());
}

#[test]
fn horizontal_overlay_occlusion_reduces_expand_reveal_height() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(450.0, 250.0, 300.0, 24.0);
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 188.0), Size::new(300.0, 450.0));
    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::ExpandRevealRegion,));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 300.0, 300.0, 180.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 188.0), Size::new(300.0, 550.0));
    post_layout_resolve_scroll_anchors(&mut tree);

    assert!((scroll(&tree, scroll_id).target_scroll_y() - 292.0).abs() < 0.01);
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
}

#[test]
fn resize_between_request_and_resolution_cancels_transaction() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));

    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(320.0, 200.0), Size::new(320.0, 200.0), Size::new(320.0, 450.0));
    post_layout_resolve_scroll_anchors(&mut tree);

    assert!(!scroll(&tree, scroll_id).test_has_pending_layout_anchor());
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
}

#[test]
fn nested_scroll_areas_mutate_only_nearest_owner() {
    let mut tree = WidgetTree::new();
    let outer_id = tree.create_root(Box::new(ScrollArea::new(NodeId(1))), None, 0);
    let outer_content = tree.add_child(outer_id, Box::new(AnchorTestWidget::new()), None, 0);
    let inner_id = tree.add_child(outer_content, Box::new(ScrollArea::new(NodeId(3))), None, 0);
    let region_id = tree.add_child(inner_id, Box::new(AnchorTestWidget::new()), None, 0);
    let anchor_id = tree.add_child(region_id, Box::new(AnchorTestWidget::new()), None, 0);

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(outer_id, RectF::new(0.0, 0.0, 300.0, 200.0));
        tree.set_rect(outer_content, RectF::new(0.0, 0.0, 300.0, 1_000.0));
        tree.set_rect(inner_id, RectF::new(0.0, 100.0, 300.0, 200.0));
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 200.0));
        tree.set_rect(anchor_id, RectF::new(0.0, 0.0, 300.0, 24.0));
    }

    scroll_mut(&mut tree, outer_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 1_000.0));
    scroll_mut(&mut tree, outer_id).jump_to_y(100.0);
    scroll_mut(&mut tree, inner_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 600.0));
    scroll_mut(&mut tree, inner_id).jump_to_y(400.0);

    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, inner_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 450.0));
    post_layout_resolve_scroll_anchors(&mut tree);

    assert!((scroll(&tree, outer_id).target_scroll_y() - 100.0).abs() < 0.01);
    assert!(scroll(&tree, outer_id).test_tail_slack_y().abs() < 0.01);
    assert!((scroll(&tree, inner_id).target_scroll_y() - 250.0).abs() < 0.01);
    assert!((scroll(&tree, inner_id).test_tail_slack_y() - 150.0).abs() < 0.01);
}

#[test]
fn content_owned_vertical_translation_consumes_effective_offset_once() {
    let mut tree = WidgetTree::new();
    let scroll_id = tree.create_root(Box::new(ScrollArea::new(NodeId(1)).with_content_owned_vertical_translation()), None, 0);
    let region_id = tree.add_child(scroll_id, Box::new(AnchorTestWidget::new()), None, 0);
    let anchor_id = tree.add_child(region_id, Box::new(AnchorTestWidget::new()), None, 0);
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(scroll_id, RectF::new(0.0, 0.0, 300.0, 200.0));
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 200.0));
        tree.set_rect(anchor_id, RectF::new(0.0, 0.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 600.0));
    scroll_mut(&mut tree, scroll_id).jump_to_y(400.0);
    assert!(tree.begin_layout_scroll_anchor(anchor_id, region_id, LayoutScrollAnchorIntent::CollapsePreserveHeader,));
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(Size::new(300.0, 200.0), Size::new(300.0, 200.0), Size::new(300.0, 450.0));
    post_layout_resolve_scroll_anchors(&mut tree);

    let scroll = scroll(&tree, scroll_id);
    assert!((scroll.visual_scroll_y() - 400.0).abs() < 0.01);
    assert!(Widget::scroll_offset(scroll).unwrap().1.abs() < 0.01);
}
