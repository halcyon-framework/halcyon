//! External HAL-407 consumer qualification; no private access or caller downcasts.

use halcyon::{
    core::{
        layout::{Constraints, LayoutResult},
        math::RectF,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetAccessError, WidgetHandle, WidgetTree},
    },
    utils::id::WidgetInternalId,
    widgets::{button::Button, flex::Flex, label::Label, text_field::TextField},
};
use std::{any::Any, cell::Cell, collections::HashSet, hash::Hash, rc::Rc};

// Deliberately not Clone/Eq/Hash/Send/Sync: the handle must not inherit bounds.
struct ExternalWidget {
    id:      WidgetInternalId,
    value:   String,
    dropped: Rc<Cell<usize>>,
}
impl Drop for ExternalWidget {
    fn drop(&mut self) {
        self.dropped.set(self.dropped.get() + 1);
    }
}
impl WidgetDowncast for ExternalWidget {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
impl Widget for ExternalWidget {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn layout(&mut self, _: &mut LayoutContext, _: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::zero()
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
}

#[test]
fn hal407_text_field_projection_clamps_before_comparing_and_retains_mount_scope() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let node = tree.add_child(root, Box::new(TextField::new().with_max_len(Some(3)).with_text("é")), None, 0);
    let handle = tree.widget_handle::<TextField>(node).unwrap();
    let owner = tree.widget_id_for_node(node).unwrap();
    let peer = tree.add_child(root, Box::new(Label::new("Peer")), None, 0);
    let peer_handle = tree.widget_handle::<Label>(peer).unwrap();
    for node in [root, node, peer] {
        let node = tree.node_mut(node).unwrap();
        node.dirty_layout = false;
        node.dirty_paint = false;
        node.dirty_composition = false;
    }
    let buffer = tree.read_widget(&handle, |field| field.text().as_ptr() as usize).unwrap();
    assert_eq!(tree.set_text_field_text(&handle, "éλ"), Ok(false));
    assert_eq!(tree.read_widget(&handle, |field| field.text().as_ptr() as usize).unwrap(), buffer);
    for node in [root, node, peer] {
        let node = tree.node(node).unwrap();
        assert!(!node.dirty_layout && !node.dirty_paint && !node.dirty_composition);
    }
    assert_eq!(tree.set_text_field_text(&handle, "Ωλ"), Ok(true));
    assert_eq!(tree.read_widget(&handle, |field| field.text().to_owned()).unwrap(), "Ω");
    assert!(tree.node(node).unwrap().dirty_layout && tree.node(node).unwrap().dirty_paint);
    assert!(tree.node(root).unwrap().dirty_layout);
    assert!(!tree.node(peer).unwrap().dirty_layout && !tree.node(peer).unwrap().dirty_paint);
    assert_eq!(tree.widget_handle::<TextField>(node).unwrap(), handle);
    assert_eq!(tree.widget_id_for_node(node), Some(owner));
    let mut other = WidgetTree::new();
    assert_eq!(other.set_text_field_text(&handle, "Ω"), Err(WidgetAccessError::WrongTree));
    tree.replace_widget_only(node, Box::new(TextField::new().with_text("Ω")));
    let successor = tree.widget_handle::<TextField>(node).unwrap();
    assert_ne!(successor, handle);
    assert_eq!(tree.set_text_field_text(&handle, "Ω"), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.read_widget(&successor, |field| field.text().to_owned()).unwrap(), "Ω");
    assert_eq!(tree.resolve_widget(&peer_handle), Ok(peer));
    assert_eq!(tree.read_widget(&peer_handle, |label| label.text.clone()).unwrap(), "Peer");
}

#[test]
fn hal407_label_text_accepts_borrowed_and_owned_values_without_reviving_old_mounts() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let node = tree.add_child(root, Box::new(Label::new("borrowed λ")), None, 0);
    let label = tree.widget_handle::<Label>(node).unwrap();
    let owner = tree.widget_id_for_node(node).unwrap();
    let peer = tree.add_child(root, Box::new(Label::new("Peer")), None, 0);
    let peer_handle = tree.widget_handle::<Label>(peer).unwrap();
    let original_buffer = tree.read_widget(&label, |label| label.text.as_ptr() as usize).unwrap();
    assert_eq!(tree.set_label_text(&label, "borrowed λ"), Ok(false));
    assert_eq!(tree.read_widget(&label, |label| label.text.as_ptr() as usize).unwrap(), original_buffer);
    assert_eq!(tree.set_label_text(&label, "changed borrowed é"), Ok(true));
    let owned = String::from("moved owned λ");
    let owned_buffer = owned.as_ptr() as usize;
    assert_eq!(tree.set_label_text(&label, owned), Ok(true));
    assert_eq!(tree.read_widget(&label, |label| label.text.as_ptr() as usize).unwrap(), owned_buffer, "owned String buffer transfers without a second copy");
    assert_eq!(tree.set_label_text(&label, String::from("moved owned λ")), Ok(false));
    assert_eq!(tree.read_widget(&label, |label| label.text.as_ptr() as usize).unwrap(), owned_buffer);
    assert_eq!(tree.widget_handle::<Label>(node).unwrap(), label);
    assert_eq!(tree.widget_id_for_node(node), Some(owner));
    let mut other = WidgetTree::new();
    let other_node = other.create_root(Box::new(Label::new("moved owned λ")), None, 0);
    let other_handle = other.widget_handle::<Label>(other_node).unwrap();
    assert_eq!(other.set_label_text(&label, "moved owned λ"), Err(WidgetAccessError::WrongTree));
    assert_eq!(other.read_widget(&other_handle, |label| label.text.clone()).unwrap(), "moved owned λ");

