//! HAL-101 §§2.4–2.5: closed, engine-owned composite editor transactions.
//!
//! The handle identifies real mounts; it never grants a Widget borrow. The
//! transaction carries owned values between separate host and child scopes.

use crate::{
    core::widget_tree::{NodeId, WidgetAccessError, WidgetHandle, WidgetMountToken, WidgetNode, WidgetTree},
    engines::cell_source::ComboBoxCellEditorSpec,
    utils::id::TreeWidgetId,
    widgets::combo_box::ComboBox,
};

mod combo_selection;

/// Opaque identity for one exact composite editor association.
///
/// Captures the tree, host and child mounts, and relation generation.
/// Replacement never rebinds an existing identity, even when a tree ID is
/// preserved. The ID getters read stored values; owner-context operations
/// validate the association.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompositeEditorId {
    pub(crate) host:        TreeWidgetId,
    pub(crate) child:       TreeWidgetId,
    pub(crate) host_mount:  WidgetMountToken,
    pub(crate) child_mount: WidgetMountToken,
    pub(crate) relation:    u64,
}

impl CompositeEditorId {
    /// Return the stored host widget ID.
    pub fn host(&self) -> TreeWidgetId {
        self.host
    }

    /// Return the stored child editor widget ID.
    pub fn child(&self) -> TreeWidgetId {
        self.child
    }
}

/// An owned, point-in-time observation of canonical child editing state.
///
/// Contains copied text and byte positions from the editor's document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompositeEditSnapshot {
    /// The exact association from which the observation was obtained.
    pub id: CompositeEditorId,

    /// The observed editing session, separate from the identity's relation generation.
    pub session: u64,

    /// The owned canonical document text.
    pub text: String,

    /// The document revision associated with the observed text.
    pub revision: u64,

    /// The canonical cursor position as a UTF-8 byte offset into `text`.
    pub cursor: usize,

    /// The selection anchor as a UTF-8 byte offset into `text`.
    pub selection_anchor: usize,

    /// The selection focus as a UTF-8 byte offset into `text`.
    pub selection_focus: usize,
}

/// Acceptance or refusal of a synchronous composite editor operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositeEditOutcome {
    /// The operation reported an applied change.
    Applied,

    /// The operation or observation was accepted without a reported change.
    Unchanged,

    /// Editing policy refused the operation with a consume-input disposition.
    DeniedConsume,

    /// Editing policy refused the operation with a bubble-input disposition.
    DeniedBubble,

    /// The supplied association or session no longer matches the current editor.
    Stale,

    /// A participant mount or its registered editor association has retired.
    Retired,

    /// The requested association or operation is currently unavailable.
    Unavailable,

    /// The current phase refused the operation.
    WrongPhase,

    /// Another composite editor transaction is already active.
    Reentrant,

    /// The child-dependent operation requires its composite editor owner context.
    OwnerContextRequired,
}

impl CompositeEditOutcome {
    /// Return whether the outcome is `Applied` or `Unchanged`.
    ///
    /// Both are accepted outcomes. Input handling is reported separately.
    pub fn applied(self) -> bool {
        matches!(self, Self::Applied | Self::Unchanged)
    }
}

/// The owned result of a composite editor operation that has settled synchronously.
///
/// Acceptance and input handling are reported separately. An emitted host
/// action remains emitted if a later stage fails; the reached stage and
/// action flag describe that progress.
#[derive(Debug, Clone)]
pub struct CompositeEditReply {
    /// The association carried by the reply, when available.
    pub id: Option<CompositeEditorId>,

    /// The last known editing session, when available.
    pub session: Option<u64>,

    /// An owned canonical editing observation carried by the reply, when available.
    pub snapshot: Option<CompositeEditSnapshot>,

    /// The operation's synchronous acceptance or refusal.
    pub outcome: CompositeEditOutcome,

    /// Whether input was handled, independently of `applied()`.
    pub handled: bool,

    /// The reached stage: 0 for an early failure, 1 for an observation or first
    /// child crossing, and 2 for the optional final child crossing.
    pub stage: u8,

    /// Whether a host continuation already emitted its action.
    pub host_action_already_emitted: bool,
}

impl CompositeEditReply {
    fn observed(snapshot: CompositeEditSnapshot) -> Self {
        Self {
            id:                          Some(snapshot.id.clone()),
            session:                     Some(snapshot.session),
            snapshot:                    Some(snapshot),
            outcome:                     CompositeEditOutcome::Unchanged,
            handled:                     false,
            stage:                       1,
            host_action_already_emitted: false,
        }
    }

    pub(crate) fn failure(outcome: CompositeEditOutcome) -> Self {
        Self {
            id: None,
            session: None,
            snapshot: None,
            outcome,
            handled: false,
            stage: 0,
            host_action_already_emitted: false,
        }
    }

    pub(crate) fn failure_for(id: &CompositeEditorId, outcome: CompositeEditOutcome) -> Self {
        Self {
            id: Some(id.clone()),
            ..Self::failure(outcome)
        }
    }

    /// Return whether `outcome` is `Applied` or `Unchanged`.
    ///
    /// The `handled` field carries the input disposition.
    pub fn applied(&self) -> bool {
        self.outcome.applied()
    }
}

#[derive(Debug, Clone)]
pub(crate) enum CompositeEditOperation {
    ForwardCurrentInput,
    PlaceTouchCaret {
        local_x: f32,
    },
    #[cfg(any(target_arch = "wasm32", test))]
    BrowserText(crate::core::event_router::browser_text::BrowserTextAction),
    ObserveAndActivity,
    SeedForEntry {
        text:       String,
        select_all: bool,
    },
    SeedForEntryThenCurrentInput {
        text:       String,
        select_all: bool,
    },
    ClearAfterTagCommand,
    ResetAfterResolverCommit {
        text:       String,
        select_all: bool,
    },
    RetireDelegation,
}

pub(crate) struct CompositeEditRequest {
    pub(crate) operation:    CompositeEditOperation,
    pub(crate) continuation: crate::widgets::composite_edit_host::CompositeHostContinuation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CompositeEditOrigin {
    CurrentInput,
    #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
    HostChoice,
    Lifecycle,
    OwnerProperty,
}

/// Separate, truthful editing delegation. The child's actual Focus/Capture
/// appearance remains unchanged; these facts qualify only its subordinate role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CompositeDelegationFacts {
    pub(crate) relation:              u64,
    pub(crate) session:               u64,
    pub(crate) host:                  TreeWidgetId,
    pub(crate) presentation_revision: u64,
    pub(crate) host_facts:            crate::core::appearance::FrameworkAppearanceFacts,
}

pub(crate) struct CompositeEditorRelation {
    pub(crate) id:        CompositeEditorId,
    pub(crate) session:   u64,
    pub(crate) delegated: bool,
    pub(crate) ready:     bool,
}

#[derive(Default)]
pub(crate) struct CompositeEditorRegistry {
    pub(crate) next_relation: u64,
    pub(crate) relations:     Vec<CompositeEditorRelation>,
    pub(crate) choice_owners: Vec<(TreeWidgetId, WidgetMountToken)>,
    pub(crate) manifests:     std::collections::HashMap<TreeWidgetId, (WidgetMountToken, crate::engines::cell_mechanics::CompositeChoiceManifest)>,
}

