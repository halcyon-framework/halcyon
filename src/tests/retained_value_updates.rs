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
