use crate::core::app::{
    ContinuousFramePacer, RetainedSceneTestHarness, current_layout_epoch, layout_tree,
    post_layout_sync_scroll_to_lists, test_begin_frame_layout_tracking,
};
use crate::core::icon::IconRegistry;
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::Color;
use crate::core::rect_authority::{LayoutAuthorityGuard, UpdateAuthorityGuard};
use crate::core::scene::SceneBuilder;
use crate::core::theme::Theme;
use crate::core::widget::{
    LayoutContext, PaintContext, ScrollSyncInvalidation, UpdateContext, Widget, WidgetDowncast,
};
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::renderer::batcher::test_flatten_counts;
use crate::utils::id::WidgetInternalId;
use crate::widgets::scroll_area::ScrollArea;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

struct LayoutProbe {
    id: WidgetInternalId,
    layouts: Rc<Cell<u32>>,
    paints: Rc<Cell<u32>>,
}

impl LayoutProbe {
    fn new(layouts: Rc<Cell<u32>>) -> Self {
        Self::with_counts(layouts, Rc::new(Cell::new(0)))
    }

    fn with_counts(layouts: Rc<Cell<u32>>, paints: Rc<Cell<u32>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            layouts,
            paints,
        }
    }
}

impl WidgetDowncast for LayoutProbe {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for LayoutProbe {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        self.layouts.set(self.layouts.get() + 1);
        for child_id in children {
            let child_size = cx.layout_child(*child_id, constraints);
            cx.set_child_rect(
                *child_id,
                RectF::new(0.0, 0.0, child_size.width, child_size.height),
            );
        }
        LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.paints.set(self.paints.get() + 1);
        cx.scene
            .push_rect(rect, Color::from_srgb(0.2, 0.4, 0.8, 1.0), 0, None);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}

struct ChannelProbe {
    id: WidgetInternalId,
    receiver: Receiver<u32>,
    applied: Rc<Cell<u32>>,
    updates: Rc<Cell<u32>>,
    layouts: Rc<Cell<u32>>,
    paints: Rc<Cell<u32>>,
}

impl WidgetDowncast for ChannelProbe {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ChannelProbe {
    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        self.updates.set(self.updates.get() + 1);
        let mut applied = 0;
        while self.receiver.try_recv().is_ok() {
            applied += 1;
        }
        if applied > 0 {
            self.applied.set(self.applied.get() + applied);
            cx.invalidate_paint();
        }
    }

    fn needs_update(&self) -> bool {
        true
    }

    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        self.layouts.set(self.layouts.get() + 1);
        LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.paints.set(self.paints.get() + 1);
        cx.scene
            .push_rect(rect, Color::from_srgb(0.1, 0.7, 0.3, 1.0), 0, None);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}

struct PaintOnlyScrollSyncProbe {
    id: WidgetInternalId,
    seen_scroll_y: Rc<Cell<f32>>,
}

impl PaintOnlyScrollSyncProbe {
    fn new(seen_scroll_y: Rc<Cell<f32>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            seen_scroll_y,
        }
    }
}

impl WidgetDowncast for PaintOnlyScrollSyncProbe {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for PaintOnlyScrollSyncProbe {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let size = Size::new(constraints.max_width, 600.0);
        LayoutResult::new(size, size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene
            .push_rect(rect, Color::from_srgb(0.7, 0.2, 0.2, 1.0), 0, None);
    }

    fn sync_scroll(&mut self, scroll_y: f32) -> bool {
        if (self.seen_scroll_y.get() - scroll_y).abs() < 0.001 {
            return false;
        }
        self.seen_scroll_y.set(scroll_y);
        true
    }

    fn scroll_sync_invalidation(&self) -> ScrollSyncInvalidation {
        ScrollSyncInvalidation::Paint
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}

struct LayoutScrollSyncProbe {
    id: WidgetInternalId,
    seen_scroll_y: Rc<Cell<f32>>,
    content_height: Rc<Cell<f32>>,
    skip_next_sync: Rc<Cell<bool>>,
}

impl LayoutScrollSyncProbe {
    fn new(
        seen_scroll_y: Rc<Cell<f32>>,
        content_height: Rc<Cell<f32>>,
        skip_next_sync: Rc<Cell<bool>>,
    ) -> Self {
        Self {
            id: WidgetInternalId::new(),
            seen_scroll_y,
            content_height,
            skip_next_sync,
        }
    }
}

impl WidgetDowncast for LayoutScrollSyncProbe {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for LayoutScrollSyncProbe {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        let width = constraints.max_width;
        let content_height = self.content_height.get();
        for child_id in children {
            let child_size = cx.layout_child(*child_id, Constraints::tight(Size::new(width, 24.0)));
            cx.set_child_rect(
                *child_id,
                RectF::new(0.0, 400.0, child_size.width, child_size.height),
            );
        }
        LayoutResult::new(
            Size::new(width, content_height),
            Size::new(width, content_height),
        )
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene
            .push_rect(rect, Color::from_srgb(0.3, 0.3, 0.8, 1.0), 0, None);
    }

