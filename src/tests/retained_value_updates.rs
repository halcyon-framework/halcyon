use crate::core::app::{
    ContinuousFramePacer, RetainedSceneTestHarness, current_layout_epoch, layout_tree,
    test_begin_frame_layout_tracking,
};
use crate::core::icon::IconRegistry;
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::Color;
use crate::core::rect_authority::LayoutAuthorityGuard;
use crate::core::scene::SceneBuilder;
use crate::core::theme::Theme;
use crate::core::widget::{LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::renderer::batcher::test_flatten_counts;
use crate::utils::id::WidgetInternalId;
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
    for micros in 0..1_000_000 {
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
