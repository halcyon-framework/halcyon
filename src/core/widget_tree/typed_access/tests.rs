use super::*;
use crate::{
    core::{
        app::RetainedSceneTestHarness,
        event::{InteractionDomains, WindowId},
        layout::Constraints,
        math::{RectF, Size},
        paint::Color,
        rect_authority::{LayoutAuthorityGuard, PaintAuthorityGuard},
        scene::SceneNode,
        theme::Theme,
        widget::WidgetDowncast,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{combo_box::ComboBox, flex::Flex, label::Label, text_field::TextField},
};
use std::cell::Cell;

#[test]
fn hal425c_wrong_type_enrollment_refuses_before_role_validation() {
    use crate::{
        core::app::{ActionBindingError, AppContext},
        runtime::actions::{ActionExposure, ActionId, ActionKey, ActionTarget},
        widgets::button::Button,
    };

    let mut tree = WidgetTree::new();
    let label = tree.create_root(Box::new(Label::new("unchanged")), None, 0);
    let handle = tree.widget_handle::<Label>(label).unwrap();
    let wrong = WidgetHandle::<Button> {
        mount:       handle.mount.clone(),
        widget_type: PhantomData,
    };
    let mut app = AppContext::new(Theme::light());
    let exposure = ActionExposure::new(ActionKey::unit(ActionId::ACTIVATE).request(()), ActionTarget::contextual());

    assert!(matches!(app.bind_action_widget_handle(&mut tree, &wrong, exposure), Err(ActionBindingError::Access(WidgetAccessError::TypeMismatch { .. }))));
    assert!(matches!(app.set_action_widget_gate_handle(&tree, &wrong, false), Err(ActionBindingError::Access(WidgetAccessError::TypeMismatch { .. }))));
    assert_eq!(tree.read_widget(&handle, |label| label.text.clone()).unwrap(), "unchanged");
}

#[test]
fn hal407_label_text_validates_before_conversion_in_the_normal_refusal_order() {
    struct Input<'a>(&'a Cell<usize>);
    impl<'a> From<Input<'a>> for Cow<'a, str> {
        fn from(input: Input<'a>) -> Self {
            input.0.set(input.0.get() + 1);
            Cow::Borrowed("original λ")
        }
    }

    let calls = Cell::new(0);
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let node = tree.add_child(root, Box::new(Label::new("original λ")), None, 0);
    let handle = tree.widget_handle::<Label>(node).unwrap();
    let retired_node = tree.add_child(root, Box::new(Label::new("original λ")), None, 0);
    let retired = tree.widget_handle::<Label>(retired_node).unwrap();
    tree.remove_node(retired_node);
    let mut other = WidgetTree::new();
    let (widget, _, rect) = tree.take_widget(node).unwrap();
    let before: Vec<_> = tree
        .iter_nodes()
        .map(|(node, value)| (node, value.dirty_layout, value.dirty_paint, value.dirty_composition))
        .collect();
    for paint in [false, true] {
        if paint {
            let _paint = PaintAuthorityGuard::enter();
            assert_eq!(tree.set_label_text(&handle, Input(&calls)), Err(WidgetAccessError::WrongPhase));
            assert_eq!(other.set_label_text(&handle, Input(&calls)), Err(WidgetAccessError::WrongPhase));
            assert_eq!(tree.set_label_text(&retired, Input(&calls)), Err(WidgetAccessError::WrongPhase));
        } else {
            let _layout = LayoutAuthorityGuard::enter();
            assert_eq!(tree.set_label_text(&handle, Input(&calls)), Err(WidgetAccessError::WrongPhase));
            assert_eq!(other.set_label_text(&handle, Input(&calls)), Err(WidgetAccessError::WrongPhase));
            assert_eq!(tree.set_label_text(&retired, Input(&calls)), Err(WidgetAccessError::WrongPhase));
        }
    }
    assert_eq!(tree.set_label_text(&handle, Input(&calls)), Err(WidgetAccessError::TemporarilyUnavailable));
    assert_eq!(other.set_label_text(&handle, Input(&calls)), Err(WidgetAccessError::WrongTree));
    assert_eq!(tree.set_label_text(&retired, Input(&calls)), Err(WidgetAccessError::RetiredMount));
    assert_eq!(
        tree.iter_nodes()
            .map(|(node, value)| (node, value.dirty_layout, value.dirty_paint, value.dirty_composition))
            .collect::<Vec<_>>(),
        before
    );
    {
        let _layout = LayoutAuthorityGuard::enter();
        tree.restore_widget(node, widget, rect);
    }
    let host = tree.add_child(root, Box::new(ComboBox::simple(vec!["one".into()])), None, 0);
    let id = tree.composite_editor_id(tree.widget_id_for_node(host).unwrap()).unwrap();
    let child = tree.widget_handle::<TextField>(tree.composite_child(&id).unwrap()).unwrap();
    let protected = WidgetHandle::<Label> {
        mount:       child.mount.clone(),
        widget_type: PhantomData,
    };
    assert_eq!(tree.set_label_text(&protected, Input(&calls)), Err(WidgetAccessError::OwnerContextRequired));
    let wrong_type = WidgetHandle::<Label> {
        mount:       tree.widget_handle::<Flex>(root).unwrap().mount,
        widget_type: PhantomData,
    };
    assert!(matches!(tree.set_label_text(&wrong_type, Input(&calls)), Err(WidgetAccessError::TypeMismatch { .. })));
    assert_eq!(calls.get(), 0, "refused access never converts the input");
    assert_eq!(tree.set_label_text(&handle, Input(&calls)), Ok(false));
    assert_eq!(calls.get(), 1, "one conversion after successful admission");
    assert_eq!(tree.read_widget(&handle, |label| label.text.clone()).unwrap(), "original λ");
}

