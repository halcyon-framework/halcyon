//! Public construction API: real external Widgets and ordinary tree ownership.

use halcyon::core::composition::{Mount, MountError, build, flex, mount, widget};
use halcyon::core::layout::{Constraints, FlexParams, LayoutResult};
use halcyon::core::math::RectF;
use halcyon::core::rect_authority::{LayoutAuthorityGuard, PaintAuthorityGuard};
use halcyon::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::{NodeId, WidgetAccessError, WidgetHandle, WidgetTree};
use halcyon::utils::id::WidgetInternalId;
use halcyon::widgets::{button::Button, flex::Flex, label::Label};
use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

struct External {
    id: WidgetInternalId,
    mounts: Rc<Cell<usize>>,
    unmounts: Rc<Cell<usize>>,
    drops: Rc<Cell<usize>>,
    refused_adapter: Option<Label>,
}
impl External {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            mounts: Rc::default(),
            unmounts: Rc::default(),
            drops: Rc::default(),
            refused_adapter: None,
        }
    }
}
impl Drop for External {
    fn drop(&mut self) {
        self.drops.set(self.drops.get() + 1);
    }
}
impl WidgetDowncast for External {
    fn as_any(&self) -> &dyn Any {
        self.refused_adapter
            .as_ref()
            .map_or(self, |label| label as &dyn Any)
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
impl Widget for External {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn on_mount(&mut self) {
        self.mounts.set(self.mounts.get() + 1);
    }
    fn on_unmount(&mut self) {
        self.unmounts.set(self.unmounts.get() + 1);
    }
    fn layout(&mut self, _: &mut LayoutContext, _: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::zero()
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
}

type ComponentOutput = (
    WidgetHandle<Flex>,
    (WidgetHandle<Label>, WidgetHandle<External>),
);
fn component(caption: &str, external: External) -> impl Mount<Output = ComponentOutput> {
    flex(
        Flex::column().with_spacing(7.0),
        (
            widget(Label::new(caption))
                .capture()
                .with_flex(FlexParams::fixed(23.0)),
            widget(external).capture(),
        ),
    )
    .capture()
    .with_flex(FlexParams::flexible(1.0))
}

#[test]
fn consumed_nested_outputs_preserve_values_order_and_exact_tree_membership() {
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    let external = External::new();
    let id = external.id;
    let mounts = external.mounts.clone();
    let recipe = flex(
        Flex::row(),
        (
            widget(Label::new("static")).with_flex(FlexParams::fixed(19.0)),
            component("status", external),
            widget(Button::with_text("ordinary")),
            flex(Flex::column(), ()).with_flex(FlexParams::fixed(4.0)),
        ),
    )
    .capture();
    assert_eq!(mounts.get(), 0, "preparation has no mounted effects");
    assert!(tree.children(parent).is_empty());
    let (outer, ((), (inner, (status, external)), (), ())) =
        mount(&mut tree, parent, recipe).unwrap();
    assert_eq!(mounts.get(), 1);
    let outer = tree.resolve_widget(&outer).unwrap();
    let inner = tree.resolve_widget(&inner).unwrap();
    let children = tree.children(outer);
    assert_eq!(children.len(), 4);
    assert_eq!(children[1], inner);
    assert_eq!(tree.children(parent), [outer]);
    assert_eq!(
        tree.children(inner),
        [
            tree.resolve_widget(&status).unwrap(),
            tree.resolve_widget(&external).unwrap()
        ]
    );
    assert_eq!(tree.children(children[3]), []);
    assert_eq!(
        tree.node(children[0]).unwrap().flex,
        FlexParams::fixed(19.0)
    );
    assert_eq!(tree.node(inner).unwrap().flex, FlexParams::flexible(1.0));
    assert_eq!(
        tree.read_widget(&external, Widget::id).unwrap(),
        id,
        "the supplied object is installed once"
    );
    assert_eq!(
        tree.read_widget(&status, |label| label.text.clone())
            .unwrap(),
        "status"
    );
    drop((status, external));
    assert_eq!(
        tree.children(inner).len(),
        2,
        "output metadata owns no mounted Widget"
    );
}

#[test]
fn tuple_arity_zero_through_eight_and_uncaptured_flex_outputs_are_owned() {
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    macro_rules! children {
        ($($caption:literal),*) => {
            mount(&mut tree, parent, flex(Flex::row(), ($(widget(Label::new($caption)),)*))).unwrap()
        };
    }
    let () = children!();
    let ((),) = children!("1");
    let ((), ()) = children!("1", "2");
    let ((), (), ()) = children!("1", "2", "3");
    let ((), (), (), ()) = children!("1", "2", "3", "4");
    let ((), (), (), (), ()) = children!("1", "2", "3", "4", "5");
    let ((), (), (), (), (), ()) = children!("1", "2", "3", "4", "5", "6");
    let ((), (), (), (), (), (), ()) = children!("1", "2", "3", "4", "5", "6", "7");
    let ((), (), (), (), (), (), (), ()) = children!("1", "2", "3", "4", "5", "6", "7", "8");
    for (count, node) in tree.children(parent).into_iter().enumerate() {
        assert_eq!(tree.children(node).len(), count);
    }
}

#[test]
fn independent_instances_removal_and_same_slot_reuse_never_rebind_handles() {
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::row()), None, 0);
    let (left, (old, _)) = mount(&mut tree, parent, component("left", External::new())).unwrap();
    let (right, (peer, _)) = mount(&mut tree, parent, component("right", External::new())).unwrap();
    let left_node = tree.resolve_widget(&left).unwrap();
    let old_node = tree.resolve_widget(&old).unwrap();
    tree.remove_node(left_node);
    assert_eq!(
        tree.resolve_widget(&old),
        Err(WidgetAccessError::RetiredMount)
    );
    assert_eq!(
        tree.resolve_widget(&left),
        Err(WidgetAccessError::RetiredMount)
    );
    // Reoccupy the actual removed slots through the ordinary allocator.
    let mut successors = Vec::new();
    for _ in 0..3 {
        successors
            .push(mount(&mut tree, parent, widget(Label::new("successor")).capture()).unwrap());
    }
    assert!(
        successors
            .iter()
            .any(|handle| tree.resolve_widget(handle) == Ok(old_node))
    );
    assert_eq!(
        tree.resolve_widget(&old),
        Err(WidgetAccessError::RetiredMount)
    );
    tree.update_widget(&peer, |label, effects| {
        label.set_text("right updated");
        effects.invalidate_layout();
    })
    .unwrap();
    assert_eq!(
        tree.read_widget(&peer, |label| label.text.clone()).unwrap(),
        "right updated"
    );
    assert_eq!(
        tree.parent(tree.resolve_widget(&peer).unwrap()),
        Some(tree.resolve_widget(&right).unwrap())
    );
}

#[test]
fn phase_then_parent_refusal_precedes_every_mount_hook_and_tree_change() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::row()), None, 0);
    let calls = Rc::new(Cell::new(0));
    let external = || {
        let mut w = External::new();
        w.mounts = calls.clone();
        w
    };
    let missing = NodeId(usize::MAX);
    for paint in [false, true] {
        let result = if paint {
            let _paint = PaintAuthorityGuard::enter();
            mount(&mut tree, missing, widget(external()))
        } else {
            let _layout = LayoutAuthorityGuard::enter();
            mount(&mut tree, root, widget(external()))
        };
        assert_eq!(result, Err(MountError::WrongPhase));
    }
    assert_eq!(
        mount(&mut tree, missing, widget(external())),
        Err(MountError::ParentMissing { parent: missing })
    );
    assert_eq!(calls.get(), 0);
    assert!(tree.children(root).is_empty());
}