/// Scoped access to built-in composite editors during post-route settlement
/// (HAL-101 §§2.4–2.5).
///
/// The engine supplies this context to the owner's flush. Operations use
/// exact editor associations, exchange owned values, and settle synchronously.
/// Owner-property access is independent of user keyboard Capture.
pub struct CompositeEditorOwnerContext<'a> {
    pub(crate) tree:          &'a mut WidgetTree,
    pub(crate) router:        &'a mut crate::core::event_router::EventRouter,
    pub(crate) domain:        &'a mut crate::core::event::InteractionDomainState,
    pub(crate) text_engine:   &'a mut dyn crate::core::text_engine::TextEngine,
    pub(crate) frame_time_ms: u64,
}

impl CompositeEditorOwnerContext<'_> {
    /// Resolve and validate the current registered editor association for `host`.
    ///
    /// Returns `Unavailable` when no association is registered, or the existing
    /// mount or relation refusal when validation fails.
    pub fn resolve(&self, host: TreeWidgetId) -> Result<CompositeEditorId, CompositeEditOutcome> {
        self.tree.composite_editor_id(host)
    }

    /// Validate `id` and copy the child's canonical editing state and current session.
    pub fn snapshot(&self, id: &CompositeEditorId) -> Result<CompositeEditSnapshot, CompositeEditOutcome> {
        self.tree.composite_editor_snapshot(id)
    }

    fn unchanged(&self, id: &CompositeEditorId) -> CompositeEditReply {
        match self.snapshot(id) {
            Ok(snapshot) => CompositeEditReply::observed(snapshot),
            Err(error) => CompositeEditReply::failure_for(id, error),
        }
    }

    /// Replace the child text through the existing synchronous programmatic reset.
    ///
    /// Uses the owner-operation route with `select_all = false` and returns
    /// its actual reply, preserving the child's reset policy.
    pub fn replace_text(&mut self, id: &CompositeEditorId, text: String) -> CompositeEditReply {
        self.router.run_composite_owner_operation(
            self.tree,
            id,
            CompositeEditOperation::ResetAfterResolverCommit { text, select_all: false },
            self.domain,
            self.text_engine,
            self.frame_time_ms,
        )
    }

    /// Complete a SpinBox's synchronous numeric commit and return its committed integer.
    ///
    /// Reads the available committed value directly when the host has no
    /// pending commit request. Otherwise runs the bounded child/host request,
    /// then revalidates the association before reading the committed result.
    /// Preserves the host's parsing, clamping, binding and callback behavior.
    /// Returns the existing operation refusal, or `Unavailable` for a host
    /// without an available committed integer.
    pub fn force_commit(&mut self, id: &CompositeEditorId) -> Result<i64, CompositeEditOutcome> {
        self.tree.validate_composite_editor(id)?;
        let host = self.tree.find_by_id(id.host).ok_or(CompositeEditOutcome::Retired)?;

        let Some(request) = crate::widgets::composite_edit_host::force_commit_request(self.tree.node(host).unwrap().widget.as_ref()) else {
            return crate::widgets::composite_edit_host::committed_integer(self.tree.node(host).unwrap().widget.as_ref())
                .ok_or(CompositeEditOutcome::Unavailable);
        };

        let reply = self
            .router
            .run_composite_owner_request(self.tree, id, request, self.domain, self.text_engine, self.frame_time_ms);

        if !reply.applied() {
            return Err(reply.outcome);
        }

        // The host continuation has run; qualify the relation again before reading its value.
        self.tree.validate_composite_editor(id)?;

        crate::widgets::composite_edit_host::committed_integer(self.tree.node(host).unwrap().widget.as_ref()).ok_or(CompositeEditOutcome::Unavailable)
    }

    /// Synchronize a mounted ComboBox through its HAL-407 handle (HAL-101 §2.5.5).
    ///
    /// The outer Result reports ordered mutation access failure. Once access succeeds,
    /// relation and property outcomes remain in the synchronous reply. A retired handle
    /// never targets a replacement. This operation uses the existing scoped owner context.
    pub fn sync_combo_box_handle(&mut self, handle: &WidgetHandle<ComboBox>, spec: ComboBoxCellEditorSpec) -> Result<CompositeEditReply, WidgetAccessError> {
        let node = self.tree.resolve_widget_for_mutation(handle)?;
        let host = self.tree.node(node).expect("validated ComboBox node").id();
        let id = match self.resolve(host) {
            Ok(id) => id,
            Err(outcome) => return Ok(CompositeEditReply::failure(outcome)),
        };

        Ok(self.sync_combo_box(&id, spec))
    }

    /// Synchronize a ComboBox's owned options and current value through its editor association.
    ///
    /// Validates the association and observes the child before preparing the
    /// host properties. Equal child text keeps the observation; changed text
    /// uses the existing reset operation. An accepted child step is followed
    /// by host input-state synchronization and the existing layout invalidation.
    /// `Applied` can report host property work as well as a child text change.
    /// A later refusal preserves any earlier effects.
    pub fn sync_combo_box(&mut self, id: &CompositeEditorId, spec: crate::engines::cell_source::ComboBoxCellEditorSpec) -> CompositeEditReply {
        if let Err(error) = self.tree.validate_composite_editor(id) {
            return CompositeEditReply::failure_for(id, error);
        }

        let before = self.unchanged(id);
        let host = self.tree.find_by_id(id.host).unwrap();
        let (operation, options_changed) =
            match crate::widgets::composite_edit_host::prepare_combo_sync(self.tree.node_mut(host).unwrap().widget.as_mut(), &spec) {
                Ok(operation) => operation,
                Err(error) => return CompositeEditReply::failure_for(id, error),
            };

        // Avoid resetting matching child text while still refreshing the host's observation.
        let mut reply = if before.snapshot.as_ref().is_some_and(|snapshot| snapshot.text == spec.current_value) {
            crate::widgets::composite_edit_host::observe(self.tree.node_mut(host).unwrap().widget.as_mut(), &before);
            before
        } else {
            self.router
                .run_composite_owner_operation(self.tree, id, operation, self.domain, self.text_engine, self.frame_time_ms)
        };

        if reply.applied() {
            if let Err(error) = self.tree.validate_composite_editor(id) {
                return CompositeEditReply::failure_for(id, error);
            }

            let input_changed =
                match crate::widgets::composite_edit_host::finish_combo_sync(self.tree.node_mut(host).unwrap().widget.as_mut(), &spec.current_value, &reply) {
                    Ok(changed) => changed,
                    Err(error) => return CompositeEditReply::failure_for(id, error),
                };

            if options_changed || input_changed || reply.outcome == CompositeEditOutcome::Applied {
                self.tree.mark_layout_dirty(host);
                reply.outcome = CompositeEditOutcome::Applied;
            }
        }

        reply
    }

    /// Observe the editor and apply an owned item list to its TagInput host.
    ///
    /// Requires an accepted current observation before applying the host
    /// operation. Success marks the host layout dirty and returns `Applied`.
    pub fn set_tag_items(&mut self, id: &CompositeEditorId, items: Vec<crate::widgets::tag_input::TagItem>) -> CompositeEditReply {
        let reply = self.unchanged(id);
        if !reply.applied() {
            return reply;
        }

        let host = self.tree.find_by_id(id.host).unwrap();
        let widget = self.tree.node_mut(host).unwrap().widget.as_mut();
        crate::widgets::composite_edit_host::observe(widget, &reply);
        if let Err(error) = crate::widgets::composite_edit_host::apply_tag_items(widget, items) {
            return CompositeEditReply::failure_for(id, error);
        }

        self.tree.mark_layout_dirty(host);
        CompositeEditReply {
            outcome: CompositeEditOutcome::Applied,
            ..reply
        }
    }

    /// Retire the existing delegation, then apply the TagInput host's policy.
    ///
    /// Revalidates the association after the child operation. Success marks
    /// host layout dirty and returns `Applied`. A later refusal preserves
    /// effects of the earlier retirement.
    pub fn set_tag_policy(&mut self, id: &CompositeEditorId, policy: crate::widgets::tag_input::TagInputPolicy) -> CompositeEditReply {
        let reply = self.router.run_composite_owner_operation(
            self.tree,
            id,
            CompositeEditOperation::RetireDelegation,
            self.domain,
            self.text_engine,
            self.frame_time_ms,
        );
        if !reply.applied() {
            return reply;
        }

        if let Err(error) = self.tree.validate_composite_editor(id) {
            return CompositeEditReply::failure_for(id, error);
        }

        let host = self.tree.find_by_id(id.host).unwrap();
        if let Err(error) = crate::widgets::composite_edit_host::apply_tag_policy(self.tree.node_mut(host).unwrap().widget.as_mut(), policy) {
            return CompositeEditReply::failure_for(id, error);
        }

        self.tree.mark_layout_dirty(host);
        CompositeEditReply {
            outcome: CompositeEditOutcome::Applied,
            ..reply
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::rect_authority::LayoutAuthorityGuard,
        widgets::{combo_box::ComboBox, flex::Flex, text_field::TextField},
    };

    #[test]
    fn composite_editor_construction_owns_a_real_protected_child() {
        let mut tree = WidgetTree::new();
        let host = tree.create_root(Box::new(ComboBox::simple(vec!["one".into()]).with_smooth_caret_prototype(false)), None, 0);
        let id = tree.composite_editor_id(tree.node(host).unwrap().id()).unwrap();
        let child = tree.composite_child(&id).unwrap();
        assert_eq!(tree.children(host), vec![child]);
        let widget = tree.node(child).unwrap().widget();
        assert!(widget.as_any().is::<TextField>());
        assert!(!widget.as_any().downcast_ref::<TextField>().unwrap().smooth_caret_prototype_enabled());
        assert!(!widget.focusable());
        assert!(!widget.capture_eligible());
        assert!(!widget.hit_testable());
        assert!(
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = tree.node_mut(child).unwrap().widget_mut();
            }))
            .is_err()
        );
        assert!(tree.validate_composite_editor(&id).is_ok());
    }

    #[test]
    fn composite_editor_layout_lease_preserves_relation_and_child_guard() {
        let mut tree = WidgetTree::new();
        let host = tree.create_root(Box::new(ComboBox::simple(vec![])), None, 0);
        let id = tree.composite_editor_id(tree.node(host).unwrap().id()).unwrap();
        let child = tree.composite_child(&id).unwrap();
        let _layout = LayoutAuthorityGuard::enter();
        let (host_widget, _, host_rect) = tree.take_widget(host).unwrap();
        assert!(tree.validate_composite_editor(&id).is_ok());
        tree.restore_widget(host, host_widget, host_rect);
        let (child_widget, _, child_rect) = tree.take_widget(child).unwrap();
        assert!(id.child_mount.is_live());
        tree.restore_widget(child, child_widget, child_rect);
        assert!(tree.validate_composite_editor(&id).is_ok());
        assert!(tree.node(child).unwrap().composite_editor_child);
        assert_eq!(tree.composite_editor_id(id.host()).unwrap(), id);
    }

    #[test]
    fn composite_editor_replacement_and_subtree_removal_retire_original_relation() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        assert!(tree.composite_editors.is_none());
        let host = tree.add_child(root, Box::new(ComboBox::simple(vec![])), None, 0);
        let host_id = tree.node(host).unwrap().id();
        let original = tree.composite_editor_id(host_id).unwrap();
        tree.replace_widget_only(host, Box::new(ComboBox::simple(vec![])));
        let successor = tree.composite_editor_id(host_id).unwrap();
        assert_ne!(original, successor);
        assert_eq!(original.host(), successor.host());
        assert_eq!(tree.validate_composite_editor(&original), Err(CompositeEditOutcome::Retired));
        assert!(tree.find_by_id(original.child()).is_none());
        tree.remove_node(root);
        assert_eq!(tree.validate_composite_editor(&successor), Err(CompositeEditOutcome::Retired));
        assert!(tree.composite_editors.as_ref().unwrap().relations.is_empty());
    }

    #[test]
    fn composite_combo_box_handle_sync_preserves_relation_and_refuses_retired_mounts() {
        use crate::{
            core::{
                event::{InteractionDomainState, KeyboardAuthorityMode},
                event_router::EventRouter,
                rect_authority::PaintAuthorityGuard,
            },
            platform::font_manager_text_engine::FontManagerTextEngine,
        };
        use std::{cell::Cell, rc::Rc};

        let callbacks = Rc::new(Cell::new(0));
        let observed = callbacks.clone();
        let mut combo = ComboBox::simple(vec!["original".into()]);
        combo.set_input_text("original".into()).unwrap();
        combo.set_on_committed(move |_| observed.set(observed.get() + 1));
        let mut tree = WidgetTree::new();
        let host = tree.create_root(Box::new(combo), None, 0);
        let handle = tree.widget_handle::<ComboBox>(host).unwrap();
        let original = tree.composite_editor_id(tree.node(host).unwrap().id()).unwrap();

        let mut foreign_tree = WidgetTree::new();
        let foreign_host = foreign_tree.create_root(Box::new(ComboBox::simple(vec![])), None, 0);
        assert_eq!(foreign_host, host);
        let foreign_handle = foreign_tree.widget_handle::<ComboBox>(foreign_host).unwrap();
        let spec = ComboBoxCellEditorSpec {
            current_value: "updated".into(),
            options:       vec![("Updated choice".into(), "updated".into()), ("Other choice".into(), "other".into())],
        };
        let mut router = EventRouter::new();
        let mut domain = InteractionDomainState::new();
        let mut text = FontManagerTextEngine::new();
        {
            let mut owner = CompositeEditorOwnerContext {
                tree:          &mut tree,
                router:        &mut router,
                domain:        &mut domain,
                text_engine:   &mut text,
                frame_time_ms: 0,
            };
            let reply = owner.sync_combo_box_handle(&handle, spec.clone()).unwrap();
            assert_eq!(reply.outcome, CompositeEditOutcome::Applied);
            assert_eq!(reply.id.as_ref(), Some(&original));
            assert_eq!(reply.snapshot.as_ref().unwrap().text, "updated");
            let snapshot = owner.snapshot(&original).unwrap();
            assert_eq!(snapshot.text, "updated");
            assert_eq!(owner.tree.read_widget(&handle, |combo| combo.input_text().to_owned()).unwrap(), "updated");

            let reply = owner.sync_combo_box_handle(&handle, spec.clone()).unwrap();
            assert_eq!(reply.outcome, CompositeEditOutcome::Unchanged);
            assert_eq!(reply.id.as_ref(), Some(&original));
            assert_eq!(owner.snapshot(&original).unwrap(), snapshot);
            assert_eq!(callbacks.get(), 0);

            assert_eq!(owner.sync_combo_box_handle(&foreign_handle, spec.clone()).unwrap_err(), WidgetAccessError::WrongTree);
            {
                let _paint = PaintAuthorityGuard::enter();
                assert_eq!(owner.sync_combo_box_handle(&foreign_handle, spec.clone()).unwrap_err(), WidgetAccessError::WrongPhase);
            }
            assert_eq!(owner.resolve(original.host()).unwrap(), original);
            assert_eq!(owner.snapshot(&original).unwrap(), snapshot);
            assert_eq!(owner.tree.read_widget(&handle, |combo| combo.input_text().to_owned()).unwrap(), "updated");
            assert_eq!(owner.domain.focus_manager.focused(), None);
            assert_eq!(owner.domain.keyboard_mode, KeyboardAuthorityMode::Navigation);
        }

        let observed = callbacks.clone();
        let mut replacement = ComboBox::simple(vec!["replacement".into()]);
        replacement.set_input_text("replacement".into()).unwrap();
        replacement.set_on_committed(move |_| observed.set(observed.get() + 1));
        tree.replace_widget_only(host, Box::new(replacement));
        {
            let mut owner = CompositeEditorOwnerContext {
                tree:          &mut tree,
                router:        &mut router,
                domain:        &mut domain,
                text_engine:   &mut text,
                frame_time_ms: 0,
            };
            assert_eq!(owner.sync_combo_box_handle(&handle, spec.clone()).unwrap_err(), WidgetAccessError::RetiredMount);
            assert_eq!(owner.snapshot(&original), Err(CompositeEditOutcome::Retired));

            let fresh = owner.tree.widget_handle::<ComboBox>(host).unwrap();
            let successor = owner.resolve(original.host()).unwrap();
            assert_ne!(successor, original);
            assert_eq!(owner.snapshot(&successor).unwrap().text, "replacement");
            assert_eq!(owner.tree.read_widget(&fresh, |combo| combo.input_text().to_owned()).unwrap(), "replacement");

            let reply = owner.sync_combo_box_handle(&fresh, spec).unwrap();
            assert_eq!(reply.outcome, CompositeEditOutcome::Applied);
            assert_eq!(reply.id.as_ref(), Some(&successor));
            assert_eq!(reply.snapshot.as_ref().unwrap().text, "updated");
            assert_eq!(owner.snapshot(&successor).unwrap().text, "updated");
            assert_eq!(owner.tree.read_widget(&fresh, |combo| combo.input_text().to_owned()).unwrap(), "updated");
            assert_eq!(owner.snapshot(&original), Err(CompositeEditOutcome::Retired));
            assert_eq!(owner.domain.focus_manager.focused(), None);
            assert_eq!(owner.domain.keyboard_mode, KeyboardAuthorityMode::Navigation);
        }
        assert_eq!(callbacks.get(), 0, "programmatic synchronization emits no semantic value callback");
    }
}