    fn sync_scroll(&mut self, scroll_y: f32) -> bool {
        if self.skip_next_sync.get() {
            self.skip_next_sync.set(false);
            return false;
        }
        if (self.seen_scroll_y.get() - scroll_y).abs() < 0.001 {
            return false;
        }
        self.seen_scroll_y.set(scroll_y);
        true
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}

#[test]
fn clean_root_and_paint_only_invalidation_reuse_completed_layout_geometry() {
    let layouts = Rc::new(Cell::new(0));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(LayoutProbe::new(layouts.clone())), None, 0);
    let constraints = Constraints::tight(Size::new(320.0, 180.0));
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();

    test_begin_frame_layout_tracking();
    {
        let _layout = LayoutAuthorityGuard::enter();
        assert_eq!(
            layout_tree(&mut tree, root, constraints, &theme, &mut text, None,),
            Size::new(320.0, 180.0)
        );
    }
    assert_eq!(layouts.get(), 1);
    let completed_epoch = current_layout_epoch();

    tree.mark_paint_dirty(root);
    assert!(!tree.node(root).unwrap().dirty_layout);
    assert!(tree.node(root).unwrap().dirty_paint);

    {
        let _layout = LayoutAuthorityGuard::enter();
        assert_eq!(
            layout_tree(&mut tree, root, constraints, &theme, &mut text, None,),
            Size::new(320.0, 180.0)
        );
    }

    assert_eq!(layouts.get(), 1);
    assert_eq!(current_layout_epoch(), completed_epoch);
}

#[test]
fn paint_invalidation_reaches_ancestor_composition_without_dirtying_sibling_layout() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(LayoutProbe::new(Rc::new(Cell::new(0)))), None, 0);
    let changed = tree.add_child(
        root,
        Box::new(LayoutProbe::new(Rc::new(Cell::new(0)))),
        None,
        0,
    );
    let sibling = tree.add_child(
        root,
        Box::new(LayoutProbe::new(Rc::new(Cell::new(0)))),
        None,
        0,
    );

    for node_id in [root, changed, sibling] {
        let node = tree.node_mut(node_id).unwrap();
        node.dirty_layout = false;
        node.dirty_paint = false;
        node.dirty_composition = false;
    }

    tree.mark_paint_dirty(changed);

    let root_node = tree.node(root).unwrap();
    assert!(!root_node.dirty_layout);
    assert!(!root_node.dirty_paint);
    assert!(root_node.dirty_composition);

    let changed_node = tree.node(changed).unwrap();
    assert!(!changed_node.dirty_layout);
    assert!(changed_node.dirty_paint);
    assert!(changed_node.dirty_composition);

    let sibling_node = tree.node(sibling).unwrap();
    assert!(!sibling_node.dirty_layout);
    assert!(!sibling_node.dirty_paint);
    assert!(!sibling_node.dirty_composition);
}

#[test]
fn post_layout_scroll_sync_can_invalidate_paint_without_dirtying_completed_layout() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(LayoutProbe::new(Rc::new(Cell::new(0)))), None, 0);
    let scroll = tree.add_child(root, Box::new(ScrollArea::new_unwired()), None, 0);
    let seen_scroll_y = Rc::new(Cell::new(0.0));
    let content = tree.add_child(
        scroll,
        Box::new(PaintOnlyScrollSyncProbe::new(seen_scroll_y.clone())),
        None,
        0,
    );
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(content);

    let constraints = Constraints::tight(Size::new(320.0, 180.0));
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    test_begin_frame_layout_tracking();
    {
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut tree, root, constraints, &theme, &mut text, None);
    }
    for node_id in [root, scroll, content] {
        assert!(!tree.node(node_id).unwrap().dirty_layout);
    }

    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .jump_to_y(120.0);
    post_layout_sync_scroll_to_lists(&mut tree);

    assert_eq!(seen_scroll_y.get(), 120.0);
    assert!(!tree.node(root).unwrap().dirty_layout);
    assert!(!tree.node(scroll).unwrap().dirty_layout);
    assert!(!tree.node(content).unwrap().dirty_layout);
    assert!(tree.node(root).unwrap().dirty_composition);
    assert!(tree.node(content).unwrap().dirty_paint);
}

#[test]
fn retained_scene_defers_paint_when_post_layout_scroll_sync_requests_layout() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(LayoutProbe::new(Rc::new(Cell::new(0)))), None, 0);
    let scroll = tree.add_child(root, Box::new(ScrollArea::new_unwired()), None, 0);
    let seen_scroll_y = Rc::new(Cell::new(0.0));
    let content_height = Rc::new(Cell::new(600.0));
    let skip_next_sync = Rc::new(Cell::new(false));
    let content = tree.add_child(
        scroll,
        Box::new(LayoutScrollSyncProbe::new(
            seen_scroll_y.clone(),
            content_height.clone(),
            skip_next_sync.clone(),
        )),
        None,
        0,
    );
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(content);
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .test_set_final_layout_anchor_metrics(
            Size::new(300.0, 180.0),
            Size::new(300.0, 180.0),
            Size::new(300.0, 600.0),
        );
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .jump_to_y(120.0);

    let mut harness = RetainedSceneTestHarness::new();
    let constraints = Constraints::tight(Size::new(300.0, 180.0));
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);

    let first = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
    assert!(first.scene_built);
    assert!(!first.needs_next_frame);
    assert!(!tree.node(root).unwrap().dirty_layout);
    assert!((seen_scroll_y.get() - 120.0).abs() < 0.001);

    seen_scroll_y.set(-1.0);
    skip_next_sync.set(true);

    let deferred = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
    assert!(!deferred.scene_built);
    assert!(!deferred.visual_changed);
    assert!(deferred.needs_next_frame);
    assert!(tree.node(root).unwrap().dirty_layout);
    assert!((seen_scroll_y.get() - 120.0).abs() < 0.001);

    let settled = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
    assert!(settled.scene_built);
    assert!(settled.visual_changed);
    assert!(!settled.needs_next_frame);
    assert!(!tree.node(root).unwrap().dirty_layout);
}

