//! Private HAL-425F participation at the existing App/Screen settlement owner.
//! This registry contains weak identity and bounded work observations, never C,
//! application models, reducers, or an alternate execution loop.

use super::{AppRoot, ScreenContext, ScreenFrameContext};
use crate::{
    core::{
        event::WindowId,
        lifecycle::LifecycleRegistry,
        widget::Widget,
        widget_tree::{NodeId, WidgetHandle, WidgetMountToken, WidgetTree},
    },
    model::local_commands::{
        LocalCommandBindError, LocalCommandEmitter, LocalCommandProjection, LocalCommandRefusal, LocalCommandReport, LocalCommandSettleError, LocalCommands,
    },
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::{Rc, Weak},
    sync::Arc,
};

pub(super) struct EntryIdentity {
    root:              RefCell<Option<WidgetMountToken>>,
    pub(super) active: Cell<bool>,
    projection_epoch:  RefCell<Rc<()>>,
}

impl EntryIdentity {
    pub fn new() -> Rc<Self> {
        Rc::new(Self {
            root:             RefCell::new(None),
            active:           Cell::new(true),
            projection_epoch: RefCell::new(Rc::new(())),
        })
    }

    fn begin_mount(&self) {
        self.root.replace(None);
    }

    pub(super) fn set_active(&self, active: bool) {
        if active && !self.active.replace(active) {
            self.projection_recovered();
        } else {
            self.active.set(active);
        }
    }

