//! SPEC-HAL-265: Icon Gallery Demo
//!
//! Renders all 10 built-in icons at three sizes (S=12, L=16, XL=20)
//! in a windowed app so geometry can be visually verified.
//!
//! Run with: cargo run --example icon_gallery_demo

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::icon::{IconId, IconRegistry, IconSize};
use halcyon::core::icons::builtin_registry;
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::paint::{Color, LAYER_CONTENT};
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::{Event, EventPhase, KeyCode, Label};
use halcyon::utils::id::WidgetInternalId;

fn main() {
    println!("=== SPEC-HAL-265: Icon Gallery ===");
    println!("Renders all 12 built-in icons at S/L/XL sizes.");
    println!("Press Escape to exit.");
    println!("=================================\n");

    let app = App::new(AppConfig::new("Icon Gallery (SPEC-HAL-265)").with_size(640.0, 260.0));
    app.run(IconGalleryScreen::new());
}

// ============================================================================
// Screen
// ============================================================================

struct IconGalleryScreen {
    placeholder: Label,
}

impl IconGalleryScreen {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
        }
    }
}

impl Screen for IconGalleryScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        cx.mount_child(Box::new(IconGalleryWidget::new()));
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

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {}

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

// ============================================================================
// Widget
// ============================================================================

const ICON_IDS: [IconId; 12] = [
    IconId::CLOSE,
    IconId::CHEVRON_RIGHT,
    IconId::CHEVRON_DOWN,
    IconId::PLUS,
    IconId::MINUS,
    IconId::CHECK,
    IconId::SEARCH,
    IconId::ARROW_UP,
    IconId::ARROW_DOWN,
    IconId::WARNING,
    IconId::FOLDER,
    IconId::FILE,
];

const SIZES: [IconSize; 3] = [IconSize::S, IconSize::L, IconSize::XL];

struct IconGalleryWidget {
    id: WidgetInternalId,
    registry: IconRegistry,
}

impl IconGalleryWidget {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            registry: builtin_registry(),
        }
    }
}

impl WidgetDowncast for IconGalleryWidget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for IconGalleryWidget {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
    }

    fn paint(&self, cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        let color = Color::from_srgb(0.15, 0.15, 0.15, 1.0);
        let start_x = 30.0_f32;
        let start_y = 50.0_f32;
        let col_spacing = 50.0_f32;
        let row_spacing = 60.0_f32;

        for (row, size) in SIZES.iter().enumerate() {
            let px = size.logical_px();
            let y = start_y + row as f32 * row_spacing;

            for (col, id) in ICON_IDS.iter().enumerate() {
                let x = start_x + col as f32 * col_spacing;
                if let Some(def) = self.registry.get(*id) {
                    cx.scene.push_icon(def, x, y, px, color, LAYER_CONTENT);
                }
            }
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "IconGalleryWidget"
    }
}
