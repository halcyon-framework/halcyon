// RFC-HAL-011: Panel (Framed / Bordered Container)

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{
    Borders, Constraints, CornerRadius, LayoutResult, Margins, Padding, compute_box_model,
    shrink_constraints,
};
use crate::core::math::RectF;
use crate::core::paint::Color;
use crate::core::style::{BorderStyle, DecorationStack, DecorationState};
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
            // INV-CONSTRUCTOR-FALLBACK: Inert default; synced from theme in layout()
            padding: Padding::all(8.0),
            // INV-CONSTRUCTOR-FALLBACK: Inert default; synced from theme in layout()
            // TODO: Borders struct stores color directly; should be Option<Color> resolved at paint
            border: Borders::new(1.0, Color::from_hex(0x505050)),
            // INV-CONSTRUCTOR-FALLBACK: Inert default; synced from theme in layout()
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
        // INV-GEOM-SYNC-PANEL: Theme geometry sync (CANONICAL LOCATION)
        // Theme → local sync MUST happen here in layout(), before paint/event.
        // Paint/event code MUST NOT read theme directly for geometry.
        // Constructor defaults are inert fallbacks only.
        let padding = Padding::all(cx.theme.padding.m);
        let border = Borders::new(cx.theme.borders.b1, self.border.color);

        // RFC-HAL-010: Use canonical box model
        let child_constraints = shrink_constraints(constraints, self.margin, border, padding);

        // Layout child
        let child_size =
            if let Some((mut child_widget, child_children, _)) = cx.tree.take_widget(self.child) {
                // RFC-HAL-086 Stage 2: Extract size from LayoutResult
                let result = child_widget.layout(cx, child_constraints, &child_children);
                let size = result.size;

                // RFC-HAL-010: Compute box model and position child
                let box_model = compute_box_model(size, self.margin, border, padding);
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
                // RFC-HAL-158 INV-ZERO-2: Illegal zero-size return (ERROR classification)
                // Panel requires a child; missing child is a layout error.
                // RELEASE-GRADE: This is a structural corruption - panic in ALL builds.
                panic!(
                    "\n\
                    ╔══════════════════════════════════════════════════════════════════════╗\n\
                    ║  RFC-HAL-158 INV-ZERO-2 VIOLATION: Panel layout corruption          ║\n\
                    ╠══════════════════════════════════════════════════════════════════════╣\n\
                    ║  Panel failed to take child widget for NodeId {:?}\n\
                    ║  \n\
                    ║  Panel requires a child widget. Missing child means corrupted tree. ║\n\
                    ╚══════════════════════════════════════════════════════════════════════╝",
                    self.child
                );
            };

        // RFC-HAL-010: Final size from box model
        // RFC-HAL-086 Stage 2: Return LayoutResult (no overflow)
        let size = compute_box_model(child_size, self.margin, border, padding).size;
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Geometry precedence: theme token (if available) → constructor default
        // RFC-HAL-090 / RFC-HAL-096C
        let border_width = cx.theme.borders.b1;
        let radius = cx.theme.radii.l;

        // RFC-HAL-010: Paint uses rect from traversal
        // Apply margin inset to get visual panel rect
        let panel_rect = RectF::new(
            rect.x + self.margin.left,
            rect.y + self.margin.top,
            rect.width - self.margin.horizontal(),
            rect.height - self.margin.vertical(),
        );

        let bg_color = self.background.unwrap_or(cx.theme.colors.surfaces.content);

        // Build decoration stack with background and optional border
        let stack = if border_width > 0.0 {
            DecorationStack::background(bg_color, radius).with_border(BorderStyle::new(
                border_width,
                self.border.color,
                radius,
            ))
        } else {
            DecorationStack::background(bg_color, radius)
        };

        // No focus, no hover for Panel (pure chrome)
        let state = DecorationState::default();

        // base_z=2: border outer at z=2, background inner at z=3
        stack.paint(cx.scene, panel_rect, state, 2);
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
