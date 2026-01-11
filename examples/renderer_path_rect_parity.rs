//! Renderer Path/Rect Parity Test
//!
//! This test compares identical square geometry rendered via rect vs path pipelines.
//!
//! Controls:
//! - Space: Cycle through display modes (Both | Primitive Only | Path Only | Blink Diff)
//!
//! Expected: In "Blink Diff" mode, NO flicker should occur (both pipelines identical).
//! Flicker = bug in path pipeline (blending, clipping, or coordinate mismatch).

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{Event, EventPhase, FusedInputEvent, KeyCode};
use halcyon::core::layout::{Alignment, Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::scene::Color;
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::{FixedSpacer, Flex, FlexParams, FlexSpacer, Label};
use halcyon::utils::id::WidgetInternalId;
use std::cell::Cell;
use std::rc::Rc;

const RECT_SIZE: f32 = 100.0;
const PADDING: f32 = 30.0;
const GAP: f32 = 15.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum DisplayMode {
    Both,
    PrimitiveOnly,
    PathOnly,
    BlinkDiff,
}

impl DisplayMode {
    fn next(self) -> Self {
        match self {
            DisplayMode::Both => DisplayMode::PrimitiveOnly,
            DisplayMode::PrimitiveOnly => DisplayMode::PathOnly,
            DisplayMode::PathOnly => DisplayMode::BlinkDiff,
            DisplayMode::BlinkDiff => DisplayMode::Both,
        }
    }

    fn name(self) -> &'static str {
        match self {
            DisplayMode::Both => "Both (side-by-side)",
            DisplayMode::PrimitiveOnly => "Primitive Only",
            DisplayMode::PathOnly => "Path Only",
            DisplayMode::BlinkDiff => "Blink Diff (flicker=bug)",
        }
    }
}

fn main() {
    println!("=== Renderer Path/Rect Parity Test ===");
    println!();
    println!("Controls:");
    println!("  Space: Cycle display mode");
    println!();
    println!("In 'Blink Diff' mode, NO flicker should occur.");
    println!("Flicker indicates mismatch between pipelines.");
    println!("======================================");

    let app = App::new(AppConfig::new("Path/Rect Parity").with_size(800.0, 600.0));
    app.run(ParityScreen::new());
}

struct ParityScreen {
    placeholder: Label,
    mode: Rc<Cell<DisplayMode>>,
    frame_counter: Rc<Cell<u64>>,
}

impl ParityScreen {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
            mode: Rc::new(Cell::new(DisplayMode::Both)),
            frame_counter: Rc::new(Cell::new(0)),
        }
    }
}

impl Screen for ParityScreen {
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

        // Test grid area (renders the actual test primitives)
        let grid_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(0.0)), None, 1);
        cx.tree.add_child(
            grid_row,
            Box::new(FixedSpacer::horizontal(PADDING)),
            None,
            0,
        );
        cx.tree.add_child(
            grid_row,
            Box::new(ParityTestGrid::new(
                self.mode.clone(),
                self.frame_counter.clone(),
            )),
            None,
            1,
        );

        // Flexible spacer to push status to bottom
        let spacer = cx
            .tree
            .add_child(root, Box::new(FlexSpacer::new()), None, 2);
        cx.tree.set_flex(spacer, FlexParams::flexible(1.0));

        // Status line (dynamic - shows mode and frame)
        let status_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(0.0)), None, 3);
        cx.tree.add_child(
            status_row,
            Box::new(FixedSpacer::horizontal(PADDING)),
            None,
            0,
        );
        cx.tree.add_child(
            status_row,
            Box::new(StatusLabel::new(
                self.mode.clone(),
                self.frame_counter.clone(),
            )),
            None,
            1,
        );

        // Instructions line (static)
        let instr_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(0.0)), None, 4);
        cx.tree.add_child(
            instr_row,
            Box::new(FixedSpacer::horizontal(PADDING)),
            None,
            0,
        );
        cx.tree.add_child(
            instr_row,
            Box::new(
                Label::new("Space=cycle mode")
                    .with_size(12.0)
                    .with_color(Color::from_srgb(0.6, 0.6, 0.6, 1.0)),
            ),
            None,
            1,
        );

        // Bottom padding
        cx.tree.add_child(
            root,
            Box::new(FixedSpacer::vertical(PADDING / 2.0)),
            None,
            5,
        );

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            if *key_code == KeyCode::Space {
                let current = self.mode.get();
                let next = current.next();
                self.mode.set(next);
                println!("Mode: {}", next.name());
                return true;
            }
        }
        false
    }
}

/// Test grid widget - renders only the test primitives (rect vs path comparisons)
/// UI elements (status, instructions) are handled by proper widgets in the tree.
struct ParityTestGrid {
    id: WidgetInternalId,
    mode: Rc<Cell<DisplayMode>>,
    frame_counter: Rc<Cell<u64>>,
}