    tree.replace_widget_only(node, Box::new(Label::new("moved owned λ")));
    let replacement = tree.widget_handle::<Label>(node).unwrap();
    assert_ne!(replacement, label);
    assert_eq!(tree.set_label_text(&label, "moved owned λ"), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.set_label_text(&label, String::from("stale")), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.read_widget(&replacement, |label| label.text.clone()).unwrap(), "moved owned λ");
    tree.remove_node(node);
    let reused = tree.add_child(root, Box::new(Label::new("recycled é")), None, 0);
    assert_eq!(reused, node);
    let successor = tree.widget_handle::<Label>(reused).unwrap();
    assert_eq!(tree.set_label_text(&replacement, "recycled é"), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.set_label_text(&label, "recycled é"), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.read_widget(&successor, |label| label.text.clone()).unwrap(), "recycled é");
    assert_eq!(tree.resolve_widget(&peer_handle), Ok(peer));
    assert_eq!(tree.read_widget(&peer_handle, |label| label.text.clone()).unwrap(), "Peer");
}

#[test]
fn hal407_external_widget_and_label_use_checked_public_access() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let dropped = Rc::new(Cell::new(0));
    let node = tree.add_child(
        root,
        Box::new(ExternalWidget {
            id:      WidgetInternalId::new(),
            value:   "before".into(),
            dropped: dropped.clone(),
        }),
        None,
        0,
    );
    let custom = tree.widget_handle::<ExternalWidget>(node).unwrap();
    let label_node = tree.add_child(root, Box::new(Label::new("before")), None, 0);
    let label = tree.widget_handle::<Label>(label_node).unwrap();
    tree.update_widget(&custom, |widget, effects| {
        widget.value = "after".into();
        effects.invalidate_paint();
    })
    .unwrap();
    tree.update_widget(&label, |widget, effects| {
        effects.invalidate_layout();
        widget.set_text("after");
    })
    .unwrap();
    assert_eq!(tree.read_widget(&custom, |widget| widget.value.clone()).unwrap(), "after");
    assert_eq!(tree.read_widget(&label, |widget| widget.text.clone()).unwrap(), "after");
    assert!(matches!(tree.widget_handle::<Button>(label_node), Err(WidgetAccessError::TypeMismatch { .. })));
    assert!(matches!(tree.typed_widget_handle::<Button>(&label.erase()), Err(WidgetAccessError::TypeMismatch { .. })));
    assert_eq!(tree.widget_handle::<Label>(NodeId(usize::MAX)), Err(WidgetAccessError::NodeMissing));
    assert_eq!(tree.any_widget_handle(NodeId(usize::MAX)), Err(WidgetAccessError::NodeMissing));
    drop(tree);
    assert_eq!(dropped.get(), 1, "retained identity does not retain widget resources");
    drop(custom);
    assert_eq!(dropped.get(), 1);
}

