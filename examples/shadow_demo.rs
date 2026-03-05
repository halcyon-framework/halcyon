// RFC-R-013-v2 Stage 8: Shadow Pipeline Visual Demo
//
// Demonstrates:
// 1. Drop shadow on sharp rect
// 2. Drop shadow on rounded rect (various radii)
// 3. Drop shadow with offset variations
// 4. Drop shadow with spread (positive and negative)
// 5. Drop shadow with varying blur radius
// 6. Inner shadow (recessed container)
// 7. Ring mode (focus ring simulation)
// 8. Nested shadows (card inside card)
// 9. Shadow inside clip region (clipped shadow)
// 10. Multiple shadows on one shape
//
// Run: cargo run --example shadow_demo

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::paint::{Color, RoundedCorners, ShadowMode};
use halcyon::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::*;
use halcyon::utils::id::WidgetInternalId;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .init();

    println!("=== Shadow Demo (RFC-R-013-v2) ===");
    println!("Visual verification of shadow pipeline.");
    println!("Press Escape to exit");
    println!("==================================\n");

    let app = App::new(AppConfig::new("Shadow Demo").with_size(1100.0, 800.0));
    app.run(ShadowDemoScreen::new());
}

// ============================================================================
// ShadowCard: A simple card widget that paints a background + shadow
// ============================================================================

struct ShadowCard {
    id: WidgetInternalId,
    label: String,
    radius: f32,
    shadow_offset: (f32, f32),
    shadow_spread: f32,
    shadow_blur: f32,
    shadow_color: Color,
    shadow_mode: ShadowMode,
    bg_color: Color,
}

impl ShadowCard {
    fn new(label: &str) -> Self {
        Self {
            id: WidgetInternalId::new(),
            label: label.to_string(),
            radius: 8.0,
            shadow_offset: (0.0, 4.0),
            shadow_spread: 0.0,
            shadow_blur: 8.0,
            shadow_color: Color::from_srgb(0.0, 0.0, 0.0, 0.25),
            shadow_mode: ShadowMode::Drop,
            bg_color: Color::from_hex(0xFFFFFF),
        }
    }

    fn with_radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }

    fn with_offset(mut self, x: f32, y: f32) -> Self {
        self.shadow_offset = (x, y);
        self
    }

    fn with_spread(mut self, s: f32) -> Self {
        self.shadow_spread = s;
        self
    }

    fn with_blur(mut self, b: f32) -> Self {
        self.shadow_blur = b;
        self
    }

    fn with_shadow_color(mut self, c: Color) -> Self {
        self.shadow_color = c;
        self
    }

    #[allow(dead_code)]
    fn with_mode(mut self, m: ShadowMode) -> Self {
        self.shadow_mode = m;
        self
    }

    fn with_bg(mut self, c: Color) -> Self {
        self.bg_color = c;
        self
    }
}

impl WidgetDowncast for ShadowCard {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ShadowCard {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let w = constraints.max_width.min(160.0);
        let h = constraints.max_height.min(100.0);
        LayoutResult::fit(Size::new(w, h))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Paint shadow first (behind the card)
        cx.scene.push_shadow(
            rect,
            self.radius,
            self.shadow_mode,
            self.shadow_offset,
            self.shadow_spread,
            self.shadow_blur,
            self.shadow_color,
            1, // z below card background
            None,
        );

        // Paint card background
        if self.radius > 0.0 {
            cx.scene.push_rounded_rect(
                rect,
                self.bg_color,
                RoundedCorners::uniform(self.radius),
                2,
                None,
            );
        } else {
            cx.scene.push_rect(rect, self.bg_color, 2, None);
        }

        // Paint label
        let label_color = Color::from_hex(0x333333);
        let text_x = rect.x + 12.0;
        let text_y = rect.y + 16.0;
        let run = cx.text_engine.shape(&self.label, 11.0);
        cx.scene
            .push_text_with_backgrounds(&run, text_x, text_y, label_color, vec![], 3, None);
    }

    fn hit_testable(&self) -> bool {
        false
    }
}

// ============================================================================
// InnerShadowBox: Demonstrates inner shadow (recessed look)
// ============================================================================

struct InnerShadowBox {
    id: WidgetInternalId,
    label: String,
}