#[test]
fn hal407_label_text_keeps_equal_frames_idle_and_layouts_a_changed_caption() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let group = tree.add_child(root, Box::new(Flex::column()), None, 0);
    let node = tree.add_child(group, Box::new(Label::new("Clicks: 0")), None, 0);
    let peer = tree.add_child(root, Box::new(Label::new("Peer")), None, 0);
    // Populate ordinary peers to exercise the real accelerated hit-cache owner.
    for _ in tree.node_count()..crate::core::widget_tree::HIT_TEST_ACCEL_THRESHOLD {
        tree.add_child(root, Box::new(Label::new("Grid peer")), None, 0);
    }
    let handle = tree.widget_handle::<Label>(node).unwrap();
    let peer_handle = tree.widget_handle::<Label>(peer).unwrap();
    let owner = tree.widget_id_for_node(node).unwrap();
    let peer_owner = tree.widget_id_for_node(peer).unwrap();
    let mut harness = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new();
    let icons = crate::core::icons::builtin_registry();
    let theme = Theme::light();
    let mut frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness| {
        harness.frame(tree, root, Constraints::tight(Size::new(300.0, 200.0)), &theme, &mut text, &icons)
    };
    frame(&mut tree, &mut harness);
    let first = harness.local_fragment(owner).unwrap();
    let peer_first = harness.local_fragment(peer_owner).unwrap();
    tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 300.0, 200.0));
    assert!(tree.has_current_hit_test_grid());
    // The ordinary frame update acquires every widget's animation mount and
    // evicts hit grids independently of caption projection. Establish that
    // control before checking the new operation's own cache/effect boundary.
    let control = frame(&mut tree, &mut harness);
    assert!(!control.scene_built && !control.visual_changed && !control.needs_next_frame);
    assert!(!tree.has_current_hit_test_grid());
    tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 300.0, 200.0));
    let cache = tree.hit_test_grid.as_ref().unwrap() as *const _;
    let buffer = tree.read_widget(&handle, |label| label.text.as_ptr() as usize).unwrap();
    assert_eq!(tree.set_label_text(&handle, "Clicks: 0"), Ok(false));
    assert_eq!(tree.read_widget(&handle, |label| label.text.as_ptr() as usize).unwrap(), buffer);
    assert!(tree.has_current_hit_test_grid());
    assert_eq!(tree.hit_test_grid.as_ref().unwrap() as *const _, cache);
    assert!(!tree.node(node).unwrap().dirty_layout && !tree.node(node).unwrap().dirty_paint);
    assert!(!tree.node(group).unwrap().dirty_composition);
    let quiet = frame(&mut tree, &mut harness);
    assert!(!quiet.scene_built && !quiet.visual_changed && !quiet.needs_next_frame);
    assert!(Arc::ptr_eq(&first, &harness.local_fragment(owner).unwrap()));
    assert!(Arc::ptr_eq(&peer_first, &harness.local_fragment(peer_owner).unwrap()));
    assert!(!tree.has_current_hit_test_grid(), "same ordinary update bookkeeping as the control frame");
    tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 300.0, 200.0));
    assert!(tree.has_current_hit_test_grid());
    assert_eq!(tree.set_label_text(&handle, String::from("Clicks: 100 — changed λ")), Ok(true));
    assert!(tree.node(node).unwrap().dirty_layout && tree.node(node).unwrap().dirty_paint);
    assert!(tree.node(group).unwrap().dirty_layout);
    assert!(!tree.node(peer).unwrap().dirty_layout && !tree.node(peer).unwrap().dirty_paint);
    // The existing collector records geometry dirtiness; the normal frame owns
    // hit-grid refresh, rather than a separate eager eviction by this property.
    let changed = frame(&mut tree, &mut harness);
    assert!(changed.scene_built && changed.visual_changed);
    assert!(text_in_scene(&changed.scene_root, "Clicks: 100 — changed λ"));
    assert!(!tree.node(node).unwrap().dirty_layout && !tree.node(node).unwrap().dirty_paint);
    assert_eq!(tree.widget_handle::<Label>(node).unwrap(), handle);
    assert_eq!(tree.widget_id_for_node(node), Some(owner));
    assert_eq!(tree.resolve_widget(&peer_handle), Ok(peer));
    assert_eq!(tree.read_widget(&peer_handle, |label| label.text.clone()).unwrap(), "Peer");
    // Existing unrelated dirtiness is neither cleared nor expanded by equality.
    tree.update_widget(&handle, |_, effects| effects.invalidate_paint()).unwrap();
    assert_eq!(tree.set_label_text(&handle, "Clicks: 100 — changed λ"), Ok(false));
    assert!(tree.node(node).unwrap().dirty_paint && !tree.node(node).unwrap().dirty_layout);
    assert!(!tree.node(peer).unwrap().dirty_layout && !tree.node(peer).unwrap().dirty_paint);
}

