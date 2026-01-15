//! RFC-HAL-081 Phase 1 Finalization: Compositor Core Surfaces
//!
//! This example demonstrates the Phase 1 compositor with correct architecture:
//! - Two surfaces stacked with different z-order
//! - Widget stores surface properties from creation (NOT iterating during paint)
//! - Compositor snapshot flows to renderer via SceneFrame (one-way data flow)
//! - No input routing, capture, or focus logic in compositor
//!
//! # RFC-HAL-081A Phase 1 Finalization Compliance
//!
//! Architectural correctness:
//! - Widget creates surfaces at construction, stores IDs and properties
//! - Widget pushes scene content using stored properties (NOT by iterating)
//! - Compositor exposes SurfaceStackSnapshot for renderer consumption
//! - One-way data flow: Compositor → SceneFrame → DrawPlanBuilder → Renderer
//!
//! Compositor responsibilities (INV-COMP-P*):
//! - DOES order surfaces by z-index (INV-COMP-P01)
//! - DOES track surface lifetime (INV-COMP-P05)
//! - DOES expose bounds/transforms via snapshot (INV-COMP-P07)
//! - DOES hand off to renderer boundary (INV-COMP-P04)
//!
//! Compositor prohibitions (INV-COMP-N*):
//! - DOES NOT perform hit-testing (INV-COMP-N11)
//! - DOES NOT route input (INV-COMP-N12)
//! - DOES NOT own widgets (INV-COMP-N04)
//!
//! # Visual Result
//!
//! Two overlapping rectangles:
//! - Base surface (z=0): Blue rectangle at (50, 50)
//! - Debug surface (z=10): Red rectangle at (150, 150)
//!
//! Red should appear on top of blue where they overlap.

use halcyon::compositor::{Compositor, SurfaceId};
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
    println!("=== RFC-HAL-081 Phase 1: Compositor Core Surfaces Demo ===");
    println!();
    println!("This demo shows compositor surface ordering.");
    println!();
    println!("Expected result:");
    println!("  - Blue rectangle (base surface, z=0) at top-left");
    println!("  - Red rectangle (debug surface, z=10) overlapping, on top");
    println!();
    println!("Compositor responsibilities (INV-COMP-P*):");
    println!("  - Surface z-ordering");
    println!("  - Surface bounds tracking");
    println!("  - Expose descriptors for rendering");
    println!();
    println!("Compositor prohibitions (INV-COMP-N*):");
    println!("  - No hit-testing");
    println!("  - No input routing");
    println!("  - No widget ownership");
    println!("================================================");

    let app = App::new(AppConfig::new("Compositor Phase 1 Demo").with_size(600.0, 500.0));
    app.run(CompositorDemoScreen::new());
}

struct CompositorDemoScreen {
    placeholder: Label,
}

impl CompositorDemoScreen {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
        }
    }
}

impl Screen for CompositorDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        cx.mount_child(Box::new(CompositorDemoWidget::new()));
        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }
}

/// RFC-HAL-081A Phase 1 Finalization: Widget stores surface info from creation.
///
/// Architectural correctness:
/// - Widget creates surfaces at construction (stores IDs and properties)
/// - Widget pushes scene content using stored properties (NOT by iterating)
/// - Compositor snapshot goes to renderer (NOT used during paint)
struct CompositorDemoWidget {
    id: WidgetInternalId,
    compositor: Compositor,
    // Surface properties stored from creation (widget does NOT iterate during paint)
    base_surface_id: SurfaceId,
    base_surface_bounds: RectF,
    base_surface_z: i32,
    debug_surface_id: SurfaceId,
    debug_surface_bounds: RectF,
    debug_surface_z: i32,
}