impl InnerShadowBox {
    fn new(label: &str) -> Self {
        Self {
            id: WidgetInternalId::new(),
            label: label.to_string(),
        }
    }
}

impl WidgetDowncast for InnerShadowBox {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for InnerShadowBox {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let w = constraints.max_width.min(160.0);
        let h = constraints.max_height.min(100.0);
        LayoutResult::fit(Size::new(w, h))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let radius = 6.0;

        // Background
        cx.scene.push_rounded_rect(
            rect,
            Color::from_hex(0xF0F0F0),
            RoundedCorners::uniform(radius),
            2,
            None,
        );

        // Inner shadow (recessed effect)
        cx.scene.push_shadow(
            rect,
            radius,
            ShadowMode::Inner,
            (0.0, 0.0),
            0.0,
            4.0,
            Color::from_srgb(0.0, 0.0, 0.0, 0.2),
            3, // above background
            None,
        );

        // Label
        let run = cx.text_engine.shape(&self.label, 11.0);
        cx.scene.push_text_with_backgrounds(
            &run,
            rect.x + 12.0,
            rect.y + 16.0,
            Color::from_hex(0x666666),
            vec![],
            4,
            None,
        );
    }

    fn hit_testable(&self) -> bool {
        false
    }
}

// ============================================================================
// RingBox: Demonstrates focus ring mode
// ============================================================================

struct RingBox {
    id: WidgetInternalId,
    label: String,
    ring_color: Color,
}

impl RingBox {
    fn new(label: &str, ring_color: Color) -> Self {
        Self {
            id: WidgetInternalId::new(),
            label: label.to_string(),
            ring_color,
        }
    }
}

impl WidgetDowncast for RingBox {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for RingBox {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let w = constraints.max_width.min(160.0);
        let h = constraints.max_height.min(60.0);
        LayoutResult::fit(Size::new(w, h))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let radius = 6.0;

        // Background
        cx.scene.push_rounded_rect(
            rect,
            Color::from_hex(0xFFFFFF),
            RoundedCorners::uniform(radius),
            2,
            None,
        );

        // Border
        cx.scene.push_border_rounded_rect(
            rect,
            Color::from_hex(0xCCCCCC),
            1.0,
            RoundedCorners::uniform(radius),
            3,
            None,
        );

        // Focus ring via ShadowMode::Ring
        cx.scene.push_shadow(
            rect,
            radius,
            ShadowMode::Ring,
            (0.0, 0.0),
            2.0, // spread = ring distance from shape
            1.5, // blur = ring softness
            self.ring_color,
            4,
            None,
        );

        // Label
        let run = cx.text_engine.shape(&self.label, 11.0);
        cx.scene.push_text_with_backgrounds(
            &run,
            rect.x + 12.0,
            rect.y + 14.0,
            Color::from_hex(0x333333),
            vec![],
            5,
            None,
        );
    }

    fn hit_testable(&self) -> bool {
        false
    }
}

// ============================================================================
// Demo Screen
// ============================================================================

