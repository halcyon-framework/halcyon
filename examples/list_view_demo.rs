//! Stage 42D: Column Geometry Invalidation on Layout Resize
//!
//! This is the canonical visual proof that ListView is a fully interactive table widget.
//!
//! # What This Demo Proves (Stage 42D)
//!
//! 1. **Header shows column labels** — text rendered at column x positions
//! 2. **Body renders cells per column** — each row shows per-column content
//! 3. **Footer is real** — stays fixed at bottom, never scrolls
//! 4. **Column alignment is preserved** — header/body/footer share SINGLE geometry
//! 5. **Vertical scroll affects body only** — header/footer stay fixed
//! 6. **Column separators visible** — in header, body, and footer
//! 7. **Resize handle highlight** — separators highlight on hover (cyan glow)
//! 8. **Live column resize** — drag separators to resize columns, all zones update live
//! 9. **Reorder visual binding** — ghost column and drop indicator during reorder drag
//! 10. **Geometry authority** — ONE Rc<RefCell<>> shared by header/body/footer
//! 11. **Pixel-perfect separators** — same snap rule across all zones (Stage 42C)
//! 12. **Body separators once** — drawn by content container, not per-row (Stage 42C)
//! 13. **Window resize correctness** — geometry invalidated on width change (Stage 42D)
//!
//! # Visual Elements
//!
//! - Header: blue background (#304060) with column header text
//! - Body: dark gray rows with per-column cell content ("R# / ColName")
//! - Footer: green background (#304030)
//! - Vertical separators align PERFECTLY across all three zones (Stage 42C fix)
//! - Resize hover: cyan highlight on separator (3px wide)
//! - Active resize: bright cyan highlight (4px wide)
//! - Reorder ghost: semi-transparent blue column overlay
//! - Drop indicator: orange vertical line at target position
//!
//! # How to Verify
//!
//! 1. Scroll vertically — only body moves, header/footer stay fixed
//! 2. Hover over column separators — see cyan highlight appear
//! 3. Drag separator — column resizes live in header, body, AND footer
//! 4. Body cells resize with header (single geometry source)
//! 5. Footer separators match header/body (no desync)
//! 6. Fast drag shows no tearing between zones
//! 7. NO jump on second resize (geometry authority fixed)
//! 8. First resize works immediately (no layout_performed gating issue)
//! 9. Separators are pixel-aligned across all zones (Stage 42C)
//! 10. No 1-2px shift between header/body/footer separators (Stage 42C)
//! 11. Window resize clips content properly (no overflow) (Stage 42C)
//! 12. **Stage 42D: Window resize does NOT cause separator teleporting**
//! 13. **Stage 42D: First drag after resize works immediately**
//! 14. **Stage 42D: Active separator never jumps to old window edge**
//!
//! # Stage 42D Implementation (Column Geometry Invalidation on Layout Resize)
//!
//! - ComputedColumnGeometry stores layout_width for invalidation tracking
//! - ListView tracks last_layout_width across frames
//! - On layout width change: active resize/reorder cancelled
//! - Geometry is always recomputed with current layout width
//! - Hit-testing uses geometry bound to current layout
//!
//! # Invariants Enforced (Stage 42D)
//!
//! - INV-LV-42D-WIDTH-1: Geometry is bound to specific layout width
//! - INV-LV-42D-WIDTH-2: If current layout width differs, geometry is stale
//! - INV-LV-42D-WIDTH-3: Layout width change cancels active interactions
//! - (Stage 42C invariants still apply)
//! - No layout passes added (preview computed inline in existing layout)
//! - No new widgets created
//! - No virtualization changes
//! - No animation system yet (direct positioning only)

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::scene::Color;
use halcyon::core::scroll_container::HorizontalScrollLink;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::NodeId;
use halcyon::model::{ColumnId, ColumnModel, ColumnStructureController};
use halcyon::widgets::label::Label;
use halcyon::widgets::list::{List, SlotFactory, demo::VirtualizedSlot};
use halcyon::widgets::list_state::SelectionMode;
use halcyon::widgets::list_view::{
    ColumnContentWidthSink, ColumnDef, ComputedColumnGeometry, ListView,
    ListViewBodyContentAdapter, ListViewBodySeparators, ListViewContentContainer,
    ListViewFooterContainer, ListViewHeaderContainer,
};
use halcyon::widgets::scroll_area::ScrollArea;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const HEADER_HEIGHT: f32 = 40.0;
const FOOTER_HEIGHT: f32 = 32.0;
const ITEM_HEIGHT: f32 = 28.0;
const ITEM_COUNT: usize = 200;
const INITIAL_WIDTH: f32 = 800.0;
const INITIAL_HEIGHT: f32 = 600.0;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== Stage 42D: Column Geometry Invalidation on Layout Resize Demo ===");
    println!();
    println!("What to verify:");
    println!("  1. Header shows column labels: Name, Status, Description, Timestamp");
    println!("  2. Body shows per-column cell content (e.g., 'R0 / Name')");
    println!("  3. Header (blue) stays fixed during vertical scroll");
    println!("  4. Footer (green) stays fixed at bottom");
    println!("  5. Body rows scroll independently");
    println!("  6. Column separators align across header/body/footer");
    println!();
    println!("Stage 42D Fixes (Geometry Invalidation on Resize):");
    println!("  7. Window resize does NOT cause separator teleporting");
    println!("  8. First drag after window resize works immediately");
    println!("  9. Active separator never jumps to old window edge");
    println!("  10. Separators stay pixel-aligned across all zones");
    println!("  11. Repeated window resizes don't cause stale geometry");
    println!("====================================================================");

    let app = App::new(AppConfig::new("ListView Demo").with_size(INITIAL_WIDTH, INITIAL_HEIGHT));
    app.run(ListViewDemo::new());
}

