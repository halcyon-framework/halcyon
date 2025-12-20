// RFC-HAL-101: TextEdit Widget Stage 1 - Minimal Widget Skeleton
//
// Zero rendering. Zero selection. Zero editing.
// Only the struct, registration in widget tree, and a dummy paint.

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::scene::Color;
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

/// Stage 1: Minimal TextEdit widget skeleton.
///
/// Contains only text storage. No cursor, selection, layout cache, or editing logic.
pub struct TextEdit {
    id: WidgetInternalId,
    text: String,
}

impl TextEdit {
    /// Create a new empty TextEdit.
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            text: String::new(),
        }
    }

    /// Create a TextEdit with initial text.
    pub fn with_text(text: impl Into<String>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            text: text.into(),
        }
    }
}

impl Default for TextEdit {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for TextEdit {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TextEdit {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Fixed height (e.g., 20 px), width = constraints.max_width
        let size = Size::new(constraints.max_width, 20.0);
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Draw a simple background rect - no text, no caret
        let bg_color = Color::rgba(0.15, 0.15, 0.2, 1.0);
        cx.scene.push_rect(rect, bg_color, 0);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}