#[test]
fn failed_nested_capture_retires_only_candidate_once_and_keeps_existing_sibling() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::row()), None, 0);
    let sibling = mount(&mut tree, root, widget(Label::new("existing")).capture()).unwrap();
    let valid = External::new();
    let valid_lifetime = (
        valid.mounts.clone(),
        valid.unmounts.clone(),
        valid.drops.clone(),
    );
    let mut invalid = External::new();
    invalid.refused_adapter = Some(Label::new("refused"));
    let invalid_lifetime = (
        invalid.mounts.clone(),
        invalid.unmounts.clone(),
        invalid.drops.clone(),
    );
    let result = mount(
        &mut tree,
        root,
        flex(
            Flex::column(),
            (
                widget(valid).capture(),
                flex(Flex::row(), (widget(invalid).capture(),)).capture(),
            ),
        )
        .capture(),
    );
    assert!(matches!(
        result,
        Err(MountError::Access(WidgetAccessError::TypeMismatch { .. }))
    ));
    for (mounted, unmounted, dropped) in [valid_lifetime, invalid_lifetime] {
        assert_eq!((mounted.get(), unmounted.get(), dropped.get()), (1, 1, 1));
    }
    assert_eq!(
        tree.children(root),
        [tree.resolve_widget(&sibling).unwrap()]
    );
    assert_eq!(
        tree.read_widget(&sibling, |label| label.text.clone())
            .unwrap(),
        "existing"
    );
    assert_eq!(
        tree.drain_pending_removals().len(),
        4,
        "two Flex and two leaves, each retired once"
    );
    let mut bad = External::new();
    bad.refused_adapter = Some(Label::new("leaf refusal"));
    assert!(matches!(
        mount(&mut tree, root, widget(bad).capture()),
        Err(MountError::Access(_))
    ));
    assert_eq!(
        tree.children(root),
        [tree.resolve_widget(&sibling).unwrap()]
    );
    assert_eq!(tree.drain_pending_removals().len(), 1);
}