impl WidgetTree {
    pub(crate) fn assemble_composite_editor(&mut self, host_node: crate::core::widget_tree::NodeId) {
        // A choice owner may register without having a text-editor construction seed.
        let is_choice_owner = self.node_mut(host_node).is_some_and(|node| node.widget.composite_choice_owner_mut().is_some());
        if is_choice_owner {
            let owner = self.node(host_node).unwrap().id;
            let mount = self.concrete_mount(owner).unwrap();
            self.composite_editors.get_or_insert_with(Default::default).choice_owners.push((owner, mount));
        }

        // Only the closed seed path installs a child editor.
        let Some(seed) = self
            .node(host_node)
            .and_then(|node| crate::widgets::composite_edit_host::construction_seed(node.widget.as_ref()))
        else {
            return;
        };

        let host = self.node(host_node).unwrap().id;
        let child_node = self.add_child(host_node, Box::new(crate::widgets::text_field::TextField::from_composite_seed(seed)), None, 0);
        let child = self.node(child_node).unwrap().id;
        let host_mount = self.concrete_mount(host).expect("installed composite host");
        let child_mount = self.concrete_mount(child).expect("installed composite child");

        let registry = self.composite_editors.get_or_insert_with(Default::default);
        registry.next_relation = registry.next_relation.checked_add(1).expect("HAL-101 composite relation generation exhausted");
        let id = CompositeEditorId {
            host,
            child,
            host_mount,
            child_mount,
            relation: registry.next_relation,
        };
        registry.relations.push(CompositeEditorRelation {
            id:        id.clone(),
            session:   0,
            delegated: false,
            ready:     true,
        });

        self.node_mut(child_node).unwrap().composite_editor_child = true;
        let host_widget = self.node_mut(host_node).unwrap().widget.as_mut();
        let seeded_selection = host_widget
            .as_any()
            .downcast_ref::<crate::widgets::ComboBox>()
            .filter(|combo| combo.has_seeded_display_selection())
            .map(|_| id.clone());
        let bound = crate::widgets::composite_edit_host::bind(host_widget, id, child_node);
        assert!(bound, "HAL-101 composite construction cannot publish an unbound child");

        if let Some(id) = seeded_selection {
            // Capture the new child's canonical revision before its first host projection.
            let snapshot = self.composite_editor_snapshot(&id).expect("newly bound child");
            let reply = CompositeEditReply::observed(snapshot);
            assert!(crate::widgets::composite_edit_host::observe(self.node_mut(host_node).unwrap().widget.as_mut(), &reply,));
        }
    }

