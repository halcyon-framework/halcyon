//! The Screen contract and raw screen/modal stack bookkeeping.
//!
//! AppRoot executes lifecycle and mounting; these stacks retain entry state.

use super::{AppEvent, ChildWindowPaintContext, ChildWindowSceneState, ScreenContext, ScreenFrameContext, WindowCloseDecision};
use crate::core::{math::Point, overlay_root::DismissPolicy, widget_tree::NodeId};

/// SPEC-HAL-018: A full-screen UI state.
///
/// A Screen installs one root in the App's existing WidgetTree through
/// [`Screen::mount`], or the compatible legacy [`Screen::build`] bridge.
/// The tree owns its widgets; the Screen owns application state and retained
/// identities. Navigation and app-level logic go through `ScreenContext`.
///
/// Construction uses `ScreenFrameContext` (no navigation).
/// Lifecycle methods (`on_enter`, `on_leave`, `handle_app_event`) use full `ScreenContext`.
///
/// # Incremental Rebuild Pattern (Stage 12B/15)
///
/// The engine rebuilds a screen when **either**:
/// - The stack entry's `needs_rebuild` flag is set (via `ScreenContext::invalidate()`), **or**
/// - `screen.take_rebuild_flag()` returns true.
///
/// By default, `take_rebuild_flag()` returns true (always rebuild).
/// For screens that want incremental rebuild behavior, implement the pattern:
///
/// Keep a Boolean rebuild flag, set it from `mark_rebuild`, and return
/// `std::mem::take(&mut self.needs_rebuild)` from `take_rebuild_flag`.
/// Use [`Screen::update`] for nonstructural projection into retained widgets;
/// structural changes require the existing construction/deferred boundary.
/// The repository's `hello_world` example shows the complete counter pattern.
pub trait Screen {
    /// HAL-411: secondary-window close policy after ordinary form/action
    /// settlement. Primary App exit retains its existing policy.
    fn window_close_requested(&mut self, _cx: &mut ScreenContext<'_>) -> WindowCloseDecision {
        WindowCloseDecision::Close
    }
    /// Definitions implemented by this screen's ordinary operation owner.
    fn action_definitions(&self) -> &[crate::runtime::actions::ActionDefinition] {
        &[]
    }

    #[doc(hidden)]
    fn is_action_palette(&self) -> bool {
        false
    }

    fn action_chooser_bindings(&self) -> Vec<(crate::model::menu_item::MenuItemId, crate::runtime::actions::ActionExposure)> {
        Vec::new()
    }

    fn publish_action_chooser(&mut self, _projections: Vec<(crate::model::menu_item::MenuItemId, Option<crate::runtime::actions::ActionProjection>)>) {}

    fn default_action_request(&self, id: crate::runtime::actions::ActionId) -> Option<crate::runtime::actions::ActionRequest> {
        self.action_definitions().iter().find(|definition| definition.id == id)?.unit_request()
    }

    fn evaluate_action(
        &self,
        _request: &crate::runtime::actions::ActionRequest,
        _subject: Option<&crate::runtime::actions::ActionSubject>,
    ) -> crate::runtime::actions::ActionClaim {
        crate::runtime::actions::ActionClaim::Absent
    }

    fn execute_action(
        &mut self,
        _cx: &mut ScreenContext<'_>,
        _request: &crate::runtime::actions::ActionRequest,
        _subject: &crate::runtime::actions::ActionSubject,
    ) -> crate::runtime::actions::ActionOutcome {
        use crate::runtime::actions::{ActionOutcome, ActionRefusal};
        ActionOutcome::Rejected(ActionRefusal::Absent)
    }

    fn complete_action(
        &mut self,
        _cx: &mut ScreenContext<'_>,
        _request: &crate::runtime::actions::ActionRequest,
        _subject: &crate::runtime::actions::ActionSubject,
    ) -> crate::runtime::actions::ActionOutcome {
        use crate::runtime::actions::{ActionOutcome, ActionRefusal};
        ActionOutcome::Rejected(ActionRefusal::Absent)
    }