#[test]
fn smooth_scroll_target_keeps_engine_animation_active_and_invalidates_its_fragment() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(LayoutProbe::new(Rc::new(Cell::new(0)))), None, 0);
    let scroll = tree.add_child(root, Box::new(ScrollArea::new_unwired()), None, 0);
    let content = tree.add_child(
        scroll,
        Box::new(PaintOnlyScrollSyncProbe::new(Rc::new(Cell::new(0.0)))),
        None,
        0,
    );
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(content);

    let constraints = Constraints::tight(Size::new(320.0, 180.0));
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    test_begin_frame_layout_tracking();
    {
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut tree, root, constraints, &theme, &mut text, None);
    }

    {
        let mut cx = UpdateContext::new(None);
        let scroll_widget = tree
            .node_mut(scroll)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap();
        scroll_widget.update(2.0, &mut cx);
        scroll_widget.update(1.0, &mut cx);
    }
    assert!(!tree.any_widget_needs_update());

    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .scroll_to_y(120.0);

    assert!(tree.any_scroll_needs_animation());
    assert!(!tree.any_widget_needs_update());

    for node_id in [root, scroll, content] {
        let node = tree.node_mut(node_id).unwrap();
        node.dirty_paint = false;
        node.dirty_composition = false;
    }
    {
        let _update = UpdateAuthorityGuard::enter();
        tree.update_scroll_animations(1.0 / 60.0);
    }

    let scroll_node = tree.node(scroll).unwrap();
    assert!(!scroll_node.dirty_layout);
    assert!(scroll_node.dirty_paint);
    assert!(tree.node(root).unwrap().dirty_composition);
}

#[test]
fn update_context_distinguishes_paint_from_layout_invalidation() {
    let mut cx = UpdateContext::new(None);

    cx.begin_widget_update();
    cx.invalidate_paint();
    assert_eq!(cx.take_widget_invalidations(), (true, false, false));

    cx.begin_widget_update();
    cx.invalidate_paint_subtree();
    assert_eq!(cx.take_widget_invalidations(), (true, true, false));

    cx.begin_widget_update();
    cx.invalidate_layout();
    assert_eq!(cx.take_widget_invalidations(), (true, false, true));
}

#[test]
fn retained_scene_repaints_only_the_dirty_widget_and_recomposes_its_ancestors() {
    let root_layouts = Rc::new(Cell::new(0));
    let root_paints = Rc::new(Cell::new(0));
    let changed_layouts = Rc::new(Cell::new(0));
    let changed_paints = Rc::new(Cell::new(0));
    let sibling_layouts = Rc::new(Cell::new(0));
    let sibling_paints = Rc::new(Cell::new(0));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(
        Box::new(LayoutProbe::with_counts(
            root_layouts.clone(),
            root_paints.clone(),
        )),
        None,
        0,
    );
    let changed = tree.add_child(
        root,
        Box::new(LayoutProbe::with_counts(
            changed_layouts.clone(),
            changed_paints.clone(),
        )),
        None,
        0,
    );
    tree.add_child(
        root,
        Box::new(LayoutProbe::with_counts(
            sibling_layouts.clone(),
            sibling_paints.clone(),
        )),
        None,
        0,
    );

    let mut harness = RetainedSceneTestHarness::new();
    let constraints = Constraints::tight(Size::new(320.0, 180.0));
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);

    let first = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
    assert!(first.visual_changed);
    assert!(first.scene_built);
    assert_eq!(first.cache_entries, 3);
    assert_eq!(root_layouts.get(), 1);
    assert_eq!(changed_layouts.get(), 1);
    assert_eq!(sibling_layouts.get(), 1);
    assert_eq!(root_paints.get(), 1);
    assert_eq!(changed_paints.get(), 1);
    assert_eq!(sibling_paints.get(), 1);

    tree.mark_paint_dirty(changed);
    let second = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
    assert!(second.visual_changed);
    assert!(second.scene_built);
    assert_eq!(second.cache_entries, 3);
    assert_eq!(root_layouts.get(), 1);
    assert_eq!(changed_layouts.get(), 1);
    assert_eq!(sibling_layouts.get(), 1);
    assert_eq!(root_paints.get(), 1);
    assert_eq!(changed_paints.get(), 2);
    assert_eq!(sibling_paints.get(), 1);
}

#[test]
fn unchanged_retained_frame_skips_scene_assembly_and_cache_is_bounded_by_tree_topology() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(LayoutProbe::new(Rc::new(Cell::new(0)))), None, 0);
    let removed = tree.add_child(
        root,
        Box::new(LayoutProbe::new(Rc::new(Cell::new(0)))),
        None,
        0,
    );
    let mut harness = RetainedSceneTestHarness::new();
    let constraints = Constraints::tight(Size::new(320.0, 180.0));
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);

    let first = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
    assert!(first.scene_built);
    assert_eq!(first.cache_entries, 2);

    let unchanged = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
    assert!(!unchanged.visual_changed);
    assert!(!unchanged.scene_built);
    assert_eq!(unchanged.cache_entries, 2);

    tree.remove_node(removed);
    tree.mark_layout_dirty(root);
    let after_removal = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
    assert!(after_removal.visual_changed);
    assert!(after_removal.scene_built);
    assert_eq!(after_removal.cache_entries, 1);
}

