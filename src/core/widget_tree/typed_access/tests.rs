use super::*;
use crate::core::app::RetainedSceneTestHarness;
use crate::core::event::{InteractionDomains, WindowId};
use crate::core::layout::Constraints;
use crate::core::math::{RectF, Size};
use crate::core::paint::Color;
use crate::core::rect_authority::{LayoutAuthorityGuard, PaintAuthorityGuard};
use crate::core::scene::SceneNode;
use crate::core::theme::Theme;
use crate::core::widget::WidgetDowncast;
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::widgets::{combo_box::ComboBox, flex::Flex, label::Label, text_field::TextField};
use std::cell::Cell;

#[test]
fn hal407_lease_and_phase_errors_preserve_exact_mount_and_validation_order() {
    let mut tree = WidgetTree::new();
    let node = tree.create_root(Box::new(Label::new("original")), None, 0);
    let handle = tree.widget_handle::<Label>(node).unwrap();
    let owner = tree.widget_id_for_node(node).unwrap();
    let (widget, _, rect) = tree.take_widget(node).unwrap();
    let calls = Cell::new(0);
    assert_eq!(
        tree.resolve_widget(&handle),
        Err(WidgetAccessError::TemporarilyUnavailable)
    );
    assert_eq!(
        tree.widget_handle::<Label>(node),
        Err(WidgetAccessError::TemporarilyUnavailable)
    );
    assert_eq!(
        tree.any_widget_handle(node),
        Err(WidgetAccessError::TemporarilyUnavailable)
    );
    assert_eq!(
        tree.typed_widget_handle::<Label>(&handle.erase()),
        Err(WidgetAccessError::TemporarilyUnavailable)
    );
    assert_eq!(
        tree.read_widget(&handle, |_| calls.set(calls.get() + 1)),
        Err(WidgetAccessError::TemporarilyUnavailable)
    );
    assert_eq!(
        tree.update_widget(&handle, |_, _| calls.set(calls.get() + 1)),
        Err(WidgetAccessError::TemporarilyUnavailable)
    );
    {
        let _layout = LayoutAuthorityGuard::enter();
        assert_eq!(
            tree.update_widget(&handle, |_, _| calls.set(calls.get() + 1)),
            Err(WidgetAccessError::WrongPhase)
        );
        tree.restore_widget(node, widget, rect);
    }
    assert_eq!(tree.widget_handle::<Label>(node).unwrap(), handle);
    assert_eq!(tree.widget_id_for_node(node), Some(owner));
    assert_eq!(
        tree.read_widget(&handle, |label| label.text.clone())
            .unwrap(),
        "original"
    );
    let mut other = WidgetTree::new();
    {
        let _paint = PaintAuthorityGuard::enter();
        assert_eq!(
            other.update_widget(&handle, |_, _| calls.set(calls.get() + 1)),
            Err(WidgetAccessError::WrongPhase)
        );
        assert_eq!(
            tree.update_widget(&handle, |_, _| calls.set(calls.get() + 1)),
            Err(WidgetAccessError::WrongPhase)
        );
    }
    assert_eq!(calls.get(), 0);
    assert_eq!(
        other.resolve_widget(&handle),
        Err(WidgetAccessError::WrongTree)
    );
}

#[test]
fn hal407_protected_editor_refuses_before_type_and_qualified_owner_still_updates() {
    use crate::core::composite_text_edit::CompositeEditorOwnerContext;
    use crate::core::event_router::EventRouter;
    let mut tree = WidgetTree::new();
    let host = tree.create_root(Box::new(ComboBox::simple(vec!["one".into()])), None, 0);
    let id = tree
        .composite_editor_id(tree.widget_id_for_node(host).unwrap())
        .unwrap();
    let child = tree.composite_child(&id).unwrap();
    let handle = tree.widget_handle::<TextField>(child).unwrap();
    assert_eq!(
        tree.resolve_widget(&handle),
        Ok(child),
        "identity alone grants no state access"
    );
    assert_eq!(
        tree.typed_widget_handle::<TextField>(&handle.erase())
            .unwrap(),
        handle
    );
    let calls = Cell::new(0);
    assert_eq!(
        tree.read_widget(&handle, |_| calls.set(1)),
        Err(WidgetAccessError::OwnerContextRequired)
    );
    assert_eq!(
        tree.update_widget(&handle, |_, _| calls.set(1)),
        Err(WidgetAccessError::OwnerContextRequired)
    );
    // Private construction tests precedence even if concrete type is inconsistent.
    let wrong = WidgetHandle::<Label> {
        mount: handle.mount.clone(),
        widget_type: PhantomData,
    };
    assert_eq!(
        tree.read_widget(&wrong, |_| calls.set(1)),
        Err(WidgetAccessError::OwnerContextRequired)
    );
    assert_eq!(
        tree.update_widget(&wrong, |_, _| calls.set(1)),
        Err(WidgetAccessError::OwnerContextRequired)
    );
    assert_eq!(calls.get(), 0);
    let mut router = EventRouter::new();
    let mut domains = InteractionDomains::new();
    let mut text = FontManagerTextEngine::new();
    let mut cx = CompositeEditorOwnerContext {
        tree: &mut tree,
        router: &mut router,
        domain: domains.primary_state_mut(),
        text_engine: &mut text,
        frame_time_ms: 0,
    };
    assert!(cx.replace_text(&id, "owner update".into()).applied());
    assert_eq!(cx.snapshot(&id).unwrap().text, "owner update");
}

