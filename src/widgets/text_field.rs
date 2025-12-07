// RFC-HAL-101: TextField Widget Stage-2
// Widget shell, layout, background, text + hit-testing, focus/blur architecture
// NO caret, NO selection, NO editing

use crate::core::event::{Event, EventPhase, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::utils::math::{RectF, Size};

/// Stage-2 TextField widget.
///
/// Displays text or placeholder with themed styling.
/// Proper hit-testing, focus/blur lifecycle, hover lifecycle.
/// No caret, selection, or editing in this stage.
pub struct TextField {
    id: WidgetInternalId,
    text: String,
    placeholder: String,
    focused: bool,
    hover: bool,
}

impl TextField {
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            text: String::new(),
            placeholder: String::new(),
            focused: false,
            hover: false,
        }
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }
}

impl Default for TextField {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for TextField {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Widget for TextField {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let geom = cx.theme.geometry.text_field;
        let height = geom.height;
        let width = constraints.max_width;
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let t = cx.theme;
        let geom = t.geometry.text_field;

        // 5.2 Border - draw first (behind background)
        let border_color = if self.focused {
            t.colors.border_focused
        } else {
            t.colors.border
        };
        cx.scene
            .push_rounded_rect(rect, border_color, geom.radius, 0);

        // 5.1 Background - inset by 1px for border effect
        let bg_color = t.colors.surface;
        let inset_rect = RectF::new(
            rect.x + 1.0,
            rect.y + 1.0,
            rect.width - 2.0,
            rect.height - 2.0,
        );
        cx.scene
            .push_rounded_rect(inset_rect, bg_color, (geom.radius - 1.0).max(0.0), 1);

        // 5.3/5.4 Text or Placeholder
        let padding_x = geom.padding_x;
        let padding_y = geom.padding_y;
        let baseline_offset = t.typography.baseline_offset;
        let font_size = t.typography.font_size;

        let text_x = rect.x + padding_x;
        let text_y = rect.y + padding_y + baseline_offset;

        if !self.text.is_empty() {
            // Draw text
            let color = t.colors.text;
            let run = cx.text_engine.shape(&self.text, font_size);
            cx.text_engine.draw(&run, text_x, text_y, color, cx.scene);
        } else if !self.placeholder.is_empty() {
            // Draw placeholder with opacity
            let mut color = t.colors.placeholder;
            color.a = t.typography.placeholder_opacity;
            let run = cx.text_engine.shape(&self.placeholder, font_size);
            cx.text_engine.draw(&run, text_x, text_y, color, cx.scene);
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // RFC-HAL-009: Only handle in Target phase
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down => {
                    // RFC-HAL-100: Only respond to primary button
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }
                    tracing::info!("TextField: PointerDown → requesting focus");
                    // Request focus through proper channel
                    cx.request_focus();
                    self.focused = true;
                    true
                }
                // PointerUp, PointerMove handled by hover lifecycle
                _ => false,
            },
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    // RFC-HAL-038: Focus system - TextField accepts keyboard focus
    fn focusable(&self) -> bool {
        true
    }

    // RFC-HAL-038: Focus lifecycle - authoritative source for focus state
    fn on_focus(&mut self, _cx: &mut EventContext) {
        tracing::info!("TextField: on_focus");
        self.focused = true;
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        tracing::info!("TextField: on_blur");
        self.focused = false;
    }

    // RFC-HAL-038 Stage-7: Hover lifecycle - authoritative source for hover state
    fn on_hover_enter(&mut self, _cx: &mut EventContext) {
        tracing::info!("TextField: on_hover_enter");
        self.hover = true;
    }

    fn on_hover_leave(&mut self, _cx: &mut EventContext) {
        tracing::info!("TextField: on_hover_leave");
        self.hover = false;
    }
}
