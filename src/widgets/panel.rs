// RFC-HAL-011: Panel (Framed / Bordered Container)

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{
    Borders, Constraints, CornerRadius, LayoutResult, Margins, Padding, compute_box_model,
    shrink_constraints,
};
use crate::core::math::{RectF, Size};
use crate::core::scene::Color;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

/// Framed container with border and background
pub struct Panel {
    id: WidgetInternalId,
    pub child: NodeId,
    pub margin: Margins,
    pub padding: Padding,
    pub border: Borders,
    pub radius: CornerRadius,
    /// Background color. None = use theme.colors.surfaces.content (default).
    pub background: Option<Color>,
}

impl Panel {
    pub fn new(child: NodeId) -> Self {
        Self {
            id: WidgetInternalId::new(),
            child,
            margin: Margins::zero(),
            padding: Padding::all(8.0),
            // TODO: Borders struct stores color directly; should be Option<Color> resolved at paint
            border: Borders::new(1.0, Color::from_hex(0x505050)),
            radius: CornerRadius::all(6.0),
            background: None, // Default: use theme.colors.surfaces.content
        }
    }

    pub fn with_margin(mut self, margin: f32) -> Self {
        self.margin = Margins::all(margin);
        self
    }

    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = Padding::all(padding);
        self
    }

    pub fn with_border(mut self, color: Color, width: f32) -> Self {
        self.border = Borders::new(width, color);
        self
    }

    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = CornerRadius::all(radius);
        self
    }

    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }
}

impl WidgetDowncast for Panel {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Panel {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // RFC-HAL-010: Use canonical box model
        let child_constraints =
            shrink_constraints(constraints, self.margin, self.border, self.padding);

        // Layout child
        let child_size =
            if let Some((mut child_widget, child_children, _)) = cx.tree.take_widget(self.child) {
                // RFC-HAL-086 Stage 2: Extract size from LayoutResult
                let result = child_widget.layout(cx, child_constraints, &child_children);
                let size = result.size;

                // RFC-HAL-010: Compute box model and position child
                let box_model = compute_box_model(size, self.margin, self.border, self.padding);
                let new_rect = RectF::new(
                    box_model.content_offset.0,
                    box_model.content_offset.1,
                    size.width,
                    size.height,
                );
                cx.tree.restore_widget(self.child, child_widget, new_rect);

                // DEBUG: Stamp layout epoch (Panel bypasses layout_child, must stamp manually)
                #[cfg(debug_assertions)]
                if let Some(node) = cx.tree.node_mut(self.child) {
                    node.layout_epoch = crate::core::app::current_layout_epoch();
                }

                size
            } else {
                Size::zero()
            };

        // RFC-HAL-010: Final size from box model
        // RFC-HAL-086 Stage 2: Return LayoutResult (no overflow)
        let size = compute_box_model(child_size, self.margin, self.border, self.padding).size;
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-010: Paint uses rect from traversal
        // Apply margin inset to get visual panel rect
        let panel_rect = RectF::new(
            rect.x + self.margin.left,
            rect.y + self.margin.top,
            rect.width - self.margin.horizontal(),
            rect.height - self.margin.vertical(),
        );

        // Draw background
        let bg_color = self.background.unwrap_or(cx.theme.colors.surfaces.content);
        let radius = self.radius.uniform();
        if radius > 0.0 {
            cx.scene.push_rounded_rect(panel_rect, bg_color, radius, 2);
        } else {
            cx.scene.push_rect(panel_rect, bg_color, 2);
        }

        // Draw border
        let border_width = self.border.width.left; // Use uniform border width
        if border_width > 0.0 {
            cx.scene.push_border_rect(
                panel_rect,
                Color::TRANSPARENT,
                self.border.color,
                border_width,
                2,
            );
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        // RFC-HAL-011: Transparent, does not intercept events
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}
