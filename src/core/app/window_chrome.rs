//! HAL424 bounded investigation declarations for ordinary retained window chrome.
//!
//! The actual App attachment owns each chrome occurrence. Persistent slot roots
//! remain ordinary ScreenHost children; declaration construction does not admit a
//! platform operation or adopt the investigation for production.

use super::{AppRoot, semantic_actions::SemanticActions};
use crate::{
    core::{
        composition::{Mount, MountError, mount},
        event::{InteractionDomainId, InteractionDomainState, WindowId, native_geometry::NativeGeometryOwner},
        widget_tree::{NodeId, WidgetAccessError, WidgetHandle, WidgetMountToken, WidgetTree},
    },
    runtime::actions::ActionActivationToken,
    widgets::{button::Button, screen_host::ScreenHost},
};
use std::{collections::VecDeque, fmt, rc::Rc};

// Cloning a declaration shares this callback; each construction receives its own context.
type ChromeFactory = dyn for<'a> Fn(&mut WindowChromeContext<'a>) -> Result<(), WindowChromeError>;

/// Creation-time decoration declaration for the bounded HAL424 investigation.
/// `Native` is the default. Cloned custom declarations share callback identity;
/// constructing a declaration neither runs the factory nor admits a native window.
#[derive(Clone, Default)]
pub enum WindowChrome {
    /// Uses the existing native decoration path; no retained chrome factory is supplied.
    #[default]
    Native,

    /// Shares an owned construction callback through `Rc`. Current creation admission
    /// accepts custom chrome only on macOS; this declaration is not production adoption.
    Custom(Rc<ChromeFactory>),
}

impl WindowChrome {
    /// Stores a `'static` construction callback in a shared declaration.
    /// The callback itself need not implement `Clone`; cloning `WindowChrome` shares its
    /// `Rc` identity. The callback runs only through the actual window-construction owner.
    pub fn custom(factory: impl for<'a> Fn(&mut WindowChromeContext<'a>) -> Result<(), WindowChromeError> + 'static) -> Self {
        Self::Custom(Rc::new(factory))
    }

    /// Reports the declaration variant without checking runtime support or invoking its factory.
    pub fn is_custom(&self) -> bool {
        matches!(self, Self::Custom(_))
    }
}

impl fmt::Debug for WindowChrome {
    /// Formats only `WindowChrome::Native` or `WindowChrome::Custom`, without exposing the callback.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.is_custom() { "WindowChrome::Custom" } else { "WindowChrome::Native" })
    }
}

impl PartialEq for WindowChrome {
    /// Compares native declarations as equal and custom declarations by shared `Rc` identity.
    /// It does not compare callback contents or independently constructed factories.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Native, Self::Native) => true,
            (Self::Custom(a), Self::Custom(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Eq for WindowChrome {}

/// Creation-time progression choice, independent of the decoration declaration.
/// Managed progression belongs to the bounded HAL424 investigation. Storing this value
/// neither starts an interaction nor establishes backend support.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowGeometry {
    /// Keeps geometry progression with the existing native path; this is the default.
    #[default]
    Native,

    /// Requests App-managed geometry progression where current creation admission permits it.
    /// The present configuration gate requires custom chrome on macOS; there is no silent fallback.
    Managed,
}

/// A named retained strip allocation of one actual ScreenHost.
/// The host's ordinary layout owns each strip and the remaining content rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowChromeSlot {
    /// The top chrome strip.
    Top,

    /// The bottom chrome strip.
    Bottom,

    /// The left chrome strip within the height remaining after top/bottom allocation.
    Left,

    /// The right chrome strip within the height remaining after top/bottom allocation.
    Right,
}

impl WindowChromeSlot {
    fn index(self) -> usize {
        self as usize
    }
}

/// A typed window-operation intent enrolled on an ordinary chrome Button.
/// The existing App settlement and native owners admit its effect; this value contains
/// no destination identity and does not prove a native state change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowCommand {
    /// Requests the owning window's existing close path: primary App exit or retained-secondary close policy.
    Close,

