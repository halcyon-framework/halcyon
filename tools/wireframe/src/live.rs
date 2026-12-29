//! The document reducer publishes only after live Halcyon effects succeed.

mod controls;
mod install;
mod projection;

use std::collections::BTreeMap;

use halcyon::{
    core::{
        composition::{ChildEditError, MountError, child_handles, clear_children, move_child, remove_child},
        layout::FlexParams,
        widget::Widget,
        widget_tree::{WidgetAccessError, WidgetHandle, WidgetTree},
    },
    widgets::{flex::Flex, label::Label},
};

use crate::{
    catalog::WidgetSpec,
    document::{Command, Design, DesignError, Document, Edit, History, Key, Node, Outcome, Position, Prepared, ROOT, Slot},
};
use install::{Installation, MountedNode};

/// A checked refusal from the document or one of its existing framework owners.
#[derive(Debug, thiserror::Error)]
pub enum LiveError {
    #[error(transparent)]
    Design(#[from] DesignError),
    #[error(transparent)]
    Edit(#[from] ChildEditError),
    #[error(transparent)]
    Mount(#[from] MountError),
    #[error(transparent)]
    Access(#[from] WidgetAccessError),
    #[error("the live installation at {0} no longer matches the document")]
    OutOfSync(Key),
    #[error("cannot construct {key}: {reason}")]
    Construction { key: Key, reason: String },
}

/// One document installed in a dedicated ordinary Flex in the caller's tree.
///
/// The caller owns the host collection and invokes edits at construction or
/// settlement. Every authored key keeps its exact handle across moves. The
/// mapping has no authority over focus, editing state or application resources.
pub struct LiveDocument {
    document: Document,
    host:     WidgetHandle<Flex>,
    mounts:   Installation,
}

impl LiveDocument {
    /// Validate and mount a design into an empty, application-owned Flex.
    ///
    /// A returned error preserves the host and retires only provisional mounts.
    pub fn mount(tree: &mut WidgetTree, host: &WidgetHandle<Flex>, design: Design) -> Result<Self, LiveError> {
        let document = Document::new(design)?;
        if !child_handles(tree, host)?.is_empty() {
            return Err(LiveError::OutOfSync(Key::from(ROOT)));
        }

        let mounts = install::branches(tree, host, 0, std::slice::from_ref(&document.design().root))?;
        let links = match link_plan(tree, document.design(), &mounts, &Installation::new()) {
            Ok(links) => links,
            Err(error) => {
                install::rollback(tree, host, std::slice::from_ref(&document.design().root), &mounts);
                return Err(error);
            }
        };
        publish_links(tree, links);

        Ok(Self {
            document,
            host: host.clone(),
            mounts,
        })
    }

    /// The authored snapshot. Local preview input remains in its widgets.
    pub fn design(&self) -> &Design {
        self.document.design()
    }

    /// Current history availability.
    pub fn history(&self) -> History {
        self.document.history()
    }

    /// The movable branch root for a key, or `None` for an unknown key.
    /// Use [`Self::control`] to access a widget inside a private branch shell.
    pub fn handle(&self, key: &Key) -> Option<&WidgetHandle<dyn Widget>> {
        self.mounts.get(key).map(|installed| &installed.root)
    }

    /// The captured handle of the actual control for a key, or `None` for an unknown key.
    ///
    /// For example, a TextArea, ComboBox or ScrollArea can sit inside a private
    /// shell. An entry without a separate control returns its branch root.
    /// Use [`WidgetTree::typed_widget_handle`] for checked access to a concrete type.
    /// Moving a branch, including undo and redo of the move, keeps this identity.
    /// Retirement or a configuration that requires replacement ends the old mount.
    pub fn control(&self, key: &Key) -> Option<&WidgetHandle<dyn Widget>> {
        self.mounts.get(key).map(|installed| &installed.control)
    }

    /// The owned ordinary Flex serving one declared content list.
    pub fn slot(&self, slot: &Slot) -> Option<&WidgetHandle<Flex>> {
        self.mounts.get(&slot.parent)?.slots.get(&slot.slot)
    }

    /// Apply a typed operation to this exact live installation.
    ///
    /// Invalid command data and returned mount/access failures keep the last
    /// accepted snapshot and history. Framework invariant panics and arbitrary
    /// external effects follow the underlying Halcyon contracts.
    pub fn execute(&mut self, tree: &mut WidgetTree, command: Command) -> Result<Outcome, LiveError> {
        let prepared = self.document.prepare(command)?;
        if let Prepared::Commit { design, edit, .. } = &prepared {
            tree.resolve_widget(&self.host)?;
            self.realize(tree, design, edit)?;
        }

        Ok(self.document.publish(prepared))
    }

    fn mounted(&self, key: &Key) -> Result<&MountedNode, LiveError> {
        self.mounts.get(key).ok_or_else(|| LiveError::OutOfSync(key.clone()))
    }

    fn checked_slot(&self, tree: &WidgetTree, slot: &Slot) -> Result<WidgetHandle<Flex>, LiveError> {
        let live = self.slot(slot).ok_or_else(|| LiveError::OutOfSync(slot.parent.clone()))?;
        let actual = child_handles(tree, live)?;
        let expected = self.design().children(slot)?;
        if actual.len() != expected.len() || actual.iter().zip(expected).any(|(mount, node)| Some(mount) != self.handle(&node.key)) {
            return Err(LiveError::OutOfSync(slot.parent.clone()));
        }

        Ok(live.clone())
    }

    fn realize(&mut self, tree: &mut WidgetTree, next: &Design, edit: &Edit) -> Result<(), LiveError> {
        // SPEC-HAL-319A INV-319A-RETAIN: work is local to the admitted
        // change. Undo and redo carry the same move, with its locations swapped.
        match edit {
            Edit::Insert(position, count) => self.insert(tree, next, position, *count),
            Edit::Remove(position, count) => self.remove(tree, position, *count),
            Edit::Move { key, from, to } => {
                let source = self.checked_slot(tree, &from.slot)?;
                let destination = self.checked_slot(tree, &to.slot)?;
                move_child(tree, &source, &self.mounted(key)?.root, &destination, to.index)?;

                Ok(())
            }
            Edit::Configure(key) => self.configure(tree, next, key),
            Edit::Compose => self.compose(tree, next),
            Edit::Metadata => Ok(()),
        }
    }

    fn insert(&mut self, tree: &mut WidgetTree, next: &Design, position: &Position, count: usize) -> Result<(), LiveError> {
        let parent = self.checked_slot(tree, &position.slot)?;
        let nodes = &next.children(&position.slot)?[position.range(count)];
        let candidates = install::branches(tree, &parent, position.index, nodes)?;
        let links = match link_plan(tree, next, &candidates, &self.mounts) {
            Ok(links) => links,
            Err(error) => {
                install::rollback(tree, &parent, nodes, &candidates);
                return Err(error);
            }
        };

        publish_links(tree, links);
        self.mounts.extend(candidates);

        Ok(())
    }

    fn remove(&mut self, tree: &mut WidgetTree, position: &Position, count: usize) -> Result<(), LiveError> {
        let parent = self.checked_slot(tree, &position.slot)?;
        let list = self.design().children(&position.slot)?;
        let keys = collect_keys(&list[position.range(count)]);

        if count == list.len() {
            clear_children(tree, &parent)?;
        } else {
            // A partial retirement is one RemoveWidget or the inverse of one AddWidget.
            remove_child(tree, &parent, &self.mounted(&list[position.index].key)?.root)?;
        }
        for key in keys {
            self.mounts.remove(&key);
        }

        Ok(())
    }

    fn compose(&mut self, tree: &mut WidgetTree, next: &Design) -> Result<(), LiveError> {
        let root = self.mounted(&Key::from(ROOT))?.root.clone();
        if child_handles(tree, &self.host)? != [root.clone()] {
            return Err(LiveError::OutOfSync(Key::from(ROOT)));
        }

        let nodes = std::slice::from_ref(&next.root);
        let candidates = install::branches(tree, &self.host, 0, nodes)?;
        let result = link_plan(tree, next, &candidates, &Installation::new()).and_then(|links| {
            remove_child(tree, &self.host, &root)?;
            Ok(links)
        });

        match result {
            Ok(links) => {
                publish_links(tree, links);
                self.mounts = candidates;
                Ok(())
            }
            Err(error) => {
                install::rollback(tree, &self.host, nodes, &candidates);
                Err(error)
            }
        }
    }

    fn configure(&mut self, tree: &mut WidgetTree, next: &Design, key: &Key) -> Result<(), LiveError> {
        let before = self.design().node(key).expect("prepared key");
        let after = next.node(key).expect("prepared key");
        let old = self.mounted(key)?;
        let (parent, index) = if let Some(position) = self.design().location(key) {
            (self.checked_slot(tree, &position.address())?, position.gap.expect("located key"))
        } else {
            if child_handles(tree, &self.host)? != [old.root.clone()] {
                return Err(LiveError::OutOfSync(key.clone()));
            }
            (self.host.clone(), 0)
        };

        if projection::retains(&before.widget, &after.widget) {
            return projection::update(tree, &parent, old, before, after);
        }

        let candidate = install::shell(tree, &parent, index, after)?;
        let provisional = BTreeMap::from([(key.clone(), candidate)]);
        if let Err(error) = self.replace_shell(tree, next, before, &parent, old, &provisional) {
            install::rollback(tree, &parent, std::slice::from_ref(after), &provisional);
            return Err(error);
        }

        self.mounts.extend(provisional);

        Ok(())
    }

    fn replace_shell(
        &self,
        tree: &mut WidgetTree,
        next: &Design,
        before: &Node,
        parent: &WidgetHandle<Flex>,
        old: &MountedNode,
        provisional: &Installation,
    ) -> Result<(), LiveError> {
        let fresh = &provisional[&before.key];
        let links = link_plan(tree, next, provisional, &self.mounts)?;
        let mut transfers = Vec::new();
        for name in before.slot_names() {
            let from = self.checked_slot(tree, &Slot::new(before.key.clone(), name))?;
            for (index, child) in before.children(name).iter().enumerate() {
                let to = fresh.slots.get(name).ok_or_else(|| LiveError::OutOfSync(before.key.clone()))?;
                transfers.push((from.clone(), self.mounted(&child.key)?.root.clone(), to.clone(), index));
            }
        }

        // Candidate shell preparation can fail without retiring the old shell.
        // On refusal, inverse moves preserve every already transferred mount.
        for (completed, (from, child, to, index)) in transfers.iter().enumerate() {
            if let Err(error) = move_child(tree, from, child, to, *index) {
                restore_slots(tree, &transfers[..completed]);
                return Err(error.into());
            }
        }
        if let Err(error) = remove_child(tree, parent, &old.root) {
            restore_slots(tree, &transfers);
            return Err(error.into());
        }

        publish_links(tree, links);

        Ok(())
    }
}

fn restore_slots(tree: &mut WidgetTree, transfers: &[(WidgetHandle<Flex>, WidgetHandle<dyn Widget>, WidgetHandle<Flex>, usize)]) {
    // All moved children were a prefix of each original slot. Unwind in
    // reverse order at gap zero, ahead of the children that never moved.
    for (from, child, to, _) in transfers.iter().rev() {
        move_child(tree, to, child, from, 0).expect("prepared shell transfer remains live during rollback");
    }
}

fn collect_keys(entries: &[Node]) -> Vec<Key> {
    let mut keys = Vec::new();
    for entry in entries {
        keys.push(entry.key.clone());
        for children in entry.slots.values() {
            keys.extend(collect_keys(children));
        }
    }

    keys
}

type LabelLink = (WidgetHandle<Label>, u64);

fn link_plan(tree: &WidgetTree, design: &Design, candidates: &Installation, current: &Installation) -> Result<Vec<LabelLink>, LiveError> {
    let mut links = Vec::new();
    let get = |key: &Key| {
        candidates
            .get(key)
            .or_else(|| current.get(key))
            .ok_or_else(|| LiveError::OutOfSync(key.clone()))
    };
    for entry in design.hierarchy() {
        let model = design.node(&entry.key).expect("hierarchy key");
        let WidgetSpec::Label(options) = &model.widget else { continue };
        let Some(target) = &options.target else { continue };
        if !candidates.contains_key(&entry.key) && !candidates.contains_key(target) {
            continue;
        }
        let label = tree.typed_widget_handle(&get(&entry.key)?.root)?;
        let target_node = tree.resolve_widget(&get(target)?.control)?;
        let id = tree.widget_id_for_node(target_node).ok_or_else(|| LiveError::OutOfSync(target.clone()))?;
        links.push((label, id.raw()));
    }

    Ok(links)
}

fn publish_links(tree: &mut WidgetTree, links: Vec<LabelLink>) {
    for (label, target) in links {
        tree.update_widget(&label, |label, effects| {
            label.set_for_widget(target);
            effects.invalidate_layout();
        })
        .expect("settlement preserves the checked label link targets");
    }
}

fn params(node: &Node) -> FlexParams {
    let placement = node.placement();
    FlexParams::new(placement.grow, placement.shrink, placement.basis)
}