struct ListViewDemo {
    built: bool,
    placeholder: Label,
    /// Stage 44: NodeId of the ListView for directive polling.
    list_view_id: Option<NodeId>,
    /// ScrollArea NodeId for invalidation when horizontal extent changes.
    scroll_area_id: Option<NodeId>,
    /// Stage 44: Controller is sole authority for column state.
    column_controller: Option<ColumnStructureController>,
}

impl ListViewDemo {
    fn new() -> Self {
        Self {
            built: false,
            placeholder: Label::new(""),
            list_view_id: None,
            scroll_area_id: None,
            column_controller: None,
        }
    }
}

impl Screen for ListViewDemo {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;

        // Column definitions: 4 columns with header labels
        let columns = vec![
            ColumnDef::new(1, 120.0, "Name"),
            ColumnDef::new(2, 80.0, "Status"),
            ColumnDef::new(3, 200.0, "Description"),
            ColumnDef::new(4, 150.0, "Timestamp"),
        ];

        // Stage 44: Create controller from initial columns.
        // Controller is sole authority for column state.
        let controller_columns: Vec<ColumnModel> = columns
            .iter()
            .map(|def| ColumnModel::new(def.id, def.width))
            .collect();
        self.column_controller = Some(ColumnStructureController::new(controller_columns));

        // =====================================================================
        // Widget tree structure:
        //
        // ListView (root)
        // ├── ListViewHeaderContainer [slot 0]
        // ├── ListViewContentContainer [slot 1] (vertical clip only)
        // │   └── ScrollArea (real tree node - scroll authority)
        // │       └── ListViewBodyContentAdapter (extent authority)
        // │           ├── ListViewBodySeparators (separator rendering in scroll space)
        // │           └── List
        // └── ListViewFooterContainer [slot 2]
        //
        // Deferred wiring pattern:
        //   1. Create widgets with placeholders
        //   2. Mount to tree (get NodeIds)
        //   3. Wire NodeIds via wire_* methods
        //   4. Sealing happens automatically on first layout
        //
        // Key architectural points:
        // - ScrollArea is a REAL TREE NODE (not embedded)
        // - This allows scroll routing (wheel, keyboard) to work correctly
        // - BodyContentAdapter reports horizontal extent via LayoutResult.content_size
        // - BodySeparators is INSIDE ScrollArea transform, so separators scroll with content
        // =====================================================================

        // --- 1. Create ListView (placeholder wiring, will be wired after mount) ---
        // Stage 44: h_scroll_offset removed from ListView; ScrollArea handles horizontal scrolling.
        let mut list_view = ListView::new(HEADER_HEIGHT, FOOTER_HEIGHT);
        list_view.set_columns(columns);

        let list_view_id = cx.mount_child(Box::new(list_view));
        // Stage 44: Save list_view_id for directive polling in handle_input.
        self.list_view_id = Some(list_view_id);

        // --- 2. Create and mount header container ---
        let header = ListViewHeaderContainer::new(HEADER_HEIGHT)
            .with_background(Color::rgba(0.19, 0.25, 0.38, 1.0)) // #304060
            .with_separator_color(Color::rgba(0.5, 0.5, 0.6, 0.8));
        let header_id = cx.tree.add_child(list_view_id, Box::new(header), None, 0);