    fn evaluate_action_confirmation(
        &self,
        request: &crate::runtime::actions::ActionRequest,
        subject: &crate::runtime::actions::ActionSubject,
    ) -> crate::runtime::actions::ActionClaim {
        self.evaluate_action(request, Some(subject))
    }

    /// Install exactly one root under the supplied parent (HAL-410).
    ///
    /// WidgetTree owns the installed widgets. This unit-returning construction
    /// hook needs no Screen-owned placeholder. The default bridges to legacy
    /// [`Screen::build`] once; an override takes precedence over that bridge.
    /// Navigation must not happen during construction.
    ///
    /// ```
    /// use halcyon::core::app::{Screen, ScreenFrameContext};
    /// use halcyon::core::composition::widget;
    /// use halcyon::widgets::label::Label;
    ///
    /// struct Greeting;
    /// impl Screen for Greeting {
    ///     fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
    ///         cx.mount(widget(Label::new("Hello, world!")))
    ///             .expect("Greeting root construction");
    ///     }
    /// }
    /// let screen: Box<dyn Screen> = Box::new(Greeting);
    /// ```
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let mut legacy_cx = ScreenFrameContext {
            app:         &mut *cx.app,
            tree:        &mut *cx.tree,
            parent_node: cx.parent_node,
        };
        let _ = self.build(&mut legacy_cx);
    }

    /// Legacy construction hook; its historical return value is ignored by App.
    ///
    /// Existing build-only implementations and direct calls remain supported.
    /// New implementations can override [`Screen::mount`] instead. Overriding
    /// neither method is a construction invariant failure in every build.
    fn build<'a>(&'a mut self, _cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn crate::core::widget::Widget {
        panic!("INV-SCREEN-CONSTRUCTION: implement Screen::mount or Screen::build")
    }

    /// Called when this screen becomes the active (top) screen.
    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    /// Called when this screen is no longer the active screen.
    fn on_leave(&mut self, _cx: &mut ScreenContext<'_>) {}

    /// Whether this screen's required initial content is ready for presentation.
    ///
    /// Called read-only after ordinary action settlement, before scene preparation.
    /// Pending producers must use their existing wake ingress. An error aborts
    /// startup; readiness alone does not certify rendering or presentation.
    fn startup_ready(&self) -> Result<bool, String> {
        Ok(true)
    }

    /// Handle application-level events not routed through the widget tree.
    fn handle_app_event(&mut self, _event: &AppEvent, _cx: &mut ScreenContext<'_>) {}

    /// Handle a lifecycle-approved cross-window/domain signal.
    ///
    /// Called in the Signal Delivery Phase after input routing and before
    /// layout/scene/paint. Return true if the signal mutated screen state or was
    /// otherwise consumed.
    fn handle_signal(&mut self, _signal: &crate::core::signal_bus::SignalEnvelope, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    /// Paint a runtime child OS window scene without creating a second widget tree.
    ///
    /// This legacy hook paints a bounded scene-only child surface without
    /// retained controls. For a retained Screen in a native window, use
    /// [`ScreenContext::open_window`] instead.
    ///
    /// Return `true` to accept this invocation's scene output and action regions
    /// together and stop modal-first dispatch; an accepted empty scene is valid.
    /// Return `false` to discard both outputs before the next callback is tried.
    /// This publication boundary does not roll back text-engine caches or other
    /// callback effects. See [HAL-410 §5.1.1](https://github.com/halcyon-framework/halcyon/blob/master/docs/specs/SPEC-HAL-410-Application-Screen-and-Window-Integration.md#511-legacy-child-scene-callback-result).
    fn paint_child_window_scene(&self, _window: &ChildWindowSceneState, _cx: &mut ChildWindowPaintContext<'_>) -> bool {
        false
    }

    /// SPEC-HAL-018 Stage 7: Handle fused input events before widget tree routing.
    ///
    /// Called on modals (top-first) and base screen before global shortcuts.
    /// Return true if the event was fully consumed and should not propagate.
    ///
    /// Navigation via cx is allowed here (unlike build()).
    fn handle_input(&mut self, _event: &crate::core::event::FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    /// Flush pending actions after widget tree routing, before build_scene.
    ///
    /// Called at the existing post-route settlement cut and, when needed, before
    /// a later qualified input envelope. Several lawful checkpoints may occur in
    /// one frame; this hook is not an extra `Screen::update` traversal.
    /// Take owned values, settle local commands and complete required checked
    /// projection here before later dependent input (HAL-425F).
    ///
    /// This runs after route_input_event but before build_scene, so any model
    /// changes made here will be reflected in the same frame's render.
    ///
    /// Do NOT call request_redraw() from this method.
    fn flush_pending_actions(&mut self, _cx: &mut ScreenContext<'_>) {}

    /// SPEC-HAL-018 Stage 8: Return true if this modal covers the given logical point.
    ///
    /// This is used for modal hit-test shielding. When a modal is open, pointer
    /// events that fall outside the modal's coverage area are consumed (blocked)
    /// rather than routed to widgets underneath.
    ///
    /// Default: full-screen coverage (all points covered).
    ///
    /// Override for:
    /// - Dialog boxes: return true only inside the dialog rect
    /// - Bottom sheets: return true only in the sheet area
    /// - Transparent overlays that should pass through clicks
    /// - Custom modal shapes
    ///
    /// Base screens should leave default behavior untouched.
    fn covers_point(&self, _logical_pos: Point) -> bool {
        true
    }

    /// SPEC-HAL-127 Stage 4: Return the dismiss policy for this modal.
    ///
    /// S4.INV1: OverlayRoot uses this to decide when to dismiss the modal.
    /// Modal code must not decide dismissal itself.
    ///
    /// Default: modal_default() - dismiss on Escape only, not outside click.
    /// Override for palettes/popups that should dismiss on outside click.
    fn dismiss_policy(&self) -> DismissPolicy {
        DismissPolicy::modal_default()
    }

    /// SPEC-HAL-018 Stage 12: Mark this screen for rebuild.
    ///
    /// Called when screen state changes require a rebuild. Override to track
    /// internal state for incremental rebuild behavior.
    fn mark_rebuild(&mut self) {}

    /// SPEC-HAL-018 Stage 12: Check and consume the rebuild flag.
    ///
    /// App calls this once per considered entry in a rebuild traversal,
    /// even when the entry already requests a rebuild.
    ///
    /// Default returns true (always rebuild). Screens that want incremental
    /// behavior should override to track and return their internal needs_rebuild state.
    fn take_rebuild_flag(&mut self) -> bool {
        true
    }

    /// Per-frame update hook with tree access.
    /// Runs once per retained traversal for the mounted active base and each
    /// mounted modal, regardless of rebuild flag: base first, then modals
    /// bottom to top, after each entry's construction decision (HAL-410).
    /// A covered modal's update does not grant input or action eligibility.
    /// Use for data-driven value updates on retained widgets.
    /// Do NOT modify tree structure here. Value updates on existing widgets
    /// and non-structural relative-pointer semantic-cancel intents are allowed.
    fn update(&mut self, _tree: &mut crate::core::widget_tree::WidgetTree) {}
}

/// SPEC-HAL-018 Stage 12: Wrapper for screens/modals with rebuild tracking.
///
/// Each entry tracks whether the screen needs to be rebuilt on the next frame.
/// This enables incremental rebuilds: only screens that changed are rebuilt.
pub(crate) struct ScreenEntry {
    pub(super) screen:          Box<dyn Screen>,
    pub(super) action_lifetime: crate::runtime::actions::ActionLifetime,
    pub(super) local_commands:  std::rc::Rc<super::local_commands::EntryIdentity>,
    pub(super) needs_rebuild:   bool,
    /// The NodeId of this screen's mounted root widget (if any).
    /// Used for per-screen conditional rebuild: we remove only this node
    /// when rebuilding, not all children of ScreenHost.
    pub(super) mounted_node:    Option<NodeId>,
    pub(super) entered:         bool,
}

impl ScreenEntry {
    pub(super) fn new(screen: Box<dyn Screen>) -> Self {
        Self {
            screen,
            action_lifetime: crate::runtime::actions::ActionLifetime::new(),
            local_commands: super::local_commands::EntryIdentity::new(),
            // New screens always need initial build
            needs_rebuild: true,
            // No mounted widget yet
            mounted_node: None,
            entered: false,
        }
    }

    /// SPEC-HAL-127 Stage 3: Read-only covers_point check for shielding.
    ///
    /// S3.INV3: Delegates to Screen::covers_point without mutation.
    pub(crate) fn covers_point(&self, pos: Point) -> bool {
        self.screen.covers_point(pos)
    }
}

/// SPEC-HAL-018: Stack of screens for navigation.
///
/// Represents the primary "where am I" navigation stack: dashboards,
/// detail views, etc.
pub struct ScreenStack {
    pub(super) stack: Vec<ScreenEntry>,
}

impl ScreenStack {
    pub fn new() -> Self {
        Self { stack: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    pub fn len(&self) -> usize {
        self.stack.len()
    }

    /// Get mutable reference to the current (top) screen.
    pub fn current_mut(&mut self) -> Option<&mut Box<dyn Screen>> {
        self.stack.last_mut().map(|e| &mut e.screen)
    }

    /// Push a new screen onto the stack.
    pub fn push(&mut self, screen: Box<dyn Screen>) {
        if let Some(entry) = self.stack.last() {
            entry.local_commands.set_active(false);
        }
        self.stack.push(ScreenEntry::new(screen));
    }

    /// Pop the top screen from the stack.
    pub fn pop(&mut self) -> Option<Box<dyn Screen>> {
        let screen = self.stack.pop().map(|e| e.screen);
        if let Some(entry) = self.stack.last() {
            entry.local_commands.set_active(true);
        }

        screen
    }

    /// Replace the top screen with a new one.
    pub fn replace(&mut self, screen: Box<dyn Screen>) -> Option<Box<dyn Screen>> {
        let old = self.stack.pop().map(|e| e.screen);
        self.stack.push(ScreenEntry::new(screen));
        old
    }

    /// Clear all screens, returning them in reverse order (top-to-bottom).
    ///
    /// Stage 6: Returns screens so AppRoot can call on_leave on each.
    pub fn drain_reverse(&mut self) -> Vec<Box<dyn Screen>> {
        let mut result: Vec<_> = self.stack.drain(..).map(|e| e.screen).collect();
        result.reverse();
        result
    }

    /// SPEC-HAL-018 Stage 12/15: Mark the top screen for rebuild.
    ///
    /// Called when screen state changes require a rebuild.
    /// Stage 15: Also calls screen.mark_rebuild() to sync internal flag.
    pub fn mark_top_rebuild(&mut self) {
        if let Some(entry) = self.stack.last_mut() {
            entry.needs_rebuild = true;
            entry.screen.mark_rebuild();
        }
    }

    /// SPEC-HAL-018 Stage 12: Pop the top entry (screen + rebuild flag).
    ///
    /// Used by rebuild_active_view for conditional rebuild logic.
    pub(crate) fn pop_entry(&mut self) -> Option<ScreenEntry> {
        self.stack.pop()
    }

    /// SPEC-HAL-018 Stage 12: Push an entry back (screen + rebuild flag).
    ///
    /// Used by rebuild_active_view after building.
    pub(crate) fn push_entry(&mut self, entry: ScreenEntry) {
        self.stack.push(entry);
    }
}

impl Default for ScreenStack {
    fn default() -> Self {
        Self::new()
    }
}

/// SPEC-HAL-018: Stack of modal overlays.
///
/// Stage 1 models modals as screens layered above the active screen,
/// which matches the conceptual SPEC design.
pub struct ModalStack {
    pub(super) stack: Vec<ScreenEntry>,
}

impl ModalStack {
    pub fn new() -> Self {
        Self { stack: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    pub fn len(&self) -> usize {
        self.stack.len()
    }

    /// Get mutable reference to the top modal.
    pub fn top_mut(&mut self) -> Option<&mut Box<dyn Screen>> {
        self.stack.last_mut().map(|e| &mut e.screen)
    }

    /// SPEC-HAL-127 Stage 3: Read-only access to top entry for shielding checks.
    ///
    /// S3.INV3: This method allows shielding checks without ModalStack mutation.
    pub(crate) fn top_entry(&self) -> Option<&ScreenEntry> {
        self.stack.last()
    }

    /// Open a new modal on top of the stack (raw, no lifecycle).
    ///
    /// Note: AppRoot::open_modal wraps this with lifecycle calls.
    pub fn open(&mut self, modal: Box<dyn Screen>) {
        if let Some(entry) = self.stack.last() {
            entry.local_commands.set_active(false);
        }
        self.stack.push(ScreenEntry::new(modal));
    }

    /// Stage 7: Re-add a modal entry without lifecycle (for pop-modify-push pattern).
    ///
    /// Used internally when temporarily removing a modal to call methods on it
    /// without borrow conflicts, then putting it back.
    pub(crate) fn open_entry(&mut self, entry: ScreenEntry) {
        self.stack.push(entry);
    }

    /// Close the top modal. Returns the closed modal if any.
    ///
    /// Stage 6: Returns the modal so AppRoot can call on_leave.
    pub fn close_top(&mut self) -> Option<Box<dyn Screen>> {
        let screen = self.stack.pop().map(|e| e.screen);
        if let Some(entry) = self.stack.last() {
            entry.local_commands.set_active(true);
        }

        screen
    }

    /// SPEC-HAL-018 Stage 12: Pop the top entry (modal + rebuild flag).
    ///
    /// Used by rebuild_active_view for conditional rebuild logic.
    pub(crate) fn pop_entry(&mut self) -> Option<ScreenEntry> {
        self.stack.pop()
    }

    /// Close all modals, returning them in reverse order (top-to-bottom).
    ///
    /// Stage 6: Returns modals so AppRoot can call on_leave on each.
    pub fn drain_reverse(&mut self) -> Vec<Box<dyn Screen>> {
        let mut result: Vec<_> = self.stack.drain(..).map(|e| e.screen).collect();
        result.reverse();
        result
    }

    /// Iterate over all modals mutably (bottom-to-top order).
    ///
    /// Stage 4: Used by AppRoot::rebuild_active_view to call build() on each modal.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Box<dyn Screen>> {
        self.stack.iter_mut().map(|e| &mut e.screen)
    }

    /// SPEC-HAL-018 Stage 12/15: Mark the top modal for rebuild.
    ///
    /// Called when modal state changes require a rebuild.
    /// Stage 15: Also calls screen.mark_rebuild() to sync internal flag.
    pub fn mark_top_rebuild(&mut self) {
        if let Some(entry) = self.stack.last_mut() {
            entry.needs_rebuild = true;
            entry.screen.mark_rebuild();
        }
    }

    /// SPEC-HAL-018 Stage 12: Drain all entries, returning them in reverse order.
    ///
    /// Used by close_all_modals to get mounted_nodes for cleanup.
    pub(crate) fn drain_entries_reverse(&mut self) -> Vec<ScreenEntry> {
        let mut result: Vec<_> = self.stack.drain(..).collect();
        result.reverse();
        result
    }

    /// SPEC-HAL-038 Stage 3: Get mounted nodes of all modals in stack order.
    ///
    /// Returns NodeIds in bottom-to-top order, suitable for focus scope sync.
    /// Only includes modals that have been mounted (have mounted_node set).
    pub fn mounted_nodes(&self) -> Vec<NodeId> {
        self.stack.iter().filter_map(|entry| entry.mounted_node).collect()
    }
}

impl Default for ModalStack {
    fn default() -> Self {
        Self::new()
    }
}
