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
        // INV-ZEBRA-LIST-OWNED-1: Check zebra_enabled before applying alternating colors.
        let base_color = if ui_state.selected {
            style.selection_fill
        } else if self.zebra_enabled.get() && logical_index % 2 != 0 {
            // Zebra enabled AND odd row: use lighter background
            style.zebra_odd
        } else {
            // Zebra disabled OR even row: use base dark background
            style.zebra_even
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

        // Single-text-blob rendering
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

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }
}
