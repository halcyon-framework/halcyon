//! Renderer Alpha Probe - Blending Comparison Test
//!
//! Compares primitive rect pipeline vs path rounded rect pipeline
//! to verify both produce identical visual output.
//!
//! Layout:
//! - Top-left: primitive rect, white @ alpha 0.20
//! - Top-right: primitive rect, mid-gray @ alpha 0.50
//! - Bottom-left: path rounded rect, same as top-left
//! - Bottom-right: path rounded rect, same as top-right
//!
//! Expected: Top row and bottom row should match visually.
//! If bottom row is darker -> path pipeline has premultiply mismatch.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{Event, EventPhase, FusedInputEvent};
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::paint::{Color, RoundedCorners};
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::Label;
use halcyon::utils::id::WidgetInternalId;

const RECT_SIZE: f32 = 150.0;
const PADDING: f32 = 40.0;
const GAP: f32 = 20.0;

fn main() {
    println!("=== Renderer Alpha Probe ===");
    println!("Comparing primitive rect vs path rounded rect blending");
    println!();
    println!("Top row: Primitive rect pipeline (rect.wgsl)");
    println!("Bottom row: Path rounded rect pipeline (path.wgsl)");
    println!();
    println!("Expected: Rows should match visually.");
    println!("If bottom row is darker -> double premultiply bug in path shader.");
    println!("============================");

    let app = App::new(AppConfig::new("Renderer Alpha Probe").with_size(500.0, 500.0));
    app.run(AlphaProbeScreen::new());
}

struct AlphaProbeScreen {
    placeholder: Label,
}

impl AlphaProbeScreen {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
        }
    }
}

impl Screen for AlphaProbeScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Mount the probe widget that does all the drawing
        cx.mount_child(Box::new(AlphaProbeWidget::new()));
        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }
}

struct AlphaProbeWidget {
    id: WidgetInternalId,
}

impl AlphaProbeWidget {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
        }
    }
}

impl WidgetDowncast for AlphaProbeWidget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for AlphaProbeWidget {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(500.0, 500.0))
    }

    fn paint(&self, cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // Dark background
        let bg_rect = RectF::new(0.0, 0.0, 500.0, 500.0);
        let bg_color = Color::from_srgb(0.1, 0.1, 0.1, 1.0);
        cx.scene.push_rect(bg_rect, bg_color, 0, cx.scene_key);

        // Test colors - STRAIGHT alpha (shader premultiplies)
        // White @ alpha 0.20
        let white_20 = Color::from_srgb(1.0, 1.0, 1.0, 0.20);
        // Mid-gray @ alpha 0.50
        let gray_50 = Color::from_srgb(0.5, 0.5, 0.5, 0.50);

        // Row 1: Primitive rects (rect.wgsl) - TOP
        let row1_y = PADDING;

        // Top-left: white @ 0.20 alpha
        let rect_tl = RectF::new(PADDING, row1_y, RECT_SIZE, RECT_SIZE);
        cx.scene.push_rect(rect_tl, white_20, 1, cx.scene_key);

        // Top-right: gray @ 0.50 alpha
        let rect_tr = RectF::new(PADDING + RECT_SIZE + GAP, row1_y, RECT_SIZE, RECT_SIZE);
        cx.scene.push_rect(rect_tr, gray_50, 1, cx.scene_key);

        // Row 2: Path rounded rects (path.wgsl) - BOTTOM
        let row2_y = PADDING + RECT_SIZE + GAP;
        let radius = 8.0; // Small radius to use path pipeline

        // Bottom-left: white @ 0.20 alpha (should match top-left)
        let rect_bl = RectF::new(PADDING, row2_y, RECT_SIZE, RECT_SIZE);
        cx.scene.push_rounded_rect(
            rect_bl,
            white_20,
            RoundedCorners::uniform(radius),
            1,
            cx.scene_key,
        );

        // Bottom-right: gray @ 0.50 alpha (should match top-right)
        let rect_br = RectF::new(PADDING + RECT_SIZE + GAP, row2_y, RECT_SIZE, RECT_SIZE);
        cx.scene.push_rounded_rect(
            rect_br,
            gray_50,
            RoundedCorners::uniform(radius),
            1,
            cx.scene_key,
        );

        // Labels (probe API per RFC-HAL-159)
        #[cfg(any(debug_assertions, feature = "widget-demo"))]
        {
            let label_y = row2_y + RECT_SIZE + 20.0;
            cx.scene.push_text_probe(
                (PADDING, label_y),
                "If bottom row is darker -> bug",
                14.0,
                Color::WHITE,
                2,
                cx.scene_key,
            );
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}