    pub(crate) fn retire_composite_editor(&mut self, node: crate::core::widget_tree::NodeId) {
        // Resolve the current node owner before borrowing the registry;
        // neither a missing node nor a missing registry has retirement work.
        let Some(owner) = self.node(node).map(|node| node.id) else {
            return;
        };

        let Some(registry) = self.composite_editors.as_mut() else {
            return;
        };

        // Collect this host's children before removing its registry entries.
        let children: Vec<_> = registry
            .relations
            .iter()
            .filter(|relation| relation.id.host == owner)
            .map(|relation| relation.id.child)
            .collect();

        registry.relations.retain(|relation| relation.id.host != owner && relation.id.child != owner);
        registry.choice_owners.retain(|(id, _)| *id != owner);
        registry.manifests.remove(&owner);

        // Child removal follows registry retirement.
        for child in children {
            if let Some(child) = self.find_by_id(child) {
                self.remove_node(child);
            }
        }
    }

    pub(crate) fn composite_editor_id(&self, host: TreeWidgetId) -> Result<CompositeEditorId, CompositeEditOutcome> {
        let id = self
            .composite_editors
            .as_ref()
            .and_then(|registry| registry.relations.iter().find(|relation| relation.id.host == host))
            .map(|relation| relation.id.clone())
            .ok_or(CompositeEditOutcome::Unavailable)?;
        self.validate_composite_editor(&id)?;
        Ok(id)
    }

    pub(crate) fn validate_composite_editor(&self, id: &CompositeEditorId) -> Result<(), CompositeEditOutcome> {
        // Retired tokens cannot name a current association.
        if !id.host_mount.is_live() || !id.child_mount.is_live() {
            return Err(CompositeEditOutcome::Retired);
        }

        // Live tokens must still match the installed concrete mounts.
        if self.concrete_mount(id.host).as_ref() != Some(&id.host_mount) || self.concrete_mount(id.child).as_ref() != Some(&id.child_mount) {
            return Err(CompositeEditOutcome::Stale);
        }

        // The exact relation must remain registered.
        if !self
            .composite_editors
            .as_ref()
            .is_some_and(|registry| registry.relations.iter().any(|relation| relation.id == *id))
        {
            return Err(CompositeEditOutcome::Retired);
        }

        // A layout lease temporarily borrows the host widget; otherwise its binding must agree.
        let host = self.find_by_id(id.host).ok_or(CompositeEditOutcome::Retired)?;
        let host_node = self.node(host).ok_or(CompositeEditOutcome::Retired)?;
        if !host_node.widget_layout_lease && crate::widgets::composite_edit_host::bound_id(host_node.widget.as_ref()) != Some(id) {
            return Err(CompositeEditOutcome::Stale);
        }

        // The child must remain a direct TextField in the host's internal editor role.
        let child = self
            .node(self.find_by_id(id.child).ok_or(CompositeEditOutcome::Retired)?)
            .ok_or(CompositeEditOutcome::Retired)?;
        if child.parent != Some(host) || !child.composite_editor_child || !child.widget.as_any().is::<crate::widgets::text_field::TextField>() {
            return Err(CompositeEditOutcome::Stale);
        }

        Ok(())
    }

