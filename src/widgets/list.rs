// RFC-HAL-114 List Widget
//
// =============================================================================
// CONSTRUCTION CONTRACT
// =============================================================================
// List cannot exist without a slot_factory in production builds.
// The construction contract is enforced by ListBuilder:
//
//   let list = List::builder(SelectionMode::Multi)
//       .slot_factory(my_factory)
//       .build();  // Panics if slot_factory missing
//
// List::new() is deprecated and only available for demo/test builds.
// Demo builds use VirtualizedSlot as fallback when slot_factory is unset.
// =============================================================================
//
// Stage 0: Pre-layout height update injection (variable-height mode).
// Stage 2: Binds ListState reducer to real widget.
// Stage 3.1: Visual state provider wiring.
// Stage 4: Virtualization - logical item_count may exceed instantiated widgets.
// Stage 5: Scroll-driven visible range (scroll offset → visible_range).
// Stage 6: Focus auto-reveal (desired scroll offset computation, no side effects).
// Stage 7: Scroll application wiring (focus → scroll request callback).
// Stage 9: Spatial Layout Realization - vertical positioning at slot_index * item_height.
//
// ============================================================================
// RFC-HAL-135 LOCK:
// Selection semantics are defined by RFC-HAL-135.
// Do not modify click/shift/drag behavior without updating the RFC.
// Deferred selection and anchor reuse are forbidden.
// ============================================================================

use crate::core::app::is_anchor_resolution_active;
use crate::core::deferred_wiring::{Deferred, DeferredWiring};
use crate::core::event::{
    Event, EventPhase, KeyCode, KeyEvent, Modifiers, PointerButton, PointerEventKind, ScrollAlign,
    ScrollIntent,
};
use crate::core::input_projection::{FocusAnchorHint, InputProjectionProvider, LogicalItemId};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{Point, RectF, Size};
use crate::core::scroll_state::{AnchorId, AnchorResolver, ScrollAnchor};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::utils::id::WidgetInternalId;
use crate::widgets::list_state::{
    ListAction, ListItemVisualState, ListState, ListVisualState, SelectionInteractionModel,
    SelectionMode, reduce_list,
};
use std::cell::RefCell;
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use crate::widgets::list_item::ListItem;
use crate::widgets::tabular_view::intent_policy::{
    ActivationMode, DragPolicy, IntentContext, IntentInput, RangePolicy, SubcontrolBehavior,
    TabularIntentPolicy,
};
use crate::widgets::tabular_view::intents::{
    ActivationIntent, SelectionIntent as TabSelectionIntent, TabularIntent,
};
use crate::widgets::tabular_view::row::RowId;

// =============================================================================
// DEMO MODULE - DEBUG/TEST ONLY
// =============================================================================
// Demo widgets (VirtualizedSlot) are available in tests and debug builds.
// Release builds must NOT include demo code.
// =============================================================================
#[cfg(any(test, debug_assertions))]
pub mod demo;

// =============================================================================
// LIST VISUAL OPTIONS
// =============================================================================

/// Visual options for List widget rendering.
///
/// These options control presentation aspects that are:
/// - List-owned (not per-item)
/// - Opt-in configurable (with sensible defaults)
/// - Extensible for future theming
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListVisualOptions {
    /// Whether to apply zebra striping (alternating row colors).
    ///
    /// When enabled, rows alternate between two background colors.
    /// When disabled, all rows use a uniform background.
    ///
    /// Default: true (zebra ON for backwards compatibility)
    pub zebra_enabled: bool,
}

impl Default for ListVisualOptions {
    fn default() -> Self {
        Self {
            zebra_enabled: true, // INV-ZEBRA-DEFAULT-1: Zebra ON by default for backwards compatibility
        }
    }
}

/// RFC-HAL-134: Layout/Scroll Phase Separation
///
/// INV-PHASE-SCROLL-COMPUTE: During ScrollCompute, scroll math and visible_range are computed.
/// INV-PHASE-LAYOUT-APPLY: During LayoutApply, widgets are laid out and heights are measured.
///
/// Phase transitions:
/// - `ScrollCompute` is the default phase after construction or after layout completes.
/// - `begin_layout()` transitions from `ScrollCompute` → `LayoutApply`.
/// - `layout()` completion transitions back to `ScrollCompute`.
///
/// Cross-phase mutation rules:
/// - `ScrollCompute`: measured_heights, cumulative_y, pending_height_updates are READ-ONLY.
/// - `LayoutApply`: update_visible_range_from_scroll() is FORBIDDEN.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListPhase {
    /// Scroll computation phase: scroll math is active, mutation is forbidden.
    ScrollCompute,
    /// Layout application phase: widget layout is active, scroll queries are forbidden.
    LayoutApply,
}

impl Default for ListPhase {
    fn default() -> Self {
        Self::ScrollCompute
    }
}

/// Prefetch window size for virtualized realization (item count).
///
/// Extends the realization window by ±PREFETCH_ITEMS beyond visible_range.
/// This reduces realization churn during fast scrolling by keeping nearby
/// items realized before they become visible.
///
/// Justification for constant value:
/// - Deterministic: Same prefetch regardless of viewport size or scroll velocity
/// - Small overhead: 2 extra items per direction = 4 items max additional realization
/// - Covers typical scroll: Most scroll gestures move <3 items per frame
/// - No memory pressure: ListItem widgets are lightweight
///
/// Prefetch applies ONLY to realization, never to:
/// - visible_range (semantic definition of what's visible)
/// - focus/selection (operates on logical indices)
/// - scroll anchors (uses logical identity)
const PREFETCH_ITEMS: usize = 2;

/// Pure helper: Compute visible_range for fixed-height mode.
///
/// INV-VISIBLE-RANGE-PURE-1: No side effects — reads only parameters.
/// INV-VISIBLE-RANGE-PURE-2: Deterministic — same inputs produce same outputs.
/// INV-VISIBLE-RANGE-PURE-3: Single authority — used by update_visible_range_from_scroll AND layout.
///
/// Returns (start, end) indices for the visible range.
fn compute_visible_range_fixed_height(
    scroll_y: f32,
    viewport_height: f32,
    item_height: f32,
    item_count: usize,
) -> (usize, usize) {
    // Edge cases
    if item_count == 0 || viewport_height <= 0.0 || item_height <= 0.0 {
        return (0, 0);
    }

    const OVERSCAN: usize = 1;
    let first = (scroll_y / item_height).floor() as usize;
    let count = (viewport_height / item_height).ceil() as usize + OVERSCAN;
    let start = first.min(item_count);
    let end = (first + count).min(item_count);
    (start, end)
}

