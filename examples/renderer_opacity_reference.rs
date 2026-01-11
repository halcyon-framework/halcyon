//! Renderer Opacity Reference Demo
//!
//! Canonical reference for opacity/alpha correctness across all primitives.
//! Verifies that alpha is handled consistently through the entire pipeline.
//!
//! ## Color Space Invariants (must hold)
//!
//! 1. All CPU-side colors are LINEAR
//! 2. Alpha is always LINEAR (never gamma-corrected)
//! 3. Shaders receive straight alpha
//! 4. Shaders premultiply exactly once
//! 5. Swapchain is sRGB and performs final conversion
//!
//! ## Visual Invariant
//!
//! For the same color + alpha:
//! - Rect == RoundedRect == Path == Text overlay
//! - Order of drawing must not change perceived opacity
//! - Background must influence result identically across primitives
//!
//! ## Mathematical Invariant
//!
//! For background B and foreground F with alpha a:
//! Result = F * a + B * (1 - a)
//! No darkening, no lightening, no double premultiply.
//!
//! ## Usage
//!
//! Run with: cargo run --release --example renderer_opacity_reference

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{Event, EventPhase, FusedInputEvent};
use halcyon::core::layout::{Alignment, Constraints, LayoutResult};
use halcyon::core::math::{Point, RectF, Size};
use halcyon::core::scene::Color;
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::{FixedSpacer, Flex, FlexParams, FlexSpacer, Label};
use halcyon::renderer::path::Path;
use halcyon::utils::id::WidgetInternalId;

// Layout constants
const CELL_SIZE: f32 = 80.0;
const CELL_GAP: f32 = 10.0;
const ROW_LABEL_WIDTH: f32 = 100.0;
const COL_HEADER_HEIGHT: f32 = 30.0;
const PADDING: f32 = 20.0;

// Alpha levels to test
const ALPHA_LEVELS: [f32; 5] = [1.0, 0.75, 0.5, 0.25, 0.1];

// Row names
const ROW_NAMES: [&str; 4] = ["Rect", "RoundedRect", "Path", "Text"];

fn main() {
    println!("=== Renderer Opacity Reference Demo ===");
    println!();
    println!("Color Space Invariants:");
    println!("  1. All CPU colors are LINEAR");
    println!("  2. Alpha is always LINEAR (never gamma-corrected)");
    println!("  3. Shaders receive straight alpha");
    println!("  4. Shaders premultiply exactly once");
    println!("  5. Swapchain is sRGB for final conversion");
    println!();
    println!("Visual Invariant:");
    println!("  Rect == RoundedRect == Path == Text");
    println!("  All rows should appear identical at each alpha level");
    println!();
    println!("Mathematical Invariant:");
    println!("  Result = F * a + B * (1 - a)");
    println!("  No darkening, no lightening, no double premultiply");
    println!();
    println!("=========================================");

    let window_width = PADDING * 2.0 + ROW_LABEL_WIDTH + (CELL_SIZE + CELL_GAP) * 5.0;
    let window_height = PADDING * 2.0 + COL_HEADER_HEIGHT + (CELL_SIZE + CELL_GAP) * 4.0 + 60.0;

    let app = App::new(
        AppConfig::new("Renderer Opacity Reference").with_size(window_width, window_height),
    );
    app.run(OpacityReferenceScreen::new());
}

struct OpacityReferenceScreen {
    placeholder: Label,
}

impl OpacityReferenceScreen {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
        }
    }
}

impl Screen for OpacityReferenceScreen {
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

        // Column headers row
        let header_row =
            cx.tree
                .add_child(root, Box::new(Flex::row().with_spacing(CELL_GAP)), None, 1);
        // Left padding + row label width spacer
        cx.tree.add_child(
            header_row,
            Box::new(FixedSpacer::horizontal(PADDING + ROW_LABEL_WIDTH)),
            None,
            0,
        );
        // Alpha column headers
        for (i, &alpha) in ALPHA_LEVELS.iter().enumerate() {
            let header_text = format!("a={:.2}", alpha);
            let label = Label::new(header_text)
                .with_size(12.0)
                .with_color(Color::WHITE);
            let label_node = cx
                .tree
                .add_child(header_row, Box::new(label), None, (i + 1) as i16);
            // Fixed width for each column
            cx.tree.set_flex(label_node, FlexParams::fixed(CELL_SIZE));
        }

        // Header height spacer
        cx.tree.add_child(
            root,
            Box::new(FixedSpacer::vertical(COL_HEADER_HEIGHT - 12.0)),
            None,
            2,
        );