    fn projection_recovered(&self) {
        // An owned cause epoch has no integer exhaustion or retained event log.
        // Concrete widget identity remains the existing mount witness.
        self.projection_epoch.replace(Rc::new(()));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CallPhase {
    Construction,
    Settlement,
}

#[derive(Clone)]
struct OwnerCall {
    entry:        Rc<EntryIdentity>,
    window:       WindowId,
    root:         Option<NodeId>,
    phase:        CallPhase,
    construction: Option<(NodeId, Vec<NodeId>)>,
    tree:         Option<WidgetMountToken>,
}

// Find the newly inserted branch beneath this construction parent.
fn in_new_construction_branch(tree: &WidgetTree, mut node: NodeId, parent: NodeId, previous: &[NodeId]) -> bool {
    while let Some(owner) = tree.parent(node) {
        if owner == parent {
            return !previous.contains(&node);
        }

        node = owner;
    }

    false
}

struct ScopeBinding {
    app:              Weak<CommandRegistry>,
    entry:            Weak<EntryIdentity>,
    window:           WindowId,
    mount:            Option<WidgetMountToken>,
    anchor:           Option<NodeId>,
    projection_epoch: Rc<()>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProjectionPolicy {
    Readout,
    Required,
}

pub(crate) struct CommandScope {
    binding:            RefCell<Option<ScopeBinding>>,
    retired:            Cell<bool>,
    pub(crate) queued:  Cell<usize>,
    projection:         Cell<Option<ProjectionPolicy>>,
    pub(crate) visited: Cell<bool>,
    pub(crate) report:  RefCell<LocalCommandReport>,
    cap:                usize,
    frozen:             Cell<usize>,
    permits:            Cell<usize>,
    project:            Cell<bool>,
    receipt_pending:    Cell<bool>,
    notice_outstanding: Cell<bool>,
    notice_identity:    Arc<()>,
}

impl CommandScope {
    pub(crate) fn new(cap: usize) -> Rc<Self> {
        Rc::new(Self {
            binding: RefCell::new(None),
            retired: Cell::new(false),
            queued: Cell::new(0),
            projection: Cell::new(None),
            visited: Cell::new(false),
            report: RefCell::new(LocalCommandReport::default()),
            cap,
            frozen: Cell::new(0),
            permits: Cell::new(0),
            project: Cell::new(false),
            receipt_pending: Cell::new(false),
            notice_outstanding: Cell::new(false),
            notice_identity: Arc::new(()),
        })
    }

    pub(crate) fn retire(&self) {
        self.retired.set(true);
        self.projection.set(None);
    }

    pub(crate) fn projection_outstanding(&self) -> bool {
        self.projection.get().is_some()
    }

    fn blocks_input(&self) -> bool {
        self.projection.get() == Some(ProjectionPolicy::Required)
    }

    pub(crate) fn record_projection(&self, policy: ProjectionPolicy, outcome: LocalCommandProjection) {
        match outcome {
            LocalCommandProjection::Complete => self.projection.set(None),
            LocalCommandProjection::Refused => self.refuse_projection(policy),
        }
    }

    fn refuse_projection(&self, policy: ProjectionPolicy) {
        // INV-425F-READOUT: a failed retry preserves an outstanding required refusal.
        if !self.blocks_input() {
            self.projection.set(Some(policy));
        }

        let mut binding = self.binding.borrow_mut();

        if let Some(binding) = binding.as_mut()
            && let Some(entry) = binding.entry.upgrade()
        {
            // Only a cause after this refusal can offer the next retry. A
            // reconstruction performed by the failed projection is not a wake.
            binding.projection_epoch = entry.projection_epoch.borrow().clone();
        }
    }

    pub(crate) fn is_retired(&self) -> bool {
        if self.retired.get() {
            return true;
        }

        let binding = self.binding.borrow();
        let Some(binding) = binding.as_ref() else {
            return false;
        };

        let Some(app) = binding.app.upgrade() else {
            return true;
        };

        let Some(entry) = binding.entry.upgrade() else {
            return true;
        };

        !app.window_alive(binding.window)
            || binding.mount.as_ref().is_some_and(|mount| !mount.is_live())
            || entry.root.borrow().as_ref().is_some_and(|root| !root.is_live())
    }

    fn suspended(&self) -> bool {
        self.binding
            .borrow()
            .as_ref()
            .and_then(|binding| binding.entry.upgrade())
            .is_some_and(|entry| !entry.active.get())
    }

    fn pending_mount(&self) -> bool {
        self.binding
            .borrow()
            .as_ref()
            .is_some_and(|binding| binding.mount.is_none() || binding.entry.upgrade().is_some_and(|entry| entry.root.borrow().is_none()))
    }

    pub(crate) fn admission(&self) -> Result<(), LocalCommandRefusal> {
        if self.is_retired() || self.binding.borrow().is_none() {
            return Err(LocalCommandRefusal::Retired);
        }

        if self.suspended() {
            return Err(LocalCommandRefusal::Suspended);
        }

        if self.blocks_input() {
            return Err(LocalCommandRefusal::CheckpointBlocked);
        }

        Ok(())
    }

    fn eligible(&self) -> bool {
        !self.is_retired() && !self.suspended() && !self.pending_mount() && self.binding.borrow().is_some()
    }

    fn recovery_pending(&self) -> bool {
        let binding = self.binding.borrow();
        let Some(binding) = binding.as_ref() else {
            return false;
        };

        binding
            .entry
            .upgrade()
            .is_some_and(|entry| !Rc::ptr_eq(&binding.projection_epoch, &entry.projection_epoch.borrow()))
    }

    fn app(&self) -> Option<Rc<CommandRegistry>> {
        self.binding.borrow().as_ref().and_then(|binding| binding.app.upgrade())
    }

    pub(crate) fn receipt_notice(&self) {
        self.receipt_pending.set(true);

        if self.eligible() && !self.blocks_input() {
            self.notify();
        }
    }

    pub(crate) fn notify(&self) -> bool {
        if !self.eligible() || self.blocks_input() {
            return true;
        }

        let Some(app) = self.app() else {
            return true;
        };

        if app.observing.get() || self.notice_outstanding.replace(true) {
            return true;
        }

        let notify = app.notify.borrow().clone();

        let accepted = notify.is_none_or(|notify| notify(Arc::downgrade(&self.notice_identity)));

        if !accepted {
            self.notice_outstanding.set(false);
        }

        accepted
    }

    pub(crate) fn take_permit(&self) -> bool {
        if !self.eligible() || self.blocks_input() || self.permits.get() == 0 || self.frozen.get() == 0 {
            return false;
        }

        self.permits.set(self.permits.get() - 1);
        self.frozen.set(self.frozen.get() - 1);

        true
    }

    pub(crate) fn may_retry_projection(&self) -> bool {
        self.project.get()
    }
}

type Notify = Rc<dyn Fn(std::sync::Weak<()>) -> bool>;

struct WindowBudget {
    remaining: usize,
    cursor:    usize,
}

pub(crate) struct CommandRegistry {
    scopes:     RefCell<Vec<Weak<CommandScope>>>,
    call:       RefCell<Option<OwnerCall>>,
    lifecycle:  RefCell<Weak<RefCell<LifecycleRegistry>>>,
    notify:     RefCell<Option<Notify>>,
    observing:  Cell<bool>,
    budgets:    RefCell<HashMap<WindowId, WindowBudget>>,
    checkpoint: Cell<bool>,
}

impl CommandRegistry {
    pub(super) fn new() -> Rc<Self> {
        Rc::new(Self {
            scopes:     RefCell::new(Vec::new()),
            call:       RefCell::new(None),
            lifecycle:  RefCell::new(Weak::new()),
            notify:     RefCell::new(None),
            observing:  Cell::new(false),
            budgets:    RefCell::new(HashMap::new()),
            checkpoint: Cell::new(false),
        })
    }

    pub(super) fn attach_lifecycle(&self, lifecycle: &Rc<RefCell<LifecycleRegistry>>) {
        *self.lifecycle.borrow_mut() = Rc::downgrade(lifecycle);
    }

    fn window_alive(&self, window: WindowId) -> bool {
        self.lifecycle
            .borrow()
            .upgrade()
            .is_none_or(|registry| registry.borrow().window_state(window).is_none_or(|state| state.is_alive()))
    }

    pub(super) fn set_notifier(&self, notify: Notify) {
        *self.notify.borrow_mut() = Some(notify);
    }

    // Match the original notice capability before reopening its notification slot.
    pub(super) fn consume_notice(&self, identity: &std::sync::Weak<()>) -> bool {
        let scopes = self.scopes();

        for scope in scopes {
            if std::sync::Weak::ptr_eq(identity, &Arc::downgrade(&scope.notice_identity)) {
                scope.notice_outstanding.set(false);

                return scope.eligible() && !scope.blocks_input() && (scope.queued.get() != 0 || scope.receipt_pending.get());
            }
        }

        false
    }

    fn scopes(&self) -> Vec<Rc<CommandScope>> {
        let mut registry = self.scopes.borrow_mut();
        registry.retain(|scope| scope.strong_count() != 0);

        registry.iter().filter_map(Weak::upgrade).collect()
    }

    // A window's frame-attempt budget is shared by its causal checkpoints.
    pub(super) fn begin_attempt(&self) {
        for budget in self.budgets.borrow_mut().values_mut() {
            budget.remaining = 64;
        }

        self.observing.set(true);
    }

    pub(super) fn finish_attempt(&self) {
        self.observing.set(false);
    }

    pub(super) fn attempt(self: &Rc<Self>) -> AttemptGuard {
        self.begin_attempt();

        AttemptGuard(self.clone())
    }

    fn recover_entry(&self, entry: &Rc<EntryIdentity>, window: WindowId) {
        if self.scopes().iter().any(|scope| {
            scope.eligible()
                && scope.projection_outstanding()
                && scope
                    .binding
                    .borrow()
                    .as_ref()
                    .is_some_and(|binding| binding.window == window && binding.entry.ptr_eq(&Rc::downgrade(entry)))
        }) {
            entry.projection_recovered();
        }
    }

    pub(super) fn dependency_recovered(&self, window: Option<WindowId>) {
        let mut entries = Vec::new();
        for scope in self.scopes() {
            if !scope.eligible() || !scope.projection_outstanding() {
                continue;
            }

            let binding = scope.binding.borrow();
            let Some(binding) = binding.as_ref().filter(|binding| window.is_none_or(|window| binding.window == window)) else {
                continue;
            };

            let Some(entry) = binding.entry.upgrade() else {
                continue;
            };

            if !entries.iter().any(|seen| Rc::ptr_eq(seen, &entry)) {
                entry.projection_recovered();
                entries.push(entry);
            }
        }
    }

    pub(super) fn reconstructed(&self) {
        let call = self.call.borrow().clone();

        if let Some(call) = call.filter(|call| call.phase == CallPhase::Settlement) {
            self.recover_entry(&call.entry, call.window);
        }
    }

    pub(super) fn has_work(&self, window: Option<WindowId>) -> bool {
        self.scopes().iter().any(|scope| {
            if !scope.eligible() || window.is_some_and(|window| !scope.binding.borrow().as_ref().is_some_and(|binding| binding.window == window)) {
                return false;
            }

            (scope.projection_outstanding() && scope.recovery_pending()) || (!scope.blocks_input() && (scope.queued.get() != 0 || scope.receipt_pending.get()))
        })
    }

    fn call(self: &Rc<Self>, entry: &Rc<EntryIdentity>, window: WindowId, root: Option<NodeId>, phase: CallPhase) -> CallGuard {
        let previous = self.call.replace(Some(OwnerCall {
            entry: entry.clone(),
            window,
            root,
            phase,
            construction: None,
            tree: entry.root.borrow().clone(),
        }));

        CallGuard {
            registry: self.clone(),
            previous,
        }
    }

    pub(super) fn construction(
        self: &Rc<Self>,
        entry: &Rc<EntryIdentity>,
        window: WindowId,
        tree: &WidgetTree,
        parent: NodeId,
        previous_children: &[NodeId],
    ) -> CallGuard {
        // INV-425F-LIFETIME: old scopes stay retired while the same entry is
        // pending its next actual insertion result; no old root is resurrected.
        for scope in self.scopes() {
            if scope
                .binding
                .borrow()
                .as_ref()
                .is_some_and(|binding| binding.entry.ptr_eq(&Rc::downgrade(entry)))
            {
                scope.retire();
            }
        }

        entry.begin_mount();

        let guard = self.call(entry, window, None, CallPhase::Construction);
        let mut call = self.call.borrow_mut();
        let call = call.as_mut().expect("construction call installed");
        call.construction = Some((parent, previous_children.to_vec()));
        call.tree = tree.node(parent).and_then(|node| tree.concrete_mount(node.id));

        guard
    }

    pub(super) fn settlement(self: &Rc<Self>, entry: &Rc<EntryIdentity>, window: WindowId, root: Option<NodeId>) -> CallGuard {
        self.call(entry, window, root, CallPhase::Settlement)
    }

    // Finalize pending scopes from the actual inserted root and retire foreign anchors.
    pub(super) fn complete_mount(&self, entry: &Rc<EntryIdentity>, tree: &WidgetTree, root: NodeId) {
        *entry.root.borrow_mut() = tree.node(root).and_then(|node| tree.concrete_mount(node.id));

        for scope in self.scopes() {
            let mut binding = scope.binding.borrow_mut();
            let Some(binding) = binding.as_mut().filter(|binding| binding.entry.ptr_eq(&Rc::downgrade(entry))) else {
                continue;
            };

            if binding.mount.is_none() {
                binding.mount = entry.root.borrow().clone();
            }

            if binding.anchor.is_some_and(|anchor| !tree.is_descendant_or_same(anchor, root)) {
                scope.retire();
            }
        }
    }

    fn bind<C: 'static, W: Widget + 'static>(
        self: &Rc<Self>,
        receiver: &mut LocalCommands<C>,
        tree: &WidgetTree,
        anchor: Option<&WidgetHandle<W>>,
    ) -> Result<LocalCommandEmitter<C>, LocalCommandBindError> {
        if wrong_phase() {
            return Err(LocalCommandBindError::WrongPhase);
        }

        let call = self.call.borrow().clone().ok_or(LocalCommandBindError::NoOwner)?;
        let anchor = anchor
            .map(|handle| tree.resolve_widget_for_mutation(handle).map_err(LocalCommandBindError::Anchor))
            .transpose()?;

        // Construction may defer its root; settlement needs the containing mount.
        if !call.tree.as_ref().is_some_and(|mount| tree.owns_mount_tree(mount)) {
            return Err(LocalCommandBindError::WrongOwner);
        }

        if call.phase == CallPhase::Settlement && call.root.is_none() {
            return Err(LocalCommandBindError::MountUnavailable);
        }

        if let (Some(anchor), Some(root)) = (anchor, call.root) {
            if !tree.is_descendant_or_same(anchor, root) {
                return Err(LocalCommandBindError::WrongOwner);
            }
        }

        if let (Some(anchor), Some((parent, previous))) = (anchor, call.construction.as_ref())
            && !in_new_construction_branch(tree, anchor, *parent, previous)
        {
            return Err(LocalCommandBindError::WrongOwner);
        }

        // A live binding cannot migrate; explicit retirement permits a fresh scope.
        if !receiver.scope().is_retired() {
            let binding = receiver.scope().binding.borrow();

            if let Some(binding) = binding.as_ref() {
                return Err(if binding.app.ptr_eq(&Rc::downgrade(self)) && binding.entry.ptr_eq(&Rc::downgrade(&call.entry)) {
                    LocalCommandBindError::AlreadyBound
                } else {
                    LocalCommandBindError::WrongOwner
                });
            }
        }

        if receiver.scope().is_retired() {
            receiver.fresh_scope();
        }

        // Construction can defer the concrete mount, while settlement requires one.
        let mount = match anchor.or(call.root) {
            Some(node) => Some(
                tree.node(node)
                    .and_then(|node| tree.concrete_mount(node.id))
                    .ok_or(LocalCommandBindError::MountUnavailable)?,
            ),
            None if call.phase == CallPhase::Construction => None,
            None => return Err(LocalCommandBindError::MountUnavailable),
        };

        let scope = receiver.scope();
        *scope.binding.borrow_mut() = Some(ScopeBinding {
            app: Rc::downgrade(self),
            entry: Rc::downgrade(&call.entry),
            window: call.window,
            mount,
            anchor,
            projection_epoch: call.entry.projection_epoch.borrow().clone(),
        });

        self.scopes.borrow_mut().push(Rc::downgrade(scope));

        Ok(receiver.emitter())
    }

    pub(crate) fn validate_settlement(&self, scope: &CommandScope) -> Result<(), LocalCommandSettleError> {
        if wrong_phase() {
            return Err(LocalCommandSettleError::WrongPhase);
        }

        // Check entry/window ownership and mount participation before settlement.
        // The existing callback must also hold the registry's checkpoint.
        let call = self.call.borrow().clone().ok_or(LocalCommandSettleError::NoSettlementOwner)?;
        let binding = scope.binding.borrow();
        let binding = binding.as_ref().ok_or(LocalCommandSettleError::NoSettlementOwner)?;

        if !binding.entry.ptr_eq(&Rc::downgrade(&call.entry)) || binding.window != call.window {
            return Err(LocalCommandSettleError::WrongOwner);
        }

        if !scope.is_retired() && scope.pending_mount() {
            return Err(LocalCommandSettleError::MountPending);
        }

        if !scope.is_retired() && scope.suspended() {
            return Err(LocalCommandSettleError::Suspended);
        }

        if call.phase != CallPhase::Settlement || !self.checkpoint.get() {
            return Err(LocalCommandSettleError::WrongPhase);
        }

        Ok(())
    }

    // Freeze eligible prefixes, then distribute the window's remaining permits.
    // The guard charges consumed permits and records missing component forwarding.
    pub(super) fn checkpoint(self: &Rc<Self>, window: WindowId) -> CheckpointGuard {
        let scopes: Vec<_> = self
            .scopes()
            .into_iter()
            .filter(|scope| scope.eligible() && scope.binding.borrow().as_ref().is_some_and(|binding| binding.window == window))
            .collect();

        let mut budgets = self.budgets.borrow_mut();
        let budget = budgets.entry(window).or_insert(WindowBudget { remaining: 64, cursor: 0 });

        for scope in &scopes {
            let recovery = {
                let mut binding = scope.binding.borrow_mut();
                let binding = binding.as_mut().expect("eligible binding");
                let entry = binding.entry.upgrade().expect("eligible entry");
                let epoch = entry.projection_epoch.borrow().clone();
                let changed = !Rc::ptr_eq(&binding.projection_epoch, &epoch);
                binding.projection_epoch = epoch;

                changed
            };

            // A receipt-only notice buys one opportunity, not an unread-report
            // polling loop. A later receipt sets this flag again after the cut.
            scope.receipt_pending.set(false);
            scope
                .frozen
                .set(if scope.blocks_input() && !recovery { 0 } else { scope.queued.get().min(scope.cap) });
            scope.permits.set(0);
            scope.visited.set(false);
            scope.project.set(scope.projection_outstanding() && recovery);
        }

        let mut allocated = 0;

        if !scopes.is_empty() {
            let start = budget.cursor % scopes.len();

            while allocated < budget.remaining {
                let mut progress = false;
                for offset in 0..scopes.len() {
                    let scope = &scopes[(start + offset) % scopes.len()];
                    if scope.permits.get() < scope.frozen.get() && allocated < budget.remaining {
                        scope.permits.set(scope.permits.get() + 1);
                        allocated += 1;
                        progress = true;
                    }
                }

                if !progress {
                    break;
                }
            }

            budget.cursor = (start + 1) % scopes.len();
        }

        self.checkpoint.set(true);

        CheckpointGuard {
            registry: self.clone(),
            window,
            scopes,
            allocated,
        }
    }
}

fn wrong_phase() -> bool {
    crate::core::rect_authority::is_layout_authority_active() || crate::core::rect_authority::is_paint_phase_active()
}

pub(super) struct CallGuard {
    registry: Rc<CommandRegistry>,
    previous: Option<OwnerCall>,
}

impl Drop for CallGuard {
    fn drop(&mut self) {
        *self.registry.call.borrow_mut() = self.previous.take();
    }
}

pub(super) struct CheckpointGuard {
    registry:  Rc<CommandRegistry>,
    window:    WindowId,
    scopes:    Vec<Rc<CommandScope>>,
    allocated: usize,
}

impl Drop for CheckpointGuard {
    fn drop(&mut self) {
        let mut unused = 0;

        for scope in &self.scopes {
            let scope_unused = scope.permits.replace(0);
            unused += scope_unused;

            if !scope.visited.get() && (scope_unused != 0 || scope.project.get()) && scope.eligible() {
                scope.report.borrow_mut().not_forwarded();
                scope.refuse_projection(ProjectionPolicy::Required);
                tracing::warn!("INV-425F-PARTICIPATION: containing Screen did not forward local command settlement");
            }
        }

        if let Some(budget) = self.registry.budgets.borrow_mut().get_mut(&self.window) {
            budget.remaining -= self.allocated - unused;
        }

        self.registry.checkpoint.set(false);
    }
}

pub(super) struct AttemptGuard(Rc<CommandRegistry>);

impl Drop for AttemptGuard {
    fn drop(&mut self) {
        self.0.finish_attempt();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum InputFence {
    Ready,
    BudgetPending,
    ProjectionRefused,
}

#[deny(missing_docs, rustdoc::broken_intra_doc_links)]
impl ScreenFrameContext<'_> {
    pub(crate) fn validate_view_parent(&self, parent: NodeId) -> Result<(), LocalCommandBindError> {
        if wrong_phase() {
            return Err(LocalCommandBindError::WrongPhase);
        }

        let call = self.app.local_commands.call.borrow();
        let call = call.as_ref().ok_or(LocalCommandBindError::NoOwner)?;
        let Some((construction_parent, previous)) = &call.construction else {
            return Err(LocalCommandBindError::WrongPhase);
        };

        // SPEC-HAL-427 INV-427-MOUNT requires actual owner evidence even
        // when a caller can assemble a ScreenFrameContext and live handle.
        if !call.tree.as_ref().is_some_and(|mount| self.tree.owns_mount_tree(mount))
            || (parent != *construction_parent && !in_new_construction_branch(self.tree, parent, *construction_parent, previous))
        {
            return Err(LocalCommandBindError::WrongOwner);
        }

        Ok(())
    }

    /// Bind an intake to the actual containing Screen mount and return its weak emitter.
    ///
    /// The framework must be invoking construction or settlement for this entry
    /// and tree. During Screen construction the default mount may remain pending
    /// until the actual root is inserted: the emitter can accept bounded work,
    /// but execution awaits finalization. A manually assembled context does not
    /// establish an owner. No native window handle or application identity tracking
    /// is required. Binding after retirement/replacement creates a fresh scope;
    /// old emitters remain retired and application subject changes stay explicit.
    ///
    /// # Errors
    ///
    /// Returns [`LocalCommandBindError::NoOwner`] without an actual containing
    /// call, [`LocalCommandBindError::WrongPhase`] during Layout/Paint, or
    /// [`LocalCommandBindError::MountUnavailable`] without the required concrete
    /// mount. A live binding to this entry returns
    /// [`LocalCommandBindError::AlreadyBound`]; a foreign tree or binding returns
    /// [`LocalCommandBindError::WrongOwner`].
    pub fn bind_local_commands<C: 'static>(&mut self, receiver: &mut LocalCommands<C>) -> Result<LocalCommandEmitter<C>, LocalCommandBindError> {
        self.app.local_commands.bind::<C, crate::widgets::label::Label>(receiver, self.tree, None)
    }

    /// Bind a component intake to its checked concrete anchor within this Screen entry.
    ///
    /// Use the component's ordinary mounted handle, not a guessed node/window
    /// identity. During framework-owned construction the anchor must belong to
    /// the newly constructed subtree; during settlement it must belong to this
    /// actual containing root. The containing owner explicitly forwards the
    /// component's settlement. Anchor removal retires emission immediately.
    /// A retired/replaced scope can be freshly bound; old emitters never follow it.
    ///
    /// # Errors
    ///
    /// Returns [`LocalCommandBindError::Anchor`] with the original checked-handle
    /// failure, or [`LocalCommandBindError::WrongOwner`] for a foreign tree,
    /// subtree or live binding. [`LocalCommandBindError::AlreadyBound`] rejects
    /// rebinding a live receiver to this entry. [`LocalCommandBindError::NoOwner`],
    /// [`LocalCommandBindError::WrongPhase`] and
    /// [`LocalCommandBindError::MountUnavailable`] identify absent call evidence,
    /// Layout/Paint or unavailable concrete mount, respectively.
    pub fn bind_local_commands_to<C: 'static, W: Widget + 'static>(
        &mut self,
        receiver: &mut LocalCommands<C>,
        anchor: &WidgetHandle<W>,
    ) -> Result<LocalCommandEmitter<C>, LocalCommandBindError> {
        self.app.local_commands.bind(receiver, self.tree, Some(anchor))
    }
}

#[deny(missing_docs, rustdoc::broken_intra_doc_links)]
impl ScreenContext<'_> {
    /// Bind an intake to this framework call's actual containing Screen mount.
    ///
    /// Binding is valid during framework-owned construction or settlement with
    /// the live tree; it is not restricted to initial construction. Pending
    /// construction can accept bounded emissions before the root is finalized,
    /// while settlement requires its actual mount. An unowned context cannot
    /// establish entry/window authority. A retired or replaced binding receives
    /// a fresh scope; prior emitters remain retired rather than retargeting.
    ///
    /// # Errors
    ///
    /// [`LocalCommandBindError::MountUnavailable`] reports an absent live tree or
    /// required concrete mount. Other failures are
    /// [`LocalCommandBindError::NoOwner`] for absent containing-call evidence,
    /// [`LocalCommandBindError::WrongPhase`] for Layout/Paint,
    /// [`LocalCommandBindError::AlreadyBound`] for a live binding to this entry,
    /// and [`LocalCommandBindError::WrongOwner`] for a foreign tree or binding.
    pub fn bind_local_commands<C: 'static>(&mut self, receiver: &mut LocalCommands<C>) -> Result<LocalCommandEmitter<C>, LocalCommandBindError> {
        let tree = self.tree.as_deref().ok_or(LocalCommandBindError::MountUnavailable)?;

        self.app.local_commands.bind::<C, crate::widgets::label::Label>(receiver, tree, None)
    }

    /// Bind a component intake to a checked retained anchor in the containing entry.
    ///
    /// Framework-owned construction or settlement supplies the actual owner and
    /// live tree. The anchor must be in the new construction subtree or current
    /// containing root, respectively; its concrete retirement immediately fences
    /// old emission. Forward the component's settlement once through the same
    /// owner. Rebinding after explicit retirement or mount replacement creates a
    /// new original scope, not an alias for old emitters or inferred subject state.
    ///
    /// # Errors
    ///
    /// Returns [`LocalCommandBindError::MountUnavailable`] if no live tree or
    /// required concrete mount is available. [`LocalCommandBindError::Anchor`]
    /// retains a checked access failure; [`LocalCommandBindError::WrongOwner`]
    /// rejects a foreign tree, subtree or live binding.
    /// [`LocalCommandBindError::AlreadyBound`] rejects a live binding to this
    /// entry. [`LocalCommandBindError::NoOwner`] and
    /// [`LocalCommandBindError::WrongPhase`] report absent call evidence or
    /// Layout/Paint, respectively. Do not recover by guessing another root.
    pub fn bind_local_commands_to<C: 'static, W: Widget + 'static>(
        &mut self,
        receiver: &mut LocalCommands<C>,
        anchor: &WidgetHandle<W>,
    ) -> Result<LocalCommandEmitter<C>, LocalCommandBindError> {
        let tree = self.tree.as_deref().ok_or(LocalCommandBindError::MountUnavailable)?;

        self.app.local_commands.bind(receiver, tree, Some(anchor))
    }
}

impl AppRoot {
    pub(super) fn sync_local_command_entries(&self) {
        for (index, entry) in self.screens.stack.iter().enumerate() {
            entry.local_commands.set_active(index + 1 == self.screens.stack.len());
        }

        for (index, entry) in self.modals.stack.iter().enumerate() {
            entry.local_commands.set_active(index + 1 == self.modals.stack.len());
        }
    }