fn text_in_scene(nodes: &[SceneNode], expected: &str) -> bool {
    nodes.iter().any(|node| match node {
        SceneNode::Text(text) => text.text == expected,
        SceneNode::RetainedFragment(fragment) => text_in_scene(&fragment.children, expected),
        SceneNode::Clip(clip) => text_in_scene(&clip.children, expected),
        SceneNode::Scroll(scroll) => text_in_scene(&scroll.children, expected),
        SceneNode::Layer(layer) => text_in_scene(&layer.children, expected),
        _ => false,
    })
}

#[test]
fn hal407_retired_identity_metadata_does_not_accumulate_in_the_tree() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut handles = Vec::new();
    for _ in 0..64 {
        let node = tree.add_child(root, Box::new(Label::new("temporary")), None, 0);
        handles.push(tree.widget_handle::<Label>(node).unwrap());
        tree.remove_node(node);
        tree.drain_pending_removals();
        tree.drain_pending_node_removals();
        assert_eq!(tree.id_to_node.len(), 1);
        assert_eq!(tree.nodes.len(), 2, "recycled storage stays bounded");
        assert_eq!(tree.free_list.len(), 1);
    }
    assert!(handles.iter().all(|handle| !handle.mount.is_live()));
    let live_root = tree.widget_handle::<Flex>(root).unwrap();
    drop(tree);
    assert!(
        !live_root.mount.is_live(),
        "tree destruction retires its live mounts"
    );
}