#[test]
fn scoped_named_outputs_borrow_inputs_run_once_and_install_no_extra_root() {
    struct Outputs {
        captions: Vec<WidgetHandle<Label>>,
        custom: WidgetHandle<External>,
    }
    fn component<'a>(
        names: &'a [String],
        calls: &'a Cell<usize>,
        custom: External,
    ) -> impl Mount<Output = Outputs> + 'a {
        flex(
            Flex::column(),
            build(move |scope| {
                calls.set(calls.get() + 1);
                scope.mount(widget(Label::new("static")))?;
                let captions = scope.mount(flex(
                    Flex::row(),
                    build(|row| {
                        let mut handles = Vec::new();
                        for (i, name) in names.iter().enumerate() {
                            handles.push(
                                row.mount(
                                    widget(Label::new(name.as_str()))
                                        .with_z_order(i as i16)
                                        .capture(),
                                )?,
                            );
                        }
                        if names.len() == 2 {
                            row.mount(widget(Button::with_text("conditional")))?;
                        }
                        Ok(handles)
                    }),
                ))?;
                let (custom, ()) = scope.mount(flex(
                    Flex::row(),
                    (widget(custom).capture(), widget(Label::new("tuple peer"))),
                ))?;
                Ok(Outputs { captions, custom })
            }),
        )
    }
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let calls = Cell::new(0);
    let custom = External::new();
    let mounts = custom.mounts.clone();
    let custom_id = custom.id;
    let output = {
        let names = vec!["one".to_owned(), "two".to_owned()];
        let recipe = component(&names, &calls, custom);
        assert_eq!((calls.get(), mounts.get()), (0, 0));
        assert!(tree.children(root).is_empty());
        mount(&mut tree, root, recipe).unwrap()
    };
    assert_eq!((calls.get(), mounts.get()), (1, 1));
    let &[column] = tree.children(root).as_slice() else {
        panic!("one actual content root")
    };
    let children = tree.children(column);
    assert_eq!(children.len(), 3);
    let row = tree.children(children[1]);
    assert_eq!(row.len(), 3);
    assert_eq!(
        row[..2],
        output
            .captions
            .iter()
            .map(|h| tree.resolve_widget(h).unwrap())
            .collect::<Vec<_>>()
    );
    assert_eq!(tree.children(children[2]).len(), 2);
    assert_eq!(
        tree.read_widget(&output.custom, Widget::id).unwrap(),
        custom_id
    );
    assert_eq!(
        tree.read_widget(&output.captions[1], |w| w.text.clone())
            .unwrap(),
        "two"
    );
    let mut count = 0;
    tree.for_each_node_in_stable_order(|_| count += 1);
    assert_eq!(
        count, 10,
        "root, actual column and its eight declared descendants; no build nodes"
    );
}