        // --- 3. Create ContentContainer (vertical clip only) ---
        //
        // ContentContainer provides:
        // - Hard clip boundary for body rect (vertical clip)
        //
        // Separators are NOT rendered here. They are rendered by ListViewBodySeparators
        // inside ScrollArea's transform space, so they scroll with content.
        //
        // ScrollArea is a REAL TREE NODE child (not embedded), so event routing works.
        let content_container = ListViewContentContainer::new();
        let content_container_id =
            cx.tree
                .add_child(list_view_id, Box::new(content_container), None, 1);

        // --- 4. Create ScrollArea as tree child of ContentContainer ---
        //
        // ScrollArea is the scroll authority. It is a REAL TREE NODE so:
        // - Hit-testing finds it in the path
        // - Wheel/keyboard events route to it correctly
        // - Focus can land on scrollable nodes
        let scroll_area = ScrollArea::new_unwired()
            .enable_horizontal_scrollbar(true)
            .enable_vertical_scrollbar(true);
        let scroll_area_id =
            cx.tree
                .add_child(content_container_id, Box::new(scroll_area), None, 0);
        // Store scroll_area_id for invalidation when horizontal extent changes.
        self.scroll_area_id = Some(scroll_area_id);

        // Create horizontal scroll link for header/footer visual alignment.
        // The link propagates scroll OFFSET (not extent) for paint alignment.
        let horizontal_scroll_link = HorizontalScrollLink::new();

        // --- 5. Create BodyContentAdapter as tree child of ScrollArea ---
        //
        // Adapter is the IMMEDIATE CONTENT of ScrollArea.
        // It reports horizontal extent via LayoutResult.content_size.width.
        // This is the correct scroll contract: content reports extent, ScrollArea scrolls.
        let adapter =
            ListViewBodyContentAdapter::new().with_background(Color::rgba(0.12, 0.12, 0.14, 1.0)); // Dark grey body background
        let adapter_id = cx
            .tree
            .add_child(scroll_area_id, Box::new(adapter), None, 0);

        // --- 6. Create shared geometry and separators ---
        // Stage 41: Create shared geometry holder for body columnization.
        // This is updated by ListView::layout() and read by VirtualizedSlot::paint().
        let shared_column_geometry = Rc::new(RefCell::new(ComputedColumnGeometry::default()));

        // Phase 3: Create shared column width sink for slot → ListView feedback.
        // Slots report rendered cell widths to this sink during paint.
        // ListView consumes these reports during layout to compute auto-size widths.
        let shared_width_sink = Rc::new(RefCell::new(ColumnContentWidthSink::new()));

        // --- 6a. Create BodySeparators inside Adapter (in scroll space) ---
        //
        // Separators are INSIDE ScrollArea transform, so they scroll with content.
        // This is a sibling of List, child of Adapter.
        let body_separators =
            ListViewBodySeparators::new().with_separator_color(Color::rgba(0.4, 0.4, 0.5, 0.6));
        let body_separators_id = cx
            .tree
            .add_child(adapter_id, Box::new(body_separators), None, 0);

        // --- 6b. Create and mount List inside Adapter ---
        let mut list = List::new(SelectionMode::Multi);
        list.set_item_count(ITEM_COUNT);
        list.set_item_height(ITEM_HEIGHT);

        // Stage 41 + Phase 3: Slot factory captures shared geometry and width sink.
        let geom_for_factory = Rc::clone(&shared_column_geometry);
        let sink_for_factory = Rc::clone(&shared_width_sink);
        let slot_factory: SlotFactory = Rc::new(move |slot_idx, height| {
            let mut slot = VirtualizedSlot::new(slot_idx, height);
            slot.set_column_geometry_source(Rc::clone(&geom_for_factory));
            slot.set_column_width_sink(Rc::clone(&sink_for_factory));
            Box::new(slot)
        });
        list.set_slot_factory(slot_factory);

        // List is a tree child of Adapter (sibling of BodySeparators).
        let list_id = cx.tree.add_child(adapter_id, Box::new(list), None, 1);

        // --- 7. Create and mount footer container ---
        let footer = ListViewFooterContainer::new(FOOTER_HEIGHT)
            .with_background(Color::rgba(0.19, 0.25, 0.19, 1.0)) // #304030
            .with_separator_color(Color::rgba(0.5, 0.6, 0.5, 0.8));
        let footer_id = cx.tree.add_child(list_view_id, Box::new(footer), None, 2);

        // --- 8. Wire up all the NodeId references (deferred wiring phase) ---
        // RFC-HAL-154: Deferred wiring phase — NodeIds exist, layout not started