#[test]
fn hal407_reported_effects_replace_real_retained_output_and_preserve_unrelated_fragments() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let group = tree.add_child(root, Box::new(Flex::column()), None, 0);
    let status = tree.add_child(group, Box::new(Label::new("Clicks: 0")), None, 0);
    let peer = tree.add_child(root, Box::new(Label::new("Peer")), None, 0);
    let handle = tree.widget_handle::<Label>(status).unwrap();
    let group_handle = tree.widget_handle::<Flex>(group).unwrap();
    let status_owner = tree.widget_id_for_node(status).unwrap();
    let peer_owner = tree.widget_id_for_node(peer).unwrap();
    let mut harness = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new();
    let theme = Theme::light();
    let icons = crate::core::icons::builtin_registry();
    let domains = InteractionDomains::new();
    let mut frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness| {
        harness.frame_with_appearance(
            tree,
            root,
            Constraints::tight(Size::new(300.0, 100.0)),
            &theme,
            &mut text,
            &icons,
            &domains,
            WindowId::PRIMARY,
        )
    };
    frame(&mut tree, &mut harness);
    let first = harness.local_fragment(status_owner).unwrap();
    let peer_first = harness.local_fragment(peer_owner).unwrap();
    let geometry = tree.get_absolute_paint_rect(status).unwrap();
    let peer_geometry = tree.get_absolute_paint_rect(peer).unwrap();
    assert!(text_in_scene(&first, "Clicks: 0"));
    tree.hit_test_grid = Some(crate::core::hit_test::HitTestGrid::new(
        RectF::new(0.0, 0.0, 300.0, 100.0),
        32.0,
        32.0,
    ));
    let cache = tree.hit_test_grid.as_ref().unwrap() as *const _;
    assert_eq!(
        tree.read_widget(&handle, |label| label.text.clone())
            .unwrap(),
        "Clicks: 0"
    );
    tree.update_widget(&handle, |_, _| ()).unwrap();
    assert!(matches!(
        tree.widget_handle::<Flex>(status),
        Err(WidgetAccessError::TypeMismatch { .. })
    ));
    assert_eq!(tree.hit_test_grid.as_ref().unwrap() as *const _, cache);
    assert!(!tree.node(status).unwrap().dirty_layout && !tree.node(status).unwrap().dirty_paint);
    let quiet = frame(&mut tree, &mut harness);
    assert!(!quiet.scene_built && !quiet.visual_changed);
    assert!(Arc::ptr_eq(
        &first,
        &harness.local_fragment(status_owner).unwrap()
    ));

    tree.update_widget(&handle, |label, effects| {
        label.color = Some(Color::from_hex(0x224466));
        effects.invalidate_paint();
        effects.invalidate_paint();
    })
    .unwrap();
    assert!(tree.node(status).unwrap().dirty_paint);
    assert!(!tree.node(status).unwrap().dirty_layout);
    assert!(!tree.node(group).unwrap().dirty_paint && tree.node(group).unwrap().dirty_composition);
    assert!(!tree.node(peer).unwrap().dirty_paint && !tree.node(peer).unwrap().dirty_layout);
    frame(&mut tree, &mut harness);
    assert_eq!(tree.get_absolute_paint_rect(status).unwrap(), geometry);
    assert!(!Arc::ptr_eq(
        &first,
        &harness.local_fragment(status_owner).unwrap()
    ));
    assert!(Arc::ptr_eq(
        &peer_first,
        &harness.local_fragment(peer_owner).unwrap()
    ));

    tree.update_widget(&handle, |label, effects| {
        effects.invalidate_layout();
        label.set_text("Clicks: 1");
    })
    .unwrap();
    assert!(tree.node(status).unwrap().dirty_layout && tree.node(group).unwrap().dirty_layout);
    assert!(!tree.node(peer).unwrap().dirty_layout);
    frame(&mut tree, &mut harness);
    assert!(text_in_scene(
        &harness.local_fragment(status_owner).unwrap(),
        "Clicks: 1"
    ));
    // The existing parent layout may remeasure a clean sibling. Unlike the
    // paint-only case above, geometry work promises no sibling Arc reuse.
    assert_eq!(tree.get_absolute_paint_rect(peer).unwrap(), peer_geometry);

    tree.update_widget(&group_handle, |_, effects| {
        effects.invalidate_paint_subtree();
        effects.invalidate_layout();
    })
    .unwrap();
    assert!(tree.node(group).unwrap().dirty_layout);
    assert!(tree.node(status).unwrap().dirty_paint && !tree.node(status).unwrap().dirty_layout);
    assert!(!tree.node(peer).unwrap().dirty_paint);
    frame(&mut tree, &mut harness);
    tree.update_widget(&group_handle, |_, effects| {
        effects.invalidate_layout_subtree();
        effects.invalidate_paint();
    })
    .unwrap();
    assert!(tree.node(status).unwrap().dirty_layout && tree.node(status).unwrap().dirty_paint);
    assert!(!tree.node(peer).unwrap().dirty_layout && !tree.node(peer).unwrap().dirty_paint);
    frame(&mut tree, &mut harness);

    let result = tree
        .update_widget(&handle, |label, effects| {
            effects.invalidate_paint();
            label.color = Some(Color::from_hex(0x335577));
            Err::<(), _>("operation rejected after its earlier effect")
        })
        .unwrap();
    assert!(result.is_err() && tree.node(status).unwrap().dirty_paint);
    frame(&mut tree, &mut harness);
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        tree.update_widget(&handle, |label, effects| {
            effects.invalidate_layout();
            label.set_text("Applied before unwind");
            panic!("application panic after a reported effect");
        })
        .unwrap();
    }));
    assert!(panic.is_err());
    assert!(tree.node(status).unwrap().dirty_layout && tree.node(status).unwrap().dirty_paint);
    assert!(!tree.node(peer).unwrap().dirty_paint);
    assert_eq!(
        tree.read_widget(&handle, |label| label.text.clone())
            .unwrap(),
        "Applied before unwind"
    );
    frame(&mut tree, &mut harness);
    assert!(text_in_scene(
        &harness.local_fragment(status_owner).unwrap(),
        "Applied before unwind"
    ));
    assert_eq!(tree.get_absolute_paint_rect(peer).unwrap(), peer_geometry);
    let quiet = frame(&mut tree, &mut harness);
    assert!(!quiet.scene_built && !quiet.visual_changed);
}

#[test]
fn hal407_inconsistent_custom_downcast_is_an_explicit_failure() {
    struct Inconsistent(Label);
    impl WidgetDowncast for Inconsistent {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            &mut self.0
        }
    }
    impl Widget for Inconsistent {
        fn layout(
            &mut self,
            _: &mut crate::core::widget::LayoutContext,
            _: Constraints,
            _: &[NodeId],
        ) -> crate::core::layout::LayoutResult {
            crate::core::layout::LayoutResult::zero()
        }
        fn paint(&self, _: &mut crate::core::widget::PaintContext, _: RectF, _: &[NodeId]) {}
        fn id(&self) -> crate::utils::id::WidgetInternalId {
            crate::utils::id::WidgetInternalId(0)
        }
    }
    let mut tree = WidgetTree::new();
    let node = tree.create_root(Box::new(Inconsistent(Label::new("inner"))), None, 0);
    let handle = tree.widget_handle::<Inconsistent>(node).unwrap();
    let calls = Cell::new(0);
    assert!(matches!(
        tree.update_widget(&handle, |_, _| calls.set(1)),
        Err(WidgetAccessError::TypeMismatch { .. })
    ));
    assert_eq!(calls.get(), 0);
    assert!(matches!(
        tree.widget_handle::<Label>(node),
        Err(WidgetAccessError::TypeMismatch { .. })
    ));
}