        // Test grid with row labels
        let grid_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(0.0)), None, 3);
        // Left padding
        cx.tree.add_child(
            grid_row,
            Box::new(FixedSpacer::horizontal(PADDING)),
            None,
            0,
        );
        // Row labels column
        let row_labels = cx.tree.add_child(
            grid_row,
            Box::new(Flex::column().with_spacing(CELL_GAP)),
            None,
            1,
        );
        for (i, &name) in ROW_NAMES.iter().enumerate() {
            // Vertical centering within cell height
            let label_row = cx.tree.add_child(
                row_labels,
                Box::new(Flex::row().with_spacing(0.0)),
                None,
                i as i16,
            );
            cx.tree.set_flex(label_row, FlexParams::fixed(CELL_SIZE));
            let label = Label::new(name).with_size(12.0).with_color(Color::WHITE);
            cx.tree.add_child(label_row, Box::new(label), None, 0);
        }
        // Fixed width for row label column
        cx.tree
            .set_flex(row_labels, FlexParams::fixed(ROW_LABEL_WIDTH));

        // Test grid widget (renders the actual test cells)
        cx.tree
            .add_child(grid_row, Box::new(OpacityTestGrid::new()), None, 2);

        // Flexible spacer
        let spacer = cx
            .tree
            .add_child(root, Box::new(FlexSpacer::new()), None, 4);
        cx.tree.set_flex(spacer, FlexParams::flexible(1.0));

        // Footer with instructions
        let footer_col =
            cx.tree
                .add_child(root, Box::new(Flex::column().with_spacing(4.0)), None, 5);
        let footer_row1 =
            cx.tree
                .add_child(footer_col, Box::new(Flex::row().with_spacing(0.0)), None, 0);
        cx.tree.add_child(
            footer_row1,
            Box::new(FixedSpacer::horizontal(PADDING)),
            None,
            0,
        );
        cx.tree.add_child(
            footer_row1,
            Box::new(
                Label::new("All rows should appear identical at each alpha level.")
                    .with_size(12.0)
                    .with_color(Color::WHITE),
            ),
            None,
            1,
        );

        let footer_row2 =
            cx.tree
                .add_child(footer_col, Box::new(Flex::row().with_spacing(0.0)), None, 1);
        cx.tree.add_child(
            footer_row2,
            Box::new(FixedSpacer::horizontal(PADDING)),
            None,
            0,
        );
        cx.tree.add_child(
            footer_row2,
            Box::new(
                Label::new("Mismatch = alpha handling bug in that pipeline.")
                    .with_size(12.0)
                    .with_color(Color::from_srgb(0.8, 0.8, 0.8, 1.0)),
            ),
            None,
            1,
        );

        // Bottom padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(PADDING)), None, 6);

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }
}

/// Test grid widget - renders only the test cells (colored shapes + text for Row D)
/// UI elements (headers, row labels, footer) are handled by proper Label widgets.
///
/// Note: Row D text ("ABC") uses scene.push_text because it IS the test - we're testing
/// text pipeline opacity parity with other primitives. The in-cell alpha labels also
/// use scene text because they demonstrate alpha blending at the primitive level.
struct OpacityTestGrid {
    id: WidgetInternalId,
}

impl OpacityTestGrid {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
        }
    }

    /// Draw a single test cell at the given row/column with the specified alpha
    fn draw_cell(&self, cx: &mut PaintContext, rect: &RectF, row: usize, col: usize, alpha: f32) {
        let x = rect.x + col as f32 * (CELL_SIZE + CELL_GAP);
        let y = rect.y + row as f32 * (CELL_SIZE + CELL_GAP);

        // Foreground color: bright red in sRGB, with given alpha
        let fg_color = Color::from_srgb(1.0, 0.2, 0.2, alpha);
        let cell_rect = RectF::new(x, y, CELL_SIZE, CELL_SIZE);

        match row {
            0 => {
                // Row A: Rect (primitive pipeline)
                cx.scene.push_rect(cell_rect, fg_color, 2);
            }
            1 => {
                // Row B: RoundedRect (path pipeline with radius)
                cx.scene.push_rounded_rect(cell_rect, fg_color, 8.0, 2);
            }
            2 => {
                // Row C: Path (explicit filled path)
                let path = Path::rounded_rect(x, y, CELL_SIZE, CELL_SIZE, 0.0);
                cx.scene.push_path(path, fg_color, 2);
            }
            3 => {
                // Row D: Text glyphs - THIS IS THE TEST, not UI text
                // Testing that text pipeline has same opacity behavior as other pipelines
                let text_y = y + CELL_SIZE / 2.0 - 16.0;
                let text_x = x + 8.0;
                cx.scene.push_text(
                    Point::new(text_x, text_y),
                    "ABC".to_string(),
                    32.0,
                    fg_color,
                    2,
                );
            }
            _ => {}
        }

        // In-cell alpha label - demonstrates alpha blending at primitive level
        // This is test annotation, not UI chrome
        let label = format!("a={:.2}", alpha);
        let label_color = Color::from_srgb(1.0, 1.0, 1.0, alpha);
        cx.scene.push_text(
            Point::new(x + 4.0, y + CELL_SIZE - 14.0),
            label,
            11.0,
            label_color,
            3,
        );
    }
}

impl WidgetDowncast for OpacityTestGrid {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for OpacityTestGrid {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Fixed size: 5 columns × 4 rows of cells
        let width = (CELL_SIZE + CELL_GAP) * 5.0 - CELL_GAP;
        let height = (CELL_SIZE + CELL_GAP) * 4.0 - CELL_GAP;
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Background: mid-gray reference for opacity blending
        let bg_color = Color::from_srgb(0.5, 0.5, 0.5, 1.0);
        cx.scene.push_rect(rect, bg_color, 0);

        // Draw all test cells
        for row in 0..4 {
            for (col, &alpha) in ALPHA_LEVELS.iter().enumerate() {
                self.draw_cell(cx, &rect, row, col, alpha);
            }
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}