#[test]
fn recipe_z_order_last_value_and_capture_order_preserve_insertion_and_flex() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let (a, (), (b, ()), ()) = mount(
        &mut tree,
        root,
        flex(
            Flex::row(),
            (
                widget(Label::new("a"))
                    .with_z_order(-1)
                    .capture()
                    .with_z_order(9)
                    .with_flex(FlexParams::fixed(21.0)),
                widget(Label::new("static"))
                    .with_z_order(4)
                    .with_z_order(-7),
                flex(Flex::column(), ())
                    .with_z_order(2)
                    .capture()
                    .with_flex(FlexParams::fixed(22.0))
                    .with_z_order(-3),
                flex(Flex::column(), ())
                    .with_z_order(5)
                    .with_z_order(12)
                    .with_flex(FlexParams::fixed(23.0)),
            ),
        ),
    )
    .unwrap();
    let parent = tree.children(root)[0];
    let children = tree.children(parent);
    assert_eq!(children[0], tree.resolve_widget(&a).unwrap());
    assert_eq!(children[2], tree.resolve_widget(&b).unwrap());
    assert_eq!(
        children
            .iter()
            .map(|&n| tree.node(n).unwrap().z_order)
            .collect::<Vec<_>>(),
        [9, -7, -3, 12]
    );
    assert_eq!(tree.node(parent).unwrap().z_order, 0);
    for (index, width) in [(0, 21.0), (2, 22.0), (3, 23.0)] {
        assert_eq!(
            tree.node(children[index]).unwrap().flex,
            FlexParams::fixed(width)
        );
    }
    let before_capture = mount(
        &mut tree,
        root,
        widget(Label::new("last"))
            .with_z_order(8)
            .with_flex(FlexParams::fixed(24.0))
            .capture(),
    )
    .unwrap();
    assert_eq!(
        tree.node(tree.resolve_widget(&before_capture).unwrap())
            .unwrap()
            .z_order,
        8
    );
}

#[test]
fn scoped_propagated_child_error_removes_enclosing_candidates_and_prior_children_once() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let peer = mount(&mut tree, root, widget(Label::new("existing")).capture()).unwrap();
    let valid = External::new();
    let valid_life = (valid.unmounts.clone(), valid.drops.clone());
    let mut bad = External::new();
    bad.refused_adapter = Some(Label::new("refused"));
    let bad_life = (bad.unmounts.clone(), bad.drops.clone());
    let result = mount(
        &mut tree,
        root,
        flex(
            Flex::column(),
            build(|scope| {
                scope.mount(widget(valid).capture())?;
                scope.mount(flex(
                    Flex::row(),
                    build(|nested| {
                        nested.mount(widget(Label::new("earlier nested child")).capture())?;
                        nested.mount(widget(bad).capture())?;
                        Ok(())
                    }),
                ))?;
                Ok(())
            }),
        ),
    );
    assert!(matches!(
        result,
        Err(MountError::Access(WidgetAccessError::TypeMismatch { .. }))
    ));
    assert_eq!(tree.children(root), [tree.resolve_widget(&peer).unwrap()]);
    assert_eq!(tree.drain_pending_removals().len(), 5);
    for (unmounts, drops) in [valid_life, bad_life] {
        assert_eq!((unmounts.get(), drops.get()), (1, 1));
    }
}

#[test]
fn scoped_handled_capture_error_allows_next_mount_without_duplicate_cleanup() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut bad = External::new();
    bad.refused_adapter = Some(Label::new("refused"));
    let lifetime = (bad.unmounts.clone(), bad.drops.clone());
    let output = mount(
        &mut tree,
        root,
        flex(
            Flex::column(),
            build(|scope| {
                assert!(matches!(
                    scope.mount(widget(bad).capture()),
                    Err(MountError::Access(_))
                ));
                scope.mount(widget(Label::new("following child")).capture())
            }),
        ),
    )
    .unwrap();
    let parent = tree.children(root)[0];
    assert_eq!(
        tree.children(parent),
        [tree.resolve_widget(&output).unwrap()]
    );
    assert_eq!(tree.drain_pending_removals().len(), 1);
    assert_eq!(
        tree.read_widget(&output, |w| w.text.clone()).unwrap(),
        "following child"
    );
    assert_eq!((lifetime.0.get(), lifetime.1.get()), (1, 1));
}