#[test]
fn hal407_metadata_bounds_erasure_hashing_and_thread_transport_are_independent_of_widgets() {
    fn require<T: Clone + std::fmt::Debug + Eq + Hash + Send + Sync>() {}
    require::<WidgetHandle<ExternalWidget>>();
    require::<WidgetHandle<dyn Widget>>();
    let mut tree = WidgetTree::new();
    let node = tree.create_root(Box::new(Label::new("hello")), None, 0);
    let label = tree.widget_handle::<Label>(node).unwrap();
    let erased = label.erase();
    let returned = std::thread::spawn(move || erased).join().unwrap();
    assert_eq!(tree.typed_widget_handle::<Label>(&returned).unwrap(), label);
    let mut set = HashSet::new();
    assert!(set.insert(label.clone()));
    assert!(!set.insert(tree.widget_handle::<Label>(node).unwrap()));
    let mut other = WidgetTree::new();
    let other_node = other.create_root(Box::new(Label::new("other")), None, 0);
    assert_eq!(node, other_node);
    assert_eq!(tree.widget_id_for_node(node), other.widget_id_for_node(other_node));
    assert!(set.insert(other.widget_handle::<Label>(other_node).unwrap()));
    assert_eq!(other.resolve_widget(&label), Err(WidgetAccessError::WrongTree));
    let calls = Cell::new(0);
    assert_eq!(other.read_widget(&label, |_| calls.set(1)), Err(WidgetAccessError::WrongTree));
    assert_eq!(other.update_widget(&label, |_, _| calls.set(1)), Err(WidgetAccessError::WrongTree));
    assert_eq!(calls.get(), 0);
}

#[test]
fn hal407_true_same_type_replacement_and_reused_slot_never_revive_old_handles() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let node = tree.add_child(root, Box::new(Label::new("first")), None, 0);
    let owner = tree.widget_id_for_node(node).unwrap();
    let old = tree.widget_handle::<Label>(node).unwrap();
    tree.replace_widget_only(node, Box::new(Label::new("replacement")));
    assert_eq!(tree.widget_id_for_node(node), Some(owner));
    let current = tree.widget_handle::<Label>(node).unwrap();
    assert_ne!(old, current);
    let calls = Cell::new(0);
    assert_eq!(tree.read_widget(&old, |_| calls.set(1)), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.update_widget(&old, |_, _| calls.set(1)), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.typed_widget_handle::<Label>(&old.erase()), Err(WidgetAccessError::RetiredMount));
    tree.remove_node(node);
    assert_eq!(tree.any_widget_handle(node), Err(WidgetAccessError::NodeMissing));
    let reused = tree.add_child(root, Box::new(Label::new("successor")), None, 0);
    assert_eq!(reused, node);
    assert_eq!(tree.resolve_widget(&current), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&old), Err(WidgetAccessError::RetiredMount));
    assert_eq!(
        tree.read_widget(&tree.widget_handle::<Label>(reused).unwrap(), |widget| { widget.text.clone() })
            .unwrap(),
        "successor"
    );
    assert_eq!(calls.get(), 0);
}