    /// Requests native minimization through the owning App's command settlement.
    Minimize,

    /// Requests native maximization, subject to current geometry-operation admission.
    Maximize,

    /// Requests native restoration from minimized/maximized state, separate from fullscreen selection.
    Restore,

    /// Requests the supplied fullscreen state; native observation remains distinct from this intent.
    SetFullscreen(bool),
}

/// The edge or corner offered by an explicit retained resize region.
/// Actual admission, geometry arithmetic and native effects remain with the existing App/domain/platform owners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowResizeDirection {
    /// The left edge.
    Left,

    /// The right edge.
    Right,

    /// The top edge.
    Top,

    /// The bottom edge.
    Bottom,

    /// The top-left corner.
    TopLeft,

    /// The top-right corner.
    TopRight,

    /// The bottom-left corner.
    BottomLeft,

    /// The bottom-right corner.
    BottomRight,
}

/// A chrome construction, configuration or exact-control binding refusal.
/// It reports the refusing boundary without promising rollback of arbitrary factory effects.
#[derive(Debug)]
pub enum WindowChromeError {
    /// The actual chrome attachment/configuration is not admitted by the current runtime path.
    UnsupportedRuntime,

    /// The actual persistent host or its current concrete mount is unavailable.
    HostUnavailable,

    /// The construction context has already assigned the requested named slot.
    SlotOccupied(WindowChromeSlot),

    /// An ordinary recipe-mount operation was refused.
    Mount(MountError),

    /// Checked access to an original host or control mount was refused.
    Access(WidgetAccessError),

    /// The control is not within a current declared slot root attached directly to this host.
    NotChromeMember,

    /// The Button already has a competing callback, component binding or window-command binding.
    CommandAlreadyBound,
}

impl fmt::Display for WindowChromeError {
    /// Formats wrapped mount/access refusals with their chrome prefix, or the remaining admission category.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mount(error) => write!(f, "chrome recipe mount: {error}"),
            Self::Access(error) => write!(f, "chrome member access: {error}"),
            other => write!(f, "chrome admission: {other:?}"),
        }
    }
}

impl std::error::Error for WindowChromeError {
    /// Borrows the wrapped mount/access error, or returns `None` for direct chrome refusals.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Mount(error) => Some(error),
            Self::Access(error) => Some(error),
            _ => None,
        }
    }
}

impl From<MountError> for WindowChromeError {
    /// Wraps an ordinary mount refusal as `Mount`, without retrying installation.
    fn from(error: MountError) -> Self {
        Self::Mount(error)
    }
}

impl From<WidgetAccessError> for WindowChromeError {
    /// Wraps a checked widget-access refusal as `Access`, without changing the target.
    fn from(error: WidgetAccessError) -> Self {
        Self::Access(error)
    }
}

// This is the current configuration gate, separate from declaration storage and runtime admission.
pub(super) fn configuration_supported(chrome: &WindowChrome, geometry: WindowGeometry) -> bool {
    if chrome.is_custom() { cfg!(target_os = "macos") } else { geometry == WindowGeometry::Native }
}

pub(crate) type ChromeRoots = [Option<WidgetMountToken>; 4];

/// Construction-only access to the actual persistent host's chrome slots.
/// Mounts ordinary recipes and binds their concrete Buttons; the context exposes no
/// Screen, App or native-window mutation capability. Typed outputs keep their ordinary lifetimes.
pub struct WindowChromeContext<'a> {
    tree:     &'a mut WidgetTree,
    host:     NodeId,
    slots:    ChromeRoots,
    actions:  &'a mut SemanticActions,
    bindings: Vec<CommandBinding>,
}

struct CommandBinding {
    control:    WidgetHandle<Button>,
    mount:      WidgetMountToken,
    activation: ActionActivationToken,
    command:    WindowCommand,
}