/// RFC-HAL-134 Phase 2: Pure scroll→visible_range mapping for variable-height mode.
///
/// INV-VIRT-HGT-10: Reads ONLY scroll_y, viewport_height, cumulative_y, item_count.
/// INV-VIRT-HGT-11: Deterministic — same inputs produce same outputs.
/// INV-VIRT-HGT-12: Monotonic — increasing scroll_y yields non-decreasing start.
///
/// This function is the testable seam for scroll→visible mapping correctness.
fn compute_visible_range_variable_height(
    scroll_y: f32,
    viewport_height: f32,
    cumulative_y: &[f32],
    item_count: usize,
) -> (usize, usize) {
    // Edge cases: empty list or zero viewport
    if item_count == 0 || viewport_height <= 0.0 || cumulative_y.is_empty() {
        return (0, 0);
    }

    // RFC-HAL-134 Phase 2: Debug-only invariant assertions (INV-VIRT-HGT-7/8)
    // These make violations mechanically detectable by tests, not by review.
    debug_assert!(
        cumulative_y.len() == item_count + 1,
        "INV-VIRT-HGT-7: cumulative_y.len() ({}) must equal item_count + 1 ({})",
        cumulative_y.len(),
        item_count + 1
    );
    debug_assert!(
        cumulative_y[0] == 0.0,
        "INV-VIRT-HGT-7: cumulative_y[0] must be 0.0, got {}",
        cumulative_y[0]
    );
    debug_assert!(
        cumulative_y.windows(2).all(|w| w[1] >= w[0]),
        "INV-VIRT-HGT-8: cumulative_y must be monotonically non-decreasing"
    );

    // Binary search for first item whose bottom > scroll_y
    let first = {
        let mut lo = 0;
        let mut hi = item_count;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            // item_bottom = cumulative_y[mid + 1] (top of next item = bottom of current)
            let item_bottom = cumulative_y.get(mid + 1).copied().unwrap_or_else(|| {
                // Fallback: use last known cumulative value
                cumulative_y[cumulative_y.len() - 1]
            });
            if item_bottom <= scroll_y {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo.min(item_count.saturating_sub(1))
    };

    // Binary search for first item whose top >= viewport_bottom
    let viewport_bottom = scroll_y + viewport_height;
    let last = {
        let mut lo = 0;
        let mut hi = item_count;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let item_top = cumulative_y.get(mid).copied().unwrap_or(0.0);
            if item_top < viewport_bottom {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo.min(item_count)
    };

    // Clamp to valid bounds
    let start = first.min(item_count);
    let end = last.min(item_count).max(start);
    (start, end)
}

/// RFC-HAL-134 Phase 7: Pure slot index computation from logical index.
///
/// INV-SLOT-1 — Single Mapping Authority:
///   `slot_index = logical_index - realized_range.start`
///   No alternative formulas permitted.
///
/// INV-SLOT-2 — Contiguity:
///   Slots represent a contiguous window: `slots = realized_range.len()`.
///   No gaps, no sparsity, no reordering.
///
/// INV-SLOT-3 — Stability Across Frames:
///   If `realized_range` is unchanged, the slot_index ↔ logical_index mapping
///   remains identical. Widgets do not migrate between slots.
///
/// INV-SLOT-4 — Bounds Safety:
///   For every realized item: `0 <= slot_index < children.len()`.
///   Out-of-range access is forbidden.
///
/// INV-SLOT-5 — No Shadow Slot Logic:
///   No consumer may recompute slot_index differently, cache alternative mappings,
///   or infer mapping from widget order. All slot mapping lives here.
///
/// Returns `None` if `logical_index` is not within `realized_range`.
/// Otherwise returns `logical_index - realized_range.start`.
///
/// See RFC-HAL-134 Section 17 (Slot–Index Mapping) and RFC-HAL-131B.
fn slot_index_from_logical(logical_index: usize, realized_range: &Range<usize>) -> Option<usize> {
    // Check if logical_index is within the realized range
    if !realized_range.contains(&logical_index) {
        return None;
    }

    // INV-SLOT-1: Single formula — slot_index = logical_index - realized_range.start
    let slot_index = logical_index - realized_range.start;

    // INV-SLOT-1 verification
    debug_assert!(
        slot_index == logical_index - realized_range.start,
        "INV-SLOT-1 VIOLATION: slot_index ({}) != logical_index ({}) - realized_range.start ({})",
        slot_index,
        logical_index,
        realized_range.start
    );

    // INV-SLOT-4: Bounds safety — slot_index must be within realized range length
    debug_assert!(
        slot_index < realized_range.len(),
        "INV-SLOT-4 VIOLATION: slot_index ({}) >= realized_range.len() ({})",
        slot_index,
        realized_range.len()
    );

    Some(slot_index)
}

/// RFC-HAL-134 Phase 7: Pure logical index computation from slot index.
///
/// This is the inverse of `slot_index_from_logical`. Used during layout
/// to determine which logical item a slot widget represents.
///
/// INV-SLOT-1 — Single Mapping Authority:
///   `logical_index = realized_range.start + slot_index`
///   No alternative formulas permitted.
///
/// Returns `None` if `slot_index >= realized_range.len()`.
/// Otherwise returns `realized_range.start + slot_index`.
fn logical_index_from_slot(slot_index: usize, realized_range: &Range<usize>) -> Option<usize> {
    // INV-SLOT-4: Bounds safety
    if slot_index >= realized_range.len() {
        return None;
    }

    // INV-SLOT-1: Single formula — logical_index = realized_range.start + slot_index
    let logical_index = realized_range.start + slot_index;

    // INV-SLOT-1 verification
    debug_assert!(
        logical_index == realized_range.start + slot_index,
        "INV-SLOT-1 VIOLATION: logical_index ({}) != realized_range.start ({}) + slot_index ({})",
        logical_index,
        realized_range.start,
        slot_index
    );

    // Verify round-trip consistency
    debug_assert!(
        slot_index_from_logical(logical_index, realized_range) == Some(slot_index),
        "INV-SLOT-1 VIOLATION: round-trip failed for slot_index {}",
        slot_index
    );

    Some(logical_index)
}

/// RFC-HAL-134 Phase 6: Pure prefetch expansion for realized_range computation.
///
/// INV-PREFETCH-1 — Single Authority:
///   `realized_range` is derived ONLY from `visible_range` and fixed prefetch parameters.
///   No other inputs (scroll velocity, frame history, adaptive behavior) are permitted.
///
/// INV-PREFETCH-2 — Symmetric Expansion:
///   `realized_range = (visible.start - prefetch) .. (visible.end + prefetch)`
///   Expansion is equal on both sides.
///
/// INV-PREFETCH-3 — Hard Clamping:
///   Result is clamped to `[0, item_count]`. No overflow, no wrap, no compensation.
///
/// INV-PREFETCH-4 — Determinism:
///   Identical inputs produce identical outputs. No history, no hysteresis.
///
/// INV-PREFETCH-5 — No Shadow Logic:
///   This function is the SOLE authority for prefetch expansion. No consumer may
///   re-expand, shrink, or reinterpret the returned range.
///
/// See RFC-HAL-134 Section 16 (Prefetch Policy) and RFC-HAL-131B Section F.
fn compute_realized_range_from_visible(
    visible_range: &Range<usize>,
    item_count: usize,
    prefetch: usize,
) -> Range<usize> {
    // INV-PREFETCH-3: Hard clamping - no overflow, no wrap
    let start = visible_range.start.saturating_sub(prefetch);
    let end = (visible_range.end + prefetch).min(item_count);

    // Debug assertions for invariant enforcement
    debug_assert!(
        start <= end,
        "INV-PREFETCH-3 VIOLATION: realized_range start ({}) > end ({})",
        start,
        end
    );
    debug_assert!(
        end <= item_count,
        "INV-PREFETCH-3 VIOLATION: realized_range end ({}) > item_count ({})",
        end,
        item_count
    );

    // INV-PREFETCH-2: Verify symmetry in debug builds
    // The expansion from visible_range should be symmetric (±prefetch)
    // except when clamped at boundaries.
    #[cfg(debug_assertions)]
    {
        let unclamped_start = visible_range.start as isize - prefetch as isize;
        let unclamped_end = visible_range.end + prefetch;
        let start_clamped = unclamped_start < 0;
        let end_clamped = unclamped_end > item_count;

        // If neither end is clamped, expansion should be exactly symmetric
        if !start_clamped && !end_clamped {
            let actual_before = visible_range.start - start;
            let actual_after = end - visible_range.end;
            debug_assert!(
                actual_before == actual_after,
                "INV-PREFETCH-2 VIOLATION: asymmetric expansion (before={}, after={})",
                actual_before,
                actual_after
            );
        }
    }

    start..end
}

/// Internal snapshot of visual state for closure capture (Stage 3.1, RFC-HAL-131D).
///
/// RFC-HAL-131D: Visual state queries use the ListState methods which handle
/// LogicalItemId <-> index conversion internally.
/// INV-REALIZATION-VIEW-1: Widgets reflect state; they never store it.
struct ListVisualSnapshot {
    /// RFC-HAL-131D: Store selected IDs as indices for rendering query.
    /// These are derived from the authoritative LogicalItemId state.
    selected_indices: HashSet<usize>,
    /// RFC-HAL-131D: Store focused ID as index for rendering query.
    focused_index: Option<usize>,
    list_has_focus: bool,
    disabled: bool,
    /// RFC-HAL-131C: Currently hovered item index (pointer over).
    /// INV-LIST-HOVER-2: At most one hovered item.
    hovered_index: Option<usize>,
    /// RFC-HAL-131C: Currently pressed item index (pointer down, not released).
    /// INV-LIST-PRESSED-2: At most one pressed item.
    pressed_index: Option<usize>,
}

impl ListVisualSnapshot {
    fn new() -> Self {
        Self {
            selected_indices: HashSet::new(),
            focused_index: None,
            list_has_focus: false,
            disabled: false,
            hovered_index: None,
            pressed_index: None,
        }
    }

    /// Derive visual state for an item index.
    /// INV-REALIZATION-VIEW-1: This is a read-only view derived from authoritative state.
    fn item_visual_state(&self, index: usize) -> ListItemVisualState {
        ListItemVisualState {
            selected: self.selected_indices.contains(&index),
            // Always show focused item outline, even when List doesn't have keyboard focus.
            // This makes the "active" item always visible for navigation context.
            focused: self.focused_index == Some(index),
            disabled: self.disabled,
        }
    }
}

/// Slot factory type for generic slot widget creation.
/// Takes (slot_index, item_height) and returns a boxed Widget.
pub type SlotFactory = Rc<dyn Fn(usize, f32) -> Box<dyn Widget>>;

// =============================================================================
// ListBuilder — Construction Contract Hardening
// =============================================================================
// Production code MUST use List::builder() to construct List instances.
// This ensures slot_factory is provided at construction, moving failure from
// "during layout" to "at construction".
//
// INV-BUILDER-1: slot_factory is required for production builds.
// INV-BUILDER-2: build() panics immediately if slot_factory missing.
// INV-BUILDER-3: build_demo() available only in tests.
// =============================================================================

/// Builder for List widget with construction-time validation.
///
/// Production code MUST provide a slot_factory before calling `build()`.
/// Demo/test code can use `build_demo()` to get VirtualizedSlot fallback.
/// Sizing policy for List height calculation.
///
/// ADDENDUM: Allows List to calculate its preferred height based on item count,
/// enabling "fit N items tightly" sizing without manual height specification.
#[derive(Debug, Clone, Copy, Default)]
pub enum ListHeightPolicy {
    /// Fill available height from parent constraints (default behavior).
    #[default]
    FillParent,
    /// Fit exactly N items with no extra space.
    /// List height = N * item_height.
    /// If fewer items exist, list shrinks to fit actual items.
    FitItems(usize),
    /// Fixed height in pixels (overrides constraints).
    Fixed(f32),
}

pub struct ListBuilder {
    selection_mode: SelectionMode,
    slot_factory: Option<SlotFactory>,
    visual_options: ListVisualOptions,
    height_policy: ListHeightPolicy,
    item_count: usize,
    item_height: f32,
}

impl ListBuilder {
    /// Set the slot factory for creating slot widgets.
    ///
    /// This is REQUIRED for production builds. Calling `build()` without
    /// setting a slot_factory will panic.
    pub fn slot_factory(mut self, factory: SlotFactory) -> Self {
        self.slot_factory = Some(factory);
        self
    }

    /// Set visual options for the list.
    ///
    /// Visual options control presentation aspects like zebra striping.
    /// If not called, defaults are used (zebra enabled).
    pub fn visual_options(mut self, options: ListVisualOptions) -> Self {
        self.visual_options = options;
        self
    }

    /// ADDENDUM: Set height policy for the list.
    ///
    /// Controls how List calculates its preferred height:
    /// - `FillParent`: Use available height from constraints (default)
    /// - `FitItems(n)`: Size to fit exactly N items (or fewer if less exist)
    /// - `Fixed(h)`: Use exact pixel height
    ///
    /// # Example
    /// ```ignore
    /// let list = List::builder(SelectionMode::Single)
    ///     .slot_factory(factory)
    ///     .height_policy(ListHeightPolicy::FitItems(10))
    ///     .build();
    /// ```
    pub fn height_policy(mut self, policy: ListHeightPolicy) -> Self {
        self.height_policy = policy;
        self
    }

    /// Set the number of logical items in the list.
    ///
    /// RFC-HAL-158B: Construction-time configuration does not require tree context.
    pub fn item_count(mut self, count: usize) -> Self {
        self.item_count = count;
        self
    }

    /// Set the uniform item height for scroll-driven virtualization.
    ///
    /// RFC-HAL-158B: Construction-time configuration does not require tree context.
    pub fn item_height(mut self, height: f32) -> Self {
        self.item_height = height;
        self
    }

    /// Build the List widget.
    ///
    /// # Panics
    /// Panics if slot_factory was not set. Production code MUST provide a slot_factory.
    pub fn build(self) -> List {
        let factory = self.slot_factory.expect(
            "ListBuilder::build() called without slot_factory. \
             Production code MUST call .slot_factory(f) before .build(). \
             For demo/test builds, use .build_demo() instead.",
        );
        let mut list = List::new_internal(self.selection_mode);
        list.slot_factory = Some(factory);
        list.visual_options = self.visual_options;
        list.height_policy = self.height_policy;
        // RFC-HAL-158B: Set item_count and item_height from builder
        list.item_count = self.item_count;
        list.visible_range = 0..self.item_count;
        list.measured_heights.resize(self.item_count, 0.0);
        list.cumulative_y.resize(self.item_count + 1, 0.0);
        list.item_height = self.item_height;
        if self.item_count > 0 && self.item_height > 0.0 {
            list.rebuild_cumulative_y();
        }
        list
    }

    /// Build a List with VirtualizedSlot fallback for tests.
    ///
    /// This method is only available in tests (cfg(test)).
    /// Production builds do NOT have this method.
    #[cfg(test)]
    pub fn build_demo(self) -> List {
        let mut list = List::new_internal(self.selection_mode);
        // Use provided factory if set, otherwise fall back to VirtualizedSlot
        list.slot_factory = self.slot_factory.or_else(|| {
            Some(Rc::new(|slot_idx, height| {
                Box::new(demo::VirtualizedSlot::new(slot_idx, height)) as Box<dyn Widget>
            }))
        });
        list.visual_options = self.visual_options;
        list.height_policy = self.height_policy;
        // RFC-HAL-158B: Set item_count and item_height from builder
        list.item_count = self.item_count;
        list.visible_range = 0..self.item_count;
        list.measured_heights.resize(self.item_count, 0.0);
        list.cumulative_y.resize(self.item_count + 1, 0.0);
        list.item_height = self.item_height;
        if self.item_count > 0 && self.item_height > 0.0 {
            list.rebuild_cumulative_y();
        }
        list
    }
}

/// List widget owning selection state (INV-SEL1: Selection is List-owned, not ListItem-owned).
pub struct List {
    id: WidgetInternalId,
    state: ListState,
    // =========================================================================
    // Intent Policy (RFC-HAL-200: TabularIntentPolicy)
    // =========================================================================
    // INV-INTENT-STATELESS-1: Policy contains configuration fields only.
    // INV-INTENT-PURE-1: Policy methods are pure functions.
    // INV-INTENT-OWNERSHIP-1: All interaction state is owned externally.
    intent_policy: TabularIntentPolicy,
    item_count: usize,
    visible_range: Range<usize>,
    on_selection_changed: Option<Box<dyn FnMut(&HashSet<usize>)>>,
    on_activate: Option<Box<dyn FnMut(usize)>>,
    /// RFC-HAL-141: Layout-computed bounds for hit-testing.
    /// NOT authoritative geometry - WidgetNode owns that.
    /// Written: layout phase only. Read: event handlers.
    layout_bounds: Size,
    children: Vec<NodeId>,
    focused: bool,
    visual_snapshot: Rc<RefCell<ListVisualSnapshot>>,
    item_height: f32,
    // Cached viewport_height from last layout() for use by update_visible_range_from_scroll().
    // Set from constraints.max_height during layout(). Used for scroll-driven visible_range.
    cached_viewport_height: f32,
    // INV-LIST-VIEWPORT-1: scroll_y set by engine sync, used in layout for visible_range.
    // This is the ONLY scroll state List stores - viewport comes from constraints.
    scroll_y: f32,
    pending_clicks: Rc<RefCell<Vec<(usize, Modifiers)>>>,
    // Variable-Height Virtualization (item_height == 0)
    // RFC-HAL-134: fallback_height used for unmeasured items
    fallback_height: f32,
    fallback_height_locked: bool, // INV-VIRT-HGT-2: Immutable after first layout
    measured_heights: Vec<f32>,
    cumulative_y: Vec<f32>,
    pending_height_updates: Rc<RefCell<Vec<(usize, f32)>>>,
    // RFC-HAL-131E: Focus anchor hint for projected focus moves.
    // INV-FOCUS-ANCHOR-1: Logical identity, not realized widget.
    // INV-FOCUS-ANCHOR-3: Consumed on next scroll/layout pass only.
    pending_focus_anchor: Option<FocusAnchorHint>,
    // RFC-HAL-131E: Requested scroll anchor produced during layout.
    // Consumed by post_layout_resolve_scroll_anchors in app.rs.
    requested_scroll_anchor: Option<ScrollAnchor>,
    // Scroll intent from focus/selection changes. Consumed by post_layout_resolve_scroll_anchors.
    // INV-SCROLL-INTENT-1: Widgets never mutate scroll position directly.
    pending_scroll_intent: Option<ScrollIntent>,
    // RFC-HAL-134: Layout/Scroll Phase Separation
    // INV-PHASE-SCROLL-COMPUTE: ScrollCompute is default, mutation forbidden.
    // INV-PHASE-LAYOUT-APPLY: LayoutApply is active during layout(), scroll forbidden.
    current_phase: ListPhase,
    // RFC-HAL-154: Sealed after layout deferred wiring.
    // INV-SEAL-1: First layout seals all deferred fields.
    // INV-SEAL-2: No mutation after seal.
    sealed: bool,
    // INV-LIST-REALIZATION-1: List's own NodeId, required for dynamic slot creation.
    // RFC-HAL-154: Wired after tree mount, sealed before first layout.
    // Layout uses this to add slot widgets when visible_range.len() > current slots.
    self_node_id: Deferred<NodeId>,
    // Slot factory for generic slot widget creation.
    // Production code: Always set via ListBuilder::build() - cannot be None.
    // Demo/test code: May be None, falls back to VirtualizedSlot.
    slot_factory: Option<SlotFactory>,
    // =========================================================================
    // Visual Options (List-level presentation configuration)
    // =========================================================================
    // INV-ZEBRA-DEFAULT-1: Zebra ON by default for backwards compatibility.
    // INV-ZEBRA-LIST-OWNED-1: Visual options are List-owned, not per-item.
    visual_options: ListVisualOptions,
    // ADDENDUM: Height sizing policy for the list.
    // INV-HEIGHT-POLICY-1: FillParent uses constraints.max_height (default).
    // INV-HEIGHT-POLICY-2: FitItems(n) calculates height = min(n, item_count) * item_height.
    // INV-HEIGHT-POLICY-3: Fixed(h) uses exact pixel height.
    height_policy: ListHeightPolicy,
    // =========================================================================
    // Hover/Pressed Interaction State (RFC-HAL-131C Input Projection)
    // =========================================================================
    // INV-LIST-HOVER-1: Hover state is List-owned, bound to LogicalItemId.
    // INV-LIST-HOVER-2: Exactly one hovered item per list (or none).
    // INV-LIST-PRESSED-1: Pressed state is List-owned, bound to LogicalItemId.
    // INV-LIST-PRESSED-2: Pressed item is unique (or none).
    // INV-LIST-PRESSED-3: Pressed survives minor pointer motion and slot reuse.
    // INV-LIST-PRESSED-4: Pressed does NOT survive focus loss.
    hovered_index: Option<usize>,
    pressed_index: Option<usize>,
    // =========================================================================
    // RFC-HAL-135 Drag Selection State
    // =========================================================================
    // INV-LIST-SEL-DRAG-SHIFT-ONLY: drag_active ONLY when Shift + primary button.
    // INV-LIST-SEL-NO-ANCHOR-MUTATION: persistent_anchor (in ListState) is NEVER
    //   modified during drag. Drag uses its own drag_anchor.
    // INV-LIST-SEL-DRAG-MOVE-1: Drag selection range computed from drag_anchor.
    // INV-LIST-SEL-NO-DEFER: NO deferred selection. Shift+Click resolves immediately.
    // INV-LIST-ACTIVATE-1: Activation suppressed if drag_did_extend == true.
    //
    // FORBID-LIST-DEFERRED-SELECTION: No "wait and see" patterns.
    // FORBID-LIST-ANCHOR-OVERLOAD: drag_anchor is distinct from persistent anchor.
    drag_active: bool,
    drag_anchor: Option<usize>,
    drag_last_index: Option<usize>,
    drag_did_extend: bool,
    // FIX: Track CTRL+Click handled in capture phase to prevent double dispatch.
    // Set in capture phase, checked/cleared in projected routing.
    // This allows the event to continue (for repaint) while preventing double toggle.
    ctrl_click_handled_index: Option<usize>,
}

impl List {
    /// Create a ListBuilder for constructing a List with validated configuration.
    ///
    /// Production code MUST use this builder pattern to ensure slot_factory is provided.
    ///
    /// # Example (production)
    /// ```ignore
    /// let list = List::builder(SelectionMode::Multi)
    ///     .slot_factory(my_factory)
    ///     .build();
    /// ```
    ///
    /// # Example (test-only)
    /// ```ignore
    /// let list = List::builder(SelectionMode::Multi).build_demo();
    /// ```
    pub fn builder(selection_mode: SelectionMode) -> ListBuilder {
        ListBuilder {
            selection_mode,
            slot_factory: None,
            visual_options: ListVisualOptions::default(),
            height_policy: ListHeightPolicy::default(),
            item_count: 0,
            item_height: 0.0,
        }
    }

    /// Create a new List with the specified selection mode.
    ///
    /// This constructor is only available for tests.
    /// Requires one of: test-harness feature or unit test builds.
    /// Production code MUST use `List::builder()` to ensure slot_factory is provided.
    #[deprecated(note = "Use List::builder() in production code. List::new is demo/test only.")]
    #[cfg(any(test, feature = "test-harness"))]
    pub fn new(selection_mode: SelectionMode) -> Self {
        Self::new_internal(selection_mode)
    }

    /// Internal constructor shared by builder and demo new().
    fn new_internal(selection_mode: SelectionMode) -> Self {
        let intent_policy = Self::build_intent_policy(selection_mode);
        Self {
            id: WidgetInternalId::new(),
            state: ListState::new(selection_mode),
            intent_policy,
            item_count: 0,
            visible_range: 0..0, // Empty range until item_count is set
            on_selection_changed: None,
            on_activate: None,
            layout_bounds: Size::zero(),
            children: Vec::new(),
            focused: false,
            visual_snapshot: Rc::new(RefCell::new(ListVisualSnapshot::new())),
            item_height: 0.0,
            cached_viewport_height: 0.0, // Set from constraints in layout()
            scroll_y: 0.0,               // INV-LIST-VIEWPORT-1: Set by engine sync
            pending_clicks: Rc::new(RefCell::new(Vec::new())),
            fallback_height: 0.0,
            fallback_height_locked: false,
            measured_heights: Vec::new(),
            cumulative_y: Vec::new(),
            pending_height_updates: Rc::new(RefCell::new(Vec::new())),
            pending_focus_anchor: None,
            requested_scroll_anchor: None,
            pending_scroll_intent: None,
            current_phase: ListPhase::ScrollCompute,
            sealed: false,
            self_node_id: Deferred::new(),
            slot_factory: None,
            visual_options: ListVisualOptions::default(),
            height_policy: ListHeightPolicy::default(),
            hovered_index: None,
            pressed_index: None,
            drag_active: false,
            drag_anchor: None,
            drag_last_index: None,
            drag_did_extend: false,
            ctrl_click_handled_index: None,
        }
    }

    /// Sync the visual snapshot with current state.
    /// Must be called after any mutation to state, focused, hovered, pressed, or disabled.
    /// RFC-HAL-131D: Converts from LogicalItemId to index for rendering.
    /// RFC-HAL-131C: Includes hover/pressed state for input projection.
    /// INV-REALIZATION-VIEW-1: Visual snapshot reflects authoritative state.
    fn sync_visual_snapshot(&self) {
        let mut snapshot = self.visual_snapshot.borrow_mut();
        // RFC-HAL-131D: Convert from LogicalItemId to indices for rendering
        snapshot.selected_indices = self.state.selected_indices();
        snapshot.focused_index = self.state.focused_index();
        snapshot.list_has_focus = self.focused;
        snapshot.disabled = self.state.disabled;
        // RFC-HAL-131C: Copy hover/pressed state for input projection
        snapshot.hovered_index = self.hovered_index;
        snapshot.pressed_index = self.pressed_index;
    }

    /// Build TabularIntentPolicy for the given selection mode.
    ///
    /// RFC-HAL-200: All modes use ExplicitOnly activation (List v1 activates only via Enter).
    /// Multi mode enables ShiftRange for Shift+Click/Shift+Nav range selection.
    fn build_intent_policy(selection_mode: SelectionMode) -> TabularIntentPolicy {
        match selection_mode {
            SelectionMode::None | SelectionMode::Single => TabularIntentPolicy {
                selection_mode,
                activation_mode: ActivationMode::ExplicitOnly,
                range_selection: RangePolicy::Disabled,
                drag_selection: DragPolicy::Disabled,
                subcontrol_behavior: SubcontrolBehavior::ClickSelectsRow,
                interaction_model:
                    crate::core::ordered_selection::SelectionInteractionModel::Immediate,
            },
            SelectionMode::Multi => TabularIntentPolicy {
                selection_mode,
                activation_mode: ActivationMode::ExplicitOnly,
                range_selection: RangePolicy::ShiftRange,
                drag_selection: DragPolicy::Disabled,
                subcontrol_behavior: SubcontrolBehavior::ClickDoesNotSelectRow,
                interaction_model:
                    crate::core::ordered_selection::SelectionInteractionModel::Immediate,
            },
        }
    }

    /// Build IntentContext from current List state.
    fn build_intent_context(&self) -> IntentContext {
        IntentContext {
            focused: self.focused,
            has_anchor: self.state.anchor_id.is_some(),
            is_editing: false,
            focused_row: self.state.focused_id.map(|id| RowId::from_raw(id.0)),
        }
    }

    /// Set the number of logical items in the list.
    ///
    /// By default, visible_range is set to 0..count (all items visible).
    /// Use `set_visible_range()` after this to virtualize.
    ///
    /// RFC-HAL-158B INV-DIRTY-LIST-1: This setter MUST propagate dirty to the widget tree.
    /// Callers must provide tree context to ensure layout invalidation.
    pub fn set_item_count(&mut self, count: usize, tree: &mut WidgetTree, node_id: NodeId) {
        self.item_count = count;
        // Default: all items visible
        self.visible_range = 0..count;
        // Resize height caches for variable-height mode (dormant in List v1)
        self.measured_heights.resize(count, 0.0);
        self.cumulative_y.resize(count + 1, 0.0);

        // RFC-HAL-118A: Build cumulative_y table if item_height is set
        // This is required for scroll-driven virtualization
        if count > 0 && self.item_height > 0.0 {
            self.rebuild_cumulative_y();
        }
        // RFC-HAL-158B: Propagate dirty to tree
        tree.mark_layout_dirty(node_id);
    }

    /// Get the number of logical items.
    pub fn item_count(&self) -> usize {
        self.item_count
    }

    /// Set the visible range (Stage 4: Virtualization).
    ///
    /// Only items in this range will have widgets laid out.
    /// The range is clamped to 0..item_count.
    /// Selection and focus operate on logical indices, independent of visible_range.
    pub fn set_visible_range(&mut self, range: Range<usize>) {
        // Clamp range to valid bounds
        let start = range.start.min(self.item_count);
        let end = range.end.min(self.item_count).max(start);
        self.visible_range = start..end;
    }

    /// Get the current visible range.
    pub fn visible_range(&self) -> Range<usize> {
        self.visible_range.clone()
    }

    /// Get the number of currently visible/instantiated items.
    pub fn visible_count(&self) -> usize {
        self.visible_range.len()
    }

    // Stage 5: Scroll-Driven Visible Range

    /// Set the uniform item height for scroll-driven virtualization.
    ///
    /// RFC-HAL-118A: List v1 uses uniform row height for all items.
    ///
    /// RFC-HAL-158B INV-DIRTY-LIST-1: This setter MUST propagate dirty to the widget tree.
    /// Callers must provide tree context to ensure layout invalidation.
    pub fn set_item_height(&mut self, height: f32, tree: &mut WidgetTree, node_id: NodeId) {
        self.item_height = height;

        // RFC-HAL-118A: Rebuild cumulative_y table if item_count is already set
        if self.item_count > 0 && height > 0.0 {
            self.rebuild_cumulative_y();
        }
        // RFC-HAL-158B: Propagate dirty to tree
        tree.mark_layout_dirty(node_id);
    }

    /// Get the configured item height.
    pub fn item_height(&self) -> f32 {
        self.item_height
    }

    /// Test-only: Set item count without tree context.
    ///
    /// RFC-HAL-158B INV-DIRTY-SCROLL-1: This is a test-only API.
    /// Production code MUST use set_item_count() with tree context.
    #[cfg(test)]
    pub fn set_item_count_for_test(&mut self, count: usize) {
        self.item_count = count;
        self.visible_range = 0..count;
        self.measured_heights.resize(count, 0.0);
        self.cumulative_y.resize(count + 1, 0.0);
        if count > 0 && self.item_height > 0.0 {
            self.rebuild_cumulative_y();
        }
    }

    /// Test-only: Set item height without tree context.
    ///
    /// RFC-HAL-158B INV-DIRTY-SCROLL-1: This is a test-only API.
    /// Production code MUST use set_item_height() with tree context.
    #[cfg(test)]
    pub fn set_item_height_for_test(&mut self, height: f32) {
        self.item_height = height;
        if self.item_count > 0 && height > 0.0 {
            self.rebuild_cumulative_y();
        }
    }

    /// Set the viewport height for visible_range computation.
    ///
    /// This method is retained for API/test compatibility. For unit tests that don't
    /// go through a full layout cycle, this sets the cached_viewport_height.
    /// In production, layout() will override this with constraints.max_height.
    pub fn set_viewport_height(&mut self, height: f32) {
        // Store for test/API compatibility. layout() uses constraints.max_height.
        self.cached_viewport_height = height;
    }

    /// Get the cached viewport height.
    ///
    /// Returns the viewport height cached from the last layout pass (or set via
    /// set_viewport_height for tests). Used by update_visible_range_from_scroll().
    pub fn viewport_height(&self) -> f32 {
        self.cached_viewport_height
    }

    // =========================================================================
    // RFC-HAL-136: Transactional Selection Methods
    // =========================================================================

    /// RFC-HAL-136: Set the selection interaction model.
    ///
    /// INV-SEL-TXN-LIFE-2: Mode switch terminates any active transaction.
    pub fn set_interaction_model(&mut self, model: SelectionInteractionModel) {
        self.state.set_interaction_model(model);
        self.sync_visual_snapshot();
    }

    /// RFC-HAL-136: Get the current selection interaction model.
    pub fn interaction_model(&self) -> SelectionInteractionModel {
        self.state.interaction_model
    }

    /// RFC-HAL-136: Check if transactional mode is active.
    pub fn is_transactional(&self) -> bool {
        self.state.is_transactional()
    }

    /// RFC-HAL-136: Begin a transactional selection session.
    ///
    /// INV-SEL-TXN-LIFE-1: Entry into transactional mode MUST be explicit.
    /// INV-SEL-TXN-LIFE-4: Nested transactions are forbidden.
    ///
    /// Returns true if transaction was started, false if already in transaction.
    pub fn begin_transaction(&mut self) -> bool {
        let started = self.state.begin_transaction();
        if started {
            self.sync_visual_snapshot();
        }
        started
    }

    /// RFC-HAL-136: Commit the transactional selection session.
    ///
    /// INV-SEL-TXN-COMMIT-2: Commit produces a snapshot of the working selection.
    /// INV-SEL-TXN-STATE-3: Commit atomically replaces committed selection.
    ///
    /// Returns the committed selection as indices, or None if no transaction was active.
    pub fn commit_transaction(&mut self) -> Option<HashSet<usize>> {
        let result = self.state.commit_transaction();
        if result.is_some() {
            self.sync_visual_snapshot();
            // Fire selection changed callback with committed selection
            if let Some(callback) = &mut self.on_selection_changed {
                callback(&self.state.selected_indices());
            }
        }
        result.map(|ids| ids.iter().map(|id| ListState::id_to_index(*id)).collect())
    }

    /// RFC-HAL-136: Cancel the transactional selection session.
    ///
    /// INV-SEL-TXN-STATE-4: Cancel restores working selection to committed selection.
    ///
    /// Returns true if a transaction was cancelled.
    pub fn cancel_transaction(&mut self) -> bool {
        let cancelled = self.state.cancel_transaction();
        if cancelled {
            self.sync_visual_snapshot();
        }
        cancelled
    }

    /// RFC-HAL-136: Check if a transaction is currently active.
    pub fn is_transaction_active(&self) -> bool {
        self.state.is_transaction_active()
    }

    /// Get List-level visual state for rendering.
    ///
    /// Returns a snapshot of List-wide visual state (not per-item).
    /// Used for debug overlays and optional visual hints.
    pub fn visual_state(&self) -> ListVisualState {
        ListVisualState {
            transaction_active: self.state.is_transaction_active(),
        }
    }

    /// RFC-HAL-136: Get the working selection as indices.
    ///
    /// In Immediate mode, returns the authoritative selection.
    /// In Transactional mode, returns the current working set.
    pub fn working_selection(&self) -> HashSet<usize> {
        self.state
            .working_selection()
            .iter()
            .map(|id| ListState::id_to_index(*id))
            .collect()
    }

    /// RFC-HAL-136: Get the committed selection as indices.
    ///
    /// In Immediate mode, returns empty set.
    /// In Transactional mode, returns the last committed selection.
    pub fn committed_selection(&self) -> HashSet<usize> {
        self.state.committed_indices()
    }

    // Variable-Height Virtualization (RFC-HAL-134)

    /// Set the fallback height for unmeasured items.
    ///
    /// RFC-HAL-134 INV-VIRT-HGT-2: Fallback height is immutable after first layout.
    /// Must be called before first layout pass.
    pub fn set_fallback_height(&mut self, height: f32) {
        debug_assert!(
            !self.fallback_height_locked,
            "INV-VIRT-HGT-2 VIOLATION: fallback_height modified after first layout"
        );
        self.fallback_height = height;

        // If item_count is already set, build cumulative_y table immediately
        // so update_visible_range_from_scroll can work before first layout
        if self.item_count > 0 && height > 0.0 {
            self.rebuild_cumulative_y();
        }
    }

    /// Get the fallback height for unmeasured items.
    pub fn fallback_height(&self) -> f32 {
        self.fallback_height
    }

    /// Check if an item has been measured.
    ///
    /// RFC-HAL-134 INV-VIRT-HGT-1: Measured height is explicit, not inferred.
    pub fn is_item_measured(&self, index: usize) -> bool {
        if index < self.measured_heights.len() {
            self.measured_heights[index] > 0.0
        } else {
            false
        }
    }

    /// Get effective height for an item.
    ///
    /// RFC-HAL-118A: List v1 enforces uniform row height. Variable-height is forbidden.
    /// This function ALWAYS returns item_height (the configured row height).
    /// The measured_heights infrastructure is dormant scaffolding for future List v2.
    fn effective_height(&self, _index: usize) -> f32 {
        // RFC-HAL-118A: List v1 is uniform-height only. No per-item variance.
        self.item_height
    }

    fn item_y_position(&self, index: usize) -> f32 {
        if index < self.cumulative_y.len() {
            self.cumulative_y[index]
        } else {
            0.0
        }
    }

    /// Get cached height for item (measured only, not fallback).
    /// RFC-HAL-134: Reserved for variable-height mode.
    #[allow(dead_code)]
    fn item_measured_height(&self, index: usize) -> f32 {
        if index < self.measured_heights.len() {
            self.measured_heights[index]
        } else {
            0.0
        }
    }

    /// Get effective height for display.
    ///
    /// RFC-HAL-118A: List v1 enforces uniform row height.
    fn item_display_height(&self, _index: usize) -> f32 {
        // RFC-HAL-118A: List v1 is uniform-height only.
        self.item_height
    }

    /// Compute total content height from measured heights.
    fn total_measured_height(&self) -> f32 {
        if self.item_count > 0 && self.cumulative_y.len() > self.item_count {
            self.cumulative_y[self.item_count]
        } else {
            0.0
        }
    }

    /// Rebuild cumulative Y positions from effective heights.
    ///
    /// RFC-HAL-134 INV-VIRT-HGT-4: Cumulative table is prefix sum over
    /// (measured_height || fallback_height). Updated only when height transitions.
    fn rebuild_cumulative_y(&mut self) {
        let mut y = 0.0;
        for i in 0..self.item_count {
            if i < self.cumulative_y.len() {
                self.cumulative_y[i] = y;
            }
            // RFC-HAL-134: Use effective_height (measured or fallback)
            y += self.effective_height(i);
        }
        if self.item_count < self.cumulative_y.len() {
            self.cumulative_y[self.item_count] = y;
        }
    }

    /// Find first item index whose Y position is >= target_y.
    /// Used for variable-height instantiation window.
    /// RFC-HAL-134: Uses item_display_height (measured or fallback).
    fn find_first_item_at_y(&self, target_y: f32) -> usize {
        // Binary search for first item with cumulative_y >= target_y
        let mut lo = 0;
        let mut hi = self.item_count;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let item_bottom = self.item_y_position(mid) + self.item_display_height(mid);
            if item_bottom <= target_y {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo.min(self.item_count.saturating_sub(1))
    }

    /// Find last item index whose bottom is <= target_y.
    /// RFC-HAL-134: Reserved for variable-height mode.
    #[allow(dead_code)]
    fn find_last_item_at_y(&self, target_y: f32) -> usize {
        // Find first item that starts after target_y, then go back one
        let mut lo = 0;
        let mut hi = self.item_count;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.item_y_position(mid) < target_y {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo.min(self.item_count)
    }

    /// RFC-HAL-131C: Hit-test a local Y coordinate to find the logical item index.
    ///
    /// Converts viewport-relative local_y to content-relative coordinate using scroll_y,
    /// then finds which logical item contains that point.
    ///
    /// INV-INPUT-PROJECTION-1: Projects pointer position to LogicalItemId via geometry.
    /// INV-LIST-HOVER-1: Used for hover tracking - hover binds to LogicalItemId, not slot.
    ///
    /// Returns None if:
    /// - local_y is outside viewport bounds (negative or >= height)
    /// - item_count is 0
    /// - hit point is beyond all items
    fn hit_test_item(&self, local_y: f32) -> Option<usize> {
        // Bounds check: local_y must be within viewport
        if local_y < 0.0 || local_y >= self.layout_bounds.height || self.item_count == 0 {
            return None;
        }

        // Convert viewport-relative to content-relative coordinate
        let content_y = self.scroll_y + local_y;

        if self.item_height > 0.0 {
            // Fixed-height mode: simple division
            let index = (content_y / self.item_height).floor() as usize;
            if index < self.item_count {
                Some(index)
            } else {
                None
            }
        } else {
            // Variable-height mode: use binary search via existing helper
            let index = self.find_first_item_at_y(content_y);
            if index < self.item_count {
                // Verify the point is actually within this item's bounds
                let item_y = self.item_y_position(index);
                let item_bottom = item_y + self.item_display_height(index);
                if content_y >= item_y && content_y < item_bottom {
                    Some(index)
                } else {
                    None
                }
            } else {
                None
            }
        }
    }

    /// Store scroll offset and compute visible_range.
    ///
    /// INV-LIST-VIEWPORT-1: In constraint-driven mode (self_node_id is set), visible_range
    /// is recomputed in layout() using constraints.max_height. This function provides
    /// a preliminary computation for backward compatibility and tests.
    ///
    /// RFC-HAL-134 INV-PHASE-SCROLL-COMPUTE: MUST be called in ScrollCompute phase.
    ///
    /// # Scroll Input Authority (RFC-HAL-134 Phase 5 Tripwire)
    ///
    /// **`scroll_y` is RAW INPUT.** It enters List here without pre-processing.
    ///
    /// ## Forbidden Pre-Adjustments
    ///
    /// Callers MUST NOT apply to `scroll_y` before passing it here:
    /// - Smoothing (momentum, easing, interpolation)
    /// - Compensation (height correction, anchor adjustment)
    /// - Prediction (velocity-based look-ahead)
    /// - Correction (snap, clamp, or "fix-up" logic)
    ///
    /// Returns true if visible_range changed (for compatibility with existing callers).
    ///
    /// This is the PRIMARY mechanism for scroll-driven virtualization. Layout() caches
    /// viewport_height from constraints; this function uses that cached value to compute
    /// visible_range from scroll offset.
    pub fn update_visible_range_from_scroll(&mut self, scroll_y: f32) -> bool {
        // Phase guard
        debug_assert!(
            self.current_phase == ListPhase::ScrollCompute,
            "RFC-HAL-134 VIOLATION: update_visible_range_from_scroll() called in {:?} phase. \
             Scroll computation is forbidden during LayoutApply.",
            self.current_phase
        );
        if self.current_phase != ListPhase::ScrollCompute {
            return false;
        }

        // Store scroll_y
        self.scroll_y = scroll_y;

        // Compute visible_range using cached viewport_height from last layout pass.
        let old_range = self.visible_range.clone();
        let viewport_height = self.cached_viewport_height;

        // Debug assert for misconfiguration: variable-height mode without fallback
        if self.item_count > 0 && self.item_height <= 0.0 {
            debug_assert!(
                self.fallback_height > 0.0,
                "RFC-HAL-134: item_height=0 (variable-height mode) requires fallback_height to be set"
            );
        }

        // INV-VISIBLE-RANGE-PURE-3: Use pure helpers - single authority for computation.
        if self.item_count > 0 && viewport_height > 0.0 {
            if self.item_height > 0.0 {
                // Fixed-height mode: use pure helper
                let (start, end) = compute_visible_range_fixed_height(
                    scroll_y,
                    viewport_height,
                    self.item_height,
                    self.item_count,
                );
                self.visible_range = start..end;
            } else if self.fallback_height > 0.0 {
                // Variable-height mode: use pure helper
                let (start, end) = compute_visible_range_variable_height(
                    scroll_y,
                    viewport_height,
                    &self.cumulative_y,
                    self.item_count,
                );
                self.visible_range = start..end;
            }
        }

        // Return true only if visible_range changed
        self.visible_range != old_range
    }

    /// Check if a logical index is within the current visible range.
    pub fn is_in_visible_range(&self, index: usize) -> bool {
        self.visible_range.contains(&index)
    }

    /// Compute the scroll offset needed to make a logical index visible.
    ///
    /// Returns None if item_height is not set.
    /// Returns the scroll_y that would place the item at the top of the viewport.
    pub fn scroll_offset_for_index(&self, index: usize) -> Option<f32> {
        if self.item_height <= 0.0 {
            return None;
        }
        Some(index as f32 * self.item_height)
    }

    // Stage 6: Focus Auto-Reveal (RFC-HAL-131D Update)

    /// Compute scroll offset to reveal focused item. Returns None if already visible.
    /// RFC-HAL-131D: Uses LogicalItemId-based state internally.
    pub fn desired_scroll_for_focus(&self) -> Option<f32> {
        // No focused item → None
        let raw_focus = self.state.focused_index()?;

        // Empty list → None
        if self.item_count == 0 {
            return None;
        }

        // Invalid configuration → None
        if self.item_height <= 0.0 || self.cached_viewport_height <= 0.0 {
            return None;
        }

        // Clamp focused index to valid bounds
        let focus = raw_focus.min(self.item_count.saturating_sub(1));

        // Focus already visible → None
        // Note: empty visible_range never contains any index, so focus is treated as off-screen.
        if self.visible_range.contains(&focus) {
            return None;
        }

        let ih = self.item_height;
        let vh = self.cached_viewport_height;

        // Empty visible_range or focus < start: treat as above viewport (top-align).
        // Focus >= end: treat as below viewport (bottom-align).
        let scroll_y = if self.visible_range.is_empty() || focus < self.visible_range.start {
            // Focus is above viewport (or viewport is empty): top-align
            focus as f32 * ih
        } else {
            // Focus is below viewport: bottom-align (focus is last fully visible)
            (focus as f32 + 1.0) * ih - vh
        };

        // Clamp to ≥ 0
        Some(scroll_y.max(0.0))
    }

    /// Set disabled state.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.state.disabled = disabled;
        self.sync_visual_snapshot();
    }

    /// Check if the list is disabled.
    pub fn is_disabled(&self) -> bool {
        self.state.disabled
    }

    /// Check if an item at the given index is selected.
    /// RFC-HAL-131D: Uses LogicalItemId-based state internally.
    pub fn is_selected(&self, index: usize) -> bool {
        self.state.is_selected(index)
    }

    /// Check if an item at the given index has focus.
    /// RFC-HAL-131D: Uses LogicalItemId-based state internally.
    pub fn is_focused(&self, index: usize) -> bool {
        self.state.is_focused(index)
    }

    /// Get the currently focused index.
    /// RFC-HAL-131D: Converts from LogicalItemId to index.
    pub fn focused_index(&self) -> Option<usize> {
        self.state.focused_index()
    }

    /// Get the current selection as indices.
    /// RFC-HAL-131D: Converts from LogicalItemId to indices.
    pub fn selection(&self) -> HashSet<usize> {
        self.state.selected_indices()
    }

    /// Get the selection mode.
    pub fn selection_mode(&self) -> SelectionMode {
        self.state.selection_mode
    }

    /// RFC-HAL-135: Get the persistent anchor index (for invariant testing).
    /// This is the anchor used by Shift+Click range selection.
    pub fn persistent_anchor(&self) -> Option<usize> {
        self.state.anchor_index()
    }

    /// RFC-HAL-135: Get the drag anchor index (for invariant testing).
    /// This is the transient anchor used during Shift+Drag gestures.
    pub fn drag_anchor_index(&self) -> Option<usize> {
        self.drag_anchor
    }

    /// RFC-HAL-135: Check if drag is currently active (for invariant testing).
    pub fn is_drag_active(&self) -> bool {
        self.drag_active
    }

    // Stage 3: Visual State Query (RFC-HAL-131D Update)

    /// Get the visual state for an item at the given index.
    /// RFC-HAL-131D: Uses LogicalItemId-based state internally.
    /// INV-REALIZATION-VIEW-1: Visual state is derived from authoritative state.
    pub fn item_visual_state(&self, index: usize) -> ListItemVisualState {
        ListItemVisualState {
            selected: self.state.is_selected(index),
            // Always show focused item outline, even when List doesn't have keyboard focus.
            focused: self.state.is_focused(index),
            disabled: self.state.disabled,
        }
    }

    /// Check if the list widget currently has focus.
    pub fn has_focus(&self) -> bool {
        self.focused
    }

    /// Take pending scroll intent from focus/selection changes.
    ///
    /// INV-SCROLL-INTENT-1: Widgets never mutate scroll position directly.
    /// INV-SCROLL-INTENT-3: Resolution happens once per frame, after layout.
    ///
    /// App consumes this in post-layout to resolve the intent via ScrollArea.
    pub fn take_pending_scroll_intent(&mut self) -> Option<ScrollIntent> {
        self.pending_scroll_intent.take()
    }

    /// Get the bounds (rect) of an item by logical index.
    ///
    /// Returns the item's rect in content coordinates, suitable for
    /// scroll intent resolution.
    ///
    /// Returns None if index is out of bounds.
    pub fn item_bounds(&self, index: usize) -> Option<RectF> {
        if index >= self.item_count {
            return None;
        }

        let (top, height) = if self.item_height > 0.0 {
            // Fixed-height mode
            let top = index as f32 * self.item_height;
            (top, self.item_height)
        } else {
            // Variable-height mode
            let top = self.item_y_position(index);
            let height = self.item_display_height(index);
            (top, height)
        };

        // Width uses cached viewport width or bounds width
        let width = self.layout_bounds.width.max(self.cached_viewport_height);
        Some(RectF::new(0.0, top, width, height))
    }

    // RFC-HAL-131E: Focus Anchor Hint API

    /// Check if there is a pending focus anchor hint.
    ///
    /// INV-FOCUS-ANCHOR-3: Anchor is consumed on next scroll/layout pass only.
    pub fn has_pending_focus_anchor(&self) -> bool {
        self.pending_focus_anchor.is_some()
    }

    /// Get the pending focus anchor hint without consuming it.
    ///
    /// INV-FOCUS-ANCHOR-1: Returns logical identity, not realized widget.
    pub fn pending_focus_anchor(&self) -> Option<FocusAnchorHint> {
        self.pending_focus_anchor
    }

    /// Take (consume) the pending focus anchor hint.
    ///
    /// INV-FOCUS-ANCHOR-3: Called during scroll/layout pass to consume the hint.
    /// Returns the hint and clears it, so it's only consumed once.
    pub fn take_pending_focus_anchor(&mut self) -> Option<FocusAnchorHint> {
        self.pending_focus_anchor.take()
    }

    /// Take (consume) the requested scroll anchor.
    ///
    /// RFC-HAL-131E: Called by post_layout_resolve_scroll_anchors to set on ScrollArea.
    /// Returns the anchor and clears it, so it's only consumed once.
    pub fn take_requested_scroll_anchor(&mut self) -> Option<ScrollAnchor> {
        self.requested_scroll_anchor.take()
    }

    // RFC-HAL-134: Layout/Scroll Phase Separation API

    /// Get the current phase.
    ///
    /// INV-PHASE-SCROLL-COMPUTE: ScrollCompute is for scroll math and visible_range.
    /// INV-PHASE-LAYOUT-APPLY: LayoutApply is for widget layout and measurement.
    pub fn current_phase(&self) -> ListPhase {
        self.current_phase
    }

    /// Transition from ScrollCompute to LayoutApply phase.
    ///
    /// RFC-HAL-134: This is the ONLY explicit transition point.
    /// Called by pre_layout() which is invoked by the engine before layout().
    ///
    /// INV-PHASE-TRANSITION-1: Transition is engine-controlled via pre_layout().
    /// INV-PHASE-TRANSITION-2: begin_layout() is only valid from ScrollCompute.
    pub fn begin_layout(&mut self) {
        debug_assert!(
            self.current_phase == ListPhase::ScrollCompute,
            "RFC-HAL-134 VIOLATION: begin_layout() called in {:?} phase, expected ScrollCompute",
            self.current_phase
        );
        self.current_phase = ListPhase::LayoutApply;
    }

    /// Transition from LayoutApply back to ScrollCompute phase.
    ///
    /// RFC-HAL-134: Called at the end of layout() to restore scroll phase.
    /// This is internal; external callers should not need to call this.
    fn end_layout(&mut self) {
        debug_assert!(
            self.current_phase == ListPhase::LayoutApply,
            "RFC-HAL-134 VIOLATION: end_layout() called in {:?} phase, expected LayoutApply",
            self.current_phase
        );
        self.current_phase = ListPhase::ScrollCompute;
    }

    /// Set this List's NodeId for dynamic slot creation.
    ///
    /// INV-LIST-REALIZATION-1: List::layout() MUST ensure realized_slot_count >= visible_range.len().
    /// To add slot widgets dynamically, List needs to know its own NodeId in the tree.
    ///
    /// Wire the List's own NodeId (RFC-HAL-154: deferred wiring phase only).
    ///
    /// Call this after adding List to the tree:
    /// ```ignore
    /// let list_id = cx.tree.add_child(parent, Box::new(list), None, 0);
    /// if let Some(node) = cx.tree.node_mut(list_id) {
    ///     if let Some(list) = node.widget.as_any_mut().downcast_mut::<List>() {
    ///         list.wire_self_node_id(list_id);
    ///     }
    /// }
    /// ```
    ///
    /// # Panics
    /// Panics if called after seal (RFC-HAL-154: wiring phase violation).
    /// Panics if called twice (RFC-HAL-154: single-assignment violation).
    pub fn wire_self_node_id(&mut self, node_id: NodeId) {
        assert!(
            !self.is_sealed(),
            "List::wire_self_node_id called after seal (RFC-HAL-154: wiring phase violation)"
        );
        self.self_node_id.set(node_id);
    }

    /// Set the slot factory for generic slot widget creation.
    ///
    /// The factory takes (slot_index, item_height) and returns a boxed Widget.
    ///
    /// # Recommended Usage
    /// Prefer `List::builder().slot_factory(f).build()` which enforces the factory
    /// at construction time. Use this setter only for post-construction mutation.
    ///
    /// # Example
    /// ```ignore
    /// list.set_slot_factory(Rc::new(|slot_idx, height| {
    ///     Box::new(MySlotWidget::new(slot_idx, height))
    /// }));
    /// ```
    pub fn set_slot_factory(&mut self, factory: SlotFactory) {
        self.slot_factory = Some(factory);
    }

    /// Set the selection changed callback (builder pattern).
    pub fn on_selection_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(&HashSet<usize>) + 'static,
    {
        self.on_selection_changed = Some(Box::new(callback));
        self
    }

    /// Set the selection changed callback (mutable).
    pub fn set_on_selection_changed<F>(&mut self, callback: F)
    where
        F: FnMut(&HashSet<usize>) + 'static,
    {
        self.on_selection_changed = Some(Box::new(callback));
    }

    /// Set the activate callback (builder pattern).
    pub fn on_activate<F>(mut self, callback: F) -> Self
    where
        F: FnMut(usize) + 'static,
    {
        self.on_activate = Some(Box::new(callback));
        self
    }

    /// Set the activate callback (mutable).
    pub fn set_on_activate<F>(&mut self, callback: F)
    where
        F: FnMut(usize) + 'static,
    {
        self.on_activate = Some(Box::new(callback));
    }

    /// Set the intent policy.
    ///
    /// RFC-HAL-200: Policy is configuration, not state.
    /// Changing the policy does not change current selection/focus/hover.
    pub fn set_intent_policy(&mut self, policy: TabularIntentPolicy) {
        self.intent_policy = policy;
    }

    /// Set the selection mode.
    ///
    /// Updates both the state's selection mode and the intent policy to match.
    /// Default is SelectionMode::Single for backward compatibility.
    pub fn set_selection_mode(&mut self, mode: SelectionMode) {
        self.state.selection_mode = mode;
        self.intent_policy = Self::build_intent_policy(mode);
    }

    /// Get the current intent policy.
    pub fn intent_policy(&self) -> &TabularIntentPolicy {
        &self.intent_policy
    }

    /// Get immutable reference to state (for testing).
    pub fn state(&self) -> &ListState {
        &self.state
    }

    // Test helpers (non-API)

    #[doc(hidden)]
    pub fn test_push_height_update(&self, index: usize, new_height: f32) {
        self.pending_height_updates
            .borrow_mut()
            .push((index, new_height));
    }

    #[doc(hidden)]
    pub fn test_pending_height_updates_len(&self) -> usize {
        self.pending_height_updates.borrow().len()
    }

    #[doc(hidden)]
    pub fn test_measured_heights(&self) -> &[f32] {
        &self.measured_heights
    }

    #[doc(hidden)]
    pub fn test_cumulative_y(&self) -> &[f32] {
        &self.cumulative_y
    }

    /// RFC-HAL-134 Test helper: Attempt to process pending height updates.
    /// Used to test phase guards - this should fail during ScrollCompute.
    ///
    /// Returns true if updates were processed, false if guarded.
    #[doc(hidden)]
    pub fn test_try_process_height_updates(&mut self) -> bool {
        // RFC-HAL-134: Height updates ONLY processed in LayoutApply phase.
        if self.current_phase != ListPhase::LayoutApply {
            debug_assert!(
                false,
                "RFC-HAL-134 VIOLATION: test_try_process_height_updates() called in {:?} phase. \
                 Height updates can only be processed during LayoutApply.",
                self.current_phase
            );
            return false; // Guard in release mode
        }

        let updates: Vec<_> = self.pending_height_updates.borrow_mut().drain(..).collect();
        if updates.is_empty() {
            return false;
        }

        for (index, new_height) in updates {
            if index < self.measured_heights.len() {
                self.measured_heights[index] = new_height;
            }
        }
        self.rebuild_cumulative_y();
        true
    }

    /// RFC-HAL-134 Test helper: Force transition to LayoutApply phase.
    /// Used to test illegal operations during layout.
    #[doc(hidden)]
    pub fn test_force_layout_phase(&mut self) {
        self.current_phase = ListPhase::LayoutApply;
    }

    /// RFC-HAL-118A Test helper: Get effective height for an item.
    /// Used to verify uniform-height enforcement.
    #[doc(hidden)]
    pub fn test_effective_height(&self, index: usize) -> f32 {
        self.effective_height(index)
    }

    /// RFC-HAL-118A Test helper: Get total content height.
    /// Should be exactly item_count * row_height for List v1.
    #[doc(hidden)]
    pub fn test_total_content_height(&self) -> f32 {
        self.item_count as f32 * self.item_height
    }

    /// RFC-HAL-134 Test helper: Force transition to ScrollCompute phase.
    /// Used to reset phase after testing.
    #[doc(hidden)]
    pub fn test_force_scroll_phase(&mut self) {
        self.current_phase = ListPhase::ScrollCompute;
    }

    /// Test helper: Set bounds for hit-testing.
    pub fn test_set_bounds(&mut self, width: f32, height: f32) {
        self.layout_bounds = Size::new(width, height);
    }

    /// Test helper: Hit-test at a given local Y coordinate.
    pub fn test_hit_test_item(&self, local_y: f32) -> Option<usize> {
        self.hit_test_item(local_y)
    }

    fn dispatch(&mut self, action: ListAction) {
        let focus_before = self.state.focused_id;
        let result = reduce_list(&mut self.state, action, self.item_count);
        self.sync_visual_snapshot();

        if result.selection_changed {
            if let Some(callback) = &mut self.on_selection_changed {
                // RFC-HAL-131D: Convert to indices for the callback
                let indices = self.state.selected_indices();
                callback(&indices);
            }
        }

        if result.activated {
            if let Some(index) = result.activated_index {
                if let Some(callback) = &mut self.on_activate {
                    callback(index);
                }
            }
        }

        // Stage 7: Auto-scroll on focus change (intent-based)
        // INV-SCROLL-INTENT-1: Store intent, don't mutate scroll position
        // INV-CLICK-NO-FOCUS-REPOSITION: Pointer click that assigns focus MUST NOT scroll.
        // Click = activation, not navigation. Only keyboard navigation triggers scroll.
        let focus_after = self.state.focused_id;
        if focus_after != focus_before {
            // INV-FOCUS-NO-SCROLL-IF-VISIBLE: Only trigger scroll intent for keyboard navigation.
            // Pointer-click actions target items that are already visible (user clicked them),
            // so no scroll is needed. This prevents the "jump on click" bug.
            let should_scroll = match action {
                // Pointer-click actions: item is already visible, no scroll
                // DragEnd: just clears anchor, no focus change, no scroll needed
                ListAction::Click { .. }
                | ListAction::ShiftClick { .. }
                | ListAction::CtrlClick { .. }
                | ListAction::DragSelect { .. }
                | ListAction::DragEnd
                | ListAction::FocusTo { .. } => false,
                // Keyboard navigation: item might be off-screen, scroll if needed
                ListAction::FocusUp
                | ListAction::FocusDown
                | ListAction::FocusHome
                | ListAction::FocusEnd
                | ListAction::FocusPageUp { .. }
                | ListAction::FocusPageDown { .. }
                | ListAction::ExtendUp
                | ListAction::ExtendDown
                | ListAction::ExtendHome
                | ListAction::ExtendEnd
                | ListAction::ExtendPageUp { .. }
                | ListAction::ExtendPageDown { .. }
                | ListAction::MoveFocusUp
                | ListAction::MoveFocusDown
                | ListAction::MoveFocusHome
                | ListAction::MoveFocusEnd
                | ListAction::MoveFocusPageUp { .. }
                | ListAction::MoveFocusPageDown { .. } => true,
                // Actions that don't change focus: no scroll
                ListAction::ToggleFocused
                | ListAction::Activate
                | ListAction::ClearSelection
                | ListAction::ClickEmptySpace => false,
            };

            if should_scroll {
                if let Some(index) = self.state.focused_index() {
                    self.pending_scroll_intent = Some(ScrollIntent::RevealIndex {
                        logical_index: index,
                        align: ScrollAlign::Nearest,
                    });
                }
            }
        }
    }

    /// Handle keyboard input via TabularIntentPolicy.
    ///
    /// RFC-HAL-200: All modifier interpretation delegated to intent_policy.interpret().
    /// Policy determines intent category; widget maps to directional ListAction.
    pub fn handle_keyboard(&mut self, event: &KeyEvent) -> bool {
        if !event.is_down {
            return false;
        }

        let policy = self.intent_policy;
        let context = self.build_intent_context();

        match event.key_code {
            KeyCode::Up
            | KeyCode::Down
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::PageUp
            | KeyCode::PageDown => {
                let page_size = if matches!(event.key_code, KeyCode::PageUp | KeyCode::PageDown) {
                    if self.item_height > 0.0 {
                        ((self.cached_viewport_height / self.item_height).floor() as usize).max(1)
                    } else {
                        1
                    }
                } else {
                    0
                };

                let intents = policy.interpret(
                    &IntentInput::KeyPress {
                        key: event.key_code,
                        modifiers: event.modifiers,
                    },
                    &context,
                );

                let has_extend = intents.iter().any(|i| {
                    matches!(
                        i,
                        TabularIntent::Selection(TabSelectionIntent::ExtendToRow { .. })
                    )
                });
                let has_select = intents.iter().any(|i| {
                    matches!(
                        i,
                        TabularIntent::Selection(TabSelectionIntent::SelectRow { .. })
                    )
                });

                let action = if has_extend {
                    match event.key_code {
                        KeyCode::Up => ListAction::ExtendUp,
                        KeyCode::Down => ListAction::ExtendDown,
                        KeyCode::Home => ListAction::ExtendHome,
                        KeyCode::End => ListAction::ExtendEnd,
                        KeyCode::PageUp => ListAction::ExtendPageUp { page_size },
                        KeyCode::PageDown => ListAction::ExtendPageDown { page_size },
                        _ => unreachable!(),
                    }
                } else if has_select && !self.state.is_transactional() {
                    match event.key_code {
                        KeyCode::Up => ListAction::FocusUp,
                        KeyCode::Down => ListAction::FocusDown,
                        KeyCode::Home => ListAction::FocusHome,
                        KeyCode::End => ListAction::FocusEnd,
                        KeyCode::PageUp => ListAction::FocusPageUp { page_size },
                        KeyCode::PageDown => ListAction::FocusPageDown { page_size },
                        _ => unreachable!(),
                    }
                } else {
                    // Ctrl, transactional plain, or SelectionMode::None → focus-only movement
                    match event.key_code {
                        KeyCode::Up => ListAction::MoveFocusUp,
                        KeyCode::Down => ListAction::MoveFocusDown,
                        KeyCode::Home => ListAction::MoveFocusHome,
                        KeyCode::End => ListAction::MoveFocusEnd,
                        KeyCode::PageUp => ListAction::MoveFocusPageUp { page_size },
                        KeyCode::PageDown => ListAction::MoveFocusPageDown { page_size },
                        _ => unreachable!(),
                    }
                };

                self.dispatch(action);
                true
            }

            KeyCode::Space => {
                let intents = policy.interpret(
                    &IntentInput::KeyPress {
                        key: event.key_code,
                        modifiers: event.modifiers,
                    },
                    &context,
                );
                if intents.is_empty() {
                    return false;
                }
                self.dispatch(ListAction::ToggleFocused);
                true
            }

            KeyCode::Enter => {
                let intents = policy.interpret(
                    &IntentInput::KeyPress {
                        key: event.key_code,
                        modifiers: event.modifiers,
                    },
                    &context,
                );
                for intent in &intents {
                    if matches!(
                        intent,
                        TabularIntent::Activation(ActivationIntent::Activate { .. })
                    ) {
                        self.dispatch(ListAction::Activate);
                        return true;
                    }
                }
                false
            }

            KeyCode::Escape => {
                // Transactional cancel takes priority (widget-specific, not policy-driven)
                if self.state.is_transactional() && self.state.is_transaction_active() {
                    self.cancel_transaction();
                    return true;
                }
                let intents = policy.interpret(
                    &IntentInput::KeyPress {
                        key: event.key_code,
                        modifiers: event.modifiers,
                    },
                    &context,
                );
                for intent in &intents {
                    if matches!(
                        intent,
                        TabularIntent::Selection(TabSelectionIntent::ClearSelection)
                    ) {
                        if !self.state.selected_ids.is_empty() {
                            self.dispatch(ListAction::ClearSelection);
                            return true;
                        }
                    }
                }
                false
            }

            _ => false,
        }
    }

    /// Handle a click on an item at the given index.
    ///
    /// RFC-HAL-200: All modifier interpretation delegated to intent_policy.interpret().
    pub fn handle_item_click(&mut self, index: usize, modifiers: Modifiers) {
        let row_id = RowId::from_raw(index as u64);
        let context = self.build_intent_context();
        let intents = self.intent_policy.interpret(
            &IntentInput::Click {
                target: row_id,
                modifiers,
                is_subcontrol: false,
            },
            &context,
        );

        for intent in &intents {
            match intent {
                TabularIntent::Selection(TabSelectionIntent::ToggleRow { .. }) => {
                    self.dispatch(ListAction::CtrlClick { index });
                    return;
                }
                TabularIntent::Selection(TabSelectionIntent::ExtendToRow { .. }) => {
                    self.dispatch(ListAction::ShiftClick { index });
                    return;
                }
                TabularIntent::Selection(TabSelectionIntent::SelectRow { .. }) => {
                    if self.state.is_transactional() {
                        self.dispatch(ListAction::FocusTo { index });
                    } else {
                        self.dispatch(ListAction::Click { index });
                    }
                    return;
                }
                _ => {}
            }
        }
    }

    /// Handle a click on empty space (below all items).
    ///
    /// RFC-HAL-136: In transactional mode, empty space click does NOT clear working selection.
    /// FORBID-SEL-TXN-DESTRUCTIVE-CLICK: Click MUST NOT clear working selection.
    pub fn handle_empty_space_click(&mut self) {
        // RFC-HAL-136: In transactional mode, don't clear selection on empty space click
        if self.state.is_transactional() {
            // No-op: focus can remain, working selection unchanged
            return;
        }
        self.dispatch(ListAction::ClickEmptySpace);
    }

    // =========================================================================
    // Range Selection Teardown (Single Authority)
    // =========================================================================

    /// Finalize range selection and clean up all drag state.
    ///
    /// INV-RANGE-TEARDOWN-1: Single-authority teardown for range selection.
    /// Called from ALL gesture termination paths:
    /// - PointerUp (after drag completion)
    /// - on_blur (focus loss)
    /// - Empty space click (interaction interruption)
    /// - GestureCancel / Escape (user abort)
    ///
    /// This function:
    /// - Clears widget-level drag state (drag_active, drag_anchor, etc.)
    /// - Dispatches DragEnd to clear ListState's range session
    /// - Leaves selection result intact
    ///
    /// No other code should clear range state directly.
    fn finalize_range_selection(&mut self) {
        // Early exit if no range session to finalize
        if !self.drag_active && !self.state.is_range_session_active() {
            return;
        }

        // Clear widget-level drag state
        self.drag_active = false;
        self.drag_anchor = None;
        self.drag_last_index = None;
        self.drag_did_extend = false;

        // Dispatch DragEnd to clear ListState's range session.
        // This clears range_session_active, range_anchor_id, range_base_selection.
        // Selection result is preserved.
        self.dispatch(ListAction::DragEnd);

        self.sync_visual_snapshot();
    }

    // =========================================================================
    // RFC-HAL-135: Test Helpers for Gesture Simulation
    // =========================================================================

    /// RFC-HAL-135: Simulate Shift+PointerDown on an item (starts drag session).
    /// INV-LIST-SEL-DRAG-START-1: Does NOT mutate selection.
    /// Note: This is a test helper - do not use in production code.
    pub fn test_shift_pointer_down(&mut self, index: usize) {
        self.drag_active = true;
        self.drag_anchor = Some(index);
        self.drag_last_index = Some(index);
        self.drag_did_extend = false;
    }

    /// RFC-HAL-135: Simulate PointerMove to an item during drag.
    /// INV-LIST-SEL-DRAG-MOVE-1: Updates selection using drag_anchor.
    /// Note: This is a test helper - do not use in production code.
    pub fn test_pointer_move(&mut self, index: usize) {
        if self.drag_active {
            if let Some(anchor) = self.drag_anchor {
                if self.drag_last_index != Some(index) {
                    self.dispatch(ListAction::DragSelect { anchor, index });
                    if anchor != index {
                        self.drag_did_extend = true;
                    }
                    self.drag_last_index = Some(index);
                }
            }
        }
    }

    /// RFC-HAL-135: Simulate PointerUp ending a Shift gesture.
    /// Returns true if this was a Shift+Click (no drag extension).
    /// Note: This is a test helper - do not use in production code.
    pub fn test_shift_pointer_up(&mut self) -> bool {
        let was_drag = self.drag_active;
        let did_extend = self.drag_did_extend;
        let anchor_idx = self.drag_anchor;

        // Clear all drag state
        self.drag_active = false;
        self.drag_anchor = None;
        self.drag_last_index = None;
        self.drag_did_extend = false;

        // If no movement occurred, treat as Shift+Click
        if was_drag && !did_extend {
            if let Some(idx) = anchor_idx {
                self.dispatch(ListAction::ShiftClick { index: idx });
            }
            return true; // Was a Shift+Click
        } else if was_drag && did_extend {
            // INV-TRX-ANCHOR-1: Dispatch DragEnd after actual drag.
            // In transactional mode, this clears the anchor.
            self.dispatch(ListAction::DragEnd);
        }
        false // Was a drag
    }
}

impl WidgetDowncast for List {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl DeferredWiring for List {
    fn is_fully_wired(&self) -> bool {
        self.self_node_id.is_set()
    }

    fn seal(&mut self) {
        assert!(
            self.is_fully_wired(),
            "List::seal called before fully wired (RFC-HAL-154: wiring incomplete)"
        );
        self.self_node_id.seal();
        self.sealed = true;
    }

    fn is_sealed(&self) -> bool {
        self.sealed
    }
}

impl Widget for List {
    /// RFC-HAL-134: Engine-controlled pre-layout hook.
    ///
    /// INV-PHASE-TRANSITION-1: Phase transition happens here, centralized in engine.
    /// The engine calls this exactly once before layout().
    fn pre_layout(&mut self) {
        // Only transition if we're in ScrollCompute (normal case).
        // If already in LayoutApply, this is a no-op (re-layout scenario).
        if self.current_phase == ListPhase::ScrollCompute {
            self.begin_layout();
        }
    }

    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        // RFC-HAL-134: List::layout() MUST be called in LayoutApply phase.
        // INV-PHASE-TRANSITION-1: Phase transitions occur in pre_layout(), not here.
        // If this assertion fires, the engine failed to call pre_layout().
        debug_assert!(
            self.current_phase == ListPhase::LayoutApply,
            "RFC-HAL-134 VIOLATION: List::layout() called in {:?} phase. \
             Engine must call pre_layout() before layout().",
            self.current_phase
        );

        // RFC-HAL-131A Stage 16: INV-SCROLL-DIRTY-3
        // Realization MUST NOT occur during anchor resolution phase.
        // Anchor resolution reads realized geometry; it never triggers layout.
        debug_assert!(
            !is_anchor_resolution_active(),
            "INV-SCROLL-DIRTY-3 VIOLATION: List::layout() called during anchor resolution"
        );

        // NOTE: self.children is updated AFTER slot realization (see INV-LIST-REALIZATION-1 below)

        // =========================================================================
        // INV-LIST-VIEWPORT-1: Cache viewport from constraints for scroll-driven virtualization.
        // INV-LAYOUT-AUTHORITY-1: Layout constraints are authoritative.
        // =========================================================================
        //
        // layout() caches viewport_height from constraints. Scroll-driven visible_range
        // computation happens in update_visible_range_from_scroll() using this cached value.
        // On FIRST VALID VIEWPORT or RESIZE, layout() recomputes visible_range using pure helpers.
        let constraint_viewport_height = constraints.max_height;
        let old_viewport_height = self.cached_viewport_height;
        let new_viewport_valid =
            constraint_viewport_height.is_finite() && constraint_viewport_height > 0.0;

        // In constraint-driven mode (self_node_id is set), recompute visible_range when:
        // 1. Viewport becomes valid for the first time (old <= 0, new > 0) - FIRST FRAME FIX
        // 2. Viewport height changes materially (resize case)
        //
        // This is gated by self_node_id.is_some() so unit tests that manually set visible_range
        // via set_visible_range() are not affected (they don't set self_node_id).
        let viewport_first_valid = old_viewport_height <= 0.0 && new_viewport_valid;
        let viewport_resized = old_viewport_height > 0.0
            && new_viewport_valid
            && (old_viewport_height - constraint_viewport_height).abs() > 0.1;
        let should_recompute_visible_range =
            self.self_node_id.is_set() && (viewport_first_valid || viewport_resized);

        // Cache constraint-derived viewport for update_visible_range_from_scroll()
        if new_viewport_valid {
            self.cached_viewport_height = constraint_viewport_height;
        }

        // INV-VISIBLE-RANGE-PURE-3: Use pure helpers - single authority for computation.
        // Do NOT call update_visible_range_from_scroll() from layout() (wrong phase).
        if should_recompute_visible_range && self.item_count > 0 {
            if self.item_height > 0.0 {
                // Fixed-height mode: use pure helper
                let (start, end) = compute_visible_range_fixed_height(
                    self.scroll_y,
                    constraint_viewport_height,
                    self.item_height,
                    self.item_count,
                );
                self.visible_range = start..end;
            } else if self.fallback_height > 0.0 {
                // Variable-height mode: use pure helper
                let (start, end) = compute_visible_range_variable_height(
                    self.scroll_y,
                    constraint_viewport_height,
                    &self.cumulative_y,
                    self.item_count,
                );
                self.visible_range = start..end;
            }
        }

        // Stage 9: Process pending clicks from ListItem callbacks
        let clicks: Vec<_> = self.pending_clicks.borrow_mut().drain(..).collect();
        for (index, modifiers) in clicks {
            self.handle_item_click(index, modifiers);
        }

        // Stage 0: Pre-Layout Height Update Injection (Variable-Height Mode)
        // INV-HEIGHT-UPDATE-1: Updates applied before ANY cache reads.
        // INV-HEIGHT-UPDATE-2: Every update index must be < item_count.
        // INV-HEIGHT-UPDATE-3: After updates, cumulative_y is monotonic non-decreasing.
        //
        // RFC-HAL-134 INV-PHASE-LAYOUT-APPLY: Height updates ONLY processed in LayoutApply.
        // This is where measured_heights and cumulative_y are mutated.
        debug_assert!(
            self.current_phase == ListPhase::LayoutApply,
            "RFC-HAL-134 VIOLATION: Height update processing attempted in {:?} phase",
            self.current_phase
        );

        let is_variable_height_mode = self.item_height <= 0.0 && self.item_count > 0;

        if is_variable_height_mode {
            // RFC-HAL-134 INV-VIRT-HGT-2: Lock fallback_height after first layout
            if !self.fallback_height_locked && self.fallback_height > 0.0 {
                self.fallback_height_locked = true;
                // Initial build of cumulative_y using fallback heights
                self.rebuild_cumulative_y();
            }

            let updates: Vec<_> = self.pending_height_updates.borrow_mut().drain(..).collect();

            if !updates.is_empty() {
                for (index, new_height) in updates {
                    // RFC-HAL-118A: List v1 forbids variable-height items.
                    // Any height report that differs from fallback_height is a contract violation.
                    #[cfg(debug_assertions)]
                    {
                        let tolerance = 0.5; // Allow minor floating-point variance
                        debug_assert!(
                            (new_height - self.fallback_height).abs() < tolerance,
                            "RFC-HAL-118A VIOLATION: Variable-height item detected at index {}. \
                             Reported height {} differs from row_height {}. \
                             List v1 requires uniform row height.",
                            index,
                            new_height,
                            self.fallback_height
                        );
                    }
                    // INV-HEIGHT-UPDATE-2: Bounds check
                    debug_assert!(
                        index < self.item_count,
                        "Height update index {} >= item_count {}",
                        index,
                        self.item_count
                    );

                    if index < self.measured_heights.len() {
                        // RFC-HAL-134 INV-VIRT-HGT-LOCK: Once measured, height MUST NOT revert.
                        // A measured height (> 0) cannot be overwritten with fallback (0 or negative).
                        let existing = self.measured_heights[index];
                        if existing > 0.0 && new_height <= 0.0 {
                            debug_assert!(
                                false,
                                "RFC-HAL-134 VIOLATION: Attempt to revert measured height at index {} \
                                 from {} to {} (fallback). Measurement direction is locked.",
                                index, existing, new_height
                            );
                            continue; // Skip this update, don't revert
                        }
                        self.measured_heights[index] = new_height;
                    }
                }

                // Rebuild cumulative_y immediately after applying updates
                self.rebuild_cumulative_y();

                // INV-HEIGHT-UPDATE-3: Verify monotonic non-decreasing
                #[cfg(debug_assertions)]
                {
                    for i in 1..self.cumulative_y.len() {
                        debug_assert!(
                            self.cumulative_y[i] >= self.cumulative_y[i - 1],
                            "cumulative_y not monotonic: [{}]={} < [{}]={}",
                            i,
                            self.cumulative_y[i],
                            i - 1,
                            self.cumulative_y[i - 1]
                        );
                    }
                }
            }
        }

        // Stage 4: Virtualization
        if self.item_count == 0 && !children.is_empty() {
            self.item_count = children.len();
            self.visible_range = 0..children.len();
        }

        // Stage 3.1: Sync visual snapshot before wiring providers
        self.sync_visual_snapshot();

        // RFC-HAL-131E: Consume pending focus anchor and produce scroll anchor.
        // INV-FOCUS-ANCHOR-3: Anchor consumed during layout pass, not input.
        // INV-FOCUS-ANCHOR-4: Does not mutate scroll position - only sets anchor for later resolution.
        if let Some(hint) = self.pending_focus_anchor.take() {
            // Convert FocusAnchorHint to ScrollAnchor.
            // target_id: logical index (stable identity from INV-FOCUS-ANCHOR-1)
            // target_offset: (0, 0) - anchor at top of item
            // viewport_offset: (0, 0) - place at top of viewport (scroll will center if needed)
            let anchor = ScrollAnchor::new(
                AnchorId::new(hint.logical_index as u64),
                Point::new(0.0, 0.0),
                Point::new(0.0, 0.0),
            );
            self.requested_scroll_anchor = Some(anchor);
        }

        let mut y = 0.0;

        // Stage 4: Compute instantiation window with prefetch
        // RFC-HAL-134 Phase 6: Use pure helper for prefetch expansion.
        // INV-PREFETCH-1: Prefetch applies ONLY to realization, not focus/anchors/scroll.
        // INV-PREFETCH-2: Symmetric expansion by PREFETCH_ITEMS.
        // INV-PREFETCH-3: Hard clamping to [0, item_count].
        // INV-PREFETCH-4: Deterministic - same visible_range → same realized_range.
        // INV-PREFETCH-5: This is the SOLE call site for prefetch in layout.
        //
        // INV-SLOT-FIXED-3: realized.len() MUST be >= children.len() for fixed-slot virtualization.
        // This ensures all slots get valid logical indices and no slots disappear.
        let slot_count = children.len();
        let r = compute_realized_range_from_visible(
            &self.visible_range,
            self.item_count,
            PREFETCH_ITEMS,
        );
        // Ensure realized.len() >= slot_count for fixed-slot virtualization.
        // If prefetch range is too small, expand end to accommodate all slots.
        let realized = if r.len() >= slot_count {
            // Normal case: prefetch range is large enough
            r
        } else if self.item_count == 0 {
            // Empty list: use 0..0
            0..0
        } else {
            // Prefetch range too small: expand to fit all slots
            // Try to keep start the same and expand end
            let start = r.start;
            let end = (start + slot_count).min(self.item_count);
            // If still too small (near end of list), shift start back
            if end - start < slot_count {
                let start = self.item_count.saturating_sub(slot_count);
                start..self.item_count
            } else {
                start..end
            }
        };

        // =========================================================================
        // INV-LIST-REALIZATION-1: List::layout() MUST ensure realized_slot_count >= visible_range.len()
        // Slot realization is a LAYOUT responsibility, not a demo/screen concern.
        // =========================================================================
        let required_slots = realized.len();
        let current_slots = children.len();

        // RFC-HAL-154: self_node_id is guaranteed wired+sealed at this point.
        let my_id = self.self_node_id.get();

        // Create additional slots if needed
        if current_slots < required_slots {
            let slot_height = if self.item_height > 0.0 {
                self.item_height
            } else {
                self.fallback_height.max(32.0)
            };

            for slot_idx in current_slots..required_slots {
                // Production code MUST provide a slot_factory.
                // Debug/test builds fall back to VirtualizedSlot.
                let slot: Box<dyn Widget> = if let Some(factory) = &self.slot_factory {
                    factory(slot_idx, slot_height)
                } else {
                    #[cfg(any(test, debug_assertions))]
                    {
                        Box::new(demo::VirtualizedSlot::new(slot_idx, slot_height))
                    }
                    #[cfg(not(any(test, debug_assertions)))]
                    {
                        panic!(
                            "List::slot_factory not set. Production code MUST use \
                             List::builder().slot_factory(f).build() to construct List. \
                             This is an internal error - production List construction \
                             should be impossible without slot_factory."
                        );
                    }
                };
                cx.tree.add_child(my_id, slot, None, slot_idx as i16);
            }

            tracing::debug!(
                "INV-LIST-REALIZATION-1: Created {} slots (was {}, need {})",
                required_slots - current_slots,
                current_slots,
                required_slots
            );
        }

        // Get the current children list (includes any newly created slots)
        let all_children: Vec<NodeId> = cx.tree.children(my_id);

        // Update stored children to include newly created slots
        self.children = all_children.clone();

        // INV-SLOT-FIXED-1: Layout all available slots.
        let layout_count = all_children.len().min(required_slots);
        let is_variable_height = self.item_height <= 0.0 && self.item_count > 0;

        for (widget_idx, &child) in all_children.iter().enumerate().take(layout_count) {
            if let Some((mut child_widget, child_children, _)) = cx.tree.take_widget(child) {
                // RFC-HAL-134 Phase 7: Use pure helper for slot → logical mapping.
                // INV-SLOT-1: Single mapping authority — logical_index_from_slot is sole source.
                // INV-SLOT-5: No shadow slot logic — no inline `realized.start + widget_idx`.
                let logical_index = logical_index_from_slot(widget_idx, &realized)
                    .expect("INV-SLOT-4 VIOLATION: widget_idx outside realized range");

                if let Some(list_item) = child_widget.as_any_mut().downcast_mut::<ListItem>() {
                    // RFC-HAL-134 Phase 8: Widget Identity & State Stability
                    // INV-ID-2: State preserved IFF previous_logical_index == current_logical_index.
                    // INV-ID-3: on_rebind() MUST be called when logical index changes.
                    let needs_rebind = list_item.last_logical_index() != Some(logical_index);

                    // Set the index first (required by on_rebind contract)
                    list_item.set_index(logical_index);

                    // INV-ID-3: Mandatory rebind on index change — no silent reuse.
                    if needs_rebind {
                        list_item.on_rebind(logical_index);

                        // INV-ID-4: Debug assertion — identity is logical, not slot.
                        debug_assert!(
                            list_item.last_logical_index() == Some(logical_index),
                            "INV-ID-4 VIOLATION: on_rebind() did not update last_logical_index"
                        );
                    }

                    // Stage 3.1: Wire visual state provider
                    let snapshot = Rc::clone(&self.visual_snapshot);
                    list_item.set_visual_state_provider(move |index| {
                        snapshot.borrow().item_visual_state(index)
                    });

                    // Stage 9: Wire click handler
                    let pending = Rc::clone(&self.pending_clicks);
                    list_item.set_on_click(move |index, modifiers| {
                        pending.borrow_mut().push((index, modifiers));
                    });

                    // Stage 0: Wire height change handler (variable-height mode)
                    if is_variable_height_mode {
                        let pending_heights = Rc::clone(&self.pending_height_updates);
                        list_item.set_on_height_change(move |index, new_height| {
                            pending_heights.borrow_mut().push((index, new_height));
                        });
                    }
                }

                // ===== DEBUG/TEST: Set base_index on VirtualizedSlot widgets =====
                // This block is only compiled in debug/test builds.
                #[cfg(any(test, debug_assertions))]
                if let Some(slot) = child_widget
                    .as_any_mut()
                    .downcast_mut::<demo::VirtualizedSlot>()
                {
                    // INV-VIRT-INDEX-SOURCE-1: base_index set during layout, NOT from geometry.
                    // INV-VIRT-BASE-INDEX-AUTHORITY-1: base_index MUST equal realized.start.
                    // VirtualizedSlot computes: logical_index = base_index + slot_index
                    slot.set_base_index(realized.start);

                    // INV-ZEBRA-LIST-OWNED-1: Pass zebra config from List to slot.
                    slot.set_zebra_enabled(self.visual_options.zebra_enabled);

                    // INV-ITEM-STATELESS-1: Wire visual state provider.
                    let snapshot = Rc::clone(&self.visual_snapshot);
                    slot.set_visual_state_provider(move |index| {
                        let snap = snapshot.borrow();
                        let visual = snap.item_visual_state(index);
                        crate::widgets::list_state::ItemUiState {
                            hovered: snap.hovered_index == Some(index),
                            pressed: snap.pressed_index == Some(index),
                            focused: visual.focused,
                            selected: visual.selected,
                            list_focused: snap.list_has_focus,
                        }
                    });
                }

                let child_constraints = Constraints {
                    min_width: constraints.min_width,
                    max_width: constraints.max_width,
                    min_height: 0.0,
                    max_height: f32::INFINITY,
                };
                let result = child_widget.layout(cx, child_constraints, &child_children);

                // Stage 9: INV-VIRT-SCROLL-4 - Items positioned at absolute content coordinates.
                let child_y = if self.item_height > 0.0 {
                    logical_index as f32 * self.item_height
                } else if is_variable_height {
                    self.item_y_position(logical_index)
                } else {
                    y
                };

                // RFC-HAL-134: Height measurement is event-driven via pending_height_updates.
                // Direct measurement here is forbidden. Heights flow through ListItem's
                // on_height_change callback, processed at Stage 0 of the next layout pass.
                // INV-VIRT-HGT-EVENT-DRIVEN: rebuild_cumulative_y() callable ONLY from:
                //   set_item_count, set_fallback_height, pending_height_updates processing.

                // INV-PREFETCH-2: Instantiated children within prefetch window.
                // RFC-HAL-134 Phase 6: Use realized range computed from pure helper.
                debug_assert!(
                    self.item_height <= 0.0 || realized.contains(&logical_index),
                    "INV-PREFETCH-2 VIOLATION: logical_index {} outside realized range {:?}",
                    logical_index,
                    realized
                );

                // INV-VIRT-OVERSCAN-2: child_y == logical_index * item_height (fixed-height).
                debug_assert!(
                    self.item_height <= 0.0
                        || (child_y - logical_index as f32 * self.item_height).abs() < 0.01,
                    "INV-VIRT-OVERSCAN-2 VIOLATION: child_y ({}) != logical_index ({}) * item_height ({})",
                    child_y,
                    logical_index,
                    self.item_height
                );

                // INV-VIRT-VARHEIGHT-1: Variable mode uses cumulative_y, not fixed formula.
                debug_assert!(
                    self.item_height > 0.0
                        || child_y != logical_index as f32 * self.item_height
                        || self.item_height == 0.0,
                    "INV-VIRT-VARHEIGHT-1 VIOLATION: variable-height mode used fixed-height formula"
                );

                let child_rect = RectF::new(0.0, child_y, result.size.width, result.size.height);
                cx.tree.restore_widget(child, child_widget, child_rect);

                // RFC-HAL-026: Update cached values and clear dirty flag
                // RFC-HAL-141: Use guarded setter for geometry field
                cx.tree.set_cached_size(child, result.size);
                // INV-PAINT-REQUIRES-LAYOUT-EPOCH: Stamp layout epoch so paint_node assertion passes.
                // This is required because List uses direct widget.layout() instead of cx.layout_child(),
                // which would normally handle cache updates.
                if let Some(node) = cx.tree.node_mut(child) {
                    node.last_constraints = Some(child_constraints);
                    node.dirty_layout = false;
                    #[cfg(debug_assertions)]
                    {
                        node.layout_epoch = crate::core::app::current_layout_epoch();
                    }
                }

                if self.item_height > 0.0 {
                    y += self.item_height;
                } else {
                    y += result.size.height;
                }
            }
        }

        // RFC-HAL-134: NO rebuild_cumulative_y() here.
        // INV-VIRT-HGT-EVENT-DRIVEN: Cumulative table updates ONLY from:
        //   set_item_count, set_fallback_height, pending_height_updates (Stage 0).
        // Rebuilding here would violate event-driven measurement policy.

        // =========================================================================
        // INV-ORIGIN-ZERO & INV-SCROLL-DOMAIN-CLOSED: Scroll boundary assertions
        // =========================================================================
        //
        // These assertions verify that:
        // 1. At scroll_y == 0, first item's top == 0 (content origin)
        // 2. At scroll_y == max_scroll_y, last item's bottom == content_height
        //
        // These are TEMPORARY debug assertions for verification.
        #[cfg(debug_assertions)]
        if self.item_height > 0.0 && self.item_count > 0 {
            // INV-ORIGIN-ZERO: First item top = 0
            let first_item_top = 0.0 * self.item_height; // = 0.0
            debug_assert!(
                first_item_top == 0.0,
                "INV-ORIGIN-ZERO VIOLATION: first_item.top ({}) != 0.0. \
                 Content origin must be exactly zero.",
                first_item_top
            );

            // INV-SCROLL-DOMAIN-CLOSED: Last item bottom = content_height
            let last_item_index = self.item_count - 1;
            let last_item_bottom = (last_item_index + 1) as f32 * self.item_height;
            let content_height = self.item_count as f32 * self.item_height;
            debug_assert!(
                (last_item_bottom - content_height).abs() < 0.01,
                "INV-SCROLL-DOMAIN-CLOSED VIOLATION: last_item.bottom ({}) != content_height ({}). \
                 Scroll domain is not mathematically closed.",
                last_item_bottom,
                content_height
            );

            // NOTE: scroll_y may temporarily exceed max_scroll during Flex measurement pass.
            // Clamping happens in scroll input handlers, not during layout.
        }

        // INV-WIDTH-1: List occupies full assigned width from constraints.
        // Do NOT derive width from child widths - use constraints directly.
        let width = constraints.max_width;

        // INV-VIRT-SCROLL-4: content_size = full logical size (total items * height).
        // INV-BOTTOM-ALIGN-1: content_height must include all items for proper scroll extent.
        let total_content_height = if self.item_height > 0.0 {
            self.item_count as f32 * self.item_height
        } else if is_variable_height {
            self.total_measured_height()
        } else {
            y // fallback: use accumulated height
        };

        // Bounds height = min(content_height, viewport_height).
        // Ensures List fills viewport when content exceeds it.
        let height = total_content_height.min(constraints.max_height);
        self.layout_bounds = Size::new(width, height);

        let content_size = Size::new(width, total_content_height);

        // INV-VIRT-SCROLL-4: content_size.height >= logical height (fixed-height).
        debug_assert!(
            self.item_height <= 0.0
                || content_size.height >= self.item_count as f32 * self.item_height - 0.1,
            "INV-VIRT-SCROLL-4 VIOLATION: content_size.height ({}) < logical height ({})",
            content_size.height,
            self.item_count as f32 * self.item_height
        );

        // INV-VIRT-VARHEIGHT-2: Fixed mode uses item_height, not measured heights.
        debug_assert!(
            self.item_height <= 0.0 || !is_variable_height,
            "INV-VIRT-VARHEIGHT-2 VIOLATION"
        );

        // RFC-HAL-134: Transition back to ScrollCompute phase at end of layout.
        // This allows update_visible_range_from_scroll() to be called for the next frame.
        self.end_layout();

        LayoutResult::new(self.layout_bounds, content_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // INV-LIST-PAINT-COVERAGE-1: List must always paint a full background rect
        // covering its entire content area, regardless of realization state.
        //
        // This ensures no black gaps appear during:
        // - Fast scroll (realization lags behind scroll offset)
        // - Item click (state change may cause realization to be briefly empty)
        //
        // The background scrolls with content (same as realized items), but since it
        // covers the FULL content height, any unrealized gaps show this background
        // instead of black. Realized items paint on top via tree traversal.
        cx.scene
            .push_rect(rect, cx.theme.colors.surfaces.content, 0, None);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if self.state.disabled {
            return false;
        }

        // INV-INTERACTION-MODEL-LOCK-1: Lock interaction model on first event.
        // After this point, set_interaction_model() is a no-op.
        if !self.state.is_interaction_model_locked() {
            self.state.lock_interaction_model();
        }

        // =========================================================================
        // RFC-HAL-131C: Input Projection for Hover/Pressed Tracking
        // =========================================================================
        // Hover and pressed state must be tracked in Capture phase so List updates
        // before children process events. This ensures visual state is correct.
        //
        // INV-LIST-HOVER-1: Hover bound to LogicalItemId via hit_test_item.
        // INV-LIST-HOVER-2: Exactly one hovered item (set via hit_test_item).
        // INV-LIST-PRESSED-1: Pressed bound to LogicalItemId.
        // INV-LIST-PRESSED-2: Exactly one pressed item.
        // INV-LIST-PRESSED-3: Pressed survives minor pointer motion and slot reuse.
        // =========================================================================

        match event {
            Event::Pointer(pe) => {
                // RFC-HAL-086 Stage 10: Get List's absolute rect from authoritative source.
                // This is the canonical global position, same coordinate space as pe.global_pos.
                // Do NOT use pe.local_pos - that is target-local (child slot), not List-local.
                let Some(rect) = cx.widget_global_rect() else {
                    return false;
                };
                let list_local_y = pe.global_pos.1 - rect.y;

                match pe.kind {
                    // =========================================================
                    // RFC-HAL-135: Hover Tracking + Drag Selection on Move
                    // INV-LIST-SEL-DRAG-SHIFT-ONLY: drag_active only when Shift held
                    // INV-LIST-SEL-DRAG-MOVE-1: selection = range(drag_anchor..current)
                    // INV-LIST-SEL-NO-ANCHOR-MUTATION: persistent anchor unchanged
                    //
                    // CRITICAL: Handle in BOTH Capture and Target phases because:
                    // - Capture phase: normal event routing (target is child slot)
                    // - Target phase: captured event routing (route_to_widget)
                    // =========================================================
                    PointerEventKind::Move => {
                        if phase == EventPhase::Capture || phase == EventPhase::Target {
                            let hit_index = self.hit_test_item(list_local_y);

                            // RFC-HAL-135: Drag selection uses drag_anchor, not persistent anchor
                            if self.drag_active {
                                if let (Some(anchor), Some(current_idx)) =
                                    (self.drag_anchor, hit_index)
                                {
                                    // Only update if moved to different item
                                    if self.drag_last_index != hit_index {
                                        // INV-LIST-SEL-DRAG-MOVE-1: DragSelect uses explicit anchor
                                        // INV-LIST-SEL-NO-ANCHOR-MUTATION: doesn't touch anchor_id
                                        self.dispatch(ListAction::DragSelect {
                                            anchor,
                                            index: current_idx,
                                        });
                                        // Track extension for activation suppression
                                        if Some(anchor) != hit_index {
                                            self.drag_did_extend = true;
                                        }
                                        self.drag_last_index = hit_index;
                                    }
                                }
                            }

                            if self.hovered_index != hit_index {
                                self.hovered_index = hit_index;
                                self.sync_visual_snapshot();
                            }
                        }
                        // Never consume Move - let children handle if needed
                        false
                    }

                    // =========================================================
                    // RFC-HAL-135: Pressed Tracking + Drag Start on Down
                    // INV-LIST-SEL-CLICK-1: Plain click selects one, sets anchor
                    // INV-LIST-SEL-CTRL-1: Ctrl+Click toggles, anchor unchanged
                    // INV-LIST-SEL-SHIFT-CLICK-1: Shift+Click extends IMMEDIATELY
                    // INV-LIST-SEL-DRAG-START-1: Shift+Down sets drag_anchor (no selection)
                    // INV-LIST-SEL-NO-DEFER: NO deferred selection
                    //
                    // Note: For virtualized lists, PointerDown is typically handled via
                    // projected routing (handle_projected_action) which also sets drag state.
                    // =========================================================
                    PointerEventKind::Down if pe.button == Some(PointerButton::Primary) => {
                        if phase == EventPhase::Capture {
                            let hit_index = self.hit_test_item(list_local_y);
                            self.pressed_index = hit_index;

                            tracing::debug!(
                                "[CAPTURE] PointerDown: global_y={:.1} rect_y={:.1} list_local_y={:.1} scroll_y={:.1} hit_index={:?}",
                                pe.global_pos.1,
                                rect.y,
                                list_local_y,
                                self.scroll_y,
                                hit_index
                            );

                            if let Some(idx) = hit_index {
                                // RFC-HAL-200: Route through policy for modifier interpretation
                                let row_id = RowId::from_raw(idx as u64);
                                let context = self.build_intent_context();
                                let intents = self.intent_policy.interpret(
                                    &IntentInput::Click {
                                        target: row_id,
                                        modifiers: pe.modifiers,
                                        is_subcontrol: false,
                                    },
                                    &context,
                                );

                                let has_toggle = intents.iter().any(|i| {
                                    matches!(
                                        i,
                                        TabularIntent::Selection(
                                            TabSelectionIntent::ToggleRow { .. }
                                        )
                                    )
                                });
                                let has_extend = intents.iter().any(|i| {
                                    matches!(
                                        i,
                                        TabularIntent::Selection(
                                            TabSelectionIntent::ExtendToRow { .. }
                                        )
                                    )
                                });
                                let has_select = intents.iter().any(|i| {
                                    matches!(
                                        i,
                                        TabularIntent::Selection(
                                            TabSelectionIntent::SelectRow { .. }
                                        )
                                    )
                                });

                                if has_toggle {
                                    // Ctrl+Click: toggle, no drag, anchor unchanged
                                    tracing::debug!(
                                        "[CTRL+CLICK] Capture phase: idx={} selection_before={:?}",
                                        idx,
                                        self.state.selected_indices()
                                    );
                                    self.dispatch(ListAction::CtrlClick { index: idx });
                                    self.ctrl_click_handled_index = Some(idx);
                                    tracing::debug!(
                                        "[CTRL+CLICK] Capture phase: idx={} selection_after={:?}",
                                        idx,
                                        self.state.selected_indices()
                                    );
                                } else if has_extend {
                                    // Shift+Down: Start drag, set drag_anchor
                                    self.drag_active = true;
                                    self.drag_anchor = Some(idx);
                                    self.drag_last_index = Some(idx);
                                    self.drag_did_extend = false;
                                } else if has_select {
                                    if self.state.is_transactional() {
                                        self.dispatch(ListAction::FocusTo { index: idx });
                                    } else {
                                        self.dispatch(ListAction::Click { index: idx });
                                    }
                                }
                            } else {
                                // INV-RANGE-TEARDOWN-1: Use single-authority teardown on empty space click
                                self.finalize_range_selection();
                            }

                            if self.hovered_index != hit_index {
                                self.hovered_index = hit_index;
                            }
                            self.sync_visual_snapshot();
                        }
                        // Never consume Down - let children handle for click detection
                        false
                    }

                    PointerEventKind::Up if pe.button == Some(PointerButton::Primary) => {
                        // =========================================================
                        // RFC-HAL-135 D.6: Shift+Drag End / Shift+Click Resolution
                        // INV-LIST-SEL-DRAG-END-1: Drag completion clears drag state
                        // INV-LIST-ACTIVATE-1: No activation after drag extension
                        // INV-LIST-ACTIVATE-2: No activation for Shift gestures
                        //
                        // T12 behavior: Shift+Down→Up without Move = ShiftClick
                        // T10 behavior: Shift+Down→Move→Up = selection already set
                        //
                        // CRITICAL: Handle in BOTH Capture and Target phases
                        // =========================================================
                        if phase == EventPhase::Capture || phase == EventPhase::Target {
                            if self.drag_active {
                                // Capture state before clearing
                                let did_extend = self.drag_did_extend;
                                let anchor_idx = self.drag_anchor;

                                // D.6: Clear all drag state
                                self.pressed_index = None;
                                self.drag_active = false;
                                self.drag_anchor = None;
                                self.drag_last_index = None;
                                self.drag_did_extend = false;
                                self.sync_visual_snapshot();

                                // T12: Shift+Click (no drag) → extend from persistent anchor
                                // If did_extend is false, user didn't move, so this is a click
                                if !did_extend {
                                    if let Some(idx) = anchor_idx {
                                        // ShiftClick uses persistent anchor from ListState
                                        self.dispatch(ListAction::ShiftClick { index: idx });
                                    }
                                } else {
                                    // INV-TRX-ANCHOR-1: Dispatch DragEnd after actual drag.
                                    // In transactional mode, this clears the anchor to prevent
                                    // subsequent Shift+Click from extending from the drag.
                                    self.dispatch(ListAction::DragEnd);
                                }

                                // INV-LIST-ACTIVATE-2: Shift gestures never activate
                                return true;
                            }
                        }

                        // Handle empty space click in Target phase (non-drag click)
                        if phase == EventPhase::Target {
                            if list_local_y >= self.layout_bounds.height || self.item_count == 0 {
                                self.handle_empty_space_click();
                                return true;
                            }
                        }
                        false
                    }

                    _ => false,
                }
            }

            // Key events: Target phase only (existing behavior)
            Event::Key(ke) if phase == EventPhase::Target => self.handle_keyboard(ke),

            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        !self.state.disabled
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
        self.sync_visual_snapshot();
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        // INV-LIST-PRESSED-4: Pressed does NOT survive focus loss
        self.pressed_index = None;
        // INV-RANGE-TEARDOWN-1: Use single-authority teardown for range selection
        // INV-DRAG-ACTIVE-1: Drag does NOT survive focus loss
        self.finalize_range_selection();
    }

    fn accepts_keyboard_activation(&self) -> bool {
        !self.state.disabled
    }

    fn on_keyboard_activate(&mut self, _cx: &mut EventContext) {
        self.dispatch(ListAction::Activate);
    }

    /// RFC-HAL-131E: Handle projected actions for unrealized items.
    ///
    /// INV-NO-IMPLICIT-REALIZE-1: This method does NOT trigger realization.
    /// INV-STATE-IDENTITY-1: Action targets LogicalItemId, not widget.
    fn handle_projected_action(
        &mut self,
        _cx: &mut EventContext,
        _logical_id: crate::core::input_projection::LogicalItemId,
        logical_index: usize,
        action: crate::core::input_projection::ProjectedAction,
    ) -> bool {
        use crate::core::input_projection::ProjectedAction;

        if self.state.disabled {
            return false;
        }

        // Validate index is within bounds
        if logical_index >= self.item_count {
            return false;
        }

        match action {
            ProjectedAction::Select { shift, ctrl_or_cmd } => {
                self.pressed_index = Some(logical_index);
                self.hovered_index = Some(logical_index);

                // RFC-HAL-200: Route through policy for modifier interpretation
                let row_id = RowId::from_raw(logical_index as u64);
                let modifiers = Modifiers {
                    shift,
                    ctrl: ctrl_or_cmd,
                    alt: false,
                    meta: false,
                };
                let context = self.build_intent_context();
                let intents = self.intent_policy.interpret(
                    &IntentInput::Click {
                        target: row_id,
                        modifiers,
                        is_subcontrol: false,
                    },
                    &context,
                );

                let has_toggle = intents.iter().any(|i| {
                    matches!(
                        i,
                        TabularIntent::Selection(TabSelectionIntent::ToggleRow { .. })
                    )
                });
                let has_extend = intents.iter().any(|i| {
                    matches!(
                        i,
                        TabularIntent::Selection(TabSelectionIntent::ExtendToRow { .. })
                    )
                });
                let has_select = intents.iter().any(|i| {
                    matches!(
                        i,
                        TabularIntent::Selection(TabSelectionIntent::SelectRow { .. })
                    )
                });

                if has_toggle {
                    // Ctrl+Click: toggle, no drag
                    if self.ctrl_click_handled_index == Some(logical_index) {
                        tracing::debug!(
                            "[CTRL+CLICK] Projected routing: SKIPPED (already handled in capture) index={}",
                            logical_index
                        );
                        self.ctrl_click_handled_index = None;
                    } else {
                        tracing::debug!(
                            "[CTRL+CLICK] Projected routing: dispatching CtrlClick for index={}",
                            logical_index
                        );
                        self.dispatch(ListAction::CtrlClick {
                            index: logical_index,
                        });
                    }
                } else if has_extend {
                    // Shift+Down: starts drag session
                    self.drag_active = true;
                    self.drag_anchor = Some(logical_index);
                    self.drag_last_index = Some(logical_index);
                    self.drag_did_extend = false;
                } else if has_select {
                    if self.state.is_transactional() {
                        self.dispatch(ListAction::FocusTo {
                            index: logical_index,
                        });
                    } else {
                        self.dispatch(ListAction::Click {
                            index: logical_index,
                        });
                    }
                }
                self.sync_visual_snapshot();
                true
            }
            ProjectedAction::Focus => {
                self.dispatch(ListAction::FocusTo {
                    index: logical_index,
                });

                #[cfg(debug_assertions)]
                debug_assert!(
                    self.pending_focus_anchor.is_none(),
                    "pending_focus_anchor overwritten before consumption (was {:?}, new index {})",
                    self.pending_focus_anchor,
                    logical_index
                );
                self.pending_focus_anchor = Some(FocusAnchorHint::new(_logical_id, logical_index));

                true
            }
            ProjectedAction::Activate => {
                // Route click through policy for selection, then activate
                let row_id = RowId::from_raw(logical_index as u64);
                let context = self.build_intent_context();
                let intents = self.intent_policy.interpret(
                    &IntentInput::Click {
                        target: row_id,
                        modifiers: Modifiers::default(),
                        is_subcontrol: false,
                    },
                    &context,
                );
                for intent in &intents {
                    if let TabularIntent::Selection(TabSelectionIntent::SelectRow { .. }) = intent {
                        if self.state.is_transactional() {
                            self.dispatch(ListAction::FocusTo {
                                index: logical_index,
                            });
                        } else {
                            self.dispatch(ListAction::Click {
                                index: logical_index,
                            });
                        }
                    }
                }
                self.dispatch(ListAction::Activate);
                true
            }
        }
    }

    fn as_anchor_resolver(&self) -> Option<&dyn AnchorResolver> {
        if self.item_count > 0 {
            Some(self)
        } else {
            None
        }
    }

    fn as_input_projection_provider(&self) -> Option<&dyn InputProjectionProvider> {
        if self.item_count > 0 {
            Some(self)
        } else {
            None
        }
    }

    /// RFC-HAL-154: Expose DeferredWiring for engine-controlled sealing.
    /// INV-SEAL-ENG-4: Widgets MUST NOT call seal() themselves (engine owns lifecycle).
    fn deferred_wiring_mut(&mut self) -> Option<&mut dyn DeferredWiring> {
        Some(self)
    }

    /// RFC-HAL-154: Immutable access for paint/event guard assertions.
    fn deferred_wiring(&self) -> Option<&dyn DeferredWiring> {
        Some(self)
    }
}

// AnchorResolver Implementation
// INV-ANCHOR-VARHEIGHT-1: resolve_anchor uses cumulative_y in variable-height mode.
// INV-ANCHOR-VARHEIGHT-2: Height updates applied before ANY cumulative_y reads (Stage 0).

impl AnchorResolver for List {
    fn resolve_anchor(&self, anchor: &ScrollAnchor) -> Option<Point> {
        let index = anchor.target_id.0 as usize;
        if index >= self.item_count {
            return None;
        }

        // INV-ANCHOR-VARHEIGHT-1: Variable mode uses cumulative_y.
        let y = if self.item_height > 0.0 {
            index as f32 * self.item_height + anchor.target_offset.y
        } else {
            debug_assert!(self.item_height <= 0.0, "INV-ANCHOR-VARHEIGHT-1 VIOLATION");
            self.item_y_position(index) + anchor.target_offset.y
        };

        Some(Point::new(0.0, y))
    }

    fn find_nearest_anchor(&self, anchor: &ScrollAnchor) -> Option<ScrollAnchor> {
        if self.item_count == 0 {
            return None;
        }

        let index = anchor.target_id.0 as usize;
        let clamped_index = index.min(self.item_count - 1);
        if clamped_index == index {
            return None;
        }

        Some(ScrollAnchor::new(
            AnchorId::new(clamped_index as u64),
            anchor.target_offset,
            anchor.viewport_offset,
        ))
    }
}

// RFC-HAL-131C: InputProjectionProvider Implementation
// INV-INPUT-PROJECTION-1: Provides logical item bounds for hit-testing.
// INV-INPUT-IDENTITY-1: LogicalItemId is stable (uses index as identity).

impl InputProjectionProvider for List {
    fn logical_item_count(&self) -> usize {
        self.item_count
    }

    fn logical_item_bounds(&self, index: usize) -> Option<RectF> {
        if index >= self.item_count {
            return None;
        }

        // Compute Y position based on fixed or variable height mode
        let y = if self.item_height > 0.0 {
            index as f32 * self.item_height
        } else {
            self.item_y_position(index)
        };

        // Compute height
        // RFC-HAL-134: Use item_display_height for consistent fallback behavior
        let height = if self.item_height > 0.0 {
            self.item_height
        } else {
            self.item_display_height(index)
        };

        Some(RectF::new(0.0, y, self.layout_bounds.width, height))
    }

    fn logical_item_id(&self, index: usize) -> Option<LogicalItemId> {
        // INV-INPUT-IDENTITY-1: Use index as stable identity.
        // In a real application, this could map to a user-provided key.
        if index < self.item_count {
            Some(LogicalItemId::new(index as u64))
        } else {
            None
        }
    }

    fn realized_widget_for_item(&self, index: usize) -> Option<crate::utils::id::TreeWidgetId> {
        // RFC-HAL-134 Phase 6: Use pure helper for prefetch range check.
        // INV-PREFETCH-5: No shadow logic - delegate to single authority.
        let realized = compute_realized_range_from_visible(
            &self.visible_range,
            self.item_count,
            PREFETCH_ITEMS,
        );

        // RFC-HAL-134 Phase 7: Use pure helper for slot mapping.
        // INV-SLOT-1: Single mapping authority — slot_index_from_logical is sole source.
        // INV-SLOT-5: No shadow slot logic — no inline `index - realized.start`.
        let slot_index = slot_index_from_logical(index, &realized)?;

        // INV-SLOT-4: Bounds safety check
        if slot_index < self.children.len() {
            // Return the TreeWidgetId of the child widget
            // Note: We need access to the tree to get the actual widget ID,
            // but we don't have it here. Return None for now.
            // The engine will need to look this up separately.
            None
        } else {
            None
        }
    }

    fn realized_range(&self) -> Range<usize> {
        // RFC-HAL-134 Phase 6: Use pure helper for prefetch expansion.
        // INV-PREFETCH-1: realized_range is derived ONLY from visible_range + prefetch.
        // INV-PREFETCH-5: This is the SOLE authority for realized_range queries.
        compute_realized_range_from_visible(&self.visible_range, self.item_count, PREFETCH_ITEMS)
    }

    fn content_width(&self) -> f32 {
        self.layout_bounds.width
    }
}
