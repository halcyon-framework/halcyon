// RFC-HAL-011: ScrollArea (Scrolling Container)

use crate::core::event::{Event, EventPhase, PointerEventKind};
use crate::core::layout::Constraints;
use crate::core::scene::Color;
use crate::core::widget::{EventCtx, LayoutCtx, PaintCtx, Widget};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetId;
use crate::utils::math::{RectF, Size};

/// Scrolling container for large content
pub struct ScrollArea {
    id: WidgetId,
    pub content: NodeId,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub max_scroll_x: f32,
    pub max_scroll_y: f32,
    pub show_scrollbars: bool,
    // Viewport and content sizes
    viewport_size: Size,
    content_size: Size,
}

impl ScrollArea {
    pub fn new(content: NodeId) -> Self {
        Self {
            id: WidgetId::new(),
            content,
            scroll_x: 0.0,
            scroll_y: 0.0,
            max_scroll_x: 0.0,
            max_scroll_y: 0.0,
            show_scrollbars: true,
            viewport_size: Size::zero(),
            content_size: Size::zero(),
        }
    }

    pub fn with_scrollbars(mut self, show: bool) -> Self {
        self.show_scrollbars = show;
        self
    }
}

impl Widget for ScrollArea {
    fn layout(
        &mut self,
        ctx: &mut LayoutCtx,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> Size {
        // RFC-HAL-011 Section 3.9:
        // 1. Determine viewport (constraints)
        // 2. Layout content with infinite constraints
        // 3. Compute max_scroll = content_size - viewport_size
        // 4. Return viewport size

        self.viewport_size = Size::new(constraints.max_width, constraints.max_height);

        // Layout content with infinite constraints (content decides size)
        let infinite_constraints = Constraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY);

        self.content_size = if let Some((mut content_widget, content_children, content_rect)) =
            ctx.tree.take_widget(self.content)
        {
            let size = content_widget.layout(ctx, infinite_constraints, &content_children);

            // Position content at -scroll_x, -scroll_y for scrolling effect
            let new_rect = RectF::new(-self.scroll_x, -self.scroll_y, size.width, size.height);
            ctx.tree
                .restore_widget(self.content, content_widget, new_rect);

            size
        } else {
            Size::zero()
        };

        // Compute max scroll offsets
        self.max_scroll_x = (self.content_size.width - self.viewport_size.width).max(0.0);
        self.max_scroll_y = (self.content_size.height - self.viewport_size.height).max(0.0);

        // Clamp current scroll to valid range
        self.scroll_x = self.scroll_x.clamp(0.0, self.max_scroll_x);
        self.scroll_y = self.scroll_y.clamp(0.0, self.max_scroll_y);

        self.viewport_size
    }

    fn paint(&self, ctx: &mut PaintCtx, rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-011 Section 3.9: Apply clipping and paint scrollbars
        // SPEC Section 6: Widget must paint ONLY itself, NOT its children
        // Children are painted by traversal in app::paint_node()

        // NOTE: Clipping is a special case - we need to apply the clip region
        // but the child will be painted by traversal with its absolute rect
        // The child's layout already positioned it at (-scroll_x, -scroll_y) relative to us
        // So when paint_node() computes absolute coords, it will naturally be offset

        // Apply viewport clipping for the child
        ctx.scene.begin_clip(rect);

        // Child will be painted automatically by traversal
        // Its absolute position will be: rect.x + (-scroll_x), rect.y + (-scroll_y)
        // which gives the scrolling effect

        // End clipping (we'll need to handle this differently - TODO)
        ctx.scene.end_clip();

        // Paint scrollbars if enabled (outside clip, so we render them here)
        if self.show_scrollbars {
            self.paint_scrollbars(ctx, rect);
        }
    }

    fn handle_event(&mut self, ctx: &mut EventCtx, event: &Event, phase: EventPhase) -> bool {
        // RFC-HAL-011 Section 3.9: Handle scroll events

        // Only handle in Target phase
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Scroll { delta_x, delta_y } => {
                    // RFC-HAL-011: Modify scroll offsets and clamp to [0, max_scroll]
                    self.scroll_x = (self.scroll_x + delta_x).clamp(0.0, self.max_scroll_x);
                    self.scroll_y = (self.scroll_y + delta_y).clamp(0.0, self.max_scroll_y);
                    true
                }
                PointerEventKind::Down | PointerEventKind::Move | PointerEventKind::Up => {
                    // RFC-HAL-011: Scrollbar dragging (PointerDown → capture, Move → drag, Up → release)
                    // TODO(RFC-HAL-014 Advanced Input): Implement scrollbar hit-testing and drag interaction
                    false
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn id(&self) -> WidgetId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}

impl ScrollArea {
    fn paint_scrollbars(&self, ctx: &mut PaintCtx, rect: RectF) {
        // Simple scrollbar rendering
        let scrollbar_width = 8.0;
        let scrollbar_color = Color::from_hex(0x606060);

        // Vertical scrollbar
        if self.max_scroll_y > 0.0 {
            let scrollbar_height =
                (self.viewport_size.height / self.content_size.height) * self.viewport_size.height;
            let scrollbar_y = (self.scroll_y / self.max_scroll_y)
                * (self.viewport_size.height - scrollbar_height);

            let scrollbar_rect = RectF::new(
                rect.x + rect.width - scrollbar_width,
                rect.y + scrollbar_y,
                scrollbar_width,
                scrollbar_height,
            );

            ctx.scene
                .push_rounded_rect(scrollbar_rect, scrollbar_color, 4.0, 3);
        }

        // Horizontal scrollbar
        if self.max_scroll_x > 0.0 {
            let scrollbar_width_h =
                (self.viewport_size.width / self.content_size.width) * self.viewport_size.width;
            let scrollbar_x = (self.scroll_x / self.max_scroll_x)
                * (self.viewport_size.width - scrollbar_width_h);

            let scrollbar_rect = RectF::new(
                rect.x + scrollbar_x,
                rect.y + rect.height - scrollbar_width,
                scrollbar_width_h,
                scrollbar_width,
            );

            ctx.scene
                .push_rounded_rect(scrollbar_rect, scrollbar_color, 4.0, 3);
        }
    }
}
