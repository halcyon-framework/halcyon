//! Scene Z order on one App base surface (SPEC-HAL-359).
//!
//! Blue (Z=1) and red (Z=2) overlap on the App's base surface.
//!
//! A standalone Compositor supplies a console-only descriptor snapshot
//! (SPEC-HAL-081A INV-COMP-P03). The App's own compositor supplies the
//! renderer's live surface stack. SPEC-HAL-081B multi-surface support is
//! implemented.

use halcyon::compositor::{Compositor, SceneKey};
use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::paint::{Color, PaintSink};
use halcyon::core::scene_identity::SceneNodeKey;
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::Label;
use halcyon::utils::id::WidgetInternalId;

fn main() {
    println!("=== Single-surface Scene Z Order (HAL-359) ===");
    println!();
    println!("Red (Z=2) overlaps blue (Z=1) on the App's base surface.");
    println!("HAL-081B multi-surface support is implemented.");
    println!("================================================");

    let app = App::new(AppConfig::new("Single-surface Scene Z Order").with_size(600.0, 500.0));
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

/// Paints overlapping scene primitives on the App's base surface.
struct CompositorDemoWidget {
    id: WidgetInternalId,
}

impl CompositorDemoWidget {
    fn new() -> Self {
        let viewport = RectF::new(0.0, 0.0, 600.0, 500.0);
        let mut compositor = Compositor::new(viewport);
        let base_surface = compositor.create_surface(0, viewport, SceneKey::BASE);

        println!("\nConsole-only snapshot from a standalone compositor (INV-COMP-P03)");
        println!("The App's compositor supplies the renderer's live surface stack.");
        println!("  Base surface: {base_surface:?}");
        println!("  Surface count: {}", compositor.surface_count());

        let snapshot = compositor.snapshot();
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
        }
    }
}

fn push_demo_rectangles(scene: &mut dyn PaintSink, scene_key: Option<SceneNodeKey>) {
    scene.push_rect(
        RectF::new(50.0, 50.0, 200.0, 200.0),
        Color::from_srgb(0.2, 0.4, 0.8, 1.0),
        1,
        scene_key,
    );
    scene.push_rect(
        RectF::new(150.0, 150.0, 200.0, 200.0),
        Color::from_srgb(0.8, 0.2, 0.2, 1.0),
        2,
        scene_key,
    );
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

        push_demo_rectangles(cx.scene, cx.scene_key);

        #[cfg(debug_assertions)]
        {
            cx.scene.push_text_probe(
                (20.0, 20.0),
                "Scene Z order on the App's base surface (HAL-359)",
                14.0,
                Color::WHITE,
                100,
                cx.scene_key,
            );

            cx.scene.push_text_probe(
                (20.0, 450.0),
                "Red (Z=2) draws above blue (Z=1) on this surface.",
                14.0,
                Color::from_srgb(0.7, 0.7, 0.7, 1.0),
                100,
                cx.scene_key,
            );

            cx.scene.push_text_probe(
                (20.0, 470.0),
                "The standalone compositor snapshot is console-only.",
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
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halcyon::core::scene::{Color as SceneColor, SceneBuilder, SceneNode};

    #[test]
    fn blue_and_red_rectangles_keep_their_scene_z_values() {
        let mut builder = SceneBuilder::new();
        // The widget uses PaintContext's default ephemeral key.
        let scene_key = None;
        push_demo_rectangles(&mut builder, scene_key);
        let scene = builder.build();
        let [SceneNode::Rect(blue), SceneNode::Rect(red)] = scene.root.as_slice() else {
            panic!("Expected exactly two rectangles in one scene");
        };

        assert_eq!(blue.rect, RectF::new(50.0, 50.0, 200.0, 200.0));
        assert_eq!(blue.color, SceneColor::from(Color::from_srgb(0.2, 0.4, 0.8, 1.0)));
        assert_eq!(blue.z_index, 1);
        assert_eq!(blue.key, scene_key);

        assert_eq!(red.rect, RectF::new(150.0, 150.0, 200.0, 200.0));
        assert_eq!(red.color, SceneColor::from(Color::from_srgb(0.8, 0.2, 0.2, 1.0)));
        assert_eq!(red.z_index, 2);
        assert_eq!(red.key, scene_key);
    }
}