impl CompositorDemoWidget {
    fn new() -> Self {
        let viewport = RectF::new(0.0, 0.0, 600.0, 500.0);
        let mut compositor = Compositor::new(viewport);

        // Create two surfaces with different z-indices
        // This demonstrates INV-COMP-P01 (ordering) and INV-COMP-P05 (lifetime tracking)

        // Base surface: blue rectangle area (lower z-index)
        let base_bounds = RectF::new(50.0, 50.0, 200.0, 200.0);
        let base_z = 0;
        let base_surface = compositor.create_surface(base_z, base_bounds);
        compositor.set_surface_scene_key(base_surface, 1); // Scene key for base content

        // Debug surface: red rectangle area (higher z-index, should be on top)
        let debug_bounds = RectF::new(150.0, 150.0, 200.0, 200.0);
        let debug_z = 10;
        let debug_surface = compositor.create_surface(debug_z, debug_bounds);
        compositor.set_surface_scene_key(debug_surface, 2); // Scene key for debug content

        println!();
        println!("Compositor initialized:");
        println!("  - Base surface (z=0): {:?}", base_surface);
        println!("  - Debug surface (z=10): {:?}", debug_surface);
        println!("  - Surface count: {}", compositor.surface_count());

        // Demonstrate snapshot API (INV-COMP-P03) - at construction, not paint
        let snapshot = compositor.snapshot();
        println!();
        println!("Surface stack snapshot (ordered by z-index):");
        for (i, surface) in snapshot.iter().enumerate() {
            println!(
                "  [{}] id={:?}, z={}, bounds={:?}",
                i,
                surface.id.raw(),
                surface.z_index,
                surface.bounds
            );
        }

        Self {
            id: WidgetInternalId::new(),
            compositor,
            // Store surface properties - widget uses these during paint, NOT snapshot iteration
            base_surface_id: base_surface,
            base_surface_bounds: base_bounds,
            base_surface_z: base_z,
            debug_surface_id: debug_surface,
            debug_surface_bounds: debug_bounds,
            debug_surface_z: debug_z,
        }
    }
}

impl WidgetDowncast for CompositorDemoWidget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for CompositorDemoWidget {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(600.0, 500.0))
    }

    fn paint(&self, cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-081A Phase 1 Finalization:
        // Widget pushes content using STORED surface properties, NOT by iterating compositor.
        // Compositor snapshot flows to renderer separately (via SceneFrame).

        // Dark background
        let bg_rect = RectF::new(0.0, 0.0, 600.0, 500.0);
        let bg_color = Color::from_srgb(0.15, 0.15, 0.15, 1.0);
        cx.scene.push_rect(bg_rect, bg_color, 0, cx.scene_key);

        // Push base surface content (blue) using stored properties
        // Widget knows its surface properties from creation - does NOT iterate compositor
        let blue = Color::from_srgb(0.2, 0.4, 0.8, 1.0);
        cx.scene.push_rect(
            self.base_surface_bounds,
            blue,
            self.base_surface_z as u32,
            cx.scene_key,
        );

        // Push debug surface content (red) using stored properties
        let red = Color::from_srgb(0.8, 0.2, 0.2, 1.0);
        cx.scene.push_rect(
            self.debug_surface_bounds,
            red,
            self.debug_surface_z as u32,
            cx.scene_key,
        );

        // NOTE: In the full architecture, compositor.snapshot() would be passed to the
        // renderer via SceneFrame, and the renderer would handle surface-level composition.
        // Widget does NOT iterate compositor during paint - this is the key architectural
        // correctness enforced by RFC-HAL-081A Phase 1 Finalization.

        // Label showing compositor info
        #[cfg(any(debug_assertions, feature = "widget-demo"))]
        {
            cx.scene.push_text_probe(
                (20.0, 20.0),
                &format!(
                    "Compositor: {} surfaces | Blue z=0, Red z=10 | Widget uses stored props",
                    self.compositor.surface_count()
                ),
                14.0,
                Color::WHITE,
                100,
                cx.scene_key,
            );

            // Explanation text
            cx.scene.push_text_probe(
                (20.0, 450.0),
                "Red should appear ON TOP of blue where they overlap",
                14.0,
                Color::from_srgb(0.7, 0.7, 0.7, 1.0),
                100,
                cx.scene_key,
            );

            // Architecture note
            cx.scene.push_text_probe(
                (20.0, 470.0),
                "Phase 1 Finalization: Widget does NOT iterate compositor during paint",
                12.0,
                Color::from_srgb(0.5, 0.5, 0.5, 1.0),
                100,
                cx.scene_key,
            );
        }
    }

    fn handle_event(
        &mut self,
        _cx: &mut EventContext,
        _event: &halcyon::core::event::Event,
        _phase: halcyon::core::event::EventPhase,
    ) -> bool {
        // Compositor does NOT handle input events (INV-COMP-N11, INV-COMP-N12)
        // This widget could handle events, but the compositor itself never does.
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}