struct Inspector {
    root:  WidgetHandle<Flex>,
    value: WidgetHandle<Label>,
}
impl Inspector {
    fn mount(tree: &mut WidgetTree, parent: NodeId, caption: &str) -> Self {
        let root = tree.add_child(parent, Box::new(Flex::column()), None, 0);
        let value = tree.add_child(root, Box::new(Label::new(caption)), None, 0);
        Self {
            root:  tree.widget_handle(root).unwrap(),
            value: tree.widget_handle(value).unwrap(),
        }
    }
    fn project(&self, tree: &mut WidgetTree, text: &str) -> Result<(), WidgetAccessError> {
        tree.update_widget(&self.value, |label, effects| {
            if label.text != text {
                effects.invalidate_layout();
                label.set_text(text);
            }
        })
    }
}

#[test]
fn hal407_nested_independent_inspectors_reject_delayed_results_after_recreation() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let left = Inspector::mount(&mut tree, root, "A");
    let right = Inspector::mount(&mut tree, root, "B");
    let nested_parent = tree.resolve_widget(&left.root).unwrap();
    let nested = Inspector::mount(&mut tree, nested_parent, "nested A");
    left.project(&mut tree, "A2").unwrap();
    nested.project(&mut tree, "nested A2").unwrap();
    assert_eq!(tree.read_widget(&right.value, |label| label.text.clone()).unwrap(), "B");
    let delayed_target = left.value.clone();
    let old_root = tree.resolve_widget(&left.root).unwrap();
    tree.remove_node(old_root);
    let reopened = Inspector::mount(&mut tree, root, "new A");
    assert_eq!(left.project(&mut tree, "late old A"), Err(WidgetAccessError::RetiredMount));
    assert_eq!(nested.project(&mut tree, "late nested A"), Err(WidgetAccessError::RetiredMount));
    assert_eq!(
        tree.update_widget(&delayed_target, |label, effects| {
            effects.invalidate_layout();
            label.set_text("stale result");
        }),
        Err(WidgetAccessError::RetiredMount)
    );
    reopened.project(&mut tree, "new A2").unwrap();
    assert_eq!(tree.read_widget(&reopened.value, |label| label.text.clone()).unwrap(), "new A2");
    assert_eq!(tree.read_widget(&right.value, |label| label.text.clone()).unwrap(), "B");
}

#[test]
fn hal407_repeated_retirement_drops_real_widgets_while_handle_metadata_survives() {
    let dropped = Rc::new(Cell::new(0));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut old = Vec::new();
    for i in 0..64 {
        let node = tree.add_child(
            root,
            Box::new(ExternalWidget {
                id:      WidgetInternalId::new(),
                value:   i.to_string(),
                dropped: dropped.clone(),
            }),
            None,
            0,
        );
        old.push(tree.widget_handle::<ExternalWidget>(node).unwrap());
        tree.remove_node(node);
        assert_eq!(tree.node_count(), 1);
        assert_eq!(dropped.get(), i + 1);
        assert_eq!(tree.resolve_widget(old.last().unwrap()), Err(WidgetAccessError::RetiredMount));
    }
    assert!(old.iter().all(|handle| tree.resolve_widget(handle) == Err(WidgetAccessError::RetiredMount)));
    drop(tree);
    assert_eq!(dropped.get(), 64);
}

