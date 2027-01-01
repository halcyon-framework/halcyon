// SPEC-HAL-009: Event Routing Implementation
// SPEC-HAL-024 Stage 6: Uses absolute_paint_rect for all coordinate conversions
// SPEC-HAL-033: Input Fusion integration
//
// ============================================================================
// SPEC-HAL-079 input phases; SPEC-HAL-128 gesture arbitration
// ============================================================================
//
// Canonical fused pointer routes enforce the four input phases, with
// per-domain pointer sessions, soft/hard capture and lifecycle teardown.
// InteractionDomainState owns interaction state; GestureArbiter is stateless.
//
// HAL-128 commit requests are resolved during Routing: one winner captures and
// every other candidate is cancelled. PostProcess handles terminal cleanup.
// HAL-396 uses this same registry and capture lifecycle for a native touch pan.
// ============================================================================

use crate::{
    core::{
        drag_drop::DragSession,
        event::{
            CancellationReason, CaptureMode, CursorIcon, Event, EventPhase, FusedInputEvent, GestureArbiter, GestureAxis, GestureCandidateId, GestureKind,
            InputPipelinePhase, InteractionDomainId, InteractionDomainState, KeyCode, KeyEvent, KeyboardAuthorityMode, Modifiers, PendingTouchTap,
            PhysicalPressState, PointerButton, PointerEvent, PointerEventKind, PointerId, PointerRouteOrigin, PointerType, QualifiedTouchMotion,
            TouchDragMotion, TouchHit, TouchPressIdentity, TouchScrollMotion, TouchScrollSource, TouchTap, WindowId,
        },
        layout::Axis,
        math::{Point, RectF},
        relative_pointer::{
            CursorRestoreOutcome, CursorRestorePolicy, PointerMotionPolicy, RelativePointerAdmissionError, RelativePointerCancellationReason,
            RelativePointerMotionEvent, RelativePointerTerminalOutcome,
        },
        relative_pointer_authority::{RelativePointerAdmissionFacts, RelativePointerHardCaptureFacts},
        widget_tree::{NodeId, WidgetMountToken, WidgetNode, WidgetTree},
    },
    utils::id::TreeWidgetId,
    widgets::scroll_area::ScrollArea,
};
use std::cell::Cell;

#[cfg(any(target_arch = "wasm32", test))]
pub(crate) mod browser_paste;
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) mod browser_text;
#[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
pub(crate) mod host_choice;

/// SPEC-HAL-268: Double-tap Ctrl detection for proximity scroll
#[derive(Debug, Clone, Copy, PartialEq)]
enum CtrlDoubleTapState {
    /// No recent Ctrl activity
    Idle,
    /// First Ctrl released, waiting for second press
    WaitingSecondPress(web_time::Instant),
    /// Double-tap confirmed, Ctrl held
    Active,
}

// ============================================================================
// SPEC-HAL-038 Stage 5: Directional Navigation
// ============================================================================

/// Direction for arrow-key focus navigation and directional focus entry.
///
/// Used internally by the navigation algorithm and surfaced to widgets via
/// `EventContext::focus_entry_direction()` so composite widgets with
/// internal focus targets (RadioGroup, TabBar, etc.) can choose the
/// correct internal entry point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Upward focus movement.
    Up,

    /// Downward focus movement.
    Down,

    /// Leftward focus movement.
    Left,

    /// Rightward focus movement.
    Right,
}

/// A one-shot item reveal, qualified after the active widget borrow ends.
#[derive(Debug, Clone)]
pub(crate) struct TabStripReveal {
    pub(crate) mount: crate::core::widget_tree::WidgetMountToken,
    pub(crate) tab:   crate::widgets::tab_bar::TabId,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct RelativePointerWindowFacts {
    pub window_id:             WindowId,
    pub interaction_domain_id: InteractionDomainId,
    pub focused_window_id:     Option<WindowId>,
    pub client_bounds:         RectF,
}

struct TouchScrollRequest {
    candidate: GestureCandidateId,
    source:    TouchScrollSource,
    delta:     Point,
    sample:    QualifiedTouchMotion,
}

/// HAL328 §20: a stack-local result of the original captured target dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CapturedAppKeyOutcome {
    NotEligible,
    WidgetHandled,
    AppFallback,
}

/// Exact, invocation-local membership. No widget reference survives routing.
pub(crate) struct CapturedAppKeyTarget {
    owner:      crate::core::widget_tree::WidgetMountToken,
    input_root: crate::core::widget_tree::WidgetMountToken,
    root:       NodeId,
    domain:     InteractionDomainId,
    window:     WindowId,
}

impl CapturedAppKeyTarget {
    fn current_owner(tree: &WidgetTree, state: &InteractionDomainState, event: &FusedInputEvent, root: NodeId) -> Option<TreeWidgetId> {
        // Only unreserved KeyDown input can enter captured modifier fallthrough.
        let FusedInputEvent::KeyDown {
            key_code,
            modifiers,
            reservation: None,
            ..
        } = event
        else {
            return None;
        };

        // Ctrl/Alt/Meta commands require Capture and exclude Escape or bare modifier edges.
        if !(modifiers.ctrl || modifiers.alt || modifiers.meta)
            || matches!(key_code, KeyCode::Escape | KeyCode::Control | KeyCode::Shift | KeyCode::Alt | KeyCode::Meta)
            || state.keyboard_mode != KeyboardAuthorityMode::Capture
        {
            return None;
        }

        // The focused owner must be eligible, non-physical and in the visible input branch.
        let owner = state.focus_manager.focused()?;
        let node = tree.find_node_by_widget_id(owner)?;
        let widget = &tree.node(node)?.widget;

        (widget.capture_eligible() && !widget.physical_keyboard_capture() && tree.is_descendant_of_node(owner, root) && tree.focus_branch_visible(node))
            .then_some(owner)
    }

    pub(crate) fn qualify(tree: &WidgetTree, state: &InteractionDomainState, input: &crate::core::event::SessionQualifiedInput, root: NodeId) -> Option<Self> {
        // Registered global shortcuts retain their earlier routing authority.
        if input.registered_global_shortcut().is_some() {
            return None;
        }

        let owner = Self::current_owner(tree, state, input.event(), root)?;

        // Retain concrete owner/root mounts with this event's domain and window.
        Some(Self {
            owner: tree.concrete_mount(owner)?,
            input_root: tree.concrete_mount(tree.node(root)?.id)?,
            root,
            domain: state.focus_manager.interaction_domain_id(),
            window: input.event().window_id(),
        })
    }

    pub(crate) fn is_current(&self, tree: &WidgetTree, state: &InteractionDomainState, event: &FusedInputEvent, root: NodeId) -> bool {
        // Revalidate both concrete mounts and the same domain/window before resolving the owner.
        self.root == root
            && self.domain == state.focus_manager.interaction_domain_id()
            && self.window == event.window_id()
            && self.owner.is_live()
            && self.input_root.is_live()
            && tree.concrete_mount(self.owner.owner()).as_ref() == Some(&self.owner)
            && tree.node(root).and_then(|node| tree.concrete_mount(node.id)).as_ref() == Some(&self.input_root)
            && Self::current_owner(tree, state, event, root) == Some(self.owner.owner())
    }
}

#[derive(Debug, Clone, Copy)]
enum RelativePointerExit {
    Completed,
    Cancelled(RelativePointerCancellationReason),
}

#[derive(Clone, Copy)]
enum CompositeLifecycle {
    Focus,
    Blur,
    CaptureEnter,
    CaptureLeave,
    CaptureLeaveEscape,
}

enum WidgetInput {
    Ordinary,
    ClearRowSelectionOnEscape,
    TouchTap(TouchTap),
    #[cfg(any(target_arch = "wasm32", test))]
    BrowserText(browser_text::BrowserTextAction),
    #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
    HostChoice(crate::model::selection_resolver::OptionId),
}

struct ProjectedKeyboardTarget {
    projection_owner: WidgetMountToken,
    // Absent when the installation owner also receives projected actions.
    recipient:        Option<WidgetMountToken>,
    logical_item_id:  crate::core::input_projection::LogicalItemId,
}

impl ProjectedKeyboardTarget {
    fn from_hit(tree: &WidgetTree, owner: NodeId, hit: &crate::core::input_projection::ProjectedHitResult) -> Option<Self> {
        let logical_item_id = hit.logical_item_id?;
        let owner_id = tree.widget_id_for_node(owner)?;
        let projection_owner = tree.concrete_mount(owner_id)?;

        // Retain a separate recipient mount only when the hit names another container.
        let recipient = if hit.container_id == owner_id { None } else { Some(tree.concrete_mount(hit.container_id)?) };

        Some(Self {
            projection_owner,
            recipient,
            logical_item_id,
        })
    }

    fn recipient(&self) -> &WidgetMountToken {
        self.recipient.as_ref().unwrap_or(&self.projection_owner)
    }

    fn focused_owner_in_scope(&self, tree: &WidgetTree, root: Option<NodeId>, focused: Option<TreeWidgetId>) -> Option<NodeId> {
        // Continuation requires the original recipient to remain the actual focus owner.
        if focused != Some(self.recipient().owner()) {
            return None;
        }

        // Retiring either concrete mount invalidates continuation (SPEC-HAL-131C INV-PROJECTION-KEY-1).
        let participating_node = |mount: &WidgetMountToken| {
            if !mount.is_live() || !tree.owns_mount_tree(mount) {
                return None;
            }

            // Resolve the surviving node within this input root and visible frame.
            tree.find_node_by_widget_id(mount.owner()).filter(|&node| {
                root.is_none_or(|root| tree.is_descendant_or_same(node, root)) && tree.participates_in_frame(node) && tree.focus_branch_visible(node)
            })
        };

        // Qualify the projection owner independently from an optional separate recipient.
        let owner = participating_node(&self.projection_owner)?;
        if let Some(recipient) = &self.recipient {
            participating_node(recipient)?;
        }

        Some(owner)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FocusRequestOrigin {
    Requested,
    PointerHit,
}

/// Routes input through a widget tree using the supplied window's interaction domain.
///
/// The window's `InteractionDomainState` holds focus, capture, gesture sessions,
/// and hover. The router coordinates delivery and uses gesture arbitration to
/// resolve competing gesture candidates. `InputFusion` supplies click counts.
pub struct EventRouter {
    composite_transaction_active:    bool,
    #[cfg(any(target_arch = "wasm32", test))]
    touch_keyboard_activation:       Option<(QualifiedTouchMotion, TreeWidgetId)>,
    #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
    host_choice:                     host_choice::HostChoice,
    /// SPEC-HAL-128 Stage 3: Gesture arbiter for commit decisions (stateless)
    gesture_arbiter:                 GestureArbiter,
    // Sampled frame timestamp in milliseconds for dispatch contexts.
    frame_time_ms:                   u64,
    /// SPEC-HAL-056: Platform clipboard for copy/paste
    clipboard:                       Option<crate::platform::clipboard::Clipboard>,
    // Logical keyboard continuation through the participating mounts (SPEC-HAL-131C G.4).
    projected_keyboard_target:       Option<ProjectedKeyboardTarget>,
    /// Current modifier state (updated from KeyDown/KeyUp events)
    current_modifiers:               Modifiers,
    // Owner queued for the frame loop's focus or caret reveal pass.
    pending_focus_reveal:            Option<TreeWidgetId>,
    pending_tab_strip_reveal:        Option<TabStripReveal>,
    // Frame demand from widget effects and router transitions.
    continuous_frames_requested:     bool,
    // Per-frame cursor request. Hidden ownership and restoration have separate slots.
    requested_cursor:                Option<CursorIcon>,
    /// SPEC-HAL-356: Widget whose active pointer capture owns sticky hidden cursor state.
    cursor_hidden_owner:             Option<TreeWidgetId>,
    /// SPEC-HAL-356: Visibility restoration that must survive a frame-boundary reset.
    cursor_restore_pending:          bool,
    // Current pipeline phase, including temporary Routing for a resolved
    // component action. None also occurs between phases. Relative pointer
    // admission reads this slot in all builds.
    current_phase:                   Cell<Option<InputPipelinePhase>>,
    /// SPEC-HAL-268: Double-tap Ctrl state machine for proximity scroll
    ctrl_double_tap:                 CtrlDoubleTapState,
    /// SPEC-HAL-268: Sticky cursor-hidden state for proximity scroll.
    /// When true, cursor stays hidden across events that don't explicitly request a cursor.
    pub(crate) cursor_hidden_sticky: bool,
    // Set by `request_focus_for_widget_directional` and taken for the `on_focus` context.
    pending_focus_entry_direction:   Option<Direction>,
    relative_window_facts:           Cell<Option<RelativePointerWindowFacts>>,
    geometry_capture_changes:        Vec<(crate::core::widget_tree::GeometryCausalCutoff, TreeWidgetId)>,
}

impl EventRouter {
    /// Creates a router with no active routing phase.
    ///
    /// Frame time starts at zero, with default modifiers and no saved projected
    /// hit or pending reveal. Initialization attempts to open a platform clipboard.
    pub fn new() -> Self {
        Self {
            composite_transaction_active:                                             false,
            #[cfg(any(target_arch = "wasm32", test))]
            touch_keyboard_activation:                                                None,
            #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
            host_choice:                                                              host_choice::HostChoice::default(),
            gesture_arbiter:                                                          GestureArbiter::new(),
            frame_time_ms:                                                            0,
            clipboard:                                                                crate::platform::clipboard::Clipboard::new(),
            projected_keyboard_target:                                               None,
            current_modifiers:                                                        Modifiers::default(),
            pending_focus_reveal:                                                     None,
            pending_tab_strip_reveal:                                                 None,
            // Stage 42G: No continuous frames requested initially
            continuous_frames_requested:                                              false,
            // INV-CURSOR-EPHEMERAL: No cursor requested initially
            requested_cursor:                                                         None,
            // SPEC-HAL-356: No captured drag owns hidden cursor state initially
            cursor_hidden_owner:                                                      None,
            cursor_restore_pending:                                                   false,
            // SPEC-HAL-079: No phase active initially
            current_phase:                                                            Cell::new(None),
            // SPEC-HAL-268: No double-tap activity
            ctrl_double_tap:                                                          CtrlDoubleTapState::Idle,
            // SPEC-HAL-268: Cursor not hidden initially
            cursor_hidden_sticky:                                                     false,
            // SPEC-HAL-326 §12.x INV-F9: No pending directional entry tag
            pending_focus_entry_direction:                                            None,
            relative_window_facts:                                                    Cell::new(None),
            geometry_capture_changes:                                                 Vec::new(),
        }
    }

    pub(crate) fn relative_ingress_gate(domain_state: &InteractionDomainState) -> Option<crate::core::relative_pointer::RelativePointerIngressGate> {
        domain_state
            .relative_pointer_authority
            .as_ref()?
            .active()
            .map(|activation| activation.ingress_gate())
    }

    pub(crate) fn claims_relative_event(event: &FusedInputEvent, domain_state: &InteractionDomainState) -> bool {
        let Some(binding) = domain_state
            .relative_pointer_authority
            .as_ref()
            .and_then(|authority| authority.active())
            .map(|activation| activation.binding())
        else {
            return false;
        };

        match event {
            FusedInputEvent::RelativePointerMotion {
                lease_id,
                window_id,
                pointer_id,
                ..
            } => *lease_id == binding.lease_id() && *window_id == binding.window_id() && *pointer_id == binding.pointer_id(),
            FusedInputEvent::DragEnd { window_id, button, .. } | FusedInputEvent::PointerUp { window_id, button, .. } => {
                *window_id == binding.window_id() && *button == binding.pointer_button()
            }
            _ => false,
        }
    }

    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn route_input_event_with_relative_facts(
        &mut self,
        tree: &mut WidgetTree,
        event: FusedInputEvent,
        root: Option<NodeId>,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
        domain_state: &mut InteractionDomainState,
        binding_registry: &mut crate::runtime::binding_registry::BindingRegistry,
        facts: RelativePointerWindowFacts,
    ) {
        self.relative_window_facts.set(Some(facts));
        self.route_input_event(tree, event, root, text_engine, animation, domain_state, binding_registry);
        self.relative_window_facts.set(None);
    }

    fn terminate_relative_pointer(
        &mut self,
        mut tree: Option<&mut WidgetTree>,
        domain_state: &mut InteractionDomainState,
        exit: RelativePointerExit,
        facts: Option<RelativePointerWindowFacts>,
    ) -> bool {
        let Some(activation) = domain_state.relative_pointer_authority.as_ref().and_then(|authority| authority.active()) else {
            return false;
        };

        let binding = activation.binding();
        let pointer_id = binding.pointer_id();
        let kind = activation.gesture_kind();

        // Restoration requires a permitted exit and the original focused window/anchor basis.
        let may_restore =
            matches!(exit, RelativePointerExit::Completed | RelativePointerExit::Cancelled(RelativePointerCancellationReason::ExplicitSemanticCancel));
        let safe_to_restore = may_restore
            && binding.restore_policy() == CursorRestorePolicy::DownAnchor
            && facts.is_some_and(|current| {
                current.window_id == binding.window_id()
                    && current.interaction_domain_id == binding.interaction_domain_id()
                    && current.focused_window_id == Some(binding.window_id())
                    && binding
                        .down_anchor()
                        .is_some_and(|anchor| anchor.x.is_finite() && anchor.y.is_finite() && current.client_bounds.contains(anchor))
            })
            && domain_state
                .relative_pointer_authority
                .as_ref()
                .is_some_and(|authority| authority.restoration_supported(binding));

        // Terminate the original lease before notifying the widget or releasing capture.
        let Some((_, cleanup)) = domain_state
            .relative_pointer_authority
            .as_mut()
            .and_then(|authority| authority.terminate(binding.lease_id(), safe_to_restore))
        else {
            return false;
        };

        if !cleanup.is_clean() || cleanup.restore() == CursorRestoreOutcome::FailedPlatformOperation {
            tracing::error!(?cleanup, "relative pointer lease cleanup failed");
        }

        let outcome = match exit {
            RelativePointerExit::Completed => RelativePointerTerminalOutcome::Completed { restore: cleanup.restore() },
            RelativePointerExit::Cancelled(reason) => RelativePointerTerminalOutcome::Cancelled {
                reason,
                restore: cleanup.restore(),
            },
        };

        // The widget observes the outcome before its capture/session bookkeeping is cleared.
        if let Some(tree) = tree.as_deref_mut() {
            if let Some(node_id) = tree.find_node_by_widget_id(binding.capture_owner()) {
                let tree_ptr = tree as *mut WidgetTree;
                let clipboard_ptr = self.clipboard_ptr();

                if let Some(node) = tree.node_mut(node_id) {
                    let mut cx = crate::core::widget::EventContext::new(
                        binding.capture_owner(),
                        tree_ptr,
                        self.frame_time_ms,
                        clipboard_ptr,
                        None,
                        None,
                        false,
                        false,
                        domain_state.keyboard_mode,
                    );

                    node.widget.on_relative_pointer_terminal(&mut cx, kind, outcome);
                }
            }
        }

        // Retire cursor, capture and gesture bookkeeping after any terminal notification.
        self.restore_hidden_cursor_for_widget(binding.capture_owner());
        domain_state.pointer_capture_manager.cancel_capture(pointer_id);
        domain_state.pointer_capture.release();
        domain_state.gesture_registry.clear_candidates(pointer_id);

        true
    }

    fn deny_relative_candidate(
        &mut self,
        tree: &mut WidgetTree,
        pointer_id: PointerId,
        winner_widget: TreeWidgetId,
        winner_kind: crate::core::event::GestureKind,
        error: RelativePointerAdmissionError,
        domain_state: &mut InteractionDomainState,
    ) {
        // Offer admission denial to the winner before the session's terminal cleanup.
        if let Some(node_id) = tree.find_node_by_widget_id(winner_widget) {
            let tree_ptr = tree as *mut WidgetTree;
            let clipboard_ptr = self.clipboard_ptr();

            if let Some(node) = tree.node_mut(node_id) {
                let mut cx = crate::core::widget::EventContext::new(
                    winner_widget,
                    tree_ptr,
                    self.frame_time_ms,
                    clipboard_ptr,
                    None,
                    None,
                    false,
                    false,
                    domain_state.keyboard_mode,
                );

                node.widget
                    .on_relative_pointer_terminal(&mut cx, winner_kind, RelativePointerTerminalOutcome::AdmissionDenied(error));
            }
        }

        domain_state.gesture_registry.clear_candidates(pointer_id);
        self.cancel_pointer_session_with_tree(tree, pointer_id, CancellationReason::SystemCancel, domain_state);
    }

    fn notify_gesture_losers(
        &mut self,
        tree: &mut WidgetTree,
        losers: &[(TreeWidgetId, crate::core::event::GestureKind)],
        domain_state: &InteractionDomainState,
        touch_press: Option<TouchPressIdentity>,
    ) {
        let tree_ptr = tree as *mut WidgetTree;
        let clipboard_ptr = self.clipboard_ptr();

        // Retire protection before resolving each surviving loser for cancellation.
        for (loser_widget, loser_kind) in losers {
            tree.geometry_protected_owners.remove(loser_widget);

            if let Some(node_id) = tree.find_node_by_widget_id(*loser_widget) {
                if let Some(node) = tree.node_mut(node_id) {
                    let mut cx = crate::core::widget::EventContext::new(
                        *loser_widget,
                        tree_ptr,
                        self.frame_time_ms,
                        clipboard_ptr,
                        None,
                        None,
                        false,
                        false,
                        domain_state.keyboard_mode,
                    );
                    cx.set_touch_gesture_press(touch_press);
                    node.widget.on_gesture_cancel(&mut cx, *loser_kind);
                }
            }
        }
    }

    pub(crate) fn cancel_active_relative_with_tree(
        &mut self,
        tree: &mut WidgetTree,
        domain_state: &mut InteractionDomainState,
        reason: RelativePointerCancellationReason,
        facts: Option<RelativePointerWindowFacts>,
    ) -> bool {
        self.terminate_relative_pointer(Some(tree), domain_state, RelativePointerExit::Cancelled(reason), facts)
    }

    /// Consume Screen::update semantic intents after destroyed owners have been
    /// processed. A request only affects the currently bound owner and pointer.
    pub(crate) fn drain_relative_pointer_semantic_cancels(
        &mut self,
        tree: &mut WidgetTree,
        domain_state: &mut InteractionDomainState,
        facts: Option<RelativePointerWindowFacts>,
    ) -> bool {
        let mut cancelled = false;

        // Match queued owner/pointer pairs against the currently active binding.
        for (owner, pointer_id) in tree.drain_relative_pointer_semantic_cancels() {
            let matches_active_binding = domain_state
                .relative_pointer_authority
                .as_ref()
                .and_then(|authority| authority.active())
                .is_some_and(|activation| {
                    let binding = activation.binding();
                    binding.capture_owner() == owner && binding.pointer_id() == pointer_id
                });

            if matches_active_binding && tree.find_node_by_widget_id(owner).is_some() {
                cancelled |= self.cancel_active_relative_with_tree(tree, domain_state, RelativePointerCancellationReason::ExplicitSemanticCancel, facts);
            }
        }

        cancelled
    }

    // Callers sequence PreHitTest, HitTest, Routing and PostProcess.
    // Capture, Target and Bubble are propagation phases inside Routing.

    // Debug builds check for nested entry and a matching exit and trace
    // both boundaries. Entry and exit write the phase slot in every build.
    #[inline]
    fn enter_phase(&self, phase: InputPipelinePhase, _pointer_id: PointerId, _event_kind: &str) {
        #[cfg(debug_assertions)]
        {
            let current = self.current_phase.get();
            debug_assert!(current.is_none(), "SPEC-079 VIOLATION: Entering {:?} while already in {:?}", phase, current);
            tracing::trace!(
                target: "input.phase",
                pointer_id = ?_pointer_id,
                event_kind = _event_kind,
                "enter = {:?}",
                phase
            );
        }

        self.current_phase.set(Some(phase));
    }

    #[inline]
    fn exit_phase(&self, _expected: InputPipelinePhase, _pointer_id: PointerId, _event_kind: &str) {
        #[cfg(debug_assertions)]
        {
            let current = self.current_phase.get();
            debug_assert!(current == Some(_expected), "SPEC-079 VIOLATION: Exiting {:?} but current phase is {:?}", _expected, current);
            tracing::trace!(
                target: "input.phase",
                pointer_id = ?_pointer_id,
                event_kind = _event_kind,
                "exit = {:?}",
                _expected
            );
        }

        self.current_phase.set(None);
    }

    // These are debug checks at their call sites. Widget input uses
    // assert_routing_phase.
    #[inline]
    #[allow(dead_code, reason = "Retained input phase assertion at the router authority boundary")]
    fn assert_phase(&self, _expected: InputPipelinePhase) {
        #[cfg(debug_assertions)]
        {
            let current = self.current_phase.get();
            debug_assert!(current == Some(_expected), "SPEC-079 VIOLATION: Expected phase {:?} but current is {:?}", _expected, current);
        }
    }

    #[inline]
    fn assert_routing_phase(&self) {
        #[cfg(debug_assertions)]
        {
            let current = self.current_phase.get();
            debug_assert!(current == Some(InputPipelinePhase::Routing), "SPEC-079 VIOLATION: Operation requires Routing phase but current is {:?}", current);
        }
    }

    #[inline]
    #[allow(dead_code, reason = "Retained input phase assertion at the router authority boundary")]
    fn assert_hittest_phase(&self) {
        #[cfg(debug_assertions)]
        {
            let current = self.current_phase.get();
            debug_assert!(current == Some(InputPipelinePhase::HitTest), "SPEC-079 VIOLATION: Hit-test requires HitTest phase but current is {:?}", current);
        }
    }

    // Close the supplied phase and visit later entry/exit pairs in order so an
    // early return leaves the slot empty. Event work such as hit testing,
    // widget callbacks and capture teardown stays with the caller.
    #[inline]
    fn complete_remaining_phases(&self, current: InputPipelinePhase, pointer_id: PointerId, event_kind: &str) {
        self.exit_phase(current, pointer_id, event_kind);

        match current {
            InputPipelinePhase::PreHitTest => {
                self.enter_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);
                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }
            InputPipelinePhase::HitTest => {
                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);
                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }
            InputPipelinePhase::Routing => {
                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }
            InputPipelinePhase::PostProcess => {
                // The exit above closed the final phase.
            }
        }
    }

    /// Stores an already sampled frame timestamp in milliseconds for subsequent
    /// dispatch contexts.
    ///
    /// The standard frame loop supplies elapsed time since `EngineTicker` started.
    pub fn set_frame_time_ms(&mut self, frame_time_ms: u64) {
        self.frame_time_ms = frame_time_ms;
    }

    pub(crate) fn frame_time_ms(&self) -> u64 {
        self.frame_time_ms
    }

    /// Takes and clears the pending focus reveal owner ID, if present.
    ///
    /// Focus transfers and browser caret handling can queue a reveal. Initial
    /// focus alone stays scroll neutral.
    ///
    /// The frame loop passes the ID to later work, which checks applicability
    /// and decides whether to scroll after layout. Tab-strip reveal has its own
    /// pending request.
    pub fn take_pending_focus_reveal(&mut self) -> Option<TreeWidgetId> {
        self.pending_focus_reveal.take()
    }

    pub(crate) fn take_pending_tab_strip_reveal(&mut self) -> Option<TabStripReveal> {
        self.pending_tab_strip_reveal.take()
    }

    #[cfg(test)]
    pub(crate) fn pending_tab_strip_reveal(&self) -> Option<TabStripReveal> {
        self.pending_tab_strip_reveal.clone()
    }

    /// Reads the continuous-frame demand flag without clearing it.
    ///
    /// Widget effects and router transitions can set it. The frame loop uses
    /// the flag to schedule work even without further input.
    pub fn continuous_frames_requested(&self) -> bool {
        self.continuous_frames_requested
    }

    /// Clears the continuous-frame demand flag.
    ///
    /// The frame loop calls this before collecting renewed demand.
    pub fn reset_continuous_frames_request(&mut self) {
        self.continuous_frames_requested = false;
    }

    /// Sets frame demand so a mode transition reaches the next admitted paint.
    ///
    /// The frame loop schedules that work even when lifecycle callbacks leave
    /// no frame request. The caller owns the mode change.
    pub fn request_continuous_frames_after_mode_transition(&mut self) {
        self.continuous_frames_requested = true;
    }

    /// Takes the pending cursor request for the frame loop.
    ///
    /// Pending restoration returns `Some(CursorIcon::Default)` and clears
    /// both restoration and the ordinary request. Otherwise this drains the
    /// ordinary slot, which may be empty. A later admitted request can supersede
    /// pending restoration.
    ///
    /// The router admits `CursorIcon::Hidden` only from the mouse capture
    /// owner. A hidden owner can suppress visible requests from other widgets.
    /// The frame loop handles platform application under the cursor and relative
    /// pointer rules.
    pub fn take_requested_cursor(&mut self) -> Option<CursorIcon> {
        if self.cursor_restore_pending {
            self.cursor_restore_pending = false;
            self.requested_cursor = None;
            Some(CursorIcon::Default)
        } else {
            self.requested_cursor.take()
        }
    }

    /// Clears the per-frame cursor request slot.
    ///
    /// Hidden ownership and pending restoration survive this reset.
    pub fn reset_cursor_request(&mut self) {
        self.requested_cursor = None;
    }

    fn record_cursor_request(&mut self, widget_id: TreeWidgetId, cursor: CursorIcon, domain_state: &InteractionDomainState) {
        if cursor == CursorIcon::Hidden {
            if domain_state.pointer_capture_manager.is_captured_by(PointerId::MOUSE, widget_id) {
                self.cursor_hidden_owner = Some(widget_id);
                self.cursor_restore_pending = false;
                self.requested_cursor = Some(CursorIcon::Hidden);
            }
            return;
        }

        if self.cursor_hidden_owner.is_some_and(|owner| owner != widget_id) {
            return;
        }

        self.cursor_hidden_owner = None;
        self.cursor_restore_pending = false;
        self.requested_cursor = Some(cursor);
    }

    fn restore_hidden_cursor_for_widget(&mut self, widget_id: TreeWidgetId) {
        if self.cursor_hidden_owner == Some(widget_id) {
            self.cursor_hidden_owner = None;
            self.cursor_restore_pending = true;
            self.requested_cursor = Some(CursorIcon::Default);
        }
    }

    fn restore_hidden_cursor_for_capture(&mut self, pointer_id: PointerId, domain_state: &InteractionDomainState) {
        if pointer_id != PointerId::MOUSE {
            return;
        }
        if let Some(widget_id) = domain_state.pointer_capture_manager.current_capture(pointer_id) {
            self.restore_hidden_cursor_for_widget(widget_id);
        }
    }

    fn process_lifecycle_requests(&mut self, widget_id: TreeWidgetId, cx: &crate::core::widget::EventContext<'_>, domain_state: &mut InteractionDomainState) {
        // Settle the lifecycle owner's mouse-capture release.
        if cx.is_release_requested() {
            domain_state.pointer_capture_manager.release_capture(PointerId::MOUSE, widget_id);
            if domain_state.pointer_capture.captured_widget == Some(widget_id) {
                domain_state.pointer_capture.release();
            }
            self.restore_hidden_cursor_for_widget(widget_id);
        }

        // Propagate this lifecycle callback's repaint request.
        if cx.continuous_frames_requested() {
            self.continuous_frames_requested = true;
        }

        // Publish the lifecycle callback's cursor request.
        if let Some(cursor) = cx.cursor_requested() {
            self.record_cursor_request(widget_id, cursor, domain_state);
        }
    }

    /// SPEC-HAL-268: Whether Ctrl was double-tapped and is held (proximity scroll trigger)
    fn is_ctrl_double_tap_active(&self) -> bool {
        matches!(self.ctrl_double_tap, CtrlDoubleTapState::Active)
    }

    /// SPEC-HAL-056: Get clipboard pointer for EventContext
    fn clipboard_ptr(&mut self) -> *mut crate::platform::clipboard::Clipboard {
        self.clipboard.as_mut().map(|c| c as *mut _).unwrap_or(std::ptr::null_mut())
    }

    // Legacy pointer and key wrappers share the widget dispatch phase guard.

    /// Routes a legacy pointer event using the domain's mouse capture and session slot.
    ///
    /// `Down` starts a session and uses existing capture or a hit test.
    /// A hit selects a target for dispatch. Capture is decided separately.
    /// Without capture, `Move` can update hover and `Up` skips widget delivery.
    /// Any captured `Up` delivery precedes final gesture resolution and teardown.
    ///
    /// `Scroll` bypasses capture routing and returns before that final handling.
    /// Active touch scrolling can suppress it. This entry supplies no animation.
    ///
    /// # Panics
    ///
    /// This entry dispatches in the current phase. In debug builds, reaching
    /// widget dispatch outside `Routing` panics. The wrapper supplies no text
    /// engine, so a callback calling `EventContext::text_engine()` panics.
    ///
    /// A `Down` that reaches geometry-dependent absolute drag registration
    /// panics if the session lacks the original physical press. See
    /// [`Self::route_input_event`] for the shared registration checks.
    #[deprecated(since = "0.1.3", note = "Use route_input_event with FusedInputEvent instead")]
    pub fn route_pointer_event(&mut self, tree: &mut WidgetTree, event: PointerEvent, domain_state: &mut InteractionDomainState) {
        self.validate_capture_target(tree, PointerId::MOUSE, domain_state);

        // SPEC-HAL-128 Stage 3.H: Track if this is an Up event for session teardown
        let is_up = matches!(event.kind, PointerEventKind::Up);

        match event.kind {
            // Scroll events: never capture, always hit-test
            // Scroll doesn't participate in gesture system - return early
            PointerEventKind::Scroll { .. } => {
                self.route_scroll_event(tree, event, domain_state);
                return;
            }

            // Down event: hit-test to find target, capture will be set by widget
            // SPEC-HAL-038 Stage 8: If capture is active, route Down to captured widget
            // SPEC-HAL-128: Use PointerCaptureManager for capture state
            // SPEC-HAL-128 Stage 2.1: Begin gesture session before widget handles Down
            // SPEC-HAL-128 Stage 7: Pass pointer_type for semantic binding
            // Stage 45B: DragStart routes to captured widget for resize activation
            PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick | PointerEventKind::DragStart => {
                // SPEC-HAL-128 Stage 2.1: Begin session ONLY on physical PointerDown
                // DoubleClick/TripleClick/DragStart are semantic derivatives, not lifecycle boundaries
                // SPEC-HAL-128 Stage 7 INV-S7-P1: pointer_type is explicit and required
                if matches!(event.kind, PointerEventKind::Down) {
                    domain_state.gesture_registry.begin_session(PointerId::MOUSE, event.pointer_type);
                }

                if let Some(captured_id) = domain_state.pointer_capture_manager.current_capture(PointerId::MOUSE) {
                    // SPEC-HAL-038 Stage 8: During capture, route Down to captured widget
                    // This prevents other widgets from stealing capture or receiving input
                    // Compute local_pos relative to captured widget
                    // SPEC-HAL-141: Use getter for private geometry field
                    let mut local_event = event.clone();
                    if let Some(node_id) = tree.find_node_by_widget_id(captured_id) {
                        let scroll_offset = tree.cumulative_scroll_offset(node_id);
                        if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                            local_event.local_pos = (event.global_pos.0 + scroll_offset.0 - abs_rect.x, event.global_pos.1 + scroll_offset.1 - abs_rect.y);
                        }
                    }

                    // Deprecated method: pass None for text_engine_ptr
                    self.route_to_widget(tree, captured_id, &Event::Pointer(local_event), None, domain_state, None);
                } else {
                    // No capture: normal hit-test routing
                    let (global_x, global_y) = event.global_pos;
                    let hit = tree.hit_test_for_routing(global_x, global_y);
                    if matches!(event.kind, PointerEventKind::Down) && event.pointer_type != PointerType::Touch && event.button == Some(PointerButton::Primary)
                    {
                        tree.dismiss_nonmodal_popup_for_press(Point::new(global_x, global_y), hit.as_ref().map(|(hit, _)| hit.widget_id));
                    }
                    if let Some((hit_result, route_origin)) = hit {
                        let target_id = hit_result.widget_id;

                        // SPEC-HAL-087 Stage 2: Verify hit-test returned a resolvable ID
                        #[cfg(debug_assertions)]
                        debug_assert!(tree.verify_tree_widget_id(target_id), "SPEC-HAL-087: hit_test returned invalid TreeWidgetId({})", target_id.0);

                        // SPEC-HAL-038 Stage 7: PointerDown implicitly sets hover to clicked widget
                        // SPEC-HAL-021 Stage 4: No animation for click-driven hover (click != hover)
                        self.update_hover(tree, Some(target_id), None, domain_state);

                        // Build event path and dispatch through phases
                        let event_path = self.build_event_path(tree, target_id);

                        // SPEC-HAL-128 Stage 8: Register candidates from widget declarations
                        // INV-GS2: Widgets declare, system decides
                        // INV-GS3: Registration is the only widget action
                        if matches!(event.kind, PointerEventKind::Down) {
                            self.register_candidates_from_declarations(tree, &event_path, PointerId::MOUSE, domain_state, false);
                        }

                        // Deprecated method: pass None for text_engine_ptr
                        self.dispatch_pointer_event(tree, &event_path, event.clone(), route_origin, None, domain_state, None);
                    }
                }
            }

            // Move/Up events: if captured, route ONLY to captured widget
            // SPEC-HAL-128: Use PointerCaptureManager for capture state
            // SPEC-HAL-128 Stage 5 INV-PC-UP: PointerUp is delivered BEFORE teardown
            // SPEC-HAL-128 Stage 5 INV-PC6: Guaranteed delivery to captured widget
            PointerEventKind::Move | PointerEventKind::Up => {
                if let Some(captured_id) = domain_state.pointer_capture_manager.current_capture(PointerId::MOUSE) {
                    // SPEC-HAL-128 Stage 5 INV-PC6: Verify captured widget still exists
                    // If destroyed, cancel session and skip delivery
                    if tree.find_node_by_widget_id(captured_id).is_none() {
                        tracing::warn!("SPEC-HAL-128 Stage 5: Captured widget {:?} destroyed, cancelling session", captured_id.0);
                        self.cancel_pointer_session(PointerId::MOUSE, CancellationReason::WidgetDestroyed, domain_state);
                        // This cancelled event skips the hit-test branch.
                    } else {
                        // Exclusive capture: route directly to captured widget, no hit-testing
                        // Compute local_pos relative to captured widget
                        // SPEC-HAL-086 Stage 7: Account for scroll offset when computing local_pos
                        // SPEC-HAL-141: Use getter for private geometry field
                        let mut local_event = event.clone();
                        if let Some(node_id) = tree.find_node_by_widget_id(captured_id) {
                            // Get cumulative scroll offset from all ancestor scroll containers
                            let scroll_offset = tree.cumulative_scroll_offset(node_id);

                            if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                                // Transform global_pos to content coordinates, then compute local
                                // global_pos is screen coords, abs_rect is unscrolled content coords
                                // content_pos = global_pos + scroll_offset
                                // local_pos = content_pos - abs_rect
                                local_event.local_pos = (event.global_pos.0 + scroll_offset.0 - abs_rect.x, event.global_pos.1 + scroll_offset.1 - abs_rect.y);
                            }
                        }

                        // Dispatch to captured widget
                        // INV-PC6: Guaranteed delivery to captured widget (even outside window)
                        // INV-PC-UP: PointerUp delivered here, BEFORE teardown at end of function
                        // Deprecated method: pass None for text_engine_ptr
                        self.route_to_widget(tree, captured_id, &Event::Pointer(local_event), None, domain_state, None);
                    }
                } else {
                    // No capture: hit-test for Move (hover tracking), drop Up events
                    // SPEC-HAL-021 Stage 4: This deprecated path passes None for animation.
                    // Proper animation injection happens in route_input_event for PointerMove.
                    if matches!(event.kind, PointerEventKind::Move) {
                        let (global_x, global_y) = event.global_pos;
                        if let Some((hit_result, route_origin)) = tree.hit_test_for_routing(global_x, global_y) {
                            let target_id = hit_result.widget_id;

                            // SPEC-HAL-038 Stage 7: Update hover state with lifecycle calls
                            // SPEC-HAL-021 Stage 4: No animation in deprecated path
                            self.update_hover(tree, Some(target_id), None, domain_state);

                            // Dispatch hover event
                            let event_path = self.build_event_path(tree, target_id);
                            // Deprecated method: pass None for text_engine_ptr
                            self.dispatch_pointer_event(tree, &event_path, event.clone(), route_origin, None, domain_state, None);
                        } else {
                            // SPEC-HAL-038 Stage 7: Pointer moved outside all widgets, clear hover
                            // SPEC-HAL-021 Stage 4: No animation in deprecated path
                            self.update_hover(tree, None, None, domain_state);
                        }
                    }
                    // PointerUp without capture: drop (no widget to receive it)
                }
            }
        }

        // SPEC-HAL-128 Stage 3.H: Single resolution point - resolve all pending gesture commits
        // after full dispatch (all phases, all widgets). This is the ONLY place resolution occurs.
        // SPEC-HAL-128 Stage 8: Pass tree for commit/cancel callbacks
        self.resolve_gesture_commits_for_pointer(tree, PointerId::MOUSE, domain_state);

        // SPEC-HAL-128 Stage 3.H: Session teardown on PointerUp - AFTER resolution
        // SPEC-HAL-128 Stage 5 INV-LIFE-ORDER: Teardown order is:
        //   1. Deliver PointerUp (if captured) - done above in dispatch
        //   2. Resolve commit (if applicable) - done above in resolve_gesture_commits
        //   3. Release capture - done below
        //   4. Clear gesture session - done below
        //   5. Destroy widget (if applicable) - not handled here, caller responsibility
        // INV-PC3: Capture ends on pointer up
        // INV-PC-UP: PointerUp was delivered BEFORE we reach this point
        // INV-GA-TEARDOWN: pending_commits cleared with session (no stale state survives)
        if is_up {
            tracing::info!("SPEC-HAL-128: Session teardown after PointerUp (INV-LIFE-ORDER steps 3-4)");
            self.restore_hidden_cursor_for_capture(PointerId::MOUSE, domain_state);
            domain_state.pointer_capture_manager.cancel_capture(PointerId::MOUSE);
            domain_state.pointer_capture.release();
            domain_state.gesture_registry.clear_candidates(PointerId::MOUSE);
        }
    }

    // An active touch-scroll source suppresses this legacy scroll path.
    fn route_scroll_event(&mut self, tree: &mut WidgetTree, event: PointerEvent, domain_state: &mut InteractionDomainState) {
        if domain_state.touch_scroll_source().is_some() {
            return;
        }
        let (global_x, global_y) = event.global_pos;
        if let Some((hit_result, route_origin)) = tree.hit_test_for_routing(global_x, global_y) {
            let target_id = hit_result.widget_id;

            // SPEC-HAL-087 Stage 2: Verify hit-test returned a resolvable ID
            #[cfg(debug_assertions)]
            debug_assert!(tree.verify_tree_widget_id(target_id), "SPEC-HAL-087: scroll hit_test returned invalid TreeWidgetId({})", target_id.0);

            let event_path = self.build_event_path(tree, target_id);
            // Deprecated method: pass None for text_engine_ptr
            self.dispatch_pointer_event(tree, &event_path, event, route_origin, None, domain_state, None);
        }
    }

    /// Offers a legacy key event at `Target` to the focused widget, if any.
    ///
    /// Forwards the optional animation context. Binding lookup and general
    /// keyboard policy are outside this entry point.
    ///
    /// # Panics
    ///
    /// This entry dispatches in the current phase. In debug builds, reaching
    /// widget dispatch outside `Routing` panics. The wrapper supplies no text
    /// engine, so a callback calling `EventContext::text_engine()` panics.
    #[deprecated(since = "0.1.3", note = "Use route_input_event with FusedInputEvent instead")]
    pub fn route_key_event(
        &mut self,
        tree: &mut WidgetTree,
        event: KeyEvent,
        domain_state: &mut InteractionDomainState,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
    ) {
        self.route_focused_key_event(tree, event, domain_state, animation);
    }

    fn route_focused_key_event(
        &mut self,
        tree: &mut WidgetTree,
        event: KeyEvent,
        domain_state: &mut InteractionDomainState,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
    ) {
        self.retire_hidden_focus(tree, domain_state, None);
        if let Some(focused_id) = domain_state.focus_manager.focused() {
            self.route_to_widget(tree, focused_id, &Event::Key(event), None, domain_state, animation);
        }
    }

    fn clear_focused_read_only_selection_on_outside_down(
        &mut self,
        tree: &mut WidgetTree,
        hit_target: Option<TreeWidgetId>,
        domain_state: &InteractionDomainState,
    ) {
        let Some(focused_id) = domain_state.focus_manager.focused() else {
            return;
        };
        let Some(focused_node_id) = tree.find_node_by_widget_id(focused_id) else {
            return;
        };

        let inside_focused = hit_target.map(|target| tree.is_descendant_of_node(target, focused_node_id)).unwrap_or(false);
        if inside_focused {
            return;
        }

        if let Some(node) = tree.node_mut(focused_node_id) {
            if node.widget.clear_read_only_text_selection_on_outside_down() {
                self.continuous_frames_requested = true;
            }
        }
    }

    // Follow parents and reverse into root-to-target order. A missing target
    // leaves the path empty.
    fn build_event_path(&self, tree: &WidgetTree, target_id: TreeWidgetId) -> Vec<TreeWidgetId> {
        let mut path = Vec::new();

        if let Some(target_node_id) = tree.find_node_by_widget_id(target_id) {
            let mut current = Some(target_node_id);
            while let Some(node_id) = current {
                if let Some(node) = tree.node(node_id) {
                    path.push(node.id);
                    current = node.parent;
                } else {
                    break;
                }
            }
        }

        path.reverse();
        path
    }

    // Recompute local_pos from global_pos for each receiver with a paint rect.
    // Keep the supplied local position when the receiving geometry is missing.
    fn dispatch_pointer_event<'te>(
        &mut self,
        tree: &mut WidgetTree,
        event_path: &[TreeWidgetId],
        event: PointerEvent,
        route_origin: PointerRouteOrigin,
        text_engine_ptr: Option<*mut (dyn crate::core::text_engine::TextEngine + 'te)>,
        domain_state: &mut InteractionDomainState,
        mut animation: Option<crate::core::animation::AnimationContext<'_>>,
    ) {
        if event_path.is_empty() {
            return;
        }

        // Select the first willing widget from target to root. Its one Target
        // attempt ends the search even if the scroll is unhandled.
        if matches!(event.kind, PointerEventKind::Scroll { .. }) {
            for i in (0..event_path.len()).rev() {
                let widget_id = event_path[i];

                if let Some(node_id) = tree.find_node_by_widget_id(widget_id) {
                    let wants_scroll = if let Some(node) = tree.node(node_id) { node.widget.wants_scroll() } else { false };

                    if wants_scroll {
                        let mut local_event = event.clone();

                        if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                            let scroll_offset = tree.cumulative_scroll_offset(node_id);
                            local_event.local_pos = (event.global_pos.0 + scroll_offset.0 - abs_rect.x, event.global_pos.1 + scroll_offset.1 - abs_rect.y);
                        }

                        self.dispatch_to_widget_with_pointer_origin(
                            tree,
                            widget_id,
                            &Event::Pointer(local_event),
                            EventPhase::Target,
                            route_origin,
                            text_engine_ptr,
                            domain_state,
                            animation.take(),
                        );
                        return;
                    }
                }
            }
            return;
        }

        let target_idx = event_path.len() - 1;

        // SPEC-HAL-157 INV-PDOWN-COORD-1 keeps Capture coordinates visual-local.
        // The Capture phase visits root through the target's parent. It is
        // separate from persistent pointer capture. Subtract the receiver's
        // paint origin from global_pos without applying ancestor scroll.
        for i in 0..target_idx {
            let widget_id = event_path[i];
            let mut local_event = event.clone();

            if let Some(node_id) = tree.find_node_by_widget_id(widget_id) {
                if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                    local_event.local_pos = (event.global_pos.0 - abs_rect.x, event.global_pos.1 - abs_rect.y);
                }
            }

            if self.dispatch_to_widget_with_pointer_origin(
                tree,
                widget_id,
                &Event::Pointer(local_event),
                EventPhase::Capture,
                route_origin,
                text_engine_ptr,
                domain_state,
                None,
            ) {
                return; // Event consumed
            }
        }

        // SPEC-HAL-157 INV-PDOWN-COORD-2 keeps Target and Bubble coordinates content-local.
        // Target and Bubble add the receiver's cumulative ancestor scroll
        // before subtracting its paint origin.
        let target_id = event_path[target_idx];
        let mut local_event = event.clone();

        if let Some(node_id) = tree.find_node_by_widget_id(target_id) {
            if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                let scroll_offset = tree.cumulative_scroll_offset(node_id);
                local_event.local_pos = (event.global_pos.0 + scroll_offset.0 - abs_rect.x, event.global_pos.1 + scroll_offset.1 - abs_rect.y);
            }
        }

        if self.dispatch_to_widget_with_pointer_origin(
            tree,
            target_id,
            &Event::Pointer(local_event),
            EventPhase::Target,
            route_origin,
            text_engine_ptr,
            domain_state,
            animation.take(),
        ) {
            return; // Event consumed
        }

        // After an unhandled target, Bubble walks back through ancestors
        // until one handles the event.
        if target_idx > 0 {
            for i in (0..target_idx).rev() {
                let widget_id = event_path[i];
                let mut local_event = event.clone();

                if let Some(node_id) = tree.find_node_by_widget_id(widget_id) {
                    if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                        let scroll_offset = tree.cumulative_scroll_offset(node_id);
                        local_event.local_pos = (event.global_pos.0 + scroll_offset.0 - abs_rect.x, event.global_pos.1 + scroll_offset.1 - abs_rect.y);
                    }
                }

                if self.dispatch_to_widget_with_pointer_origin(
                    tree,
                    widget_id,
                    &Event::Pointer(local_event),
                    EventPhase::Bubble,
                    route_origin,
                    text_engine_ptr,
                    domain_state,
                    None,
                ) {
                    return; // Event consumed
                }
            }
        }
    }

    // Let ancestor Capture consume Down before the caller considers projected
    // dispatch.
    fn dispatch_capture_phase_only<'te>(
        &mut self,
        tree: &mut WidgetTree,
        event_path: &[TreeWidgetId],
        event: PointerEvent,
        route_origin: PointerRouteOrigin,
        text_engine_ptr: Option<*mut (dyn crate::core::text_engine::TextEngine + 'te)>,
        domain_state: &mut InteractionDomainState,
    ) -> bool {
        if event_path.is_empty() {
            return false;
        }

        let target_idx = event_path.len() - 1;

        // Visit ancestors only; Capture coordinates omit cumulative ancestor scroll.
        for i in 0..target_idx {
            let widget_id = event_path[i];
            let mut local_event = event.clone();

            if let Some(node_id) = tree.find_node_by_widget_id(widget_id) {
                if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                    local_event.local_pos = (event.global_pos.0 - abs_rect.x, event.global_pos.1 - abs_rect.y);
                }
            }

            if self.dispatch_to_widget_with_pointer_origin(
                tree,
                widget_id,
                &Event::Pointer(local_event),
                EventPhase::Capture,
                route_origin,
                text_engine_ptr,
                domain_state,
                None,
            ) {
                return true; // Event consumed
            }
        }

        false
    }

    // Resume the split path at Target and Bubble. Ancestor Capture belongs
    // to the first pass.
    fn dispatch_target_and_bubble<'te>(
        &mut self,
        tree: &mut WidgetTree,
        event_path: &[TreeWidgetId],
        event: PointerEvent,
        route_origin: PointerRouteOrigin,
        text_engine_ptr: Option<*mut (dyn crate::core::text_engine::TextEngine + 'te)>,
        domain_state: &mut InteractionDomainState,
        mut animation: Option<crate::core::animation::AnimationContext<'_>>,
    ) {
        if event_path.is_empty() {
            return;
        }

        // Use the full path's one-attempt scroll rule here too.
        if matches!(event.kind, PointerEventKind::Scroll { .. }) {
            for i in (0..event_path.len()).rev() {
                let widget_id = event_path[i];

                if let Some(node_id) = tree.find_node_by_widget_id(widget_id) {
                    let wants_scroll = if let Some(node) = tree.node(node_id) { node.widget.wants_scroll() } else { false };

                    if wants_scroll {
                        let mut local_event = event.clone();

                        if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                            let scroll_offset = tree.cumulative_scroll_offset(node_id);
                            local_event.local_pos = (event.global_pos.0 + scroll_offset.0 - abs_rect.x, event.global_pos.1 + scroll_offset.1 - abs_rect.y);
                        }

                        self.dispatch_to_widget_with_pointer_origin(
                            tree,
                            widget_id,
                            &Event::Pointer(local_event),
                            EventPhase::Target,
                            route_origin,
                            text_engine_ptr,
                            domain_state,
                            animation.take(),
                        );
                        return;
                    }
                }
            }
            return;
        }

        // Target and Bubble use content-local coordinates, including cumulative scroll.
        let target_idx = event_path.len() - 1;
        let target_id = event_path[target_idx];
        let mut local_event = event.clone();

        if let Some(node_id) = tree.find_node_by_widget_id(target_id) {
            if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                let scroll_offset = tree.cumulative_scroll_offset(node_id);
                local_event.local_pos = (event.global_pos.0 + scroll_offset.0 - abs_rect.x, event.global_pos.1 + scroll_offset.1 - abs_rect.y);
            }
        }

        if self.dispatch_to_widget_with_pointer_origin(
            tree,
            target_id,
            &Event::Pointer(local_event),
            EventPhase::Target,
            route_origin,
            text_engine_ptr,
            domain_state,
            animation.take(),
        ) {
            return;
        }

        // Only an unhandled Target reaches these ancestor Bubble attempts.
        if target_idx > 0 {
            for i in (0..target_idx).rev() {
                let widget_id = event_path[i];
                let mut local_event = event.clone();

                if let Some(node_id) = tree.find_node_by_widget_id(widget_id) {
                    if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                        let scroll_offset = tree.cumulative_scroll_offset(node_id);
                        local_event.local_pos = (event.global_pos.0 + scroll_offset.0 - abs_rect.x, event.global_pos.1 + scroll_offset.1 - abs_rect.y);
                    }
                }

                if self.dispatch_to_widget_with_pointer_origin(
                    tree,
                    widget_id,
                    &Event::Pointer(local_event),
                    EventPhase::Bubble,
                    route_origin,
                    text_engine_ptr,
                    domain_state,
                    None,
                ) {
                    return;
                }
            }
        }
    }

    // Default the origin to Regular. The origin-aware helper forwards an explicit origin.
    fn dispatch_to_widget<'te>(
        &mut self,
        tree: &mut WidgetTree,
        widget_id: TreeWidgetId,
        event: &Event,
        phase: EventPhase,
        text_engine_ptr: Option<*mut (dyn crate::core::text_engine::TextEngine + 'te)>,
        domain_state: &mut InteractionDomainState,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
    ) -> bool {
        self.dispatch_to_widget_with_pointer_origin(tree, widget_id, event, phase, PointerRouteOrigin::Regular, text_engine_ptr, domain_state, animation)
    }

    fn dispatch_to_widget_with_pointer_origin<'te>(
        &mut self,
        tree: &mut WidgetTree,
        widget_id: TreeWidgetId,
        event: &Event,
        phase: EventPhase,
        route_origin: PointerRouteOrigin,
        text_engine_ptr: Option<*mut (dyn crate::core::text_engine::TextEngine + 'te)>,
        domain_state: &mut InteractionDomainState,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
    ) -> bool {
        self.dispatch_widget_input(tree, widget_id, Some(event), phase, route_origin, text_engine_ptr, domain_state, animation, WidgetInput::Ordinary)
    }

    fn dispatch_widget_input<'te>(
        &mut self,
        tree: &mut WidgetTree,
        widget_id: TreeWidgetId,
        event: Option<&Event>,
        phase: EventPhase,
        route_origin: PointerRouteOrigin,
        text_engine_ptr: Option<*mut (dyn crate::core::text_engine::TextEngine + 'te)>,
        domain_state: &mut InteractionDomainState,
        mut animation: Option<crate::core::animation::AnimationContext<'_>>,
        input: WidgetInput,
    ) -> bool {
        use crate::core::{
            composite_text_edit::{CompositeEditOrigin, CompositeEditOutcome},
            widget::EventContext,
        };

        let row_escape = matches!(&input, WidgetInput::ClearRowSelectionOnEscape);
        let origin = match &input {
            #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
            WidgetInput::HostChoice(_) => CompositeEditOrigin::HostChoice,
            _ => CompositeEditOrigin::CurrentInput,
        };

        self.assert_routing_phase();
        let Some(node_id) = tree.find_node_by_widget_id(widget_id) else {
            return false;
        };

        if !tree.participates_in_frame(node_id) {
            return false;
        }

        // Focus, Window and IME Cancel bypass the resident editor's readiness gate.
        if !matches!(event, Some(Event::Focus(_) | Event::Window(_) | Event::Ime(crate::core::event::ImeEvent::Cancel)))
            && tree.node(node_id).is_some_and(|node| !tree.composite_choice_input_ready(node))
        {
            return false;
        }

        // Scroll delivery can use its own authority independently of pointer capture.
        let pointer_id = match event {
            Some(Event::Pointer(p)) => p.id,
            _ => PointerId::MOUSE,
        };
        let is_scroll = matches!(event, Some(Event::Pointer(p)) if matches!(p.kind, PointerEventKind::Scroll { .. }));
        let has_capture = domain_state.pointer_capture_manager.current_capture(pointer_id) == Some(widget_id)
            || (is_scroll && domain_state.scroll_capture_owner == Some(widget_id));

        // Gather popup and rail hit facts before borrowing the host mutably.
        let combo_popup_hit = if phase == EventPhase::Target && matches!(event, Some(Event::Pointer(_) | Event::Key(_))) {
            tree.combo_popup_input_geometry(widget_id)
        } else {
            None
        };

        let scrollbar_rail_point = if let Some(Event::Pointer(pointer)) = event
            && matches!(pointer.kind, PointerEventKind::Move | PointerEventKind::Up)
            && pointer.pointer_type != PointerType::Touch
            && (phase == EventPhase::Target || (phase == EventPhase::Capture && route_origin == PointerRouteOrigin::Regular))
            && tree
                .node(node_id)
                .and_then(|node| node.widget.as_any().downcast_ref::<ScrollArea>())
                .is_some_and(ScrollArea::auto_hides_scrollbars)
        {
            tree.hit_test_candidate(node_id, Point::new(pointer.global_pos.0, pointer.global_pos.1))
                .map(|hit| Point::new(hit.local_pos.0, hit.local_pos.1))
        } else {
            None
        };

        let tree_ptr = tree as *mut WidgetTree;
        let clipboard = self.clipboard_ptr();

        // End the complete host context and Widget borrow before child lookup.
        let (mut handled, mut request, mut effects) = {
            let Some(node) = tree.node_mut(node_id) else {
                return false;
            };

            // TouchTap has its own callback. This gate applies to ordinary touch pointer input.
            if matches!(&input, WidgetInput::Ordinary)
                && matches!(event, Some(Event::Pointer(p)) if p.pointer_type == PointerType::Touch)
                && !node.widget.accepts_touch_pointer_input()
            {
                return false;
            }

            crate::core::deferred_wiring::assert_sealed_for_phase(node.widget.as_ref(), "event");
            let mut cx = EventContext::new(
                widget_id,
                tree_ptr,
                self.frame_time_ms,
                clipboard,
                text_engine_ptr.map(|p| unsafe { &mut *p }),
                animation.as_mut().map(|a| a.reborrow()),
                has_capture,
                self.is_ctrl_double_tap_active(),
                domain_state.keyboard_mode,
            );

            if let (WidgetInput::Ordinary, Some(Event::Pointer(pointer))) = (&input, event) {
                cx.set_routed_click_count(pointer.kind);
            }
            cx.set_pointer_route_origin(route_origin);
            cx.set_combo_popup_hit(combo_popup_hit);
            cx.set_scrollbar_rail_point(scrollbar_rail_point);

            let handled = match input {
                WidgetInput::Ordinary => node
                    .widget
                    .handle_event(&mut cx, event.expect("ordinary widget dispatch requires an event"), phase),
                WidgetInput::TouchTap(tap) => node.widget.on_touch_tap(&mut cx, tap),
                WidgetInput::ClearRowSelectionOnEscape => node.widget.clear_row_selection_on_escape(&mut cx),
                #[cfg(any(target_arch = "wasm32", test))]
                WidgetInput::BrowserText(action) => browser_text::dispatch_text(node.widget.as_mut(), &mut cx, action),
                #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
                WidgetInput::HostChoice(option) => node
                    .widget
                    .as_any_mut()
                    .downcast_mut::<crate::widgets::combo_box::ComboBox>()
                    .is_some_and(|combo| combo.select_host_option(&mut cx, option)),
            };

            (handled, cx.take_composite_edit(), cx.take_dispatch_effects())
        };

        if request.is_some() {
            // Only ordinary prerequisite host activation precedes child work.
            // Explicit exit and redirect retain precedence.
            if effects.focus_redirect.is_none() && !effects.keyboard_capture_release_requested {
                if effects.focus_requested {
                    self.request_focus_with_text_engine(tree, widget_id, domain_state, text_engine_ptr.map(|p| unsafe { &mut *p }));
                    effects.focus_requested = false;
                }

                let pointer_entry = phase == EventPhase::Target
                    && route_origin != PointerRouteOrigin::Overlay
                    && !has_capture
                    && matches!(event, Some(Event::Pointer(p)) if p.kind == PointerEventKind::Down && p.button == Some(PointerButton::Primary));

                if domain_state.focus_manager.focused() == Some(widget_id)
                    && domain_state.keyboard_mode != KeyboardAuthorityMode::Capture
                    && (effects.keyboard_capture_requested || pointer_entry)
                    && tree.node(node_id).is_some_and(|n| n.widget.capture_eligible())
                {
                    domain_state.keyboard_mode = KeyboardAuthorityMode::Capture;
                    domain_state.focus_manager.restore_navigation_cue(tree.concrete_mount(widget_id));

                    let entry = self.invoke_composite_lifecycle(tree, widget_id, CompositeLifecycle::CaptureEnter, domain_state, text_engine_ptr, false, true);
                    effects.keyboard_capture_requested = false;
                    self.continuous_frames_requested = true;

                    // Combine the Capture-entry request with the input before child work.
                    if let Some(entry) = entry {
                        request = match crate::widgets::composite_edit_host::combine_entry_request(entry, request.take().expect("current composite request")) {
                            Ok(combined) => Some(combined),
                            Err((outcome, current)) => {
                                tracing::error!(?outcome, "invalid composite entry combination");

                                // The host can settle handling for the refused combination.
                                let reply = self.resume_composite_failure(
                                    tree,
                                    widget_id,
                                    current,
                                    outcome,
                                    domain_state,
                                    text_engine_ptr,
                                    &mut animation,
                                    &mut effects,
                                );
                                handled = reply.handled;
                                None
                            }
                        };
                    }
                }
            }

            if let Some(request) = request {
                match tree.composite_editor_id(widget_id) {
                    Ok(id) => {
                        let reply = self.run_composite_request(
                            tree,
                            &id,
                            request,
                            origin,
                            event,
                            route_origin,
                            domain_state,
                            text_engine_ptr,
                            &mut animation,
                            &mut effects,
                        );

                        // Request admission was only provisional. The completed
                        // transaction decides consumption, including whether a
                        // paired native TextInput must be suppressed.
                        handled = reply.handled;
                    }
                    Err(outcome) => {
                        // A refused relation can still resume the host. DeniedConsume
                        // retains its explicit consumption disposition.
                        let reply =
                            self.resume_composite_failure(tree, widget_id, request, outcome, domain_state, text_engine_ptr, &mut animation, &mut effects);
                        handled = reply.handled || outcome == CompositeEditOutcome::DeniedConsume;
                    }
                }
            }
        }

        let settled = self.finish_widget_dispatch(
            tree,
            node_id,
            widget_id,
            event,
            phase,
            route_origin,
            text_engine_ptr,
            domain_state,
            has_capture,
            handled && !row_escape,
            effects,
        );

        // The semantic owner invalidates exactly its changed row presentation.
        // Do not add the ordinary handled-event paint invalidation on the host.
        if row_escape { handled } else { settled }
    }

    pub(crate) fn dispatch_component_action(
        &mut self,
        tree: &mut WidgetTree,
        mount: &crate::core::widget_tree::WidgetMountToken,
        domain: &mut InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        request: &crate::runtime::actions::ActionRequest,
        subject: &crate::runtime::actions::ActionSubject,
    ) -> crate::runtime::actions::ActionOutcome {
        use crate::runtime::actions::{ActionOutcome, ActionRefusal};

        // Resolve the exact mount before checking whether its context participates.
        let owner = mount.owner();
        let Some(node) = tree.find_node_by_widget_id(owner) else {
            return ActionOutcome::Rejected(ActionRefusal::ObsoleteLifetime);
        };

        if tree.concrete_mount(owner).as_ref() != Some(mount) {
            return ActionOutcome::Rejected(ActionRefusal::ObsoleteLifetime);
        }

        if !tree.participates_in_frame(node) {
            return ActionOutcome::Rejected(ActionRefusal::BlockedContext);
        }

        let tree_ptr = tree as *mut WidgetTree;
        let text_ptr = text_engine as *mut dyn crate::core::text_engine::TextEngine;

        // Execute the resolved action in a temporary Routing context.
        let previous = self.current_phase.replace(Some(InputPipelinePhase::Routing));

        let (outcome, effects) = {
            let mut cx = crate::core::widget::EventContext::new(
                owner,
                tree_ptr,
                self.frame_time_ms,
                self.clipboard_ptr(),
                Some(unsafe { &mut *text_ptr }),
                None,
                false,
                false,
                domain.keyboard_mode,
            );

            let outcome = tree.node_mut(node).unwrap().widget.execute_action(&mut cx, request, subject);
            (outcome, cx.take_dispatch_effects())
        };

        // The context has ended. Its effects settle in Routing without an input event.
        self.finish_widget_dispatch(
            tree,
            node,
            owner,
            None,
            EventPhase::Target,
            PointerRouteOrigin::Regular,
            Some(text_ptr),
            domain,
            false,
            matches!(outcome, ActionOutcome::Handled),
            effects,
        );

        self.current_phase.set(previous);
        outcome
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_widget_dispatch<'te>(
        &mut self,
        tree: &mut WidgetTree,
        node_id: NodeId,
        widget_id: TreeWidgetId,
        event: Option<&Event>,
        phase: EventPhase,
        route_origin: PointerRouteOrigin,
        text_engine_ptr: Option<*mut (dyn crate::core::text_engine::TextEngine + 'te)>,
        domain_state: &mut InteractionDomainState,
        has_capture: bool,
        handled: bool,
        effects: crate::core::widget::EventContextEffects,
    ) -> bool {
        let pointer_id = match event {
            Some(Event::Pointer(p)) => p.id,
            _ => PointerId::MOUSE,
        };
        let mut relative_release = None;

        // Process capture/focus requests from widget
        // SPEC-HAL-128: Use new PointerCaptureManager alongside legacy PointerCapture
        // SPEC-HAL-079: Support CaptureMode (Soft vs Hard)
        // SPEC-HAL-128 INV-PC1 enters this capture path only on a widget's explicit request.
        if let Some(button) = effects.capture_requested {
            // INV-079-NO-CAPTURE-OUTSIDE-ROUTING: Capture request MUST be in Routing phase
            #[cfg(debug_assertions)]
            debug_assert!(
                self.current_phase.get() == Some(InputPipelinePhase::Routing),
                "INV-079-NO-CAPTURE-OUTSIDE-ROUTING: capture request outside Routing phase"
            );

            // INV-PC1: Explicit capture request from widget
            let mode = effects.capture_mode;

            // Mirror successful mouse capture. Touch Down qualification uses
            // the stored press and the current concrete mount.
            if let Err(e) = domain_state.pointer_capture_manager.request_capture_with_mode(pointer_id, widget_id, mode) {
                tracing::warn!("SPEC-HAL-128: Capture request denied for {:?}: {:?}", widget_id.0, e);
            } else if pointer_id == PointerId::MOUSE {
                // Keep legacy pointer_capture in sync
                domain_state.pointer_capture.capture(widget_id, button);
            } else if matches!(event, Some(Event::Pointer(p)) if p.pointer_type == PointerType::Touch && p.kind == PointerEventKind::Down)
                && let Some(press) = domain_state.gesture_registry.physical_press(pointer_id)
                && let Some(mount) = tree.concrete_mount(widget_id)
            {
                domain_state.pointer_capture_manager.qualify_touch_capture(press.touch_identity(), mount);
            }
        }

        if effects.release_capture {
            // INV-079-WIDGET-RELEASE-IN-ROUTING: Widget-explicit release in Routing phase
            #[cfg(debug_assertions)]
            debug_assert!(
                self.current_phase.get() == Some(InputPipelinePhase::Routing),
                "INV-079-WIDGET-RELEASE-IN-ROUTING: widget release outside Routing phase"
            );

            // Select the exit for a matching relative binding here. Cleanup
            // follows the remaining dispatch effects.
            let active_relative_binding = domain_state
                .relative_pointer_authority
                .as_ref()
                .and_then(|authority| authority.active())
                .map(|activation| activation.binding())
                .filter(|binding| binding.pointer_id() == pointer_id && binding.capture_owner() == widget_id);

            if let Some(binding) = active_relative_binding {
                relative_release = Some(
                    if matches!(
                        event,
                        Some(Event::Pointer(PointerEvent {
                            kind: PointerEventKind::Up,
                            button: Some(button),
                            ..
                        })) if *button == binding.pointer_button()
                    ) {
                        RelativePointerExit::Completed
                    } else {
                        RelativePointerExit::Cancelled(RelativePointerCancellationReason::ExplicitSemanticCancel)
                    },
                );
            } else {
                // INV-PC3: Explicit release from widget
                domain_state.pointer_capture_manager.release_capture(pointer_id, widget_id);
                if pointer_id == PointerId::MOUSE {
                    domain_state.pointer_capture.release();
                }

                self.restore_hidden_cursor_for_widget(widget_id);
            }
        }

        if let Some(redirect_id) = effects.focus_redirect {
            // Cross-widget focus transfer with proper lifecycle.
            // When focus leaves a live Capture owner, the transfer switches to
            // Navigation and sends CaptureLeave. A separate Blur follows if
            // the old owner is still present.
            self.request_focus_with_text_engine(tree, redirect_id, domain_state, text_engine_ptr.map(|p| unsafe { &mut *p }));

            // Adjust keyboard mode for the target widget.
            // Capture entry needs both eligibility and resident readiness.
            if let Some(target_node) = tree.find_node_by_widget_id(redirect_id) {
                let eligible = tree
                    .node(target_node)
                    .is_some_and(|node| node.widget.capture_eligible() && tree.composite_choice_input_ready(node));

                if eligible {
                    domain_state.keyboard_mode = crate::core::event::KeyboardAuthorityMode::Capture;
                    self.invoke_composite_lifecycle(tree, redirect_id, CompositeLifecycle::CaptureEnter, domain_state, text_engine_ptr, false, false);
                } else {
                    if domain_state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture {
                        domain_state.keyboard_mode = crate::core::event::KeyboardAuthorityMode::Navigation;
                    }
                }
            }
        } else if effects.focus_requested {
            self.request_focus_with_text_engine(tree, widget_id, domain_state, text_engine_ptr.map(|p| unsafe { &mut *p }));
        }

        if effects.keyboard_capture_requested {
            // SPEC-HAL-176 INV-176-MODE-2: A request_keyboard_capture
            // when the domain is ALREADY in Capture is not a
            // transition. Skip on_capture_enter to avoid spurious
            // re-entries that break widgets with embedded sub-widgets
            // (e.g., ComboBox + TextField: TextField's Pointer Down
            // requests capture, and without this guard the parent's
            // on_capture_enter re-fires and may resurrect transient
            // state like a closing popup).
            if domain_state.keyboard_mode != crate::core::event::KeyboardAuthorityMode::Capture {
                // Widget requested direct Capture entry on click.
                // Only honour if the widget is capture_eligible.
                let eligible = tree.node(node_id).map_or(false, |n| n.widget.capture_eligible());

                if eligible {
                    domain_state.keyboard_mode = crate::core::event::KeyboardAuthorityMode::Capture;
                    // Notify widget it entered Capture
                    self.invoke_composite_lifecycle(tree, widget_id, CompositeLifecycle::CaptureEnter, domain_state, text_engine_ptr, false, false);
                    tracing::debug!("SPEC-HAL-176: Capture entered via request_keyboard_capture for widget {:?}", widget_id);
                }
            }
        }

        if effects.keyboard_capture_release_requested {
            if domain_state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture {
                domain_state.keyboard_mode = crate::core::event::KeyboardAuthorityMode::Navigation;
                self.invoke_composite_lifecycle(tree, widget_id, CompositeLifecycle::CaptureLeave, domain_state, text_engine_ptr, false, false);

                // SPEC-HAL-328 §15: request the next admitted repaint
                // for this mode transition.
                self.continuous_frames_requested = true;
            }
        }

        // Pointer edit intent follows target directives so entry cannot
        // preempt a control's toggle or undo an explicit capture release.
        if phase == EventPhase::Target
            && route_origin != PointerRouteOrigin::Overlay
            && !has_capture
            && matches!(event, Some(Event::Pointer(pe)) if pe.kind == PointerEventKind::Down && pe.button == Some(PointerButton::Primary))
            && domain_state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Navigation
            && domain_state.focus_manager.focused() == Some(widget_id)
            && effects.focus_redirect.is_none()
            && !effects.keyboard_capture_release_requested
            && tree.node(node_id).is_some_and(|n| n.widget.capture_eligible())
        {
            self.handle_engine_action(
                tree,
                crate::runtime::actions::ActionId::ENTER_WIDGET,
                None,
                domain_state,
                text_engine_ptr.map(|p| unsafe { &mut *p }).expect("routed pointer entry requires text engine"),
                None,
            );
        }

        // SPEC-HAL-128 Stage 3 Fix: Queue commit requests for later resolution
        // Commit requests are collected during dispatch and resolved once per pointer
        // after all widgets have processed the event (priority-based arbitration).
        if effects.gesture_commit {
            if let Some(candidate) = domain_state.gesture_registry.get_candidate_for_widget(pointer_id, widget_id) {
                let candidate_id = candidate.candidate_id;
                domain_state.gesture_registry.push_commit_request(pointer_id, candidate_id);
            } else {
                if tree
                    .node(node_id)
                    .is_some_and(|node| node.widget.as_any().is::<crate::core::composition::WindowRegion>())
                {
                    tracing::debug!(target: "halcyon::native_geometry", owner = ?widget_id, "retained native region admission unavailable");
                } else {
                    tracing::warn!("SPEC-HAL-128 Stage 3: Commit requested by widget {:?} but no candidate found", widget_id.0);
                }
            }
        }

        // Stage 42G: Check if continuous frames were requested.
        // INV-42G-3: Propagate to event router for app frame scheduling.
        if effects.continuous_frames {
            self.continuous_frames_requested = true;
        }

        // Bind the reveal to the current concrete mount for later qualification.
        if let Some(tab) = effects.tab_strip_reveal {
            if let Some(mount) = tree.concrete_mount(widget_id) {
                self.pending_tab_strip_reveal = Some(TabStripReveal { mount, tab });
            }
        }

        // INV-CURSOR-EPHEMERAL: Propagate cursor request to event router.
        // Check native-region cursor eligibility before recording the request.
        // Hidden requires mouse capture. Its owner can suppress another
        // widget's visible request.
        if let Some(cursor) = effects.cursor {
            let region = tree
                .node(node_id)
                .and_then(|node| node.widget.as_any().downcast_ref::<crate::core::composition::WindowRegion>());

            let cursor = if let Some(region) = region {
                if domain_state
                    .native_geometry
                    .as_ref()
                    .is_some_and(|owner| owner.cursor_allowed(tree, widget_id, region.operation()))
                {
                    cursor
                } else {
                    CursorIcon::NotAllowed
                }
            } else {
                cursor
            };

            self.record_cursor_request(widget_id, cursor, domain_state);
        }

        if handled {
            tree.mark_paint_dirty(node_id);
        }

        // Settle a deferred relative release after the other dispatch effects.
        if let Some(exit) = relative_release {
            self.terminate_relative_pointer(Some(tree), domain_state, exit, self.relative_window_facts.get());
        }

        handled
    }

    #[allow(clippy::too_many_arguments)]
    fn resume_composite_failure<'te>(
        &mut self,
        tree: &mut WidgetTree,
        owner: TreeWidgetId,
        request: crate::core::composite_text_edit::CompositeEditRequest,
        outcome: crate::core::composite_text_edit::CompositeEditOutcome,
        state: &mut InteractionDomainState,
        text_engine: Option<*mut (dyn crate::core::text_engine::TextEngine + 'te)>,
        animation: &mut Option<crate::core::animation::AnimationContext<'_>>,
        effects: &mut crate::core::widget::EventContextEffects,
    ) -> crate::core::composite_text_edit::CompositeEditReply {
        let mut reply = crate::core::composite_text_edit::CompositeEditReply::failure(outcome);
        let tree_ptr = tree as *mut WidgetTree;
        let clipboard = self.clipboard_ptr();

        // A surviving host can settle handling from the failure reply alone.
        // Its terminal step supplies the handled flag on this path.
        if let Some(node) = tree.find_node_by_widget_id(owner).and_then(|node| tree.node_mut(node)) {
            let mut cx = crate::core::widget::EventContext::new(
                owner,
                tree_ptr,
                self.frame_time_ms,
                clipboard,
                text_engine.map(|p| unsafe { &mut *p }),
                animation.as_mut().map(|a| a.reborrow()),
                false,
                false,
                state.keyboard_mode,
            );

            if let crate::widgets::composite_edit_host::CompositeHostStep::Done { handled } =
                crate::widgets::composite_edit_host::resume(node.widget.as_mut(), &mut cx, request.continuation, reply.clone())
            {
                reply.handled = handled;
            }

            effects.merge(cx.take_dispatch_effects());
        }

        reply
    }

    #[allow(clippy::too_many_arguments)]
    fn run_composite_child_scope<'te>(
        &mut self,
        tree: &mut WidgetTree,
        id: &crate::core::composite_text_edit::CompositeEditorId,
        operation: crate::core::composite_text_edit::CompositeEditOperation,
        origin: crate::core::composite_text_edit::CompositeEditOrigin,
        event: Option<&Event>,
        route_origin: PointerRouteOrigin,
        state: &mut InteractionDomainState,
        text_engine: Option<*mut (dyn crate::core::text_engine::TextEngine + 'te)>,
        animation: &mut Option<crate::core::animation::AnimationContext<'_>>,
        effects: &mut crate::core::widget::EventContextEffects,
    ) -> crate::core::composite_text_edit::CompositeEditReply {
        use crate::core::composite_text_edit::{CompositeEditOrigin, CompositeEditOutcome, CompositeEditReply};

        // Qualify the concrete host and child before using the relation.
        if let Err(error) = tree.validate_composite_editor(id) {
            return CompositeEditReply::failure_for(id, error);
        }

        // Current input depends on the real host's keyboard Capture. An
        // explicit release or focus redirect takes precedence.
        let host_capture = state.focus_manager.focused() == Some(id.host()) && state.keyboard_mode == KeyboardAuthorityMode::Capture;
        if origin == CompositeEditOrigin::CurrentInput && (!host_capture || effects.keyboard_capture_release_requested || effects.focus_redirect.is_some()) {
            return CompositeEditReply::failure_for(id, CompositeEditOutcome::DeniedBubble);
        }

        let Some(child) = tree.composite_child(id) else {
            return CompositeEditReply::failure_for(id, CompositeEditOutcome::Retired);
        };

        // Localize the original pointer using the child's paint rect and scroll.
        let position = match event {
            Some(Event::Pointer(pointer)) => tree.get_absolute_paint_rect(child).map(|rect| {
                let scroll = tree.cumulative_scroll_offset(child);
                (pointer.global_pos.0 - rect.x + scroll.0, pointer.global_pos.1 - rect.y + scroll.1)
            }),
            _ => None,
        };

        // Give the child its own context and carry the real host's capture facts.
        let tree_ptr = tree as *mut WidgetTree;
        let pointer = event.and_then(|event| if let Event::Pointer(p) = event { Some(p.id) } else { None });
        let has_pointer_capture = pointer.is_some_and(|p| state.pointer_capture_manager.current_capture(p) == Some(id.host()));
        let mut cx = crate::core::widget::EventContext::new(
            id.child(),
            tree_ptr,
            self.frame_time_ms,
            self.clipboard_ptr(),
            text_engine.map(|p| unsafe { &mut *p }),
            animation.as_mut().map(|a| a.reborrow()),
            has_pointer_capture,
            self.is_ctrl_double_tap_active(),
            state.keyboard_mode,
        );
        cx.set_pointer_route_origin(route_origin);
        cx.set_composite_edit_authority(id, origin, host_capture);
        cx.set_composite_local_position(position);

        let reply = tree.run_composite_child(id, operation, &mut cx, event);

        // The tree applies child invalidation. Merge the child's context
        // directives for settlement with the host's effects.
        effects.merge(cx.take_dispatch_effects());
        debug_assert!(cx.take_composite_edit().is_none(), "a subordinate TextField cannot stage another composite");

        reply
    }

    #[allow(clippy::too_many_arguments)]
    fn run_composite_request<'te>(
        &mut self,
        tree: &mut WidgetTree,
        id: &crate::core::composite_text_edit::CompositeEditorId,
        mut request: crate::core::composite_text_edit::CompositeEditRequest,
        origin: crate::core::composite_text_edit::CompositeEditOrigin,
        event: Option<&Event>,
        route_origin: PointerRouteOrigin,
        state: &mut InteractionDomainState,
        text_engine: Option<*mut (dyn crate::core::text_engine::TextEngine + 'te)>,
        animation: &mut Option<crate::core::animation::AnimationContext<'_>>,
        effects: &mut crate::core::widget::EventContextEffects,
    ) -> crate::core::composite_text_edit::CompositeEditReply {
        use crate::{
            core::composite_text_edit::{CompositeEditOutcome, CompositeEditReply, CompositeEditRequest},
            widgets::composite_edit_host::{self, CompositeHostStep},
        };

        // The guard covers the whole bounded transaction for this relation.
        if self.composite_transaction_active {
            return CompositeEditReply::failure_for(id, CompositeEditOutcome::Reentrant);
        }

        self.composite_transaction_active = true;

        let result = (|| {
            let mut action_emitted = false;
            let mut last_session = None;

            for crossing in 1..=2 {
                let mut reply =
                    self.run_composite_child_scope(tree, id, request.operation, origin, event, route_origin, state, text_engine, animation, effects);

                // A later failure still carries the known session and any host
                // action already emitted in this transaction.
                reply.id = Some(id.clone());
                if reply.session.is_some() {
                    last_session = reply.session;
                } else {
                    reply.session = last_session;
                }

                reply.stage = crossing;
                reply.host_action_already_emitted = action_emitted;

                // The continuation needs the same live relation after child work.
                if let Err(error) = tree.validate_composite_editor(id) {
                    reply.outcome = error;
                    reply.snapshot = None;
                    return reply;
                }

                let Some(host) = tree.find_node_by_widget_id(id.host()) else {
                    reply.outcome = CompositeEditOutcome::Retired;
                    return reply;
                };

                let tree_ptr = tree as *mut WidgetTree;
                let clipboard = self.clipboard_ptr();

                // No child borrow or child context survives this boundary.
                let (step, host_effects, extra_request) = {
                    let Some(node) = tree.node_mut(host) else {
                        let mut failure = CompositeEditReply::failure_for(id, CompositeEditOutcome::Retired);
                        failure.session = last_session;
                        failure.stage = crossing;
                        failure.host_action_already_emitted = action_emitted;
                        return failure;
                    };

                    let mut cx = crate::core::widget::EventContext::new(
                        id.host(),
                        tree_ptr,
                        self.frame_time_ms,
                        clipboard,
                        text_engine.map(|p| unsafe { &mut *p }),
                        animation.as_mut().map(|a| a.reborrow()),
                        false,
                        self.is_ctrl_double_tap_active(),
                        state.keyboard_mode,
                    );
                    cx.set_pointer_route_origin(route_origin);

                    let step = composite_edit_host::resume(node.widget.as_mut(), &mut cx, request.continuation, reply.clone());
                    (step, cx.take_dispatch_effects(), cx.take_composite_edit())
                };

                effects.merge(host_effects);

                // Only the returned continuation can select a follow-up.
                if extra_request.is_some() {
                    reply.outcome = CompositeEditOutcome::Reentrant;
                    return reply;
                }

                // Done combines child and host handling. The first host step may
                // name a final child operation, whose continuation must terminate.
                match step {
                    CompositeHostStep::Done { handled } => {
                        reply.handled |= handled;
                        return reply;
                    }
                    CompositeHostStep::Final { operation, continuation } if crossing == 1 => {
                        action_emitted = composite_edit_host::continuation_has_emitted_action(&continuation);
                        request = CompositeEditRequest { operation, continuation };
                    }
                    CompositeHostStep::Final { .. } => {
                        reply.outcome = CompositeEditOutcome::Reentrant;
                        return reply;
                    }
                }
            }

            unreachable!("the final composite continuation terminates")
        })();

        // The closure's early replies reach this same guard reset.
        self.composite_transaction_active = false;
        result
    }

    pub(crate) fn run_composite_owner_operation(
        &mut self,
        tree: &mut WidgetTree,
        id: &crate::core::composite_text_edit::CompositeEditorId,
        operation: crate::core::composite_text_edit::CompositeEditOperation,
        state: &mut InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        frame_time_ms: u64,
    ) -> crate::core::composite_text_edit::CompositeEditReply {
        use crate::core::composite_text_edit::{CompositeEditOrigin, CompositeEditOutcome, CompositeEditReply};

        if self.composite_transaction_active {
            return CompositeEditReply::failure_for(id, CompositeEditOutcome::Reentrant);
        }

        // A direct property operation uses a single child scope with its own origin.
        self.frame_time_ms = frame_time_ms;
        self.composite_transaction_active = true;
        let mut effects = crate::core::widget::EventContextEffects::empty();

        let reply = self.run_composite_child_scope(
            tree,
            id,
            operation,
            CompositeEditOrigin::OwnerProperty,
            None,
            PointerRouteOrigin::Regular,
            state,
            Some(text_engine as *mut _),
            &mut None,
            &mut effects,
        );

        // Refresh the host's observation only while the relation still qualifies.
        if tree.validate_composite_editor(id).is_ok() {
            if let Some(node) = tree.find_node_by_widget_id(id.host()).and_then(|host| tree.node_mut(host)) {
                crate::widgets::composite_edit_host::observe(node.widget.as_mut(), &reply);
            }
        }

        // Finish the transaction before settling effects that can invoke lifecycle callbacks.
        self.composite_transaction_active = false;
        self.settle_composite_lifecycle_effects(tree, id.host(), effects, state, Some(text_engine as *mut _));

        reply
    }

    pub(crate) fn run_composite_owner_request(
        &mut self,
        tree: &mut WidgetTree,
        id: &crate::core::composite_text_edit::CompositeEditorId,
        request: crate::core::composite_text_edit::CompositeEditRequest,
        state: &mut InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        frame_time_ms: u64,
    ) -> crate::core::composite_text_edit::CompositeEditReply {
        // A property request resumes the host through the bounded continuation.
        self.frame_time_ms = frame_time_ms;
        let mut effects = crate::core::widget::EventContextEffects::empty();

        let reply = self.run_composite_request(
            tree,
            id,
            request,
            crate::core::composite_text_edit::CompositeEditOrigin::OwnerProperty,
            None,
            PointerRouteOrigin::Regular,
            state,
            Some(text_engine as *mut _),
            &mut None,
            &mut effects,
        );

        self.settle_composite_lifecycle_effects(tree, id.host(), effects, state, Some(text_engine as *mut _));
        reply
    }

    fn settle_composite_lifecycle_effects<'te>(
        &mut self,
        tree: &mut WidgetTree,
        owner: TreeWidgetId,
        effects: crate::core::widget::EventContextEffects,
        state: &mut InteractionDomainState,
        text_engine: Option<*mut (dyn crate::core::text_engine::TextEngine + 'te)>,
    ) {
        // Cancel only a live descendant that still owns capture for this pointer.
        if let Some((pointer, capture_owner)) = effects.retire_descendant_pointer_capture {
            let authenticated = owner != capture_owner
                && tree
                    .find_node_by_widget_id(owner)
                    .zip(tree.find_node_by_widget_id(capture_owner))
                    .is_some_and(|(parent, child)| tree.is_ancestor_of(parent, child))
                && state.pointer_capture_manager.current_capture(pointer) == Some(capture_owner);

            if authenticated {
                self.cancel_pointer_session_with_tree(tree, pointer, CancellationReason::SystemCancel, state);
            }
        }

        // An ordinary mouse release belongs to the requesting owner.
        if effects.release_capture {
            state.pointer_capture_manager.release_capture(PointerId::MOUSE, owner);
            if state.pointer_capture.captured_widget == Some(owner) {
                state.pointer_capture.release();
            }
            self.restore_hidden_cursor_for_widget(owner);
        }

        // Carry frame and cursor directives into the normal router flow.
        if effects.continuous_frames {
            self.continuous_frames_requested = true;
        }

        if let Some(cursor) = effects.cursor {
            self.record_cursor_request(owner, cursor, state);
        }

        // Notify the still-focused keyboard Capture owner in Navigation.
        if effects.keyboard_capture_release_requested && state.focus_manager.focused() == Some(owner) && state.keyboard_mode == KeyboardAuthorityMode::Capture {
            state.keyboard_mode = KeyboardAuthorityMode::Navigation;
            self.invoke_composite_lifecycle(tree, owner, CompositeLifecycle::CaptureLeave, state, text_engine, false, false);
            self.continuous_frames_requested = true;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn invoke_composite_lifecycle<'te>(
        &mut self,
        tree: &mut WidgetTree,
        owner: TreeWidgetId,
        kind: CompositeLifecycle,
        state: &mut InteractionDomainState,
        text_engine: Option<*mut (dyn crate::core::text_engine::TextEngine + 'te)>,
        availability: bool,
        defer_entry: bool,
    ) -> Option<crate::core::composite_text_edit::CompositeEditRequest> {
        let node_id = tree.find_node_by_widget_id(owner)?;
        let tree_ptr = tree as *mut WidgetTree;
        let clipboard = self.clipboard_ptr();

        // Finish the host callback before opening any child scope. Carry only
        // its owned request and effects forward.
        let (request, mut effects) = {
            let node = tree.node_mut(node_id)?;
            let mut cx = crate::core::widget::EventContext::new(
                owner,
                tree_ptr,
                self.frame_time_ms,
                clipboard,
                text_engine.map(|p| unsafe { &mut *p }),
                None,
                false,
                false,
                state.keyboard_mode,
            );

            if availability {
                cx.set_availability_transition();
            }

            match kind {
                CompositeLifecycle::Focus => {
                    cx.set_focus_entry_direction(self.pending_focus_entry_direction.take());
                    node.widget.on_focus(&mut cx);
                }
                CompositeLifecycle::Blur => node.widget.on_blur(&mut cx),
                CompositeLifecycle::CaptureEnter => node.widget.on_capture_enter(&mut cx),
                CompositeLifecycle::CaptureLeave | CompositeLifecycle::CaptureLeaveEscape => {
                    if matches!(kind, CompositeLifecycle::CaptureLeaveEscape) {
                        cx.set_structural_capture_escape();
                    }
                    node.widget.on_capture_leave(&mut cx);
                }
            }

            (cx.take_composite_edit(), cx.take_dispatch_effects())
        };

        tree.mark_paint_dirty(node_id);

        // Deferred Capture entry settles its effects here. The caller can
        // combine the returned request with the current input.
        if defer_entry {
            self.settle_composite_lifecycle_effects(tree, owner, effects, state, text_engine);
            return request;
        }

        // An eligible request can use its lifecycle origin before effects settle.
        if let Some(request) = request {
            if let Ok(id) = tree.composite_editor_id(owner) {
                self.run_composite_request(
                    tree,
                    &id,
                    request,
                    crate::core::composite_text_edit::CompositeEditOrigin::Lifecycle,
                    None,
                    PointerRouteOrigin::Regular,
                    state,
                    text_engine,
                    &mut None,
                    &mut effects,
                );
            }
        }

        self.settle_composite_lifecycle_effects(tree, owner, effects, state, text_engine);
        None
    }

    // Offer the supplied event directly at Target with its existing coordinates.
    fn route_to_widget<'te>(
        &mut self,
        tree: &mut WidgetTree,
        widget_id: TreeWidgetId,
        event: &Event,
        text_engine_ptr: Option<*mut (dyn crate::core::text_engine::TextEngine + 'te)>,
        domain_state: &mut InteractionDomainState,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
    ) {
        self.dispatch_to_widget(tree, widget_id, event, EventPhase::Target, text_engine_ptr, domain_state, animation);
    }

    fn available_gesture_owner(tree: &WidgetTree, owner: TreeWidgetId) -> Option<&WidgetNode> {
        tree.find_node_by_widget_id(owner)
            .filter(|node| tree.participates_in_frame(*node))
            .and_then(|id| tree.node(id))
            .filter(|node| crate::core::widget_availability::effective(node.widget.as_ref()).is_none_or(|state| state.enabled))
    }

    fn gesture_owner_available(tree: &WidgetTree, owner: TreeWidgetId) -> bool {
        Self::available_gesture_owner(tree, owner).is_some()
    }

    fn touch_tap_at(
        tree: &WidgetTree,
        hit: &crate::core::event::HitTestResult,
        origin: PointerRouteOrigin,
        position: Point,
        root: Option<NodeId>,
    ) -> Option<PendingTouchTap> {
        let owner = hit.widget_id;
        let node_id = tree.find_node_by_widget_id(owner)?;
        let node = tree.node(node_id)?;

        // Qualify scope, availability and composite readiness before asking for a semantic target.
        if root.is_some_and(|root| !tree.is_descendant_of_node(owner, root))
            || !Self::gesture_owner_available(tree, owner)
            || !tree.composite_choice_input_ready(node)
        {
            return None;
        }

        let popup = (origin == PointerRouteOrigin::Overlay)
            .then(|| tree.combo_popup_input_geometry(owner))
            .flatten();

        let target = node.widget.touch_target(TouchHit {
            local_position: Point::new(hit.local_pos.0, hit.local_pos.1),
            size: crate::core::math::Size::new(hit.absolute_bounds.2, hit.absolute_bounds.3),
            position,
            origin,
            popup,
        })?;

        // Keep the current mount and geometry for release-time comparison.
        Some(PendingTouchTap {
            mount: tree.concrete_mount(owner)?,
            target,
            origin,
            rect: tree.get_absolute_paint_rect(node_id)?,
            viewport: tree.get_viewport(node_id),
            scroll: tree.cumulative_scroll_offset(node_id),
            popup_revision: node.widget.touch_target_revision(),
            popup_rows: popup.map(|geometry| geometry.rows),
        })
    }

    fn combo_popup_inert_press_at(tree: &WidgetTree, hit: &crate::core::event::HitTestResult, position: Point) -> bool {
        tree.find_node_by_widget_id(hit.widget_id)
            .and_then(|id| tree.node(id))
            .and_then(|node| node.widget.as_any().downcast_ref::<crate::widgets::ComboBox>())
            .is_some_and(|combo| combo.popup_inert_press_at(tree.combo_popup_input_geometry(hit.widget_id), hit.local_pos, (position.x, position.y)))
    }

    // SPEC-HAL-272 INV-272-POPUP-1 settles the popup without keyboard authority.
    // Only the same live Capture may then leave through SPEC-HAL-328 §3.5.
    // Keep focus and the original press route intact (SPEC-HAL-127 INV-OV11).
    fn dismiss_outside_popup(
        &mut self,
        tree: &mut WidgetTree,
        state: &mut InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        dismiss: impl FnOnce(&mut WidgetTree) -> Option<TreeWidgetId>,
    ) {
        use crate::core::event::KeyboardAuthorityMode;

        let captured = if state.keyboard_mode == KeyboardAuthorityMode::Capture {
            state.focus_manager.focused().and_then(|owner| tree.concrete_mount(owner))
        } else {
            None
        };
        let Some(dismissed) = dismiss(tree) else { return };
        if let Some(mount) = captured
            && mount.owner() == dismissed
            && state.keyboard_mode == KeyboardAuthorityMode::Capture
            && state.focus_manager.is_focused(dismissed)
            && tree.concrete_mount(dismissed).as_ref() == Some(&mount)
        {
            self.handle_engine_action(tree, crate::runtime::actions::ActionId::RELEASE_CAPTURE, None, state, text_engine, None);
        }
    }

    fn touch_dismissal_at(tree: &WidgetTree, position: Point, target: Option<TreeWidgetId>, root: Option<NodeId>) -> Option<PendingTouchTap> {
        let node_id = tree.touch_dismissible_popup_in_root(position, target, root)?;
        let node = tree.node(node_id)?;

        if root.is_some_and(|root| !tree.is_descendant_of_node(node.id, root)) {
            return None;
        }

        // Dismissal is still tied to this popup mount and its current geometry.
        Some(PendingTouchTap {
            mount:          tree.concrete_mount(node.id)?,
            target:         crate::core::event::TouchTarget::DismissPopup,
            origin:         PointerRouteOrigin::Overlay,
            rect:           tree.get_absolute_paint_rect(node_id)?,
            viewport:       tree.get_viewport(node_id),
            scroll:         tree.cumulative_scroll_offset(node_id),
            popup_revision: node.widget.touch_target_revision(),
            popup_rows:     tree.combo_popup_input_geometry(node.id).map(|geometry| geometry.rows),
        })
    }

    fn domain_accepts_touch_scroll(tree: &WidgetTree, state: &InteractionDomainState) -> bool {
        state.touch_scroll_source().is_none()
            && !state.pointer_capture_manager.active_pointers().into_iter().any(|pointer| {
                let Some(owner) = state.pointer_capture_manager.current_capture(pointer) else {
                    return false;
                };
                state.scroll_capture_owner == Some(owner)
                    || state
                        .gesture_registry
                        .committed_candidate(pointer)
                        .is_some_and(|candidate| candidate.kind == GestureKind::Scroll)
                    || tree
                        .find_node_by_widget_id(owner)
                        .and_then(|id| tree.node(id))
                        .and_then(|node| node.widget.scroll_container())
                        .is_some_and(|scroll| scroll.input_mode() == crate::core::scroll_container::ScrollInputMode::Drag)
            })
    }

    fn request_touch_scroll(
        tree: &WidgetTree,
        motion: QualifiedTouchMotion,
        root: Option<NodeId>,
        state: &mut InteractionDomainState,
    ) -> Option<TouchScrollRequest> {
        let pointer = motion.press.pointer;
        // SPEC-HAL-131A INV-SCROLL-INTENT-2 ties a Touch capture request to first-contact motion reaching the drag threshold.
        if !motion.first_contact
            || !(motion.position.distance(motion.origin) >= crate::core::input_fusion::DRAG_DISTANCE_THRESHOLD)
            || state.gesture_registry.is_committed(pointer)
            || !Self::domain_accepts_touch_scroll(tree, state)
        {
            return None;
        }

        // Measure the axis from the original Down using a finite displacement.
        let delta = Point::new(motion.position.x - motion.origin.x, motion.position.y - motion.origin.y);

        if !delta.x.is_finite() || !delta.y.is_finite() {
            return None;
        }

        let axis = if delta.y.abs() >= delta.x.abs() { GestureAxis::Vertical } else { GestureAxis::Horizontal };

        // Search registered mounts in reverse order with this sample's chosen axis.
        let (candidate, _) = state.gesture_registry.touch_scroll_mounts(pointer).iter().rev().find(|(_, mount)| {
            mount.is_live()
                && root.is_none_or(|root| tree.is_descendant_of_node(mount.owner(), root))
                && Self::gesture_owner_available(tree, mount.owner())
                && tree
                    .find_node_by_widget_id(mount.owner())
                    .and_then(|id| tree.node(id))
                    .is_some_and(|node| tree.composite_choice_input_ready(node) && node.widget.touch_scroll_intent(motion, axis))
        })?;
        let candidate = *candidate;
        state.gesture_registry.push_commit_request(pointer, candidate);
        Some(TouchScrollRequest {
            candidate,
            source: TouchScrollSource { press: motion.press, axis },
            delta,
            sample: motion,
        })
    }

    fn request_touch_drag(tree: &WidgetTree, motion: QualifiedTouchMotion, state: &mut InteractionDomainState) {
        if !(motion.position.distance(motion.origin) >= crate::core::input_fusion::DRAG_DISTANCE_THRESHOLD)
            || state.gesture_registry.is_committed(motion.press.pointer)
        {
            return;
        }

        let Some((candidate, mount, axis)) = state.gesture_registry.touch_drag(motion.press) else {
            return;
        };

        let (dx, dy) = (motion.position.x - motion.origin.x, motion.position.y - motion.origin.y);
        let dominant = if dy.abs() >= dx.abs() { GestureAxis::Vertical } else { GestureAxis::Horizontal };

        // Admit the request only for a matching axis and a live, available owner.
        if (*axis == GestureAxis::Any || *axis == dominant) && mount.is_live() && Self::gesture_owner_available(tree, mount.owner()) {
            state.gesture_registry.push_commit_request(motion.press.pointer, *candidate);
        }
    }

    fn route_active_touch_drag(&mut self, tree: &mut WidgetTree, motion: QualifiedTouchMotion, is_release: bool, state: &mut InteractionDomainState) -> bool {
        let pointer = motion.press.pointer;
        let Some((candidate, mount, _)) = state.gesture_registry.touch_drag(motion.press) else {
            return false;
        };

        let owner = mount.owner();

        // Decline unless this press still owns both the committed Drag and its capture.
        if state.gesture_registry.committed_gesture(pointer) != Some(*candidate) || state.pointer_capture_manager.current_capture(pointer) != Some(owner) {
            return false;
        }

        // A stale winning owner takes the session cancellation path.
        if !mount.is_live() || !Self::gesture_owner_available(tree, owner) {
            self.cancel_pointer_session_with_tree(tree, pointer, CancellationReason::SystemCancel, state);
            return true;
        }

        // Once ownership is established, missing geometry still ends this routing attempt.
        let Some(id) = tree.find_by_id(owner) else {
            return true;
        };

        let Some(rect) = tree.get_absolute_paint_rect(id) else {
            return true;
        };

        let (sx, sy) = tree.cumulative_scroll_offset(id);
        let local = Point::new(motion.position.x + sx - rect.x, motion.position.y + sy - rect.y);

        let tree_ptr = tree as *mut WidgetTree;
        let mut cx =
            crate::core::widget::EventContext::new(owner, tree_ptr, self.frame_time_ms, self.clipboard_ptr(), None, None, true, false, state.keyboard_mode);

        // Only a finite local position reaches the widget callback.
        if local.x.is_finite()
            && local.y.is_finite()
            && let Some(node) = tree.node_mut(id)
        {
            node.widget.on_touch_drag_motion(
                &mut cx,
                TouchDragMotion {
                    press: motion.press,
                    local_position: local,
                    is_release,
                },
            );
        }

        // Ownership stays claimed even when no callback was delivered.
        true
    }

    fn route_active_touch_scroll(
        &mut self,
        tree: &mut WidgetTree,
        motion: QualifiedTouchMotion,
        root: Option<NodeId>,
        is_release: bool,
        state: &mut InteractionDomainState,
    ) -> bool {
        let Some(source) = state.touch_scroll_source().filter(|source| source.press == motion.press) else {
            return false;
        };
        let pointer = source.press.pointer;
        // SPEC-HAL-131A INV-SCROLL-INTENT-3 routes this captured touch motion only to its current owner.
        let capture = Self::current_touch_scroll_owner(tree, state, source).filter(|&owner| root.is_none_or(|root| tree.is_descendant_of_node(owner, root)));

        let Some(owner) = capture else {
            self.cancel_pointer_session_with_tree(tree, pointer, CancellationReason::SystemCancel, state);
            return true;
        };

        let tree_ptr = tree as *mut WidgetTree;
        let mut kinetic_requested = false;
        let combo_popup_hit = tree.combo_popup_input_geometry(owner);

        if let Some(node) = tree.find_node_by_widget_id(owner).and_then(|id| tree.node_mut(id)) {
            let mut cx =
                crate::core::widget::EventContext::new(owner, tree_ptr, self.frame_time_ms, self.clipboard_ptr(), None, None, true, false, state.keyboard_mode);
            cx.set_combo_popup_hit(combo_popup_hit);
            cx.set_touch_scroll_motion(TouchScrollMotion {
                press: source.press,
                axis: source.axis,
                delta: Point::new(motion.position.x - motion.previous.x, motion.position.y - motion.previous.y),
                is_release,
                sample: motion,
            });

            node.widget.on_touch_scroll_motion(&mut cx);
            kinetic_requested = cx.kinetic_scroll_requested();
        }

        // Release drops pending intents before admitting requested kinetic continuation.
        if is_release {
            tree.discard_pending_scroll_intents();
            if kinetic_requested && let Some(mount) = tree.concrete_mount(owner) {
                state.admit_kinetic_scroll(source, mount);
            }
        }

        true
    }

    fn current_touch_scroll_owner(tree: &WidgetTree, state: &InteractionDomainState, source: TouchScrollSource) -> Option<TreeWidgetId> {
        let owner = state.scroll_capture_owner?;
        let pointer = source.press.pointer;
        let winner = state.gesture_registry.committed_candidate(pointer)?;
        let (candidate, mount) = state.gesture_registry.touch_scroll_mounts(pointer).first()?;

        // The registry winner, captured press and current mount must agree.
        (winner.candidate_id == *candidate
            && owner == winner.widget_id
            && tree.concrete_mount(owner).as_ref() == Some(mount)
            && state.pointer_capture_manager.owns_touch_press(source.press, mount)
            && Self::gesture_owner_available(tree, owner)
            && tree
                .find_by_id(owner)
                .and_then(|id| tree.node(id))
                .is_some_and(|node| tree.composite_choice_input_ready(node) && node.widget.touch_scroll_is_live(source.press)))
        .then_some(owner)
    }

    pub(crate) fn retire_stale_touch_scroll(&mut self, tree: &mut WidgetTree, state: &mut InteractionDomainState) {
        // Retire kinetic continuation whose owner is stale or outside the active scope.
        if let Some(mount) = state.kinetic_scroll_mount()
            && (!mount.is_live()
                || !Self::gesture_owner_available(tree, mount.owner())
                || state
                    .focus_manager
                    .active_scope()
                    .is_some_and(|root| !tree.is_descendant_of_node(mount.owner(), root)))
        {
            state.interrupt_kinetic_scroll();
        }

        // Retire captured touch scrolling when its original owner no longer qualifies.
        if let Some(source) = state.touch_scroll_source()
            && Self::current_touch_scroll_owner(tree, state, source).is_none()
        {
            self.cancel_pointer_session_with_tree(tree, source.press.pointer, CancellationReason::SystemCancel, state);
        }
    }

    // Resolve the pointer's queued commit requests as one batch.
    fn resolve_gesture_commits_for_pointer(&mut self, tree: &mut WidgetTree, pointer_id: PointerId, domain_state: &mut InteractionDomainState) {
        self.resolve_gesture_requests(tree, pointer_id, domain_state, None);
    }

    fn resolve_gesture_requests(
        &mut self,
        tree: &mut WidgetTree,
        pointer_id: PointerId,
        domain_state: &mut InteractionDomainState,
        touch_scroll: Option<TouchScrollRequest>,
    ) {
        self.retire_invalid_absolute_geometry(tree, domain_state);

        if domain_state.gesture_registry.session_id(pointer_id).is_none() {
            return;
        }

        let pointer_type = match domain_state.gesture_registry.session_pointer_type(pointer_id) {
            Some(pt) => pt,
            None => return, // No session, nothing to resolve
        };

        // Discard later requests once the session has a winner.
        if domain_state.gesture_registry.is_committed(pointer_id) {
            let _ = domain_state.gesture_registry.take_commit_requests(pointer_id);
            return;
        }

        let mut pending = domain_state.gesture_registry.take_commit_requests(pointer_id);

        // Retire an unready native contender before it enters priority selection.
        if pointer_id == PointerId::MOUSE
            && let Some(owner) = domain_state.native_geometry.as_mut()
        {
            if let Some(id) = owner.tentative_id()
                && pending.contains(&id)
                && !owner.ready_for_commit()
            {
                pending.retain(|candidate| *candidate != id);
                owner.retire_tentative(&mut domain_state.gesture_registry);

                if !domain_state.gesture_registry.has_candidates(pointer_id) && !domain_state.pointer_capture_manager.is_captured(pointer_id) {
                    domain_state.gesture_registry.clear_candidates(pointer_id);
                }
            }
        }

        if pending.is_empty() {
            return;
        }

        // Rank pending candidates by pointer type and snapshot notification
        // data before commitment can prune the registry.
        let (winner_info, losers_info): (
            Option<(crate::core::event::GestureCandidateId, crate::utils::id::TreeWidgetId, crate::core::event::GestureKind, PointerMotionPolicy)>,
            Vec<(crate::utils::id::TreeWidgetId, crate::core::event::GestureKind)>,
        ) = {
            let pending_candidates: Vec<_> = pending
                .iter()
                .filter_map(|id| domain_state.gesture_registry.get_candidate(pointer_id, *id))
                .collect();

            let winner = if let Some(scroll) = &touch_scroll {
                // HAL-396 §3: content scroll is a fallback for this Touch
                // profile. The arbiter retains the order among other kinds.
                let non_scroll: Vec<_> = pending_candidates
                    .iter()
                    .copied()
                    .filter(|candidate| candidate.kind != GestureKind::Scroll && Self::gesture_owner_available(tree, candidate.widget_id))
                    .collect();
                self.gesture_arbiter.resolve_priority(&non_scroll, pointer_type).copied().or_else(|| {
                    pending_candidates
                        .iter()
                        .copied()
                        .find(|candidate| candidate.candidate_id == scroll.candidate)
                        .copied()
                })
            } else {
                self.gesture_arbiter.resolve_priority(&pending_candidates, pointer_type).copied()
            };

            let winner_info = winner.map(|c| (c.candidate_id, c.widget_id, c.kind, c.motion_policy));

            // Eligible losers can include registrations that never requested a commit.
            let losers: Vec<_> = domain_state
                .gesture_registry
                .candidates(pointer_id)
                .iter()
                .filter(|c| winner.map(|w| w.candidate_id) != Some(c.candidate_id))
                .filter(|c| domain_state.gesture_registry.candidate_mount_is_live(pointer_id, c.candidate_id))
                .map(|c| (c.widget_id, c.kind))
                .collect();

            (winner_info, losers)
        }; // borrow of gesture_registry ends here

        let (winner_id, winner_widget, winner_kind, motion_policy) = match winner_info {
            Some(info) => info,
            None => return,
        };

        let candidate_count = pending.len();
        let touch_scroll = touch_scroll.filter(|scroll| scroll.candidate == winner_id);
        let touch_press = domain_state
            .gesture_registry
            .physical_press(pointer_id)
            .filter(|press| press.pointer_type == PointerType::Touch)
            .map(|press| press.touch_identity());

        // Qualify the absolute owner and any touch-scroll transfer before publishing a winner.
        let mut transfer = None;
        let mut scroll_mount = None;

        if motion_policy == PointerMotionPolicy::Absolute {
            if !Self::gesture_owner_available(tree, winner_widget) {
                return;
            }

            if let Some(scroll) = &touch_scroll {
                scroll_mount = tree.concrete_mount(winner_widget);
                if scroll_mount.is_none() || touch_press != Some(scroll.source.press) || !Self::domain_accepts_touch_scroll(tree, domain_state) {
                    return;
                }
            }

            if let Some(owner) = domain_state.pointer_capture_manager.current_capture(pointer_id)
                && owner != winner_widget
            {
                // Capture transfer is limited to this qualified touch-scroll request.
                let Some(scroll) = &touch_scroll else {
                    return;
                };

                // The previous capture owner must still have a concrete mount.
                let Some(mount) = tree.concrete_mount(owner) else {
                    return;
                };

                if !domain_state.pointer_capture_manager.owns_touch_press(scroll.source.press, &mount)
                    || !Self::available_gesture_owner(tree, owner).is_some_and(|node| {
                        node.widget.accepts_touch_pointer_input()
                            && node
                                .widget
                                .discrete_activation_state()
                                .is_some_and(|activation| activation.owns_pointer(pointer_id))
                    })
                {
                    return;
                }

                transfer = Some(mount);
            }
        }

        // Record the registry winner before attempting capture or relative lease admission.
        match self.gesture_arbiter.try_commit(&mut domain_state.gesture_registry, pointer_id, winner_id) {
            Ok(_result) => {
                domain_state.gesture_registry.retain_only_winner(pointer_id, winner_id);

                let capture_result = if let (Some(scroll), Some(mount)) = (&touch_scroll, scroll_mount) {
                    domain_state
                        .pointer_capture_manager
                        .capture_touch_scroll(scroll.source.press, transfer.as_ref(), mount);
                    domain_state.begin_touch_scroll(winner_widget, scroll.source);
                    tree.bind_scroll_intent_admission(domain_state.scroll_intent_admission());
                    self.pending_focus_reveal = None;
                    Ok(())
                } else {
                    domain_state.pointer_capture_manager.request_capture(pointer_id, winner_widget)
                };

                if let Err(ref e) = capture_result {
                    tracing::error!("SPEC-HAL-128 Stage 3: Failed to capture pointer after commit: {:?}", e);
                } else {
                    // Mirror successful mouse capture for the legacy slot.
                    let captured_button = if matches!(motion_policy, PointerMotionPolicy::RelativeLocked { .. }) {
                        domain_state
                            .gesture_registry
                            .session_down_facts(pointer_id)
                            .map(|(button, _)| button)
                            .unwrap_or(PointerButton::Primary)
                    } else {
                        PointerButton::Primary
                    };

                    if pointer_id == PointerId::MOUSE {
                        domain_state.pointer_capture.capture(winner_widget, captured_button);
                    }
                    tracing::debug!("SPEC-HAL-128 Stage 3: Pointer captured for widget {:?} after gesture commit (priority-based)", winner_widget.0);
                }

                if pointer_id == PointerId::MOUSE
                    && let Some(owner) = domain_state.native_geometry.as_mut()
                    && !owner.commit_winner(winner_id, capture_result.is_ok())
                {
                    self.cancel_pointer_session_with_tree(tree, pointer_id, CancellationReason::SystemCancel, domain_state);
                    return;
                }

                // Relative admission uses the committed winner and its actual hard capture.
                if let PointerMotionPolicy::RelativeLocked { restore } = motion_policy {
                    let admission = (|| {
                        if capture_result.is_err() {
                            return Err(RelativePointerAdmissionError::HardCaptureNotOwned);
                        }

                        let facts = self.relative_window_facts.get().ok_or(RelativePointerAdmissionError::CapabilityUnsupported)?;

                        if self.current_phase.get() != Some(InputPipelinePhase::Routing) {
                            return Err(RelativePointerAdmissionError::CapabilityUnsupported);
                        }

                        let (button, anchor) = domain_state
                            .gesture_registry
                            .session_down_facts(pointer_id)
                            .ok_or(RelativePointerAdmissionError::StaleBinding)?;
                        let candidate = *domain_state
                            .gesture_registry
                            .get_candidate(pointer_id, winner_id)
                            .ok_or(RelativePointerAdmissionError::StaleBinding)?;

                        let hard_capture = domain_state
                            .pointer_capture_manager
                            .current_capture_with_mode(pointer_id)
                            .and_then(|(owner, mode)| {
                                domain_state.pointer_capture.button.map(|button| RelativePointerHardCaptureFacts {
                                    pointer_id,
                                    owner,
                                    button,
                                    mode,
                                })
                            });

                        let authority = domain_state
                            .relative_pointer_authority
                            .as_mut()
                            .ok_or(RelativePointerAdmissionError::CapabilityUnsupported)?;

                        authority.admit(RelativePointerAdmissionFacts {
                            window_id: facts.window_id,
                            interaction_domain_id: facts.interaction_domain_id,
                            pointer_id,
                            gesture_session_id: winner_id.session,
                            candidate,
                            committed_candidate_id: domain_state
                                .gesture_registry
                                .committed_candidate(pointer_id)
                                .map(|candidate| candidate.candidate_id),
                            pointer_button: button,
                            down_anchor: (restore == CursorRestorePolicy::DownAnchor).then_some(anchor),
                            focused_window_id: facts.focused_window_id,
                            owner_available: tree.find_node_by_widget_id(winner_widget).is_some(),
                            hard_capture,
                        })
                    })();

                    if let Err(error) = admission {
                        // Notify live losers before denial tears down the attempt.
                        // The return skips the attempted winner's commit callback.
                        self.notify_gesture_losers(tree, &losers_info, domain_state, touch_press);
                        self.deny_relative_candidate(tree, pointer_id, winner_widget, winner_kind, error, domain_state);
                        return;
                    }
                }

                // The former touch owner observes cancellation after capture transfer.
                if let Some(former) = transfer {
                    self.notify_pointer_capture_cancel(tree, former.owner(), pointer_id, CancellationReason::SystemCancel, domain_state, touch_press);
                }

                self.notify_gesture_losers(tree, &losers_info, domain_state, touch_press);

                // Resolve the winner afresh after the cancellation callbacks.
                let tree_ptr = tree as *mut WidgetTree;
                let clipboard_ptr = self.clipboard_ptr();
                let combo_popup_hit = tree.combo_popup_input_geometry(winner_widget);

                if let Some(node_id) = tree.find_node_by_widget_id(winner_widget) {
                    if let Some(node) = tree.node_mut(node_id) {
                        let mut cx = crate::core::widget::EventContext::new(
                            winner_widget,
                            tree_ptr,
                            self.frame_time_ms,
                            clipboard_ptr,
                            None, // INV-TEXT-GEOM-PHASE: text_engine not needed for lifecycle callbacks
                            None, // SPEC-HAL-021 Stage 2.5: Animation not needed for gesture commit
                            motion_policy == PointerMotionPolicy::Absolute,
                            false, // SPEC-HAL-268: Not relevant for lifecycle callbacks
                            domain_state.keyboard_mode,
                        );
                        cx.set_touch_gesture_press(touch_press);
                        cx.set_combo_popup_hit(combo_popup_hit);

                        if let Some(scroll) = &touch_scroll {
                            cx.set_touch_scroll_motion(TouchScrollMotion {
                                press:      scroll.source.press,
                                axis:       scroll.source.axis,
                                delta:      scroll.delta,
                                is_release: false,
                                sample:     scroll.sample,
                            });
                        }

                        // SPEC-HAL-128 INV-GS8 delivers the qualified winner's commit without a veto result.
                        node.widget.on_gesture_commit(&mut cx, winner_kind);
                        tracing::debug!("SPEC-HAL-128 Stage 8: on_gesture_commit called for winner {:?} (kind {:?})", winner_widget.0, winner_kind);
                    }
                }

                tracing::debug!(
                    "SPEC-HAL-128 Stage 3: Gesture commit resolved - winner {:?} (kind {:?}), {} candidates considered",
                    winner_id,
                    winner_kind,
                    candidate_count
                );
            }
            Err(e) => {
                tracing::debug!("SPEC-HAL-128 Stage 3: Gesture commit resolution failed: {:?}", e);
            }
        }
    }

    // Enroll declarations from the original press path. Geometry-only
    // enrollment restricts admission to geometry-dependent declarations.
    fn register_candidates_from_declarations(
        &mut self,
        tree: &mut WidgetTree,
        event_path: &[TreeWidgetId],
        pointer_id: PointerId,
        domain_state: &mut InteractionDomainState,
        geometry_only: bool,
    ) {
        for &widget_id in event_path {
            // INV-425A-GESTURE: qualify enabledness before original enrollment.
            let Some(node) = Self::available_gesture_owner(tree, widget_id) else {
                continue;
            };

            // Native enrollment is reserved for the hit WindowRegion on the ordinary path.
            if let Some(region) = node.widget.as_any().downcast_ref::<crate::core::composition::WindowRegion>() {
                if !geometry_only
                    && event_path.last() == Some(&widget_id)
                    && let Some(owner) = domain_state.native_geometry.as_mut()
                    && let Some(mount) = tree.concrete_mount(widget_id)
                {
                    owner.enroll(tree, &mut domain_state.gesture_registry, mount, region.operation(), pointer_id);
                }
                continue;
            }

            // A touch session enrolls only widgets that accept touch pointer input.
            if domain_state.gesture_registry.session_pointer_type(pointer_id) == Some(PointerType::Touch) && !node.widget.accepts_touch_pointer_input() {
                continue;
            }

            // Geometry-only enrollment keeps only widgets with an absolute dependency.
            let dependency = node.widget.absolute_drag_geometry_dependency();
            if geometry_only && dependency.is_none() {
                continue;
            }

            // The touch-scroll profile enrolls its own Scroll candidate.
            // SPEC-HAL-128 INV-GS1 reads static widget declarations at enrollment.
            let declarations: Vec<_> = node
                .widget
                .gesture_surface()
                .iter()
                .filter(|&&kind| kind != GestureKind::Scroll || !node.widget.accepts_touch_scroll_gesture())
                .map(|kind| (*kind, node.widget.pointer_motion_policy(*kind)))
                .collect();

            if let Some(dependency) = dependency {
                assert!(
                    declarations == [(crate::core::event::GestureKind::Drag, PointerMotionPolicy::Absolute)],
                    "INV-ABSOLUTE-GEOMETRY-ADMISSION: static Absolute Drag required"
                );

                let press = domain_state
                    .gesture_registry
                    .physical_press(pointer_id)
                    .expect("INV-ABSOLUTE-GEOMETRY-QUALIFIED-HOST");

                if press.button != PointerButton::Primary {
                    continue;
                }

                // Freeze the ancestor basis against the original press cutoff.
                let watch = tree.freeze_absolute_drag_geometry(widget_id, dependency, &press.cutoff);
                domain_state.gesture_registry.watch_absolute_geometry(pointer_id, watch);
                tree.geometry_protected_owners.insert(widget_id);
            }

            for (kind, motion_policy) in declarations {
                domain_state
                    .gesture_registry
                    .register_candidate_request_with_motion_policy(pointer_id, widget_id, kind, None, motion_policy);
            }
        }
    }

    /// Cancels a pointer at its owning cancellation boundary using the
    /// matching tree and interaction domain.
    ///
    /// The ordinary path drains pending commits before calling
    /// `on_gesture_cancel` for eligible live candidates. It clears the session
    /// and revokes capture before calling `on_pointer_capture_cancel` for the
    /// eligible former owner. A widget can receive both notifications.
    /// Press ownership and touch-scroll lifetime checks can suppress callbacks.
    /// Cancellation sends no synthetic `Up`.
    ///
    /// A matching active relative lease uses the typed
    /// `on_relative_pointer_terminal` path for its live owner. Mouse cancellation
    /// also reaches the native geometry owner when present.
    ///
    /// The cancellation callbacks receive neither a text engine nor animation.
    ///
    /// # Panics
    ///
    /// A callback that calls `EventContext::text_engine()` panics on this path.
    pub fn cancel_pointer_session_with_tree(
        &mut self,
        tree: &mut WidgetTree,
        pointer_id: PointerId,
        reason: CancellationReason,
        domain_state: &mut InteractionDomainState,
    ) {
        self.cancel_pointer_session_in_tree(tree, pointer_id, reason, domain_state, false);
    }

    fn cancel_pointer_session_in_tree(
        &mut self,
        tree: &mut WidgetTree,
        pointer_id: PointerId,
        reason: CancellationReason,
        domain_state: &mut InteractionDomainState,
        scoped_scroll_retirement: bool,
    ) {
        // Cancel native geometry before considering the relative lease's terminal path.
        if pointer_id == PointerId::MOUSE
            && let Some(owner) = domain_state.native_geometry.as_mut()
        {
            owner.cancel(domain_state.gesture_registry.session_id(pointer_id));
        }

        // A matching relative lease owns its complete terminal cleanup.
        if domain_state
            .relative_pointer_authority
            .as_ref()
            .and_then(|authority| authority.active())
            .is_some_and(|activation| activation.binding().pointer_id() == pointer_id)
        {
            let relative_reason = match reason {
                CancellationReason::Escape => RelativePointerCancellationReason::ExplicitSemanticCancel,
                CancellationReason::WidgetDestroyed => RelativePointerCancellationReason::OwnerUnmounted,
                CancellationReason::OverlayTakeover | CancellationReason::SystemCancel => RelativePointerCancellationReason::CaptureLost,
            };
            self.terminate_relative_pointer(Some(tree), domain_state, RelativePointerExit::Cancelled(relative_reason), self.relative_window_facts.get());
            return;
        }

        tracing::info!("SPEC-HAL-128 Stage 4: Cancelling pointer session {:?} for reason {:?}", pointer_id.0, reason);

        // Qualify callback lineage before retaining the original capture and touch owners.
        let callbacks_live = domain_state
            .gesture_registry
            .physical_press(pointer_id)
            .is_none_or(|press| tree.owns_geometry_cutoff(&press.cutoff));
        let capture_owner = domain_state.pointer_capture_manager.current_capture(pointer_id);
        let touch_press = domain_state
            .gesture_registry
            .physical_press(pointer_id)
            .filter(|press| press.pointer_type == PointerType::Touch)
            .map(|press| press.touch_identity());
        let touch_scroll_owner = domain_state
            .touch_scroll_source()
            .filter(|source| source.press.pointer == pointer_id)
            .and(domain_state.scroll_capture_owner);

        let stale_touch_scroll = touch_scroll_owner.is_some()
            && !domain_state
                .gesture_registry
                .touch_scroll_mounts(pointer_id)
                .first()
                .is_some_and(|(_, mount)| mount.is_live());

        // Discard scroll intents within the caller's existing retirement scope.
        if let Some(owner) = touch_scroll_owner.filter(|_| callbacks_live) {
            if scoped_scroll_retirement {
                if let Some(area) = tree.find_node_by_widget_id(owner) {
                    tree.discard_scroll_area_intent(area);
                }
            } else {
                tree.discard_pending_scroll_intents();
            }
        }

        // Record capture invalidation for a protected press from this tree.
        if callbacks_live
            && domain_state
                .gesture_registry
                .physical_press(pointer_id)
                .is_some_and(|press| press.protected.get())
        {
            if let Some(owner) = capture_owner {
                self.geometry_capture_changes.push((tree.geometry_causal_cutoff(), owner));
            }
        }

        // Remove this pointer's tree protection before draining pending commits.
        for (pointer, _, watch) in domain_state.gesture_registry.geometry_watches() {
            if pointer == pointer_id {
                tree.geometry_protected_owners.remove(&watch.owner);
            }
        }

        // INV-GA-CANCEL: Drain any pending commits first (cancellation beats priority)
        // This prevents any commit from happening after cancel is initiated.
        let _ = domain_state.gesture_registry.take_commit_requests(pointer_id);

        // SPEC-HAL-128 Stage 8: Collect candidates for cancel callbacks before clearing
        let candidates_to_cancel: Vec<(TreeWidgetId, crate::core::event::GestureKind)> = domain_state
            .gesture_registry
            .candidates(pointer_id)
            .iter()
            .filter(|c| domain_state.gesture_registry.candidate_mount_is_live(pointer_id, c.candidate_id))
            .map(|c| (c.widget_id, c.kind))
            .collect();

        // Use the original live candidates and skip a stale touch-scroll owner.
        let tree_ptr = tree as *mut WidgetTree;
        let clipboard_ptr = self.clipboard_ptr();

        for (widget_id, kind) in &candidates_to_cancel {
            if !callbacks_live || (stale_touch_scroll && Some(*widget_id) == touch_scroll_owner) {
                continue;
            }

            if let Some(node_id) = tree.find_node_by_widget_id(*widget_id) {
                if let Some(node) = tree.node_mut(node_id) {
                    let mut cx = crate::core::widget::EventContext::new(
                        *widget_id,
                        tree_ptr,
                        self.frame_time_ms,
                        clipboard_ptr,
                        None,  // INV-TEXT-GEOM-PHASE: text_engine not needed for lifecycle callbacks
                        None,  // SPEC-HAL-021 Stage 2.5: Animation not needed for gesture cancel
                        false, // Capture not relevant for lifecycle callbacks
                        false, // SPEC-HAL-268: Not relevant for lifecycle callbacks
                        domain_state.keyboard_mode,
                    );
                    cx.set_touch_gesture_press(touch_press);

                    // SPEC-HAL-128 INV-GS9 delivers cancellation to the eligible candidate without a veto result.
                    node.widget.on_gesture_cancel(&mut cx, *kind);
                    tracing::debug!("SPEC-HAL-128 Stage 8: on_gesture_cancel called for {:?} (kind {:?}, reason {:?})", widget_id.0, kind, reason);
                }
            }
        }

        // INV-PC5: Clear gesture session (removes candidates, committed state, pending_commits)
        domain_state.gesture_registry.clear_candidates(pointer_id);

        // INV-PC4/PC5: Release pointer capture
        self.restore_hidden_cursor_for_capture(pointer_id, domain_state);
        domain_state.pointer_capture_manager.cancel_capture(pointer_id);
        if pointer_id == PointerId::MOUSE {
            domain_state.pointer_capture.release();
        }

        domain_state.end_touch_scroll(pointer_id);

        // INV-PC5: Capture-only owners also need terminal rollback, without a
        // fabricated gesture candidate or a keyboard-focus lifecycle change.
        // SPEC-HAL-128 INV-PC5 notifies the eligible former owner after revocation.
        if let Some(owner) = capture_owner.filter(|_| callbacks_live && !stale_touch_scroll) {
            self.notify_pointer_capture_cancel(tree, owner, pointer_id, reason, domain_state, touch_press);
        }

        tracing::debug!(
            "SPEC-HAL-128 Stage 4: Session cancelled - committed={}, captured={}, has_session={}",
            domain_state.gesture_registry.is_committed(pointer_id),
            domain_state.pointer_capture_manager.is_captured(pointer_id),
            domain_state.gesture_registry.has_session(pointer_id)
        );
    }

    fn notify_pointer_capture_cancel(
        &mut self,
        tree: &mut WidgetTree,
        owner: TreeWidgetId,
        pointer: PointerId,
        reason: CancellationReason,
        state: &InteractionDomainState,
        touch_press: Option<TouchPressIdentity>,
    ) {
        let tree_ptr = tree as *mut WidgetTree;

        if let Some(node_id) = tree.find_node_by_widget_id(owner) {
            if let Some(node) = tree.node_mut(node_id) {
                let mut cx = crate::core::widget::EventContext::new(
                    owner,
                    tree_ptr,
                    self.frame_time_ms,
                    self.clipboard_ptr(),
                    None,
                    None,
                    false,
                    false,
                    state.keyboard_mode,
                );
                cx.set_touch_gesture_press(touch_press);
                node.widget.on_pointer_capture_cancel(&mut cx, pointer, reason);
            }

            tree.mark_paint_dirty(node_id);
        }
    }

    pub(crate) fn retire_split_pane_interaction(
        &mut self,
        tree: &mut WidgetTree,
        split: NodeId,
        auxiliary: NodeId,
        state: &mut InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
    ) {
        let inside = |tree: &WidgetTree, owner| {
            tree.find_node_by_widget_id(owner)
                .is_some_and(|node| tree.is_descendant_or_same(node, auxiliary))
        };
        let target = if state.drag_drop.session().is_some_and(|session| inside(tree, session.source_widget)) {
            state.drag_drop.cancel()
        } else {
            state.drag_drop.session_mut().and_then(|session| {
                session
                    .current_target
                    .filter(|owner| inside(tree, *owner))
                    .and_then(|_| session.current_target.take())
            })
        };
        if let Some(target) = target.and_then(|owner| tree.find_node_by_widget_id(owner)) {
            tree.node_mut(target).unwrap().widget.on_drag_leave();
            tree.mark_paint_dirty(target);
        }
        if state.kinetic_scroll_mount().is_some_and(|mount| inside(tree, mount.owner())) {
            state.interrupt_kinetic_scroll();
        }
        if self.projected_keyboard_target.as_ref().is_some_and(|target| {
            inside(tree, target.projection_owner.owner()) || target.recipient.as_ref().is_some_and(|recipient| inside(tree, recipient.owner()))
        }) {
            self.projected_keyboard_target = None;
        }

        let mut branch = vec![auxiliary];
        let mut owners = Vec::new();
        while let Some(node) = branch.pop() {
            if tree.is_collapsed_split_child(node) {
                continue;
            }
            if let Some(owner) = tree.widget_id_for_node(node) {
                self.cancel_split_pane_pointer_interaction(tree, owner, state);
                owners.push(owner);
                branch.extend(tree.children(node).into_iter().rev());
            }
        }

        state.focus_manager.retire_split_pane_focus_paths(tree, split, auxiliary);
        if state
            .focus_manager
            .focused()
            .is_some_and(|owner| Some(owner) == tree.widget_id_for_node(split) || inside(tree, owner))
        {
            if state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture {
                state.keyboard_mode = crate::core::event::KeyboardAuthorityMode::Navigation;
                self.notify_capture_leave_with_availability(tree, state, text_engine, true);
            }
            self.clear_focus_with_text_engine(tree, state, Some(text_engine));
            state.focus_manager.retain_availability_focus_clear();
        }

        // Include open popups that have yet to publish their first hit region.
        // Capture leave already closed any popup that it owns.
        for owner in owners {
            tree.dismiss_nonmodal_popup(owner);
        }
        tree.retire_split_pane_child_exposures(auxiliary);
    }

    pub(crate) fn cancel_widget_interaction_for_availability(&mut self, tree: &mut WidgetTree, owner: TreeWidgetId, state: &mut InteractionDomainState) {
        self.cancel_widget_interaction(tree, owner, state, false);
    }

    pub(crate) fn cancel_split_pane_pointer_interaction(&mut self, tree: &mut WidgetTree, owner: TreeWidgetId, state: &mut InteractionDomainState) {
        self.cancel_widget_interaction(tree, owner, state, true);
    }

    fn cancel_widget_interaction(&mut self, tree: &mut WidgetTree, owner: TreeWidgetId, state: &mut InteractionDomainState, scoped_scroll_retirement: bool) {
        let mut pointers = state.gesture_registry.pointers_for_widget(owner);
        pointers.extend(
            state
                .pointer_capture_manager
                .active_pointers()
                .into_iter()
                .filter(|pointer| state.pointer_capture_manager.current_capture(*pointer) == Some(owner)),
        );
        pointers.sort_by_key(|pointer| pointer.0);
        pointers.dedup();
        let mut candidate_only = Vec::new();
        for pointer in pointers {
            let owns_session = state.pointer_capture_manager.current_capture(pointer) == Some(owner)
                || state
                    .gesture_registry
                    .committed_candidate(pointer)
                    .is_some_and(|candidate| candidate.widget_id == owner);
            if owns_session {
                self.cancel_pointer_session_in_tree(tree, pointer, CancellationReason::SystemCancel, state, scoped_scroll_retirement);
            } else {
                candidate_only.extend(
                    state
                        .gesture_registry
                        .candidates(pointer)
                        .iter()
                        .filter(|candidate| candidate.widget_id == owner)
                        .map(|candidate| candidate.kind),
                );
            }
        }
        let tree_ptr = tree as *mut WidgetTree;
        for kind in candidate_only {
            if let Some(node_id) = tree.find_node_by_widget_id(owner) {
                if let Some(node) = tree.node_mut(node_id) {
                    let mut cx = crate::core::widget::EventContext::new(
                        owner,
                        tree_ptr,
                        self.frame_time_ms,
                        self.clipboard_ptr(),
                        None,
                        None,
                        false,
                        false,
                        state.keyboard_mode,
                    );
                    cx.set_availability_transition();
                    node.widget.on_gesture_cancel(&mut cx, kind);
                    self.process_lifecycle_requests(owner, &cx, state);
                }
            }
        }
        state.gesture_registry.remove_candidates_for_widget(owner);
        if state.scroll_capture_owner == Some(owner) {
            state.clear_scroll_capture();
        }
        if state.hovered_widget == Some(owner) {
            self.clear_hover(tree, state);
        }
    }

    /// Cancels a pointer's state without tree access or widget notifications.
    ///
    /// The ordinary path clears the session, capture, and matching touch scroll.
    /// A matching active relative lease uses its own cleanup. Mouse cancellation
    /// also reaches the native geometry owner when present.
    ///
    /// Prefer [`Self::cancel_pointer_session_with_tree`] when the matching tree
    /// is available. It can notify eligible live widgets.
    pub fn cancel_pointer_session(&mut self, pointer_id: PointerId, reason: CancellationReason, domain_state: &mut InteractionDomainState) {
        if pointer_id == PointerId::MOUSE
            && let Some(owner) = domain_state.native_geometry.as_mut()
        {
            owner.cancel(domain_state.gesture_registry.session_id(pointer_id));
        }

        // This entry point terminates a matching lease without tree callbacks or restoration facts.
        if domain_state
            .relative_pointer_authority
            .as_ref()
            .and_then(|authority| authority.active())
            .is_some_and(|activation| activation.binding().pointer_id() == pointer_id)
        {
            let relative_reason = if reason == CancellationReason::WidgetDestroyed {
                RelativePointerCancellationReason::OwnerUnmounted
            } else {
                RelativePointerCancellationReason::CaptureLost
            };
            self.terminate_relative_pointer(None, domain_state, RelativePointerExit::Cancelled(relative_reason), None);
            return;
        }

        tracing::info!("SPEC-HAL-128 Stage 4: Cancelling pointer session {:?} for reason {:?} (no callbacks)", pointer_id.0, reason);

        let _ = domain_state.gesture_registry.take_commit_requests(pointer_id);
        domain_state.gesture_registry.clear_candidates(pointer_id);

        self.restore_hidden_cursor_for_capture(pointer_id, domain_state);
        domain_state.pointer_capture_manager.cancel_capture(pointer_id);
        if pointer_id == PointerId::MOUSE {
            domain_state.pointer_capture.release();
        }

        domain_state.end_touch_scroll(pointer_id);
    }

    /// Cancels tracked pointers using the matching tree and interaction domain.
    ///
    /// Cancels native geometry intent and interrupts kinetic scrolling even
    /// when there are no tracked pointers. Snapshots distinct IDs from gesture
    /// sessions, captures, and any active relative lease, then calls
    /// [`Self::cancel_pointer_session_with_tree`] for each.
    ///
    /// [`Self::handle_escape`] owns Escape policy, including the exception
    /// for a committed direct native window move or resize.
    ///
    /// # Panics
    ///
    /// See [`Self::cancel_pointer_session_with_tree`] for the cancellation
    /// callbacks' text-engine limitation.
    pub fn cancel_all_pointer_sessions_with_tree(&mut self, tree: &mut WidgetTree, reason: CancellationReason, domain_state: &mut InteractionDomainState) {
        if let Some(owner) = domain_state.native_geometry.as_mut() {
            owner.cancel(None);
        }

        domain_state.interrupt_kinetic_scroll();

        // Collect each pointer once from sessions, captures, and the active relative lease.
        let mut all_pointers = std::collections::HashSet::new();
        all_pointers.extend(domain_state.gesture_registry.active_pointers());
        all_pointers.extend(domain_state.pointer_capture_manager.active_pointers());

        if let Some(activation) = domain_state.relative_pointer_authority.as_ref().and_then(|authority| authority.active()) {
            all_pointers.insert(activation.binding().pointer_id());
        }

        if all_pointers.is_empty() {
            return;
        }

        tracing::info!("SPEC-HAL-128 Stage 6/8: Cancelling ALL pointer sessions for reason {:?} (with callbacks)", reason);

        // Cancel each pointer session with callbacks
        for pointer_id in all_pointers {
            self.cancel_pointer_session_with_tree(tree, pointer_id, reason, domain_state);
        }
    }

    /// Cancels tracked pointers without tree access or widget notifications.
    ///
    /// Cancels native geometry intent and snapshots distinct IDs from gesture
    /// sessions, captures, and any active relative lease. Each uses
    /// [`Self::cancel_pointer_session`].
    ///
    /// The tree-aware [`Self::cancel_all_pointer_sessions_with_tree`] also
    /// interrupts kinetic scrolling before taking its snapshot and can notify
    /// live owners. [`Self::handle_escape`] applies the Escape policy.
    pub fn cancel_all_pointer_sessions(&mut self, reason: CancellationReason, domain_state: &mut InteractionDomainState) {
        if let Some(owner) = domain_state.native_geometry.as_mut() {
            owner.cancel(None);
        }

        // Collect the original session, capture and relative-lease pointers once.
        let mut all_pointers = std::collections::HashSet::new();
        all_pointers.extend(domain_state.gesture_registry.active_pointers());
        all_pointers.extend(domain_state.pointer_capture_manager.active_pointers());

        if let Some(activation) = domain_state.relative_pointer_authority.as_ref().and_then(|authority| authority.active()) {
            all_pointers.insert(activation.binding().pointer_id());
        }

        if all_pointers.is_empty() {
            return;
        }

        tracing::info!("SPEC-HAL-128 Stage 6: Cancelling ALL pointer sessions for reason {:?} (no callbacks)", reason);

        for pointer_id in all_pointers {
            self.cancel_pointer_session(pointer_id, reason, domain_state);
        }
    }

    // ========================================================================
    // SPEC-HAL-128 Stage 5: Widget Lifecycle Safety
    // ========================================================================

    /// Cleans up pointer state for widget IDs already removed from the tree.
    ///
    /// Supply the removed IDs with their owning interaction domain. The router
    /// releases their pointer captures, removes their gesture candidates and
    /// clears the corresponding pending and committed records. It also cleans
    /// up matching scroll capture, native geometry, and relative lease state.
    /// Removing the last ordinary candidate can leave an empty session entry.
    /// Focus and hover cleanup use their own paths.
    ///
    /// # Panics
    ///
    /// In debug builds, panics if a gesture candidate or pointer capture
    /// manager entry still names a removed ID.
    pub fn on_widgets_destroyed(&mut self, widget_ids: &[TreeWidgetId], domain_state: &mut InteractionDomainState) {
        if let Some(owner) = domain_state.native_geometry.as_mut() {
            owner.retire_mounts(widget_ids, &mut domain_state.gesture_registry);
        }
        if domain_state
            .relative_pointer_authority
            .as_ref()
            .and_then(|authority| authority.active())
            .is_some_and(|activation| widget_ids.contains(&activation.binding().capture_owner()))
        {
            self.terminate_relative_pointer(None, domain_state, RelativePointerExit::Cancelled(RelativePointerCancellationReason::OwnerUnmounted), None);
        }
        for &widget_id in widget_ids {
            if domain_state.scroll_capture_owner == Some(widget_id) {
                if let Some(source) = domain_state.touch_scroll_source() {
                    self.cancel_pointer_session(source.press.pointer, CancellationReason::WidgetDestroyed, domain_state);
                } else {
                    domain_state.clear_wheel_scroll_capture();
                }
            }
            tracing::debug!("SPEC-HAL-128 Stage 6: Processing destruction of widget {:?}", widget_id.0);

            self.restore_hidden_cursor_for_widget(widget_id);

            domain_state.gesture_registry.retire_dead_geometry_owner(widget_id);

            // SPEC-HAL-128 INV-PC3 ends capture when its owner is destroyed.
            // INV-WL1: Release any pointer captures held by this widget (iterates ALL pointers internally)
            domain_state.pointer_capture_manager.release_all_for_widget(widget_id);

            // INV-WL1: Remove gesture candidates for this widget (iterates ALL sessions internally)
            domain_state.gesture_registry.remove_candidates_for_widget(widget_id);

            // Check if we need to clean up the legacy capture too
            if domain_state.pointer_capture.captured_widget == Some(widget_id) {
                domain_state.pointer_capture.release();
            }
        }

        // Check for remaining gesture candidates and manager capture owners for removed IDs.
        #[cfg(debug_assertions)]
        for &widget_id in widget_ids {
            debug_assert!(
                !domain_state.gesture_registry.has_candidate_for_widget(widget_id),
                "SPEC-HAL-128 Stage 6 INV-WL2: Dangling candidate for destroyed widget {:?}",
                widget_id.0
            );
            // SPEC-HAL-128 Stage 6: Check ALL active pointers, not just MOUSE
            for pointer_id in domain_state.pointer_capture_manager.active_pointers() {
                debug_assert!(
                    domain_state.pointer_capture_manager.current_capture(pointer_id) != Some(widget_id),
                    "SPEC-HAL-128 Stage 6 INV-WL2: Dangling capture for pointer {:?} on destroyed widget {:?}",
                    pointer_id.0,
                    widget_id.0
                );
            }
        }
    }

    pub(crate) fn retire_anchored_popover_interaction(
        &mut self,
        tree: &mut WidgetTree,
        body: NodeId,
        state: &mut InteractionDomainState,
        text: &mut dyn crate::core::text_engine::TextEngine,
    ) {
        let mut pending = vec![body];
        let mut owners = Vec::new();
        while let Some(node) = pending.pop() {
            if let Some(stored) = tree.node(node) {
                owners.push(stored.id);
                pending.extend(tree.children(node));
            }
        }
        for owner in owners {
            self.cancel_widget_interaction(tree, owner, state, true);
        }
        if state.focus_manager.focused().is_some_and(|id| tree.is_descendant_of_node(id, body)) {
            self.clear_focus_with_text_engine(tree, state, Some(text));
        }
        if state.hovered_widget.is_some_and(|id| tree.is_descendant_of_node(id, body)) {
            self.clear_hover(tree, state);
        }
    }

    pub(crate) fn offer_anchored_popover_child_escape(
        &mut self,
        tree: &mut WidgetTree,
        owner: TreeWidgetId,
        key: crate::core::event::KeyEvent,
        state: &mut InteractionDomainState,
        text: &mut dyn crate::core::text_engine::TextEngine,
    ) -> bool {
        self.enter_phase(InputPipelinePhase::Routing, PointerId::MOUSE, "anchored_popover_child_escape");
        let handled = self.dispatch_to_widget(
            tree,
            owner,
            &Event::Key(key),
            EventPhase::Target,
            Some(text as *mut dyn crate::core::text_engine::TextEngine),
            state,
            None,
        );
        self.exit_phase(InputPipelinePhase::Routing, PointerId::MOUSE, "anchored_popover_child_escape");
        handled
    }

    /// Returns the capture manager's owner if its widget ID resolves in `tree`.
    ///
    /// Returns `None` if there is no capture. If the stored ID cannot be
    /// resolved, cancels the pointer through [`Self::cancel_pointer_session`]
    /// with `WidgetDestroyed` and returns `None`. This check covers ID
    /// resolution for the stored capture.
    pub fn validate_capture_target(&mut self, tree: &WidgetTree, pointer_id: PointerId, domain_state: &mut InteractionDomainState) -> Option<TreeWidgetId> {
        let captured_id = domain_state.pointer_capture_manager.current_capture(pointer_id)?;

        // Check if widget still exists in tree
        if tree.find_node_by_widget_id(captured_id).is_some() {
            Some(captured_id)
        } else {
            // Widget no longer exists - cancel capture
            tracing::warn!("SPEC-HAL-128 Stage 5: Captured widget {:?} no longer in tree, cancelling", captured_id.0);
            self.cancel_pointer_session(pointer_id, CancellationReason::WidgetDestroyed, domain_state);
            None
        }
    }

    fn dispatch_projected_keyboard(&mut self, tree: &mut WidgetTree, root: Option<NodeId>, domain_state: &mut InteractionDomainState, key: &KeyEvent) -> bool {
        use crate::core::input_projection::ProjectedAction;

        // Resolve the existing continuation against current mounts and projection.
        let Some(target) = self.projected_keyboard_target.as_ref() else {
            return false;
        };

        let activation = matches!(key.key_code, KeyCode::Enter | KeyCode::Space);
        let focused = domain_state.focus_manager.focused();

        // Query the current installed snapshot through the qualified owner and recipient.
        let hit = target.focused_owner_in_scope(tree, root, focused).and_then(|owner| {
            tree.projected_keyboard_hit(owner, target.recipient().owner(), |projection| {
                // SPEC-HAL-131C INV-PROJECTION-KEY-2 starts from the item's current entry, which can move or lose its widget.
                let current = projection.logical_entry_by_id(target.logical_item_id)?;

                if activation {
                    return Some(current);
                }

                const PAGE_STEP: usize = 10;
                let index = current.logical_index;
                let last_index = || projection.last_logical_index();
                let next_index = match key.key_code {
                    KeyCode::Up => index.saturating_sub(1),
                    KeyCode::Down => index.checked_add(1)?,
                    KeyCode::Home => 0,
                    KeyCode::End => last_index()?,
                    KeyCode::PageUp => index.saturating_sub(PAGE_STEP),
                    KeyCode::PageDown => index.saturating_add(PAGE_STEP).min(last_index()?),
                    _ => return None,
                };

                // Resolve the chosen logical entry without reusing another item's realization.
                projection.logical_entry_by_index(next_index)
            })
        });

        // A missing current owner, item or target ends this continuation.
        let Some(hit) = hit else {
            self.projected_keyboard_target = None;
            return false;
        };

        let action = if activation { ProjectedAction::Activate } else { ProjectedAction::Focus };

        if !self.dispatch_projected_input_with_key(tree, &hit, action, domain_state, activation.then_some(key)) {
            // SPEC-HAL-131C INV-PROJECTION-KEY-2 clears continuation when dispatch refuses the key.
            self.projected_keyboard_target = None;
            return false;
        }

        // Only an accepted focus move retargets the continuation's logical identity.
        if !activation
            && let Some(target) = &mut self.projected_keyboard_target
            && let Some(id) = hit.logical_item_id
        {
            target.logical_item_id = id;
        }

        true
    }

    /// Dispatches an action from a current projected hit.
    ///
    /// Supply a current hit for the tree and interaction domain. Selection and
    /// focus go to the container by logical item identity, including for realized
    /// items. Only activation can go directly to a participating realized widget
    /// that accepts keyboard activation. The container path requires
    /// `logical_item_id` and works without realizing the item.
    ///
    /// Returns `true` when a realized widget's activation callback runs or the
    /// container handles the action, and `false` when routing refuses the action
    /// or it goes unhandled. A mouse capture request can still be denied.
    ///
    /// # Panics
    ///
    /// A handled Shift selection with neither Ctrl nor Cmd requests mouse
    /// capture and requires the `Routing` phase. In debug builds, reaching
    /// that capture request outside `Routing` panics.
    pub fn dispatch_projected_input(
        &mut self,
        tree: &mut WidgetTree,
        hit: &crate::core::input_projection::ProjectedHitResult,
        action: crate::core::input_projection::ProjectedAction,
        domain_state: &mut InteractionDomainState,
    ) -> bool {
        self.dispatch_projected_input_with_key(tree, hit, action, domain_state, None)
    }

    fn dispatch_projected_input_with_key(
        &mut self,
        tree: &mut WidgetTree,
        hit: &crate::core::input_projection::ProjectedHitResult,
        action: crate::core::input_projection::ProjectedAction,
        domain_state: &mut InteractionDomainState,
        activation_key: Option<&KeyEvent>,
    ) -> bool {
        use crate::core::{input_projection::ProjectedAction, widget::EventContext};

        if !tree
            .find_node_by_widget_id(hit.container_id)
            .is_some_and(|node| tree.participates_in_frame(node))
            || hit
                .realized_widget_id
                .and_then(|owner| tree.find_node_by_widget_id(owner))
                .is_some_and(|node| !tree.participates_in_frame(node))
        {
            return false;
        }
        let tree_ptr = tree as *mut WidgetTree;
        let clipboard_ptr = self.clipboard_ptr();

        // A realized hint can serve activation. Selection stays with the container (SPEC-HAL-134 INV-INPUT-PROJ-6).
        if let Some(realized_id) = hit.realized_widget_id {
            // Realized path: dispatch to the realized widget directly
            // Convert projected action to appropriate event/call
            if let Some(node_id) = tree.find_node_by_widget_id(realized_id) {
                if let Some(node) = tree.node_mut(node_id) {
                    let mut cx = EventContext::new(
                        realized_id,
                        tree_ptr,
                        self.frame_time_ms,
                        clipboard_ptr,
                        None,  // INV-TEXT-GEOM-PHASE: text_engine not needed for lifecycle callbacks
                        None,  // SPEC-HAL-021 Stage 2.5: Animation optional
                        false, // Capture not relevant for projected actions
                        false, // SPEC-HAL-268: Not relevant for projected actions
                        domain_state.keyboard_mode,
                    );

                    match action {
                        // SPEC-HAL-131D INV-STATE-IDENTITY-1 keeps logical selection and focus with the container.
                        ProjectedAction::Select { .. } | ProjectedAction::Focus => {
                            // For realized widgets, we still route to container
                            // because selection/focus state is owned by the container
                            // Fall through to container routing below
                        }
                        ProjectedAction::Activate => {
                            // Activate can go directly to the realized widget
                            if node.widget.accepts_keyboard_activation() {
                                cx.set_keyboard_activation_key(activation_key);
                                node.widget.on_keyboard_activate(&mut cx);
                                return true;
                            }
                        }
                    }
                }
            }
        }

        // Unrealized path OR realized with container-owned state:
        // Route to container with logical identity
        let container_id = hit.container_id;
        let logical_id = match hit.logical_item_id {
            Some(id) => id,
            None => {
                tracing::warn!("SPEC-HAL-131C §G: Cannot dispatch to container without logical_item_id");
                return false;
            }
        };
        let logical_index = hit.logical_index.unwrap_or(logical_id.0 as usize);

        // Find container and dispatch
        if let Some(node_id) = tree.find_node_by_widget_id(container_id) {
            if let Some(node) = tree.node_mut(node_id) {
                let mut cx = EventContext::new(
                    container_id,
                    tree_ptr,
                    self.frame_time_ms,
                    clipboard_ptr,
                    None,  // INV-TEXT-GEOM-PHASE: text_engine not needed for lifecycle callbacks
                    None,  // SPEC-HAL-021 Stage 2.5: Animation optional
                    false, // Capture not relevant for projected actions
                    false, // SPEC-HAL-268: Not relevant for projected actions
                    domain_state.keyboard_mode,
                );

                // SPEC-HAL-131D INV-NO-IMPLICIT-REALIZE-1 keeps realization outside action dispatch.
                let handled = node.widget.handle_projected_action(&mut cx, logical_id, logical_index, action);

                if handled {
                    tracing::debug!("SPEC-HAL-131C §G: Projected action {:?} handled by container {:?} for logical_id {:?}", action, container_id.0, logical_id.0);

                    // INV-DRAG-CAPTURE-1: Set up pointer capture ONLY when starting drag (Shift+Click).
                    // Without capture, PointerUp/Move won't be delivered during drag.
                    // Plain click doesn't need capture - no drag to track.
                    if let ProjectedAction::Select { shift, ctrl_or_cmd } = action {
                        // Drag only starts with Shift and NOT Ctrl
                        if shift && !ctrl_or_cmd {
                            // INV-079-NO-CAPTURE-OUTSIDE-ROUTING: Capture request MUST be in Routing phase
                            #[cfg(debug_assertions)]
                            debug_assert!(
                                self.current_phase.get() == Some(InputPipelinePhase::Routing),
                                "INV-079-NO-CAPTURE-OUTSIDE-ROUTING: projected capture outside Routing"
                            );
                            if let Err(e) = domain_state.pointer_capture_manager.request_capture(PointerId::MOUSE, container_id) {
                                tracing::warn!("Projected input: Capture request denied for {:?}: {:?}", container_id.0, e);
                            } else {
                                // Keep legacy pointer_capture in sync
                                domain_state.pointer_capture.capture(container_id, PointerButton::Primary);
                            }
                        }
                    }
                }

                return handled;
            }
        }

        tracing::warn!("SPEC-HAL-131C §G: Container {:?} not found for projected action", container_id.0);
        false
    }
}

impl Default for EventRouter {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// SPEC-HAL-038: Focus System Integration
// ============================================================================

impl EventRouter {
    /// Requests focus for a widget in the supplied interaction domain.
    ///
    /// The caller supplies a live, focusable target in the intended domain.
    /// Participation, popover and availability checks can refuse the request.
    /// Requesting the current focus skips the lifecycle callbacks.
    ///
    /// A change can release the old keyboard Capture before `on_blur` and
    /// deliver `on_focus` to a live new target. Initial focus alone stays scroll neutral.
    ///
    /// # Panics
    ///
    /// The wrapper supplies no text engine. A lifecycle callback that calls
    /// `EventContext::text_engine()` panics on this path.
    pub fn request_focus_for_widget(&mut self, tree: &mut WidgetTree, widget_id: TreeWidgetId, domain_state: &mut InteractionDomainState) {
        self.request_focus_with_text_engine(tree, widget_id, domain_state, None);
    }

    pub(crate) fn note_keyboard_focus_cue(&mut self, mount: Option<WidgetMountToken>, domain_state: &mut InteractionDomainState) {
        self.continuous_frames_requested |= domain_state.focus_manager.note_keyboard_focus_cue(mount);
    }

    pub(crate) fn request_focus_with_text_engine(
        &mut self,
        tree: &mut WidgetTree,
        widget_id: TreeWidgetId,
        domain_state: &mut InteractionDomainState,
        text_engine: Option<&mut dyn crate::core::text_engine::TextEngine>,
    ) {
        self.request_focus_from(tree, widget_id, domain_state, text_engine, FocusRequestOrigin::Requested);
    }

    fn request_focus_from(
        &mut self,
        tree: &mut WidgetTree,
        widget_id: TreeWidgetId,
        domain_state: &mut InteractionDomainState,
        mut text_engine: Option<&mut dyn crate::core::text_engine::TextEngine>,
        origin: FocusRequestOrigin,
    ) {
        if tree.find_node_by_widget_id(widget_id).is_some_and(|node| {
            // Hidden branches cannot receive this focus request.
            if !tree.focus_branch_visible(node) {
                return true;
            }

            // An anchored popover must admit focus within its own current presentation.
            if crate::core::app::anchored_popover::contains(tree, node) && !crate::core::app::anchored_popover::focus_admissible(tree, node) {
                return true;
            }

            // Only the existing popover admission can permit a target outside this frame.
            if !tree.participates_in_frame(node) && !crate::core::app::anchored_popover::focus_admissible(tree, node) {
                return true;
            }

            // Reject collapsed panes and widgets whose effective availability is disabled.
            let widget = tree.node(node).unwrap().widget.as_ref();
            widget
                .as_any()
                .downcast_ref::<crate::widgets::split_pane::SplitPane>()
                .is_some_and(|pane| pane.placement().collapsed)
                || crate::core::widget_availability::effective(widget).is_some_and(|policy| !policy.enabled)
        }) {
            return;
        }

        self.continuous_frames_requested |= domain_state.focus_manager.restore_navigation_cue(tree.concrete_mount(widget_id));
        let previous_focus = domain_state.focus_manager.focused();
        let (old_focus, new_focus) = domain_state.focus_manager.request_focus(widget_id);

        // Only an accepted direct hit retires the former/current focus reveal.
        // Do this before lifecycle delivery so explicit redirects and scroll
        // requests produced by those callbacks retain their ordinary authority.
        if origin == FocusRequestOrigin::PointerHit
            && domain_state.focus_manager.focused() == Some(widget_id)
            && self
                .pending_focus_reveal
                .is_some_and(|pending| Some(pending) == previous_focus || pending == widget_id)
        {
            self.pending_focus_reveal = None;
        }

        // If no change, nothing to do
        if old_focus.is_none() && new_focus.is_none() {
            // SPEC-HAL-326 §12.x INV-F9: Clear pending directional tag even
            // on no-op so a stale tag doesn't leak to a later non-directional
            // request_focus_for_widget call.
            self.pending_focus_entry_direction = None;
            return;
        }

        // SPEC-HAL-328 §15: request the next admitted repaint for the focus change.
        self.continuous_frames_requested = true;

        // INV-FOCUS-ENTRY-SCROLL-NEUTRALITY: When entering focus (old_focus == None),
        // ensure any stale pending_focus_reveal is cleared. This can happen when:
        // 1. Focus was cleared explicitly (via clear_focus)
        // 2. Focus was cleared implicitly (via rebuild_focus_chain when widget left scope)
        // In both cases, the pending reveal is no longer valid.
        if old_focus.is_none() {
            self.pending_focus_reveal = None;
        }

        // Release Capture when focus moves away from a Capture-mode widget
        if old_focus.is_some() && domain_state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture {
            domain_state.keyboard_mode = crate::core::event::KeyboardAuthorityMode::Navigation;
            if let Some(old_id) = old_focus {
                if tree.find_node_by_widget_id(old_id).is_some() {
                    self.invoke_composite_lifecycle(
                        tree,
                        old_id,
                        CompositeLifecycle::CaptureLeave,
                        domain_state,
                        text_engine.as_deref_mut().map(|engine| engine as *mut _),
                        false,
                        false,
                    );
                }
            }
        }

        // Call on_blur on old focused widget
        if let Some(old_id) = old_focus {
            if tree.find_node_by_widget_id(old_id).is_some() {
                self.invoke_composite_lifecycle(
                    tree,
                    old_id,
                    CompositeLifecycle::Blur,
                    domain_state,
                    text_engine.as_deref_mut().map(|engine| engine as *mut _),
                    false,
                    false,
                );
            }
        }

        // Call on_focus on new focused widget
        if let Some(new_id) = new_focus {
            if tree.find_node_by_widget_id(new_id).is_some() {
                self.invoke_composite_lifecycle(
                    tree,
                    new_id,
                    CompositeLifecycle::Focus,
                    domain_state,
                    text_engine.as_deref_mut().map(|engine| engine as *mut _),
                    false,
                    false,
                );
            }

            // INV-FOCUS-ENTRY-SCROLL-NEUTRALITY (SPEC-HAL-038):
            // Focus acquisition MUST NOT mutate scroll state unless an explicit
            // reveal request exists. When old_focus is None (focus entry), there
            // is no prior focus context, so no reveal should occur.
            // Pointer-originated focus entry has zero scroll authority.
            //
            // Only schedule reveal when CHANGING focus (old_focus.is_some()),
            // not when establishing focus for the first time.
            if origin == FocusRequestOrigin::Requested && old_focus.is_some() && domain_state.touch_scroll_source().is_none() {
                self.pending_focus_reveal = Some(new_id);
            }

            // INV-FOCUS-ENTRY-SCROLL-NEUTRALITY: Debug assertion (debug/test builds only)
            // Engine-global invariant: focus entry (old_focus == None) MUST NOT set pending_focus_reveal.
            // This applies to ALL widgets, ALL containers, ALL focus sources.
            // See SPEC-HAL-038 §12.3.
            debug_assert!(
                !(old_focus.is_none() && self.pending_focus_reveal.is_some()),
                "INV-FOCUS-ENTRY-SCROLL-NEUTRALITY violated: pending_focus_reveal was set \
                 when old_focus was None. Focus entry must be scroll-neutral."
            );
        }

        // Focus changes end the previous continuation, even on return to its recipient (SPEC-HAL-131C INV-PROJECTION-KEY-1).
        self.projected_keyboard_target = None;
    }

    /// Requests focus for the caller's target with the direction of focus travel.
    ///
    /// Uses the admission rules of `request_focus_for_widget`. A composite
    /// can use the hint in `on_focus` to choose an internal entry point.
    ///
    /// # Panics
    ///
    /// The wrapper supplies no text engine. A lifecycle callback that calls
    /// `EventContext::text_engine()` panics on this path.
    pub fn request_focus_for_widget_directional(
        &mut self,
        tree: &mut WidgetTree,
        widget_id: TreeWidgetId,
        direction: Direction,
        domain_state: &mut InteractionDomainState,
    ) {
        self.pending_focus_entry_direction = Some(direction);
        self.request_focus_for_widget(tree, widget_id, domain_state);
    }

    /// Requests keyboard Capture for an already focused widget.
    ///
    /// The caller supplies the focused widget and its matching node. Focus is
    /// a caller precondition. The node must participate in the frame and match
    /// the widget identity. Capture eligibility and resident readiness must
    /// also pass before the router sets Capture, calls `on_capture_enter` and
    /// requests a frame.
    ///
    /// # Panics
    ///
    /// The wrapper supplies no text engine. An `on_capture_enter` callback that
    /// calls `EventContext::text_engine()` panics on this path.
    pub fn enter_capture_for_widget(
        &mut self,
        tree: &mut WidgetTree,
        widget_id: TreeWidgetId,
        node_id: crate::core::widget_tree::NodeId,
        domain_state: &mut InteractionDomainState,
    ) {
        self.enter_capture_with_text_engine(tree, widget_id, node_id, domain_state, None);
    }

    pub(crate) fn enter_capture_with_text_engine(
        &mut self,
        tree: &mut WidgetTree,
        widget_id: TreeWidgetId,
        node_id: crate::core::widget_tree::NodeId,
        domain_state: &mut InteractionDomainState,
        mut text_engine: Option<&mut dyn crate::core::text_engine::TextEngine>,
    ) {
        // Capture entry requires this exact eligible, ready widget in the visible frame.
        if !tree.participates_in_frame(node_id)
            || !tree.focus_branch_visible(node_id)
            || !tree
                .node(node_id)
                .is_some_and(|node| node.id == widget_id && node.widget.capture_eligible() && tree.composite_choice_input_ready(node))
        {
            return;
        }

        // Establish Capture before delivering its lifecycle with the current text engine.
        domain_state.keyboard_mode = crate::core::event::KeyboardAuthorityMode::Capture;
        self.invoke_composite_lifecycle(
            tree,
            widget_id,
            CompositeLifecycle::CaptureEnter,
            domain_state,
            text_engine.as_deref_mut().map(|engine| engine as *mut _),
            false,
            false,
        );

        // SPEC-HAL-328 §15: request the next admitted repaint
        // for pointer-initiated capture entry.
        self.continuous_frames_requested = true;
    }

    /// Clears the current focus in the supplied domain.
    ///
    /// When there was a focused widget, the router clears its pending reveal
    /// and releases active keyboard Capture. The old widget, if still live,
    /// receives `on_capture_leave` for that release before `on_blur`.
    ///
    /// # Panics
    ///
    /// The wrapper supplies no text engine. A lifecycle callback that calls
    /// `EventContext::text_engine()` panics on this path.
    pub fn clear_focus(&mut self, tree: &mut WidgetTree, domain_state: &mut InteractionDomainState) {
        self.clear_focus_with_text_engine(tree, domain_state, None);
    }

    pub(crate) fn clear_focus_with_text_engine(
        &mut self,
        tree: &mut WidgetTree,
        domain_state: &mut InteractionDomainState,
        mut text_engine: Option<&mut dyn crate::core::text_engine::TextEngine>,
    ) {
        if let Some(old_id) = domain_state.focus_manager.clear_focus() {
            // Release Capture mode when focus is cleared (e.g. window deactivation)
            if domain_state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture {
                domain_state.keyboard_mode = crate::core::event::KeyboardAuthorityMode::Navigation;
                if tree.find_node_by_widget_id(old_id).is_some() {
                    self.invoke_composite_lifecycle(
                        tree,
                        old_id,
                        CompositeLifecycle::CaptureLeave,
                        domain_state,
                        text_engine.as_deref_mut().map(|engine| engine as *mut _),
                        false,
                        false,
                    );
                }
            }

            // Deliver Blur after any CaptureLeave while the former owner is still mounted.
            if tree.find_node_by_widget_id(old_id).is_some() {
                self.invoke_composite_lifecycle(
                    tree,
                    old_id,
                    CompositeLifecycle::Blur,
                    domain_state,
                    text_engine.as_deref_mut().map(|engine| engine as *mut _),
                    false,
                    false,
                );
            }

            // INV-FOCUS-ENTRY-SCROLL-NEUTRALITY: Clear pending focus reveal when focus is cleared.
            // The reveal target is no longer valid since focus has been cleared.
            self.pending_focus_reveal = None;
        }
    }

    /// Retire the existing focus through its ordinary lifecycle, before any
    /// chain rebuild or focused delivery can silently discard the owner.
    pub(crate) fn retire_hidden_focus(
        &mut self,
        tree: &mut WidgetTree,
        state: &mut InteractionDomainState,
        text_engine: Option<&mut dyn crate::core::text_engine::TextEngine>,
    ) -> bool {
        let hidden = state
            .focus_manager
            .focused()
            .and_then(|owner| tree.find_node_by_widget_id(owner))
            .is_some_and(|node| !tree.focus_branch_visible(node));
        if !hidden {
            return false;
        }

        self.clear_focus_with_text_engine(tree, state, text_engine);
        self.projected_keyboard_target = None;
        self.continuous_frames_requested = true;
        true
    }

    /// Clears focus outside the supplied `modal_root`.
    ///
    /// The modal root itself counts as inside. The caller chooses any
    /// replacement focus after this check.
    ///
    /// # Panics
    ///
    /// Clearing foreign focus supplies no text engine to its lifecycle
    /// callbacks. Calling `EventContext::text_engine()` there panics.
    pub fn enforce_modal_input_boundary(
        &mut self,
        tree: &mut WidgetTree,
        modal_root: crate::core::widget_tree::NodeId,
        domain_state: &mut InteractionDomainState,
    ) {
        self.enforce_modal_input_boundary_with_text_engine(tree, modal_root, domain_state, None);
    }

    pub(crate) fn enforce_modal_input_boundary_with_text_engine(
        &mut self,
        tree: &mut WidgetTree,
        modal_root: crate::core::widget_tree::NodeId,
        domain_state: &mut InteractionDomainState,
        text_engine: Option<&mut dyn crate::core::text_engine::TextEngine>,
    ) {
        if let Some(focused_id) = domain_state.focus_manager.focused() {
            // SPEC-HAL-137B INV-OVL-FOCUS-TRAP-PARITY-1 clears keyboard focus outside the modal input root.
            if !tree.is_descendant_of_node(focused_id, modal_root) {
                self.clear_focus_with_text_engine(tree, domain_state, text_engine);
            }
        }
    }

    /// Checks focus against the active focus scope and requests a target when needed.
    ///
    /// This honors focus left deliberately empty by availability. It also
    /// leaves focus alone when there is no active scope or focus is already
    /// inside it.
    ///
    /// Otherwise the router clears any foreign focus, rebuilds the scope's
    /// focus chain and requests its first candidate, if any.
    ///
    /// # Panics
    ///
    /// The focus wrappers used here supply no text engine. A lifecycle callback
    /// that calls `EventContext::text_engine()` panics on this path.
    pub fn ensure_focus_within_active_scope(&mut self, tree: &mut WidgetTree, domain_state: &mut InteractionDomainState) {
        self.ensure_focus_within_active_scope_with_text_engine(tree, domain_state, None);
    }

    pub(crate) fn ensure_focus_within_active_scope_with_text_engine(
        &mut self,
        tree: &mut WidgetTree,
        domain_state: &mut InteractionDomainState,
        text_engine: Option<&mut dyn crate::core::text_engine::TextEngine>,
    ) {
        // Hidden-focus retirement completes this call before a replacement is chosen.
        if self.retire_hidden_focus(tree, domain_state, text_engine) {
            return;
        }

        // Availability may intentionally keep focus empty.
        if domain_state.focus_manager.availability_keeps_focus_empty() {
            return;
        }

        // Resolve a visible active scope before checking its current focus.
        let Some(scope_root) = domain_state.focus_manager.active_scope() else {
            return;
        };

        if !tree.focus_branch_visible(scope_root) {
            return;
        }

        // Preserve focus inside this scope; clear only an outside owner.
        if let Some(focused_id) = domain_state.focus_manager.focused() {
            if tree.is_descendant_of_node(focused_id, scope_root) {
                return;
            }

            self.clear_focus(tree, domain_state);
        }

        // Choose a replacement from the rebuilt scope-local focus chain.
        domain_state.focus_manager.rebuild_focus_chain(tree, scope_root);
        if let Some(target_id) = domain_state.focus_manager.focus_chain_at(0) {
            self.request_focus_for_widget(tree, target_id, domain_state);
        }
    }

    /// Delivers the Capture-leave notification to the live focused widget.
    ///
    /// The caller changes keyboard mode before notifying. The supplied text
    /// engine is forwarded to the lifecycle callback.
    pub fn notify_capture_leave(
        &mut self,
        tree: &mut WidgetTree,
        domain_state: &mut InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
    ) {
        self.notify_capture_leave_with_availability(tree, domain_state, text_engine, false);
    }

    pub(crate) fn notify_capture_leave_with_availability(
        &mut self,
        tree: &mut WidgetTree,
        domain_state: &mut InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        availability: bool,
    ) {
        let Some(focused_id) = domain_state.focus_manager.focused() else {
            return;
        };
        self.invoke_composite_lifecycle(tree, focused_id, CompositeLifecycle::CaptureLeave, domain_state, Some(text_engine as *mut _), availability, false);
    }

    pub(crate) fn physical_keyboard_capture_owner(tree: &WidgetTree, state: &InteractionDomainState) -> Option<TreeWidgetId> {
        // Physical ownership belongs only to the current focused Capture widget.
        if state.keyboard_mode != crate::core::event::KeyboardAuthorityMode::Capture {
            return None;
        }

        let owner = state.focus_manager.focused()?;
        let node_id = tree.find_node_by_widget_id(owner)?;

        // The focused node must still participate in the visible frame.
        if !tree.participates_in_frame(node_id) || !tree.focus_branch_visible(node_id) {
            return None;
        }

        let node = tree.node(node_id)?;
        (node.widget.capture_eligible() && node.widget.physical_keyboard_capture()).then_some(owner)
    }

    pub(crate) fn interrupt_physical_keyboard_capture(
        &mut self,
        tree: &mut WidgetTree,
        state: &mut InteractionDomainState,
        interruption: crate::core::event::KeyboardCaptureInterruption,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
    ) -> bool {
        let Some(owner) = Self::physical_keyboard_capture_owner(tree, state) else {
            return false;
        };

        // Deliver settlement to the current owner before releasing Capture.
        let node_id = tree.find_node_by_widget_id(owner).expect("live capture owner");
        let tree_ptr = tree as *mut WidgetTree;
        let mut cx = crate::core::widget::EventContext::new(
            owner,
            tree_ptr,
            self.frame_time_ms,
            self.clipboard_ptr(),
            Some(text_engine),
            None,
            false,
            false,
            state.keyboard_mode,
        );

        tree.node_mut(node_id)
            .expect("live capture owner")
            .widget
            .on_keyboard_capture_interrupted(&interruption, &mut cx);

        // Settlement must not request a new Capture or transfer focus.
        assert!(!cx.is_keyboard_capture_requested() && !cx.is_focus_requested(), "PHYSICAL-KEY-INTERRUPTION: settlement cannot recapture or change focus");

        // Release through the existing engine action after the callback has settled.
        self.handle_engine_action(tree, crate::runtime::actions::ActionId::RELEASE_CAPTURE, None, state, text_engine, None);

        true
    }

    // Require a participating target before checking its widget's focusability.
    fn is_widget_focusable(&self, tree: &WidgetTree, widget_id: TreeWidgetId) -> bool {
        if let Some(node_id) = tree
            .find_node_by_widget_id(widget_id)
            .filter(|node| tree.participates_in_frame(*node) && tree.focus_branch_visible(*node))
        {
            if let Some(node) = tree.node(node_id) {
                return node.widget.focusable();
            }
        }
        false
    }

    // Check the hit widget itself before walking its parents.
    fn find_focusable_ancestor(&self, tree: &WidgetTree, widget_id: TreeWidgetId) -> Option<TreeWidgetId> {
        let mut node_id = tree.find_node_by_widget_id(widget_id)?;
        if !tree.focus_branch_visible(node_id) {
            return None;
        }

        loop {
            let node = tree.node(node_id)?;

            if node.widget.focusable() {
                return Some(node.id);
            }

            node_id = node.parent?;
        }
    }

    fn widget_exists(&self, tree: &WidgetTree, widget_id: TreeWidgetId) -> bool {
        tree.find_node_by_widget_id(widget_id).is_some()
    }

    // Activation takes the remembered ID once, even if an existing focus,
    // an active scope or a missing or ineligible target prevents a request.
    fn try_restore_focus(&mut self, tree: &mut WidgetTree, domain_state: &mut InteractionDomainState) {
        let Some(last_focus) = domain_state.focus_manager.take_last_focus() else {
            return;
        };

        if domain_state.focus_manager.focused().is_some() {
            return;
        }

        if domain_state.focus_manager.active_scope().is_some() {
            return;
        }

        if !self.widget_exists(tree, last_focus) {
            return;
        }

        if !self.is_widget_focusable(tree, last_focus) {
            return;
        }

        self.request_focus_for_widget(tree, last_focus, domain_state);
    }

    /// Requests a Tab target in the active focus scope or the supplied `root`.
    ///
    /// Without focus, it looks for focusable targets whose screen-space
    /// bounds intersect `root`'s viewport. It requests the first in screen
    /// order (`y`, then `x`), or the last when `reverse` is `true`.
    ///
    /// With existing focus or no visible entry target, it uses the rebuilt
    /// focus chain. This helper's next and previous steps wrap at either end.
    /// Returns `true` when it requests a target, even for an unchanged or
    /// refused focus request.
    ///
    /// # Panics
    ///
    /// Focus requests have the text-engine limitation of [`Self::request_focus_for_widget`].
    pub fn handle_tab_navigation(
        &mut self,
        tree: &mut WidgetTree,
        root: crate::core::widget_tree::NodeId,
        reverse: bool,
        domain_state: &mut InteractionDomainState,
    ) -> bool {
        self.retire_hidden_focus(tree, domain_state, None);
        // SPEC-HAL-038 Stage 3: Use active scope as effective root if present
        let effective_root = domain_state.focus_manager.active_scope().unwrap_or(root);

        // INV-FOCUS-VIEWPORT-ENTRY: Check if this is focus entry (no current focus)
        let is_focus_entry = domain_state.focus_manager.focused().is_none();

        if is_focus_entry {
            // Focus entry: use viewport-aware selection
            //
            // INV-FOCUS-COORDSPACE: Use the ACTUAL ROOT's rect as viewport (window bounds),
            // not the effective_root (focus scope). The viewport must be in screen space.
            // SPEC-HAL-141: Use getter for private geometry field
            let viewport = tree.get_absolute_paint_rect(root).unwrap_or_default();

            // Navigation does not use focus memory. On focus entry, use
            // viewport-aware selection inside the current effective root.
            if let Some(target_id) = domain_state.focus_manager.first_visible_focusable(tree, effective_root, viewport, reverse) {
                self.request_focus_for_widget(tree, target_id, domain_state);
                return true;
            }

            // Fallback: no visible focusables, use tree-order.
            domain_state.focus_manager.rebuild_focus_chain(tree, root);
            let target = if reverse { domain_state.focus_manager.tab_prev() } else { domain_state.focus_manager.tab_next() };
            if let Some(target_id) = target {
                self.request_focus_for_widget(tree, target_id, domain_state);
                return true;
            }
            return false;
        }

        // Focus traversal: use existing tree-order navigation
        // Rebuild focus chain before navigation
        // SPEC-HAL-038 Stage 3: rebuild_focus_chain uses active_scope() as
        // effective root if a scope is active
        domain_state.focus_manager.rebuild_focus_chain(tree, root);

        // Get next/prev target
        let target = if reverse { domain_state.focus_manager.tab_prev() } else { domain_state.focus_manager.tab_next() };

        // If we have a target, focus it
        if let Some(target_id) = target {
            self.request_focus_for_widget(tree, target_id, domain_state);
            true
        } else {
            // No focusable widgets
            false
        }
    }

    // ========================================================================
    // SPEC-HAL-038 Stage 3: Focus Scope Management
    // ========================================================================

    /// Pushes `scope_root` onto this domain's focus-scope stack.
    ///
    /// The root becomes active for subsequent navigation. The caller handles
    /// any initial focus placement.
    pub fn push_focus_scope(&mut self, scope_root: crate::core::widget_tree::NodeId, domain_state: &mut InteractionDomainState) {
        domain_state.focus_manager.push_scope(scope_root);
        tracing::debug!("SPEC-HAL-038 Stage 4: Pushed focus scope, stack depth={}", domain_state.focus_manager.scope_depth());
    }

    /// Pops the active focus scope, if present.
    ///
    /// Clears focus for a strict descendant of the removed root. It clears
    /// hover independently when the hovered widget is the root or a descendant.
    /// The caller handles any focus restoration.
    ///
    /// # Panics
    ///
    /// Clearing focus has the text-engine limitation of [`Self::clear_focus`].
    pub fn pop_focus_scope(&mut self, tree: &mut WidgetTree, domain_state: &mut InteractionDomainState) {
        // Check if focus/hover was inside the scope before popping
        let (should_clear_focus, should_clear_hover) = if let Some(scope_root) = domain_state.focus_manager.active_scope() {
            let focus_in_scope = domain_state.focus_manager.is_focused_in_scope(tree, scope_root);
            let hover_in_scope = domain_state.hovered_widget.map(|h| tree.is_descendant_of_node(h, scope_root)).unwrap_or(false);
            (focus_in_scope, hover_in_scope)
        } else {
            (false, false)
        };

        // Pop the scope
        if let Some(popped) = domain_state.focus_manager.pop_scope() {
            tracing::debug!("SPEC-HAL-038 Stage 3/7: Popped focus scope {:?}, clear_focus={}, clear_hover={}", popped, should_clear_focus, should_clear_hover);

            // Clear focus if it was inside the popped scope
            if should_clear_focus {
                self.clear_focus(tree, domain_state);
            }

            // SPEC-HAL-038 Stage 7: Clear hover if it was inside the popped scope
            if should_clear_hover {
                self.clear_hover(tree, domain_state);
            }
        }
    }

    /// Rebuilds the scope stack from mounted modal nodes supplied bottom to top.
    ///
    /// Keeps existing nodes whose widgets return `true` from
    /// `is_focus_scope()`, in the supplied order. Clears focus only if the
    /// focused widget was a strict descendant of the previous active root
    /// and the filtered stack is empty.
    ///
    /// Hover cleanup on a pop belongs to [`Self::pop_focus_scope`].
    /// [`Self::ensure_focus_within_active_scope`] checks focus placement separately.
    ///
    /// # Panics
    ///
    /// Clearing focus has the text-engine limitation of [`Self::clear_focus`].
    pub fn sync_focus_scopes(&mut self, tree: &mut WidgetTree, modal_nodes: &[crate::core::widget_tree::NodeId], domain_state: &mut InteractionDomainState) {
        // Early exit: no modals and no existing scopes means nothing to sync
        if modal_nodes.is_empty() && domain_state.focus_manager.scope_depth() == 0 {
            return;
        }

        // Track if focus was in the old scope stack
        let old_focused_in_scope = if let Some(scope_root) = domain_state.focus_manager.active_scope() {
            domain_state.focus_manager.is_focused_in_scope(tree, scope_root)
        } else {
            false
        };

        // Clear old scopes
        while domain_state.focus_manager.pop_scope().is_some() {}

        // SPEC-HAL-038 Stage 4: Filter to only nodes that are actual focus scopes
        let scope_nodes = tree.filter_focus_scopes(modal_nodes);

        // Push new scopes (bottom-to-top order)
        for node in &scope_nodes {
            domain_state.focus_manager.push_scope(*node);
        }

        // SPEC-HAL-038 Stage 4: Clear focus when leaving all scopes
        // If focus was inside a scope and now there are no scopes, clear focus.
        // This ensures that when a modal closes, focus doesn't remain on a widget
        // that was inside the modal.
        if old_focused_in_scope && scope_nodes.is_empty() {
            self.clear_focus(tree, domain_state);
        }

        tracing::debug!("SPEC-HAL-038 Stage 4: Synced focus scopes, candidates={}, actual={}", modal_nodes.len(), scope_nodes.len());
    }

    // ========================================================================
    // SPEC-HAL-038 Stage 5: ESC Focus Reset
    // SPEC-HAL-128 Stage 4: ESC Cancellation (INV-PC4)
    // ========================================================================

    /// Handles Escape for pointer cancellation and focus-scope exit.
    ///
    /// Cancels active gesture sessions and pointer captures in this domain.
    /// A committed direct native window move or resize exempts the mouse.
    /// Other pointers remain cancellable.
    ///
    /// With nothing to cancel, pops the active focus scope if present. It
    /// returns `true` for cancellation or a pop. Otherwise it returns `false`
    /// and retains focus. Key routing handles keyboard Capture release and
    /// any residual Escape behavior separately.
    ///
    /// # Panics
    ///
    /// Popping a scope has the focus-callback limitation of [`Self::pop_focus_scope`].
    pub fn handle_escape(&mut self, tree: &mut WidgetTree, domain_state: &mut InteractionDomainState) -> bool {
        // INV-PC-NATIVE-DIRECT: a committed direct operation is not an
        // Escape-cancellable widget transaction. Other pointers and ordinary
        // Escape handling retain their existing authority.
        if domain_state.native_geometry.as_ref().is_some_and(|owner| owner.committed(PointerId::MOUSE)) {
            let mut pointers: std::collections::HashSet<_> = domain_state.gesture_registry.active_pointers().into_iter().collect();
            pointers.extend(domain_state.pointer_capture_manager.active_pointers());
            pointers.remove(&PointerId::MOUSE);
            if !pointers.is_empty() {
                for pointer in pointers {
                    self.cancel_pointer_session_with_tree(tree, pointer, CancellationReason::Escape, domain_state);
                }
                return true;
            }
            if domain_state.focus_manager.active_scope().is_some() {
                self.pop_focus_scope(tree, domain_state);
                return true;
            }
            return false;
        }
        // SPEC-HAL-128 Stage 6 INV-PC4: First, check if ANY active gesture sessions or captures exist
        // Escape is an intentional global override that cancels ALL pointers.
        let has_any_session = !domain_state.gesture_registry.active_pointers().is_empty();
        let has_any_capture = !domain_state.pointer_capture_manager.active_pointers().is_empty();

        if has_any_session || has_any_capture {
            // SPEC-HAL-128 Stage 6/8: Cancel ALL pointer sessions with callbacks
            self.cancel_all_pointer_sessions_with_tree(tree, CancellationReason::Escape, domain_state);
            tracing::debug!("SPEC-HAL-128 Stage 6: ESC cancelled ALL pointer sessions (had_sessions={}, had_captures={})", has_any_session, has_any_capture);
            return true;
        }

        // If a scope is active, pop it
        if domain_state.focus_manager.active_scope().is_some() {
            self.pop_focus_scope(tree, domain_state);
            tracing::debug!("SPEC-HAL-038 Stage 5: ESC popped focus scope");
            return true;
        }

        // Root Navigation retains focus. The qualified App residual cutoff
        // offers row dismissal, then presentation-only cue dismissal.
        false
    }

    /// HAL-328: residual operations on the exact current focused mount.
    /// App calls this only after its existing structural Escape path declines.
    pub(crate) fn settle_focused_residual_escape(
        &mut self,
        tree: &mut WidgetTree,
        input: &crate::core::event::SessionQualifiedInput,
        root: NodeId,
        state: &mut InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
        facts: Option<RelativePointerWindowFacts>,
    ) -> bool {
        // Only an unreserved, non-repeat Escape reaches residual qualification.
        let FusedInputEvent::KeyDown {
            key_code: KeyCode::Escape,
            modifiers,
            repeat: false,
            reservation: None,
            ..
        } = input.event()
        else {
            return false;
        };

        // Require Navigation policy/mode, no competing owner and matching window facts.
        if *modifiers != Modifiers::default()
            || input.is_replayed()
            || input.registered_global_shortcut().is_some()
            || state.ui_interaction_policy() != crate::core::event::UiInteractionPolicy::NavigationAndCapture
            || state.keyboard_mode != KeyboardAuthorityMode::Navigation
            || state.focus_manager.active_scope().is_some()
            || !state.gesture_registry.active_pointers().is_empty()
            || !state.pointer_capture_manager.active_pointers().is_empty()
            || state.pointer_capture.captured_widget.is_some()
            || state.relative_pointer_authority.as_ref().is_some_and(|authority| authority.active().is_some())
            || facts.is_some_and(|facts| {
                facts.window_id != input.event().window_id()
                    || facts.focused_window_id != Some(facts.window_id)
                    || facts.interaction_domain_id != state.focus_manager.interaction_domain_id()
            })
        {
            return false;
        }

        // Resolve the concrete focused occurrence before offering residual work.
        let Some(mount) = state.focus_manager.focused_mount(tree) else {
            return false;
        };
        let owner = mount.owner();
        let Some(node_id) = tree.find_node_by_widget_id(owner) else {
            return false;
        };

        // Revalidate this occurrence's root, visibility, readiness and availability.
        if !mount.is_live()
            || !tree.is_descendant_of_node(owner, root)
            || !tree.focus_branch_visible(node_id)
            || !tree.composite_presentation_visible(node_id)
            || !tree.node(node_id).is_some_and(|node| {
                node.widget.focusable()
                    && tree.composite_choice_input_ready(node)
                    && crate::core::widget_availability::effective(node.widget.as_ref()).is_none_or(|availability| availability.enabled)
            })
        {
            return false;
        }

        // Offer row dismissal once; only an unhandled result may hide the navigation cue.
        self.enter_phase(InputPipelinePhase::Routing, PointerId::MOUSE, "residual_row_escape");
        let handled = self.dispatch_widget_input(
            tree,
            owner,
            None,
            EventPhase::Target,
            PointerRouteOrigin::Regular,
            Some(text_engine as *mut _),
            state,
            animation,
            WidgetInput::ClearRowSelectionOnEscape,
        );
        self.exit_phase(InputPipelinePhase::Routing, PointerId::MOUSE, "residual_row_escape");

        handled || state.focus_manager.dismiss_navigation_cue(mount)
    }

    // ========================================================================
    // SPEC-HAL-038 Stage 5: Directional Navigation
    // ========================================================================

    /// Requests focus by spatial direction within the active scope or `root`.
    ///
    /// If focus is empty after rebuilding the chain, requests its first
    /// candidate, if any. From a focused widget, the search accepts candidates
    /// whose paint bounds lie beyond its edge in the travel direction. Edges
    /// may touch.
    ///
    /// Candidates rank by center distance along the travel axis, then by
    /// perpendicular center distance. A difference of `1.0` or less ties on
    /// either axis. Remaining ties follow focus-chain order.
    ///
    /// Returns `true` when it requests a target. With no candidate in the
    /// travel direction, it returns `false`. Key routing resolves
    /// tree-structured navigation separately.
    ///
    /// # Panics
    ///
    /// Focus requests have the text-engine limitation of [`Self::request_focus_for_widget`].
    pub fn navigate_directional(
        &mut self,
        tree: &mut WidgetTree,
        root: crate::core::widget_tree::NodeId,
        direction: Direction,
        domain_state: &mut InteractionDomainState,
    ) -> bool {
        self.retire_hidden_focus(tree, domain_state, None);

        // Rebuild focus chain (respects active scope)
        domain_state.focus_manager.rebuild_focus_chain(tree, root);

        // Get current focused widget
        let Some(focused_id) = domain_state.focus_manager.focused() else {
            // SPEC-HAL-328 §8.5: arrows with no focused widget enter at
            // the first focusable widget in the current scope.
            if let Some(target_id) = domain_state.focus_manager.tab_next() {
                self.request_focus_for_widget(tree, target_id, domain_state);
                return true;
            }
            return false;
        };

        // Get focused widget's absolute rect
        // SPEC-HAL-141: Use getter for private geometry field
        let Some(focused_node_id) = tree.find_node_by_widget_id(focused_id) else {
            return false;
        };

        let focused_rect = tree.get_absolute_paint_rect(focused_node_id).unwrap_or_default();

        // SPEC-HAL-328 §8.1: edge-based directional filtering. A candidate
        // qualifies only if its leading edge in the search direction lies on
        // the far side of the focused widget's trailing edge.
        let focused_left = focused_rect.x;
        let focused_right = focused_rect.x + focused_rect.width;
        let focused_top = focused_rect.y;
        let focused_bottom = focused_rect.y + focused_rect.height;
        let focused_center_x = focused_rect.x + focused_rect.width / 2.0;
        let focused_center_y = focused_rect.y + focused_rect.height / 2.0;

        // Collect directional candidates from the current scope-local focus chain.
        let mut candidates: Vec<(TreeWidgetId, f32, f32, usize)> = Vec::new();

        for (idx, &candidate_id) in domain_state.focus_manager.focus_chain().iter().enumerate() {
            if candidate_id == focused_id {
                continue;
            }

            let Some(node_id) = tree.find_node_by_widget_id(candidate_id) else {
                continue;
            };

            let rect = tree.get_absolute_paint_rect(node_id).unwrap_or_default();
            let cand_left = rect.x;
            let cand_right = rect.x + rect.width;
            let cand_top = rect.y;
            let cand_bottom = rect.y + rect.height;
            let center_x = rect.x + rect.width / 2.0;
            let center_y = rect.y + rect.height / 2.0;

            // Filter by facing edges before ranking centers.
            let in_direction = match direction {
                Direction::Up => cand_bottom <= focused_top,
                Direction::Down => cand_top >= focused_bottom,
                Direction::Left => cand_right <= focused_left,
                Direction::Right => cand_left >= focused_right,
            };

            if in_direction {
                candidates.push((candidate_id, center_x, center_y, idx));
            }
        }

        // No geometric candidate means no directional replacement.
        if candidates.is_empty() {
            return false;
        }

        // Rank centers by travel, perpendicular distance and DFS order using the existing tie bands.
        candidates.sort_by(|a, b| {
            let (_, ax, ay, a_idx) = *a;
            let (_, bx, by, b_idx) = *b;

            match direction {
                Direction::Up | Direction::Down => {
                    // Primary: travel distance (y, minimize)
                    let travel_a = (ay - focused_center_y).abs();
                    let travel_b = (by - focused_center_y).abs();

                    if (travel_a - travel_b).abs() > 1.0 {
                        return travel_a.partial_cmp(&travel_b).unwrap();
                    }

                    // Tiebreaker: perpendicular distance (x, minimize)
                    let perp_a = (ax - focused_center_x).abs();
                    let perp_b = (bx - focused_center_x).abs();

                    if (perp_a - perp_b).abs() > 1.0 {
                        return perp_a.partial_cmp(&perp_b).unwrap();
                    }
                }
                Direction::Left | Direction::Right => {
                    // Primary: travel distance (x, minimize)
                    let travel_a = (ax - focused_center_x).abs();
                    let travel_b = (bx - focused_center_x).abs();

                    if (travel_a - travel_b).abs() > 1.0 {
                        return travel_a.partial_cmp(&travel_b).unwrap();
                    }

                    // Tiebreaker: perpendicular distance (y, minimize)
                    let perp_a = (ay - focused_center_y).abs();
                    let perp_b = (by - focused_center_y).abs();

                    if (perp_a - perp_b).abs() > 1.0 {
                        return perp_a.partial_cmp(&perp_b).unwrap();
                    }
                }
            }

            // Final tiebreaker: DFS order
            a_idx.cmp(&b_idx)
        });

        // Focus the best candidate
        let (target_id, _, _, _) = candidates[0];
        self.request_focus_for_widget_directional(tree, target_id, direction, domain_state);

        tracing::debug!("SPEC-HAL-038 Stage 5: Directional {:?} from {:?} to {:?}", direction, focused_id.0, target_id.0);

        true
    }

    // Find a directional target through the tree structure. The caller decides
    // whether a miss can fall back to spatial navigation.
    fn navigate_tree_structured(tree: &WidgetTree, focused_id: TreeWidgetId, direction: Direction) -> Option<TreeWidgetId> {
        let focused_node_id = tree.find_node_by_widget_id(focused_id)?;

        // SPEC-HAL-326 §3.5 / INV-FNAV-6 (v2): Sibling entry uses spatial
        // scoring against the focused widget's rect — directional edge
        // gap primary, perpendicular distance (sticky cursor) tiebreaker.
        // The full rect is propagated to navigate_sibling and
        // navigate_exit_container so the spatial pick has both the
        // crossing edge and the sticky cursor reference.
        let focused_rect = tree.get_absolute_paint_rect(focused_node_id).unwrap_or_default();

        // Walk up from focused widget to find the nearest
        // ancestor with a layout_axis
        let (container_node_id, container_axis) = find_axis_container(tree, focused_node_id)?;

        // Determine if direction is along or across the axis
        let along_axis = match (container_axis, direction) {
            (Axis::Horizontal, Direction::Left | Direction::Right) => true,
            (Axis::Vertical, Direction::Up | Direction::Down) => true,
            _ => false,
        };

        if along_axis {
            // Navigate within container: next/prev sibling
            navigate_sibling(tree, container_node_id, focused_node_id, direction, focused_rect).or_else(|| {
                // At container boundary: exit to parent
                navigate_exit_container(tree, container_node_id, direction, focused_rect)
            })
        } else {
            // Navigate across container: exit to parent
            navigate_exit_container(tree, container_node_id, direction, focused_rect)
        }
    }

    // ========================================================================
    // SPEC-HAL-038 Stage 6: Keyboard Activation
    // ========================================================================

    /// Delivers keyboard activation to the focused widget if it participates
    /// in the frame and accepts keyboard activation.
    ///
    /// Returns `true` if `on_keyboard_activate` ran. This reports delivery only.
    /// The application owns the outcome. The callback receives the optional
    /// animation context and sees `None` from `EventContext::keyboard_activation_key()`.
    /// Any continuous frame request from the callback reaches the router.
    ///
    /// # Panics
    ///
    /// This path supplies no text engine. Calling `EventContext::text_engine()`
    /// in the callback panics.
    pub fn activate_focused_widget(
        &mut self,
        tree: &mut WidgetTree,
        domain_state: &mut InteractionDomainState,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
    ) -> bool {
        self.activate_focused_widget_with_key(tree, domain_state, animation, None)
    }

    fn activate_focused_widget_with_key(
        &mut self,
        tree: &mut WidgetTree,
        domain_state: &mut InteractionDomainState,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
        activation_key: Option<&KeyEvent>,
    ) -> bool {
        use crate::core::widget::EventContext;

        self.retire_hidden_focus(tree, domain_state, None);

        // Get currently focused widget
        let Some(focused_id) = domain_state.focus_manager.focused() else {
            return false;
        };

        // Resolve to NodeId
        let Some(node_id) = tree.find_node_by_widget_id(focused_id) else {
            return false;
        };

        // Check if widget accepts keyboard activation (immutable borrow first)
        let accepts = tree.participates_in_frame(node_id) && tree.node(node_id).is_some_and(|n| n.widget.accepts_keyboard_activation());

        if !accepts {
            return false;
        }

        // Call on_keyboard_activate (mutable borrow)
        let tree_ptr = tree as *mut WidgetTree;
        let clipboard_ptr = self.clipboard_ptr();
        if let Some(node) = tree.node_mut(node_id) {
            let mut cx = EventContext::new(
                focused_id,
                tree_ptr,
                self.frame_time_ms,
                clipboard_ptr,
                None,      // INV-TEXT-GEOM-PHASE: text_engine not needed for lifecycle callbacks
                animation, // SPEC-HAL-021 Stage 4: animation capability for press-pulse feedback
                false,     // Capture not relevant for lifecycle callbacks
                false,     // SPEC-HAL-268: Not relevant for lifecycle callbacks
                domain_state.keyboard_mode,
            );
            cx.set_keyboard_activation_key(activation_key);
            node.widget.on_keyboard_activate(&mut cx);
            // Propagate continuous-frames request from the widget so the
            // visual update lands on the same frame as the activation.
            if cx.continuous_frames_requested() {
                self.continuous_frames_requested = true;
            }
            tracing::debug!("SPEC-HAL-038 Stage 6: Activated TreeWidgetId({:?}) via keyboard", focused_id.0);
            return true;
        }

        false
    }

    // ========================================================================
    // SPEC-HAL-176: Engine Action Dispatch
    // ========================================================================

    /// Dispatches an already resolved engine action without an original key fact.
    ///
    /// Tab and vertical focus navigation require `root`. Left and Right yield
    /// to ordinary widget routing. Up and Down also yield for a qualified
    /// vertical `TabBar`. `EXIT_SCOPE` uses [`Self::handle_escape`].
    ///
    /// After checking resident editor readiness, `ENTER_WIDGET` prefers
    /// Capture to activation. A scope declaration alone yields no action
    /// here. `ACTIVATE` on a `DropdownMenu` delegates to entry when focus is
    /// at or within `root` in Navigation under `NavigationAndCapture`.
    ///
    /// Returns `true` for an action handled here, including `RELEASE_CAPTURE`
    /// in Navigation. `false` covers deliberate fallthrough, unsupported
    /// actions, and unavailable targets. Capture entry and release forward
    /// the supplied text engine to their lifecycle callbacks.
    ///
    /// # Panics
    ///
    /// Callbacks without a text engine panic if they call
    /// `EventContext::text_engine()`. See [`Self::activate_focused_widget`],
    /// [`Self::request_focus_for_widget`] and [`Self::handle_escape`] for
    /// activation and focus callback limits.
    pub fn handle_engine_action(
        &mut self,
        tree: &mut WidgetTree,
        action_id: crate::runtime::actions::ActionId,
        root: Option<crate::core::widget_tree::NodeId>,
        domain_state: &mut InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
    ) -> bool {
        self.handle_engine_action_with_key(tree, action_id, root, domain_state, text_engine, animation, None)
    }

    pub(crate) fn handle_engine_action_with_key(
        &mut self,
        tree: &mut WidgetTree,
        action_id: crate::runtime::actions::ActionId,
        root: Option<crate::core::widget_tree::NodeId>,
        domain_state: &mut InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
        activation_key: Option<&KeyEvent>,
    ) -> bool {
        self.handle_engine_action_with_cause(tree, action_id, root, domain_state, text_engine, animation, activation_key, false)
    }

    pub(crate) fn handle_structural_capture_escape(
        &mut self,
        tree: &mut WidgetTree,
        root: Option<NodeId>,
        domain_state: &mut InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
    ) -> bool {
        self.handle_engine_action_with_cause(tree, crate::runtime::actions::ActionId::RELEASE_CAPTURE, root, domain_state, text_engine, animation, None, true)
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_engine_action_with_cause(
        &mut self,
        tree: &mut WidgetTree,
        action_id: crate::runtime::actions::ActionId,
        root: Option<NodeId>,
        domain_state: &mut InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
        activation_key: Option<&KeyEvent>,
        structural_escape: bool,
    ) -> bool {
        use crate::{core::event::KeyboardAuthorityMode, runtime::actions::ActionId};

        // Resolve current focus before selecting an engine-owned keyboard transition.
        self.retire_hidden_focus(tree, domain_state, Some(&mut *text_engine));
        let focused_id = domain_state.focus_manager.focused();

        // HAL-420: only the actual qualified vertical selector yields the
        // existing Up/Down admission to the original widget route.
        if matches!(action_id, ActionId::FOCUS_UP | ActionId::FOCUS_DOWN)
            && domain_state.keyboard_mode == KeyboardAuthorityMode::Navigation
            && domain_state.ui_interaction_policy() == crate::core::event::UiInteractionPolicy::NavigationAndCapture
            && focused_id.zip(root).is_some_and(|(owner, root)| {
                tree.find_node_by_widget_id(owner).is_some_and(|node| {
                    tree.is_descendant_or_same(node, root)
                        && tree.participates_in_frame(node)
                        && tree
                            .node(node)
                            .and_then(|node| node.widget.as_any().downcast_ref::<crate::widgets::tab_bar::TabBar>())
                            .is_some_and(|bar| bar.axis() == crate::core::layout::Axis::Vertical && bar.navigation_enabled())
                })
            })
        {
            return false;
        }

        match action_id {
            ActionId::FOCUS_NEXT => {
                if let Some(root_id) = root {
                    self.handle_tab_navigation(tree, root_id, false, domain_state)
                } else {
                    false
                }
            }
            ActionId::FOCUS_PREV => {
                if let Some(root_id) = root {
                    self.handle_tab_navigation(tree, root_id, true, domain_state)
                } else {
                    false
                }
            }
            ActionId::ACTIVATE => {
                // Command-menu activation enters its existing popup Capture lifecycle.
                let command_menu = focused_id
                    .and_then(|owner| tree.find_node_by_widget_id(owner))
                    .and_then(|node| tree.node(node))
                    .is_some_and(|node| node.widget.as_any().is::<crate::widgets::dropdown_menu::DropdownMenu>());

                if command_menu {
                    let eligible = domain_state.ui_interaction_policy() == crate::core::event::UiInteractionPolicy::NavigationAndCapture
                        && domain_state.keyboard_mode == KeyboardAuthorityMode::Navigation
                        && focused_id.zip(root).is_some_and(|(owner, root)| tree.is_descendant_of_node(owner, root));

                    // Admission needs ordinary Navigation policy and the focused input-root owner.
                    if !eligible {
                        return false;
                    }

                    self.handle_engine_action_with_key(tree, ActionId::ENTER_WIDGET, root, domain_state, text_engine, animation, activation_key)
                } else {
                    self.activate_focused_widget_with_key(tree, domain_state, animation, activation_key)
                }
            }
            ActionId::EXIT_SCOPE => self.handle_escape(tree, domain_state),
            ActionId::ENTER_WIDGET => {
                // Resolve the actual focused node before reading interaction declarations.
                let Some(focused_id) = domain_state.focus_manager.focused() else {
                    return false;
                };

                let Some(node_id) = tree.find_node_by_widget_id(focused_id) else {
                    return false;
                };

                // Read widget declarations (immutable borrow)
                let (is_capture, is_activate, _is_scope) = {
                    let Some(node) = tree.node(node_id) else {
                        return false;
                    };

                    if !tree.composite_choice_input_ready(node) {
                        return false;
                    }

                    (node.widget.capture_eligible(), node.widget.accepts_keyboard_activation(), node.widget.defines_focus_scope())
                };

                if is_capture {
                    // Enter capture mode
                    domain_state.keyboard_mode = KeyboardAuthorityMode::Capture;
                    domain_state.focus_manager.restore_navigation_cue(tree.concrete_mount(focused_id));

                    // Notify widget it entered Capture
                    self.invoke_composite_lifecycle(
                        tree,
                        focused_id,
                        CompositeLifecycle::CaptureEnter,
                        domain_state,
                        Some(text_engine as *mut _),
                        false,
                        false,
                    );

                    // SPEC-HAL-328 §15: request the next admitted repaint
                    // for this mode transition.
                    self.continuous_frames_requested = true;
                    tracing::debug!("SPEC-HAL-176: Entered Capture mode for widget {:?}", focused_id);

                    return true;
                }

                // Activation-only controls use the ordinary activation path instead of Capture.
                if is_activate {
                    // SPEC-HAL-328 §3.1 + §3.3: non-capturable widget with
                    // accepts_keyboard_activation() → fire activation.
                    return self.activate_focused_widget_with_key(tree, domain_state, animation, activation_key);
                }

                // A scope declaration alone does not push a scope on this path.
                false
            }
            ActionId::RELEASE_CAPTURE => {
                if domain_state.keyboard_mode == KeyboardAuthorityMode::Capture {
                    domain_state.keyboard_mode = KeyboardAuthorityMode::Navigation;

                    // Only structural Escape supplies this distinct Capture-leave cause.
                    if structural_escape {
                        if let Some(owner) = domain_state.focus_manager.focused() {
                            self.invoke_composite_lifecycle(
                                tree,
                                owner,
                                CompositeLifecycle::CaptureLeaveEscape,
                                domain_state,
                                Some(text_engine as *mut _),
                                false,
                                false,
                            );
                        }
                    } else {
                        self.notify_capture_leave(tree, domain_state, text_engine);
                    }
                }

                // SPEC-HAL-328 §15: request the next admitted repaint
                // for this mode transition.
                self.continuous_frames_requested = true;
                tracing::debug!("SPEC-HAL-176: Released capture, returned to Navigation mode");

                true
            }
            ActionId::FOCUS_LEFT => {
                // Widget-first: always fall through to route_input_event.
                // The widget gets Left first (tab switching, slider values,
                // cursor movement). If widget returns false, tree navigation
                // runs in the route_input_event fallback path.
                false
            }
            ActionId::FOCUS_RIGHT => false,
            ActionId::FOCUS_UP => {
                if let Some(root_id) = root {
                    let tree_nav = focused_id.and_then(|fid| Self::navigate_tree_structured(tree, fid, Direction::Up));

                    if let Some(target) = tree_nav {
                        self.request_focus_for_widget_directional(tree, target, Direction::Up, domain_state);
                        true
                    } else {
                        self.navigate_directional(tree, root_id, Direction::Up, domain_state)
                    }
                } else {
                    false
                }
            }
            ActionId::FOCUS_DOWN => {
                if let Some(root_id) = root {
                    let tree_nav = focused_id.and_then(|fid| Self::navigate_tree_structured(tree, fid, Direction::Down));

                    if let Some(target) = tree_nav {
                        self.request_focus_for_widget_directional(tree, target, Direction::Down, domain_state);
                        true
                    } else {
                        self.navigate_directional(tree, root_id, Direction::Down, domain_state)
                    }
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    // ========================================================================
    // SPEC-HAL-038 Stage 7: Hover Lifecycle
    // ========================================================================

    /// Updates the hover target stored in the supplied domain.
    ///
    /// Filters out effectively disabled targets. With an active focus scope,
    /// the target must resolve to its root or a descendant. Without a scope,
    /// an unresolved ID can become the stored target.
    ///
    /// When the resulting ID changes, sends `on_hover_leave` to the live old
    /// widget and then `on_hover_enter` to the live new widget. Each notified
    /// widget is marked paint dirty before the effective ID is stored.
    ///
    /// A dispatched leave takes the optional animation context even if the
    /// callback leaves it unused. Enter receives it only if no leave ran.
    ///
    /// # Panics
    ///
    /// Hover callbacks receive no text engine. Calling
    /// `EventContext::text_engine()` in either callback panics.
    pub fn update_hover(
        &mut self,
        tree: &mut WidgetTree,
        new_hovered: Option<TreeWidgetId>,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
        domain_state: &mut InteractionDomainState,
    ) {
        use crate::core::widget::EventContext;

        // Filter targets disabled by effective availability.
        let new_hovered = new_hovered.filter(|owner| {
            !tree
                .find_node_by_widget_id(*owner)
                .and_then(|node| tree.node(node))
                .and_then(|node| crate::core::widget_availability::effective(node.widget.as_ref()))
                .is_some_and(|policy| !policy.enabled)
        });

        // Constrain the availability-filtered target to the current focus scope.
        let effective_new = if let Some(widget_id) = new_hovered {
            if let Some(scope_root) = domain_state.focus_manager.active_scope() {
                // Check if widget is descendant of scope root
                if !tree.is_descendant_of_node(widget_id, scope_root) {
                    None // Outside scope, hover clears
                } else {
                    Some(widget_id)
                }
            } else {
                Some(widget_id) // No active scope, allow any widget
            }
        } else {
            None
        };

        // No change
        if domain_state.hovered_widget == effective_new {
            return;
        }

        let tree_ptr = tree as *mut WidgetTree;
        let clipboard_ptr = self.clipboard_ptr();

        // Leaving a live widget takes the animation slot before enter,
        // even if the leave callback never uses it.
        let mut animation = animation;

        // Fire on_hover_leave on previous
        // SPEC-HAL-021 Stage 4: Inject animation capability for on_hover_leave
        if let Some(old_id) = domain_state.hovered_widget {
            if let Some(node_id) = tree.find_node_by_widget_id(old_id) {
                // A hidden rail can be observed while the actual hover target
                // is a descendant. Retire that observation when leaving its subtree.
                let mut ancestor = tree.node(node_id).and_then(|node| node.parent);
                while let Some(id) = ancestor {
                    // Stop where the new target still belongs to this ancestor's subtree.
                    if effective_new.is_some_and(|owner| tree.is_descendant_of_node(owner, id)) {
                        break;
                    }

                    // Resolve this ancestor before clearing any owner-local hover state.
                    let Some(node) = tree.node_mut(id) else {
                        break;
                    };

                    // Retain the next ancestor before settling the current hover owners.
                    ancestor = node.parent;
                    let rail_changed = node
                        .widget
                        .as_any_mut()
                        .downcast_mut::<ScrollArea>()
                        .is_some_and(ScrollArea::clear_scrollbar_rail_hover);

                    // HAL391 §19: a resident editor can be the old hover target;
                    // its ListView row owner still retires that row on subtree exit.
                    let row_changed = node
                        .widget
                        .composite_choice_owner_mut()
                        .is_some_and(|mut owner| owner.owner_mut().clear_list_view_row_hover());

                    // Compact split handles retire hover through their own widget state.
                    let split_changed = node
                        .widget
                        .as_any_mut()
                        .downcast_mut::<crate::widgets::split_pane::SplitPane>()
                        .is_some_and(|split| split.uses_compact_gutter() && split.clear_handle_hover());

                    // All owner clearers have run before deciding paint invalidation.
                    if rail_changed || row_changed || split_changed {
                        tree.mark_paint_dirty(id);
                    }
                }

                if let Some(node) = tree.node_mut(node_id) {
                    // Take animation for this callback (leaves None for on_hover_enter)
                    let anim_for_leave = animation.take();
                    let mut cx = EventContext::new(
                        old_id,
                        tree_ptr,
                        self.frame_time_ms,
                        clipboard_ptr,
                        None, // INV-TEXT-GEOM-PHASE: text_engine not needed for lifecycle callbacks
                        anim_for_leave,
                        false, // Capture not relevant for lifecycle callbacks
                        false, // SPEC-HAL-268: Not relevant for lifecycle callbacks
                        domain_state.keyboard_mode,
                    );
                    node.widget.on_hover_leave(&mut cx);
                    tree.mark_paint_dirty(node_id);
                    tracing::debug!("SPEC-HAL-021 Stage 4: on_hover_leave for TreeWidgetId({:?}) with animation={}", old_id.0, cx.has_animation());
                }
            }
        }

        // Fire on_hover_enter on new
        // SPEC-HAL-021 Stage 4: Inject animation capability for on_hover_enter
        // Note: If on_hover_leave consumed animation above, this gets None
        if let Some(new_id) = effective_new {
            if let Some(node_id) = tree.find_node_by_widget_id(new_id) {
                if let Some(node) = tree.node_mut(node_id) {
                    let mut cx = EventContext::new(
                        new_id,
                        tree_ptr,
                        self.frame_time_ms,
                        clipboard_ptr,
                        None,      // INV-TEXT-GEOM-PHASE: text_engine not needed for lifecycle callbacks
                        animation, // Remaining animation (or None if consumed by on_hover_leave)
                        false,     // Capture not relevant for lifecycle callbacks
                        false,     // SPEC-HAL-268: Not relevant for lifecycle callbacks
                        domain_state.keyboard_mode,
                    );
                    node.widget.on_hover_enter(&mut cx);
                    tree.mark_paint_dirty(node_id);
                    tracing::debug!("SPEC-HAL-021 Stage 4: on_hover_enter for TreeWidgetId({:?}) with animation={}", new_id.0, cx.has_animation());
                }
            }
        }

        // Publish the filtered identity after delivering any applicable leave/enter callbacks.
        domain_state.hovered_widget = effective_new;
    }

    /// Clears the domain's hover through [`Self::update_hover`] with no target
    /// or animation. A live previous target receives `on_hover_leave`.
    ///
    /// # Panics
    ///
    /// See [`Self::update_hover`] for the hover callback's text-engine limitation.
    pub fn clear_hover(&mut self, tree: &mut WidgetTree, domain_state: &mut InteractionDomainState) {
        self.update_hover(tree, None, None, domain_state);
    }

    /// Returns the domain's stored hover ID. Hit testing and liveness checks
    /// are separate operations.
    pub fn hovered(&self, domain_state: &InteractionDomainState) -> Option<TreeWidgetId> {
        domain_state.hovered_widget
    }
}

// ============================================================================
// SPEC-HAL-326: Tree-Structured Focus Navigation helpers (free functions)
// ============================================================================

/// Walk up from `node_id` to find the nearest ancestor
/// whose widget returns Some from layout_axis().
/// Returns (ancestor_node_id, axis).
fn find_axis_container(tree: &WidgetTree, node_id: NodeId) -> Option<(NodeId, Axis)> {
    let mut current = tree.node(node_id)?.parent;
    while let Some(parent_id) = current {
        if let Some(parent_node) = tree.node(parent_id) {
            if let Some(axis) = parent_node.widget.layout_axis() {
                return Some((parent_id, axis));
            }
            current = parent_node.parent;
        } else {
            break;
        }
    }
    None
}

/// Find the next/prev focusable sibling (or descendant of a sibling)
/// in the container's child list.
///
/// SPEC-HAL-326 §3.5 / INV-FNAV-6 (v2): Entry into the chosen sibling
/// subtree uses spatial scoring for vertical traversal (Up/Down) and
/// DFS first/last for horizontal traversal (Left/Right). The sibling
/// root's declared `layout_axis()` is no longer consulted — entry is
/// determined by where in the subtree the focusable positions lie
/// relative to the focused widget's edge and sticky cursor.
fn navigate_sibling(tree: &WidgetTree, container_id: NodeId, current_node_id: NodeId, direction: Direction, focused_rect: RectF) -> Option<TreeWidgetId> {
    let children = collect_children(tree, container_id);

    let current_child_idx = children
        .iter()
        .position(|&child_id| child_id == current_node_id || tree.is_descendant(current_node_id, child_id))?;

    let forward = matches!(direction, Direction::Right | Direction::Down);

    let pick = |child_id: NodeId| -> Option<TreeWidgetId> {
        match direction {
            Direction::Up | Direction::Down => nearest_focusable_in_subtree_by_spatial_proximity(tree, child_id, direction, focused_rect),
            Direction::Left | Direction::Right => {
                // Horizontal entry: leading-edge focusable. forward=true
                // (Right) → leftmost; forward=false (Left) → rightmost.
                first_focusable_in_subtree(tree, child_id, forward)
            }
        }
    };

    if forward {
        for idx in (current_child_idx + 1)..children.len() {
            if let Some(target) = pick(children[idx]) {
                return Some(target);
            }
        }
    } else {
        for idx in (0..current_child_idx).rev() {
            if let Some(target) = pick(children[idx]) {
                return Some(target);
            }
        }
    }

    None // At boundary — no more siblings
}

/// Exit the current container and navigate at the parent level.
fn navigate_exit_container(tree: &WidgetTree, container_id: NodeId, direction: Direction, focused_rect: RectF) -> Option<TreeWidgetId> {
    // Find the container's parent axis container
    let (parent_container_id, parent_axis) = find_axis_container(tree, container_id)?;

    let along_parent = match (parent_axis, direction) {
        (Axis::Horizontal, Direction::Left | Direction::Right) => true,
        (Axis::Vertical, Direction::Up | Direction::Down) => true,
        _ => false,
    };

    if along_parent {
        // Navigate siblings at parent level
        navigate_sibling(tree, parent_container_id, container_id, direction, focused_rect).or_else(|| {
            // Recurse: exit parent container too
            navigate_exit_container(tree, parent_container_id, direction, focused_rect)
        })
    } else {
        // Still cross-axis — keep exiting
        navigate_exit_container(tree, parent_container_id, direction, focused_rect)
    }
}

/// Find the first (or last) focusable widget in a subtree.
/// DFS traversal, returns first focusable found.
fn first_focusable_in_subtree(
    tree: &WidgetTree,
    root_id: NodeId,
    first: bool, // true = first (DFS forward), false = last (DFS reverse)
) -> Option<TreeWidgetId> {
    if !tree.focus_branch_visible(root_id) {
        return None;
    }
    first_focusable_dfs(tree, root_id, first)
}

fn first_focusable_dfs(tree: &WidgetTree, root_id: NodeId, first: bool) -> Option<TreeWidgetId> {
    if tree.is_collapsed_split_child(root_id) || tree.node(root_id).is_none_or(|node| !node.widget.focus_branch_visible()) {
        return None;
    }
    let node = tree.node(root_id)?;

    // Check if this node itself is focusable
    if node.widget.focusable() {
        return Some(node.id);
    }

    // Recurse into children
    let children = collect_children(tree, root_id);
    let iter: Box<dyn Iterator<Item = &NodeId>> = if first { Box::new(children.iter()) } else { Box::new(children.iter().rev()) };

    for &child_id in iter {
        if let Some(target) = first_focusable_dfs(tree, child_id, first) {
            return Some(target);
        }
    }

    None
}

/// SPEC-HAL-326 §3.5 / INV-FNAV-6 (v2): Find the focusable in a sibling
/// subtree whose position is the most natural target for cross-axis
/// vertical entry (Up/Down navigation).
///
/// Scoring:
///   - Primary (minimize): directional edge gap.
///     Up   → |focused_rect.top    - candidate.bottom_edge|
///     Down → |candidate.top_edge  - focused_rect.bottom|
///   - Tiebreaker (minimize): perpendicular distance from the focused
///     widget's left edge (sticky cursor ref_x = focused_rect.x).
///
/// Only valid for Direction::Up and Direction::Down. Horizontal entry
/// (Left/Right) uses `first_focusable_in_subtree` directly.
fn nearest_focusable_in_subtree_by_spatial_proximity(tree: &WidgetTree, root_id: NodeId, direction: Direction, focused_rect: RectF) -> Option<TreeWidgetId> {
    let mut candidates: Vec<(TreeWidgetId, RectF)> = Vec::new();
    collect_focusable_descendants_with_rect(tree, root_id, &mut candidates);

    let focused_top = focused_rect.y;
    let focused_bottom = focused_rect.y + focused_rect.height;
    let ref_x = focused_rect.x;

    candidates
        .into_iter()
        .min_by(|(_, ra), (_, rb)| {
            let (primary_a, primary_b) = match direction {
                Direction::Up => ((focused_top - (ra.y + ra.height)).abs(), (focused_top - (rb.y + rb.height)).abs()),
                Direction::Down => ((ra.y - focused_bottom).abs(), (rb.y - focused_bottom).abs()),
                // Horizontal entry uses first_focusable_in_subtree;
                // this function should not be called for Left/Right.
                Direction::Left | Direction::Right => return std::cmp::Ordering::Equal,
            };
            // Compare primary with a 1px epsilon so widgets at nearly
            // the same edge count as tied and fall through to the
            // perpendicular tiebreaker. Matches the convention used
            // by navigate_directional at :2860-2868.
            if (primary_a - primary_b).abs() > 1.0 {
                return primary_a.partial_cmp(&primary_b).unwrap_or(std::cmp::Ordering::Equal);
            }
            let perp_a = (ra.x - ref_x).abs();
            let perp_b = (rb.x - ref_x).abs();
            perp_a.partial_cmp(&perp_b).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(id, _)| id)
}

/// Collect every focusable descendant of `node_id` with its absolute
/// paint rect. Used by spatial scoring in `nearest_focusable_in_subtree_by_spatial_proximity`.
fn collect_focusable_descendants_with_rect(tree: &WidgetTree, node_id: NodeId, out: &mut Vec<(TreeWidgetId, RectF)>) {
    if tree.focus_branch_visible(node_id) {
        collect_focusable_rects_dfs(tree, node_id, out);
    }
}

fn collect_focusable_rects_dfs(tree: &WidgetTree, node_id: NodeId, out: &mut Vec<(TreeWidgetId, RectF)>) {
    if tree.is_collapsed_split_child(node_id) || tree.node(node_id).is_none_or(|node| !node.widget.focus_branch_visible()) {
        return;
    }
    let Some(node) = tree.node(node_id) else {
        return;
    };

    if node.widget.focusable() {
        let rect = tree.get_absolute_paint_rect(node_id).unwrap_or_default();
        out.push((node.id, rect));
    }

    let mut child = node.first_child;
    while let Some(child_id) = child {
        collect_focusable_rects_dfs(tree, child_id, out);
        if let Some(c) = tree.node(child_id) {
            child = c.next_sibling;
        } else {
            break;
        }
    }
}

/// Collect child NodeIds from linked list into a Vec.
fn collect_children(tree: &WidgetTree, parent_id: NodeId) -> Vec<NodeId> {
    let mut children = Vec::new();
    let Some(parent) = tree.node(parent_id) else {
        return children;
    };
    let mut current = parent.first_child;
    while let Some(child_id) = current {
        children.push(child_id);
        if let Some(child) = tree.node(child_id) {
            current = child.next_sibling;
        } else {
            break;
        }
    }
    children
}

// ============================================================================
// SPEC-HAL-033: Fused Input Event Routing
// ============================================================================

impl EventRouter {
    // Check the hit itself, then its parents, for the first widget that accepts the payload type.
    fn find_eligible_drop_target(tree: &WidgetTree, start: TreeWidgetId, payload_type: std::any::TypeId) -> Option<TreeWidgetId> {
        let mut current_node = tree.find_node_by_widget_id(start);
        while let Some(node_id) = current_node {
            if tree.query_accepts_drop(node_id, payload_type) {
                return tree.widget_id_for_node(node_id);
            }
            current_node = tree.parent(node_id);
        }
        None
    }

    #[allow(deprecated)]
    /// Routes a bare fused input payload.
    ///
    /// Pass a whole `SessionQualifiedInput` to [`Self::route_session_input_event`]
    /// when available. The bare payload omits the original press provenance,
    /// delivery identity, and qualified touch motion.
    ///
    /// Supply the tree, optional input root, and interaction domain for the
    /// same input context. Hit testing and navigation use `root` where
    /// applicable. The routing path determines whether callbacks receive
    /// the text engine or the optional animation context.
    ///
    /// # Panics
    ///
    /// Panics in all builds when the domain has an active absolute-geometry
    /// watch and the payload is a pointer down, move or up, a touch down,
    /// move, up or cancel, or a drag start, update or end. In that case the
    /// guard requires the press provenance missing from a bare payload.
    ///
    /// Initial `Down` registration can also panic without an active watch.
    /// A widget reached for geometry-dependent drag registration must declare
    /// exactly one absolute `Drag` after filtering, and the session must retain
    /// the original physical press. The press lookup precedes the button check.
    /// For a primary press, the viewport and reflow root must resolve on the
    /// widget's ancestor path, with the reflow root at or above the viewport.
    pub fn route_input_event(
        &mut self,
        tree: &mut WidgetTree,
        event: FusedInputEvent,
        root: Option<crate::core::widget_tree::NodeId>,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
        domain_state: &mut InteractionDomainState,
        _binding_registry: &mut crate::runtime::binding_registry::BindingRegistry,
    ) {
        self.route_input_event_impl(tree, event, root, text_engine, animation, domain_state, _binding_registry, None, None, None);
    }

    /// Prepares and routes a `SessionQualifiedInput`.
    ///
    /// Pass the whole envelope with the appropriate tree, input root, and window
    /// domain to preserve the original press provenance and touch facts when
    /// present. Cloning the fused payload alone omits those facts.
    ///
    /// Preparation can discard a replayed delivery or a press from another tree,
    /// window, or domain before dispatch.
    ///
    /// # Panics
    ///
    /// Panics in all builds if an absolute-geometry watch is active in the
    /// domain and the envelope lacks press provenance for a pointer down,
    /// move or up, a touch down, move, up or cancel, or a drag start,
    /// update or end.
    ///
    /// A `Down` that reaches geometry-dependent absolute drag registration
    /// can panic without an active watch if the session lacks the original
    /// physical press. See [`Self::route_input_event`] for the shared
    /// declaration, press, and geometry checks during registration.
    pub fn route_session_input_event(
        &mut self,
        tree: &mut WidgetTree,
        event: crate::core::event::SessionQualifiedInput,
        root: Option<crate::core::widget_tree::NodeId>,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
        domain_state: &mut InteractionDomainState,
        binding_registry: &mut crate::runtime::binding_registry::BindingRegistry,
    ) {
        self.route_session_input_event_inner(tree, event, root, text_engine, animation, domain_state, binding_registry, None);
    }

    pub(crate) fn route_session_input_event_for_app(
        &mut self,
        tree: &mut WidgetTree,
        event: crate::core::event::SessionQualifiedInput,
        root: NodeId,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
        domain_state: &mut InteractionDomainState,
        binding_registry: &mut crate::runtime::binding_registry::BindingRegistry,
        target: &CapturedAppKeyTarget,
        facts: Option<RelativePointerWindowFacts>,
    ) -> CapturedAppKeyOutcome {
        // Require facts from this event's focused window and interaction domain.
        if facts.is_some_and(|facts| {
            facts.window_id != event.event().window_id()
                || facts.focused_window_id != Some(facts.window_id)
                || facts.interaction_domain_id != domain_state.focus_manager.interaction_domain_id()
        }) {
            return CapturedAppKeyOutcome::NotEligible;
        }

        // Install this invocation's facts while retaining the enclosing routing context.
        let previous = self.relative_window_facts.replace(facts);
        let outcome = self.route_session_input_event_inner(tree, event, Some(root), text_engine, animation, domain_state, binding_registry, Some(target));

        // Restore the enclosing facts before returning this invocation's outcome.
        self.relative_window_facts.set(previous);
        outcome
    }

    fn route_session_input_event_inner(
        &mut self,
        tree: &mut WidgetTree,
        event: crate::core::event::SessionQualifiedInput,
        root: Option<NodeId>,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
        domain_state: &mut InteractionDomainState,
        binding_registry: &mut crate::runtime::binding_registry::BindingRegistry,
        captured_target: Option<&CapturedAppKeyTarget>,
    ) -> CapturedAppKeyOutcome {
        #[cfg(any(target_arch = "wasm32", test))]
        {
            self.touch_keyboard_activation = None;
        }

        // Qualify the original session envelope before registering or routing this delivery.
        if !self.prepare_session_input(tree, &event, domain_state) {
            return CapturedAppKeyOutcome::NotEligible;
        }

        // Retire platform-hosted choice state at its existing input boundary.
        #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
        if matches!(event.event(), FusedInputEvent::PointerDown { .. } | FusedInputEvent::KeyDown { .. } | FusedInputEvent::FocusChanged { focused: false, .. })
            || matches!(event.event(), FusedInputEvent::TouchDown { .. }) && event.touch_motion().is_some_and(|motion| motion.first_contact)
        {
            self.retire_host_choice_window(event.event().window_id());
        }

        // A live capture keeps its original press; otherwise consider this Down for registration.
        if let (Some(press), FusedInputEvent::PointerDown { click_count, pos, .. } | FusedInputEvent::TouchDown { click_count, pos, .. }) =
            (&event.press, event.event())
        {
            let captured = self.validate_capture_target(tree, press.pointer, domain_state);
            let protected_hit = tree.hit_test_for_routing_in_root(pos.x, pos.y, root).is_some_and(|(hit, _)| {
                self.build_event_path(tree, hit.widget_id).iter().any(|owner| {
                    tree.find_node_by_widget_id(*owner).and_then(|id| tree.node(id)).is_some_and(|node| {
                        node.widget.absolute_drag_geometry_dependency().is_some()
                            || (press.native_down.is_some() && node.widget.as_any().is::<crate::core::composition::WindowRegion>())
                    })
                })
            });

            // A reservation cannot replace a live captured press. Deliver the
            // additional button event through the existing captured-target route.
            if captured.is_none() && (*click_count == 1 || protected_hit) {
                // Cancel the prior pointer session before installing a replacement press.
                if domain_state.gesture_registry.session_id(press.pointer).is_some() {
                    self.cancel_pointer_session_with_tree(tree, press.pointer, CancellationReason::SystemCancel, domain_state);
                }

                // Registration must still admit this same original press.
                if !domain_state.gesture_registry.install_physical_press(press.clone()) {
                    return CapturedAppKeyOutcome::NotEligible;
                }
            }
        }

        // Remember watch owners so post-routing cleanup can identify retired protection.
        let previous_owners: Vec<_> = domain_state
            .gesture_registry
            .geometry_watches()
            .into_iter()
            .map(|(_, _, watch)| watch.owner)
            .collect();

        // Let native geometry observe this qualified envelope before ordinary routing.
        if domain_state
            .native_geometry
            .as_mut()
            .is_some_and(|owner| !owner.observe_input(&event, &mut domain_state.gesture_registry))
        {
            self.cancel_pointer_session_with_tree(tree, PointerId::MOUSE, CancellationReason::SystemCancel, domain_state);
            return CapturedAppKeyOutcome::NotEligible;
        }

        // Keep the captured-key outcome local to this one ordinary routing invocation.
        let mut outcome = CapturedAppKeyOutcome::NotEligible;
        self.route_input_event_impl(
            tree,
            event.event().clone(),
            root,
            text_engine,
            animation,
            domain_state,
            binding_registry,
            event.press.clone(),
            event.touch_motion(),
            captured_target.map(|target| (target, &mut outcome)),
        );

        // Remove protection only for watch owners absent after routing.
        let current_owners: Vec<_> = domain_state
            .gesture_registry
            .geometry_watches()
            .into_iter()
            .map(|(_, _, watch)| watch.owner)
            .collect();
        for owner in previous_owners {
            if !current_owners.contains(&owner) {
                tree.geometry_protected_owners.remove(&owner);
            }
        }

        // Finish delivery before clearing eligibility for an unprotected PointerDown.
        event.finish_delivery(false);
        if let Some(press) = &event.press {
            if matches!(event.event(), FusedInputEvent::PointerDown { .. }) && !press.has_protected_lineage() {
                press.eligible.set(false);
            }
        }

        outcome
    }

    pub(crate) fn route_session_input_event_with_relative_facts(
        &mut self,
        tree: &mut WidgetTree,
        event: crate::core::event::SessionQualifiedInput,
        root: Option<crate::core::widget_tree::NodeId>,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        animation: Option<crate::core::animation::AnimationContext<'_>>,
        domain_state: &mut InteractionDomainState,
        binding_registry: &mut crate::runtime::binding_registry::BindingRegistry,
        facts: RelativePointerWindowFacts,
    ) {
        self.relative_window_facts.set(Some(facts));
        self.route_session_input_event(tree, event, root, text_engine, animation, domain_state, binding_registry);
        self.relative_window_facts.set(None);
    }

    pub(crate) fn prepare_session_input(
        &mut self,
        tree: &mut WidgetTree,
        event: &crate::core::event::SessionQualifiedInput,
        domain_state: &mut InteractionDomainState,
    ) -> bool {
        // A replayed delivery cannot enter session preparation again.
        if event.is_replayed() {
            return false;
        }

        // Press-free envelopes still require lineage validation and geometry retirement.
        let Some(press) = &event.press else {
            Self::assert_absolute_input_lineage(event.event(), false, domain_state);
            self.retire_invalid_absolute_geometry(tree, domain_state);
            return true;
        };

        // The original press must belong to this registry, tree cutoff, domain and window.
        if !domain_state.gesture_registry.owns_press(press)
            || !tree.owns_geometry_cutoff(&press.cutoff)
            || press.domain != domain_state.focus_manager.interaction_domain_id
            || press.window != event.event().window_id()
        {
            return false;
        }

        // Protected lineage also requires an unfinished current gesture session.
        if press.has_protected_lineage() {
            if press.state.get() == crate::core::event::PhysicalPressState::Completed
                || domain_state.gesture_registry.session_id(press.pointer) != Some(press.session)
            {
                return false;
            }

            // Geometry retirement can complete the press; inspect its resulting state.
            self.retire_invalid_absolute_geometry(tree, domain_state);
            return press.state.get() != crate::core::event::PhysicalPressState::Completed;
        }

        // Touch Down and later deliveries keep their existing state-specific admission.
        if press.pointer_type == PointerType::Touch {
            self.retire_invalid_absolute_geometry(tree, domain_state);

            if matches!(event.event(), FusedInputEvent::TouchDown { .. }) {
                return domain_state.gesture_registry.can_install_press(press);
            }

            return match press.state.get() {
                PhysicalPressState::Routed => domain_state
                    .gesture_registry
                    .physical_press(press.pointer)
                    .is_some_and(|live| std::rc::Rc::ptr_eq(press, &live)),

                // A modal can consume Down before registration. AppRoot still
                // owns that contact's dismissal shield through its terminal.
                PhysicalPressState::Reserved => !press.eligible.get() && !domain_state.gesture_registry.has_session(press.pointer),

                PhysicalPressState::Completed => false,
            };
        }

        // Remaining Down events must still be installable before preparation completes.
        if matches!(event.event(), FusedInputEvent::PointerDown { .. } | FusedInputEvent::TouchDown { .. })
            && !domain_state.gesture_registry.can_install_press(press)
        {
            return false;
        }

        // Retire invalid geometry before accepting the remaining event.
        self.retire_invalid_absolute_geometry(tree, domain_state);
        true
    }

    pub(crate) fn retire_invalid_absolute_geometry(&mut self, tree: &mut WidgetTree, domain_state: &mut InteractionDomainState) -> Vec<TreeWidgetId> {
        self.retire_invalid_native_geometry(tree, domain_state);
        let mut changed = Vec::new();

        // Inspect only watches still owned by their current press and session.
        for (pointer, press, watch) in domain_state.gesture_registry.geometry_watches() {
            if domain_state.gesture_registry.session_id(pointer) != Some(press.session) || !domain_state.gesture_registry.owns_press(&press) {
                continue;
            }

            // Stale geometry completes the press before capture cancellation.
            if !tree.absolute_drag_geometry_is_current(&watch) {
                press.state.set(crate::core::event::PhysicalPressState::Completed);

                // Report captured owners only while their cutoff and widget belong to this tree.
                if let Some(owner) = domain_state.pointer_capture_manager.current_capture(pointer) {
                    if tree.owns_geometry_cutoff(&press.cutoff) && tree.find_by_id(owner).is_some() {
                        changed.push(owner);
                    }
                }

                // Cancel through the session owner, then release its geometry protection.
                self.cancel_pointer_session_with_tree(tree, pointer, CancellationReason::SystemCancel, domain_state);
                tree.geometry_protected_owners.remove(&watch.owner);
            }
        }

        // Return each affected owner once, in ID order.
        changed.sort_unstable_by_key(|owner| owner.0);
        changed.dedup();
        changed
    }

    pub(crate) fn retire_invalid_native_geometry(&mut self, tree: &mut WidgetTree, state: &mut InteractionDomainState) {
        let Some(owner) = state.native_geometry.as_mut() else { return };

        // Live native ownership survives this retirement pass.
        if owner.live(tree, &state.gesture_registry, &state.pointer_capture_manager) {
            return;
        }

        // Committed operations cancel the session; tentative ones retire candidates.
        if owner.committed(PointerId::MOUSE) {
            self.cancel_pointer_session_with_tree(tree, PointerId::MOUSE, CancellationReason::SystemCancel, state);
        } else {
            owner.retire_tentative(&mut state.gesture_registry);

            // Clear candidate bookkeeping only when neither candidates nor capture remain.
            if !state.gesture_registry.has_candidates(PointerId::MOUSE) && !state.pointer_capture_manager.is_captured(PointerId::MOUSE) {
                state.gesture_registry.clear_candidates(PointerId::MOUSE);
            }
        }
    }

    pub(crate) fn observe_native_geometry_basis(&mut self, tree: &mut WidgetTree, state: &mut InteractionDomainState, window: &winit::window::Window) {
        if !state.native_geometry.as_ref().is_some_and(|owner| owner.has_interaction_intent()) {
            return;
        }

        // Sample the platform basis only for an owner with interaction intent.
        #[cfg(target_os = "macos")]
        let observation = {
            use winit::platform::macos::WindowExtMacOS;
            window
                .native_geometry_observation()
                .map(crate::core::event::native_geometry::NativeGeometryObservation::from_platform)
        };
        #[cfg(not(target_os = "macos"))]
        let observation = {
            let _ = window;
            None
        };

        // A stale observed basis uses the owner's existing terminal path.
        if state.native_geometry.as_ref().is_some_and(|owner| !owner.native_basis_current(observation)) {
            let owner = state.native_geometry.as_mut().expect("native owner");

            if owner.committed(PointerId::MOUSE) {
                self.cancel_pointer_session_with_tree(tree, PointerId::MOUSE, CancellationReason::SystemCancel, state);
            } else {
                owner.retire_tentative(&mut state.gesture_registry);
                owner.cancel(None);

                // Keep candidate bookkeeping while candidates or capture still own it.
                if !state.gesture_registry.has_candidates(PointerId::MOUSE) && !state.pointer_capture_manager.is_captured(PointerId::MOUSE) {
                    state.gesture_registry.clear_candidates(PointerId::MOUSE);
                }
            }
        }
    }

    pub(crate) fn take_geometry_capture_changes(&mut self, tree: &WidgetTree) -> Vec<TreeWidgetId> {
        let mut changed: Vec<_> = std::mem::take(&mut self.geometry_capture_changes)
            .into_iter()
            .filter_map(|(cutoff, owner)| (tree.owns_geometry_cutoff(&cutoff) && tree.find_by_id(owner).is_some()).then_some(owner))
            .collect();
        changed.sort_unstable_by_key(|owner| owner.0);
        changed.dedup();
        changed
    }

    pub(crate) fn geometry_pending_focus_reveal(&self) -> Option<TreeWidgetId> {
        self.pending_focus_reveal
    }

    fn assert_absolute_input_lineage(event: &FusedInputEvent, qualified: bool, state: &InteractionDomainState) {
        assert!(
            qualified
                || !matches!(
                    event,
                    FusedInputEvent::PointerDown { .. }
                        | FusedInputEvent::TouchDown { .. }
                        | FusedInputEvent::TouchMove { .. }
                        | FusedInputEvent::TouchUp { .. }
                        | FusedInputEvent::TouchCancel { .. }
                        | FusedInputEvent::PointerMove { .. }
                        | FusedInputEvent::PointerUp { .. }
                        | FusedInputEvent::DragStart { .. }
                        | FusedInputEvent::DragUpdate { .. }
                        | FusedInputEvent::DragEnd { .. }
                )
                || state.gesture_registry.geometry_watches().is_empty(),
            "INV-ABSOLUTE-GEOMETRY-QUALIFIED-HOST: protected pointer input requires its original seal"
        );
    }

    fn route_input_event_impl(
        &mut self,
        tree: &mut WidgetTree,
        event: FusedInputEvent,
        root: Option<crate::core::widget_tree::NodeId>,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        mut animation: Option<crate::core::animation::AnimationContext<'_>>,
        domain_state: &mut InteractionDomainState,
        _binding_registry: &mut crate::runtime::binding_registry::BindingRegistry,
        qualified_press: Option<std::rc::Rc<crate::core::event::PhysicalGesturePress>>,
        touch_motion: Option<QualifiedTouchMotion>,
        mut captured_app: Option<(&CapturedAppKeyTarget, &mut CapturedAppKeyOutcome)>,
    ) {
        self.retire_hidden_focus(tree, domain_state, Some(&mut *text_engine));

        // Observe keyboard availability at this original KeyDown boundary.
        if matches!(&event, FusedInputEvent::KeyDown { .. }) {
            crate::core::widget_availability::observe_keyboard_boundary(tree, domain_state, &event, false);
        }

        // Derive touch identity; other input retains the existing synthetic mouse identity.
        let (input_pointer_id, input_pointer_type) = match &event {
            FusedInputEvent::TouchDown { pointer_id, .. }
            | FusedInputEvent::TouchMove { pointer_id, .. }
            | FusedInputEvent::TouchUp { pointer_id, .. }
            | FusedInputEvent::TouchCancel { pointer_id, .. } => (*pointer_id, PointerType::Touch),
            _ => (PointerId::MOUSE, PointerType::Mouse),
        };

        // Validate absolute lineage before retiring stale touch scroll.
        Self::assert_absolute_input_lineage(&event, qualified_press.is_some(), domain_state);
        self.retire_stale_touch_scroll(tree, domain_state);

        // A qualified TouchDown interrupts kinetic scrolling before further routing.
        if touch_motion.is_some() && matches!(&event, FusedInputEvent::TouchDown { .. }) {
            domain_state.interrupt_kinetic_scroll();
        }

        // Completed qualified touch presses cannot route again.
        if input_pointer_type == PointerType::Touch && qualified_press.as_ref().is_some_and(|press| press.state.get() == PhysicalPressState::Completed) {
            return;
        }

        // An active physical touch press cannot be replaced by an unqualified event.
        if input_pointer_type == PointerType::Touch && qualified_press.is_none() && domain_state.gesture_registry.physical_press(input_pointer_id).is_some() {
            return;
        }

        // Validate relative ownership, capture and the winning session before using its binding.
        let claimed_relative_event = Self::claims_relative_event(&event, domain_state);

        if let Some(binding) = domain_state
            .relative_pointer_authority
            .as_ref()
            .and_then(|authority| authority.active())
            .map(|activation| activation.binding())
        {
            let owner_mounted = tree.find_node_by_widget_id(binding.capture_owner()).is_some();
            let capture_valid = domain_state.pointer_capture_manager.current_capture_with_mode(binding.pointer_id())
                == Some((binding.capture_owner(), CaptureMode::Hard))
                && domain_state.pointer_capture.captured_widget == Some(binding.capture_owner())
                && domain_state.pointer_capture.button == Some(binding.pointer_button());
            let session_valid = domain_state.gesture_registry.committed_gesture(binding.pointer_id()) == Some(binding.winning_candidate_id())
                && domain_state.gesture_registry.session_id(binding.pointer_id()) == Some(binding.gesture_session_id());

            // Cancel stale relative ownership before considering another route for this event.
            if !owner_mounted || !capture_valid || !session_valid {
                let reason = if owner_mounted {
                    RelativePointerCancellationReason::CaptureLost
                } else {
                    RelativePointerCancellationReason::OwnerUnmounted
                };
                self.cancel_active_relative_with_tree(tree, domain_state, reason, None);

                // A claimed relative event ends here; unrelated input may continue.
                if claimed_relative_event {
                    return;
                }
            }

            // A foreign-window PointerUp or DragEnd cannot terminate this binding.
            if event.window_id() != binding.window_id() && matches!(event, FusedInputEvent::PointerUp { .. } | FusedInputEvent::DragEnd { .. }) {
                return;
            }
        }

        // Revalidate ordinary capture before rechecking the captured App recipient.
        self.validate_capture_target(tree, input_pointer_id, domain_state);

        // The qualified App path must retain its root, owner, domain and window.
        if captured_app
            .as_ref()
            .is_some_and(|(target, _)| root.is_none_or(|root| !target.is_current(tree, domain_state, &event, root)))
        {
            return;
        }

        // INV-TEXT-GEOM-PHASE: Store raw pointer for threading through dispatch calls.
        // We use a raw pointer here because Rust's borrow checker cannot track that we only
        // use one mutable borrow at a time across the various match arms and sequential calls.
        // The pointer is valid for the entire duration of this function.
        let text_engine_ptr: Option<*mut dyn crate::core::text_engine::TextEngine> = Some(text_engine as *mut dyn crate::core::text_engine::TextEngine);

        match event {
            FusedInputEvent::RelativePointerMotion {
                lease_id,
                window_id,
                pointer_id,
                delta,
                ..
            } => {
                // Resolve this motion against the current window facts and relative lease.
                let Some(facts) = self.relative_window_facts.get() else {
                    return;
                };

                let Some(binding) = domain_state
                    .relative_pointer_authority
                    .as_ref()
                    .and_then(|authority| authority.binding_for_motion(lease_id, window_id, facts.interaction_domain_id, pointer_id))
                else {
                    return;
                };

                // The binding must still own hard capture and its committed gesture session.
                if domain_state.pointer_capture_manager.current_capture_with_mode(pointer_id) != Some((binding.capture_owner(), CaptureMode::Hard))
                    || domain_state.gesture_registry.committed_gesture(pointer_id) != Some(binding.winning_candidate_id())
                    || domain_state.gesture_registry.session_id(pointer_id) != Some(binding.gesture_session_id())
                {
                    self.cancel_active_relative_with_tree(tree, domain_state, RelativePointerCancellationReason::CaptureLost, None);
                    return;
                }

                // A missing capture owner retires the existing relative lease.
                if tree.find_node_by_widget_id(binding.capture_owner()).is_none() {
                    self.cancel_active_relative_with_tree(tree, domain_state, RelativePointerCancellationReason::OwnerUnmounted, None);
                    return;
                }

                let event_kind = "RelativePointerMotion";
                self.enter_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);

                self.enter_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);

                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);
                self.dispatch_to_widget(
                    tree,
                    binding.capture_owner(),
                    &Event::RelativePointerMotion(RelativePointerMotionEvent { lease_id, pointer_id, delta }),
                    EventPhase::Target,
                    text_engine_ptr,
                    domain_state,
                    None,
                );
                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }
            // SPEC-HAL-021 Stage 4: PointerMove with animation injection for hover
            // SPEC-HAL-079 Phase-2: Full pipeline enforcement
            FusedInputEvent::PointerMove { pos, .. } | FusedInputEvent::TouchMove { pos, .. } => {
                let pointer_id = input_pointer_id;
                let event_kind = "PointerMove";

                // SPEC-HAL-038: Do NOT release scroll_capture_owner on PointerMove.
                // Wheel scrolling happens while pointer moves (trackpad especially).
                // Only PointerDown/PointerUp release scroll capture.

                // ===== PHASE 1: PreHitTest =====
                // Placeholder today - input fusion already ran externally
                self.enter_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);

                // ===== PHASE 2: HitTest =====
                self.enter_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                // Check capture state (not a hit-test, just a lookup)
                let captured_id = domain_state.pointer_capture_manager.current_capture(input_pointer_id);
                // Hit-test only if not captured
                let hit_result = if captured_id.is_none() { tree.hit_test_for_routing_in_root(pos.x, pos.y, root) } else { None };
                self.exit_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);

                // ===== PHASE 3: Routing =====
                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                // A winning touch Scroll or Drag receives this sample before ordinary pointer motion.
                if touch_motion.is_some_and(|motion| {
                    self.route_active_touch_scroll(tree, motion, root, false, domain_state) || self.route_active_touch_drag(tree, motion, false, domain_state)
                }) {
                    self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                    return;
                }

                // SPEC-HAL-079: Check soft capture exit during Routing phase.
                // CRITICAL: Queries CURRENT layout rect from tree (not cached).
                // INV-079-NO-CAPTURE-OUTSIDE-ROUTING: Capture mutations in Routing only.
                let soft_capture_owner = domain_state.pointer_capture_manager.current_capture(input_pointer_id);
                if domain_state
                    .pointer_capture_manager
                    .check_soft_capture_exit(input_pointer_id, (pos.x, pos.y), tree)
                {
                    if let Some(widget_id) = soft_capture_owner {
                        self.restore_hidden_cursor_for_widget(widget_id);
                    }
                    tracing::debug!("SPEC-HAL-079: Soft capture auto-released on pointer exit");
                }

                // Re-check capture after potential soft capture release
                let captured_id = domain_state.pointer_capture_manager.current_capture(input_pointer_id);

                if let Some(captured_id) = captured_id {
                    // Captured: route move to captured widget, no hover tracking
                    // SPEC-HAL-021 Stage 4: No animation for captured move (no hover transition)
                    if let Some(node_id) = tree.find_node_by_widget_id(captured_id) {
                        let mut pointer_event = PointerEvent {
                            id:           input_pointer_id,
                            global_pos:   (pos.x, pos.y),
                            local_pos:    (pos.x, pos.y),
                            kind:         PointerEventKind::Move,
                            button:       None,
                            modifiers:    self.current_modifiers,
                            pointer_type: input_pointer_type,
                        };

                        // Compute local coords relative to captured widget
                        let scroll_offset = tree.cumulative_scroll_offset(node_id);
                        if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                            pointer_event.local_pos = (pos.x + scroll_offset.0 - abs_rect.x, pos.y + scroll_offset.1 - abs_rect.y);
                        }

                        self.route_to_widget(tree, captured_id, &Event::Pointer(pointer_event), text_engine_ptr, domain_state, None);
                    }
                } else if let Some((hit_result, route_origin)) = hit_result {
                    // Not captured: hover tracking with animation injection
                    // SPEC-HAL-021 Stage 4: Inject animation for hover enter/leave
                    let target_id = hit_result.widget_id;

                    // Update hover with animation capability
                    if input_pointer_type != PointerType::Touch {
                        self.update_hover(tree, Some(target_id), animation, domain_state);
                    }

                    // Dispatch pointer move event (no animation for move itself)
                    let pointer_event = PointerEvent {
                        id:           input_pointer_id,
                        global_pos:   (pos.x, pos.y),
                        local_pos:    (pos.x, pos.y),
                        kind:         PointerEventKind::Move,
                        button:       None,
                        modifiers:    self.current_modifiers,
                        pointer_type: input_pointer_type,
                    };

                    let event_path = self.build_event_path(tree, target_id);
                    self.dispatch_pointer_event(tree, &event_path, pointer_event, route_origin, text_engine_ptr, domain_state, None);
                } else {
                    // Pointer moved outside all widgets, clear hover
                    // SPEC-HAL-021 Stage 4: Inject animation for hover leave
                    if input_pointer_type != PointerType::Touch {
                        self.update_hover(tree, None, animation, domain_state);
                    }
                }

                // Resolve touch requests after ordinary motion, then deliver to a newly winning Drag.
                if let Some(motion) = touch_motion {
                    Self::request_touch_drag(tree, motion, domain_state);
                }
                let scroll = touch_motion.and_then(|motion| Self::request_touch_scroll(tree, motion, root, domain_state));
                self.resolve_gesture_requests(tree, pointer_id, domain_state, scroll);

                if let Some(motion) = touch_motion {
                    self.route_active_touch_drag(tree, motion, false, domain_state);
                }

                // Retire the pending Tap when this sample no longer passes its distance test.
                if let Some(motion) = touch_motion
                    && !(motion.position.distance(motion.origin) < crate::core::input_fusion::DRAG_DISTANCE_THRESHOLD)
                {
                    domain_state.gesture_registry.take_touch_tap(motion.press);
                }

                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                // ===== PHASE 4: PostProcess =====
                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }

            // SPEC-HAL-079 Phase-2: Full pipeline enforcement for PointerDown
            FusedInputEvent::PointerDown { pos, button, click_count, .. } | FusedInputEvent::TouchDown { pos, button, click_count, .. } => {
                let pointer_id = input_pointer_id;
                let event_kind = "PointerDown";

                // Step 1 — Instrumentation: Log click_count on every PointerDown.
                #[cfg(debug_assertions)]
                tracing::debug!("[CORE] PointerDown click_count={} button={:?} pos=({:.1}, {:.1})", click_count, button, pos.x, pos.y);

                // SPEC-HAL-038: Release scroll_capture_owner on PointerDown.
                // Click ends wheel scroll authority.
                if domain_state.touch_scroll_source().is_none()
                    && let Some(owner) = domain_state.scroll_capture_owner
                    && (input_pointer_type != PointerType::Touch
                        || touch_motion.is_some_and(|motion| {
                            motion.first_contact
                                && !domain_state
                                    .pointer_capture_manager
                                    .active_pointers()
                                    .into_iter()
                                    .any(|pointer| domain_state.pointer_capture_manager.is_captured_by(pointer, owner))
                        }))
                {
                    tracing::debug!("SPEC-HAL-038: Scroll capture released on PointerDown");
                    domain_state.clear_wheel_scroll_capture();
                }

                // ===== PHASE 1: PreHitTest =====
                self.enter_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);
                // Placeholder - input fusion already ran externally
                self.exit_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);

                // ===== PHASE 2: HitTest =====
                self.enter_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);

                // Check capture state (not a mutation, just lookup)
                let is_captured = domain_state.pointer_capture_manager.is_captured(input_pointer_id);

                // Hit-test for routing
                let hit_result = tree.hit_test_for_routing_in_root(pos.x, pos.y, root);

                // Hit-test for focus assignment (primary button, not captured)
                let popup_inert_press = input_pointer_type != PointerType::Touch
                    && button == PointerButton::Primary
                    && !is_captured
                    && hit_result
                        .as_ref()
                        .is_some_and(|(hit, origin)| *origin == PointerRouteOrigin::Overlay && Self::combo_popup_inert_press_at(tree, hit, pos));
                let focus_hit = if input_pointer_type != PointerType::Touch && button == PointerButton::Primary && !is_captured && !popup_inert_press {
                    hit_result.as_ref().map(|(hit, _)| hit)
                } else {
                    None
                };

                let overlay_hit = hit_result.as_ref().is_some_and(|(_, origin)| *origin == PointerRouteOrigin::Overlay);

                // Qualify the hit's mounts before focus and Capture callbacks can retire them (SPEC-HAL-131C G.4).
                let projected_hit = if input_pointer_type != PointerType::Touch && button == PointerButton::Primary && !overlay_hit {
                    tree.hit_test_projected_in_root(pos.x, pos.y, root).map(|(owner, hit)| {
                        let target = ProjectedKeyboardTarget::from_hit(tree, owner, &hit);
                        (hit, target)
                    })
                } else {
                    None
                };

                self.exit_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);

                // ===== PHASE 3: Routing =====
                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                let dismissal = touch_motion
                    .and_then(|motion| {
                        let target = hit_result.as_ref().map(|(hit, _)| hit.widget_id);
                        let tap = Self::touch_dismissal_at(tree, pos, target, root)?;
                        domain_state.gesture_registry.register_touch_tap(motion.press, tap);
                        Some(())
                    })
                    .is_some();

                // Request primary mouse dismissal here; touch keeps its registered Tap for release.
                if input_pointer_type != PointerType::Touch && button == PointerButton::Primary && !is_captured {
                    let target = hit_result.as_ref().map(|(hit, _)| hit.widget_id);
                    self.dismiss_outside_popup(tree, domain_state, text_engine, |tree| tree.dismiss_nonmodal_popup_for_press_in_root(pos, target, root));
                    if !popup_inert_press {
                        self.clear_focused_read_only_selection_on_outside_down(tree, target, domain_state);
                    }
                }

                // Focus assignment from HitTest results
                // SPEC-HAL-038 Stage 7: Only assign focus on Primary button, not during capture
                // INV-FOCUS-ON-CLICK-ANCESTOR-1: Walk ancestors if target not focusable
                if let Some(hr) = focus_hit {
                    let target_id = hr.widget_id;
                    let focus_target = if self.is_widget_focusable(tree, target_id) {
                        Some(target_id)
                    } else {
                        self.find_focusable_ancestor(tree, target_id)
                    };

                    if let Some(widget_id) = focus_target {
                        self.request_focus_from(tree, widget_id, domain_state, Some(text_engine), FocusRequestOrigin::PointerHit);
                        if domain_state.focus_manager.is_focused(widget_id) {
                            self.continuous_frames_requested |= domain_state.focus_manager.clear_keyboard_focus_cue();
                        }
                    }
                }

                // ================================================================
                // SPEC-HAL-157: Capture-First Routing Authority
                // ================================================================
                let capture_consumed = if !dismissal && let Some((hr, route_origin)) = hit_result.as_ref() {
                    let target_id = hr.widget_id;
                    let event_path = self.build_event_path(tree, target_id);

                    let capture_event = PointerEvent {
                        id:           input_pointer_id,
                        global_pos:   (pos.x, pos.y),
                        local_pos:    (pos.x, pos.y),
                        kind:         PointerEventKind::Down,
                        button:       Some(button),
                        modifiers:    self.current_modifiers,
                        pointer_type: input_pointer_type,
                    };

                    // SPEC-HAL-157 (INV-157-1): Run capture phase first
                    // SPEC-HAL-157 INV-PDOWN-ORDER-1 offers Down to ancestor Capture before projected dispatch.
                    self.dispatch_capture_phase_only(tree, &event_path, capture_event, *route_origin, text_engine_ptr, domain_state)
                } else {
                    false
                };

                // SPEC-HAL-157 INV-PDOWN-ORDER-2 stops pointer propagation after Capture handles this single Down.
                if capture_consumed && click_count < 2 {
                    // SPEC-HAL-157 (INV-157-2): Single click fully handled by capture phase
                    self.resolve_gesture_commits_for_pointer(tree, pointer_id, domain_state);
                    // INV-079-NO-SKIP-PHASES: Complete remaining phases before return
                    self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                    return;
                }

                // SPEC-HAL-157 INV-PDOWN-AUTH-1 allows projected dispatch only if ancestor Capture left Down unhandled.
                if !capture_consumed {
                    if let Some((hit, target)) = projected_hit {
                        let action = if click_count >= 2 {
                            crate::core::input_projection::ProjectedAction::Activate
                        } else {
                            crate::core::input_projection::ProjectedAction::select_with_modifiers(self.current_modifiers)
                        };

                        if self.dispatch_projected_input(tree, &hit, action, domain_state) {
                            // Keep the logical target only after a handled Down (SPEC-HAL-131C INV-PROJECTION-KEY-1).
                            let focused = domain_state.focus_manager.focused();
                            self.projected_keyboard_target = target.filter(|target| target.focused_owner_in_scope(tree, root, focused).is_some());

                            // INV-079-NO-SKIP-PHASES: Complete remaining phases before return
                            self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                            return;
                        }
                    }
                }

                // Synthesize event kind from click_count
                let kind = if click_count >= 3 {
                    PointerEventKind::TripleClick
                } else if click_count == 2 {
                    PointerEventKind::DoubleClick
                } else {
                    PointerEventKind::Down
                };

                #[cfg(debug_assertions)]
                tracing::debug!("[CORE] Synthesized kind={:?} from click_count={}", kind, click_count);

                let pointer_event = PointerEvent {
                    id: input_pointer_id,
                    global_pos: (pos.x, pos.y),
                    local_pos: (pos.x, pos.y),
                    kind,
                    button: Some(button),
                    modifiers: self.current_modifiers,
                    pointer_type: input_pointer_type,
                };

                // SPEC-HAL-128 Stage 2.1: Begin gesture session on physical PointerDown
                if qualified_press.is_none() && matches!(pointer_event.kind, PointerEventKind::Down) {
                    domain_state
                        .gesture_registry
                        .begin_session_with_down_facts(input_pointer_id, pointer_event.pointer_type, Some((button, pos)));
                }

                // Re-check capture after capture phase dispatch
                if let Some(captured_id) = domain_state.pointer_capture_manager.current_capture(input_pointer_id) {
                    // SPEC-HAL-038 Stage 8: During capture, route Down to captured widget
                    let mut local_event = pointer_event.clone();

                    if let Some(node_id) = tree.find_node_by_widget_id(captured_id) {
                        let scroll_offset = tree.cumulative_scroll_offset(node_id);
                        if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                            local_event.local_pos =
                                (pointer_event.global_pos.0 + scroll_offset.0 - abs_rect.x, pointer_event.global_pos.1 + scroll_offset.1 - abs_rect.y);
                        }
                    }

                    self.route_to_widget(tree, captured_id, &Event::Pointer(local_event), text_engine_ptr, domain_state, animation);
                } else if let Some((hr, route_origin)) = hit_result.as_ref() {
                    // SPEC-HAL-157: No capture, run target+bubble (capture already ran)
                    let target_id = hr.widget_id;

                    // SPEC-HAL-038 Stage 7: PointerDown implicitly sets hover
                    if input_pointer_type != PointerType::Touch {
                        self.update_hover(tree, Some(target_id), None, domain_state);
                    }

                    let event_path = self.build_event_path(tree, target_id);

                    // The first touch contact offers Scroll candidates along this routing path.
                    if touch_motion.is_some_and(|motion| motion.first_contact) {
                        let scroll_path = if *route_origin == PointerRouteOrigin::Overlay {
                            // A ScrollArea's own rail is in scope. An ancestor
                            // beneath another overlay is not its input owner.
                            std::slice::from_ref(&target_id)
                        } else {
                            event_path.as_slice()
                        };

                        for &owner in scroll_path {
                            if root.is_none_or(|root| tree.is_descendant_of_node(owner, root))
                                && Self::available_gesture_owner(tree, owner).is_some_and(|node| {
                                    node.widget.accepts_touch_scroll_gesture()
                                        && (!node.widget.touch_scroll_requires_overlay() || *route_origin == PointerRouteOrigin::Overlay)
                                        && node.widget.gesture_surface().contains(&GestureKind::Scroll)
                                })
                                && let Some(mount) = tree.concrete_mount(owner)
                            {
                                domain_state.gesture_registry.register_touch_scroll_candidate(pointer_id, mount);
                            }
                        }
                    }

                    // Record the touch Tap and any declared Drag before ordinary Down dispatch.
                    if !dismissal
                        && let Some(motion) = touch_motion
                        && let Some(tap) = Self::touch_tap_at(tree, hr, *route_origin, pos, root)
                    {
                        if let Some(axis) = tree
                            .find_by_id(target_id)
                            .and_then(|id| tree.node(id))
                            .filter(|node| node.widget.gesture_surface().contains(&GestureKind::Drag))
                            .and_then(|node| node.widget.touch_drag_axis(tap.target))
                        {
                            domain_state.gesture_registry.register_touch_drag(motion.press, tap.mount.clone(), axis);
                        }

                        domain_state.gesture_registry.register_touch_tap(motion.press, tap);
                    }

                    // SPEC-HAL-128 Stage 8: Register gesture candidates
                    if matches!(pointer_event.kind, PointerEventKind::Down)
                        || qualified_press
                            .as_ref()
                            .is_some_and(|press| domain_state.gesture_registry.session_id(pointer_id) == Some(press.session))
                    {
                        self.register_candidates_from_declarations(
                            tree,
                            &event_path,
                            input_pointer_id,
                            domain_state,
                            !matches!(pointer_event.kind, PointerEventKind::Down),
                        );
                    }

                    self.retire_invalid_absolute_geometry(tree, domain_state);

                    // Honor protected completion observed after geometry retirement.
                    if qualified_press
                        .as_ref()
                        .is_some_and(|press| press.has_protected_lineage() && press.state.get() == crate::core::event::PhysicalPressState::Completed)
                    {
                        self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                        return;
                    }

                    // SPEC-HAL-157 INV-PDOWN-ORDER-3 resumes at Target and Bubble without another Capture pass.
                    // SPEC-HAL-157 (INV-157-3): Run target+bubble only
                    if !dismissal {
                        self.dispatch_target_and_bubble(tree, &event_path, pointer_event.clone(), *route_origin, text_engine_ptr, domain_state, animation);
                    }
                }

                self.resolve_gesture_commits_for_pointer(tree, pointer_id, domain_state);
                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                // ===== PHASE 4: PostProcess =====
                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }

            // SPEC-HAL-079 Phase-2: Full pipeline enforcement for PointerUp
            FusedInputEvent::PointerUp { pos, button, .. } | FusedInputEvent::TouchUp { pos, button, .. } => {
                let pointer_id = input_pointer_id;
                let event_kind = "PointerUp";

                // Match release teardown to the active relative-pointer binding.
                let relative_binding = domain_state
                    .relative_pointer_authority
                    .as_ref()
                    .and_then(|authority| authority.active())
                    .map(|activation| activation.binding())
                    .filter(|binding| binding.pointer_id() == pointer_id);
                let completes_relative = relative_binding.is_some_and(|binding| binding.pointer_button() == button);

                // SPEC-HAL-038: Release scroll_capture_owner on PointerUp.
                if input_pointer_type != PointerType::Touch && domain_state.touch_scroll_source().is_none() && domain_state.scroll_capture_owner.is_some() {
                    tracing::debug!("SPEC-HAL-038: Scroll capture released on PointerUp");
                    domain_state.clear_wheel_scroll_capture();
                }

                // ===== PHASE 1: PreHitTest =====
                self.enter_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);

                // ===== PHASE 2: HitTest =====
                self.enter_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                let captured_id = domain_state.pointer_capture_manager.current_capture(input_pointer_id);
                let hit_result = if captured_id.is_none() { tree.hit_test_for_routing_in_root(pos.x, pos.y, root) } else { None };
                self.exit_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);

                // ===== PHASE 3: Routing =====
                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                let pointer_event = PointerEvent {
                    id:           input_pointer_id,
                    global_pos:   (pos.x, pos.y),
                    local_pos:    (pos.x, pos.y),
                    kind:         PointerEventKind::Up,
                    button:       Some(button),
                    modifiers:    self.current_modifiers,
                    pointer_type: input_pointer_type,
                };

                // Offer the final touch position to a winning gesture before considering a pending Tap.
                let pan_ended = touch_motion.is_some_and(|motion| {
                    self.route_active_touch_scroll(tree, motion, root, true, domain_state) || self.route_active_touch_drag(tree, motion, true, domain_state)
                });
                let pending = touch_motion.and_then(|motion| domain_state.gesture_registry.take_touch_tap(motion.press));

                if pan_ended {
                    // Final position already went to the winning gesture.
                } else if let (Some(pending), Some(motion)) = (pending, touch_motion) {
                    if motion.position.distance(motion.origin) < crate::core::input_fusion::DRAG_DISTANCE_THRESHOLD
                        && !domain_state.gesture_registry.is_committed(input_pointer_id)
                    {
                        if pending.target == crate::core::event::TouchTarget::DismissPopup {
                            let target = hit_result.as_ref().map(|(hit, _)| hit.widget_id);
                            if Self::touch_dismissal_at(tree, pos, target, root).as_ref() == Some(&pending) {
                                let owner = pending.mount.owner();
                                self.dismiss_outside_popup(tree, domain_state, text_engine, |tree| tree.dismiss_nonmodal_popup(owner).then_some(owner));
                            }
                        } else if let Some((hit, origin)) = hit_result.as_ref()
                            && Self::touch_tap_at(tree, hit, *origin, pos, root).as_ref() == Some(&pending)
                        {
                            if self.is_widget_focusable(tree, hit.widget_id) {
                                self.request_focus_from(tree, hit.widget_id, domain_state, Some(text_engine), FocusRequestOrigin::PointerHit);
                            }

                            #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
                            let host_choice = self.request_host_choice(tree, root, domain_state, &pending, motion, text_engine);
                            #[cfg(not(any(target_arch = "wasm32", target_os = "ios", test)))]
                            let host_choice = false;

                            // Editor Capture requires this target to have become the actual focus owner.
                            let editor_tap = pending.target == crate::core::event::TouchTarget::Editor;
                            if editor_tap
                                && domain_state.focus_manager.focused() == Some(hit.widget_id)
                                && domain_state.keyboard_mode != KeyboardAuthorityMode::Capture
                                && let Some(node) = tree.find_by_id(hit.widget_id)
                            {
                                self.enter_capture_with_text_engine(tree, hit.widget_id, node, domain_state, Some(text_engine));
                            }

                            let _handled = if host_choice {
                                true
                            } else {
                                self.dispatch_widget_input(
                                    tree,
                                    hit.widget_id,
                                    Some(&Event::Pointer(pointer_event)),
                                    EventPhase::Target,
                                    *origin,
                                    text_engine_ptr,
                                    domain_state,
                                    animation,
                                    WidgetInput::TouchTap(TouchTap {
                                        press:          motion.press,
                                        target:         pending.target,
                                        local_position: Point::new(hit.local_pos.0, hit.local_pos.1),
                                    }),
                                )
                            };

                            #[cfg(any(target_arch = "wasm32", test))]
                            if _handled && editor_tap {
                                self.touch_keyboard_activation = Some((motion, hit.widget_id));
                            }
                        }
                    }
                } else if let Some(captured_id) = captured_id {
                    // Route Up to captured widget
                    let mut local_event = pointer_event.clone();

                    if let Some(node_id) = tree.find_node_by_widget_id(captured_id) {
                        let scroll_offset = tree.cumulative_scroll_offset(node_id);
                        if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                            local_event.local_pos = (pos.x + scroll_offset.0 - abs_rect.x, pos.y + scroll_offset.1 - abs_rect.y);
                        }
                    }

                    self.route_to_widget(tree, captured_id, &Event::Pointer(local_event), text_engine_ptr, domain_state, animation);
                } else if let Some((hit_result, route_origin)) = hit_result {
                    // No capture: route through event path
                    let event_path = self.build_event_path(tree, hit_result.widget_id);
                    self.dispatch_pointer_event(tree, &event_path, pointer_event, route_origin, text_engine_ptr, domain_state, animation);
                }

                self.resolve_gesture_commits_for_pointer(tree, pointer_id, domain_state);
                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                // ===== PHASE 4: PostProcess =====
                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);

                // SPEC-HAL-128 Stage 3.H: Session teardown on PointerUp
                // INV-LIFE-ORDER: Teardown order is:
                //   1. Deliver PointerUp (if captured) - done above in dispatch
                //   2. Resolve pending gesture commits - done above before PostProcess
                //   3. Release capture - done below
                //   4. Clear gesture session - done below
                // INV-PC3: Capture ends on pointer up
                // INV-PC-UP: PointerUp was delivered BEFORE we reach this point
                // INV-079-SESSION-TEARDOWN-IN-POSTPROCESS: Session teardown MUST be in PostProcess
                #[cfg(debug_assertions)]
                debug_assert!(
                    self.current_phase.get() == Some(InputPipelinePhase::PostProcess),
                    "INV-079-SESSION-TEARDOWN-IN-POSTPROCESS: PointerUp teardown outside PostProcess"
                );

                if completes_relative {
                    self.terminate_relative_pointer(Some(tree), domain_state, RelativePointerExit::Completed, self.relative_window_facts.get());
                } else if relative_binding.is_none() {
                    self.restore_hidden_cursor_for_capture(input_pointer_id, domain_state);
                    domain_state.pointer_capture_manager.cancel_capture(input_pointer_id);
                    if pointer_id == PointerId::MOUSE {
                        domain_state.pointer_capture.release();
                    }

                    domain_state.gesture_registry.clear_candidates(input_pointer_id);
                    domain_state.end_touch_scroll(input_pointer_id);
                }

                // INV-PC-3: No capture exists after PostProcess completes
                #[cfg(debug_assertions)]
                if relative_binding.is_none() || completes_relative {
                    debug_assert!(
                        !domain_state.pointer_capture_manager.is_captured(input_pointer_id),
                        "INV-PC-3 VIOLATION: Capture persists after PointerUp PostProcess"
                    );
                }

                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }

            FusedInputEvent::TouchCancel { pointer_id, .. } => {
                let event_kind = "TouchCancel";
                self.enter_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);
                self.enter_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);
                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                self.cancel_pointer_session_with_tree(tree, pointer_id, CancellationReason::SystemCancel, domain_state);
                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }

            // SPEC-HAL-079 Phase-2: Full pipeline enforcement for DragStart
            FusedInputEvent::DragStart { origin, button, .. } => {
                let pointer_id = PointerId::MOUSE;
                let event_kind = "DragStart";

                // ===== PHASE 1: PreHitTest =====
                self.enter_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);

                // ===== PHASE 2: HitTest =====
                self.enter_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                let captured_id = domain_state.pointer_capture_manager.current_capture(PointerId::MOUSE);
                self.exit_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);

                // ===== PHASE 3: Routing =====
                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                // SPEC-HAL-128: Route DragStart to captured widget for explicit activation.
                let pointer_event = PointerEvent {
                    id:           PointerId::MOUSE,
                    global_pos:   (origin.x, origin.y),
                    local_pos:    (origin.x, origin.y),
                    kind:         PointerEventKind::DragStart,
                    button:       Some(button),
                    modifiers:    self.current_modifiers,
                    pointer_type: PointerType::Mouse,
                };

                if let Some(captured_id) = captured_id {
                    if let Some(owner) = domain_state.native_geometry.as_mut() {
                        owner.qualify_start_hit(Some(captured_id));
                    }

                    let mut local_event = pointer_event.clone();

                    if let Some(node_id) = tree.find_node_by_widget_id(captured_id) {
                        let scroll_offset = tree.cumulative_scroll_offset(node_id);
                        if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                            local_event.local_pos = (origin.x + scroll_offset.0 - abs_rect.x, origin.y + scroll_offset.1 - abs_rect.y);
                        }
                    }

                    self.route_to_widget(tree, captured_id, &Event::Pointer(local_event), text_engine_ptr, domain_state, None);

                    // SPEC-HAL-241: Check if captured widget wants to initiate drag-and-drop
                    if let Some(node_id) = tree.find_node_by_widget_id(captured_id) {
                        if let Some(payload) = tree.query_drag_payload(node_id) {
                            let source_size = tree
                                .get_rect(node_id)
                                .map(|r| crate::core::math::Size::new(r.width, r.height))
                                .unwrap_or(crate::core::math::Size::new(100.0, 30.0));

                            domain_state
                                .drag_drop
                                .start(DragSession::new(captured_id, payload, Point::new(origin.x, origin.y), source_size));
                        }
                    }
                } else if let Some((hit_result, route_origin)) = tree.hit_test_for_routing_in_root(origin.x, origin.y, root) {
                    let target_id = hit_result.widget_id;

                    if let Some(owner) = domain_state.native_geometry.as_mut() {
                        owner.qualify_start_hit(Some(target_id));
                    }

                    let event_path = self.build_event_path(tree, target_id);
                    self.dispatch_pointer_event(tree, &event_path, pointer_event, route_origin, text_engine_ptr, domain_state, None);
                } else if let Some(owner) = domain_state.native_geometry.as_mut() {
                    owner.qualify_start_hit(None);
                }

                // Retire a tentative native operation that did not become ready at this start.
                if let Some(owner) = domain_state.native_geometry.as_mut()
                    && owner.tentative_id().is_some() && !owner.ready_for_commit()
                {
                    owner.retire_tentative(&mut domain_state.gesture_registry);

                    if !domain_state.gesture_registry.has_candidates(pointer_id) && !domain_state.pointer_capture_manager.is_captured(pointer_id) {
                        domain_state.gesture_registry.clear_candidates(pointer_id);
                    }
                }

                self.resolve_gesture_commits_for_pointer(tree, pointer_id, domain_state);
                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                // ===== PHASE 4: PostProcess =====
                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }

            // SPEC-HAL-079 Phase-2: Full pipeline enforcement for DragUpdate
            FusedInputEvent::DragUpdate { current, .. } => {
                let pointer_id = PointerId::MOUSE;
                let event_kind = "DragUpdate";

                // SPEC-HAL-038: Do NOT release scroll_capture_owner on DragUpdate.

                // ===== PHASE 1: PreHitTest =====
                self.enter_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);

                // ===== PHASE 2: HitTest =====
                self.enter_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                let captured_id = domain_state.pointer_capture_manager.current_capture(PointerId::MOUSE);
                self.exit_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);

                // ===== PHASE 3: Routing =====
                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                let pointer_event = PointerEvent {
                    id:           PointerId::MOUSE,
                    global_pos:   (current.x, current.y),
                    local_pos:    (current.x, current.y),
                    kind:         PointerEventKind::Move,
                    button:       None,
                    modifiers:    self.current_modifiers,
                    pointer_type: PointerType::Mouse,
                };

                if let Some(captured_id) = captured_id {
                    let mut local_event = pointer_event.clone();

                    if let Some(node_id) = tree.find_node_by_widget_id(captured_id) {
                        let scroll_offset = tree.cumulative_scroll_offset(node_id);
                        if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                            local_event.local_pos = (current.x + scroll_offset.0 - abs_rect.x, current.y + scroll_offset.1 - abs_rect.y);
                        }
                    }

                    self.route_to_widget(tree, captured_id, &Event::Pointer(local_event), text_engine_ptr, domain_state, None);
                }

                // SPEC-HAL-241: Track drop target enter/leave during active drag session
                if domain_state.drag_drop.active() {
                    let payload_type = domain_state.drag_drop.session().unwrap().payload_type;
                    let old_target = domain_state.drag_drop.session().unwrap().current_target;

                    // Hit test at current position to find widget under cursor
                    let new_target = tree.hit_test_for_routing_in_root(current.x, current.y, root).and_then(|(hit, _)| {
                        // Walk up from hit widget to find first eligible drop target
                        Self::find_eligible_drop_target(tree, hit.widget_id, payload_type)
                    });

                    if new_target != old_target {
                        // Leave old target
                        if let Some(old_id) = old_target {
                            if let Some(node_id) = tree.find_node_by_widget_id(old_id) {
                                if let Some(node) = tree.node_mut(node_id) {
                                    node.widget.on_drag_leave();
                                }
                            }
                        }

                        // Enter new target
                        if let Some(new_id) = new_target {
                            if let Some(node_id) = tree.find_node_by_widget_id(new_id) {
                                if let Some(node) = tree.node_mut(node_id) {
                                    node.widget.on_drag_enter();
                                }
                            }
                        }

                        let session = domain_state.drag_drop.session_mut().unwrap();
                        session.current_target = new_target;
                    }

                    // Update current position
                    let session = domain_state.drag_drop.session_mut().unwrap();
                    session.current_pos = Point::new(current.x, current.y);
                }

                self.resolve_gesture_commits_for_pointer(tree, pointer_id, domain_state);
                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                // ===== PHASE 4: PostProcess =====
                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }

            // SPEC-HAL-079 Phase-2: Full pipeline enforcement for DragEnd
            FusedInputEvent::DragEnd {
                current, button, cancelled, ..
            } => {
                let pointer_id = PointerId::MOUSE;
                let event_kind = "DragEnd";

                // Settle explicit cancellation of the matching relative operation before drag routing.
                let relative_drag = domain_state
                    .relative_pointer_authority
                    .as_ref()
                    .and_then(|authority| authority.active())
                    .is_some_and(|activation| activation.binding().pointer_button() == button);

                if relative_drag && cancelled {
                    self.cancel_active_relative_with_tree(
                        tree,
                        domain_state,
                        RelativePointerCancellationReason::ExplicitSemanticCancel,
                        self.relative_window_facts.get(),
                    );
                }

                // SPEC-HAL-038: Do NOT release scroll_capture_owner on DragEnd.

                // ===== PHASE 1: PreHitTest =====
                self.enter_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);

                // ===== PHASE 2: HitTest =====
                self.enter_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                let captured_id = domain_state.pointer_capture_manager.current_capture(PointerId::MOUSE);
                self.exit_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);

                // ===== PHASE 3: Routing =====
                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                if !cancelled && !relative_drag {
                    let pointer_event = PointerEvent {
                        id:           PointerId::MOUSE,
                        global_pos:   (current.x, current.y),
                        local_pos:    (current.x, current.y),
                        kind:         PointerEventKind::Up,
                        button:       Some(button),
                        modifiers:    self.current_modifiers,
                        pointer_type: PointerType::Mouse,
                    };

                    if let Some(captured_id) = captured_id {
                        let mut local_event = pointer_event.clone();

                        if let Some(node_id) = tree.find_node_by_widget_id(captured_id) {
                            let scroll_offset = tree.cumulative_scroll_offset(node_id);
                            if let Some(abs_rect) = tree.get_absolute_paint_rect(node_id) {
                                local_event.local_pos = (current.x + scroll_offset.0 - abs_rect.x, current.y + scroll_offset.1 - abs_rect.y);
                            }
                        }

                        self.route_to_widget(tree, captured_id, &Event::Pointer(local_event), text_engine_ptr, domain_state, None);
                    }
                }

                // Cancelled absolute drags skip Up and commit resolution; terminal cancellation runs in PostProcess.
                if !cancelled || relative_drag {
                    self.resolve_gesture_commits_for_pointer(tree, pointer_id, domain_state);
                }

                // SPEC-HAL-241: End drag-and-drop session
                if domain_state.drag_drop.active() {
                    // Deliver drop payload via begin_fade_out (keeps session alive for ghost)
                    let had_target = domain_state.drag_drop.session().and_then(|s| s.current_target);

                    if let Some(payload) = domain_state.drag_drop.begin_fade_out() {
                        if !cancelled {
                            if let Some(target_id) = had_target {
                                if let Some(node_id) = tree.find_node_by_widget_id(target_id) {
                                    if let Some(node) = tree.node_mut(node_id) {
                                        node.widget.on_drop(payload);
                                        node.widget.on_drag_leave();
                                    }
                                }
                            }
                        } else if let Some(target_id) = had_target {
                            // Cancel: clear highlight on current target
                            if let Some(node_id) = tree.find_node_by_widget_id(target_id) {
                                if let Some(node) = tree.node_mut(node_id) {
                                    node.widget.on_drag_leave();
                                }
                            }
                        }
                    }
                }

                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                // ===== PHASE 4: PostProcess =====
                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);

                // SPEC-HAL-128: Session teardown on DragEnd (both cancelled and non-cancelled)
                // INV-PC3: Capture ends when drag interaction completes
                // INV-079-SESSION-TEARDOWN-IN-POSTPROCESS: Session teardown MUST be in PostProcess
                #[cfg(debug_assertions)]
                debug_assert!(
                    self.current_phase.get() == Some(InputPipelinePhase::PostProcess),
                    "INV-079-SESSION-TEARDOWN-IN-POSTPROCESS: DragEnd teardown outside PostProcess"
                );

                if !relative_drag && cancelled {
                    self.cancel_pointer_session_with_tree(tree, pointer_id, CancellationReason::SystemCancel, domain_state);
                } else if !relative_drag {
                    self.restore_hidden_cursor_for_capture(PointerId::MOUSE, domain_state);
                    domain_state.pointer_capture_manager.cancel_capture(PointerId::MOUSE);
                    domain_state.pointer_capture.release();

                    domain_state.gesture_registry.clear_candidates(PointerId::MOUSE);
                }

                // INV-PC-3: No capture exists after PostProcess completes
                #[cfg(debug_assertions)]
                if !relative_drag || cancelled {
                    debug_assert!(
                        !domain_state.pointer_capture_manager.is_captured(PointerId::MOUSE),
                        "INV-PC-3 VIOLATION: Capture persists after DragEnd PostProcess"
                    );
                }

                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }

            // SPEC-HAL-079 Phase-2: Full pipeline enforcement for Scroll
            FusedInputEvent::Scroll { pos, delta, .. } => {
                let pointer_id = PointerId::MOUSE;
                let event_kind = "Scroll";

                // ===== PHASE 1: PreHitTest =====
                self.enter_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);

                // ===== PHASE 2: HitTest =====
                self.enter_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                let pan_active = domain_state.touch_scroll_source().is_some();
                let hit_result = if pan_active { None } else { tree.hit_test_for_routing_in_root(pos.x, pos.y, root) };
                self.exit_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);

                // ===== PHASE 3: Routing =====
                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                if let Some((hit_result, route_origin)) = hit_result {
                    let target_id = hit_result.widget_id;
                    let event_path = self.build_event_path(tree, target_id);

                    // Find nearest scrollable ancestor (target → root)
                    let mut scroll_target = None;
                    for i in (0..event_path.len()).rev() {
                        let widget_id = event_path[i];
                        if let Some(node_id) = tree.find_node_by_widget_id(widget_id) {
                            let wants_scroll = tree.node(node_id).map(|node| node.widget.wants_scroll()).unwrap_or(false);

                            if wants_scroll {
                                scroll_target = Some(widget_id);
                                break;
                            }
                        }
                    }

                    if let Some(scroll_widget_id) = scroll_target {
                        domain_state.interrupt_kinetic_scroll();
                        domain_state.scroll_capture_owner = Some(scroll_widget_id);

                        let pointer_event = PointerEvent {
                            id:           PointerId::MOUSE,
                            global_pos:   (pos.x, pos.y),
                            local_pos:    (pos.x, pos.y),
                            kind:         PointerEventKind::Scroll {
                                delta_x: delta.0,
                                delta_y: delta.1,
                            },
                            button:       None,
                            modifiers:    self.current_modifiers,
                            pointer_type: PointerType::Mouse,
                        };

                        let event_path = self.build_event_path(tree, scroll_widget_id);
                        self.dispatch_pointer_event(tree, &event_path, pointer_event, route_origin, text_engine_ptr, domain_state, animation.take());
                    } else {
                        // No scrollable widget found — clear stale capture
                        domain_state.clear_wheel_scroll_capture();
                    }
                } else {
                    // Hit-test missed — clear stale capture
                    domain_state.clear_wheel_scroll_capture();
                }

                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                // ===== PHASE 4: PostProcess =====
                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }

            FusedInputEvent::KeyDown {
                time,
                key_code,
                physical_key,
                reservation,
                modifiers,
                repeat,
                ..
            } => {
                // Resolve observed reservations before ordinary keyboard routing.
                if let Some(reservation) = reservation {
                    if reservation == crate::core::event::KeyboardKeyReservation::Clipboard
                        && Self::physical_keyboard_capture_owner(tree, domain_state).is_some()
                    {
                        domain_state.swallow_text_at = Some(time);
                    } else {
                        self.interrupt_physical_keyboard_capture(
                            tree,
                            domain_state,
                            crate::core::event::KeyboardCaptureInterruption {
                                reason: crate::core::event::KeyboardCaptureInterruptionReason::Reserved(reservation),
                                key:    Some(KeyEvent {
                                    key_code,
                                    physical_key,
                                    is_down: true,
                                    is_repeat: repeat,
                                    modifiers,
                                    text: None,
                                }),
                            },
                            text_engine,
                        );
                        if reservation == crate::core::event::KeyboardKeyReservation::Fullscreen {
                            domain_state.swallow_text_at = Some(time);
                        }
                        return;
                    }
                }

                // Escape interrupts physical Capture before entering the ordinary key pipeline.
                if key_code == KeyCode::Escape
                    && self.interrupt_physical_keyboard_capture(
                        tree,
                        domain_state,
                        crate::core::event::KeyboardCaptureInterruption {
                            reason: crate::core::event::KeyboardCaptureInterruptionReason::Escape,
                            key:    Some(KeyEvent {
                                key_code,
                                physical_key,
                                is_down: true,
                                is_repeat: repeat,
                                modifiers,
                                text: None,
                            }),
                        },
                        text_engine,
                    )
                {
                    domain_state.swallow_text_at = Some(time);
                    return;
                }

                // SPEC-HAL-079 Phase-2: Full pipeline enforcement for KeyDown
                let pointer_id = PointerId::MOUSE; // Keyboard events use MOUSE as synthetic ID
                let event_kind = "KeyDown";

                // Update current modifiers state for pointer events
                self.current_modifiers = modifiers;

                // SPEC-HAL-268: Double-tap Ctrl detection
                if key_code == KeyCode::Control && !repeat {
                    match self.ctrl_double_tap {
                        CtrlDoubleTapState::WaitingSecondPress(t) if t.elapsed() < std::time::Duration::from_millis(300) => {
                            self.ctrl_double_tap = CtrlDoubleTapState::Active;
                        }
                        _ => {
                            // First press or timeout — reset (will transition on release)
                            self.ctrl_double_tap = CtrlDoubleTapState::Idle;
                        }
                    }
                }

                // Any non-modifier key aborts waiting state
                if !matches!(key_code, KeyCode::Control | KeyCode::Shift | KeyCode::Alt | KeyCode::Meta) {
                    if matches!(self.ctrl_double_tap, CtrlDoubleTapState::WaitingSecondPress(_)) {
                        self.ctrl_double_tap = CtrlDoubleTapState::Idle;
                    }
                }

                // ===== PHASE 1: PreHitTest =====
                self.enter_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);

                // ===== PHASE 2: HitTest (no-op for keyboard) =====
                self.enter_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);

                // ===== PHASE 3: Routing =====
                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                // PointerDriven Navigation admits no widget/key fallback except structural Escape.
                if domain_state.ui_interaction_policy() == crate::core::event::UiInteractionPolicy::PointerDriven
                    && domain_state.keyboard_mode == KeyboardAuthorityMode::Navigation
                    && key_code != KeyCode::Escape
                {
                    domain_state.swallow_text_at = Some(time);
                    self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                    return;
                }

                // Framework-level hjkl→Arrows + i→Enter translation (Navigation mode only).
                // In Capture mode keys pass through unchanged so 'h' etc. type the letter.
                let translated_key = if domain_state.keyboard_mode == KeyboardAuthorityMode::Navigation {
                    match key_code {
                        KeyCode::Character('h') => KeyCode::Left,
                        KeyCode::Character('j') => KeyCode::Down,
                        KeyCode::Character('k') => KeyCode::Up,
                        KeyCode::Character('l') => KeyCode::Right,
                        KeyCode::Character('i') => KeyCode::Enter,
                        other => other,
                    }
                } else {
                    key_code
                };

                // SPEC-HAL-107: Build KeyEvent first, dispatch to focused widget before fallbacks
                let key_event = KeyEvent {
                    key_code: translated_key,
                    physical_key,
                    is_down: true,
                    is_repeat: repeat,
                    modifiers,
                    text: None,
                };

                // SPEC-HAL-107: If there's a focused widget, dispatch to it first.
                // If it handles the key, skip all fallback logic.
                if let Some(focused_id) = domain_state.focus_manager.focused() {
                    let tab_navigation = domain_state.keyboard_mode == KeyboardAuthorityMode::Navigation
                        && tree
                            .find_node_by_widget_id(focused_id)
                            .and_then(|node| tree.node(node))
                            .and_then(|node| node.widget.as_any().downcast_ref::<crate::widgets::tab_bar::TabBar>())
                            .is_some_and(|bar| {
                                bar.navigation_enabled()
                                    && match bar.axis() {
                                        crate::core::layout::Axis::Horizontal => matches!(translated_key, KeyCode::Left | KeyCode::Right),
                                        crate::core::layout::Axis::Vertical => matches!(translated_key, KeyCode::Up | KeyCode::Down),
                                    }
                            });

                    // Retain this occurrence for cue restoration across widget delivery.
                    let activation_mount = if tab_navigation || (!repeat && matches!(translated_key, KeyCode::Enter | KeyCode::Space)) {
                        tree.concrete_mount(focused_id)
                    } else {
                        None
                    };

                    let handled =
                        self.dispatch_to_widget(tree, focused_id, &Event::Key(key_event.clone()), EventPhase::Target, text_engine_ptr, domain_state, None);

                    if handled {
                        if tab_navigation {
                            // Roving already invalidates this owner for the
                            // current input frame; restore the ordinary cue
                            // without introducing a continuous-frame request.
                            domain_state.focus_manager.restore_navigation_cue(activation_mount);
                        } else {
                            self.note_keyboard_focus_cue(activation_mount, domain_state);
                        }

                        // Report consumption to this invocation's qualified App fallback outcome.
                        if let Some((_, outcome)) = captured_app.as_mut() {
                            **outcome = CapturedAppKeyOutcome::WidgetHandled;
                        }

                        // SPEC-HAL-176: Widget consumed the Key — arm the
                        // paired-TextInput suppression so the residue Text
                        // event from this same physical press (matched by
                        // `time` assigned in platform/window.rs
                        // convert_window_event) is swallowed by
                        // dispatch_engine_action's TextInput branch instead
                        // of reaching the widget. Symmetric to the engine-
                        // level consumption flag write in
                        // dispatch_engine_action's KeyDown branch.
                        domain_state.swallow_text_at = Some(time);

                        // INV-079-NO-SKIP-PHASES: Complete remaining phases before return
                        self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                        return;
                    }
                }

                // Only an unhandled qualified captured key can return to this App invocation.
                if let Some((_, outcome)) = captured_app.as_mut() {
                    **outcome = CapturedAppKeyOutcome::AppFallback;
                    self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                    return;
                }

                // HAL328 §§2.3/20: no App recipient is not permission to
                // reinterpret an unhandled modified key as focus navigation.
                if domain_state.keyboard_mode == KeyboardAuthorityMode::Capture && (modifiers.ctrl || modifiers.alt || modifiers.meta) {
                    self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                    return;
                }

                // SPEC-HAL-176: In Capture mode, widget owns all keys.
                // If widget didn't handle the key, no fallback navigation.
                // Plain Tab/Shift+Tab proceed to the original focus-navigation chain.
                // (Escape is handled by app.rs engine action dispatch before reaching here.)
                let tab_from_capture = domain_state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture && key_code == KeyCode::Tab;
                if domain_state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture {
                    if key_code == KeyCode::Tab {
                        if !self.interrupt_physical_keyboard_capture(
                            tree,
                            domain_state,
                            crate::core::event::KeyboardCaptureInterruption {
                                reason: crate::core::event::KeyboardCaptureInterruptionReason::Tab,
                                key:    Some(key_event.clone()),
                            },
                            text_engine,
                        ) {
                            domain_state.keyboard_mode = crate::core::event::KeyboardAuthorityMode::Navigation;
                            let te = unsafe { &mut *text_engine_ptr.unwrap() };
                            self.notify_capture_leave(tree, domain_state, te);
                        }

                        // PointerDriven releases Capture without starting focus traversal.
                        if domain_state.ui_interaction_policy() == crate::core::event::UiInteractionPolicy::PointerDriven {
                            self.continuous_frames_requested = true;
                            domain_state.swallow_text_at = Some(time);
                            self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                            return;
                        }
                    } else {
                        self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);
                        self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                        self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                        return;
                    }
                }

                // Fallback logic: only reached if no focused widget or widget didn't handle key

                // SPEC-HAL-038 Stage 5: Offer Escape to structural owners before navigation fallbacks.
                if key_code == KeyCode::Escape {
                    if self.handle_escape(tree, domain_state) {
                        // INV-079-NO-SKIP-PHASES: Complete remaining phases before return
                        self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                        return;
                    }
                    // ESC unhandled, fall through to normal routing
                }

                // SPEC-HAL-038 Stage 6: Intercept Enter/Space for keyboard activation
                // Only on initial press (not repeat) to prevent spam activations
                if matches!(key_code, KeyCode::Enter | KeyCode::Space) && !repeat {
                    if self.dispatch_projected_keyboard(tree, root, domain_state, &key_event) {
                        // INV-079-NO-SKIP-PHASES: Complete remaining phases before return
                        self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                        return;
                    }

                    let mount = domain_state.focus_manager.focused_mount(tree);
                    if self.activate_focused_widget_with_key(tree, domain_state, animation.take(), Some(&key_event)) {
                        self.note_keyboard_focus_cue(mount, domain_state);
                        // INV-079-NO-SKIP-PHASES: Complete remaining phases before return
                        self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                        return;
                    }
                    // No focused widget or widget doesn't accept activation, fall through
                }

                // SPEC-HAL-038 Stage 2: Intercept Tab for focus navigation
                if key_code == KeyCode::Tab && !(modifiers.ctrl || modifiers.alt || modifiers.meta) {
                    if let Some(root_id) = root {
                        let reverse = modifiers.shift;
                        if self.handle_tab_navigation(tree, root_id, reverse, domain_state) {
                            self.note_keyboard_focus_cue(domain_state.focus_manager.focused_mount(tree), domain_state);
                        }

                        // SPEC-HAL-328 §3.7: Tab auto-capture chain. If Tab
                        // came from Capture mode and the new target is
                        // capture_eligible, enter Capture on it.
                        if tab_from_capture {
                            if let Some(new_id) = domain_state.focus_manager.focused() {
                                if let Some(node_id) = tree.find_node_by_widget_id(new_id) {
                                    let eligible = tree
                                        .node(node_id)
                                        .is_some_and(|node| node.widget.capture_eligible() && tree.composite_choice_input_ready(node));
                                    if eligible {
                                        domain_state.keyboard_mode = crate::core::event::KeyboardAuthorityMode::Capture;
                                        self.invoke_composite_lifecycle(
                                            tree,
                                            new_id,
                                            CompositeLifecycle::CaptureEnter,
                                            domain_state,
                                            text_engine_ptr,
                                            false,
                                            false,
                                        );
                                    }
                                }
                            }

                            // SPEC-HAL-328 §15: request the next admitted repaint
                            // for this mode transition.
                            self.continuous_frames_requested = true;
                        }

                        // INV-079-NO-SKIP-PHASES: Complete remaining phases before return
                        self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                        // Tab handled, skip normal routing
                        return;
                    }
                    // No root provided, fall through to normal routing
                }

                // SPEC-HAL-326: Tree-structured Left/Right fallback.
                // Only reached if widget didn't handle Left/Right.
                if matches!(translated_key, KeyCode::Left | KeyCode::Right) {
                    let direction = if translated_key == KeyCode::Left { Direction::Left } else { Direction::Right };
                    if let Some(focused_id) = domain_state.focus_manager.focused() {
                        if let Some(target) = Self::navigate_tree_structured(tree, focused_id, direction) {
                            self.request_focus_for_widget_directional(tree, target, direction, domain_state);
                            self.note_keyboard_focus_cue(tree.concrete_mount(target), domain_state);
                            self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                            return;
                        }
                    }
                }

                // SPEC-HAL-131C G.4 resolves logical navigation before ordinary spatial fallback.
                if matches!(key_code, KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown | KeyCode::Home | KeyCode::End)
                    && self.dispatch_projected_keyboard(tree, root, domain_state, &key_event)
                {
                    // INV-079-NO-SKIP-PHASES: Complete remaining phases before return
                    self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                    return;
                }

                match translated_key {
                    KeyCode::Left | KeyCode::Right => {
                        // SPEC-HAL-328 §8.4: Tree navigation wins when an
                        // axis ancestor exists. If no ancestor declares an
                        // axis, spatial navigation is the sole resolver.
                        let direction = if translated_key == KeyCode::Left { Direction::Left } else { Direction::Right };
                        if let Some(focused_id) = domain_state.focus_manager.focused() {
                            let has_axis_container = tree
                                .find_node_by_widget_id(focused_id)
                                .and_then(|node_id| find_axis_container(tree, node_id))
                                .is_some();
                            if let Some(target) = Self::navigate_tree_structured(tree, focused_id, direction) {
                                self.request_focus_for_widget_directional(tree, target, direction, domain_state);
                                self.note_keyboard_focus_cue(tree.concrete_mount(target), domain_state);
                                self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                                return;
                            }

                            // An axis ancestor excludes geometric fallback even when its tree step finds no target.
                            if !has_axis_container {
                                if let Some(root_id) = root {
                                    if self.navigate_directional(tree, root_id, direction, domain_state) {
                                        self.note_keyboard_focus_cue(domain_state.focus_manager.focused_mount(tree), domain_state);
                                        self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                                        return;
                                    }
                                }
                            }
                        } else if let Some(root_id) = root {
                            if self.navigate_directional(tree, root_id, direction, domain_state) {
                                self.note_keyboard_focus_cue(domain_state.focus_manager.focused_mount(tree), domain_state);
                                self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                                return;
                            }
                        }
                    }
                    KeyCode::Up | KeyCode::Down => {
                        // Tree navigation first, geometric fallback for Up/Down
                        let direction = if translated_key == KeyCode::Up { Direction::Up } else { Direction::Down };
                        if let Some(focused_id) = domain_state.focus_manager.focused() {
                            if let Some(target) = Self::navigate_tree_structured(tree, focused_id, direction) {
                                self.request_focus_for_widget_directional(tree, target, direction, domain_state);
                                self.note_keyboard_focus_cue(tree.concrete_mount(target), domain_state);
                                self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                                return;
                            }
                        }

                        // Geometric fallback for Up/Down only
                        if let Some(root_id) = root {
                            if self.navigate_directional(tree, root_id, direction, domain_state) {
                                self.note_keyboard_focus_cue(domain_state.focus_manager.focused_mount(tree), domain_state);
                                self.complete_remaining_phases(InputPipelinePhase::Routing, pointer_id, event_kind);
                                return;
                            }
                        }
                    }
                    _ => {}
                }

                // No fallback handled it, route normally (will be a no-op if already dispatched)
                self.route_focused_key_event(tree, key_event, domain_state, animation.take());

                // ===== End of PHASE 3: Routing =====
                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                // ===== PHASE 4: PostProcess =====
                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }

            FusedInputEvent::KeyUp {
                key_code,
                physical_key,
                reservation,
                modifiers,
                ..
            } => {
                // Qualify reservations and policy before updating availability for this release.
                let reservation_refused = reservation.is_some()
                    && !(reservation == Some(crate::core::event::KeyboardKeyReservation::Clipboard)
                        && Self::physical_keyboard_capture_owner(tree, domain_state).is_some());
                let route_key = domain_state.ui_interaction_policy() != crate::core::event::UiInteractionPolicy::PointerDriven
                    || domain_state.keyboard_mode == KeyboardAuthorityMode::Capture;
                crate::core::widget_availability::observe_keyboard_boundary(tree, domain_state, &event, reservation_refused || !route_key);
                if reservation_refused {
                    return;
                }

                // SPEC-HAL-079 Phase-2: Full pipeline enforcement for KeyUp
                let pointer_id = PointerId::MOUSE; // Keyboard events use MOUSE as synthetic ID
                let event_kind = "KeyUp";

                // Update current modifiers state for pointer events
                self.current_modifiers = modifiers;

                // SPEC-HAL-268: Double-tap Ctrl detection
                if key_code == KeyCode::Control {
                    match self.ctrl_double_tap {
                        CtrlDoubleTapState::Active => {
                            // Ctrl released while active — deactivate
                            self.ctrl_double_tap = CtrlDoubleTapState::Idle;
                        }
                        CtrlDoubleTapState::Idle => {
                            // First Ctrl release — start waiting for second press
                            self.ctrl_double_tap = CtrlDoubleTapState::WaitingSecondPress(web_time::Instant::now());
                        }
                        CtrlDoubleTapState::WaitingSecondPress(_) => {
                            // Released again while waiting — reset
                            self.ctrl_double_tap = CtrlDoubleTapState::Idle;
                        }
                    }
                }

                // ===== PHASE 1: PreHitTest =====
                self.enter_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);

                // ===== PHASE 2: HitTest (no-op for keyboard) =====
                self.enter_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);

                // ===== PHASE 3: Routing =====
                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                let key_event = KeyEvent {
                    key_code,
                    physical_key,
                    is_down: false,
                    is_repeat: false,
                    modifiers,
                    text: None,
                };
                if route_key {
                    self.route_focused_key_event(tree, key_event, domain_state, animation.take());
                }

                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                // ===== PHASE 4: PostProcess =====
                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }

            FusedInputEvent::TextInput { time, text, modifiers, .. } => {
                // Consume paired-text suppression before policy checks or widget dispatch.
                if domain_state.swallow_text_at.take() == Some(time) {
                    return;
                }

                // PointerDriven admits text only while this domain is in Capture.
                if domain_state.ui_interaction_policy() == crate::core::event::UiInteractionPolicy::PointerDriven
                    && domain_state.keyboard_mode != KeyboardAuthorityMode::Capture
                {
                    return;
                }

                // SPEC-HAL-176: TextInput is a one-shot Press event for
                // composed/IME text. It is dispatched as a Text event
                // to the focused widget — meaningful only in Capture
                // mode where TextField/TextArea consume it for
                // insertion. Bindings (hjkl, 'i', etc.) flow through
                // paired Key events emitted alongside by the platform
                // layer; route_input_event's KeyDown branch handles
                // their translation and widget dispatch. No translation
                // or binding lookup happens here.
                let pointer_id = PointerId::MOUSE;
                let event_kind = "TextInput";

                self.enter_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PreHitTest, pointer_id, event_kind);

                self.enter_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::HitTest, pointer_id, event_kind);

                self.enter_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                if let Some(focused_id) = domain_state.focus_manager.focused() {
                    let text_event = crate::core::event::TextInputEvent { text, modifiers };
                    self.dispatch_to_widget(tree, focused_id, &Event::Text(text_event), EventPhase::Target, text_engine_ptr, domain_state, None);
                }

                self.exit_phase(InputPipelinePhase::Routing, pointer_id, event_kind);

                self.enter_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
                self.exit_phase(InputPipelinePhase::PostProcess, pointer_id, event_kind);
            }

            FusedInputEvent::Shortcut { .. } => {
                // Shortcut events are handled at fusion level
                // For now, log and ignore - can be extended later
                tracing::debug!("Shortcut event received (not routed to widgets yet)");
            }

            FusedInputEvent::FocusChanged { focused, .. } => {
                // SPEC-HAL-038 Stage 9/10: Window focus events are internal only (not dispatched to widgets)
                if !focused {
                    // Window deactivation: remember focus before clearing
                    if let Some(current_focus) = domain_state.focus_manager.focused() {
                        domain_state.focus_manager.remember_focus(current_focus);
                        tracing::debug!("SPEC-HAL-038 Stage 10: Remembered focus {:?} before deactivation", current_focus.0);
                    }
                    self.cancel_all_pointer_sessions_with_tree(tree, CancellationReason::SystemCancel, domain_state);
                    self.clear_hover(tree, domain_state);
                    self.interrupt_physical_keyboard_capture(
                        tree,
                        domain_state,
                        crate::core::event::KeyboardCaptureInterruption {
                            reason: crate::core::event::KeyboardCaptureInterruptionReason::FocusLost,
                            key:    None,
                        },
                        text_engine,
                    );
                    self.clear_focus(tree, domain_state);

                    // Reset modifier state on focus loss.
                    // If user holds SHIFT, loses focus, releases SHIFT outside,
                    // then returns — we must not think SHIFT is still held.
                    self.current_modifiers = Modifiers::default();

                    tracing::debug!("SPEC-HAL-038 Stage 9: Window lost focus, blurred widget, reset modifiers, cancelled captures");
                } else {
                    // SPEC-HAL-038 Stage 10: Window activation - try to restore focus
                    self.try_restore_focus(tree, domain_state);
                }
            }

            FusedInputEvent::Tick { .. } => {
                // Tick events are not routed to widgets currently
                // Can be used for animations in the future
            }

            FusedInputEvent::Resize { .. } => {
                // INV-RESIZE-SIGNAL-1: Resize events are delivered to Screen::handle_input,
                // not routed through the widget tree. The Screen is responsible for updating
                // any stateful widgets (List, ScrollArea) that depend on viewport dimensions.
            }
        }
    }
}

// ============================================================================
// SPEC-HAL-024 Stage 6: Event Router Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{
            layout::{Constraints, LayoutResult},
            math::{Point, RectF, Size},
            rect_authority::LayoutAuthorityGuard,
            widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
            widget_tree::{NodeId, WidgetDirty, WidgetTree},
        },
        utils::id::{TreeWidgetId, WidgetInternalId},
    };
    use std::{cell::RefCell, rc::Rc};

    use crate::{
        core::{
            event::{PhysicalKeyCode, PointerDevice},
            input_projection::{InputProjection, InputProjectionEntry, LogicalItemId, ProjectedAction},
            widget::EventContext,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::binding_registry::BindingRegistry,
        widgets::flex::Flex,
    };
    use ProjectedKeyboardObservation::{Activated, HandledKey, Projected};

    #[derive(Debug, PartialEq, Eq)]
    enum ProjectedKeyboardObservation {
        Projected(ProjectedAction, u64, usize, bool),
        Activated(usize, KeyCode, PhysicalKeyCode),
        HandledKey(KeyCode),
    }

    struct ProjectedKeyboardObservations {
        events:           RefCell<Vec<ProjectedKeyboardObservation>>,
        accept_selection: Cell<bool>,
        consume_key:      Cell<Option<KeyCode>>,
        reject_action:    Cell<Option<ProjectedAction>>,
    }

    struct ProjectedKeyboardProbe {
        id:                 WidgetInternalId,
        realized_recipient: Option<usize>,
        observations:       Rc<ProjectedKeyboardObservations>,
    }

    impl WidgetDowncast for ProjectedKeyboardProbe {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for ProjectedKeyboardProbe {
        fn id(&self) -> WidgetInternalId {
            self.id
        }

        fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
            LayoutResult::fit(constraints.constrain(Size::new(160.0, 240.0)))
        }

        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

        fn focusable(&self) -> bool {
            self.realized_recipient.is_none()
        }

        fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
            if let Event::Key(key) = event
                && phase == EventPhase::Target
                && key.is_down
                && self.observations.consume_key.get() == Some(key.key_code)
            {
                self.observations.events.borrow_mut().push(HandledKey(key.key_code));
                return true;
            }

            false
        }

        fn handle_projected_action(&mut self, _cx: &mut EventContext, id: LogicalItemId, index: usize, action: ProjectedAction) -> bool {
            assert!(self.realized_recipient.is_none());
            let handled = self.observations.reject_action.get() != Some(action)
                && (!matches!(action, ProjectedAction::Select { .. }) || self.observations.accept_selection.get());
            self.observations.events.borrow_mut().push(Projected(action, id.0, index, handled));
            handled
        }

        fn accepts_keyboard_activation(&self) -> bool {
            self.realized_recipient.is_some()
        }

        fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
            let key = cx.keyboard_activation_key().unwrap();
            assert!(key.is_down && !key.is_repeat);
            self.observations
                .events
                .borrow_mut()
                .push(Activated(self.realized_recipient.unwrap(), key.key_code, key.physical_key));
        }
    }

    struct ProjectedKeyboardFixture {
        tree:         WidgetTree,
        root:         NodeId,
        container:    NodeId,
        realized:     [NodeId; 2],
        router:       EventRouter,
        domain:       InteractionDomainState,
        text:         FontManagerTextEngine,
        bindings:     BindingRegistry,
        observations: Rc<ProjectedKeyboardObservations>,
    }

    impl ProjectedKeyboardFixture {
        const ITEMS: [(usize, u64, Option<usize>); 3] = [(0, 41, Some(0)), (1, 17, Some(1)), (2, 93, None)];
        const SELECT: ProjectedAction = ProjectedAction::Select {
            shift:       false,
            ctrl_or_cmd: false,
        };

        fn new() -> Self {
            let observations = Rc::new(ProjectedKeyboardObservations {
                events:           RefCell::default(),
                accept_selection: Cell::new(true),
                consume_key:      Cell::new(None),
                reject_action:    Cell::new(None),
            });
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column()), None, 0);
            let container = tree.add_child(root, Self::probe(&observations, None), None, 0);
            let realized = [0, 1].map(|index| tree.add_child(container, Self::probe(&observations, Some(index)), None, 0));
            {
                let _guard = LayoutAuthorityGuard::enter();
                tree.set_rect(root, RectF::new(0.0, 0.0, 160.0, 240.0));
                tree.set_rect(container, RectF::new(0.0, 0.0, 160.0, 240.0));
                for (index, node) in realized.into_iter().enumerate() {
                    tree.set_rect(node, RectF::new(120.0, index as f32 * 20.0, 20.0, 20.0));
                }
                crate::core::app::compute_absolute_positions(&mut tree, root, Point::zero());
                crate::core::app::compute_absolute_paint_rects(&mut tree, root, Point::zero());
                tree.compute_viewports(root);
            }

            Self {
                tree,
                root,
                container,
                realized,
                router: EventRouter::new(),
                domain: InteractionDomainState::new(),
                text: FontManagerTextEngine::new(),
                bindings: BindingRegistry::new(),
                observations,
            }
        }

        fn probe(observations: &Rc<ProjectedKeyboardObservations>, realized_recipient: Option<usize>) -> Box<dyn Widget> {
            Box::new(ProjectedKeyboardProbe {
                id: WidgetInternalId::new(),
                realized_recipient,
                observations: Rc::clone(observations),
            })
        }

        fn replace(&mut self, node: NodeId, realized_recipient: Option<usize>) {
            let id = self.tree.widget_id_for_node(node).unwrap();
            self.tree.replace_widget_only(node, Self::probe(&self.observations, realized_recipient));
            assert_eq!(self.tree.widget_id_for_node(node), Some(id));
        }

        fn publish(&mut self, owner: NodeId, items: &[(usize, u64, Option<usize>)]) {
            let mut projection = InputProjection::new();
            if owner == self.container {
                let id = self.tree.widget_id_for_node(owner).unwrap();
                projection.set_container(id, RectF::new(0.0, 0.0, 160.0, 240.0));
            }
            for &(index, id, realization) in items {
                projection.add_entry(InputProjectionEntry {
                    logical_id:      LogicalItemId::new(id),
                    logical_index:   index,
                    content_bounds:  RectF::new(0.0, index as f32 * 10.0, 100.0, 10.0),
                    realized_widget: realization.map(|child| self.tree.widget_id_for_node(self.realized[child]).unwrap()),
                });
            }
            self.tree.set_input_projection(owner, projection);
        }

        fn route(&mut self, event: FusedInputEvent) {
            self.router
                .route_input_event(&mut self.tree, event, Some(self.root), &mut self.text, None, &mut self.domain, &mut self.bindings);
        }

        fn click(&mut self, index: usize) {
            let pos = Point::new(5.0, index as f32 * 10.0 + 5.0);
            let container_id = self.tree.widget_id_for_node(self.container).unwrap();
            assert_eq!(self.tree.hit_test(pos.x, pos.y).unwrap().widget_id, container_id);
            self.route(FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            });
            self.route(FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
            });
            assert_eq!(self.domain.focus_manager.focused(), Some(container_id));
        }

        fn physical_key(key: KeyCode) -> PhysicalKeyCode {
            match key {
                KeyCode::Enter => PhysicalKeyCode::Enter,
                KeyCode::Space => PhysicalKeyCode::Space,
                KeyCode::Up => PhysicalKeyCode::ArrowUp,
                KeyCode::Down => PhysicalKeyCode::ArrowDown,
                KeyCode::Home => PhysicalKeyCode::Home,
                KeyCode::End => PhysicalKeyCode::End,
                KeyCode::PageUp => PhysicalKeyCode::PageUp,
                KeyCode::PageDown => PhysicalKeyCode::PageDown,
                _ => unreachable!(),
            }
        }

        fn key_down(&mut self, key_code: KeyCode, repeat: bool) {
            self.route(FusedInputEvent::KeyDown {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                key_code,
                physical_key: Self::physical_key(key_code),
                reservation: None,
                modifiers: Modifiers::default(),
                repeat,
            });
        }

        fn key_up(&mut self, key_code: KeyCode) {
            self.route(FusedInputEvent::KeyUp {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                key_code,
                physical_key: Self::physical_key(key_code),
                reservation: None,
                modifiers: Modifiers::default(),
            });
        }

        fn press(&mut self, key: KeyCode) {
            self.key_down(key, false);
            self.key_up(key);
        }
    }

    #[test]
    fn projected_keyboard_uses_destination_identity_and_activation() {
        let mut fixture = ProjectedKeyboardFixture::new();
        fixture.publish(fixture.container, &ProjectedKeyboardFixture::ITEMS);
        fixture.click(0);
        for key in [KeyCode::Down, KeyCode::Enter, KeyCode::Up, KeyCode::Space] {
            fixture.press(key);
        }

        assert_eq!(
            fixture.observations.events.take(),
            [
                Projected(ProjectedKeyboardFixture::SELECT, 41, 0, true),
                Projected(ProjectedAction::Focus, 17, 1, true),
                Activated(1, KeyCode::Enter, PhysicalKeyCode::Enter),
                Projected(ProjectedAction::Focus, 41, 0, true),
                Activated(0, KeyCode::Space, PhysicalKeyCode::Space),
            ],
        );
    }

    #[test]
    fn projected_keyboard_resolves_moved_and_unrealized_items() {
        let mut fixture = ProjectedKeyboardFixture::new();
        fixture.publish(fixture.container, &ProjectedKeyboardFixture::ITEMS);
        fixture.click(0);
        fixture.publish(fixture.container, &[(12, 93, Some(1)), (21, 61, None), (11, 41, None), (2, 52, None), (0, 73, Some(0))]);
        let node_count = fixture.tree.node_count();
        for key in [
            KeyCode::Enter,
            KeyCode::Space,
            KeyCode::Down,
            KeyCode::PageUp,
            KeyCode::PageDown,
            KeyCode::End,
            KeyCode::PageDown,
            KeyCode::PageUp,
            KeyCode::Home,
            KeyCode::Enter,
            KeyCode::Down,
            KeyCode::Space,
        ] {
            fixture.press(key);
        }

        assert_eq!(
            fixture.observations.events.take(),
            [
                Projected(ProjectedKeyboardFixture::SELECT, 41, 0, true),
                Projected(ProjectedAction::Activate, 41, 11, true),
                Projected(ProjectedAction::Activate, 41, 11, true),
                Projected(ProjectedAction::Focus, 93, 12, true),
                Projected(ProjectedAction::Focus, 52, 2, true),
                Projected(ProjectedAction::Focus, 93, 12, true),
                Projected(ProjectedAction::Focus, 61, 21, true),
                Projected(ProjectedAction::Focus, 61, 21, true),
                Projected(ProjectedAction::Focus, 41, 11, true),
                Projected(ProjectedAction::Focus, 73, 0, true),
                Activated(0, KeyCode::Enter, PhysicalKeyCode::Enter),
            ],
        );
        assert_eq!(fixture.tree.node_count(), node_count);
        assert_eq!(fixture.tree.children(fixture.container), fixture.realized);
    }

    #[test]
    fn projected_keyboard_rejects_missing_items_and_replaced_owners() {
        let mut fixture = ProjectedKeyboardFixture::new();
        fixture.publish(fixture.container, &ProjectedKeyboardFixture::ITEMS);
        fixture.click(0);
        fixture.publish(fixture.container, &[(0, 17, Some(0))]);
        fixture.press(KeyCode::Enter);
        fixture.publish(fixture.container, &ProjectedKeyboardFixture::ITEMS);
        fixture.press(KeyCode::Space);

        fixture.click(0);
        fixture.replace(fixture.realized[0], Some(2));
        fixture.press(KeyCode::Enter);
        fixture.replace(fixture.container, None);
        fixture.publish(fixture.container, &ProjectedKeyboardFixture::ITEMS);
        fixture.press(KeyCode::Space);
        fixture.click(0);
        fixture.press(KeyCode::Enter);

        assert_eq!(
            fixture.observations.events.take(),
            [
                Projected(ProjectedKeyboardFixture::SELECT, 41, 0, true),
                Projected(ProjectedKeyboardFixture::SELECT, 41, 0, true),
                Projected(ProjectedAction::Activate, 41, 0, true),
                Projected(ProjectedKeyboardFixture::SELECT, 41, 0, true),
                Activated(2, KeyCode::Enter, PhysicalKeyCode::Enter),
            ],
        );
    }

    #[test]
    fn projected_keyboard_ignores_declined_pointer_actions() {
        let mut fixture = ProjectedKeyboardFixture::new();
        fixture.publish(fixture.container, &ProjectedKeyboardFixture::ITEMS);
        fixture.observations.accept_selection.set(false);
        fixture.click(0);
        fixture.press(KeyCode::Enter);
        fixture.observations.accept_selection.set(true);
        fixture.click(1);
        fixture.press(KeyCode::Enter);

        assert_eq!(
            fixture.observations.events.take(),
            [
                Projected(ProjectedKeyboardFixture::SELECT, 41, 0, false),
                Projected(ProjectedKeyboardFixture::SELECT, 17, 1, true),
                Activated(1, KeyCode::Enter, PhysicalKeyCode::Enter),
            ],
        );
    }

    #[test]
    fn projected_keyboard_respects_focused_widget_and_repeat() {
        let mut fixture = ProjectedKeyboardFixture::new();
        fixture.publish(fixture.root, &ProjectedKeyboardFixture::ITEMS);
        fixture.click(0);
        fixture.press(KeyCode::Enter);
        fixture.observations.consume_key.set(Some(KeyCode::Enter));
        fixture.press(KeyCode::Enter);
        fixture.observations.consume_key.set(None);
        fixture.key_down(KeyCode::Space, false);
        fixture.key_down(KeyCode::Space, true);
        fixture.key_up(KeyCode::Space);

        assert_eq!(
            fixture.observations.events.take(),
            [
                Projected(ProjectedKeyboardFixture::SELECT, 41, 0, true),
                Activated(0, KeyCode::Enter, PhysicalKeyCode::Enter),
                HandledKey(KeyCode::Enter),
                Activated(0, KeyCode::Space, PhysicalKeyCode::Space),
            ],
        );
    }

    #[test]
    fn projected_keyboard_clears_declined_dispatch() {
        let mut fixture = ProjectedKeyboardFixture::new();
        fixture.publish(fixture.container, &ProjectedKeyboardFixture::ITEMS);
        let recipient = fixture.tree.widget_id_for_node(fixture.container);

        fixture.click(2);
        fixture.observations.reject_action.set(Some(ProjectedAction::Activate));
        fixture.press(KeyCode::Enter);
        fixture.observations.reject_action.set(None);
        fixture.press(KeyCode::Enter);
        assert_eq!(fixture.domain.focus_manager.focused(), recipient);

        fixture.click(2);
        fixture.press(KeyCode::Enter);
        fixture.observations.reject_action.set(Some(ProjectedAction::Focus));
        fixture.press(KeyCode::Up);
        fixture.observations.reject_action.set(None);
        fixture.press(KeyCode::Enter);
        assert_eq!(fixture.domain.focus_manager.focused(), recipient);

        fixture.click(2);
        fixture.press(KeyCode::Up);
        fixture.press(KeyCode::Enter);

        assert_eq!(
            fixture.observations.events.take(),
            [
                Projected(ProjectedKeyboardFixture::SELECT, 93, 2, true),
                Projected(ProjectedAction::Activate, 93, 2, false),
                Projected(ProjectedKeyboardFixture::SELECT, 93, 2, true),
                Projected(ProjectedAction::Activate, 93, 2, true),
                Projected(ProjectedAction::Focus, 17, 1, false),
                Projected(ProjectedKeyboardFixture::SELECT, 93, 2, true),
                Projected(ProjectedAction::Focus, 17, 1, true),
                Activated(1, KeyCode::Enter, PhysicalKeyCode::Enter),
            ],
        );
    }

    #[test]
    fn routed_click_count_matches_delivered_pointer_kind() {
        use crate::{
            core::event::{PhysicalKeyCode, PointerDevice},
            platform::font_manager_text_engine::FontManagerTextEngine,
        };
        use PointerEventKind::{DoubleClick, Down, TripleClick, Up};

        type Observation = (EventPhase, Option<PointerEventKind>, u32);

        struct ClickCountProbe {
            id:           WidgetInternalId,
            observations: Rc<RefCell<Vec<Observation>>>,
        }

        impl WidgetDowncast for ClickCountProbe {
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }
        }

        impl Widget for ClickCountProbe {
            fn layout(&mut self, _cx: &mut LayoutContext, _constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
                LayoutResult::fit(Size::new(100.0, 50.0))
            }

            fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

            fn id(&self) -> WidgetInternalId {
                self.id
            }

            fn focusable(&self) -> bool {
                true
            }

            fn handle_event(&mut self, cx: &mut crate::core::widget::EventContext, event: &Event, phase: EventPhase) -> bool {
                let (kind, handled) = match event {
                    Event::Pointer(pointer) => (Some(pointer.kind), false),
                    Event::Key(_) => (None, true),
                    _ => return false,
                };
                self.observations.borrow_mut().push((phase, kind, cx.click_count()));
                handled
            }
        }

        let observations = Rc::new(RefCell::new(Vec::new()));
        let probe = || {
            Box::new(ClickCountProbe {
                id:           WidgetInternalId::new(),
                observations: observations.clone(),
            })
        };
        let mut tree = WidgetTree::new();
        let root = tree.create_root(probe(), None, 0);
        let target = tree.add_child(root, probe(), None, 0);
        let target_id = tree.widget_id_for_node(target).unwrap();
        {
            let _guard = LayoutAuthorityGuard::enter();
            tree.set_rect(root, RectF::new(0.0, 0.0, 200.0, 50.0));
            tree.set_rect(target, RectF::new(100.0, 0.0, 100.0, 50.0));
            crate::core::app::compute_absolute_positions(&mut tree, root, Point::zero());
            crate::core::app::compute_absolute_paint_rects(&mut tree, root, Point::zero());
            tree.compute_viewports(root);
        }

        let mut router = EventRouter::new();
        let mut domain = InteractionDomainState::new();
        let mut text = FontManagerTextEngine::new();
        let mut bindings = crate::runtime::binding_registry::BindingRegistry::new();
        let mut route = |domain: &mut InteractionDomainState, event| {
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domain, &mut bindings);
        };
        let down = |pos, click_count| FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: web_time::Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count,
        };
        let up = |pos| FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time: web_time::Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
        };

        let pos = Point::new(150.0, 10.0);
        for (click_count, kind) in [(1, Down), (2, DoubleClick), (3, TripleClick), (1, Down)] {
            route(&mut domain, down(pos, click_count));
            let click_count = u32::from(click_count);
            assert_eq!(
                observations.take(),
                [
                    (EventPhase::Capture, Some(Down), 1),
                    (EventPhase::Target, Some(kind), click_count),
                    (EventPhase::Bubble, Some(kind), click_count),
                ],
            );
            route(&mut domain, up(pos));
            assert_eq!(
                observations.take(),
                [
                    (EventPhase::Capture, Some(Up), 1),
                    (EventPhase::Target, Some(Up), 1),
                    (EventPhase::Bubble, Some(Up), 1),
                ],
            );
        }

        assert_eq!(domain.focus_manager.focused(), Some(target_id));
        route(
            &mut domain,
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         web_time::Instant::now(),
                key_code:     KeyCode::Character('a'),
                physical_key: PhysicalKeyCode::KeyA,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            },
        );
        assert_eq!(observations.take(), [(EventPhase::Target, None, 1)]);

        domain.pointer_capture_manager.request_capture(PointerId::MOUSE, target_id).unwrap();
        let outside = Point::new(300.0, 10.0);
        route(&mut domain, down(outside, 2));
        assert_eq!(observations.take(), [(EventPhase::Target, Some(DoubleClick), 2)]);
        route(&mut domain, up(outside));
        assert_eq!(observations.take(), [(EventPhase::Target, Some(Up), 1)]);
        assert_eq!(domain.pointer_capture_manager.current_capture(PointerId::MOUSE), None);
    }

    struct CaptureContextProbe {
        id:                   WidgetInternalId,
        redirect_to:          Option<TreeWidgetId>,
        preempt_pointer_down: bool,
        release_on_down:      bool,
        contexts:             Rc<RefCell<Vec<(crate::core::event::KeyboardAuthorityMode, usize)>>>,
    }

    impl WidgetDowncast for CaptureContextProbe {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl CaptureContextProbe {
        fn record_context(&self, cx: &mut crate::core::widget::EventContext) {
            let mode = cx.keyboard_mode;
            let engine = cx.text_engine();
            let engine_id = engine as *mut dyn crate::core::text_engine::TextEngine as *mut () as usize;
            let (width, height) = engine.measure("Capture", 16.0);
            assert!(width > 0.0 && height > 0.0);
            self.contexts.borrow_mut().push((mode, engine_id));
        }
    }

    impl Widget for CaptureContextProbe {
        fn layout(&mut self, _cx: &mut LayoutContext, _constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
            LayoutResult::fit(Size::new(100.0, 50.0))
        }

        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

        fn id(&self) -> WidgetInternalId {
            self.id
        }

        fn focusable(&self) -> bool {
            true
        }

        fn capture_eligible(&self) -> bool {
            true
        }

        fn handle_event(&mut self, cx: &mut crate::core::widget::EventContext, event: &Event, phase: EventPhase) -> bool {
            if self.preempt_pointer_down && phase == EventPhase::Capture && matches!(event, Event::Pointer(pe) if pe.kind == PointerEventKind::Down) {
                return true;
            }
            if phase != EventPhase::Target {
                return false;
            }
            match event {
                Event::Pointer(pe) if pe.kind == PointerEventKind::Down => {
                    if let Some(target) = self.redirect_to {
                        cx.redirect_focus(target);
                    } else {
                        cx.request_keyboard_capture();
                    }
                    if self.release_on_down {
                        cx.release_keyboard_capture();
                    }
                    true
                }
                Event::Pointer(pe) if pe.kind == PointerEventKind::Up => {
                    cx.release_keyboard_capture();
                    true
                }
                _ => false,
            }
        }

        fn on_capture_enter(&mut self, cx: &mut crate::core::widget::EventContext) {
            self.record_context(cx);
        }

        fn on_capture_leave(&mut self, cx: &mut crate::core::widget::EventContext) {
            self.record_context(cx);
        }
    }

    fn assert_dispatch_capture_context(redirect: bool, release_on_down: bool, initial_capture: bool) {
        use crate::{
            core::event::{KeyboardAuthorityMode, PointerDevice, WindowId},
            platform::font_manager_text_engine::FontManagerTextEngine,
            runtime::actions::ActionId,
        };

        let contexts = Rc::new(RefCell::new(Vec::new()));
        let probe = || {
            Box::new(CaptureContextProbe {
                id: WidgetInternalId::new(),
                redirect_to: None,
                preempt_pointer_down: false,
                release_on_down,
                contexts: contexts.clone(),
            })
        };
        let mut tree = WidgetTree::new();
        let root = tree.create_root(probe(), None, 0);
        let target = if redirect {
            let target = tree.add_child(root, probe(), None, 0);
            let owner = tree.widget_id_for_node(target).unwrap();
            tree.node_mut(root)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<CaptureContextProbe>()
                .unwrap()
                .redirect_to = Some(owner);
            target
        } else {
            root
        };
        {
            let _guard = LayoutAuthorityGuard::enter();
            tree.set_rect(root, RectF::new(0.0, 0.0, 200.0, 50.0));
            if redirect {
                tree.set_rect(target, RectF::new(100.0, 0.0, 100.0, 50.0));
            }
            crate::core::app::compute_absolute_positions(&mut tree, root, Point::zero());
            crate::core::app::compute_absolute_paint_rects(&mut tree, root, Point::zero());
            tree.compute_viewports(root);
        }
        let owner = tree.widget_id_for_node(target).unwrap();
        let mut router = EventRouter::new();
        let mut domain = InteractionDomainState::new();
        let mut text = FontManagerTextEngine::new();
        let engine_id = &mut text as *mut FontManagerTextEngine as usize;
        let mut bindings = crate::runtime::binding_registry::BindingRegistry::new();
        let mut expected = Vec::new();
        if initial_capture {
            let old_owner = tree.widget_id_for_node(root).unwrap();
            router.request_focus_for_widget(&mut tree, old_owner, &mut domain);
            assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(root), &mut domain, &mut text, None,));
            expected.push((KeyboardAuthorityMode::Capture, engine_id));
        }

        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        web_time::Instant::now(),
                pos:         Point::new(10.0, 10.0),
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            },
            Some(root),
            &mut text,
            None,
            &mut domain,
            &mut bindings,
        );
        assert_eq!(domain.focus_manager.focused(), Some(owner));
        if initial_capture {
            expected.push((KeyboardAuthorityMode::Navigation, engine_id));
        }
        expected.push((KeyboardAuthorityMode::Capture, engine_id));
        if release_on_down {
            expected.push((KeyboardAuthorityMode::Navigation, engine_id));
            assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Navigation);
            assert_eq!(*contexts.borrow(), expected);
            return;
        }
        assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Capture);
        assert_eq!(*contexts.borrow(), expected);

        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       Point::new(if redirect { 150.0 } else { 10.0 }, 10.0),
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
            },
            Some(root),
            &mut text,
            None,
            &mut domain,
            &mut bindings,
        );
        assert_eq!(domain.focus_manager.focused(), Some(owner));
        assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Navigation);
        expected.push((KeyboardAuthorityMode::Navigation, engine_id));
        assert_eq!(*contexts.borrow(), expected);
    }

    #[test]
    fn capture_context_widget_request_keeps_current_routing_text_engine() {
        assert_dispatch_capture_context(false, false, false);
    }

    #[test]
    fn capture_context_focus_redirect_keeps_current_routing_text_engine() {
        assert_dispatch_capture_context(true, false, false);
    }

    #[test]
    fn capture_context_captured_focus_redirect_keeps_old_and_new_current_engine() {
        assert_dispatch_capture_context(true, false, true);
    }

    #[test]
    fn pointer_capture_entry_preserves_explicit_target_release() {
        assert_dispatch_capture_context(false, true, false);
    }

    #[test]
    fn release_capture_action_notifies_current_engine_once_and_preserves_owners() {
        use crate::{core::event::KeyboardAuthorityMode, platform::font_manager_text_engine::FontManagerTextEngine, runtime::actions::ActionId};

        let contexts = Rc::new(RefCell::new(Vec::new()));
        let probe = || {
            Box::new(CaptureContextProbe {
                id:                   WidgetInternalId::new(),
                redirect_to:          None,
                preempt_pointer_down: false,
                release_on_down:      false,
                contexts:             contexts.clone(),
            })
        };
        let mut tree = WidgetTree::new();
        let root = tree.create_root(probe(), None, 0);
        let pointer_node = tree.add_child(root, probe(), None, 0);
        let keyboard_owner = tree.widget_id_for_node(root).unwrap();
        let pointer_owner = tree.widget_id_for_node(pointer_node).unwrap();
        let mut router = EventRouter::new();
        let mut domain = InteractionDomainState::new();
        let mut text = FontManagerTextEngine::new();
        let engine_id = &mut text as *mut FontManagerTextEngine as usize;
        router.request_focus_for_widget(&mut tree, keyboard_owner, &mut domain);
        assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(root), &mut domain, &mut text, None,));
        domain.pointer_capture_manager.request_capture(PointerId::MOUSE, pointer_owner).unwrap();
        assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Capture);
        assert!(router.handle_engine_action(&mut tree, ActionId::RELEASE_CAPTURE, Some(root), &mut domain, &mut text, None,));
        assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert_eq!(domain.focus_manager.focused(), Some(keyboard_owner));
        assert_eq!(domain.pointer_capture_manager.current_capture(PointerId::MOUSE), Some(pointer_owner));
        let expected = [(KeyboardAuthorityMode::Capture, engine_id), (KeyboardAuthorityMode::Navigation, engine_id)];
        assert_eq!(*contexts.borrow(), expected);
        assert!(router.handle_engine_action(&mut tree, ActionId::RELEASE_CAPTURE, Some(root), &mut domain, &mut text, None,));
        assert_eq!(*contexts.borrow(), expected);
        assert_eq!(domain.focus_manager.focused(), Some(keyboard_owner));
        assert_eq!(domain.pointer_capture_manager.current_capture(PointerId::MOUSE), Some(pointer_owner));
    }

    #[test]
    fn modal_boundary_capture_context_keeps_current_engine_and_pointer_owner() {
        use crate::{core::event::KeyboardAuthorityMode, platform::font_manager_text_engine::FontManagerTextEngine, runtime::actions::ActionId};

        let contexts = Rc::new(RefCell::new(Vec::new()));
        let probe = || {
            Box::new(CaptureContextProbe {
                id:                   WidgetInternalId::new(),
                redirect_to:          None,
                preempt_pointer_down: false,
                release_on_down:      false,
                contexts:             contexts.clone(),
            })
        };
        let mut tree = WidgetTree::new();
        let root = tree.create_root(probe(), None, 0);
        let modal_root = tree.add_child(root, probe(), None, 0);
        let keyboard_owner = tree.widget_id_for_node(root).unwrap();
        let pointer_owner = tree.widget_id_for_node(modal_root).unwrap();
        let mut router = EventRouter::new();
        let mut domain = InteractionDomainState::new();
        let mut text = FontManagerTextEngine::new();
        let engine_id = &mut text as *mut FontManagerTextEngine as usize;
        router.request_focus_for_widget(&mut tree, keyboard_owner, &mut domain);
        assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(root), &mut domain, &mut text, None,));
        domain.pointer_capture_manager.request_capture(PointerId::MOUSE, pointer_owner).unwrap();
        router.enforce_modal_input_boundary_with_text_engine(&mut tree, modal_root, &mut domain, Some(&mut text));
        assert_eq!(domain.focus_manager.focused(), None);
        assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert!(router.pending_focus_reveal.is_none());
        let expected = [(KeyboardAuthorityMode::Capture, engine_id), (KeyboardAuthorityMode::Navigation, engine_id)];
        assert_eq!(*contexts.borrow(), expected);
        router.enforce_modal_input_boundary_with_text_engine(&mut tree, modal_root, &mut domain, Some(&mut text));
        assert_eq!(*contexts.borrow(), expected);
        assert_eq!(domain.pointer_capture_manager.current_capture(PointerId::MOUSE), Some(pointer_owner));
    }

    fn assert_pointer_focus_capture_context(target_capturable: bool) {
        use crate::{
            core::event::{KeyboardAuthorityMode, PointerDevice, WindowId},
            platform::font_manager_text_engine::FontManagerTextEngine,
            runtime::actions::ActionId,
        };

        let old_contexts = Rc::new(RefCell::new(Vec::new()));
        let new_contexts = Rc::new(RefCell::new(Vec::new()));
        let clicks = Rc::new(std::cell::Cell::new(0));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(CaptureContextProbe {
                id:                   WidgetInternalId::new(),
                redirect_to:          None,
                preempt_pointer_down: false,
                release_on_down:      false,
                contexts:             old_contexts.clone(),
            }),
            None,
            0,
        );
        let mut text = FontManagerTextEngine::new();
        let engine_id = &mut text as *mut FontManagerTextEngine as usize;
        let target_widget: Box<dyn Widget> = if target_capturable {
            Box::new(CaptureContextProbe {
                id:                   WidgetInternalId::new(),
                redirect_to:          None,
                preempt_pointer_down: false,
                release_on_down:      false,
                contexts:             new_contexts.clone(),
            })
        } else {
            let clicks = clicks.clone();
            let mut button = crate::widgets::button::Button::with_text("Target").on_click(move || clicks.set(clicks.get() + 1));
            let theme = crate::core::theme::Theme::default();
            let mut cx = LayoutContext::new(&mut tree, &mut text, &theme);
            button.layout(&mut cx, Constraints::tight(Size::new(100.0, 50.0)), &[]);
            Box::new(button)
        };
        let target = tree.add_child(root, target_widget, None, 0);
        {
            let _guard = LayoutAuthorityGuard::enter();
            tree.set_rect(root, RectF::new(0.0, 0.0, 240.0, 50.0));
            tree.set_rect(target, RectF::new(120.0, 0.0, 100.0, 50.0));
            crate::core::app::compute_absolute_positions(&mut tree, root, Point::zero());
            crate::core::app::compute_absolute_paint_rects(&mut tree, root, Point::zero());
            tree.compute_viewports(root);
        }
        let old_owner = tree.widget_id_for_node(root).unwrap();
        let target_owner = tree.widget_id_for_node(target).unwrap();
        let mut router = EventRouter::new();
        let mut domain = InteractionDomainState::new();
        let mut bindings = crate::runtime::binding_registry::BindingRegistry::new();
        router.request_focus_for_widget(&mut tree, old_owner, &mut domain);
        assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(root), &mut domain, &mut text, None,));
        assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Capture);

        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        web_time::Instant::now(),
                pos:         Point::new(130.0, 10.0),
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            },
            Some(root),
            &mut text,
            None,
            &mut domain,
            &mut bindings,
        );
        assert_eq!(domain.focus_manager.focused(), Some(target_owner));
        assert_eq!(*old_contexts.borrow(), [(KeyboardAuthorityMode::Capture, engine_id), (KeyboardAuthorityMode::Navigation, engine_id),]);
        assert_eq!(clicks.get(), 0);
        if target_capturable {
            assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Capture);
            assert_eq!(*new_contexts.borrow(), [(KeyboardAuthorityMode::Capture, engine_id)]);
        } else {
            assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Navigation);
            assert_eq!(domain.pointer_capture_manager.current_capture(PointerId::MOUSE), Some(target_owner));
        }

        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       Point::new(130.0, 10.0),
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
            },
            Some(root),
            &mut text,
            None,
            &mut domain,
            &mut bindings,
        );
        assert_eq!(domain.focus_manager.focused(), Some(target_owner));
        assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert_eq!(clicks.get(), usize::from(!target_capturable));
        assert_eq!(domain.pointer_capture_manager.current_capture(PointerId::MOUSE), None);
        if target_capturable {
            assert_eq!(*new_contexts.borrow(), [(KeyboardAuthorityMode::Capture, engine_id), (KeyboardAuthorityMode::Navigation, engine_id),]);
        }
    }

    #[test]
    fn capture_context_pointer_focus_to_capturable_keeps_current_engine() {
        assert_pointer_focus_capture_context(true);
    }

    #[test]
    fn capture_context_pointer_focus_to_button_keeps_current_engine_and_one_click() {
        assert_pointer_focus_capture_context(false);
    }

    fn assert_pointer_capture_entry(preempt_capture: bool) {
        use crate::{
            core::event::{KeyCode, KeyboardAuthorityMode, PointerDevice, WindowId},
            platform::font_manager_text_engine::FontManagerTextEngine,
            widgets::slider::Slider,
        };

        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(CaptureContextProbe {
                id:                   WidgetInternalId::new(),
                redirect_to:          None,
                preempt_pointer_down: preempt_capture,
                release_on_down:      false,
                contexts:             Rc::new(RefCell::new(Vec::new())),
            }),
            None,
            0,
        );
        let mut text = FontManagerTextEngine::new();
        let theme = crate::core::theme::Theme::default();
        let mut slider = Slider::new(0.0, 100.0).with_step(1.0);
        let mut cx = LayoutContext::new(&mut tree, &mut text, &theme);
        slider.layout(&mut cx, Constraints::tight(Size::new(200.0, 50.0)), &[]);
        let target = tree.add_child(root, Box::new(slider), None, 0);
        {
            let _guard = LayoutAuthorityGuard::enter();
            tree.set_rect(root, RectF::new(0.0, 0.0, 200.0, 50.0));
            tree.set_rect(target, RectF::new(0.0, 0.0, 200.0, 50.0));
            crate::core::app::compute_absolute_positions(&mut tree, root, Point::zero());
            crate::core::app::compute_absolute_paint_rects(&mut tree, root, Point::zero());
            tree.compute_viewports(root);
        }
        let owner = tree.widget_id_for_node(target).unwrap();
        let mut router = EventRouter::new();
        let mut domain = InteractionDomainState::new();
        let mut bindings = crate::runtime::binding_registry::BindingRegistry::new();
        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        web_time::Instant::now(),
                pos:         Point::new(100.0, 25.0),
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            },
            Some(root),
            &mut text,
            None,
            &mut domain,
            &mut bindings,
        );
        assert_eq!(domain.focus_manager.focused(), Some(owner));
        if preempt_capture {
            assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Navigation);
            assert_eq!(domain.pointer_capture_manager.current_capture(PointerId::MOUSE), None);
            assert_eq!(tree.node(target).unwrap().widget.as_any().downcast_ref::<Slider>().unwrap().value(), 0.0);
            return;
        }
        assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Capture);
        assert_eq!(domain.pointer_capture_manager.current_capture(PointerId::MOUSE), Some(owner));
        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       Point::new(100.0, 25.0),
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
            },
            Some(root),
            &mut text,
            None,
            &mut domain,
            &mut bindings,
        );
        assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Capture);
        assert_eq!(domain.pointer_capture_manager.current_capture(PointerId::MOUSE), None);
        let value = tree.node(target).unwrap().widget.as_any().downcast_ref::<Slider>().unwrap().value();
        assert!(value < 100.0);
        router.route_input_event(
            &mut tree,
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         web_time::Instant::now(),
                key_code:     KeyCode::Right,
                physical_key: crate::core::event::PhysicalKeyCode::Unknown,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            },
            Some(root),
            &mut text,
            None,
            &mut domain,
            &mut bindings,
        );
        assert_eq!(domain.focus_manager.focused(), Some(owner));
        assert_eq!(tree.node(target).unwrap().widget.as_any().downcast_ref::<Slider>().unwrap().value(), value + 1.0);
    }

    #[test]
    fn pointer_capture_entry_slider_click_then_arrow_edits_value() {
        assert_pointer_capture_entry(false);
    }

    #[test]
    fn pointer_capture_entry_capture_preemption_keeps_slider_unentered() {
        assert_pointer_capture_entry(true);
    }

    /// Test widget that records received events for verification
    struct RecordingWidget {
        /// SPEC-HAL-087: Widget-internal ID (not used by tree)
        internal_id:     WidgetInternalId,
        received_events: Rc<RefCell<Vec<(f32, f32)>>>,
    }

    impl RecordingWidget {
        fn new(_tree_id: u64, events: Rc<RefCell<Vec<(f32, f32)>>>) -> Self {
            Self {
                internal_id:     WidgetInternalId::new(),
                received_events: events,
            }
        }
    }

    impl WidgetDowncast for RecordingWidget {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for RecordingWidget {
        fn layout(&mut self, _cx: &mut LayoutContext, _constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
            // SPEC-HAL-086 Stage 2: Return LayoutResult (no overflow)
            LayoutResult::fit(Size::new(100.0, 50.0))
        }

        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

        fn id(&self) -> WidgetInternalId {
            self.internal_id
        }

        fn handle_event(&mut self, _cx: &mut crate::core::widget::EventContext, event: &Event, _phase: EventPhase) -> bool {
            if let Event::Pointer(pe) = event {
                self.received_events.borrow_mut().push((pe.local_pos.0, pe.local_pos.1));
            }
            false
        }
    }

    struct VisualMutationWidget {
        internal_id:    WidgetInternalId,
        handled_events: Rc<RefCell<usize>>,
        hover_enters:   Rc<RefCell<usize>>,
        hover_leaves:   Rc<RefCell<usize>>,
    }

    impl VisualMutationWidget {
        fn new(handled_events: Rc<RefCell<usize>>, hover_enters: Rc<RefCell<usize>>, hover_leaves: Rc<RefCell<usize>>) -> Self {
            Self {
                internal_id: WidgetInternalId::new(),
                handled_events,
                hover_enters,
                hover_leaves,
            }
        }
    }

    impl WidgetDowncast for VisualMutationWidget {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for VisualMutationWidget {
        fn layout(&mut self, _cx: &mut LayoutContext, _constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
            LayoutResult::fit(Size::new(40.0, 24.0))
        }

        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

        fn id(&self) -> WidgetInternalId {
            self.internal_id
        }

        fn handle_event(&mut self, _cx: &mut crate::core::widget::EventContext, _event: &Event, _phase: EventPhase) -> bool {
            *self.handled_events.borrow_mut() += 1;
            true
        }

        fn on_hover_enter(&mut self, _cx: &mut crate::core::widget::EventContext) {
            *self.hover_enters.borrow_mut() += 1;
        }

        fn on_hover_leave(&mut self, _cx: &mut crate::core::widget::EventContext) {
            *self.hover_leaves.borrow_mut() += 1;
        }
    }

    fn clear_retained_dirty(tree: &mut WidgetTree, ids: &[NodeId]) {
        for &id in ids {
            let node = tree.node_mut(id).expect("test node");
            node.dirty_layout = false;
            node.dirty_paint = false;
            node.dirty_composition = false;
            node.dirty_flags = WidgetDirty::Unchanged;
        }
    }

    #[test]
    fn handled_dispatch_invalidates_retained_paint_path() {
        let _guard = LayoutAuthorityGuard::enter();
        let mut tree = WidgetTree::new();
        let root_events = Rc::new(RefCell::new(Vec::new()));
        let root = tree.create_root(Box::new(RecordingWidget::new(1, root_events)), None, 0);
        let handled_events = Rc::new(RefCell::new(0));
        let hover_enters = Rc::new(RefCell::new(0));
        let hover_leaves = Rc::new(RefCell::new(0));
        let child = tree.add_child(root, Box::new(VisualMutationWidget::new(handled_events.clone(), hover_enters, hover_leaves)), None, 0);
        let widget_id = tree.node(child).expect("child node").id;
        clear_retained_dirty(&mut tree, &[root, child]);

        let mut router = EventRouter::new();
        let mut domain_state = InteractionDomainState::new();
        router.enter_phase(InputPipelinePhase::Routing, PointerId::MOUSE, "test");
        let handled = router.dispatch_to_widget(
            &mut tree,
            widget_id,
            &Event::Pointer(PointerEvent {
                id:           PointerId::MOUSE,
                global_pos:   (4.0, 4.0),
                local_pos:    (4.0, 4.0),
                kind:         PointerEventKind::Down,
                button:       Some(PointerButton::Primary),
                modifiers:    Modifiers::default(),
                pointer_type: PointerType::Mouse,
            }),
            EventPhase::Target,
            None,
            &mut domain_state,
            None,
        );
        router.exit_phase(InputPipelinePhase::Routing, PointerId::MOUSE, "test");

        assert!(handled);
        assert_eq!(*handled_events.borrow(), 1);
        assert!(tree.node(child).expect("child node").dirty_paint);
        assert!(tree.node(root).expect("root node").dirty_composition);
    }

    #[test]
    fn hover_lifecycle_invalidates_retained_paint_path() {
        let _guard = LayoutAuthorityGuard::enter();
        let mut tree = WidgetTree::new();
        let root_events = Rc::new(RefCell::new(Vec::new()));
        let root = tree.create_root(Box::new(RecordingWidget::new(1, root_events)), None, 0);
        let handled_events = Rc::new(RefCell::new(0));
        let hover_enters = Rc::new(RefCell::new(0));
        let hover_leaves = Rc::new(RefCell::new(0));
        let child = tree.add_child(root, Box::new(VisualMutationWidget::new(handled_events, hover_enters.clone(), hover_leaves.clone())), None, 0);
        let widget_id = tree.node(child).expect("child node").id;
        clear_retained_dirty(&mut tree, &[root, child]);

        let mut router = EventRouter::new();
        let mut domain_state = InteractionDomainState::new();
        router.update_hover(&mut tree, Some(widget_id), None, &mut domain_state);

        assert_eq!(*hover_enters.borrow(), 1);
        assert!(tree.node(child).expect("child node").dirty_paint);
        assert!(tree.node(root).expect("root node").dirty_composition);

        clear_retained_dirty(&mut tree, &[root, child]);
        router.update_hover(&mut tree, None, None, &mut domain_state);

        assert_eq!(*hover_leaves.borrow(), 1);
        assert!(tree.node(child).expect("child node").dirty_paint);
        assert!(tree.node(root).expect("root node").dirty_composition);
    }

    /// SPEC-HAL-024 Stage 6: Verify local_pos is computed from absolute_paint_rect
    #[test]
    fn test_local_pos_from_absolute_paint_rect() {
        let _guard = LayoutAuthorityGuard::enter();
        let mut tree = WidgetTree::new();
        let events = Rc::new(RefCell::new(Vec::new()));

        // Root at (0, 0, 200, 100)
        let root = tree.create_root(Box::new(RecordingWidget::new(1, events.clone())), None, 0);
        tree.set_rect(root, RectF::new(0.0, 0.0, 200.0, 100.0));

        // Child at (10, 20) relative to root, size (80, 60)
        let child = tree.add_child(root, Box::new(RecordingWidget::new(2, events.clone())), None, 0);
        tree.set_rect(child, RectF::new(10.0, 20.0, 80.0, 60.0));

        // Grandchild at (5, 5) relative to child, size (30, 20)
        let grandchild = tree.add_child(child, Box::new(RecordingWidget::new(3, events.clone())), None, 0);
        tree.set_rect(grandchild, RectF::new(5.0, 5.0, 30.0, 20.0));

        // Compute absolute positions and paint rects (Stage 3B)
        crate::core::app::compute_absolute_positions(&mut tree, root, Point::zero());
        crate::core::app::compute_absolute_paint_rects(&mut tree, root, Point::zero());
        // SPEC-HAL-088 Stage 3: Compute viewports for hit-testing
        tree.compute_viewports(root);

        // Verify absolute_paint_rects are correct:
        // Root: (0, 0)
        // Child: (0+10, 0+20) = (10, 20)
        // Grandchild: (10+5, 20+5) = (15, 25)
        assert_eq!(tree.get_absolute_paint_rect(grandchild).unwrap(), RectF::new(15.0, 25.0, 30.0, 20.0));

        // Simulate a pointer event at absolute (20, 30) - inside grandchild
        // Expected local_pos for grandchild: (20-15, 30-25) = (5, 5)
        let mut router = EventRouter::new();
        let mut domain_state = InteractionDomainState::new();
        // SPEC-079: Enter Routing phase before dispatch (normally done by pipeline orchestrator)
        router.enter_phase(InputPipelinePhase::Routing, PointerId::MOUSE, "test");
        #[allow(deprecated)]
        {
            let pointer_event = PointerEvent {
                id:           PointerId::MOUSE,
                global_pos:   (20.0, 30.0),
                local_pos:    (20.0, 30.0), // Will be overwritten
                kind:         PointerEventKind::Move,
                button:       None,
                modifiers:    Modifiers::default(),
                pointer_type: PointerType::Mouse, // SPEC-HAL-128 Stage 7
            };
            router.route_pointer_event(&mut tree, pointer_event, &mut domain_state);
        }

        // The grandchild should have received local_pos = (5, 5)
        let received = events.borrow();
        assert!(
            received.iter().any(|(x, y)| (*x - 5.0).abs() < 0.01 && (*y - 5.0).abs() < 0.01),
            "Expected local_pos (5, 5) for grandchild, got: {:?}",
            *received
        );
    }

    /// SPEC-HAL-024 Stage 6: Verify hit_test result is used for routing
    #[test]
    fn test_hit_test_determines_target() {
        let _guard = LayoutAuthorityGuard::enter();
        let mut tree = WidgetTree::new();
        let events = Rc::new(RefCell::new(Vec::new()));

        // Root at (0, 0, 200, 100)
        let root = tree.create_root(Box::new(RecordingWidget::new(1, events.clone())), None, 0);
        tree.set_rect(root, RectF::new(0.0, 0.0, 200.0, 100.0));

        // Two children side by side
        let left_child = tree.add_child(root, Box::new(RecordingWidget::new(2, events.clone())), None, 0);
        tree.set_rect(left_child, RectF::new(0.0, 0.0, 100.0, 100.0));

        let right_child = tree.add_child(root, Box::new(RecordingWidget::new(3, events.clone())), None, 0);
        tree.set_rect(right_child, RectF::new(100.0, 0.0, 100.0, 100.0));

        // Compute absolute positions, paint rects, and viewports
        crate::core::app::compute_absolute_positions(&mut tree, root, Point::zero());
        crate::core::app::compute_absolute_paint_rects(&mut tree, root, Point::zero());
        // SPEC-HAL-088 Stage 3: Compute viewports for hit-testing
        tree.compute_viewports(root);

        // Hit-test at (50, 50) should hit left_child
        let hit = tree.hit_test(50.0, 50.0).expect("should hit");
        assert_eq!(hit.widget_id, TreeWidgetId(2));

        // Hit-test at (150, 50) should hit right_child
        let hit = tree.hit_test(150.0, 50.0).expect("should hit");
        assert_eq!(hit.widget_id, TreeWidgetId(3));
    }

    // ============================================================================
    // SPEC-HAL-079 Phase-2: Phase Violation Tests
    // ============================================================================

    /// Test that dispatch_to_widget panics when not in Routing phase (debug only)
    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "SPEC-079 VIOLATION")]
    fn test_phase_violation_dispatch_outside_routing() {
        let _guard = LayoutAuthorityGuard::enter();
        let mut tree = WidgetTree::new();
        let events = Rc::new(RefCell::new(Vec::new()));

        let root = tree.create_root(Box::new(RecordingWidget::new(1, events.clone())), None, 0);
        tree.set_rect(root, RectF::new(0.0, 0.0, 200.0, 100.0));

        // Compute absolute positions
        crate::core::app::compute_absolute_positions(&mut tree, root, Point::zero());
        crate::core::app::compute_absolute_paint_rects(&mut tree, root, Point::zero());

        let mut router = EventRouter::new();
        let mut domain_state = InteractionDomainState::new();
        let widget_id = TreeWidgetId(1);

        // Enter HitTest phase (NOT Routing)
        router.enter_phase(InputPipelinePhase::HitTest, PointerId::MOUSE, "test");

        // This should panic: dispatch_to_widget requires Routing phase
        let _ = router.dispatch_to_widget(
            &mut tree,
            widget_id,
            &Event::Pointer(PointerEvent {
                id:           PointerId::MOUSE,
                global_pos:   (50.0, 50.0),
                local_pos:    (50.0, 50.0),
                kind:         PointerEventKind::Move,
                button:       None,
                modifiers:    Modifiers::default(),
                pointer_type: PointerType::Mouse,
            }),
            EventPhase::Target,
            None, // text_engine_ptr - not needed for this test
            &mut domain_state,
            None, // animation
        );
    }

    /// Test that entering a phase while already in a phase panics (debug only)
    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "SPEC-079 VIOLATION")]
    fn test_phase_violation_double_enter() {
        let router = EventRouter::new();

        // Enter PreHitTest
        router.enter_phase(InputPipelinePhase::PreHitTest, PointerId::MOUSE, "test");

        // This should panic: already in a phase
        router.enter_phase(InputPipelinePhase::HitTest, PointerId::MOUSE, "test");
    }

    /// Test that exiting wrong phase panics (debug only)
    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "SPEC-079 VIOLATION")]
    fn test_phase_violation_wrong_exit() {
        let router = EventRouter::new();

        // Enter PreHitTest
        router.enter_phase(InputPipelinePhase::PreHitTest, PointerId::MOUSE, "test");

        // This should panic: trying to exit HitTest but we're in PreHitTest
        router.exit_phase(InputPipelinePhase::HitTest, PointerId::MOUSE, "test");
    }

    /// Test that phase transitions work correctly
    #[test]
    fn test_phase_transitions_success() {
        let router = EventRouter::new();

        // Full pipeline should work
        router.enter_phase(InputPipelinePhase::PreHitTest, PointerId::MOUSE, "test");
        router.exit_phase(InputPipelinePhase::PreHitTest, PointerId::MOUSE, "test");

        router.enter_phase(InputPipelinePhase::HitTest, PointerId::MOUSE, "test");
        router.exit_phase(InputPipelinePhase::HitTest, PointerId::MOUSE, "test");

        router.enter_phase(InputPipelinePhase::Routing, PointerId::MOUSE, "test");
        router.exit_phase(InputPipelinePhase::Routing, PointerId::MOUSE, "test");

        router.enter_phase(InputPipelinePhase::PostProcess, PointerId::MOUSE, "test");
        router.exit_phase(InputPipelinePhase::PostProcess, PointerId::MOUSE, "test");
    }

    /// Test that complete_remaining_phases works correctly
    #[test]
    fn test_complete_remaining_phases() {
        let router = EventRouter::new();

        // Enter Routing phase
        router.enter_phase(InputPipelinePhase::Routing, PointerId::MOUSE, "test");

        // Complete remaining phases (should exit Routing, then do PostProcess)
        router.complete_remaining_phases(InputPipelinePhase::Routing, PointerId::MOUSE, "test");

        // Should be able to start a new pipeline
        router.enter_phase(InputPipelinePhase::PreHitTest, PointerId::MOUSE, "test2");
        router.exit_phase(InputPipelinePhase::PreHitTest, PointerId::MOUSE, "test2");
    }
}

#[cfg(test)]
#[path = "event_router/availability_atomic_tests.rs"]
mod availability_atomic_tests;

#[cfg(test)]
#[path = "event_router/hal126_branch_tests.rs"]
mod hal126_branch_tests;

#[cfg(all(test, not(target_arch = "wasm32"), not(target_os = "ios")))]
#[path = "event_router/eventlog_selection_tests.rs"]
mod eventlog_selection_tests;