    pub(crate) fn composite_child(&self, id: &CompositeEditorId) -> Option<crate::core::widget_tree::NodeId> {
        self.validate_composite_editor(id).ok()?;
        self.find_by_id(id.child)
    }

    pub(crate) fn composite_editor_snapshot(&self, id: &CompositeEditorId) -> Result<CompositeEditSnapshot, CompositeEditOutcome> {
        self.validate_composite_editor(id)?;

        let relation = self
            .composite_editors
            .as_ref()
            .unwrap()
            .relations
            .iter()
            .find(|relation| relation.id == *id)
            .unwrap();
        let node = self.node(self.find_by_id(id.child).unwrap()).unwrap();
        Ok(node
            .widget
            .as_any()
            .downcast_ref::<crate::widgets::text_field::TextField>()
            .unwrap()
            .composite_snapshot(id.clone(), relation.session))
    }

    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn active_composite_text_session(&self, host: TreeWidgetId) -> Option<(CompositeEditorId, u64)> {
        let id = self.composite_editor_id(host).ok()?;
        let relation = self
            .composite_editors
            .as_ref()?
            .relations
            .iter()
            .find(|relation| relation.id == id && relation.ready && relation.delegated)?;
        Some((id, relation.session))
    }

    pub(crate) fn composite_delegation(
        &self,
        child: TreeWidgetId,
        appearance: &crate::core::appearance::FrameworkAppearanceSnapshot,
    ) -> Option<CompositeDelegationFacts> {
        let relation = self.composite_editors.as_ref()?.relations.iter().find(|relation| relation.id.child == child)?;
        self.validate_composite_editor(&relation.id).ok()?;

        // Require host editing eligibility, then its active mode, and finally
        // readiness/delegation plus keyboard, window and domain appearance.
        let host_facts = appearance.for_owner(relation.id.host);
        let host = self.find_by_id(relation.id.host).and_then(|host| self.node(host))?;
        if !crate::widgets::composite_edit_host::editing_policy(host.widget.as_ref())?.enabled {
            return None;
        }

        if !crate::widgets::composite_edit_host::active(host.widget.as_ref()) {
            return None;
        }

        if !relation.ready || !relation.delegated || !host_facts.keyboard_captured() || !host_facts.window_active() || !host_facts.interaction_domain_active() {
            return None;
        }

        Some(CompositeDelegationFacts {
            relation: relation.id.relation,
            session: relation.session,
            host: relation.id.host,
            presentation_revision: crate::widgets::composite_edit_host::presentation_revision(host.widget.as_ref()),
            host_facts,
        })
    }

    pub(crate) fn run_composite_child(
        &mut self,
        id: &CompositeEditorId,
        operation: CompositeEditOperation,
        cx: &mut crate::core::widget::EventContext,
        event: Option<&crate::core::event::Event>,
    ) -> CompositeEditReply {
        // Validate three distinct admission requirements before child mutation:
        // the current association, the exact event child, and its owner authority.
        if let Err(error) = self.validate_composite_editor(id) {
            return CompositeEditReply::failure_for(id, error);
        }

        if cx.widget_id != id.child {
            return CompositeEditReply::failure_for(id, CompositeEditOutcome::Stale);
        }

        if !cx.composite_edit_authority().is_some_and(|(authority, _, _)| authority == id) {
            return CompositeEditReply::failure_for(id, CompositeEditOutcome::WrongPhase);
        }

        // Current input requires capture and readiness. Host choice separately
        // requires readiness and accepts only observation or resolver reset.
        if cx.composite_edit_origin() == Some(CompositeEditOrigin::CurrentInput) && (!cx.composite_edit_has_capture() || !self.composite_editor_ready(id)) {
            return CompositeEditReply::failure_for(id, CompositeEditOutcome::Unavailable);
        }

        #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
        if cx.composite_edit_origin() == Some(CompositeEditOrigin::HostChoice)
            && (!self.composite_editor_ready(id)
                || !matches!(operation, CompositeEditOperation::ObserveAndActivity | CompositeEditOperation::ResetAfterResolverCommit { .. }))
        {
            return CompositeEditReply::failure_for(id, CompositeEditOutcome::Unavailable);
        }

        let policy = self
            .node(self.find_by_id(id.host).unwrap())
            .and_then(|node| crate::widgets::composite_edit_host::editing_policy(node.widget.as_ref()));
        let before = self.composite_editor_snapshot(id).unwrap();

        // Update the session and delegation before borrowing the child mutably.
        let relation = self
            .composite_editors
            .as_mut()
            .unwrap()
            .relations
            .iter_mut()
            .find(|relation| relation.id == *id)
            .unwrap();
        match &operation {
            CompositeEditOperation::SeedForEntry { .. } | CompositeEditOperation::SeedForEntryThenCurrentInput { .. } => {
                relation.session = relation.session.checked_add(1).expect("HAL-101 session generation exhausted");
                relation.delegated = true;
            }
            CompositeEditOperation::RetireDelegation => {
                relation.session = relation.session.checked_add(1).expect("HAL-101 session generation exhausted");
                relation.delegated = false;
            }
            CompositeEditOperation::ForwardCurrentInput | CompositeEditOperation::PlaceTouchCaret { .. }
                if cx.composite_edit_origin() == Some(CompositeEditOrigin::CurrentInput) =>
            {
                relation.delegated = true;
            }
            _ => {}
        }
        let session = relation.session;

        let child = self.find_by_id(id.child).unwrap();
        let field = self
            .node_mut(child)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<crate::widgets::text_field::TextField>()
            .unwrap();

        // Apply host availability only on a difference, then execute the closed operation once.
        if let Some(policy) = policy {
            if field.is_enabled() != policy.enabled || field.is_read_only() != policy.read_only {
                field.apply_availability_policy(policy.enabled, policy.read_only);
            }
        }

        let (outcome, handled) = field.run_composite_operation(operation, cx, event);
        let snapshot = field.composite_snapshot(id.clone(), session);

        // Canonical changes control layout dirtiness and whether Applied is reported as Unchanged.
        let changed = before.text != snapshot.text
            || before.cursor != snapshot.cursor
            || before.selection_anchor != snapshot.selection_anchor
            || before.selection_focus != snapshot.selection_focus;
        if changed {
            self.mark_layout_dirty(child);
        }

        CompositeEditReply {
            id: Some(id.clone()),
            session: Some(session),
            snapshot: Some(snapshot),
            outcome: if outcome == CompositeEditOutcome::Applied && !changed {
                CompositeEditOutcome::Unchanged
            } else {
                outcome
            },
            handled,
            stage: 1,
            host_action_already_emitted: false,
        }
    }

    pub(crate) fn composite_editor_ready(&self, id: &CompositeEditorId) -> bool {
        self.validate_composite_editor(id).is_ok()
            && self
                .composite_editors
                .as_ref()
                .is_some_and(|registry| registry.relations.iter().any(|relation| relation.id == *id && relation.ready))
    }

