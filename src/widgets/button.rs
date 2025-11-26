// RFC-HAL-011: Button (Interactive Control)

use crate::core::event::{Event, EventPhase, PointerEventKind};
use crate::core::layout::{
    Borders, Constraints, Margins, Padding, compute_box_model, shrink_constraints,
};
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
///
/// RFC-HAL-044: Callbacks must be Send to allow the widget tree to be owned by the UI thread.
pub struct Button {
    id: WidgetId,
    pub child: NodeId,
    pub padding: Padding,
    pub state: ButtonState,
    pub on_click: Option<Box<dyn FnMut() + Send>>,
    // Internal state for hit-testing
    bounds: Size,
}

impl Button {
    pub fn new(child: NodeId) -> Self {
        Self {
            id: WidgetId::new(),
            child,
            padding: Padding::all(8.0),
            state: ButtonState::Normal,
            on_click: None,
            bounds: Size::zero(),
        }
    }

    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = Padding::all(padding);
        self
    }

    /// Set a callback to be called when the button is clicked.
    ///
    /// RFC-HAL-044: The callback must be Send to allow the widget tree to be
    /// owned by the UI thread.
    pub fn on_click<F>(mut self, callback: F) -> Self
    where
        F: FnMut() + Send + 'static,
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
        // RFC-HAL-010: Use canonical box model
        let child_constraints =
            shrink_constraints(constraints, Margins::zero(), Borders::none(), self.padding);

        let child_size = if let Some((mut child_widget, child_children, _)) =
            ctx.tree.take_widget(self.child)
        {
            let size = child_widget.layout(ctx, child_constraints, &child_children);

            // Disable child Label painting - Button handles text rendering with centering
            child_widget.set_paint_disabled(true);

            // RFC-HAL-010: Compute box model and position child
            let box_model = compute_box_model(size, Margins::zero(), Borders::none(), self.padding);
            let new_rect = RectF::new(
                box_model.content_offset.0,
                box_model.content_offset.1,
                size.width,
                size.height,
            );
            ctx.tree.restore_widget(self.child, child_widget, new_rect);

            size
        } else {
            Size::zero()
        };

        // RFC-HAL-010: Final size from box model
        let box_model =
            compute_box_model(child_size, Margins::zero(), Borders::none(), self.padding);
        self.bounds = box_model.size;
        box_model.size
    }

    fn paint(&self, ctx: &mut PaintCtx, rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-011 Section 3.6: Draw background based on state

        let bg_color = match self.state {
            ButtonState::Normal => ctx.theme.button.background,
            ButtonState::Hovered => ctx.theme.button.hover_background,
            ButtonState::Pressed => ctx.theme.button.active_background,
        };

        // Draw background with border radius from theme
        // rect is already absolute coordinates from paint_node()
        ctx.scene
            .push_rounded_rect(rect, bg_color, ctx.theme.button.border_radius, 2);

        // Paint text with proper vertical centering
        // Get text info from child Label if available
        if let Some(node) = ctx.tree.node(self.child) {
            if let Some((text, font_size, color)) = node.widget.text_info() {
                // Measure text to compute centered position
                let metrics = ctx.text_engine.metrics(text, font_size);
                let text_height = metrics.line_height;

                // Compute vertical centering offset
                let vertical_offset = (rect.height - text_height) * 0.5;
                let label_y = rect.y + vertical_offset;

                // Horizontal centering
                let (text_width, _) = ctx.text_engine.measure(text, font_size);
                let horizontal_offset = (rect.width - text_width) * 0.5;
                let label_x = rect.x + horizontal_offset;

                // Draw text at centered position using top-left origin
                let run = ctx.text_engine.shape(text, font_size);
                ctx.text_engine
                    .draw(&run, label_x, label_y, color, ctx.scene);
            }
        }
        // Note: Child Label traversal paint will be skipped since we painted it here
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
