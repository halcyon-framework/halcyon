//! Resize Rock Demo — fixed geometry isolation test.
//!
//! Renders only solid rectangles at fixed logical coordinates.
//! No text. No font engine. No ListView. No ScrollArea. No flex. No virtualization.
//!
//! If breathing persists here → renderer / swapchain / macOS compositing.
//! If breathing disappears → ListView stack (layout + geometry recomputation).
//!
//! Run with: cargo run --example resize_rock_demo

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::paint::Color;
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::Label;
use halcyon::utils::id::WidgetInternalId;

fn main() {
    tracing_subscriber::fmt::init();

    let app = App::new(AppConfig::new("Resize Rock Demo").with_size(800.0, 600.0));
    app.run(RockScreen::new());
}

struct RockScreen {
    placeholder: Label,
}

impl RockScreen {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
        }
    }
}

impl Screen for RockScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        cx.mount_child(Box::new(RockWidget::new()));
        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }
}

struct RockWidget {
    id: WidgetInternalId,
}

impl RockWidget {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
        }
    }
}

impl WidgetDowncast for RockWidget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for RockWidget {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Fill available space; paint uses only fixed coordinates
        LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
    }

    fn paint(&self, cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // Dark background (oversized to cover any window size)
        let bg = Color::from_srgb(0.12, 0.12, 0.14, 1.0);
        cx.scene
            .push_rect(RectF::new(0.0, 0.0, 4000.0, 4000.0), bg, 0, None);

        // Fixed 200x200 solid blue rectangle at (50, 50)
        let blue = Color::from_srgb(0.2, 0.4, 0.8, 1.0);
        cx.scene
            .push_rect(RectF::new(50.0, 50.0, 200.0, 200.0), blue, 1, None);

        // 1px vertical line at x=300, from y=20 to y=380
        let white = Color::from_srgb(1.0, 1.0, 1.0, 1.0);
        cx.scene
            .push_rect(RectF::new(300.0, 20.0, 1.0, 360.0), white, 2, None);

        // 1px horizontal line at y=300, from x=20 to x=380
        cx.scene
            .push_rect(RectF::new(20.0, 300.0, 360.0, 1.0), white, 2, None);
    }

    fn handle_event(
        &mut self,
        _cx: &mut EventContext,
        _event: &halcyon::core::event::Event,
        _phase: halcyon::core::event::EventPhase,
    ) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}
