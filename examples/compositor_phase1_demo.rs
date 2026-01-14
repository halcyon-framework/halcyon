//! RFC-HAL-081 Phase 1 Demo: Compositor Core Surfaces
//!
//! This example demonstrates the Phase 1 compositor implementation:
//! - Two surfaces stacked with different z-order
//! - Surface ordering via compositor (not direct scene manipulation)
//! - No input routing, capture, or focus logic in compositor
//!
//! # RFC-HAL-081A Compliance
//!
//! The compositor in this demo:
//! - DOES order surfaces by z-index (INV-COMP-P01)
//! - DOES track surface lifetime (INV-COMP-P05)
//! - DOES expose bounds/transforms (INV-COMP-P07)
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

use halcyon::compositor::{Compositor, SurfaceVisibility};
use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::scene::Color;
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

struct CompositorDemoWidget {
    id: WidgetInternalId,
    compositor: Compositor,
}

impl CompositorDemoWidget {
    fn new() -> Self {
        let viewport = RectF::new(0.0, 0.0, 600.0, 500.0);
        let mut compositor = Compositor::new(viewport);

        // Create two surfaces with different z-indices
        // This demonstrates INV-COMP-P01 (ordering) and INV-COMP-P05 (lifetime tracking)

        // Base surface: blue rectangle area (lower z-index)
        let base_surface = compositor.create_surface(0, RectF::new(50.0, 50.0, 200.0, 200.0));
        compositor.set_surface_scene_key(base_surface, 1); // Scene key for base content

        // Debug surface: red rectangle area (higher z-index, should be on top)
        let debug_surface = compositor.create_surface(10, RectF::new(150.0, 150.0, 200.0, 200.0));
        compositor.set_surface_scene_key(debug_surface, 2); // Scene key for debug content

        println!();
        println!("Compositor initialized:");
        println!("  - Base surface (z=0): {:?}", base_surface);
        println!("  - Debug surface (z=10): {:?}", debug_surface);
        println!("  - Surface count: {}", compositor.surface_count());

        // Demonstrate snapshot API (INV-COMP-P03)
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
        // Dark background
        let bg_rect = RectF::new(0.0, 0.0, 600.0, 500.0);
        let bg_color = Color::from_srgb(0.15, 0.15, 0.15, 1.0);
        cx.scene.push_rect(bg_rect, bg_color, 0, cx.scene_key);

        // Get compositor surface snapshot (INV-COMP-P03)
        // The compositor exposes descriptors; rendering is done by the widget, not compositor
        let snapshot = self.compositor.snapshot();

        // Render surfaces in z-order (as provided by compositor)
        // NOTE: In a full implementation, each surface would have its own scene content.
        // For this demo, we render colored rectangles to show ordering works.
        for surface in snapshot.iter() {
            if !surface.is_visible() {
                continue;
            }

            // Determine color based on scene_key (demo only)
            let color = match surface.scene_key {
                1 => Color::from_srgb(0.2, 0.4, 0.8, 1.0), // Blue for base
                2 => Color::from_srgb(0.8, 0.2, 0.2, 1.0), // Red for debug
                _ => Color::from_srgb(0.5, 0.5, 0.5, 1.0), // Gray fallback
            };

            // Use surface z_index as the scene z_index
            // This demonstrates that compositor ordering is respected
            // Note: z_index is i32 in compositor (allows negative), but scene uses u32
            cx.scene
                .push_rect(surface.bounds, color, surface.z_index as u32, cx.scene_key);
        }

        // Label showing compositor info
        cx.scene.push_text_probe(
            halcyon::core::math::Point::new(20.0, 20.0),
            format!(
                "Compositor: {} surfaces | Blue z=0, Red z=10",
                self.compositor.surface_count()
            ),
            14.0,
            Color::WHITE,
            100,
            cx.scene_key,
        );

        // Explanation text
        cx.scene.push_text_probe(
            halcyon::core::math::Point::new(20.0, 450.0),
            "Red should appear ON TOP of blue where they overlap".to_string(),
            14.0,
            Color::from_srgb(0.7, 0.7, 0.7, 1.0),
            100,
            cx.scene_key,
        );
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