impl WindowChromeContext<'_> {
    /// Mounts one recipe as the named slot's new direct root and returns its exact output.
    /// An occupied slot is refused before ordinary phase/parent mount admission. Successful
    /// installation records the concrete root identity; it does not create another tree.
    ///
    /// # Errors
    ///
    /// Returns `SlotOccupied` for an assigned slot, otherwise the ordinary mount refusal.
    ///
    /// # Panics
    ///
    /// The recipe must add exactly one direct host child. A different root count or a missing
    /// concrete root after successful installation violates the existing construction invariant.
    pub fn mount<R: Mount>(&mut self, slot: WindowChromeSlot, recipe: R) -> Result<R::Output, WindowChromeError> {
        if self.slots[slot.index()].is_some() {
            return Err(WindowChromeError::SlotOccupied(slot));
        }

        let before = self.tree.children(self.host);
        let output = mount(self.tree, self.host, recipe)?;
        let added: Vec<_> = self.tree.children(self.host).into_iter().filter(|node| !before.contains(node)).collect();

        assert_eq!(added.len(), 1, "INV-424-CHROME-ATTACHMENT: recipe installs one direct root");
        let owner = self.tree.widget_id_for_node(added[0]).expect("mounted chrome slot");
        self.slots[slot.index()] = Some(self.tree.concrete_mount(owner).expect("ordinary chrome mount"));

        Ok(output)
    }

    /// Enrolls the exact ordinary Button in the existing deferred window-command channel.
    /// Checks original-mount access, then membership under a current declared slot root
    /// whose direct parent is this host. Binding invokes no action or native operation.
    ///
    /// # Errors
    ///
    /// Returns checked `Access`, then `NotChromeMember` for an unrelated mount, or
    /// `CommandAlreadyBound` when an existing callback/component/command competes.
    /// The existing App owner still qualifies later activations and their window effect.
    pub fn bind_command(&mut self, control: &WidgetHandle<Button>, command: WindowCommand) -> Result<(), WindowChromeError> {
        let node = self.tree.resolve_widget_for_mutation(control)?;

        // Only current slot roots attached to this actual host can supply membership.
        let belongs = self.slots.iter().flatten().any(|slot| {
            current_node(self.tree, slot).is_some_and(|root| self.tree.parent(root) == Some(self.host) && self.tree.is_descendant_or_same(node, root))
        });

        if !belongs {
            return Err(WindowChromeError::NotChromeMember);
        }

        let activation = self.actions.activation();
        let admitted = self
            .tree
            .update_widget(control, |button, _| button.bind_window_command_activation(activation))?;

        if !admitted {
            return Err(WindowChromeError::CommandAlreadyBound);
        }

        self.bindings.push(CommandBinding {
            control: control.clone(),
            mount: self
                .tree
                .concrete_mount(self.tree.widget_id_for_node(node).expect("checked Button"))
                .expect("checked Button mount"),
            activation,
            command,
        });

        Ok(())
    }
}

pub(crate) fn current_node(tree: &WidgetTree, token: &WidgetMountToken) -> Option<NodeId> {
    (tree.concrete_mount(token.owner()).as_ref() == Some(token))
        .then(|| tree.find_by_id(token.owner()))
        .flatten()
}

/// The App's per-attachment occurrence, exchanged with its existing retained
/// window composition. Command authority never lives in the platform Window.
pub(super) struct MountedWindowChrome {
    app:                 Rc<()>,
    window:              WindowId,
    domain:              InteractionDomainId,
    host:                WidgetMountToken,
    pub(super) geometry: WindowGeometry,
    bindings:            Vec<CommandBinding>,
    pending:             VecDeque<(ActionActivationToken, u64)>,
}

