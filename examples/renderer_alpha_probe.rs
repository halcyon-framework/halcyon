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
use halcyon::core::layout::{Alignment, Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::scene::Color;
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::{FixedSpacer, Flex, FlexParams, FlexSpacer, Label};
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
        // RFC-HAL-159: Build proper widget tree with Labels for UI text
        let root = cx.mount_child(Box::new(
            Flex::column()
                .with_spacing(0.0)
                .with_align_items(Alignment::Stretch),
        ));

        // Top padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(PADDING)), None, 0);

        // Test grid row
        let grid_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(0.0)), None, 1);
        cx.tree.add_child(
            grid_row,
            Box::new(FixedSpacer::horizontal(PADDING)),
            None,
            0,
        );
        cx.tree
            .add_child(grid_row, Box::new(AlphaProbeGrid::new()), None, 1);

        // Flexible spacer
        let spacer = cx
            .tree
            .add_child(root, Box::new(FlexSpacer::new()), None, 2);
        cx.tree.set_flex(spacer, FlexParams::flexible(1.0));

        // Instruction label
        let label_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(0.0)), None, 3);
        cx.tree.add_child(
            label_row,
            Box::new(FixedSpacer::horizontal(PADDING)),
            None,
            0,
        );
        cx.tree.add_child(
            label_row,
            Box::new(
                Label::new("If bottom row is darker -> bug")
                    .with_size(14.0)
                    .with_color(Color::WHITE),
            ),
            None,
            1,
        );

        // Bottom padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(PADDING)), None, 4);

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }
}

/// Test grid widget - renders only the test primitives (rect vs rounded rect)
/// The instruction label is handled by proper Label widget in the tree.
struct AlphaProbeGrid {
    id: WidgetInternalId,
}

impl AlphaProbeGrid {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
        }
    }
}

impl WidgetDowncast for AlphaProbeGrid {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for AlphaProbeGrid {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Size for the 2x2 test grid
        let width = RECT_SIZE * 2.0 + GAP;
        let height = RECT_SIZE * 2.0 + GAP;
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Dark background for test area
        let bg_color = Color::from_srgb(0.1, 0.1, 0.1, 1.0);
        cx.scene.push_rect(rect, bg_color, 0);

        // Test colors - STRAIGHT alpha (shader premultiplies)
        let white_20 = Color::from_srgb(1.0, 1.0, 1.0, 0.20);
        let gray_50 = Color::from_srgb(0.5, 0.5, 0.5, 0.50);

        // Row 1: Primitive rects (rect.wgsl) - TOP
        let row1_y = rect.y;

        // Top-left: white @ 0.20 alpha
        let rect_tl = RectF::new(rect.x, row1_y, RECT_SIZE, RECT_SIZE);
        cx.scene.push_rect(rect_tl, white_20, 1);

        // Top-right: gray @ 0.50 alpha
        let rect_tr = RectF::new(rect.x + RECT_SIZE + GAP, row1_y, RECT_SIZE, RECT_SIZE);
        cx.scene.push_rect(rect_tr, gray_50, 1);

        // Row 2: Path rounded rects (path.wgsl) - BOTTOM
        let row2_y = rect.y + RECT_SIZE + GAP;
        let radius = 8.0;

        // Bottom-left: white @ 0.20 alpha (should match top-left)
        let rect_bl = RectF::new(rect.x, row2_y, RECT_SIZE, RECT_SIZE);
        cx.scene.push_rounded_rect(rect_bl, white_20, radius, 1);

        // Bottom-right: gray @ 0.50 alpha (should match top-right)
        let rect_br = RectF::new(rect.x + RECT_SIZE + GAP, row2_y, RECT_SIZE, RECT_SIZE);
        cx.scene.push_rounded_rect(rect_br, gray_50, radius, 1);
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}
