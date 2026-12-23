//! Compatibility TextEdit facade over one [TextArea].
//!
//! The inner TextArea owns document, editing, geometry, and scrolling. HAL108's
//! mounted availability operation reaches that same owner. This facade keeps its
//! existing construction/query and Widget delegation subset; it adds no second
//! editor state or input policy.

use crate::{
    core::{
        event::{Event, EventPhase},
        layout::{Constraints, LayoutResult},
        math::RectF,
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::text_area::TextArea,
};

/// Compatibility facade exposing a subset of [`TextArea`].
///
/// One inner field owns text, cache, selection, scroll, history, IME, and presentation.
/// The wrapper returns that same widget identity. Its explicit Widget methods forward
/// to the inner owner, while downcasts and the diagnostic label describe TextEdit.
/// TextArea's touch callbacks are not forwarded by this wrapper.
pub struct TextEdit {
    /// The single live TextArea; there is no duplicated document, policy, or scroll state.
    inner: TextArea,
}

impl TextEdit {
    /// Selects initial enabled policy on the inner editor; enabled is the default.
    ///
    /// Mounted changes use the same tree-owned availability requests as TextArea.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.inner = self.inner.with_enabled(enabled);
        self
    }

    /// Selects initial read-only policy on the inner editor; the default is false.
    ///
    /// Programmatic construction remains independent of user-edit permission.
    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.inner = self.inner.with_read_only(read_only);
        self
    }

    /// Returns the inner editor's current enabled policy.
    pub fn is_enabled(&self) -> bool {
        self.inner.is_enabled()
    }

    /// Returns the inner editor's current read-only policy.
    pub fn is_read_only(&self) -> bool {
        self.inner.is_read_only()
    }

    /// Forwards settled framework availability to the existing inner editor without a mirror policy.
    pub(crate) fn apply_availability_policy(&mut self, enabled: bool, read_only: bool) {
        self.inner.apply_availability_policy(enabled, read_only);
    }

    /// Creates a new empty wrapper and one ordinary [`TextArea::new`] owner.
    pub fn new() -> Self {
        Self { inner: TextArea::new() }
    }

    /// Creates a new wrapper with initial document text in its one inner editor.
    ///
    /// This is an associated constructor, not a builder on an existing instance. Initial
    /// text uses TextArea's direct, non-emitting construction path.
    pub fn with_text(text: impl Into<String>) -> Self {
        Self {
            inner: TextArea::new().with_text(text),
        }
    }

    /// Stores a minimum logical-height request on the inner editor.
    ///
    /// Layout performs finite-value sanitization and parent constraint handling.
    pub fn with_min_height(mut self, height: f32) -> Self {
        self.inner = self.inner.with_min_height(height);
        self
    }

    /// Stores a maximum logical-height request on the inner editor.
    ///
    /// Layout combines a usable cap with parent constraints; fixed height takes precedence.
    pub fn with_max_height(mut self, height: f32) -> Self {
        self.inner = self.inner.with_max_height(height);
        self
    }

    /// Stores a fixed logical-height request on the inner editor.
    ///
    /// The final allocation still follows Layout's finite fallbacks and parent constraints.
    pub fn with_fixed_height(mut self, height: f32) -> Self {
        self.inner = self.inner.with_fixed_height(height);
        self
    }

    /// Borrows the complete current document text from the inner editor.
    pub fn text(&self) -> &str {
        self.inner.text()
    }
}

impl Default for TextEdit {
    /// Creates the same empty wrapper as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for TextEdit {
    /// Exposes this wrapper, rather than its private inner field, for immutable downcasting.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Exposes this wrapper for a scoped mutable downcast.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TextEdit {
    /// Forwards the ordinary Update delta and context to the one inner owner.
    fn update(&mut self, dt: f32, cx: &mut UpdateContext) {
        self.inner.update(dt, cx);
    }

    /// Delegates measurement and arrangement to the inner editor without a second layout policy.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        self.inner.layout(cx, constraints, children)
    }

    /// Delegates ordinary text, input chrome, caret, selection, and scrollbar painting.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        self.inner.paint(cx, rect, children);
    }

    /// Forwards the overlay callback; the inner TextArea's separate overlay path is empty.
    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        self.inner.paint_overlay(cx, rect, tree_widget_id);
    }

    /// Delegates input to the inner editor's existing Capture, policy, editing, and scroll owners.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        self.inner.handle_event(cx, event, phase)
    }

    /// Returns the same stable widget identity as the inner TextArea.
    fn id(&self) -> WidgetInternalId {
        self.inner.id()
    }

    /// Returns the inner editor's enabled focus eligibility.
    fn focusable(&self) -> bool {
        self.inner.focusable()
    }

    /// Returns the inner editor's combined caret, scrolling, and current motion demand.
    fn needs_animation(&self) -> bool {
        self.inner.needs_animation()
    }

    /// Returns the inner editor's scroll eligibility without acquiring scroll Capture.
    fn wants_scroll(&self) -> bool {
        self.inner.wants_scroll()
    }

    /// Forwards focus notification to the existing inner editor.
    fn on_focus(&mut self, cx: &mut EventContext) {
        self.inner.on_focus(cx);
    }

    /// Forwards blur cleanup of the inner editor's local state.
    fn on_blur(&mut self, cx: &mut EventContext) {
        self.inner.on_blur(cx);
    }

    /// Forwards hover entry and any existing focused-caret blink reset.
    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        self.inner.on_hover_enter(cx);
    }

    /// Forwards hover exit to clear the inner editor's observation.
    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.inner.on_hover_leave(cx);
    }

    /// Borrows the inner editor's currently offered anchor resolver, if any.
    fn as_anchor_resolver(&self) -> Option<&dyn crate::core::scroll_state::AnchorResolver> {
        self.inner.as_anchor_resolver()
    }

    /// Returns the inner editor's enabled keyboard-Capture eligibility.
    fn capture_eligible(&self) -> bool {
        self.inner.capture_eligible()
    }

    /// Forwards actual Capture entry to the existing inner editor.
    fn on_capture_enter(&mut self, cx: &mut EventContext) {
        self.inner.on_capture_enter(cx);
    }

    /// Forwards Capture leave; the inner owner snaps caret motion and retains Focus.
    fn on_capture_leave(&mut self, cx: &mut EventContext) {
        self.inner.on_capture_leave(cx);
    }

    /// Returns the wrapper-specific diagnostic label.
    fn debug_type_name(&self) -> &'static str {
        "TextEdit"
    }
}