    pub(crate) fn set_composite_editor_ready(&mut self, id: &CompositeEditorId, ready: bool) -> Result<(), CompositeEditOutcome> {
        self.validate_composite_editor(id)?;

        let relation = self
            .composite_editors
            .as_mut()
            .unwrap()
            .relations
            .iter_mut()
            .find(|relation| relation.id == *id)
            .unwrap();
        let changed = relation.ready != ready;
        relation.ready = ready;

        // Unready revokes delegation; a changed transition to unready advances the session.
        if !ready {
            relation.delegated = false;
            if changed {
                relation.session = relation.session.checked_add(1).expect("HAL-101 composite session generation exhausted");
            }
        }

        // Apply host effects after readiness bookkeeping and the mutable relation borrow.
        if changed {
            if let Some(host) = self.find_by_id(id.host) {
                if !ready
                    && let Some(node) = self.node_mut(host)
                    && matches!(node.resident_cell_host, crate::core::widget_tree::ResidentCellHost::Choice)
                    && let Some(combo) = node.widget.as_any_mut().downcast_mut::<crate::widgets::combo_box::ComboBox>()
                {
                    combo.retire_cell_choice_popup_input();
                }

                self.mark_layout_dirty(host);
                self.mark_subtree_paint_dirty(host);
            }
        }

        Ok(())
    }

    /// Checks ordinary input readiness for resident Choice and DateTime editors, including a Choice editor's text child.
    pub(crate) fn composite_choice_input_ready(&self, node: &WidgetNode) -> bool {
        // A registered text child uses its parent's resident role for this gate.
        let host = if node.composite_editor_child {
            node.parent.and_then(|parent| self.node(parent))
        } else {
            Some(node)
        };

        let Some(host) = host.filter(|host| host.resident_cell_host != crate::core::widget_tree::ResidentCellHost::None) else {
            return true;
        };

        if let crate::core::widget_tree::ResidentCellHost::DateTime { ready } | crate::core::widget_tree::ResidentCellHost::Text { ready } =
            host.resident_cell_host
        {
            return ready;
        }

        crate::widgets::composite_edit_host::bound_id(host.widget.as_ref()).is_some_and(|id| id.host == host.id && self.composite_editor_ready(id))
    }

    pub(crate) fn composite_presentation_visible(&self, node_id: NodeId) -> bool {
        let Some(node) = self.node(node_id) else {
            return false;
        };

        if node.resident_cell_host != crate::core::widget_tree::ResidentCellHost::None {
            // A retained offscreen editor has no current cell placement. Its
            // interaction pin by itself confers no inline or overlay output.
            return self.composite_choice_input_ready(node) && self.get_rect(node_id).is_some_and(|rect| rect.width > 0.0 && rect.height > 0.0);
        }

        !node.composite_editor_child || self.composite_child_presentation_visible(node.id)
    }

    pub(crate) fn composite_child_presentation_visible(&self, child: TreeWidgetId) -> bool {
        let Some(node) = self.find_by_id(child).and_then(|node| self.node(node)) else {
            return false;
        };

        if !node.composite_editor_child {
            return true;
        }

        // The registered relation supplies readiness. The host supplies text visibility.
        let Some(relation) = self
            .composite_editors
            .as_ref()
            .and_then(|registry| registry.relations.iter().find(|relation| relation.id.child == child))
        else {
            return false;
        };

        self.composite_editor_ready(&relation.id)
            && self
                .find_by_id(relation.id.host)
                .and_then(|host| self.node(host))
                .is_some_and(|host| crate::widgets::composite_edit_host::visible(host.widget.as_ref()))
    }

    pub(crate) fn record_composite_choice_manifest(
        &mut self,
        owner_node: crate::core::widget_tree::NodeId,
        manifest: crate::engines::cell_mechanics::CompositeChoiceManifest,
    ) {
        // Attach the requested roles to the registered concrete owner mount.
        let Some(owner) = self.node(owner_node).map(|node| node.id) else {
            return;
        };

        let Some(mount) = self.concrete_mount(owner) else {
            return;
        };

        let Some(registry) = self.composite_editors.as_mut() else {
            return;
        };

        if registry.choice_owners.iter().any(|(id, token)| *id == owner && *token == mount) {
            registry.manifests.insert(owner, (mount, manifest));
        }
    }

    /// An existing Layout manifest is an unconsumed Phase-2 transaction.
    pub(crate) fn has_pending_composite_choice_work(&self) -> bool {
        self.composite_editors.as_ref().is_some_and(|registry| {
            registry
                .manifests
                .iter()
                .any(|(owner, (mount, _))| self.concrete_mount(*owner).as_ref() == Some(mount))
        })
    }

    pub(crate) fn clear_pending_composite_choice_manifest(&mut self, node: NodeId) {
        let Some(owner) = self.widget_id_for_node(node) else { return };
        let Some(mount) = self.concrete_mount(owner) else { return };

        // A replacement mount cannot clear its predecessor's request.
        if let Some(registry) = self.composite_editors.as_mut() {
            if registry.manifests.get(&owner).is_some_and(|(queued, _)| *queued == mount) {
                registry.manifests.remove(&owner);
            }
        }
    }

    pub(crate) fn composite_choice_owner_mounts(&self) -> Vec<(TreeWidgetId, crate::core::widget_tree::WidgetMountToken)> {
        self.composite_editors
            .as_ref()
            .map_or_else(Vec::new, |registry| registry.choice_owners.iter().map(|(owner, mount)| (*owner, mount.clone())).collect())
    }

    pub(crate) fn process_composite_choice_work(
        &mut self,
        router: &mut crate::core::event_router::EventRouter,
        domain: &mut crate::core::event::InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        frame_time_ms: u64,
    ) {
        self.process_composite_choice_work_in_root(router, domain, text_engine, frame_time_ms, None);
    }

