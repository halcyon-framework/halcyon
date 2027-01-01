//! Retained screen callbacks and raw screen/modal stack bookkeeping.
//!
//! AppRoot coordinates lifecycle, mounting and window-qualified dispatch;
//! the widget tree retains mounted widgets. Stack methods only manage entries.

use super::{AppEvent, ChildWindowPaintContext, ChildWindowSceneState, ScreenContext, ScreenFrameContext, WindowCloseDecision};
use crate::core::{math::Point, overlay_root::DismissPolicy, widget_tree::NodeId};

/// Application-owned state and callbacks for one retained screen or modal.
///
/// Implement [`mount`](Self::mount), or the compatible legacy [`build`](Self::build),
/// to install one root in the existing widget tree. The tree owns widgets; the
/// screen retains application state and checked widget identities. Construction
/// uses [`ScreenFrameContext`]; lifecycle and input callbacks use [`ScreenContext`].
///
/// A new entry constructs its root on the first traversal. Later traversals
/// retain it until the entry flag is set or [`take_rebuild_flag`](Self::take_rebuild_flag)
/// returns `true`. That hook defaults to `false` for base screens, modals and
/// legacy [`build`](Self::build) implementations. Use [`update`](Self::update) for
/// nonstructural projection into retained widgets. Structural requests use the
/// existing construction boundary (HAL-410 §3.1).
///
/// Action callbacks supply screen-owned claims and work to the ordinary action
/// resolver. They do not replace contextual qualification, input authority or
/// AppRoot's execution and continuation checks.
pub trait Screen {
    /// Returns the secondary-window close decision after ordinary form/action settlement.
    ///
    /// The default is `WindowCloseDecision::Close`. Primary application exit follows
    /// its separate policy; this callback does not close a native window itself.
    fn window_close_requested(&mut self, _cx: &mut ScreenContext<'_>) -> WindowCloseDecision {
        WindowCloseDecision::Close
    }

    /// Borrows the action definitions implemented by this screen.
    ///
    /// The default slice is empty. Definitions describe operations; contextual
    /// availability and execution still use the ordinary action callbacks.
    fn action_definitions(&self) -> &[crate::runtime::actions::ActionDefinition] {
        &[]
    }

    /// Identifies the internal action-palette screen for existing dispatch; defaults to `false`.
    #[doc(hidden)]
    fn is_action_palette(&self) -> bool {
        false
    }

    /// Copies menu-item bindings whose action exposures need chooser projections.
    ///
    /// The default list is empty. A binding requests projection of current action
    /// state; it is not an activation or execution credential.
    fn action_chooser_bindings(&self) -> Vec<(crate::model::menu_item::MenuItemId, crate::runtime::actions::ActionExposure)> {
        Vec::new()
    }

    /// Receives current optional action projections for the declared chooser bindings.
    ///
    /// Implementations can project these values into their chooser state. The default
    /// discards them; publication does not execute an action.
    fn publish_action_chooser(&mut self, _projections: Vec<(crate::model::menu_item::MenuItemId, Option<crate::runtime::actions::ActionProjection>)>) {}

    /// Builds the matching definition's unit request, if available.
    ///
    /// Returns `None` when no definition matches or its `unit_request` cannot be
    /// formed. This lookup does not evaluate current eligibility or execute work.
    fn default_action_request(&self, id: crate::runtime::actions::ActionId) -> Option<crate::runtime::actions::ActionRequest> {
        self.action_definitions().iter().find(|definition| definition.id == id)?.unit_request()
    }

    /// Evaluates this screen's current claim for a request and optional subject.
    ///
    /// The default is `ActionClaim::Absent`. The resolver retains contextual
    /// qualification and provider selection; a claim alone does not execute work.
    fn evaluate_action(
        &self,
        _request: &crate::runtime::actions::ActionRequest,
        _subject: Option<&crate::runtime::actions::ActionSubject>,
    ) -> crate::runtime::actions::ActionClaim {
        crate::runtime::actions::ActionClaim::Absent
    }

