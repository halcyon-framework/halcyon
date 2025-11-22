// Legend Widget - Group box with header strip and content

use crate::core::layout::{
    Borders, Constraints, CornerRadius, Margins, Padding, compute_box_model, shrink_constraints,
};
use crate::core::scene::Color;
use crate::core::widget::{LayoutCtx, PaintCtx, Widget};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetId;
use crate::utils::math::{RectF, Size};

/// Legend widget - a group box with header and content
///
/// Legend lays out two children vertically (header on top, content below)
/// and draws a unified background + border around both.
pub struct Legend {
    id: WidgetId,
    pub header: NodeId,
    pub content: NodeId,
    pub padding: Padding,
    pub background: Option<Color>,
    pub border_color: Option<Color>,
    pub border_width: f32,
    pub radius: CornerRadius,
    pub spacing: f32,
}

impl Legend {
    pub fn new(header: NodeId, content: NodeId) -> Self {
        Self {
            id: WidgetId::new(),
            header,
            content,
            padding: Padding::all(8.0),
            background: None,
            border_color: None,
            border_width: 0.0,
            radius: CornerRadius::zero(),
            spacing: 8.0,
        }
    }

    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = Padding::all(padding);
        self
    }

    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    pub fn with_border(mut self, color: Color, thickness: f32) -> Self {
        self.border_color = Some(color);
        self.border_width = thickness;
        self
    }

    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = CornerRadius::all(radius);
        self
    }

    pub fn with_spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }
}

impl Widget for Legend {
    fn layout(
        &mut self,
        ctx: &mut LayoutCtx,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> Size {
        // Build borders struct
        let borders = if self.border_width > 0.0 {
            Borders::uniform(
                self.border_width,
                self.border_color.unwrap_or(Color::TRANSPARENT),
            )
        } else {
            Borders::none()
        };

        // Compute available space for content
        let content_constraints =
            shrink_constraints(constraints, Margins::zero(), borders, self.padding);

        // Layout header with full width available
        let header_size = if let Some((mut header_widget, header_children, _)) =
            ctx.tree.take_widget(self.header)
        {
            let size = header_widget.layout(ctx, content_constraints, &header_children);
            // Position header at top of content area
            let header_rect = RectF::new(
                self.padding.left + borders.width.left,
                self.padding.top + borders.width.top,
                size.width,
                size.height,
            );
            ctx.tree
                .restore_widget(self.header, header_widget, header_rect);
            size
        } else {
            Size::zero()
        };

        // Layout content below header
        let content_size = if let Some((mut content_widget, content_children, _)) =
            ctx.tree.take_widget(self.content)
        {
            let size = content_widget.layout(ctx, content_constraints, &content_children);
            // Position content below header with spacing
            let content_rect = RectF::new(
                self.padding.left + borders.width.left,
                self.padding.top + borders.width.top + header_size.height + self.spacing,
                size.width,
                size.height,
            );
            ctx.tree
                .restore_widget(self.content, content_widget, content_rect);
            size
        } else {
            Size::zero()
        };

        // Compute final size
        let inner_width = header_size.width.max(content_size.width);
        let inner_height = header_size.height + self.spacing + content_size.height;

        let inner_size = Size::new(inner_width, inner_height);
        let box_model = compute_box_model(inner_size, Margins::zero(), borders, self.padding);

        constraints.constrain(box_model.size)
    }

    fn paint(&self, ctx: &mut PaintCtx, rect: RectF, _children: &[NodeId]) {
        let radius = self.radius.uniform();

        // Draw border first (as outer rect)
        if self.border_width > 0.0 {
            if let Some(border_color) = self.border_color {
                if radius > 0.0 {
                    ctx.scene.push_rounded_rect(rect, border_color, radius, 1);
                } else {
                    ctx.scene.push_rect(rect, border_color, 1);
                }

                // Draw background on top of border to create border effect
                if let Some(bg_color) = self.background {
                    let inner_rect = RectF::new(
                        rect.x + self.border_width,
                        rect.y + self.border_width,
                        rect.width - self.border_width * 2.0,
                        rect.height - self.border_width * 2.0,
                    );
                    let inner_radius = (radius - self.border_width).max(0.0);
                    if inner_radius > 0.0 {
                        ctx.scene
                            .push_rounded_rect(inner_rect, bg_color, inner_radius, 2);
                    } else {
                        ctx.scene.push_rect(inner_rect, bg_color, 2);
                    }
                }
            }
        } else {
            // No border, just draw background
            if let Some(bg_color) = self.background {
                if radius > 0.0 {
                    ctx.scene.push_rounded_rect(rect, bg_color, radius, 1);
                } else {
                    ctx.scene.push_rect(rect, bg_color, 1);
                }
            }
        }

        // Children are painted by traversal
    }

    fn id(&self) -> WidgetId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}
