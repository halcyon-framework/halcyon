// Minimal Virtualization Demo
//
// Proves virtualization works end-to-end:
// - 100,000 items with only 25 widget slots
// - Scrolling moves content and triggers rebinding
// - Labels change (Item N) while slot numbers stay fixed
// - Engine-level post_layout_sync_scroll_to_lists drives List updates
//
// NO Screen abstraction usage - Screen is only used as required App::run interface.
// NO rebuilds, NO callbacks, NO shared state beyond what widgets already have.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::scene::Color;
use halcyon::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::utils::id::WidgetInternalId;
use halcyon::widgets::label::Label;
use halcyon::widgets::list::List;
use halcyon::widgets::list_state::SelectionMode;
use halcyon::widgets::scroll_area::ScrollArea;

const ITEM_HEIGHT: f32 = 32.0;
const ITEM_COUNT: usize = 100_000;
const SLOT_COUNT: usize = 25;

/// Widget that displays both slot index (constant) and logical index (computed from position).
///
/// The logical index is derived from the widget's Y position during paint:
///   logical_index = floor(rect.y / ITEM_HEIGHT)
///
/// This works because List positions each child at:
///   child_y = logical_index * item_height
struct SlotDebugWidget {
    id: WidgetInternalId,
    slot_index: usize,
}

impl SlotDebugWidget {
    fn new(slot_index: usize) -> Self {
        Self {
            id: WidgetInternalId::new(),
            slot_index,
        }
    }
}

impl WidgetDowncast for SlotDebugWidget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for SlotDebugWidget {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let width = constraints.max_width.min(400.0);
        LayoutResult::fit(Size::new(width, ITEM_HEIGHT))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Compute logical index from Y position (set by List during layout)
        let logical_index = (rect.y / ITEM_HEIGHT).round() as usize;

        // Alternating background based on logical index
        let bg_color = if logical_index % 2 == 0 {
            Color::new(0.12, 0.12, 0.16, 1.0)
        } else {
            Color::new(0.16, 0.16, 0.20, 1.0)
        };
        cx.scene.push_rect(rect, bg_color, 0);

        // Draw text showing both indices
        let text = format!("Slot {:2} → Item {:6}", self.slot_index, logical_index);
        let run = cx.text_engine.shape(&text, 14.0);
        let text_x = rect.x + 16.0;
        let text_y = rect.y + (ITEM_HEIGHT - run.height) / 2.0 + run.ascent;
        cx.text_engine
            .draw(&run, text_x, text_y, cx.theme.colors.text, cx.scene);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== Virtualized List Minimal Demo ===");
    println!();
    println!("Verify:");
    println!("  1. Mouse wheel scroll moves content");
    println!("  2. 'Item N' numbers change while 'Slot N' stays fixed");
    println!(
        "  3. Only ~{} widgets exist (not {})",
        SLOT_COUNT, ITEM_COUNT
    );
    println!();
    println!("Press Escape to exit");
    println!("=====================================");

    let app = App::new(AppConfig::new("Virtualized List Demo").with_size(450.0, 600.0));
    app.run(VirtualizedListDemo::new());
}

/// Minimal demo that builds widget tree ONCE and relies on engine-level sync.
struct VirtualizedListDemo {
    built: bool,
    placeholder: Label,
}

impl VirtualizedListDemo {
    fn new() -> Self {
        Self {
            built: false,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for VirtualizedListDemo {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Build ONCE, never rebuild
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;

        // Root container
        let root = cx.mount_child(Box::new(halcyon::widgets::flex::Flex::column()));

        // Create List widget (will be added as child of ScrollArea)
        let mut list = List::new(SelectionMode::Single);
        list.set_item_count(ITEM_COUNT);
        list.set_item_height(ITEM_HEIGHT);
        list.set_viewport_height(600.0);
        list.set_visible_range(0..SLOT_COUNT);

        // Create ScrollArea first, add to root
        // We need list_id for ScrollArea::new(), so we add List as child after
        let scroll_area_placeholder = ScrollArea::new(NodeId(0))
            .with_viewport_size(450.0, 600.0)
            .with_content_size(450.0, ITEM_COUNT as f32 * ITEM_HEIGHT);
        let scroll_area_id = cx
            .tree
            .add_child(root, Box::new(scroll_area_placeholder), None, 0);

        // Add List as child of ScrollArea
        let list_id = cx.tree.add_child(scroll_area_id, Box::new(list), None, 0);

        // Update ScrollArea to reference the actual list_id
        if let Some(node) = cx.tree.node_mut(scroll_area_id) {
            if let Some(scroll_area) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                scroll_area.content = list_id;
            }
        }

        // Add slot widgets as List children
        for slot_idx in 0..SLOT_COUNT {
            cx.tree.add_child(
                list_id,
                Box::new(SlotDebugWidget::new(slot_idx)),
                None,
                slot_idx as i16,
            );
        }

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

    fn mark_rebuild(&mut self) {
        // Never rebuild
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}