    pub(super) fn has_pending_local_commands(&self) -> bool {
        self.sync_local_command_entries();

        self.context.local_commands.has_work(Some(self.composition_window))
    }

    pub(super) fn observe_local_command_input(&self) {
        if let Some(entry) = self.modals.top_entry().or_else(|| self.screens.stack.last()) {
            self.context.local_commands.recover_entry(&entry.local_commands, self.composition_window);
        }
    }

    // Fence this input owner; lower suspended entries do not participate.
    pub(super) fn local_command_input_fence(&self) -> InputFence {
        let entry = self.modals.top_entry().or_else(|| self.screens.stack.last());
        let Some(entry) = entry else {
            return InputFence::Ready;
        };

        let owner = Rc::downgrade(&entry.local_commands);
        let mut pending = false;
        for scope in self.context.local_commands.scopes() {
            if !scope.eligible()
                || !scope
                    .binding
                    .borrow()
                    .as_ref()
                    .is_some_and(|binding| binding.entry.ptr_eq(&owner) && binding.window == self.composition_window)
            {
                continue;
            }

            if scope.blocks_input() {
                return InputFence::ProjectionRefused;
            }

            pending |= scope.queued.get() != 0;
        }

        if pending { InputFence::BudgetPending } else { InputFence::Ready }
    }
}
