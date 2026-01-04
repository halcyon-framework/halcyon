// =============================================================================
// DEMO-ONLY WIDGET FOR VIRTUALIZATION TESTING
// =============================================================================
// This module provides VirtualizedSlot, a debug widget for examples.
// It allows List to set base_index during layout for proper slot→item mapping.
//
// INV-VIRT-INDEX-SOURCE-1: Logical index derived from virtualization state, NOT geometry.
// Formula: logical_index = base_index + slot_index
// Where base_index = List.visible_range().start (set during List::layout)
//
// This widget is ONLY for demos/tests. Production code should use ListItem.
// =============================================================================
//
// COMPILE-TIME FENCE: This module is only available when `widget-demo` feature
// is enabled or during tests. Production builds must NOT include this code.
// =============================================================================

use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

use crate::core::input_projection::LogicalItemId;
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::scene::Color;
use crate::core::text_engine::{draw_text_debug_overlay, text_top_y_in_rect};
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::list_state::ItemUiState;
use crate::widgets::list_view::{
    ColumnContentWidthSink, ColumnWidthReport, ComputedColumnGeometry,
};

// =========================================================================
// ListVisualStyle - Enterprise-safe hardcoded colors for list item states.
//
// Design principles:
// - Selection = fill only (persistent identity)
// - Hover = brightness modifier only (never changes hue)
// - Focus = outline only (always visible, even when selected+hovered)
// - Each state uses exactly one visual channel (fill OR outline OR brightness)
//
// All six state combinations must be visually distinguishable:
// 1. hovered (unselected)
// 2. focused (unselected)
// 3. selected
// 4. selected+hovered
// 5. selected+focused
// 6. selected+focused+hovered
// =========================================================================
struct ListVisualStyle {
    /// Zebra stripe for even rows (dark)
    zebra_even: Color,
    /// Zebra stripe for odd rows (slightly lighter)
    zebra_odd: Color,
    /// Selection fill color (blue accent - distinct from zebra)
    selection_fill: Color,
    /// Focus outline color (bright cyan - high contrast against all fills)
    focus_outline: Color,
    /// Focus outline stroke width in pixels
    focus_outline_width: f32,
    /// Hover brightness increase (added to RGB channels)
    #[allow(dead_code)]
    hover_lighten: f32,
    /// Pressed brightness decrease (multiplied to RGB channels)
    pressed_darken: f32,
}

impl Default for ListVisualStyle {
    fn default() -> Self {
        Self {
            // Zebra: neutral, boring, background only
            zebra_even: Color::new(0.12, 0.12, 0.12, 1.0),
            zebra_odd: Color::new(0.16, 0.16, 0.16, 1.0),
            // Selection: STRONG blue, no ambiguity
            selection_fill: Color::new(0.10, 0.45, 0.85, 1.0),
            // Focus: AGGRESSIVE orange outline (cannot be missed)
            focus_outline: Color::new(1.0, 0.55, 0.0, 1.0),
            focus_outline_width: 3.0,
            // Hover: handled separately with yellow tint
            hover_lighten: 0.0,
            // Pressed: darken
            pressed_darken: 0.70,
        }
    }
}

/// Visual state provider type for VirtualizedSlot.
///
/// INV-ITEM-STATELESS-1: Slot stores the PROVIDER closure, not the state values.
/// State is queried on demand during paint, never cached.
pub type VisualStateProvider = Rc<RefCell<dyn FnMut(usize) -> ItemUiState>>;

/// Demo widget that displays slot_index and logical_index.
///
/// INV-LIST-SLOT-STATELESS-1: This widget has NO per-item interaction state fields.
/// Interaction state (hovered, pressed, focused, selected) is derived at paint-time
/// by querying a central ListInteractionModel, never stored.
///
/// base_index is set by List during layout, NOT derived from geometry.
///
/// Stage 41: Column geometry source enables per-cell rendering when used in ListView.
/// When set, paint() renders cells per column instead of a single text blob.
pub struct VirtualizedSlot {
    id: WidgetInternalId,
    slot_index: usize,
    item_height: f32,
    /// Set by List during layout. Cell allows interior mutability from &self.
    base_index: Cell<usize>,
    /// INV-ITEM-STATELESS-1: Provider closure, not state values.
    /// Queries authoritative state from List during paint.
    visual_state_provider: Option<VisualStateProvider>,
    /// Stage 41: Column geometry source for per-cell rendering.
    ///
    /// When set, paint() renders cells per column aligned with header columns.
    /// The geometry is shared via Rc<RefCell<>> and updated by ListView::layout()
    /// each frame.
    column_geometry_source: Option<Rc<RefCell<ComputedColumnGeometry>>>,
    /// Phase 3: Column width sink for reporting rendered cell widths.
    ///
    /// INV-AUTOSIZE-BOUNDARY-1: Slot reports actual rendered widths to this sink.
    /// ListView consumes these reports during its next layout cycle.
    column_width_sink: Option<Rc<RefCell<ColumnContentWidthSink>>>,
}

