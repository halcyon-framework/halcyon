//! Passive in-flow use of the existing tooltip material, HAL-012 retained hints.

use super::*;

/// A retained plain caption, or a bare stock hint surface for an ordinary underlay.
/// It has no trigger, manager, child tree, input, focus or overlay behavior.
pub struct InlineHint {
    id:      WidgetInternalId,
    caption: Option<String>,
    size:    Size,
}

impl InlineHint {
    /// Author a plain caption with the tooltip's stock measured text and padding.
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            id:      WidgetInternalId::new(),
            caption: Some(caption.into()),
            size:    Size::zero(),
        }
    }
    /// Author only the existing hint face, with zero natural requested size.
    pub fn surface() -> Self {
        Self {
            id:      WidgetInternalId::new(),
            caption: None,
            size:    Size::zero(),
        }
    }
    /// The authored caption, independent of clipping; None is the bare surface.
    pub fn caption(&self) -> Option<&str> {
        self.caption.as_deref()
    }
    /// Replace the caption or clear it to a bare surface. Equal text allocates
    /// nothing. A true result requires ordinary local Layout and Paint invalidation.
    pub fn set_caption(&mut self, caption: Option<&str>) -> bool {
        if self.caption.as_deref() == caption {
            return false;
        }
        self.caption = caption.map(str::to_owned);
        true
    }
}

impl WidgetDowncast for InlineHint {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
impl Widget for InlineHint {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert!(children.is_empty(), "InlineHint has no interactive children");
        let natural = self
            .caption
            .as_deref()
            .map_or(Size::zero(), |text| measure_text(cx.text_engine, cx.theme, text));
        self.size = constraints.constrain(natural);
        LayoutResult::new(self.size, natural)
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        presentation::paint(cx, rect, self.caption.as_deref(), 0);
    }
    fn clip_bounds(&self) -> Option<RectF> {
        Some(RectF::new(0.0, 0.0, self.size.width, self.size.height))
    }
    fn theme_change_requires_layout(&self, previous: &crate::core::theme::Theme, next: &crate::core::theme::Theme) -> bool {
        self.caption.is_some() && previous.ui_body(previous.typography.font_size) != next.ui_body(next.typography.font_size)
    }
}