#[test]
fn burst_data_publications_coalesce_into_one_paint_generation_without_layout() {
    let (sender, receiver) = channel();
    let applied = Rc::new(Cell::new(0));
    let updates = Rc::new(Cell::new(0));
    let layouts = Rc::new(Cell::new(0));
    let paints = Rc::new(Cell::new(0));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(
        Box::new(ChannelProbe {
            id: WidgetInternalId::new(),
            receiver,
            applied: applied.clone(),
            updates,
            layouts: layouts.clone(),
            paints: paints.clone(),
        }),
        None,
        0,
    );
    assert!(tree.any_widget_needs_update());
    assert!(!tree.any_widget_needs_animation());
    let mut harness = RetainedSceneTestHarness::new();
    let constraints = Constraints::tight(Size::new(320.0, 180.0));
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);

    let first = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
    assert!(first.visual_changed);
    assert_eq!(layouts.get(), 1);
    assert_eq!(paints.get(), 1);

    for value in 0..440 {
        sender.send(value).unwrap();
    }
    let burst = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
    assert!(burst.visual_changed);
    assert!(burst.scene_built);
    assert_eq!(applied.get(), 440);
    assert_eq!(layouts.get(), 1);
    assert_eq!(paints.get(), 2);

    let unchanged = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
    assert!(!unchanged.visual_changed);
    assert!(!unchanged.scene_built);
    assert_eq!(layouts.get(), 1);
    assert_eq!(paints.get(), 2);
}

#[test]
fn update_only_polling_is_admitted_at_engine_cadence_under_event_loop_pressure() {
    let (_sender, receiver) = channel();
    let updates = Rc::new(Cell::new(0));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(
        Box::new(ChannelProbe {
            id: WidgetInternalId::new(),
            receiver,
            applied: Rc::new(Cell::new(0)),
            updates: updates.clone(),
            layouts: Rc::new(Cell::new(0)),
            paints: Rc::new(Cell::new(0)),
        }),
        None,
        0,
    );
    assert!(tree.any_widget_needs_update());
    assert!(!tree.any_widget_needs_animation());

    let mut harness = RetainedSceneTestHarness::new();
    let constraints = Constraints::tight(Size::new(320.0, 180.0));
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    let first = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
    assert!(first.visual_changed);
    updates.set(0);

    let start = Instant::now();
    let mut pacer = ContinuousFramePacer::default();
    let mut admitted = 0;
    for micros in 0..=1_000_000 {
        let now = start + Duration::from_micros(micros);
        let _ = pacer.deadline(now, tree.any_widget_needs_update());
        if pacer.take_due(now, tree.any_widget_needs_update()) {
            let frame = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
            assert!(!frame.visual_changed);
            assert!(!frame.scene_built);
            admitted += 1;
        }
    }

    assert_eq!(admitted, 120);
    assert_eq!(updates.get(), 120);
}

#[test]
fn continuous_frame_pacer_preserves_display_phase_across_late_wakeups() {
    let start = Instant::now();
    let interval = Duration::from_nanos(8_333_333);
    let wake_latency = Duration::from_micros(750);
    let mut pacer = ContinuousFramePacer::new(Some(120_000));
    let mut expected_deadline = start + interval;

    assert_eq!(pacer.deadline(start, true), Some(expected_deadline));
    for _ in 0..120 {
        let woke_at = expected_deadline + wake_latency;
        assert!(pacer.take_due(woke_at, true));
        expected_deadline += interval;
        assert_eq!(pacer.deadline(woke_at, true), Some(expected_deadline));
    }

    assert_eq!(
        expected_deadline.duration_since(start),
        interval.checked_mul(121).unwrap()
    );
}

#[test]
fn continuous_frame_pacer_skips_stalled_periods_without_a_redraw_burst() {
    let start = Instant::now();
    let interval = Duration::from_nanos(16_666_667);
    let mut pacer = ContinuousFramePacer::new(Some(60_000));
    let first_deadline = pacer.deadline(start, true).unwrap();
    let woke_at = first_deadline + interval.checked_mul(4).unwrap() + Duration::from_millis(1);

    assert!(pacer.take_due(woke_at, true));
    let next_deadline = pacer.deadline(woke_at, true).unwrap();
    assert_eq!(
        next_deadline,
        first_deadline + interval.checked_mul(5).unwrap()
    );
    assert!(next_deadline > woke_at);
    assert!(!pacer.take_due(woke_at, true));
}

#[test]
fn continuous_frame_pacer_uses_reported_refresh_rate_and_resets_on_change() {
    let start = Instant::now();
    let mut pacer = ContinuousFramePacer::new(Some(60_000));
    assert_eq!(
        pacer.deadline(start, true).unwrap().duration_since(start),
        Duration::from_nanos(16_666_667)
    );

    pacer.set_refresh_rate_millihertz(Some(144_000));
    assert_eq!(
        pacer.deadline(start, true).unwrap().duration_since(start),
        Duration::from_nanos(6_944_444)
    );
}

