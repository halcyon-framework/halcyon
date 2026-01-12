// Constraint-Driven Virtualized List Demo
//
// Proves constraint-driven virtualization works end-to-end:
// - 100,000 items with DYNAMIC slot creation by List::layout()
// - Scrolling moves content and triggers rebinding
// - Window resize automatically updates visible range via constraints
// - NO resize event handling - layout constraints are authoritative
// - NO fixed slot pool - List creates slots as needed
//
// INV-LIST-VIEWPORT-1: List derives viewport from constraints.max_height
// INV-LIST-VIRTUALIZATION-1: Visible slot count computed in layout()
// INV-LIST-REALIZATION-1: List::layout() ensures realized_slot_count >= visible_range.len()
// INV-LAYOUT-AUTHORITY-1: Layout constraints are the single source of truth

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::layout::Alignment;
use halcyon::core::widget::Widget;
use halcyon::widgets::label::Label;
use halcyon::widgets::list::{List, ListVisualOptions, SlotFactory, demo::VirtualizedSlot};
use halcyon::widgets::list_state::SelectionMode;
use halcyon::widgets::scroll_area::ScrollArea;
use std::rc::Rc;

/// Row height matching Compact density (theme.list_geom.row_height)
/// Lists default to compact for information-dense display.
const ITEM_HEIGHT: f32 = 24.0;
const ITEM_COUNT: usize = 100_000;
const INITIAL_WIDTH: f32 = 450.0;
const INITIAL_HEIGHT: f32 = 600.0;

// NO MAX_SLOT_COUNT - List creates slots dynamically based on viewport

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== Constraint-Driven Virtualized List Demo ===");
    println!();
    println!("Verify:");
    println!("  1. Mouse wheel scroll moves content INDEFINITELY");
    println!("  2. 'Item N' numbers change while 'Slot N' stays fixed");
    println!("  3. Resize window → visible items change AUTOMATICALLY");
    println!("  4. NO slot count limit - slots created dynamically");
    println!("  5. NO resize handling code - constraints drive everything");
    println!();
    println!("Close window to exit (ESC clears selection)");
    println!("================================================");

    let app =
        App::new(AppConfig::new("Virtualized List Demo").with_size(INITIAL_WIDTH, INITIAL_HEIGHT));
    app.run(VirtualizedListDemo::new());
}

/// Minimal demo that builds widget tree ONCE and relies on constraint-driven layout.
///
/// INV-LAYOUT-AUTHORITY-1: No resize handling, no viewport setters.
/// INV-LIST-REALIZATION-1: No slot creation - List::layout() handles it.
/// List derives visible_range from layout constraints automatically.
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
        // Build ONCE - no rebuilds needed, layout handles everything
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;

        // Root container with Alignment::Stretch to fill window width
        let root = cx.mount_child(Box::new(
            halcyon::widgets::flex::Flex::column().with_align_items(Alignment::Stretch),
        ));

        // Create List widget with multi-selection enabled
        // INV-LIST-STATE-1: NO set_viewport_height - viewport derived from constraints
        // INV-LIST-VIRTUALIZATION-1: NO set_visible_range - computed in layout()
        // INV-LIST-REALIZATION-1: NO slot creation here - List::layout() creates them
        // RFC-HAL-158B: Use builder pattern for construction-time configuration
        let slot_factory: SlotFactory =
            Rc::new(|slot_idx, height| Box::new(VirtualizedSlot::new(slot_idx, height)));
        let list = List::builder(SelectionMode::Multi)
            .slot_factory(slot_factory)
            .visual_options(ListVisualOptions {
                zebra_enabled: false,
            })
            .item_count(ITEM_COUNT)
            .item_height(ITEM_HEIGHT)
            .build_demo();

        // Create ScrollArea - content_size is the full logical size
        // Viewport size determined by layout constraints, NOT fixed here
        // RFC-HAL-154: Use new_unwired() for deferred wiring pattern
        let scroll_area_placeholder = ScrollArea::new_unwired()
            .with_content_size(INITIAL_WIDTH, ITEM_COUNT as f32 * ITEM_HEIGHT);
        let scroll_area_id = cx
            .tree
            .add_child(root, Box::new(scroll_area_placeholder), None, 0);

        // Add List as child of ScrollArea
        let list_id = cx.tree.add_child(scroll_area_id, Box::new(list), None, 0);

        // RFC-HAL-154: Deferred wiring phase — NodeIds exist, layout not started
        if let Some(node) = cx.tree.node_mut(scroll_area_id) {
            if let Some(scroll_area) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                scroll_area.wire_content(list_id);
            }
        }

        // RFC-HAL-154: Wire List's node_id for dynamic slot creation
        // List::layout() will create VirtualizedSlot widgets as needed
        if let Some(node) = cx.tree.node_mut(list_id) {
            if let Some(list) = node.widget.as_any_mut().downcast_mut::<List>() {
                list.wire_self_node_id(list_id);
            }
        }

        // NO slot creation here - List::layout() creates slots dynamically
        // based on visible_range computed from constraints

        tracing::info!(
            "Built: List with {} items (slots created dynamically by layout)",
            ITEM_COUNT
        );

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        // RFC-HAL-135/136: Do NOT consume ESC here.
        // ESC is routed to widgets first (List clears selection or cancels transaction).
        // If no widget handles ESC, handle_escape fallback clears focus.
        // INV-LAYOUT-AUTHORITY-1: Resize handled automatically via constraints
        false
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {
        // No rebuilds needed - layout handles everything via constraints
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false // No rebuilds needed
    }
}
