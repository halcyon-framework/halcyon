// RFC-HAL-011: Label (Text Display)

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::scene::Color;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

/// Text label widget
pub struct Label {
    id: WidgetInternalId,
    pub text: String,
    pub size: f32,
    /// Text color. None = use theme.colors.typography.primary (default).
    pub color: Option<Color>,
    paint_disabled: bool,
}

impl Label {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            text: text.into(),
            size: 18.0,
            color: None, // Default: use theme.colors.typography.primary
            paint_disabled: false,
        }
    }

    pub fn with_size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

impl WidgetDowncast for Label {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Label {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // RFC-HAL-011 Section 3.5: Use LayoutContext text metrics to measure text
        let (width, _) = cx.text_engine.measure(&self.text, self.size);

        // Get accurate font metrics for height
        let metrics = cx.text_engine.metrics(&self.text, self.size);
        let height = metrics.line_height; // Use line_height for accurate spacing

        // Constrain to bounds
        let final_width = width.clamp(constraints.min_width, constraints.max_width);
        let final_height = height.clamp(constraints.min_height, constraints.max_height);

        // RFC-HAL-086 Stage 2: Return LayoutResult (no overflow)
        LayoutResult::fit(Size::new(final_width, final_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Skip if parent (e.g., Button) handles text rendering
        if self.paint_disabled {
            return;
        }

        // RFC-HAL-011 Section 3.5: Single text draw at rect.x/y (top-left origin)
        let run = cx.text_engine.shape(&self.text, self.size);
        let color = self.color.unwrap_or(cx.theme.colors.typography.primary);
        cx.text_engine.draw(&run, rect.x, rect.y, color, cx.scene);
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        // RFC-HAL-011 Section 3.5: No event handling
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn text_info(&self) -> Option<(&str, f32, crate::core::scene::Color)> {
        // TODO: text_info should ideally return Option<Color> and let caller use theme fallback
        Some((&self.text, self.size, self.color.unwrap_or(Color::WHITE)))
    }

    fn set_paint_disabled(&mut self, disabled: bool) {
        self.paint_disabled = disabled;
    }
}
