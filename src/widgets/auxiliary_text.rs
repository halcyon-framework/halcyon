//! Compact supporting copy styled by the current theme during layout.
//!
//! [`AuxiliaryText`] delegates paragraph layout, paint and read-only input to
//! [`TextBlock`]. It supplies supporting text, not section-heading semantics.
//! Application text replacement is explicit and recreates that backing block.

use crate::{
    core::{
        event::{Event, EventPhase},
        layout::{Constraints, LayoutResult},
        math::RectF,
        text_selection::TextSelectionPolicy,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
    widgets::text_block::TextBlock,
};

/// Theme-muted supporting text backed by a selectable [`TextBlock`].
///
/// During layout, the default size is
/// `(theme_size - 1.0).max(10.0).round()`, unless an explicit raw override was
/// stored. Layout reapplies muted color and the `Enabled` selection policy.
/// Size application retains the backing block's existing change guard.
///
/// [`Self::set_text`] recreates the backing widget, resetting its delegated
/// identity and selection. Layout, paint and events delegate to that block;
/// Capture exit is forwarded, but this wrapper implements no blur hook.
pub struct AuxiliaryText {
    /// Original application text, also supplied to each replacement block.
    text: String,

    /// Optional raw size request supplied during layout style synchronization.
    size: Option<f32>,

    /// Backing layout/paint/selection owner; also supplies the delegated widget identity.
    block: TextBlock,
}

impl AuxiliaryText {
    /// Store the source and create a backing TextBlock with `Enabled` selection.
    ///
    /// Theme-relative size and muted color are applied during layout.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            block: TextBlock::new(text.clone()).with_selection_policy(TextSelectionPolicy::Enabled),
            text,
            size: None,
        }
    }

    /// Store an unvalidated size override for layout style synchronization.
    ///
    /// This only stores the request; it does not update the backing block or
    /// invalidate a tree at the call site.
    pub fn with_size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// Replace the source and recreate the backing TextBlock, even for identical bytes.
    ///
    /// This resets delegated identity and selection, preserves an explicit size
    /// override, and leaves theme style synchronization to the next layout.
    /// There is no tree context or automatic layout/paint invalidation here.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();

        let mut block = TextBlock::new(self.text.clone()).with_selection_policy(TextSelectionPolicy::Enabled);
        if let Some(size) = self.size {
            block = block.with_size(size);
        }

        self.block = block;
    }

    /// Resolve the existing compact supporting-copy size from the theme base.
    pub(crate) fn default_font_size(base: f32) -> f32 {
        (base - 1.0).max(10.0).round()
    }

    /// Prefer the stored raw override; otherwise use the theme-derived default.
    fn resolved_font_size(&self, base: f32) -> f32 {
        self.size.unwrap_or_else(|| Self::default_font_size(base))
    }

    /// Reapply existing size/color/selection requests at the backing layout boundary.
    fn sync_block_style(&mut self, cx: &LayoutContext<'_>) {
        self.block.set_font_size(self.resolved_font_size(cx.theme.typography.font_size));
        self.block.set_color(Some(cx.theme.colors.typography.muted));
        self.block.set_selection_policy(TextSelectionPolicy::Enabled);
    }
}

impl WidgetDowncast for AuxiliaryText {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for AuxiliaryText {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        self.sync_block_style(cx);
        self.block.layout(cx, constraints, children)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        self.block.paint(cx, rect, children);
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        self.block.handle_event(cx, event, phase)
    }

    fn id(&self) -> WidgetInternalId {
        self.block.id()
    }

    fn hit_testable(&self) -> bool {
        self.block.hit_testable()
    }

    fn focusable(&self) -> bool {
        self.block.focusable()
    }

    fn capture_eligible(&self) -> bool {
        self.block.capture_eligible()
    }

    fn on_capture_leave(&mut self, cx: &mut EventContext) {
        self.block.on_capture_leave(cx);
    }

    fn debug_type_name(&self) -> &'static str {
        "AuxiliaryText"
    }
}