#[test]
fn retained_fragment_flattens_identically_to_fresh_scene_nodes() {
    let mut fresh_builder = SceneBuilder::new();
    fresh_builder.push_rect(
        RectF::new(0.0, 0.0, 20.0, 10.0),
        Color::from_srgb(0.2, 0.4, 0.8, 1.0).into(),
        0,
        None,
    );
    fresh_builder.push_rect(
        RectF::new(20.0, 0.0, 20.0, 10.0),
        Color::from_srgb(0.1, 0.7, 0.3, 1.0).into(),
        0,
        None,
    );
    let fresh_scene = fresh_builder.build();
    let fresh_counts = test_flatten_counts(&fresh_scene.root);

    let mut retained_builder = SceneBuilder::new();
    retained_builder.push_retained_fragment(Arc::from(fresh_scene.root));
    let retained_scene = retained_builder.build();

    assert_eq!(test_flatten_counts(&retained_scene.root), fresh_counts);
}

// These consumers deliberately never request paint from update or focus callbacks.
#[derive(Default)]
struct FocusAppearanceReadings {
    update: Cell<Option<crate::core::appearance::FrameworkAppearanceFacts>>,
    paint: Cell<Option<crate::core::appearance::FrameworkAppearanceFacts>>,
    overlay: Cell<Option<crate::core::appearance::FrameworkAppearanceFacts>>,
    layouts: Cell<u32>,
    paints: Cell<u32>,
    focuses: Cell<u32>,
    blurs: Cell<u32>,
    defer_focus: Cell<bool>,
}

struct FocusAppearanceProbe {
    id: WidgetInternalId,
    readings: Rc<FocusAppearanceReadings>,
}

impl WidgetDowncast for FocusAppearanceProbe {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for FocusAppearanceProbe {
    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        self.readings.update.set(cx.appearance_facts());
    }

    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        self.readings.layouts.set(self.readings.layouts.get() + 1);
        if self.readings.defer_focus.replace(false) {
            cx.defer_focus_to_self();
        }
        for &child in children {
            let size = cx.layout_child(child, constraints);
            cx.set_child_rect(child, RectF::new(0.0, 0.0, size.width, size.height));
        }
        LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let facts = cx.appearance_facts();
        assert_eq!(facts, self.readings.update.get());
        self.readings.paint.set(facts);
        self.readings.paints.set(self.readings.paints.get() + 1);
        let color = if let Some(facts) = facts {
            assert_eq!(cx.is_focused(), facts.focused());
            assert_eq!(cx.has_capture(), facts.keyboard_captured());
            Color::from_srgb(
                if facts.focused() { 0.8 } else { 0.2 },
                if facts.pointer_captured() { 0.8 } else { 0.2 },
                if facts.scroll_captured() { 0.8 } else { 0.2 },
                if facts.keyboard_captured() { 1.0 } else { 0.7 },
            )
        } else {
            Color::from_srgb(0.2, 0.2, 0.2, 1.0)
        };
        cx.scene.push_rect(rect, color, 0, None);
    }

    fn paint_overlay(
        &self,
        cx: &mut PaintContext,
        _rect: RectF,
        _owner: crate::utils::id::TreeWidgetId,
    ) {
        let facts = cx.appearance_facts();
        assert_eq!(facts, self.readings.update.get());
        assert_eq!(facts, self.readings.paint.get());
        self.readings.overlay.set(facts);
    }

    fn focusable(&self) -> bool {
        true
    }
    fn capture_eligible(&self) -> bool {
        true
    }
    fn on_focus(&mut self, _cx: &mut crate::core::widget::EventContext) {
        self.readings.focuses.set(self.readings.focuses.get() + 1);
    }
    fn on_blur(&mut self, _cx: &mut crate::core::widget::EventContext) {
        self.readings.blurs.set(self.readings.blurs.get() + 1);
    }
    fn id(&self) -> WidgetInternalId {
        self.id
    }
}

struct FocusAppearanceFixture {
    tree: WidgetTree,
    nodes: [NodeId; 4],
    readings: [Rc<FocusAppearanceReadings>; 4],
    domains: crate::core::event::InteractionDomains,
    harness: RetainedSceneTestHarness,
    text: FontManagerTextEngine,
}

impl FocusAppearanceFixture {
    fn new() -> Self {
        let mut tree = WidgetTree::new();
        let readings: [Rc<FocusAppearanceReadings>; 4] = std::array::from_fn(|_| Rc::default());
        let probe = |index: usize| {
            Box::new(FocusAppearanceProbe {
                id: WidgetInternalId::new(),
                readings: readings[index].clone(),
            })
        };
        let root = tree.create_root(probe(0), None, 0);
        let nodes = [
            root,
            tree.add_child(root, probe(1), None, 0),
            tree.add_child(root, probe(2), None, 0),
            tree.add_child(root, probe(3), None, 0),
        ];
        Self {
            tree,
            nodes,
            readings,
            domains: crate::core::event::InteractionDomains::new(),
            harness: RetainedSceneTestHarness::new(),
            text: FontManagerTextEngine::new(),
        }
    }

    fn owner(&self, index: usize) -> crate::utils::id::TreeWidgetId {
        self.tree.widget_id_for_node(self.nodes[index]).unwrap()
    }

