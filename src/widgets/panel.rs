// SPEC-HAL-011: Panel (Framed / Bordered Container)

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{
    Borders, Constraints, CornerRadius, LayoutResult, Margins, Padding, compute_box_model,
    shrink_constraints,
};
use crate::core::math::RectF;
use crate::core::paint::{Color, ShadowMode};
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
    /// Background color. None = `surfaces.content` for Card mode (title
    /// is Some), `surfaces.base0` for plain Panel.
    pub background: Option<Color>,
    /// Optional title rendered as painted chrome at the top of the content
    /// area, with a 1px separator below. Purely visual — not a child widget.
    pub title: Option<String>,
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
            border: Borders::new(1.0, Color::TRANSPARENT),
            // INV-CONSTRUCTOR-FALLBACK: Inert default; synced from theme in layout()
            radius: CornerRadius::all(6.0),
            background: None, // Default: use theme.colors.surfaces.content
            title: None,
        }
    }

    /// Card-style preset: 4px rounded corners, 12px padding, transparent
    /// border (Card paints a visible theme border in `paint()` because
    /// `title` is Some), and an elevated background chosen dynamically.
    pub fn card(child: NodeId, title: &str) -> Self {
        Self {
            id: WidgetInternalId::new(),
            child,
            margin: Margins::zero(),
            padding: Padding::all(12.0),
            border: Borders::new(1.0, Color::TRANSPARENT),
            radius: CornerRadius::all(4.0),
            background: None,
            title: Some(title.to_string()),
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

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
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

        // Title occupies vertical space at the top of the content area when present.
        let title_height = if self.title.is_some() {
            cx.theme.typography.font_size + 8.0
        } else {
            0.0
        };

        // SPEC-HAL-010: Use canonical box model
        let mut child_constraints = shrink_constraints(constraints, self.margin, border, padding);
        // Reduce vertical room available to the child by the title strip.
        child_constraints.max_height = (child_constraints.max_height - title_height).max(0.0);
        child_constraints.min_height = (child_constraints.min_height - title_height).max(0.0);

        // Layout child
        let child_size =
            if let Some((mut child_widget, child_children, _)) = cx.tree.take_widget(self.child) {
                // SPEC-HAL-086 Stage 2: Extract size from LayoutResult
                let result = child_widget.layout(cx, child_constraints, &child_children);
                let size = result.size;

                // SPEC-HAL-010: Compute box model and position child
                let box_model = compute_box_model(size, self.margin, border, padding);
                let new_rect = RectF::new(
                    box_model.content_offset.0,
                    box_model.content_offset.1 + title_height,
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
                // SPEC-HAL-158 INV-ZERO-2: Illegal zero-size return (ERROR classification)
                // Panel requires a child; missing child is a layout error.
                // RELEASE-GRADE: This is a structural corruption - panic in ALL builds.
                panic!(
                    "\n\
                    ╔══════════════════════════════════════════════════════════════════════╗\n\
                    ║  SPEC-HAL-158 INV-ZERO-2 VIOLATION: Panel layout corruption          ║\n\
                    ╠══════════════════════════════════════════════════════════════════════╣\n\
                    ║  Panel failed to take child widget for NodeId {:?}\n\
                    ║  \n\
                    ║  Panel requires a child widget. Missing child means corrupted tree. ║\n\
                    ╚══════════════════════════════════════════════════════════════════════╝",
                    self.child
                );
            };

        // SPEC-HAL-010: Final size from box model
        // SPEC-HAL-086 Stage 2: Return LayoutResult (no overflow)
        let mut size = compute_box_model(child_size, self.margin, border, padding).size;
        // Title strip lives inside the content rect; add it back to the total.
        size.height += title_height;
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Geometry precedence: theme token (if available) → constructor default
        // SPEC-HAL-090 / SPEC-HAL-096C
        let border_width = cx.theme.borders.b1;
        let radius = cx.theme.radii.l;

        // SPEC-HAL-010: Paint uses rect from traversal
        // Apply margin inset to get visual panel rect
        let panel_rect = RectF::new(
            rect.x + self.margin.left,
            rect.y + self.margin.top,
            rect.width - self.margin.horizontal(),
            rect.height - self.margin.vertical(),
        );

        // Card-style elevated background when title is present; otherwise the
        // page-surface default (`surfaces.base0` — the same color the scene
        // clear uses, so a Panel-as-root produces the wireframe-style page
        // wash by default). Card uses `surfaces.content` — lighter than base0
        // in both themes — to create the illusion of a floating surface.
        let bg_color = self.background.unwrap_or_else(|| {
            if self.title.is_some() {
                // Elevated surface: lighter than base0 canvas.
                // Light theme: white card on gray canvas (macOS/Windows pattern).
                // Dark theme: 0x19191C on 0x111113 (Material elevation model).
                cx.theme.colors.surfaces.content
            } else {
                cx.theme.colors.surfaces.base0
            }
        });

        // Card mode: drop shadow under the panel to create elevation off the
        // page surface. blur=6, alpha=15%, spread=0.5 — visible but not
        // dominant. Pushed BEFORE the background at z=0.
        if self.title.is_some() {
            cx.scene.push_shadow(
                panel_rect,
                self.radius.top_left,
                ShadowMode::Drop,
                (0.0, 1.5),
                0.5,
                6.0,
                Color::from_linear(0.0, 0.0, 0.0, 0.15),
                0,
                None,
            );
        }

        // Border color: Card mode uses the theme's default border so the card
        // has a visible outline. Plain Panels honor the constructor-set
        // border color (transparent by default — preserves prior visuals
        // for callers that didn't opt in to a colored border).
        let border_color = if self.title.is_some() {
            cx.theme.colors.borders.default
        } else {
            self.border.color
        };

        // Build decoration stack with background and optional border
        let stack = if border_width > 0.0 {
            DecorationStack::background(bg_color, radius).with_border(BorderStyle::new(
                border_width,
                border_color,
                radius,
            ))
        } else {
            DecorationStack::background(bg_color, radius)
        };

        // No focus, no hover for Panel (pure chrome)
        let state = DecorationState::default();

        // base_z=0: container background sits below child content. Children
        // paint at z=0+ after the parent in traversal order, so child
        // backgrounds (z=0) appear on top of this background (z=0) due to
        // later paint order — controls inside the Panel are no longer
        // covered by the parent's gray fill.
        stack.paint(cx.scene, panel_rect, state, 0);

        // Title chrome: text top-left inside the panel content area, with a
        // 1px subtle separator below it spanning the full content width.
        // Layout reserved `title_height = font_size + 8.0` at the top.
        if let Some(ref title) = self.title {
            let font_size = cx.theme.typography.font_size;
            let title_height = font_size + 8.0;
            let title_x = panel_rect.x + border_width + self.padding.left;
            let title_y = panel_rect.y + border_width + 4.0;
            let title_run = cx.text_engine.shape(title, font_size);
            cx.text_engine.draw(
                &title_run,
                title_x,
                title_y,
                cx.theme.colors.typography.primary,
                cx.scene,
            );

            let sep_x = panel_rect.x + border_width;
            let sep_y = panel_rect.y + border_width + title_height;
            let sep_w = (panel_rect.width - 2.0 * border_width).max(0.0);
            cx.scene.push_rect(
                RectF::new(sep_x, sep_y, sep_w, 1.0),
                cx.theme.colors.borders.subtle,
                4,
                None,
            );
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        // SPEC-HAL-011: Transparent, does not intercept events
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "Panel"
    }
}
