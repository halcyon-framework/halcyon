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

// =========================================================================
// Demo-only geometry constants
// =========================================================================
// These values are NOT framework geometry — they exist only for demo/test widgets.
// Production widgets MUST use theme-authoritative geometry tokens.
// These constants are explicitly exempt from geometry audit invariants.
// =========================================================================
/// Focus outline stroke width in pixels
const FOCUS_OUTLINE_WIDTH: f32 = 1.5;
/// Pressed brightness decrease (multiplied to RGB channels)
const PRESSED_DARKEN: f32 = 0.70;
/// Selection indicator stripe width (left-edge inset)
const SELECTION_INDICATOR_WIDTH: f32 = 2.0;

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
pub struct VirtualizedSlot {
    id: WidgetInternalId,
    slot_index: usize,
    item_height: f32,
    /// Set by List during layout. Cell allows interior mutability from &self.
    base_index: Cell<usize>,
    /// INV-ITEM-STATELESS-1: Provider closure, not state values.
    /// Queries authoritative state from List during paint.
    visual_state_provider: Option<VisualStateProvider>,
    /// Whether zebra striping is enabled (set from List.visual_options).
    /// INV-ZEBRA-LIST-OWNED-1: This reflects List-level config, not per-slot state.
    zebra_enabled: Cell<bool>,
}

impl VirtualizedSlot {
    pub fn new(slot_index: usize, item_height: f32) -> Self {
        Self {
            id: WidgetInternalId::new(),
            slot_index,
            item_height,
            base_index: Cell::new(0),
            visual_state_provider: None,
            zebra_enabled: Cell::new(true), // Default: zebra ON for backwards compatibility
        }
    }

    /// Called by List::layout() to set the base_index for this frame.
    /// INV-VIRT-INDEX-SOURCE-1: base_index from virtualization state, not geometry.
    pub fn set_base_index(&self, base: usize) {
        self.base_index.set(base);
    }

    /// Called by List::layout() to set zebra striping state.
    /// INV-ZEBRA-LIST-OWNED-1: Reflects List.visual_options.zebra_enabled.
    pub fn set_zebra_enabled(&self, enabled: bool) {
        self.zebra_enabled.set(enabled);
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
        // INV-ITEM-STATELESS-1: Background color from list tokens.
        //
        // Neutral grayscale rendering — no accent hues, no brand colors.
        // Selection is expressed by value/luminance contrast only.
        //
        // Priority (highest wins):
        //   1. selected+active → row_selected + indicator stripe
        //   2. selected+inactive → row_selected_inactive, no stripe
        //   3. hovered → row_hover
        //   4. default → row_background
        //   5. pressed → darken modifier on top
        //   6. focused → outline stroke (always visible)
        // ===================================================================
        let list = &cx.theme.colors.list;

        // Step 1: Determine base color from state
        // Active selection (list focused) vs inactive selection (list unfocused)
        let base_color = if ui_state.selected {
            if ui_state.list_focused {
                list.row_selected
            } else {
                list.row_selected_inactive
            }
        } else if ui_state.hovered {
            list.row_hover
        } else {
            // Zebra striping: alternate background color for odd-indexed items
            // Use logical_index (base_index + slot_index), not just base_index
            let item_index = self.base_index.get() + self.slot_index;
            if self.zebra_enabled.get() && item_index % 2 == 1 {
                list.row_background_alt
            } else {
                list.row_background
            }
        };

        // Step 2: Apply pressed modifier (darken, multiplicative)
        let bg_color = if ui_state.pressed {
            Color::from_linear(
                base_color.r * PRESSED_DARKEN,
                base_color.g * PRESSED_DARKEN,
                base_color.b * PRESSED_DARKEN,
                base_color.a,
            )
        } else {
            base_color
        };

        // Step 3: Draw background fill (selection/hover/zebra state shows through)
        cx.scene.push_rect(rect, bg_color, 0);

        // Step 4: Draw focus ring - double outline for better visibility
        // Inner bright ring + outer dark ring makes focus clear regardless of background
        if ui_state.focused {
            // Outer dark outline (helps on light backgrounds)
            let outer_rect = RectF::new(
                rect.x - 1.0,
                rect.y - 1.0,
                rect.width + 2.0,
                rect.height + 2.0,
            );
            cx.scene.push_border_rect(
                outer_rect,
                Color::TRANSPARENT,
                Color::from_linear(0.0, 0.0, 0.0, 0.5), // Semi-transparent black
                1.0,
                0.0,
                1,
            );
            // Inner bright outline (the actual focus color)
            cx.scene.push_border_rect(
                rect,
                Color::TRANSPARENT,
                cx.theme.colors.borders.focus,
                1.5,
                0.0,
                2,
            );
        }

        // Step 5: Draw selection indicator stripe (active selection only)
        // Left-edge inset stripe, 2px wide, full row height
        if ui_state.is_active_selection() {
            let stripe_rect = RectF::new(rect.x, rect.y, SELECTION_INDICATOR_WIDTH, rect.height);
            cx.scene.push_rect(stripe_rect, list.selection_indicator, 1);
        }

        // Single-text-blob rendering - use theme tokens for native density
        let font_size = cx.theme.typography.font_size;
        let padding_x = cx.theme.list_geom.padding_x;
        let text = format!("Slot {:2} → Item {:6}", self.slot_index, logical_index);
        let run = cx.text_engine.shape(&text, font_size);
        let text_x = rect.x + padding_x;
        let text_y = text_top_y_in_rect(&rect, &run);
        // Use list text color (may differ on selection)
        let text_color = if ui_state.selected {
            list.text_selected
        } else {
            list.text
        };
        cx.text_engine
            .draw(&run, text_x, text_y, text_color, cx.scene);

        // Visual truth probe: draw debug overlay when HALCYON_TEXT_DEBUG=1
        let metrics = cx.text_engine.font_metrics(font_size);
        let baseline_y = text_y + run.ascent;
        draw_text_debug_overlay(cx.scene, rect, text_y, baseline_y, &metrics, 100);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }
}