    fn frame(&mut self) -> crate::core::app::RetainedSceneTestFrame {
        self.harness.frame_with_appearance(
            &mut self.tree,
            self.nodes[0],
            Constraints::tight(Size::new(100.0, 60.0)),
            &Theme::default(),
            &mut self.text,
            &IconRegistry::new(&[]),
            &self.domains,
            crate::core::event::WindowId::PRIMARY,
        )
    }

    fn focus(&mut self, index: usize) {
        let owner = self.owner(index);
        self.domains
            .primary_state_mut()
            .focus_manager
            .set_focus(Some(owner));
    }

    fn paints(&self) -> [u32; 4] {
        self.readings.each_ref().map(|r| r.paints.get())
    }
    fn layouts(&self) -> [u32; 4] {
        self.readings.each_ref().map(|r| r.layouts.get())
    }
    fn facts(&self, index: usize) -> crate::core::appearance::FrameworkAppearanceFacts {
        self.readings[index].update.get().unwrap()
    }
}

fn assert_focus_appearance_recomposition(
    before: &crate::core::app::RetainedSceneTestFrame,
    after: &crate::core::app::RetainedSceneTestFrame,
    changed_children: &[usize],
) {
    use crate::core::scene::SceneNode;

    let root_fragment = |frame: &crate::core::app::RetainedSceneTestFrame| {
        let [SceneNode::RetainedFragment(root)] = frame.scene_root.as_slice() else {
            panic!("expected the fixture's retained root composition");
        };
        root.children.clone()
    };
    let before = root_fragment(before);
    let after = root_fragment(after);
    assert!(!Arc::ptr_eq(&before, &after), "ancestor must recompose");
    // This fixture emits one root-local fragment followed by its three children.
    assert_eq!(before.len(), 4);
    assert_eq!(after.len(), 4);
    for (index, (before, after)) in before.iter().zip(after.iter()).enumerate() {
        let (SceneNode::RetainedFragment(before), SceneNode::RetainedFragment(after)) =
            (before, after)
        else {
            panic!("expected a retained local or child fragment");
        };
        assert_eq!(
            Arc::ptr_eq(&before.children, &after.children),
            !changed_children.contains(&index),
            "only affected child compositions may change; fragment {index}"
        );
    }
}

#[test]
fn focus_appearance_coherent_snapshot_preserves_optional_focus_domain() {
    use crate::core::event::{InteractionDomainId, WindowId};
    let mut f = FocusAppearanceFixture::new();
    f.focus(1);
    assert!(f.frame().scene_built);
    for (index, readings) in f.readings.iter().enumerate() {
        assert_eq!(readings.update.get(), readings.paint.get());
        assert_eq!(readings.update.get(), readings.overlay.get());
        let facts = f.facts(index);
        assert_eq!(facts.window(), WindowId::PRIMARY);
        assert_eq!(facts.interaction_domain(), InteractionDomainId::PRIMARY);
        assert_eq!(facts.focus_domain(), None);
        assert!(facts.window_active());
        assert!(facts.interaction_domain_active());
        assert_eq!(facts.focused(), index == 1);
        assert!(!facts.keyboard_captured());
        assert!(!facts.pointer_captured());
        assert!(!facts.scroll_captured());
    }
    assert!(!f.frame().scene_built);
    assert_eq!(f.paints(), [1; 4]);
    assert_eq!(f.layouts(), [1; 4]);
}

#[test]
fn focus_appearance_old_and_new_owners_repaint_without_callback_requests() {
    let mut f = FocusAppearanceFixture::new();
    let mut router = crate::core::event_router::EventRouter::new();
    let first = f.owner(1);
    let second = f.owner(2);
    router.request_focus_for_widget(&mut f.tree, first, f.domains.primary_state_mut());
    let before = f.frame();
    router.request_focus_for_widget(&mut f.tree, second, f.domains.primary_state_mut());
    let moved = f.frame();
    assert!(moved.scene_built);
    assert_focus_appearance_recomposition(&before, &moved, &[1, 2]);
    assert_eq!(f.paints(), [1, 2, 2, 1]);
    assert_eq!(f.layouts(), [1; 4]);
    assert_eq!(f.readings[1].blurs.get(), 1);
    assert_eq!(f.readings[2].focuses.get(), 1);
    assert!(!f.facts(1).focused());
    assert!(f.facts(2).focused());
    assert!(!f.frame().scene_built);

    // Direct authority publication also works without any widget callback.
    f.focus(3);
    let moved_again = f.frame();
    assert!(moved_again.scene_built);
    assert_focus_appearance_recomposition(&moved, &moved_again, &[2, 3]);
    assert_eq!(f.paints(), [1, 2, 3, 2]);
    assert_eq!(f.readings[3].focuses.get(), 0);
    assert_eq!(f.layouts(), [1; 4]);
}

#[test]
fn focus_appearance_mode_only_transition_invalidates_only_keyboard_owner() {
    use crate::core::event::KeyboardAuthorityMode;
    let mut f = FocusAppearanceFixture::new();
    f.focus(1);
    let navigation = f.frame();
    f.domains.primary_state_mut().keyboard_mode = KeyboardAuthorityMode::Capture;
    let captured = f.frame();
    assert!(captured.scene_built);
    assert_focus_appearance_recomposition(&navigation, &captured, &[1]);
    assert_eq!(f.paints(), [1, 2, 1, 1]);
    assert!(f.facts(1).keyboard_captured());
    assert!(!f.facts(2).keyboard_captured());
    f.domains.primary_state_mut().keyboard_mode = KeyboardAuthorityMode::Navigation;
    let released = f.frame();
    assert!(released.scene_built);
    assert_focus_appearance_recomposition(&captured, &released, &[1]);
    assert_eq!(f.paints(), [1, 3, 1, 1]);
    assert!(f.facts(1).focused());
    assert!(!f.facts(1).keyboard_captured());
    assert_eq!(f.layouts(), [1; 4]);
    assert!(!f.frame().scene_built);
}