    /// Executes screen-owned work for the request and subject admitted by action dispatch.
    ///
    /// The default rejects with `ActionRefusal::Absent`. AppRoot retains contextual
    /// revalidation and result handling; the callback's context provides ordinary
    /// deferred navigation rather than a second dispatch authority.
    fn execute_action(
        &mut self,
        _cx: &mut ScreenContext<'_>,
        _request: &crate::runtime::actions::ActionRequest,
        _subject: &crate::runtime::actions::ActionSubject,
    ) -> crate::runtime::actions::ActionOutcome {
        use crate::runtime::actions::{ActionOutcome, ActionRefusal};
        ActionOutcome::Rejected(ActionRefusal::Absent)
    }

    /// Completes screen-owned continuation work for the revalidated request and subject.
    ///
    /// The default rejects with `ActionRefusal::Absent`. Continuation admission and
    /// lifetime checks remain with the ordinary action owner.
    fn complete_action(
        &mut self,
        _cx: &mut ScreenContext<'_>,
        _request: &crate::runtime::actions::ActionRequest,
        _subject: &crate::runtime::actions::ActionSubject,
    ) -> crate::runtime::actions::ActionOutcome {
        use crate::runtime::actions::{ActionOutcome, ActionRefusal};
        ActionOutcome::Rejected(ActionRefusal::Absent)
    }

    /// Reevaluates a request against its supplied confirmation subject.
    ///
    /// The default delegates to [`evaluate_action`](Self::evaluate_action) with
    /// `Some(subject)`; it does not execute or complete the action.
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
    /// hook needs no Screen-owned placeholder. For each construction the default
    /// calls legacy [`Screen::build`] once. A `mount` override takes precedence.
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

    /// Legacy construction hook whose returned widget reference is ignored by AppRoot.
    ///
    /// Build-only implementations and direct calls remain supported. The default
    /// [`mount`](Self::mount) calls this hook when AppRoot needs construction.
    ///
    /// # Panics
    ///
    /// The default implementation panics in every build. A screen must override
    /// `mount` or `build`.
    fn build<'a>(&'a mut self, _cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn crate::core::widget::Widget {
        panic!("INV-SCREEN-CONSTRUCTION: implement Screen::mount or Screen::build")
    }