impl AppRoot {
    pub(super) fn mount_window_chrome(
        &mut self,
        tree: &mut WidgetTree,
        chrome: &WindowChrome,
        geometry: WindowGeometry,
        domain: InteractionDomainId,
    ) -> Result<(), WindowChromeError> {
        let WindowChrome::Custom(factory) = chrome else { return Ok(()) };

        if !configuration_supported(chrome, geometry) || self.window_chrome.is_some() {
            return Err(WindowChromeError::UnsupportedRuntime);
        }

        let host = self.root_node;
        let host_handle = tree.widget_handle::<ScreenHost>(host)?;
        let host_mount = tree
            .concrete_mount(tree.widget_id_for_node(host).ok_or(WindowChromeError::HostUnavailable)?)
            .ok_or(WindowChromeError::HostUnavailable)?;

        let mut cx = WindowChromeContext {
            tree,
            host,
            slots: std::array::from_fn(|_| None),
            actions: &mut self.context.semantic_actions,
            bindings: Vec::new(),
        };

        if let Err(error) = factory(&mut cx) {
            for root in cx.slots.iter().flatten().filter_map(|token| current_node(cx.tree, token)).collect::<Vec<_>>() {
                cx.tree.remove_node(root);
            }

            return Err(error);
        }

        let WindowChromeContext { tree, slots, bindings, .. } = cx;
        let candidate_roots: Vec<_> = slots.iter().flatten().filter_map(|root| current_node(tree, root)).collect();

        if let Err(error) = tree.update_widget(&host_handle, |host, effects| {
            host.set_chrome_slots(slots);
            effects.invalidate_layout();
        }) {
            for root in candidate_roots {
                tree.remove_node(root);
            }

            return Err(error.into());
        }

        self.window_chrome = Some(MountedWindowChrome {
            app: self.context.window_views.app_identity().clone(),
            window: self.composition_window,
            domain,
            host: host_mount,
            geometry,
            bindings,
            pending: VecDeque::new(),
        });

        Ok(())
    }

    fn chrome_occurrence_eligible(&self, tree: &WidgetTree, chrome: &MountedWindowChrome, domain: InteractionDomainId, active: Option<WindowId>) -> bool {
        let life = self.context.window_views.lifecycle.borrow();

        // Retain the original attachment identity and current window/overlay admission.
        if !Rc::ptr_eq(&chrome.app, self.context.window_views.app_identity())
            || chrome.window != self.composition_window
            || chrome.domain != domain
            || active != Some(chrome.window)
            || !life.is_window_alive(chrome.window)
            || !life.is_domain_alive(domain)
            || self.context.window_views.closes.contains(&chrome.window)
            || self.context.exit_requested()
            || current_node(tree, &chrome.host) != Some(self.root_node)
            || !self.modals.is_empty()
            || !self.overlay_root.is_empty()
            || super::anchored_popover::routing_body(tree, Some(self.root_node)).is_some()
            || self.context.window_views.has_pending_modal_for(
                chrome.window,
                self.screens.stack.last().map(|entry| &entry.action_lifetime),
                &self.context.nav_queue,
            )
        {
            return false;
        }

        true
    }

