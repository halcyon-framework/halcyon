//! RFC-HAL-081A Phase-1: Compositor Single-Surface Demo
//!
//! **RFC-HAL-081A Phase-1 is frozen. Bug fixes only.**
//!
//! This example demonstrates the Phase-1 compositor with correct architecture:
//! - Single base surface (Phase-1 constraint: exactly 1 surface)
//! - Widget stores surface properties from creation (NOT iterating during paint)
//! - Compositor snapshot flows to renderer via SceneFrame (one-way data flow)
//! - No input routing, capture, or focus logic in compositor
//!
//! # RFC-HAL-081A Phase-1 Constraints
//!
//! Phase-1 enforces single-surface rendering:
//! - Maximum 1 surface (enforced at type level and runtime)
//! - Multi-surface composition requires Phase-2 (not yet implemented)
//! - Compositor snapshot is MANDATORY for all rendering paths
//!
//! # Architectural Correctness
//!
//! - Widget creates base surface at construction, stores ID and properties
//! - Widget pushes scene content using stored properties (NOT by iterating)
//! - Compositor exposes SurfaceStackSnapshot<Phase1> for renderer consumption
//! - One-way data flow: Compositor → SceneFrame → DrawPlanBuilder → Renderer
//!
//! # Visual Result
//!
//! Single base surface with overlapping rectangles (z-order via scene primitives):
//! - Blue rectangle at (50, 50)
//! - Red rectangle at (150, 150) - appears on top via higher z-index in scene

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
    println!("=== RFC-HAL-081A Phase-1: Compositor Single-Surface Demo ===");
    println!();
    println!("This demo shows Phase-1 compositor with single-surface constraint.");
    println!();
    println!("Expected result:");
    println!("  - Single compositor surface (Phase-1 constraint)");
    println!("  - Blue rectangle at top-left");
    println!("  - Red rectangle overlapping, on top (via scene z-index)");
    println!();
    println!("Phase-1 constraints:");
    println!("  - Exactly 1 surface allowed");
    println!("  - Compositor snapshot MANDATORY");
    println!("  - Z-ordering via scene primitives");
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
    // RFC-HAL-081A Phase-1: Only ONE surface allowed
    // These fields demonstrate architectural correctness - widget stores surface info
    #[allow(dead_code)]
    base_surface_id: SurfaceId,
    #[allow(dead_code)]
    base_surface_bounds: RectF,
    #[allow(dead_code)]
    base_surface_z: i32,
}

impl CompositorDemoWidget {
    fn new() -> Self {
        let viewport = RectF::new(0.0, 0.0, 600.0, 500.0);
        let mut compositor = Compositor::new(viewport);

        // RFC-HAL-081A Phase-1: Create exactly ONE surface
        // Multi-surface composition requires Phase-2

        // Base surface: covers viewport (single surface for Phase-1)
        let base_bounds = RectF::new(0.0, 0.0, 600.0, 500.0);
        let base_z = 0;
        let base_surface = compositor.create_surface(base_z, base_bounds);
        compositor.set_surface_scene_key(base_surface, 1); // Scene key for all content

        println!();
        println!("Compositor initialized (Phase-1 single-surface):");
        println!("  - Base surface (z=0): {:?}", base_surface);
        println!("  - Surface count: {}", compositor.surface_count());

        // Demonstrate snapshot API (INV-COMP-P03) - at construction, not paint
        let snapshot = compositor.snapshot();
        println!();
        println!("Surface stack snapshot (Phase-1: exactly 1 surface):");
        for (i, surface) in snapshot.iter().enumerate() {
            println!(
                "  [{}] id={:?}, z={}, bounds={:?}, scene_key={}",
                i,
                surface.id.raw(),
                surface.z_index,
                surface.bounds,
                surface.scene_key
            );
        }

        Self {
            id: WidgetInternalId::new(),
            compositor,
            // Store surface properties - widget uses these during paint, NOT snapshot iteration
            base_surface_id: base_surface,
            base_surface_bounds: base_bounds,
            base_surface_z: base_z,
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
        // RFC-HAL-081A Phase-1:
        // Widget pushes content using STORED surface properties, NOT by iterating compositor.
        // Compositor snapshot flows to renderer separately (via SceneFrame).
        // Phase-1: Single surface, z-ordering via scene primitive z-index.

        // Dark background
        let bg_rect = RectF::new(0.0, 0.0, 600.0, 500.0);
        let bg_color = Color::from_srgb(0.15, 0.15, 0.15, 1.0);
        cx.scene.push_rect(bg_rect, bg_color, 0, cx.scene_key);

        // Push blue rectangle (lower z-index in scene)
        let blue = Color::from_srgb(0.2, 0.4, 0.8, 1.0);
        let blue_rect = RectF::new(50.0, 50.0, 200.0, 200.0);
        cx.scene.push_rect(blue_rect, blue, 1, cx.scene_key);

        // Push red rectangle (higher z-index in scene - appears on top)
        let red = Color::from_srgb(0.8, 0.2, 0.2, 1.0);
        let red_rect = RectF::new(150.0, 150.0, 200.0, 200.0);
        cx.scene.push_rect(red_rect, red, 2, cx.scene_key);

        // NOTE: Phase-1 uses single compositor surface; z-ordering is via scene primitives.
        // Phase-2 will add multi-surface composition for overlay, modal, etc.
        // Widget does NOT iterate compositor during paint - this is architectural correctness.

        // Label showing compositor info
        #[cfg(any(debug_assertions, feature = "widget-demo"))]
        {
            cx.scene.push_text_probe(
                (20.0, 20.0),
                &format!(
                    "Phase-1: {} surface | Z-order via scene primitives | Compositor snapshot mandatory",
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
                "Red appears ON TOP of blue via scene primitive z-index (single surface)",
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
