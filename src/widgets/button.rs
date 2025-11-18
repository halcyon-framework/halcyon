// RFC-HAL-011: Button (Interactive Control)

use crate::core::event::{Event, EventPhase, PointerButton, PointerEventKind};
use crate::core::layout::Constraints;
use crate::core::scene::Color;
use crate::core::widget::{EventCtx, LayoutCtx, PaintCtx, Widget};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetId;
use crate::utils::math::{RectF, Size};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonState {
    Normal,
    Hovered,
    Pressed,
}

/// Interactive button widget with state machine
pub struct Button {
    id: WidgetId,
    pub child: NodeId,
    pub padding: f32,
    pub state: ButtonState,
    pub on_click: Option<Box<dyn FnMut()>>,
    // Internal state for hit-testing
    bounds: Size,
}

impl Button {
    pub fn new(child: NodeId) -> Self {
        Self {
            id: WidgetId::new(),
            child,
            padding: 8.0,
            state: ButtonState::Normal,
            on_click: None,
            bounds: Size::zero(),
        }
    }

    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    pub fn on_click<F>(mut self, callback: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_click = Some(Box::new(callback));
        self
    }
}

impl Widget for Button {
    fn layout(
        &mut self,
        ctx: &mut LayoutCtx,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> Size {
        // RFC-HAL-011 Section 3.6: Layout child with loose constraints, add padding

        let padding_2x = self.padding * 2.0;
        let child_constraints = Constraints::new(
            (constraints.min_width - padding_2x).max(0.0),
            (constraints.max_width - padding_2x).max(0.0),
            (constraints.min_height - padding_2x).max(0.0),
            (constraints.max_height - padding_2x).max(0.0),
        );

        let child_size = if let Some((mut child_widget, child_children, child_rect)) =
            ctx.tree.take_widget(self.child)
        {
            let size = child_widget.layout(ctx, child_constraints, &child_children);

            // Position child at padding offset
            let new_rect = RectF::new(self.padding, self.padding, size.width, size.height);
            ctx.tree.restore_widget(self.child, child_widget, new_rect);

            size
        } else {
            Size::zero()
        };

        let final_size = Size::new(
            child_size.width + padding_2x,
            child_size.height + padding_2x,
        );

        // Store bounds for hit-testing in event handler
        self.bounds = final_size;

        final_size
    }

    fn paint(&self, ctx: &mut PaintCtx, rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-011 Section 3.6: Draw background based on state, then child

        let bg_color = match self.state {
            ButtonState::Normal => ctx.theme.button.background,
            ButtonState::Hovered => ctx.theme.button.hover_background,
            ButtonState::Pressed => ctx.theme.button.active_background,
        };

        // Draw background with border radius from theme
        ctx.scene
            .push_rounded_rect(rect, bg_color, ctx.theme.button.border_radius, 2);

        // Paint child (tree traversal handles this)
        if let Some(child_node) = ctx.tree.node(self.child) {
            let child_rect = RectF::new(
                rect.x + self.padding,
                rect.y + self.padding,
                rect.width - self.padding * 2.0,
                rect.height - self.padding * 2.0,
            );
            child_node.widget.paint(ctx, child_rect, &[]);
        }
    }

    fn handle_event(&mut self, ctx: &mut EventCtx, event: &Event, phase: EventPhase) -> bool {
        // RFC-HAL-011 Section 3.6: Full state machine with pointer capture

        // Only handle events in Target phase
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down => {
                    // RFC-HAL-011: On PointerDown inside rect → Pressed + capture
                    tracing::info!("Button received PointerDown at {:?}", pe.global_pos);
                    self.state = ButtonState::Pressed;
                    if let Some(button) = pe.button {
                        ctx.capture_pointer(button);
                    }
                    true
                }
                PointerEventKind::Move => {
                    // Handle hover state when not pressed
                    if self.state != ButtonState::Pressed {
                        tracing::info!(
                            "BUTTON {:?}: received Move event, setting to Hovered (phase={:?})",
                            self.id.0,
                            phase
                        );
                        self.state = ButtonState::Hovered;
                        return false;
                    }

                    // During capture → update state based on position
                    let (local_x, local_y) = pe.local_pos;
                    let inside = local_x >= 0.0
                        && local_x <= self.bounds.width
                        && local_y >= 0.0
                        && local_y <= self.bounds.height;

                    tracing::debug!(
                        "Button bounds check: local=({:.1}, {:.1}), bounds={:.1}x{:.1}, inside={}",
                        local_x,
                        local_y,
                        self.bounds.width,
                        self.bounds.height,
                        inside
                    );

                    if inside {
                        self.state = ButtonState::Pressed;
                    } else {
                        self.state = ButtonState::Normal;
                    }

                    false
                }
                PointerEventKind::Up => {
                    // RFC-HAL-011: On PointerUp → release capture, fire on_click if still inside
                    tracing::info!("Button received PointerUp, state={:?}", self.state);
                    ctx.release_pointer();

                    if self.state == ButtonState::Pressed {
                        tracing::info!("Firing button callback");
                        // Fire callback
                        if let Some(callback) = &mut self.on_click {
                            callback();
                        }
                    }

                    self.state = ButtonState::Normal;
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn id(&self) -> WidgetId {
        self.id
    }
}