    /// Identify only an independent current chrome route. This grants no
    /// activation, gesture or native effect; their existing owners still admit it.
    pub(super) fn independent_chrome_input(
        &self,
        tree: &WidgetTree,
        state: &InteractionDomainState,
        input: &crate::core::event::SessionQualifiedInput,
        active: Option<WindowId>,
    ) -> bool {
        use crate::core::{
            event::{FusedInputEvent, KeyCode, KeyboardAuthorityMode, PhysicalPressState, PointerId, UiInteractionPolicy},
            widget::Widget,
        };

        let Some(chrome) = &self.window_chrome else { return false };

        if input.event().window_id() != chrome.window || !self.chrome_occurrence_eligible(tree, chrome, state.focus_manager.interaction_domain_id(), active) {
            return false;
        }

        if let Some(key) = input.event().key_event() {
            let reserved = match input.event() {
                FusedInputEvent::KeyDown { reservation, .. } | FusedInputEvent::KeyUp { reservation, .. } => reservation.is_some(),
                _ => false,
            };

            // INV-424-WINDOW-COMMAND-OWNER: only the normal bound Button's
            // activation ingress is independent of the Screen's model basis.
            if reserved
                || input.registered_global_shortcut().is_some()
                || matches!(key.key_code, KeyCode::Escape | KeyCode::Tab)
                || state.keyboard_mode != KeyboardAuthorityMode::Navigation
                || state.ui_interaction_policy() == UiInteractionPolicy::PointerDriven
                || crate::core::event_router::EventRouter::physical_keyboard_capture_owner(tree, state).is_some()
            {
                return false;
            }

            let Some(focused) = state.focus_manager.focused_mount(tree) else {
                return false;
            };
            let Some(binding) = chrome.bindings.iter().find(|binding| binding.mount == focused) else {
                return false;
            };
            let Ok(Some(revision)) = tree.read_widget(&binding.control, Button::action_gate_revision) else {
                return false;
            };

            if !self.chrome_command_eligible(tree, chrome, binding, revision, state.focus_manager.interaction_domain_id(), active) {
                return false;
            }

            if key.is_down {
                return self
                    .context
                    .registry
                    .binding_registry
                    .lookup_key(key.key_code, key.physical_key, key.modifiers)
                    .is_some_and(|action| matches!(action, crate::runtime::actions::ActionId::ACTIVATE | crate::runtime::actions::ActionId::ENTER_WIDGET));
            }

            return tree
                .read_widget(&binding.control, |button| {
                    button
                        .discrete_activation_state()
                        .is_some_and(|activation| activation.matches_keyboard_release(&key))
                })
                .unwrap_or(false);
        }

        let position = match input.event() {
            FusedInputEvent::PointerDown { pos, .. }
            | FusedInputEvent::PointerMove { pos, .. }
            | FusedInputEvent::PointerUp { pos, .. }
            | FusedInputEvent::DragStart { origin: pos, .. }
            | FusedInputEvent::DragUpdate { current: pos, .. }
            | FusedInputEvent::DragEnd { current: pos, .. } => *pos,
            _ => return false,
        };

        let Some(host) = tree.node(self.root_node).and_then(|node| node.widget.as_any().downcast_ref::<ScreenHost>()) else {
            return false;
        };

        let member = |owner| {
            tree.find_node_by_widget_id(owner)
                .filter(|node| host.is_chrome_member(tree, self.root_node, *node))
        };

        // INV-424-MULTIWINDOW: a committed geometry route retains its original
        // press, live mount/registry/capture and native sample qualification.
        if let Some(owner) = state.native_geometry.as_ref().filter(|owner| owner.belongs_to_input(input)) {
            return owner.live(tree, &state.gesture_registry, &state.pointer_capture_manager) && owner.qualifies_committed_input(input);
        }

        // INV-424-REGION-EXCLUSIVE: an existing capture or original session
        // precedes any fresh hit. A Screen press crossing chrome stays fenced.
        if let Some(captured) = state.pointer_capture_manager.current_capture(PointerId::MOUSE) {
            return member(captured).is_some_and(|node| chrome_member_available(tree, node, self.root_node));
        }

        let Some((hit, _)) = tree.hit_test_for_routing_in_root(position.x, position.y, Some(self.root_node)) else {
            return false;
        };

        if let Some(press) = input.press.as_ref().filter(|press| press.state.get() == PhysicalPressState::Routed) {
            if !state
                .gesture_registry
                .physical_press(press.pointer)
                .is_some_and(|live| Rc::ptr_eq(&live, press))
                || state.gesture_registry.candidates(press.pointer).is_empty()
                || !state
                    .gesture_registry
                    .candidates(press.pointer)
                    .iter()
                    .all(|candidate| member(candidate.widget_id).is_some())
            {
                return false;
            }

            if tree
                .hit_test_for_routing_in_root(press.position.x, press.position.y, Some(self.root_node))
                .is_none_or(|(original, _)| original.widget_id != hit.widget_id)
            {
                return false;
            }
        }

        member(hit.widget_id).is_some_and(|node| chrome_member_available(tree, node, self.root_node))
    }