    /// Receives AppRoot's screen-entry lifecycle callback.
    ///
    /// The default does nothing. Raw stack insertion does not invoke this hook.
    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    /// Receives AppRoot's screen-leave lifecycle callback.
    ///
    /// The default does nothing. Raw stack removal does not invoke this hook.
    fn on_leave(&mut self, _cx: &mut ScreenContext<'_>) {}

    /// Reports whether this screen's required initial content is ready for presentation.
    ///
    /// Called read-only after ordinary action settlement and before scene preparation.
    /// The default returns `Ok(true)`; an error aborts startup. Pending producers use
    /// their existing wake ingress. Readiness does not certify rendered presentation.
    fn startup_ready(&self) -> Result<bool, String> {
        Ok(true)
    }

    /// Receives application-level events outside ordinary widget-tree routing.
    ///
    /// The default does nothing; this hook does not acquire widget input authority.
    fn handle_app_event(&mut self, _event: &AppEvent, _cx: &mut ScreenContext<'_>) {}

    /// Receives a lifecycle-approved cross-window or domain signal.
    ///
    /// Delivery occurs after input routing and before layout/scene/paint. Return
    /// `true` when the signal is consumed or mutates screen state. The default
    /// returns `false`.
    fn handle_signal(&mut self, _signal: &crate::core::signal_bus::SignalEnvelope, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    /// Paints a legacy scene-only child window without creating another widget tree.
    ///
    /// For a retained screen in a native window, use [`ScreenContext::open_window`].
    /// Return `true` to accept this invocation's scene and action regions together
    /// and stop modal-first dispatch; an accepted empty scene is valid. Return
    /// `false` to discard both outputs before trying the next callback.
    ///
    /// This boundary does not roll back text-engine caches or other callback effects.
    /// The default returns `false`.
    fn paint_child_window_scene(&self, _window: &ChildWindowSceneState, _cx: &mut ChildWindowPaintContext<'_>) -> bool {
        false
    }

    /// Handles fused input before ordinary widget-tree routing and global shortcuts.
    ///
    /// AppRoot offers input to modals top-first and then the base screen under the
    /// existing routing rules. Return `true` to consume it; the default returns
    /// `false`. Deferred navigation through the context is allowed here.
    fn handle_input(&mut self, _event: &crate::core::event::FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    /// Settles pending screen work at the existing post-route action cut.
    ///
    /// A later qualified input envelope can require another settlement checkpoint in
    /// the same frame. Take owned values, settle local commands and complete required
    /// checked projection before dependent input; this is not another
    /// [`update`](Self::update) traversal.
    ///
    /// The default does nothing. Do not request redraw from this hook; ordinary
    /// settlement and dirty propagation retain frame scheduling.
    fn flush_pending_actions(&mut self, _cx: &mut ScreenContext<'_>) {}

    /// Tests this modal's coverage at a supplied logical point for overlay shielding.
    ///
    /// The default covers every point. An override can use its current panel bounds;
    /// the result is coverage information, not widget hit testing or input capture.
    fn covers_point(&self, _logical_pos: Point) -> bool {
        true
    }

    /// Returns the dismissal policy evaluated by OverlayRoot for this modal.
    ///
    /// The default `DismissPolicy::modal_default()` permits Escape dismissal and
    /// does not dismiss on outside click. Returning a policy does not itself close
    /// the modal; chooser-driven close requests use ordinary navigation.
    fn dismiss_policy(&self) -> DismissPolicy {
        DismissPolicy::modal_default()
    }

    /// Marks an implementation-owned structural rebuild flag.
    ///
    /// The default does nothing. A screen with its own structural flag can override
    /// this alongside [`take_rebuild_flag`](Self::take_rebuild_flag). AppRoot keeps
    /// the entry's rebuild flag independently.
    fn mark_rebuild(&mut self) {}

    /// Returns the screen's structural rebuild request.
    ///
    /// AppRoot calls this once per considered entry in a rebuild traversal, even
    /// when the entry flag already requires construction. The default returns
    /// `false`, so the installed root remains until a rebuild is requested. An
    /// override can consume a screen-owned flag or return `true` every time to
    /// rebuild on each traversal.
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }

    /// Projects nonstructural values into the retained widget tree.
    ///
    /// Runs once per retained traversal for the mounted active base and each mounted
    /// modal, base first then modals bottom-to-top, after each construction decision.
    /// A covered modal's update does not grant input or action eligibility.
    ///
    /// The default does nothing. Keep tree structure unchanged; value updates and
    /// nonstructural relative-pointer semantic-cancel intents use their existing
    /// owners.
    fn update(&mut self, _tree: &mut crate::core::widget_tree::WidgetTree) {}
}

// One retained screen entry with action/command lifetimes and construction state.
pub(crate) struct ScreenEntry {
    pub(super) screen:          Box<dyn Screen>,
    pub(super) action_lifetime: crate::runtime::actions::ActionLifetime,
    pub(super) local_commands:  std::rc::Rc<super::local_commands::EntryIdentity>,
    pub(super) needs_rebuild:   bool,
    // Only this root is removed when rebuilding the entry.
    pub(super) mounted_node:    Option<NodeId>,
    pub(super) entered:         bool,
}

impl ScreenEntry {
    pub(super) fn new(screen: Box<dyn Screen>) -> Self {
        Self {
            screen,
            action_lifetime: crate::runtime::actions::ActionLifetime::new(),
            local_commands: super::local_commands::EntryIdentity::new(),
            // A new entry requires its initial construction.
            needs_rebuild: true,
            mounted_node: None,
            entered: false,
        }
    }

    // Query coverage without changing entry or screen state.
    pub(crate) fn covers_point(&self, pos: Point) -> bool {
        self.screen.covers_point(pos)
    }
}

/// Raw navigation-stack storage for screen entries.
///
/// The top entry is the current screen. These methods manage entries, rebuild
/// flags and entry-local command activity only; AppRoot owns mounting, lifecycle,
/// focus and navigation settlement. Applications ordinarily navigate through
/// [`ScreenContext`] rather than mutating a stack directly.
pub struct ScreenStack {
    pub(super) stack: Vec<ScreenEntry>,
}

impl ScreenStack {
    /// Creates an empty stack without mounting a screen.
    pub fn new() -> Self {
        Self { stack: Vec::new() }
    }

    /// Returns whether the stack contains no entries.
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    /// Returns the number of stored screen entries.
    pub fn len(&self) -> usize {
        self.stack.len()
    }

    /// Borrows the top screen, or returns `None` for an empty stack.
    ///
    /// The borrow does not enter, mount or activate the screen.
    pub fn current_mut(&mut self) -> Option<&mut Box<dyn Screen>> {
        self.stack.last_mut().map(|e| &mut e.screen)
    }

    /// Appends a fresh entry and deactivates the previous top entry's local commands.
    ///
    /// The new entry needs initial construction. This raw operation does not mount
    /// widgets or invoke screen lifecycle callbacks.
    pub fn push(&mut self, screen: Box<dyn Screen>) {
        if let Some(entry) = self.stack.last() {
            entry.local_commands.set_active(false);
        }

        self.stack.push(ScreenEntry::new(screen));
    }

    /// Removes and returns the top screen, reactivating local commands on the new top.
    ///
    /// Returns `None` for an empty stack. Widget cleanup and lifecycle callbacks are
    /// not performed by this raw operation.
    pub fn pop(&mut self) -> Option<Box<dyn Screen>> {
        let screen = self.stack.pop().map(|e| e.screen);

        if let Some(entry) = self.stack.last() {
            entry.local_commands.set_active(true);
        }

        screen
    }

    /// Replaces the top entry with a fresh one and returns the removed screen.
    ///
    /// An empty stack simply receives the new entry and returns `None`. This does
    /// not mount widgets or invoke lifecycle callbacks.
    pub fn replace(&mut self, screen: Box<dyn Screen>) -> Option<Box<dyn Screen>> {
        let old = self.stack.pop().map(|e| e.screen);
        self.stack.push(ScreenEntry::new(screen));

        old
    }

    /// Removes all entries and returns their screens from top to bottom.
    ///
    /// AppRoot can then perform its lifecycle and widget cleanup. Draining the raw
    /// stack does not perform those effects itself.
    pub fn drain_reverse(&mut self) -> Vec<Box<dyn Screen>> {
        let mut result: Vec<_> = self.stack.drain(..).map(|e| e.screen).collect();
        result.reverse();

        result
    }

    /// Sets the top entry's rebuild flag and calls its screen's rebuild hook.
    ///
    /// An empty stack is unchanged. This method does not construct widgets or
    /// independently schedule a frame.
    pub fn mark_top_rebuild(&mut self) {
        if let Some(entry) = self.stack.last_mut() {
            entry.needs_rebuild = true;
            entry.screen.mark_rebuild();
        }
    }

    // Temporarily detach an entry while preserving its lifecycle and mounted root.
    pub(crate) fn pop_entry(&mut self) -> Option<ScreenEntry> {
        self.stack.pop()
    }

    // Restore an entry after AppRoot's construction work.
    pub(crate) fn push_entry(&mut self, entry: ScreenEntry) {
        self.stack.push(entry);
    }
}

impl Default for ScreenStack {
    /// Creates an empty screen stack.
    fn default() -> Self {
        Self::new()
    }
}

/// Raw storage for modal screen entries ordered from bottom to top.
///
/// AppRoot and OverlayRoot retain mounting, lifecycle, shielding, dismissal and
/// focus ownership. These methods only manage stored entries and their local
/// rebuild/command state; ordinary modal requests go through [`ScreenContext`].
pub struct ModalStack {
    pub(super) stack: Vec<ScreenEntry>,
}

impl ModalStack {
    /// Creates an empty modal stack without opening an overlay.
    pub fn new() -> Self {
        Self { stack: Vec::new() }
    }

    /// Returns whether no modal entries are stored.
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    /// Returns the number of stored modal entries.
    pub fn len(&self) -> usize {
        self.stack.len()
    }

    /// Borrows the top modal, or returns `None` when the stack is empty.
    ///
    /// The borrow does not change lifecycle, focus or mounting.
    pub fn top_mut(&mut self) -> Option<&mut Box<dyn Screen>> {
        self.stack.last_mut().map(|e| &mut e.screen)
    }

    // Borrow the current entry for the existing shielding check.
    pub(crate) fn top_entry(&self) -> Option<&ScreenEntry> {
        self.stack.last()
    }

    /// Appends a fresh modal entry and deactivates the previous modal's local commands.
    ///
    /// The new entry requires initial construction. This raw operation does not
    /// invoke lifecycle hooks, mount widgets or establish an overlay focus scope.
    pub fn open(&mut self, modal: Box<dyn Screen>) {
        if let Some(entry) = self.stack.last() {
            entry.local_commands.set_active(false);
        }

        self.stack.push(ScreenEntry::new(modal));
    }

    // Restore a temporarily detached entry without lifecycle calls.
    pub(crate) fn open_entry(&mut self, entry: ScreenEntry) {
        self.stack.push(entry);
    }

    /// Removes and returns the top modal, reactivating the next modal's local commands.
    ///
    /// Returns `None` when empty. AppRoot retains lifecycle, widget cleanup and focus
    /// settlement; this method does not perform them.
    pub fn close_top(&mut self) -> Option<Box<dyn Screen>> {
        let screen = self.stack.pop().map(|e| e.screen);

        if let Some(entry) = self.stack.last() {
            entry.local_commands.set_active(true);
        }

        screen
    }

    // Detach the complete entry for AppRoot's retained reconstruction.
    pub(crate) fn pop_entry(&mut self) -> Option<ScreenEntry> {
        self.stack.pop()
    }

    /// Removes all entries and returns their modals from top to bottom.
    ///
    /// Lifecycle and widget cleanup remain with AppRoot.
    pub fn drain_reverse(&mut self) -> Vec<Box<dyn Screen>> {
        let mut result: Vec<_> = self.stack.drain(..).map(|e| e.screen).collect();
        result.reverse();
        result
    }

    /// Borrows the stored modals mutably in bottom-to-top order.
    ///
    /// Iteration does not build, mount or invoke the modals.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Box<dyn Screen>> {
        self.stack.iter_mut().map(|e| &mut e.screen)
    }

    /// Sets the top modal entry's rebuild flag and calls its screen's rebuild hook.
    ///
    /// An empty stack is unchanged; construction and frame scheduling remain external.
    pub fn mark_top_rebuild(&mut self) {
        if let Some(entry) = self.stack.last_mut() {
            entry.needs_rebuild = true;
            entry.screen.mark_rebuild();
        }
    }

    // Keep mounted roots and lifetimes available during AppRoot's close cleanup.
    pub(crate) fn drain_entries_reverse(&mut self) -> Vec<ScreenEntry> {
        let mut result: Vec<_> = self.stack.drain(..).collect();
        result.reverse();

        result
    }

    /// Copies the mounted root IDs in bottom-to-top order.
    ///
    /// Entries without a recorded mounted root are omitted. This is bookkeeping,
    /// not a fresh widget-tree or focus-eligibility validation.
    pub fn mounted_nodes(&self) -> Vec<NodeId> {
        self.stack.iter().filter_map(|entry| entry.mounted_node).collect()
    }
}

impl Default for ModalStack {
    /// Creates an empty modal stack.
    fn default() -> Self {
        Self::new()
    }
}