impl ParityTestGrid {
    fn new(mode: Rc<Cell<DisplayMode>>, frame_counter: Rc<Cell<u64>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            mode,
            frame_counter,
        }
    }

    fn draw_test_pair(
        &self,
        cx: &mut PaintContext,
        rect: &RectF,
        x_offset: f32,
        y_offset: f32,
        color: Color,
        label: &str,
        show_primitive: bool,
        show_path: bool,
    ) {
        let x = rect.x + x_offset;
        let y = rect.y + y_offset;

        // Column 1: Primitive rect (or empty)
        if show_primitive {
            let r = RectF::new(x, y, RECT_SIZE, RECT_SIZE);
            cx.scene.push_rect(r, color, 1);
        }

        // Column 2: Path rect as square (radius=0 for parity test)
        if show_path {
            let path_x = if show_primitive {
                x + RECT_SIZE + GAP
            } else {
                x
            };
            let r = RectF::new(path_x, y, RECT_SIZE, RECT_SIZE);
            cx.scene.push_rounded_rect(r, color, 0.0, 1);
        }

        // Label below test pair - rendered via text_engine (widget owns this space)
        let run = cx.text_engine.shape(label, 12.0);
        cx.text_engine
            .draw(&run, x, y + RECT_SIZE + 5.0, Color::WHITE, cx.scene);
    }
}

impl WidgetDowncast for ParityTestGrid {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ParityTestGrid {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Size for test grid area
        let width = (RECT_SIZE + GAP) * 6.0 + 80.0;
        let height = RECT_SIZE * 2.0 + 60.0;
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Increment frame counter
        let frame = self.frame_counter.get();
        self.frame_counter.set(frame + 1);

        let mode = self.mode.get();

        // Determine what to show based on mode
        let (show_primitive, show_path) = match mode {
            DisplayMode::Both => (true, true),
            DisplayMode::PrimitiveOnly => (true, false),
            DisplayMode::PathOnly => (false, true),
            DisplayMode::BlinkDiff => {
                if frame % 2 == 0 {
                    (true, false)
                } else {
                    (false, true)
                }
            }
        };

        // Dark background for test area
        cx.scene
            .push_rect(rect, Color::from_srgb(0.1, 0.1, 0.1, 1.0), 0);

        // Test colors - STRAIGHT alpha (shader premultiplies)
        let white_20 = Color::from_srgb(1.0, 1.0, 1.0, 0.20);
        let white_50 = Color::from_srgb(1.0, 1.0, 1.0, 0.50);
        let white_100 = Color::WHITE;
        let red_50 = Color::from_srgb(1.0, 0.0, 0.0, 0.50);

        // Row 1: Three test pairs
        self.draw_test_pair(
            cx,
            &rect,
            0.0,
            0.0,
            white_20,
            "alpha=0.20",
            show_primitive,
            show_path,
        );
        self.draw_test_pair(
            cx,
            &rect,
            (RECT_SIZE + GAP) * 2.0 + 40.0,
            0.0,
            white_50,
            "alpha=0.50",
            show_primitive,
            show_path,
        );
        self.draw_test_pair(
            cx,
            &rect,
            (RECT_SIZE + GAP) * 4.0 + 80.0,
            0.0,
            white_100,
            "alpha=1.0",
            show_primitive,
            show_path,
        );

        // Row 2: Red at 0.50 alpha
        self.draw_test_pair(
            cx,
            &rect,
            0.0,
            RECT_SIZE + 40.0,
            red_50,
            "red alpha=0.50",
            show_primitive,
            show_path,
        );
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}

/// Dynamic status label widget - displays current mode and frame count
/// Uses text_engine.draw() which is compliant since this widget owns its layout space.
struct StatusLabel {
    id: WidgetInternalId,
    mode: Rc<Cell<DisplayMode>>,
    frame_counter: Rc<Cell<u64>>,
}

impl StatusLabel {
    fn new(mode: Rc<Cell<DisplayMode>>, frame_counter: Rc<Cell<u64>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            mode,
            frame_counter,
        }
    }
}

impl WidgetDowncast for StatusLabel {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for StatusLabel {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Measure approximate text width for layout
        let sample_text = "Mode: Blink Diff (flicker=bug) | Frame: 99999";
        let (width, _) = cx.text_engine.measure(sample_text, 14.0);
        let metrics = cx.text_engine.metrics(sample_text, 14.0);
        LayoutResult::fit(Size::new(width, metrics.line_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let mode = self.mode.get();
        let frame = self.frame_counter.get();
        let text = format!("Mode: {} | Frame: {}", mode.name(), frame);
        let run = cx.text_engine.shape(&text, 14.0);
        cx.text_engine
            .draw(&run, rect.x, rect.y, Color::WHITE, cx.scene);
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}