    fn chrome_command_eligible(
        &self,
        tree: &WidgetTree,
        chrome: &MountedWindowChrome,
        binding: &CommandBinding,
        revision: u64,
        domain: InteractionDomainId,
        active: Option<WindowId>,
    ) -> bool {
        if !self.chrome_occurrence_eligible(tree, chrome, domain, active) {
            return false;
        }

        let Ok(node) = tree.resolve_widget(&binding.control) else { return false };
        let Some(host) = tree.node(self.root_node).and_then(|n| n.widget.as_any().downcast_ref::<ScreenHost>()) else {
            return false;
        };

        if !host.is_chrome_member(tree, self.root_node, node) || !chrome_member_available(tree, node, self.root_node) {
            return false;
        }

        tree.read_widget(&binding.control, |button| button.is_enabled() && button.action_gate_revision() == Some(revision))
            .unwrap_or(false)
    }

    /// Consume only the existing widget-originated activation with its original
    /// concrete mount and gate revision. Even a refused matching token cannot
    /// fall through to a different application command.
    pub(super) fn queue_chrome_activation(
        &mut self,
        tree: &WidgetTree,
        mount: &WidgetMountToken,
        token: ActionActivationToken,
        revision: u64,
        domain: Option<InteractionDomainId>,
        active: Option<WindowId>,
    ) -> bool {
        let Some(chrome) = self.window_chrome.as_ref() else { return false };
        let Some(binding) = chrome.bindings.iter().find(|binding| binding.activation == token) else {
            return false;
        };

        if &binding.mount == mount && domain.is_some_and(|domain| self.chrome_command_eligible(tree, chrome, binding, revision, domain, active)) {
            self.window_chrome.as_mut().expect("admitted chrome").pending.push_back((token, revision));
        }

        true
    }

    pub(super) fn take_chrome_command(&mut self, tree: &WidgetTree, state: &InteractionDomainState, active: Option<WindowId>) -> Option<WindowCommand> {
        while let Some((token, revision)) = self.window_chrome.as_mut()?.pending.pop_front() {
            let chrome = self.window_chrome.as_ref()?;
            let binding = chrome.bindings.iter().find(|binding| binding.activation == token)?;

            if self.chrome_command_eligible(tree, chrome, binding, revision, state.focus_manager.interaction_domain_id(), active) {
                return Some(binding.command);
            }
        }

        None
    }

    pub(super) fn settle_chrome_commands(
        &mut self,
        tree: &mut WidgetTree,
        router: &mut crate::core::event_router::EventRouter,
        state: &mut InteractionDomainState,
        active: Option<WindowId>,
        window: &winit::window::Window,
    ) {
        while let Some(command) = self.take_chrome_command(tree, state, active) {
            if command == WindowCommand::Close {
                if self.composition_window == WindowId::PRIMARY {
                    self.context.request_exit();
                } else if self.context.window_views.closes.insert(self.composition_window) {
                    self.context.wake_window_work();
                }

                // Close is terminal intent for this cut, including any veto.
                self.window_chrome.as_mut().expect("live chrome").pending.clear();
                break;
            }

            if state.native_geometry.as_ref().is_some_and(|owner| owner.has_unresolved_effect())
                && matches!(command, WindowCommand::Maximize | WindowCommand::Restore | WindowCommand::SetFullscreen(_))
            {
                tracing::warn!(?command, "HAL424 window geometry command refused while an issued effect is unresolved");
                continue;
            }

            if state.native_geometry.as_ref().is_some_and(|owner| owner.has_interaction_intent()) {
                if let Some(owner) = state.native_geometry.as_mut() {
                    owner.cancel(None);
                }

                router.cancel_pointer_session_with_tree(
                    tree,
                    crate::core::event::PointerId::MOUSE,
                    crate::core::event::CancellationReason::SystemCancel,
                    state,
                );
            }

            crate::platform::window::request_chrome_command(window, command);
        }
    }