        // Wire ScrollArea content to Adapter.
        if let Some(node) = cx.tree.node_mut(scroll_area_id) {
            if let Some(scroll_area) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                scroll_area.wire_content(adapter_id);
                // Wire horizontal scroll link for header/footer alignment.
                scroll_area.set_horizontal_scroll_link(horizontal_scroll_link.clone());
            }
        }

        // Wire Adapter content to List and BodySeparators.
        if let Some(node) = cx.tree.node_mut(adapter_id) {
            if let Some(adapter) = node
                .widget
                .as_any_mut()
                .downcast_mut::<ListViewBodyContentAdapter>()
            {
                adapter.wire_list_content(list_id);
                adapter.wire_body_separators(body_separators_id);
            }
        }

        // Wire BodySeparators with column geometry source.
        if let Some(node) = cx.tree.node_mut(body_separators_id) {
            if let Some(separators) = node
                .widget
                .as_any_mut()
                .downcast_mut::<ListViewBodySeparators>()
            {
                separators.wire_column_geometry_source(Rc::clone(&shared_column_geometry));
            }
        }

        // Wire ContentContainer to ScrollArea.
        if let Some(node) = cx.tree.node_mut(content_container_id) {
            if let Some(container) = node
                .widget
                .as_any_mut()
                .downcast_mut::<ListViewContentContainer>()
            {
                container.wire_scroll_area(scroll_area_id);
            }
        }

        // RFC-HAL-154: Wire List.node_id for dynamic slot creation
        if let Some(node) = cx.tree.node_mut(list_id) {
            if let Some(l) = node.widget.as_any_mut().downcast_mut::<List>() {
                l.wire_self_node_id(list_id);
            }
        }

        // Wire ListView header/content/footer/adapter references + geometry sink + width sink
        if let Some(node) = cx.tree.node_mut(list_view_id) {
            if let Some(lv) = node.widget.as_any_mut().downcast_mut::<ListView>() {
                lv.wire_header(header_id);
                lv.wire_content(content_container_id);
                lv.wire_footer(footer_id);
                lv.wire_body_content_adapter(adapter_id);
                // Stage 41: Wire external geometry sink for body columnization.
                lv.set_external_geometry_sink(Rc::clone(&shared_column_geometry));
                // Phase 3: Wire column width sink for slot → ListView feedback.
                lv.set_column_width_sink(Rc::clone(&shared_width_sink));
            }
        }

        // Stage 42B: Wire shared geometry source to header.
        // INV-LV-42B-GEOM-2: Header reads from the SAME geometry as body slots.
        // Wire horizontal scroll link for body alignment.
        if let Some(node) = cx.tree.node_mut(header_id) {
            if let Some(header) = node
                .widget
                .as_any_mut()
                .downcast_mut::<ListViewHeaderContainer>()
            {
                header.wire_column_geometry_source(Rc::clone(&shared_column_geometry));
                header.wire_horizontal_scroll_link(horizontal_scroll_link.clone());
            }
        }

        // Stage 42B: Wire shared geometry source to footer.
        // INV-LV-42B-GEOM-2: Footer reads from the SAME geometry as body slots.
        // Wire horizontal scroll link for body alignment.
        if let Some(node) = cx.tree.node_mut(footer_id) {
            if let Some(footer) = node
                .widget
                .as_any_mut()
                .downcast_mut::<ListViewFooterContainer>()
            {
                footer.wire_column_geometry_source(Rc::clone(&shared_column_geometry));
                footer.wire_horizontal_scroll_link(horizontal_scroll_link.clone());
            }
        }

        tracing::info!(
            "Built: ListView={:?}, header={:?}, content={:?}, scroll_area={:?}, adapter={:?}, separators={:?}, list={:?}, footer={:?}",
            list_view_id,
            header_id,
            content_container_id,
            scroll_area_id,
            adapter_id,
            body_separators_id,
            list_id,
            footer_id
        );

        &mut self.placeholder
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        // Post-route flush: Apply pending column actions (e.g., auto-size).
        // This runs AFTER widget routing, before build_scene, so changes apply same-frame.
        let Some(list_view_id) = self.list_view_id else {
            return;
        };
        let Some(controller) = self.column_controller.as_mut() else {
            return;
        };
        let Some(tree) = cx.tree.as_mut() else {
            return;
        };

        // INV-LV-ACTION-COMMIT-1:
        // All PendingColumnAction MUST be converted and applied
        // at the same structural commit point as resize directives.
        //
        // Phase 1: Column Width Authority Repair
        // - take_pending_column_action() now returns Vec<ColumnStructureDirective>
        // - Bulk actions (AutoSizeAll, ResetWidths) emit one directive per column
        // - All directives are applied to controller, then ListView syncs from model

        // Extract data in a scope to release node borrow before tree operations
        let (directives, defs_snapshot) = {
            let Some(node) = tree.node_mut(list_view_id) else {
                return;
            };
            let Some(lv) = node.widget.as_any_mut().downcast_mut::<ListView>() else {
                return;
            };
            let directives = lv.take_pending_column_action();
            let defs_snapshot = if !directives.is_empty() {
                Some(lv.columns().to_vec())
            } else {
                None
            };
            (directives, defs_snapshot)
        }; // node borrow ends here

        if let Some(mut defs) = defs_snapshot {
            for directive in directives {
                controller.apply_directive(directive);
            }

            let model_map: HashMap<ColumnId, &ColumnModel> =
                controller.columns().iter().map(|m| (m.id, m)).collect();

            for def in &mut defs {
                if let Some(model) = model_map.get(&def.id) {
                    def.width = model.width;
                    def.visible = model.visible;
                }
            }

            // Mark layout dirty BEFORE re-borrowing to set columns.
            // This ensures ScrollArea recalculates metrics on the new extent.
            tree.mark_layout_dirty(list_view_id);
            // Mark ScrollArea dirty to force recalculation of scroll metrics.
            // Without this, ScrollArea may be cached and won't update scrollbar visibility.
            if let Some(scroll_area_id) = self.scroll_area_id {
                tree.mark_layout_dirty(scroll_area_id);
            }

            // Re-borrow to set columns
            if let Some(node) = tree.node_mut(list_view_id) {
                if let Some(lv) = node.widget.as_any_mut().downcast_mut::<ListView>() {
                    lv.set_columns(defs);
                }
            }
        }
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        // Stage 44: Poll ListView for pending resize directive.
        // This runs BEFORE widget routing (we return false to let widgets handle events first).
        // Directives produced in the previous event's routing are polled here.
        //
        // Note: The directive is produced when the user releases the resize drag.
        // We poll on every input event; if there's a directive from a previous event, we apply it.
        let Some(list_view_id) = self.list_view_id else {
            return false;
        };
        let Some(controller) = self.column_controller.as_mut() else {
            return false;
        };
        let Some(tree) = cx.tree.as_mut() else {
            return false;
        };

        // Extract data in a scope to release node borrow before tree operations
        let (pending, defs_snapshot) = {
            let Some(node) = tree.node_mut(list_view_id) else {
                return false;
            };
            let Some(lv) = node.widget.as_any_mut().downcast_mut::<ListView>() else {
                return false;
            };
            let pending = lv.take_pending_resize_directive();
            let defs_snapshot = if pending.is_some() {
                Some(lv.columns().to_vec())
            } else {
                None
            };
            (pending, defs_snapshot)
        }; // node borrow ends here

        if let (Some(directive), Some(mut defs)) = (pending, defs_snapshot) {
            // =================================================================
            // Stage 44 Patch-Sync Invariants (BINDING)
            // =================================================================
            //
            // FORBID-PATCH-1: Rebuilding ColumnDef labels during resize.
            //   Labels are host-owned; resize directives contain width only.
            //
            // FORBID-PATCH-2: Replacing Vec<ColumnDef> with freshly constructed labels.
            //   This would discard host-provided header text.
            //
            // ALLOW-PATCH-1: Mutating width + visibility fields only.
            //   All other ColumnDef fields (id, label) are read-only during sync.
            //
            // =================================================================

            // Apply directive to controller
            controller.apply_directive(directive);

            // Build O(1) lookup map from controller state
            let model_map: HashMap<ColumnId, &ColumnModel> =
                controller.columns().iter().map(|m| (m.id, m)).collect();

            // Patch widths & visibility ONLY (preserves labels) — O(n)
            for def in &mut defs {
                if let Some(model) = model_map.get(&def.id) {
                    def.width = model.width;
                    def.visible = model.visible;
                    // FORBID: def.label = ...; — labels are host-owned
                }
            }

            // Mark layout dirty BEFORE re-borrowing to set columns.
            // This ensures ScrollArea recalculates metrics on the new extent.
            tree.mark_layout_dirty(list_view_id);
            // Mark ScrollArea dirty to force recalculation of scroll metrics.
            // Without this, ScrollArea may be cached and won't update scrollbar visibility.
            if let Some(scroll_area_id) = self.scroll_area_id {
                tree.mark_layout_dirty(scroll_area_id);
            }

            // Re-borrow to set columns
            if let Some(node) = tree.node_mut(list_view_id) {
                if let Some(lv) = node.widget.as_any_mut().downcast_mut::<ListView>() {
                    lv.set_columns(defs);
                }
            }
        }

        false // Don't consume event, let it propagate to widget tree
    }

    fn mark_rebuild(&mut self) {}
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}