#[test]
fn focus_appearance_window_and_interaction_domain_suspend_without_inventing_restoration() {
    use crate::core::event::{KeyboardAuthorityMode, PointerId, WindowId};
    let mut f = FocusAppearanceFixture::new();
    let keyboard = f.owner(1);
    let pointer = f.owner(2);
    let scroll = f.owner(3);
    f.focus(1);
    let state = f.domains.primary_state_mut();
    state.keyboard_mode = KeyboardAuthorityMode::Capture;
    state
        .pointer_capture_manager
        .request_capture(PointerId(1), pointer)
        .unwrap();
    state.scroll_capture_owner = Some(scroll);
    f.frame();
    f.domains.set_active_window(None);
    assert!(f.frame().scene_built);
    assert_eq!(f.paints(), [1, 2, 2, 2]);
    for index in 0..4 {
        let facts = f.facts(index);
        assert!(!facts.window_active());
        assert!(!facts.interaction_domain_active());
        assert!(!facts.focused());
        assert!(!facts.keyboard_captured());
        assert!(!facts.pointer_captured());
        assert!(!facts.scroll_captured());
    }
    assert_eq!(
        f.domains.primary_state().focus_manager.focused(),
        Some(keyboard)
    );
    assert_eq!(
        f.domains.primary_state().keyboard_mode,
        KeyboardAuthorityMode::Capture
    );
    let other_window = WindowId(10);
    let other_domain = f.domains.register_window(other_window);
    f.domains
        .state_mut(other_domain)
        .unwrap()
        .focus_manager
        .set_focus(Some(scroll));
    f.domains.set_active_window(Some(other_window));
    assert!(!f.frame().scene_built);
    assert!(!f.facts(3).focused());
    f.domains.set_active_window(Some(WindowId::PRIMARY));
    assert!(f.frame().scene_built);
    assert_eq!(f.paints(), [1, 3, 3, 3]);
    assert!(f.facts(1).keyboard_captured());
    assert!(f.facts(2).pointer_captured());
    assert!(f.facts(3).scroll_captured());
    assert_eq!(f.layouts(), [1; 4]);

    // The real focus-loss teardown clears owners; appearance cannot restore them.
    f.domains
        .handle_focus_changed(WindowId::PRIMARY, false)
        .unwrap();
    f.frame();
    f.domains
        .handle_focus_changed(WindowId::PRIMARY, true)
        .unwrap();
    f.frame();
    for index in 0..4 {
        assert!(!f.facts(index).focused());
        assert!(!f.facts(index).keyboard_captured());
        assert!(!f.facts(index).pointer_captured());
        assert!(!f.facts(index).scroll_captured());
    }
    assert_eq!(f.layouts(), [1; 4]);
}

#[test]
fn focus_appearance_pointer_and_scroll_capture_have_independent_owners() {
    use crate::core::event::{KeyboardAuthorityMode, PointerButton, PointerId};
    let mut f = FocusAppearanceFixture::new();
    let pointer = f.owner(2);
    let scroll = f.owner(3);
    f.focus(1);
    f.domains.primary_state_mut().keyboard_mode = KeyboardAuthorityMode::Capture;
    f.frame();
    let state = f.domains.primary_state_mut();
    state
        .pointer_capture_manager
        .request_capture(PointerId(3), pointer)
        .unwrap();
    state
        .pointer_capture_manager
        .request_capture(PointerId(2), pointer)
        .unwrap();
    state.scroll_capture_owner = Some(scroll);
    assert!(f.frame().scene_built);
    assert_eq!(f.paints(), [1, 1, 2, 2]);
    assert!(f.facts(1).keyboard_captured());
    assert!(!f.facts(1).pointer_captured());
    assert!(!f.facts(1).scroll_captured());
    assert!(f.facts(2).pointer_captured());
    assert!(!f.facts(2).keyboard_captured());
    assert!(f.facts(3).scroll_captured());
    assert!(!f.facts(3).keyboard_captured());
    f.domains
        .primary_state_mut()
        .pointer_capture_manager
        .release_capture(PointerId(3), pointer);
    assert!(!f.frame().scene_built);
    f.domains
        .primary_state_mut()
        .pointer_capture_manager
        .release_capture(PointerId(2), pointer);
    assert!(f.frame().scene_built);
    assert_eq!(f.paints(), [1, 1, 3, 2]);
    let state = f.domains.primary_state_mut();
    state
        .pointer_capture
        .capture(pointer, PointerButton::Primary);
    state.scroll_capture_owner = Some(pointer);
    f.frame();
    // The legacy compatibility field is not the routing capture authority.
    assert!(!f.facts(2).pointer_captured());
    assert!(f.facts(2).scroll_captured());
    assert!(!f.facts(3).scroll_captured());
    assert_eq!(f.paints(), [1, 1, 4, 3]);
    assert_eq!(f.layouts(), [1; 4]);
}