#[test]
fn hal407_lease_and_phase_errors_preserve_exact_mount_and_validation_order() {
    let mut tree = WidgetTree::new();
    let node = tree.create_root(Box::new(Label::new("original")), None, 0);
    let handle = tree.widget_handle::<Label>(node).unwrap();
    let owner = tree.widget_id_for_node(node).unwrap();
    let (widget, _, rect) = tree.take_widget(node).unwrap();
    let calls = Cell::new(0);
    assert_eq!(tree.resolve_widget(&handle), Err(WidgetAccessError::TemporarilyUnavailable));
    assert_eq!(tree.widget_handle::<Label>(node), Err(WidgetAccessError::TemporarilyUnavailable));
    assert_eq!(tree.any_widget_handle(node), Err(WidgetAccessError::TemporarilyUnavailable));
    assert_eq!(tree.typed_widget_handle::<Label>(&handle.erase()), Err(WidgetAccessError::TemporarilyUnavailable));
    assert_eq!(tree.read_widget(&handle, |_| calls.set(calls.get() + 1)), Err(WidgetAccessError::TemporarilyUnavailable));
    assert_eq!(tree.update_widget(&handle, |_, _| calls.set(calls.get() + 1)), Err(WidgetAccessError::TemporarilyUnavailable));
    {
        let _layout = LayoutAuthorityGuard::enter();
        assert_eq!(tree.update_widget(&handle, |_, _| calls.set(calls.get() + 1)), Err(WidgetAccessError::WrongPhase));
        tree.restore_widget(node, widget, rect);
    }
    assert_eq!(tree.widget_handle::<Label>(node).unwrap(), handle);
    assert_eq!(tree.widget_id_for_node(node), Some(owner));
    assert_eq!(tree.read_widget(&handle, |label| label.text.clone()).unwrap(), "original");
    let mut other = WidgetTree::new();
    {
        let _paint = PaintAuthorityGuard::enter();
        assert_eq!(other.update_widget(&handle, |_, _| calls.set(calls.get() + 1)), Err(WidgetAccessError::WrongPhase));
        assert_eq!(tree.update_widget(&handle, |_, _| calls.set(calls.get() + 1)), Err(WidgetAccessError::WrongPhase));
    }
    assert_eq!(calls.get(), 0);
    assert_eq!(other.resolve_widget(&handle), Err(WidgetAccessError::WrongTree));
}

