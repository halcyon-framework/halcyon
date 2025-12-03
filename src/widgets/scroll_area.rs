// RFC-HAL-011: ScrollArea (Scrolling Container)

use crate::core::event::{Event, EventPhase, PointerEventKind};
use crate::core::layout::Constraints;
use crate::core::scene::Color;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetId;
use crate::utils::math::{RectF, Size};
use std::cell::Cell;

/// Scrolling container for large content
pub struct ScrollArea {
    id: WidgetId,
    pub content: NodeId,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub max_scroll_x: f32,
    pub max_scroll_y: f32,
    pub show_scrollbars: bool,
    // Configured viewport size (if set, enforces fixed viewport)
    configured_viewport: Option<Size>,
    // Actual viewport and content sizes after layout
    viewport_size: Size,
    content_size: Size,
    // Smooth scrolling: interpolated values for rendering (Cell for interior mutability in paint)
    smooth_scroll_x: Cell<f32>,
    smooth_scroll_y: Cell<f32>,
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
            configured_viewport: None,
            viewport_size: Size::zero(),
            content_size: Size::zero(),
            smooth_scroll_x: Cell::new(0.0),
            smooth_scroll_y: Cell::new(0.0),
        }
    }

    /// Set fixed viewport size (width, height)
    /// ScrollArea will always be this size, regardless of parent constraints
    pub fn with_viewport_size(mut self, width: f32, height: f32) -> Self {
        self.configured_viewport = Some(Size::new(width, height));
        self
    }

    pub fn with_scrollbars(mut self, show: bool) -> Self {
        self.show_scrollbars = show;
        self
    }
}

impl Widget for ScrollArea {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> Size {
        // RFC-HAL-011 Section 3.9:
        // 1. Determine viewport (configured or from constraints)
        // 2. Layout content with constrained width, infinite height
        // 3. Compute max_scroll = content_size - viewport_size
        // 4. Return viewport size (NOT content size)

        self.viewport_size = if let Some(config) = self.configured_viewport {
            Size::new(
                config.width.min(constraints.max_width),
                config.height.min(constraints.max_height),
            )
        } else {
            Size::new(constraints.max_width, constraints.max_height)
        };

        // Content gets infinite vertical space to determine its natural size
        // Width is constrained to viewport width so horizontal scrolling works correctly
        let content_constraints =
            Constraints::new(0.0, self.viewport_size.width, 0.0, f32::INFINITY);

        self.content_size = if let Some((mut content_widget, content_children, _rect)) =
            cx.tree.take_widget(self.content)
        {
            let size = content_widget.layout(cx, content_constraints, &content_children);

            // RFC-HAL-024: Content rect at (0,0) relative to ScrollArea
            // Scroll offsets applied by traversal, not layout
            let new_rect = RectF::new(0.0, 0.0, size.width, size.height);
            cx.tree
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

        // Initialize smooth scroll to match target (no easing on first frame)
        self.smooth_scroll_x.set(self.scroll_x);
        self.smooth_scroll_y.set(self.scroll_y);

        self.viewport_size
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // Smooth scrolling: ease toward target scroll position
        let k = 0.25; // smoothing factor
        let smooth_x = self.smooth_scroll_x.get();
        let smooth_y = self.smooth_scroll_y.get();
        self.smooth_scroll_x
            .set(smooth_x + (self.scroll_x - smooth_x) * k);
        self.smooth_scroll_y
            .set(smooth_y + (self.scroll_y - smooth_y) * k);

        // RFC-HAL-011 Section 3.9: ScrollArea paints nothing in main paint pass
        // SPEC Section 5: ScrollArea must NOT perform its own clipping
        // Clipping is applied by paint_node() via clip_bounds()
        // Children are painted by traversal in app::paint_node()
        // Scrollbars are painted in paint_overlay() to render on top of children
    }

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF) {
        // Paint scrollbars AFTER children so they render on top
        if self.show_scrollbars {
            self.paint_scrollbars(cx, rect);
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // RFC-HAL-011 Section 3.9: Handle scroll events
        // Handle scroll in Bubble phase (events bubble up from content)
        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Scroll { delta_x, delta_y } => {
                    // Handle in Target phase (ScrollArea is hit-testable target)
                    if phase != EventPhase::Target {
                        return false;
                    }

                    println!("SCROLL EVENT: dx={} dy={}", delta_x, delta_y);

                    // RFC-HAL-011: Modify scroll offsets and clamp to [0, max_scroll]
                    // Classic scroll: negate delta (wheel down = content up)
                    self.scroll_x = (self.scroll_x - delta_x).clamp(0.0, self.max_scroll_x);
                    self.scroll_y = (self.scroll_y - delta_y).clamp(0.0, self.max_scroll_y);

                    println!(
                        "SCROLL OFFSET: scroll_x={} scroll_y={} max_y={}",
                        self.scroll_x, self.scroll_y, self.max_scroll_y
                    );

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
        true
    }

    fn clip_bounds(&self) -> Option<RectF> {
        // Return viewport bounds relative to self (0, 0, width, height)
        // Paint traversal will convert to absolute and apply clipping
        Some(RectF::new(
            0.0,
            0.0,
            self.viewport_size.width,
            self.viewport_size.height,
        ))
    }

    /// RFC-R-020 Stage 6: Hardcoded 4.0px radius for validation
    fn clip_bounds_rounded(&self) -> Option<crate::core::scene::RoundedCorners> {
        Some(crate::core::scene::RoundedCorners::uniform(4.0))
    }

    fn scroll_offset(&self) -> Option<(f32, f32)> {
        // RFC-HAL-024: Traversal applies scroll offset when descending into content
        // Use smooth values for rendering
        Some((self.smooth_scroll_x.get(), self.smooth_scroll_y.get()))
    }

    fn wants_scroll(&self) -> bool {
        true
    }
}

impl ScrollArea {
    fn paint_scrollbars(&self, cx: &mut PaintContext, rect: RectF) {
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

            cx.scene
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

            cx.scene
                .push_rounded_rect(scrollbar_rect, scrollbar_color, 4.0, 3);
        }
    }
}