    pub(crate) fn process_composite_choice_work_in_root(
        &mut self,
        router: &mut crate::core::event_router::EventRouter,
        domain: &mut crate::core::event::InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        frame_time_ms: u64,
        root: Option<NodeId>,
    ) {
        use crate::{
            core::widget_tree::ResidentCellHost,
            engines::cell_mechanics::{
                CompositeChoiceMountFacts, CompositeChoiceSettlement as Settlement, CompositeChoiceWork as Work, ResidentCellFamily, ResidentCellSpec,
                ResidentCellTarget,
            },
        };

        // Collect interaction facts only when the registry has owners to use them.
        let Some(registry) = self.composite_editors.as_ref() else {
            return;
        };

        if registry.choice_owners.is_empty() {
            return;
        }

        let owners = registry.choice_owners.clone();

        // Keyboard Capture belongs to the focused owner. Both it and plain
        // Focus protect the exact subtree, together with current pointer Capture.
        let interaction_owners: Vec<_> = domain
            .pointer_capture_manager
            .active_pointers()
            .into_iter()
            .filter_map(|pointer| domain.pointer_capture_manager.current_capture(pointer))
            .chain(domain.focus_manager.focused())
            .collect();

        for (owner, mount) in owners {
            // Qualify the saved mount and its membership in this traversal's root.
            if self.concrete_mount(owner).as_ref() != Some(&mount) {
                continue;
            }

            let Some(owner_node) = self.find_by_id(owner) else {
                continue;
            };

            if root.is_some_and(|root| !self.is_descendant_or_same(owner_node, root)) {
                continue;
            }

            // A qualified current scroll window can guide resident preparation
            // using the existing Layout basis. Layout still assigns placement.
            let basis = self
                .node_mut(owner_node)
                .and_then(|node| node.widget.composite_choice_owner_mut())
                .and_then(|mut source| source.owner_mut().composite_choice_window_basis());
            let window = basis.as_ref().and_then(|basis| self.current_composite_choice_window(owner_node, basis));

            if window.zip(basis.as_ref()).is_some_and(|(window, basis)| window.visual_y != basis.visual_y)
                && self.node(owner_node).is_some_and(|node| !node.dirty_layout)
            {
                self.mark_layout_dirty(owner_node);
            }

            // Consume the recorded request once, accepting only this mount's manifest.
            let manifest = self
                .composite_editors
                .as_mut()
                .unwrap()
                .manifests
                .remove(&owner)
                .and_then(|(token, manifest)| (token == mount).then_some(manifest));

            // Take membership and interaction pin facts from the same live resident
            // targets. The pins preserve residency independently of placement.
            let targets = self
                .node_mut(owner_node)
                .and_then(|node| node.widget.composite_choice_owner_mut())
                .map(|mut source| source.owner_mut().mounted_composite_choice_targets())
                .unwrap_or_default();
            let mounts = targets
                .into_iter()
                .filter_map(|(role, target)| {
                    let host = self.find_by_id(target.owner())?;
                    let node = self.node(host)?;

                    if node.parent != Some(owner_node) || node.resident_cell_host == ResidentCellHost::None || !target.valid(self) {
                        return None;
                    }

                    let pinned = interaction_owners.iter().any(|owner| self.is_descendant_of_node(*owner, host))
                        || match &target {
                            ResidentCellTarget::Choice(id) => self.composite_choice_has_active_editor(id, node),
                            ResidentCellTarget::DateTime(_) => node
                                .widget
                                .as_any()
                                .downcast_ref::<crate::widgets::DateTimePicker>()
                                .is_some_and(|picker| picker.window_popup_open()),
                            ResidentCellTarget::Text(_) => false,
                        };

                    Some((role, CompositeChoiceMountFacts { target, pinned }))
                })
                .collect();

            let work = self
                .node_mut(owner_node)
                .unwrap()
                .widget
                .composite_choice_owner_mut()
                .map(|mut source| source.owner_mut().collect_current_window_composite_choices(window, manifest, &mounts))
                .unwrap_or_default();

            // The source Widget/provider borrow has ended. Each work item is an
            // owned value and each structural/data operation requalifies owner.
            for work in work {
                if self.concrete_mount(owner).as_ref() != Some(&mount) {
                    break;
                }

                let settlement = match work {
                    Work::SyncBool {
                        binding,
                        revision,
                        facts,
                        factory,
                    } => {
                        // HAL391 §29: retain the original concrete binding. A saved
                        // node slot must never qualify a replacement as this editor.
                        let current = binding.consumer == mount
                            && binding.editor.is_live()
                            && self.concrete_mount(binding.editor.owner()).as_ref() == Some(&binding.editor)
                            && self
                                .node_mut(owner_node)
                                .and_then(|node| node.widget.composite_choice_owner_mut())
                                .is_some_and(|mut source| source.owner_mut().bool_editor_binding_current(&binding, revision));
                        if !current {
                            continue;
                        }

                        let Some(child) = self.find_by_id(binding.editor.owner()) else { continue };
                        if !self.node(child).is_some_and(|node| {
                            node.parent == Some(owner_node)
                                && !node.composite_editor_child
                                && node.cell_editor_presentation == crate::core::appearance::CellEditorPresentation::CellIntegrated
                        }) {
                            continue;
                        }

                        let changed = facts.and_then(|(checked, disabled)| {
                            crate::widgets::cell_editor_factory::sync_listview_bool_editor(
                                factory.as_ref(),
                                self.node_mut(child).unwrap().widget.as_mut(),
                                checked,
                                disabled,
                            )
                        });
                        match changed {
                            Some(true) => self.mark_paint_dirty(child),
                            Some(false) => {}
                            None => self.mark_layout_dirty(owner_node),
                        }
                        continue;
                    }
                    Work::Mount {
                        role,
                        key,
                        mut widget,
                        family,
                        text_binding,
                    } => {
                        if family == ResidentCellFamily::Text
                            && domain.focus_manager.focused().is_some()
                            && let Some(field) = widget.as_any_mut().downcast_mut::<crate::widgets::text_field::TextField>()
                        {
                            field.set_start_captured(false);
                        }
                        let node = self.add_child(owner_node, widget, Some(key), 0);
                        let host = self.node(node).unwrap().id;

                        // Choice may retain a valid relation after cell qualification
                        // fails. DateTime requires a qualified picker mount.
                        let qualification = self.qualify_cell_editor(owner_node, node, role.row_id, role.column_id);
                        if let Err(refusal) = qualification {
                            tracing::warn!(?refusal, ?role, "HAL391 cell choice remains standalone");
                        }

                        let target = match family {
                            ResidentCellFamily::Choice => self.composite_editor_id(host).map(ResidentCellTarget::Choice),
                            ResidentCellFamily::DateTime
                                if qualification.is_ok() && self.node(node).is_some_and(|node| node.widget.as_any().is::<crate::widgets::DateTimePicker>()) =>
                            {
                                self.concrete_mount(host).map(ResidentCellTarget::DateTime).ok_or(CompositeEditOutcome::Stale)
                            }
                            ResidentCellFamily::DateTime => Err(CompositeEditOutcome::Unavailable),
                            ResidentCellFamily::Text
                                if qualification.is_ok()
                                    && self
                                        .node(node)
                                        .is_some_and(|node| node.widget.as_any().is::<crate::widgets::text_field::TextField>()) =>
                            {
                                self.concrete_mount(host).map(ResidentCellTarget::Text).ok_or(CompositeEditOutcome::Stale)
                            }
                            ResidentCellFamily::Text => Err(CompositeEditOutcome::Unavailable),
                        };

                        match target {
                            Ok(target) => {
                                self.node_mut(node).unwrap().resident_cell_host = match family {
                                    ResidentCellFamily::Choice => ResidentCellHost::Choice,
                                    ResidentCellFamily::DateTime => ResidentCellHost::DateTime { ready: true },
                                    ResidentCellFamily::Text => ResidentCellHost::Text { ready: true },
                                };

                                if let (Some(binding), ResidentCellTarget::Text(mount)) = (text_binding, &target) {
                                    *binding.borrow_mut() = Some(mount.clone());
                                }

                                Settlement::Mounted {
                                    role,
                                    node,
                                    owner: host,
                                    target,
                                }
                            }
                            Err(outcome) => {
                                self.remove_node(node);
                                Settlement::Rejected { role, outcome }
                            }
                        }
                    }
                    Work::Sync { role, target, spec, factory } => {
                        // Collection established a candidate. The factory needs
                        // the same live target and parent at the point of mutation.
                        let valid = target.valid(self)
                            && self
                                .find_by_id(target.owner())
                                .and_then(|node| self.node(node))
                                .is_some_and(|node| node.parent == Some(owner_node));

                        if !valid {
                            Settlement::Rejected {
                                role,
                                outcome: CompositeEditOutcome::Stale,
                            }
                        } else {
                            match (&target, spec) {
                                (ResidentCellTarget::Choice(id), ResidentCellSpec::Choice(spec)) => {
                                    let mut cx = CompositeEditorOwnerContext {
                                        tree: self,
                                        router,
                                        domain,
                                        text_engine,
                                        frame_time_ms,
                                    };
                                    let reply = factory.sync_combo_box_editor(&mut cx, id, spec);

                                    // Choice readiness follows the factory reply even
                                    // when presentation qualification leaves it standalone.
                                    if let Some(node) = cx.tree.find_by_id(id.host) {
                                        if let Err(refusal) = cx.tree.qualify_cell_editor(owner_node, node, role.row_id, role.column_id) {
                                            tracing::warn!(?refusal, ?role, "HAL391 cell choice remains standalone");
                                        }
                                    }

                                    let _ = cx.tree.set_composite_editor_ready(id, reply.applied());

                                    Settlement::Synced { role, outcome: reply.outcome }
                                }
                                (ResidentCellTarget::DateTime(_), ResidentCellSpec::DateTime(spec)) => {
                                    let node = self.find_by_id(target.owner()).unwrap();
                                    let qualified = self.qualify_cell_editor(owner_node, node, role.row_id, role.column_id).is_ok();
                                    let reply = qualified
                                        .then(|| factory.sync_date_time_editor(self.node_mut(node).unwrap().widget.as_mut(), &spec))
                                        .flatten();

                                    // A declined qualification or unsupported factory
                                    // leaves the mount unavailable. Keep factory errors distinct.
                                    match reply {
                                        Some(Ok(changed)) => {
                                            self.set_resident_direct_ready(&target, true, router, domain, text_engine);
                                            if changed {
                                                self.mark_paint_dirty(node);
                                            }

                                            Settlement::Synced {
                                                role,
                                                outcome: if changed { CompositeEditOutcome::Applied } else { CompositeEditOutcome::Unchanged },
                                            }
                                        }
                                        other => {
                                            self.set_resident_direct_ready(&target, false, router, domain, text_engine);

                                            Settlement::NonReady {
                                                role,
                                                reason: if other.is_some() {
                                                    crate::engines::cell_mechanics::CompositeChoiceReadiness::Error
                                                } else {
                                                    crate::engines::cell_mechanics::CompositeChoiceReadiness::Unavailable
                                                },
                                            }
                                        }
                                    }
                                }
                                (ResidentCellTarget::Text(_), ResidentCellSpec::Text(spec)) => {
                                    let node = self.find_by_id(target.owner()).unwrap();
                                    let qualified = self.qualify_cell_editor(owner_node, node, role.row_id, role.column_id).is_ok();
                                    let reply = qualified
                                        .then(|| {
                                            factory.sync_text_editor_with_input_mode(
                                                self.node_mut(node).unwrap().widget.as_mut(),
                                                &spec.editor,
                                                &spec.affixes,
                                                spec.input_mode,
                                            )
                                        })
                                        .flatten();
                                    if let Some(changed) = reply {
                                        self.set_resident_direct_ready(&target, true, router, domain, text_engine);
                                        if changed.layout {
                                            self.mark_layout_dirty(node);
                                        }

                                        if changed.paint {
                                            self.mark_paint_dirty(node);
                                        }

                                        Settlement::Synced {
                                            role,
                                            outcome: if changed.layout || changed.paint {
                                                CompositeEditOutcome::Applied
                                            } else {
                                                CompositeEditOutcome::Unchanged
                                            },
                                        }
                                    } else {
                                        self.set_resident_direct_ready(&target, false, router, domain, text_engine);
                                        Settlement::NonReady {
                                            role,
                                            reason: crate::engines::cell_mechanics::CompositeChoiceReadiness::Unavailable,
                                        }
                                    }
                                }
                                _ => Settlement::Rejected {
                                    role,
                                    outcome: CompositeEditOutcome::Unavailable,
                                },
                            }
                        }
                    }
                    Work::Remove {
                        role,
                        node,
                        owner: target_owner,
                        target,
                    } => {
                        // The saved node slot needs the same live target and parent before removal.
                        if target.valid(self) && self.node(node).is_some_and(|node| node.id == target_owner && node.parent == Some(owner_node)) {
                            self.remove_node(node);
                            Settlement::Removed { role }
                        } else {
                            Settlement::Rejected {
                                role,
                                outcome: CompositeEditOutcome::Stale,
                            }
                        }
                    }
                    Work::NonReady { role, target, reason } => {
                        if let Some(target) = target {
                            match &target {
                                ResidentCellTarget::Choice(id) => {
                                    let _ = self.set_composite_editor_ready(id, false);
                                }
                                ResidentCellTarget::DateTime(_) | ResidentCellTarget::Text(_) => {
                                    self.set_resident_direct_ready(&target, false, router, domain, text_engine)
                                }
                            }
                        }

                        Settlement::NonReady { role, reason }
                    }
                };

                // Effects may retire the source owner. Deliver the settlement
                // only to the same concrete mount under a fresh borrow.
                if self.concrete_mount(owner).as_ref() != Some(&mount) {
                    break;
                }

                if let Some(mut source) = self.node_mut(owner_node).and_then(|node| node.widget.composite_choice_owner_mut()) {
                    source.owner_mut().settle_composite_choice_work(settlement);
                }
            }
        }
    }