    pub(super) fn attach_geometry_domain(&self, state: &mut InteractionDomainState) {
        if let Some(chrome) = &self.window_chrome {
            state.native_geometry =
                Some(Box::new(NativeGeometryOwner::new(chrome.app.clone(), chrome.window, chrome.domain, chrome.host.clone(), chrome.geometry)));
        }
    }

    pub(super) fn refresh_geometry_admission(
        &self,
        tree: &mut WidgetTree,
        router: &mut crate::core::event_router::EventRouter,
        state: &mut InteractionDomainState,
        active: Option<WindowId>,
    ) {
        if state.native_geometry.is_none() {
            return;
        }

        let domain = state.focus_manager.interaction_domain_id();
        let admitted = self
            .window_chrome
            .as_ref()
            .is_some_and(|chrome| self.chrome_occurrence_eligible(tree, chrome, domain, active));

        if let Some(owner) = state.native_geometry.as_mut() {
            owner.set_admission(self.context.window_views.app_identity(), self.composition_window, domain, self.root_node, tree, admitted);
            router.retire_invalid_native_geometry(tree, state);
        }
    }

    pub(super) fn settle_managed_geometry(
        &mut self,
        tree: &mut WidgetTree,
        router: &mut crate::core::event_router::EventRouter,
        state: &mut InteractionDomainState,
        active: Option<WindowId>,
        window: &winit::window::Window,
    ) {
        self.refresh_geometry_admission(tree, router, state, active);

        let Some(owner) = state.native_geometry.as_mut() else { return };
        let Some(request) = owner.take_request(tree) else { return };

        assert_eq!(request.window, self.composition_window, "INV-424-MULTIWINDOW");

        let outcome = crate::platform::window::apply_managed_geometry(window, &request);

        // Client metrics are a separate real native observation. Window
        // position alone need not dirty the current output basis.
        self.context
            .window_views
            .observe_native_metrics(self.composition_window, window.inner_size(), window.scale_factor() as f32);

        if !owner.settle(request, outcome) {
            router.cancel_pointer_session_with_tree(tree, crate::core::event::PointerId::MOUSE, crate::core::event::CancellationReason::SystemCancel, state);
        }
    }
}

/// Reuse the ordinary live participation and actual published clipping facts.
/// An admitted activation may have dirtied its own local geometry.
pub(crate) fn chrome_member_available(tree: &WidgetTree, node: NodeId, host: NodeId) -> bool {
    chrome_member_participates(tree, node, host)
        && tree
            .geometry_scale_for(host)
            .and_then(|scale| tree.own_presentation_geometry(node, scale))
            .is_some_and(|geometry| {
                geometry
                    .rect
                    .translate(-geometry.cumulative_scroll.0, -geometry.cumulative_scroll.1)
                    .intersection(&geometry.clip)
                    .and_then(|rect| rect.intersection(&geometry.root_viewport))
                    .is_some_and(|rect| rect.width > 0.0 && rect.height > 0.0)
            })
}

pub(crate) fn chrome_member_participates(tree: &WidgetTree, node: NodeId, host: NodeId) -> bool {
    if !tree.participates_in_frame(node) {
        return false;
    }

    let mut current = Some(node);

    while let Some(id) = current {
        let Some(stored) = tree.node(id) else { return false };

        if tree.is_collapsed_split_child(id)
            || !tree.composite_presentation_visible(id)
            || crate::core::widget_availability::effective(stored.widget.as_ref()).is_some_and(|state| !state.enabled)
        {
            return false;
        }

        if id == host {
            return true;
        }

        current = stored.parent;
    }

    false
}