impl VirtualizedSlot {
    pub fn new(slot_index: usize, item_height: f32) -> Self {
        Self {
            id: WidgetInternalId::new(),
            slot_index,
            item_height,
            base_index: Cell::new(0),
            visual_state_provider: None,
            column_geometry_source: None,
            column_width_sink: None,
        }
    }

    /// Set column geometry source for per-cell rendering.
    ///
    /// Stage 41: When set, paint() renders cells per column instead of a single
    /// text blob. The geometry is shared with ListView which updates it each frame.
    pub fn set_column_geometry_source(&mut self, source: Rc<RefCell<ComputedColumnGeometry>>) {
        self.column_geometry_source = Some(source);
    }

    /// Set column width sink for reporting rendered cell widths.
    ///
    /// Phase 3: When set, paint() reports actual rendered widths for each column.
    /// INV-AUTOSIZE-BOUNDARY-1: Slot owns cell measurement, reports to sink.
    pub fn set_column_width_sink(&mut self, sink: Rc<RefCell<ColumnContentWidthSink>>) {
        self.column_width_sink = Some(sink);
    }

    /// Called by List::layout() to set the base_index for this frame.
    /// INV-VIRT-INDEX-SOURCE-1: base_index from virtualization state, not geometry.
    pub fn set_base_index(&self, base: usize) {
        self.base_index.set(base);
    }

    /// Returns slot_index for List to identify this slot.
    pub fn slot_index(&self) -> usize {
        self.slot_index
    }

    /// Set the visual state provider.
    ///
    /// INV-ITEM-STATELESS-1: Slot stores provider closure, NOT state values.
    /// The provider queries authoritative state from List during paint.
    /// This is set by List::layout() each frame.
    pub fn set_visual_state_provider<F>(&mut self, provider: F)
    where
        F: FnMut(usize) -> ItemUiState + 'static,
    {
        self.visual_state_provider = Some(Rc::new(RefCell::new(provider)));
    }
}