#[test]
fn hal407_text_field_projection_uses_shared_phase_lease_and_type_admission() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let node = tree.add_child(root, Box::new(TextField::new().with_text("equal")), None, 0);
    let handle = tree.widget_handle::<TextField>(node).unwrap();
    let (widget, _, rect) = tree.take_widget(node).unwrap();
    assert_eq!(tree.set_text_field_text(&handle, "equal"), Err(WidgetAccessError::TemporarilyUnavailable));
    let mut other = WidgetTree::new();
    {
        let _layout = LayoutAuthorityGuard::enter();
        assert_eq!(tree.set_text_field_text(&handle, "equal"), Err(WidgetAccessError::WrongPhase));
        assert_eq!(other.set_text_field_text(&handle, "equal"), Err(WidgetAccessError::WrongPhase));
        tree.restore_widget(node, widget, rect);
    }
    {
        let _paint = PaintAuthorityGuard::enter();
        assert_eq!(tree.set_text_field_text(&handle, "equal"), Err(WidgetAccessError::WrongPhase));
    }
    assert_eq!(tree.set_text_field_text(&handle, "equal"), Ok(false));
    let label = tree.add_child(root, Box::new(Label::new("equal")), None, 0);
    let wrong = WidgetHandle::<TextField> {
        mount:       tree.widget_handle::<Label>(label).unwrap().mount,
        widget_type: PhantomData,
    };
    assert!(matches!(tree.set_text_field_text(&wrong, "equal"), Err(WidgetAccessError::TypeMismatch { .. })));
    assert_eq!(tree.read_widget(&handle, |field| field.text().to_owned()).unwrap(), "equal");
}