#[test]
fn hal407_external_checked_readout_and_progress_projections_keep_independent_mounts() {
    use halcyon::widgets::{
        progress_bar::ProgressBar,
        readout::{LabelValueReadout, StatusBadge},
    };

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let badge_node = tree.add_child(root, Box::new(StatusBadge::new("Ready")), None, 0);
    let readout_node = tree.add_child(root, Box::new(LabelValueReadout::new("Tasks", "1")), None, 0);
    let peer_node = tree.add_child(root, Box::new(LabelValueReadout::new("Tasks", "1")), None, 0);
    let progress_node = tree.add_child(root, Box::new(ProgressBar::new().with_value(0.25)), None, 0);
    let badge = tree.widget_handle::<StatusBadge>(badge_node).unwrap();
    let readout = tree.widget_handle::<LabelValueReadout>(readout_node).unwrap();
    let peer = tree.widget_handle::<LabelValueReadout>(peer_node).unwrap();
    let progress = tree.widget_handle::<ProgressBar>(progress_node).unwrap();

    assert_ne!(readout, peer);
    assert_eq!(tree.set_status_badge_text(&badge, "Ready"), Ok(false));
    assert_eq!(tree.set_readout_label(&readout, "Tasks"), Ok(false));
    assert_eq!(tree.set_readout_value(&readout, "1"), Ok(false));
    assert_eq!(tree.set_progress_value(&progress, 0.25), Ok(false));

    assert_eq!(tree.set_status_badge_text(&badge, "Running"), Ok(true));
    assert_eq!(tree.set_readout_label(&readout, "Jobs"), Ok(true));
    assert_eq!(tree.set_readout_value(&readout, "2"), Ok(true));
    assert_eq!(tree.set_status_badge_text(&badge, String::from("Finished")), Ok(true));
    assert_eq!(tree.set_readout_label(&readout, String::from("Completed")), Ok(true));
    assert_eq!(tree.set_readout_value(&readout, String::from("3")), Ok(true));
    assert_eq!(tree.set_progress_value(&progress, 2.0), Ok(true));

    assert_eq!(tree.set_status_badge_text(&badge, String::from("Finished")), Ok(false));
    assert_eq!(tree.set_readout_label(&readout, String::from("Completed")), Ok(false));
    assert_eq!(tree.set_readout_value(&readout, String::from("3")), Ok(false));
    assert_eq!(tree.set_progress_value(&progress, 2.0), Ok(false));
    assert_eq!(tree.read_widget(&badge, |badge| badge.text().to_owned()), Ok("Finished".into()));
    assert_eq!(tree.read_widget(&readout, |readout| (readout.label().to_owned(), readout.value().to_owned())), Ok(("Completed".into(), "3".into())));
    assert_eq!(tree.read_widget(&peer, |readout| (readout.label().to_owned(), readout.value().to_owned())), Ok(("Tasks".into(), "1".into())));
    assert_eq!(tree.read_widget(&progress, |bar| bar.value()), Ok(1.0));
    assert_eq!(tree.resolve_widget(&badge), Ok(badge_node));
    assert_eq!(tree.resolve_widget(&readout), Ok(readout_node));
    assert_eq!(tree.resolve_widget(&progress), Ok(progress_node));

    // Identical content cannot admit a retired installation.
    tree.replace_widget_only(badge_node, Box::new(StatusBadge::new("Finished")));
    let next_badge = tree.widget_handle::<StatusBadge>(badge_node).unwrap();
    assert_ne!(badge, next_badge);
    assert_eq!(tree.set_status_badge_text(&badge, "Finished"), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.set_status_badge_text(&next_badge, "Fresh"), Ok(true));

    tree.remove_node(readout_node);
    let reused = tree.add_child(root, Box::new(LabelValueReadout::new("Completed", "3")), None, 0);
    assert_eq!(reused, readout_node);
    let next_readout = tree.widget_handle::<LabelValueReadout>(reused).unwrap();
    assert_ne!(readout, next_readout);
    assert_eq!(tree.set_readout_label(&readout, "Completed"), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.set_readout_value(&readout, "3"), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.set_readout_label(&next_readout, ""), Ok(true));
    assert_eq!(tree.set_readout_value(&next_readout, "4"), Ok(true));
    assert_eq!(tree.read_widget(&next_readout, |value| (value.label().to_owned(), value.value().to_owned())), Ok(("".into(), "4".into())));

    tree.replace_widget_only(progress_node, Box::new(ProgressBar::new().with_value(1.0)));
    let next_progress = tree.widget_handle::<ProgressBar>(progress_node).unwrap();
    assert_ne!(progress, next_progress);
    assert_eq!(tree.set_progress_value(&progress, 2.0), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.set_progress_value(&next_progress, 2.0), Ok(false));
    assert_eq!(tree.set_progress_value(&next_progress, 0.5), Ok(true));
    assert_eq!(tree.read_widget(&next_progress, |bar| bar.value()), Ok(0.5));
    assert_eq!(tree.read_widget(&peer, |readout| readout.value().to_owned()), Ok("1".into()));
}