#[test]
fn focus_appearance_defensively_filters_removed_owner_before_authoritative_cleanup() {
    use crate::core::appearance::FrameworkAppearanceSnapshot;
    use crate::core::event::{KeyboardAuthorityMode, PointerId, WindowId};
    let mut f = FocusAppearanceFixture::new();
    let removed = f.owner(1);
    f.focus(1);
    let state = f.domains.primary_state_mut();
    state.keyboard_mode = KeyboardAuthorityMode::Capture;
    state
        .pointer_capture_manager
        .request_capture(PointerId(0), removed)
        .unwrap();
    state.scroll_capture_owner = Some(removed);
    assert_eq!(f.frame().cache_entries, 4);
    f.tree.remove_node(f.nodes[1]);
    // Deliberately probe a pre-cleanup gap. Production drain_pending_removals ->
    // EventRouter cleanup/focus recovery owns authoritative teardown before paint.
    // Appearance filtering is read-side safety, never a lawful stale steady state.
    let frame = f.frame();
    assert!(frame.scene_built);
    assert_eq!(frame.cache_entries, 3);
    assert_eq!(f.readings[1].paints.get(), 1);
    let snapshot =
        FrameworkAppearanceSnapshot::capture(&f.domains, WindowId::PRIMARY, &f.tree).unwrap();
    assert_eq!(snapshot.active_focused_owner(), None);
    assert_eq!(snapshot.owners().count(), 0);
    // Filtering neither repairs authority nor consumes the owner's removal work.
    assert_eq!(
        f.domains.primary_state().focus_manager.focused(),
        Some(removed)
    );
    assert_eq!(
        f.domains
            .primary_state()
            .pointer_capture_manager
            .current_capture(PointerId(0)),
        Some(removed)
    );
    assert_eq!(f.tree.drain_pending_removals(), vec![removed]);
}

#[test]
fn focus_appearance_focus_resolver_domain_transition_repaints_old_and_new_targets() {
    use crate::core::event::InteractionDomainId;
    use crate::core::focus_authority::{
        FocusDomainAddition, FocusDomainId, FocusResolver, FocusTargetRegistration,
        InteractionDomainTransitionCapability,
    };
    let mut f = FocusAppearanceFixture::new();
    let first = f.owner(1);
    let second = f.owner(2);
    let resolver = FocusResolver::new();
    let capability =
        InteractionDomainTransitionCapability::issue(InteractionDomainId::PRIMARY, 1).unwrap();
    let manager = &mut f.domains.primary_state_mut().focus_manager;
    let graph = resolver
        .prepare_focus_domain_graph_mutation(
            &capability,
            manager,
            &[
                FocusDomainAddition::new(FocusDomainId(1), None),
                FocusDomainAddition::new(FocusDomainId(2), None),
            ],
            &[],
            Vec::new(),
            Some(FocusDomainId(1)),
        )
        .unwrap();
    resolver.commit_focus_domain_graph_mutation(&capability, graph);
    let targets = resolver
        .prepare_focus_target_mutation(
            &capability,
            manager,
            &[
                FocusTargetRegistration::new(FocusDomainId(1), first, None, true),
                FocusTargetRegistration::new(FocusDomainId(2), second, None, true),
            ],
            &[],
        )
        .unwrap();
    resolver.commit_focus_target_mutation(&capability, targets);
    f.frame();
    assert_eq!(f.facts(1).focus_domain(), Some(FocusDomainId(1)));
    assert!(f.facts(1).focused());
    for (domain, focused, paints) in [
        (FocusDomainId(2), 2, [1, 2, 2, 1]),
        (FocusDomainId(1), 1, [1, 3, 3, 1]),
    ] {
        let manager = &mut f.domains.primary_state_mut().focus_manager;
        let prepared = resolver
            .prepare_focus_domain_activation(&capability, manager, domain)
            .unwrap();
        resolver.commit_focus_domain_activation(&capability, prepared);
        assert!(f.frame().scene_built);
        assert_eq!(f.paints(), paints);
        assert!(f.facts(focused).focused());
        assert_eq!(f.facts(focused).focus_domain(), Some(domain));
    }
    assert_eq!(f.layouts(), [1; 4]);
    assert!(!f.frame().scene_built);
}

#[test]
fn focus_appearance_layout_deferred_focus_is_published_on_the_next_frame() {
    let mut f = FocusAppearanceFixture::new();
    let next_owner = f.owner(2);
    f.focus(1);
    f.readings[2].defer_focus.set(true);
    f.frame();
    assert!(f.facts(1).focused());
    assert!(!f.facts(2).focused());
    assert!(!f.readings[2].paint.get().unwrap().focused());
    let mut router = crate::core::event_router::EventRouter::new();
    crate::core::app::apply_deferred_focus_requests(
        &mut f.tree,
        &mut router,
        f.domains.primary_state_mut(),
    );
    assert_eq!(
        f.domains.primary_state().focus_manager.focused(),
        Some(next_owner)
    );
    assert!(!f.facts(2).focused());
    assert!(f.frame().scene_built);
    assert!(f.facts(2).focused());
    assert_eq!(f.paints(), [1, 2, 2, 1]);
    assert_eq!(f.layouts(), [1; 4]);
    assert!(!f.frame().scene_built);
}