#[test]
fn hal407_protected_editor_refuses_before_type_and_qualified_owner_still_updates() {
    use crate::core::{composite_text_edit::CompositeEditorOwnerContext, event_router::EventRouter};
    let mut tree = WidgetTree::new();
    let host = tree.create_root(Box::new(ComboBox::simple(vec!["one".into()])), None, 0);
    let id = tree.composite_editor_id(tree.widget_id_for_node(host).unwrap()).unwrap();
    let child = tree.composite_child(&id).unwrap();
    let handle = tree.widget_handle::<TextField>(child).unwrap();
    assert_eq!(tree.resolve_widget(&handle), Ok(child), "identity alone grants no state access");
    assert_eq!(tree.typed_widget_handle::<TextField>(&handle.erase()).unwrap(), handle);
    let calls = Cell::new(0);
    assert_eq!(tree.read_widget(&handle, |_| calls.set(1)), Err(WidgetAccessError::OwnerContextRequired));
    assert_eq!(tree.update_widget(&handle, |_, _| calls.set(1)), Err(WidgetAccessError::OwnerContextRequired));
    assert_eq!(tree.set_text_field_text(&handle, "ordinary projection"), Err(WidgetAccessError::OwnerContextRequired));
    // Private construction tests precedence even if concrete type is inconsistent.
    let wrong = WidgetHandle::<Label> {
        mount:       handle.mount.clone(),
        widget_type: PhantomData,
    };
    assert_eq!(tree.read_widget(&wrong, |_| calls.set(1)), Err(WidgetAccessError::OwnerContextRequired));
    assert_eq!(tree.update_widget(&wrong, |_, _| calls.set(1)), Err(WidgetAccessError::OwnerContextRequired));
    assert_eq!(calls.get(), 0);
    let mut router = EventRouter::new();
    let mut domains = InteractionDomains::new();
    let mut text = FontManagerTextEngine::new();
    let mut cx = CompositeEditorOwnerContext {
        tree:          &mut tree,
        router:        &mut router,
        domain:        domains.primary_state_mut(),
        text_engine:   &mut text,
        frame_time_ms: 0,
    };
    let original = cx.snapshot(&id).unwrap().text;
    assert_eq!(cx.tree.set_text_field_text(&handle, &original), Err(WidgetAccessError::OwnerContextRequired));
    assert_eq!(cx.snapshot(&id).unwrap().text, original, "even an equal value cannot access a protected editor");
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
    assert!(!live_root.mount.is_live(), "tree destruction retires its live mounts");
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
        harness.frame_with_appearance(tree, root, Constraints::tight(Size::new(300.0, 100.0)), &theme, &mut text, &icons, &domains, WindowId::PRIMARY)
    };
    frame(&mut tree, &mut harness);
    let first = harness.local_fragment(status_owner).unwrap();
    let peer_first = harness.local_fragment(peer_owner).unwrap();
    let geometry = tree.get_absolute_paint_rect(status).unwrap();
    let peer_geometry = tree.get_absolute_paint_rect(peer).unwrap();
    assert!(text_in_scene(&first, "Clicks: 0"));
    tree.hit_test_grid = Some(crate::core::hit_test::HitTestGrid::new(RectF::new(0.0, 0.0, 300.0, 100.0), 32.0, 32.0));
    let cache = tree.hit_test_grid.as_ref().unwrap() as *const _;
    assert_eq!(tree.read_widget(&handle, |label| label.text.clone()).unwrap(), "Clicks: 0");
    tree.update_widget(&handle, |_, _| ()).unwrap();
    assert!(matches!(tree.widget_handle::<Flex>(status), Err(WidgetAccessError::TypeMismatch { .. })));
    assert_eq!(tree.hit_test_grid.as_ref().unwrap() as *const _, cache);
    assert!(!tree.node(status).unwrap().dirty_layout && !tree.node(status).unwrap().dirty_paint);
    let quiet = frame(&mut tree, &mut harness);
    assert!(!quiet.scene_built && !quiet.visual_changed);
    assert!(Arc::ptr_eq(&first, &harness.local_fragment(status_owner).unwrap()));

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
    assert!(!Arc::ptr_eq(&first, &harness.local_fragment(status_owner).unwrap()));
    assert!(Arc::ptr_eq(&peer_first, &harness.local_fragment(peer_owner).unwrap()));

    tree.update_widget(&handle, |label, effects| {
        effects.invalidate_layout();
        label.set_text("Clicks: 1");
    })
    .unwrap();
    assert!(tree.node(status).unwrap().dirty_layout && tree.node(group).unwrap().dirty_layout);
    assert!(!tree.node(peer).unwrap().dirty_layout);
    frame(&mut tree, &mut harness);
    assert!(text_in_scene(&harness.local_fragment(status_owner).unwrap(), "Clicks: 1"));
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
    assert_eq!(tree.read_widget(&handle, |label| label.text.clone()).unwrap(), "Applied before unwind");
    frame(&mut tree, &mut harness);
    assert!(text_in_scene(&harness.local_fragment(status_owner).unwrap(), "Applied before unwind"));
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
        fn layout(&mut self, _: &mut crate::core::widget::LayoutContext, _: Constraints, _: &[NodeId]) -> crate::core::layout::LayoutResult {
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
    assert!(matches!(tree.update_widget(&handle, |_, _| calls.set(1)), Err(WidgetAccessError::TypeMismatch { .. })));
    assert_eq!(calls.get(), 0);
    assert!(matches!(tree.widget_handle::<Label>(node), Err(WidgetAccessError::TypeMismatch { .. })));
}