struct ShadowDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl ShadowDemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for ShadowDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(24.0)));

        // Top padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 0);

        // Title
        cx.tree.add_child(
            root,
            Box::new(Label::new("Shadow Pipeline Demo (RFC-R-013-v2)")),
            None,
            1,
        );

        // === Row 1: Drop shadows with varying blur ===
        let row1 = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(24.0)), None, 2);
        cx.tree
            .add_child(row1, Box::new(FixedSpacer::horizontal(24.0)), None, 0);
        cx.tree.add_child(
            row1,
            Box::new(
                ShadowCard::new("Blur 2px")
                    .with_blur(2.0)
                    .with_offset(0.0, 2.0),
            ),
            None,
            1,
        );
        cx.tree.add_child(
            row1,
            Box::new(
                ShadowCard::new("Blur 8px")
                    .with_blur(8.0)
                    .with_offset(0.0, 4.0),
            ),
            None,
            2,
        );
        cx.tree.add_child(
            row1,
            Box::new(
                ShadowCard::new("Blur 16px")
                    .with_blur(16.0)
                    .with_offset(0.0, 6.0),
            ),
            None,
            3,
        );
        cx.tree.add_child(
            row1,
            Box::new(
                ShadowCard::new("Blur 24px")
                    .with_blur(24.0)
                    .with_offset(0.0, 8.0),
            ),
            None,
            4,
        );

        // === Row 2: Corner radius variations ===
        let row2 = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(24.0)), None, 3);
        cx.tree
            .add_child(row2, Box::new(FixedSpacer::horizontal(24.0)), None, 0);
        cx.tree.add_child(
            row2,
            Box::new(
                ShadowCard::new("Sharp (r=0)")
                    .with_radius(0.0)
                    .with_blur(8.0),
            ),
            None,
            1,
        );
        cx.tree.add_child(
            row2,
            Box::new(ShadowCard::new("r=4").with_radius(4.0).with_blur(8.0)),
            None,
            2,
        );
        cx.tree.add_child(
            row2,
            Box::new(ShadowCard::new("r=16").with_radius(16.0).with_blur(8.0)),
            None,
            3,
        );
        cx.tree.add_child(
            row2,
            Box::new(
                ShadowCard::new("Pill (r=50)")
                    .with_radius(50.0)
                    .with_blur(8.0),
            ),
            None,
            4,
        );

        // === Row 3: Offset and spread variations ===
        let row3 = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(24.0)), None, 4);
        cx.tree
            .add_child(row3, Box::new(FixedSpacer::horizontal(24.0)), None, 0);
        cx.tree.add_child(
            row3,
            Box::new(
                ShadowCard::new("No offset")
                    .with_offset(0.0, 0.0)
                    .with_blur(8.0),
            ),
            None,
            1,
        );
        cx.tree.add_child(
            row3,
            Box::new(
                ShadowCard::new("Offset 8,8")
                    .with_offset(8.0, 8.0)
                    .with_blur(6.0),
            ),
            None,
            2,
        );
        cx.tree.add_child(
            row3,
            Box::new(ShadowCard::new("Spread +4").with_spread(4.0).with_blur(8.0)),
            None,
            3,
        );
        cx.tree.add_child(
            row3,
            Box::new(
                ShadowCard::new("Spread -2")
                    .with_spread(-2.0)
                    .with_blur(8.0),
            ),
            None,
            4,
        );

        // === Row 4: Colored shadows ===
        let row4 = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(24.0)), None, 5);
        cx.tree
            .add_child(row4, Box::new(FixedSpacer::horizontal(24.0)), None, 0);
        cx.tree.add_child(
            row4,
            Box::new(
                ShadowCard::new("Blue shadow")
                    .with_shadow_color(Color::from_srgb(0.0, 0.3, 0.8, 0.4))
                    .with_blur(12.0),
            ),
            None,
            1,
        );
        cx.tree.add_child(
            row4,
            Box::new(
                ShadowCard::new("Red shadow")
                    .with_shadow_color(Color::from_srgb(0.8, 0.1, 0.1, 0.35))
                    .with_blur(12.0),
            ),
            None,
            2,
        );
        cx.tree.add_child(
            row4,
            Box::new(
                ShadowCard::new("Green glow")
                    .with_shadow_color(Color::from_srgb(0.1, 0.7, 0.2, 0.5))
                    .with_blur(20.0)
                    .with_offset(0.0, 0.0)
                    .with_bg(Color::from_hex(0x1A1A1A)),
            ),
            None,
            3,
        );

        // === Row 5: Inner shadow + Focus ring ===
        let row5 = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(24.0)), None, 6);
        cx.tree
            .add_child(row5, Box::new(FixedSpacer::horizontal(24.0)), None, 0);
        cx.tree
            .add_child(row5, Box::new(InnerShadowBox::new("Inner shadow")), None, 1);
        cx.tree.add_child(
            row5,
            Box::new(RingBox::new(
                "Blue ring",
                Color::from_srgb(0.26, 0.52, 0.96, 0.6),
            )),
            None,
            2,
        );
        cx.tree.add_child(
            row5,
            Box::new(RingBox::new(
                "Red ring",
                Color::from_srgb(0.9, 0.2, 0.2, 0.5),
            )),
            None,
            3,
        );
        cx.tree.add_child(
            row5,
            Box::new(RingBox::new(
                "Gold ring",
                Color::from_srgb(0.85, 0.65, 0.1, 0.6),
            )),
            None,
            4,
        );

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            if matches!(key_code, KeyCode::Escape) {
                cx.request_exit();
                return true;
            }
        }
        false
    }

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
