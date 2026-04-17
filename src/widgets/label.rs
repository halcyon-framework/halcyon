// SPEC-HAL-011: Label (Text Display)

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::Color;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

/// Text label widget
pub struct Label {
    id: WidgetInternalId,
    pub text: String,
    /// Font size override. None = use theme.typography.font_size (default).
    pub size: Option<f32>,
    /// Text color. None = use theme.colors.typography.primary (default).
    pub color: Option<Color>,
    paint_disabled: bool,
    /// Resolved font size from last layout (for text_info() which lacks theme access)
    resolved_font_size: f32,
}

impl Label {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            text: text.into(),
            size: None,  // Default: use theme.typography.font_size
            color: None, // Default: use theme.colors.typography.primary
            paint_disabled: false,
            resolved_font_size: 13.0, // EnterpriseGrid baseline (synced in layout)
        }
    }

    pub fn with_size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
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
        // Resolve font size: explicit override or theme default
        let font_size = self.size.unwrap_or(cx.theme.typography.font_size);
        // Cache for text_info() which lacks theme access
        self.resolved_font_size = font_size;

        // SPEC-HAL-011 Section 3.5: Use LayoutContext text metrics to measure text
        let (width, _) = cx.text_engine.measure(&self.text, font_size);

        // Get accurate font metrics for height
        let metrics = cx.text_engine.metrics(&self.text, font_size);
        let height = metrics.line_height; // Use line_height for accurate spacing

        // Constrain to bounds
        let final_width = width.clamp(constraints.min_width, constraints.max_width);
        let final_height = height.clamp(constraints.min_height, constraints.max_height);

        // PM-005: Report natural text extent as content_size so ScrollArea
        // can detect horizontal overflow even when rendered size is clamped.
        let constrained = Size::new(final_width, final_height);
        let natural = Size::new(width, height);
        LayoutResult::new(constrained, natural)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Skip if parent (e.g., Button) handles text rendering
        if self.paint_disabled {
            return;
        }

        // Resolve font size: explicit override or theme default
        let font_size = self.size.unwrap_or(cx.theme.typography.font_size);

        // SPEC-HAL-011 Section 3.5: Single text draw at rect.x/y (top-left origin)
        let run = cx.text_engine.shape(&self.text, font_size);
        let color = self.color.unwrap_or(cx.theme.colors.typography.primary);
        cx.text_engine.draw(&run, rect.x, rect.y, color, cx.scene);
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        // SPEC-HAL-011 Section 3.5: No event handling
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "Label"
    }

    fn text_info(&self) -> Option<(&str, f32, Color)> {
        // Returns resolved font size from last layout (theme-aware)
        Some((
            &self.text,
            self.resolved_font_size,
            self.color.unwrap_or(Color::WHITE),
        ))
    }

    fn set_paint_disabled(&mut self, disabled: bool) {
        self.paint_disabled = disabled;
    }
}