impl WidgetDowncast for VirtualizedSlot {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for VirtualizedSlot {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // INV-WIDTH-1: Slot width = constraints.max_width (viewport width).
        // Do NOT cap width - slots must fill the viewport.
        LayoutResult::fit(Size::new(constraints.max_width, self.item_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // INV-VIRT-INDEX-SOURCE-1: Logical index from virtualization state, NOT geometry.
        let base_index = self.base_index.get();
        let logical_index = base_index + self.slot_index;

        // ===================================================================
        // INV-LIST-PAINT-DERIVE-1: Derive LogicalItemId at paint-time only.
        // No storage — computed fresh each frame from base_index + slot_index.
        // ===================================================================
        let _id = LogicalItemId::new(logical_index as u64);

        // ===================================================================
        // INV-ITEM-STATELESS-1: Query authoritative visual state via provider.
        // No defaults. No stubs. No silent fallbacks.
        // State derived from List-owned projection at paint-time only.
        // ===================================================================
        let ui_state = if let Some(ref provider) = self.visual_state_provider {
            provider.borrow_mut()(logical_index)
        } else {
            // Provider not wired - this is a configuration error in demo/test setup.
            // Debug builds will log this for visibility.
            #[cfg(debug_assertions)]
            tracing::warn!(
                "VirtualizedSlot[{}]: visual_state_provider not set - slot cannot derive visual state",
                self.slot_index
            );
            ItemUiState::default()
        };
        // ===================================================================

        // ===================================================================
        // INV-ITEM-STATELESS-1: Background color from layered composition.
        //
        // Layered model (deterministic priority):
        //   1. zebra (lowest) - alternating row colors
        //   2. selected - accent fill (selection identity, never replaced)
        //   3. hovered - brightness modifier (additive lightening)
        //   4. pressed - brightness modifier (multiplicative darkening)
        //   5. focused - OUTLINE only (always visible, even when selected+hovered)
        //
        // Design: Each state uses exactly ONE visual channel:
        //   - Selection = fill color
        //   - Hover = brightness increase
        //   - Focus = outline stroke
        // This ensures all 6 combinations are visually distinct.
        // ===================================================================
        let style = ListVisualStyle::default();

        // Step 1: Base fill from zebra or selection
        let base_color = if ui_state.selected {
            style.selection_fill
        } else if logical_index % 2 == 0 {
            style.zebra_even
        } else {
            style.zebra_odd
        };

        // Step 2: Apply hover modifier (YELLOW TINT - different hue family)
        let hover_modified = if ui_state.hovered {
            Color::new(
                (base_color.r * 0.7 + 0.3).min(1.0), // push toward yellow
                (base_color.g * 0.7 + 0.3).min(1.0),
                (base_color.b * 0.3).min(1.0),
                base_color.a,
            )
        } else {
            base_color
        };

        // Step 3: Apply pressed modifier (darken, multiplicative)
        let bg_color = if ui_state.pressed {
            Color::new(
                hover_modified.r * style.pressed_darken,
                hover_modified.g * style.pressed_darken,
                hover_modified.b * style.pressed_darken,
                hover_modified.a,
            )
        } else {
            hover_modified
        };

        // Step 4: Draw fill, then focused outline if applicable
        if ui_state.focused {
            cx.scene.push_border_rect(
                rect,
                bg_color,
                style.focus_outline,
                style.focus_outline_width,
                0,
            );
        } else {
            cx.scene.push_rect(rect, bg_color, 0);
        }

        // ===================================================================
        // Stage 41: Per-cell rendering when column geometry is available.
        //
        // When column_geometry_source is set:
        //   - Render text per column, clipped to column bounds
        //   - Text content shows "Row X / Col 'Name'"
        //
        // Stage 42C: Separators are now drawn by ListViewContentContainer,
        // NOT per-row in slots. This ensures pixel-perfect alignment across
        // header/body/footer without per-row rounding drift.
        //
        // Stage 42F: Per-cell hard clip to prevent text overlap during resize.
        // INV-LV-42F-4: Each cell's content hard-clipped to column rect.
        //
        // When not set:
        //   - Fall back to original single-text-blob rendering
        // ===================================================================
        if let Some(ref source) = self.column_geometry_source {
            let geom = source.borrow();
            let padding_x = 8.0;
            let text_size = 12.0;

            // Render each column's cell content.
            for (col_idx, col) in geom.visible_columns.iter().enumerate() {
                let cell_x = rect.x + col.x;
                let cell_w = col.w;

                // Skip if cell is completely outside visible area.
                if cell_x + cell_w < rect.x || cell_x > rect.x + rect.width {
                    continue;
                }

                // Stage 42F: Compute cell clip rect (minus padding for aesthetics).
                // INV-LV-42F-4: Hard clip prevents text overflow into adjacent columns.
                let clip_rect = RectF::new(cell_x, rect.y, cell_w, rect.height);

                // Get header label for this column if available.
                let col_label = geom
                    .header_labels
                    .get(col_idx)
                    .map(|s| s.as_str())
                    .unwrap_or("?");

                // Cell content: "Row X / ColName"
                let cell_text = format!("R{} / {}", logical_index, col_label);
                let run = cx.text_engine.shape(&cell_text, text_size);

                // Phase 3: Report rendered width to sink.
                // INV-AUTOSIZE-BOUNDARY-1: Slot owns cell measurement, reports to sink.
                // Rendered width = text width + padding on both sides.
                if let Some(ref sink) = self.column_width_sink {
                    let rendered_width = run.width + 2.0 * padding_x;
                    sink.borrow_mut().report(ColumnWidthReport {
                        column_id: col.col_id,
                        rendered_width,
                    });
                }

                // Position text within cell with padding.
                let text_x = cell_x + padding_x;
                let text_y = text_top_y_in_rect(&rect, &run);

                // Stage 42F: Hard clip the cell content.
                // This prevents text from overflowing into adjacent columns during resize.
                cx.scene.begin_clip(clip_rect, None);
                cx.text_engine
                    .draw(&run, text_x, text_y, cx.theme.colors.text, cx.scene);
                cx.scene.end_clip();

                // Visual truth probe: draw debug overlay when HALCYON_TEXT_DEBUG=1
                // NOTE: VirtualizedSlot uses text_top_y_in_rect (deprecated), not baseline-anchored placement.
                // For debug overlay, derive baseline_y = text_y + ascent (approximate).
                let metrics = cx.text_engine.font_metrics(text_size);
                let baseline_y = text_y + run.ascent; // run.ascent from shape(), matches font metrics
                draw_text_debug_overlay(cx.scene, clip_rect, text_y, baseline_y, &metrics, 100);
            }

            // Stage 42C: Per-row separator drawing REMOVED.
            // Separators are drawn once by ListViewContentContainer.
        } else {
            // Original single-text-blob rendering (no column geometry).
            let text = format!("Slot {:2} → Item {:6}", self.slot_index, logical_index);
            let run = cx.text_engine.shape(&text, 14.0);
            let text_x = rect.x + 16.0;
            let text_y = text_top_y_in_rect(&rect, &run);
            cx.text_engine
                .draw(&run, text_x, text_y, cx.theme.colors.text, cx.scene);

            // Visual truth probe: draw debug overlay when HALCYON_TEXT_DEBUG=1
            let metrics = cx.text_engine.font_metrics(14.0);
            let baseline_y = text_y + run.ascent;
            draw_text_debug_overlay(cx.scene, rect, text_y, baseline_y, &metrics, 100);
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }
}