    fn set_resident_direct_ready(
        &mut self,
        target: &crate::engines::cell_mechanics::ResidentCellTarget,
        ready: bool,
        router: &mut crate::core::event_router::EventRouter,
        domain: &mut crate::core::event::InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
    ) {
        use crate::core::widget_tree::ResidentCellHost;

        // Only a current direct resident mount with changed readiness can proceed.
        if !target.valid(self) {
            return;
        }

        let Some(node) = self.find_by_id(target.owner()) else {
            return;
        };

        let current = self.node(node).unwrap().resident_cell_host;
        let next = match current {
            ResidentCellHost::DateTime { .. } => ResidentCellHost::DateTime { ready },
            ResidentCellHost::Text { .. } => ResidentCellHost::Text { ready },
            _ => return,
        };
        if current == next {
            return;
        }

        // Release this owner's Capture before publishing non-readiness. Snapshot
        // its pointer sessions before requesting keyboard release.
        if !ready {
            let pointers: Vec<_> = domain
                .pointer_capture_manager
                .active_pointers()
                .into_iter()
                .filter(|pointer| domain.pointer_capture_manager.current_capture(*pointer) == Some(target.owner()))
                .collect();

            if domain.focus_manager.focused() == Some(target.owner()) && domain.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture {
                router.handle_engine_action(self, crate::runtime::actions::ActionId::RELEASE_CAPTURE, None, domain, text_engine, None);
            }

            // Keyboard release and earlier cancellations can change pointer ownership.
            for pointer in pointers {
                if domain.pointer_capture_manager.current_capture(pointer) == Some(target.owner()) {
                    router.cancel_pointer_session(pointer, crate::core::event::CancellationReason::SystemCancel, domain);
                }
            }

            // Capture callbacks can retire the mount before readiness is published.
            if !target.valid(self) {
                return;
            }
        }

        let widget = self.node_mut(node).unwrap();
        widget.resident_cell_host = next;

        if !ready && let Some(picker) = widget.widget.as_any_mut().downcast_mut::<crate::widgets::DateTimePicker>() {
            picker.retire_cell_popup_input();
        }

        self.mark_layout_dirty(node);
        self.mark_paint_dirty(node);
    }

    fn composite_choice_has_active_editor(&self, target: &CompositeEditorId, node: &WidgetNode) -> bool {
        use crate::widgets::{combo_box::ComboBox, composite_edit_host};

        self.composite_editors.as_ref().is_some_and(|registry| {
            registry.relations.iter().any(|relation| {
                relation.id == *target
                    && relation.ready
                    // Text editing and IME are subordinate to the live
                    // delegation. A visible input configuration alone is inert.
                    && ((relation.delegated && composite_edit_host::active(node.widget.as_ref()))
                        || node
                            .widget
                            .as_any()
                            .downcast_ref::<ComboBox>()
                            .is_some_and(|combo| combo.popup_input_revision().is_some()))
            })
        })
    }
}
