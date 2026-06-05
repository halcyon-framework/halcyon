// =============================================================================
// ListViewBody: Row content widget for ListView body region
// =============================================================================
//
// This widget paints rows and is the content of ScrollArea.
// It shares state with ListView via Rc<RefCell<ListViewCore>>.
//
// ScrollArea handles:
// - Scroll state and smooth scrolling
// - Scroll event handling
// - Clipping
// - Scrollbar rendering
//
// ListViewBody handles:
// - Row painting at layout positions (NO scroll math - ScrollArea does that)
// - Row hit-testing
// - Cell rendering
// - Focus highlight rendering
// =============================================================================

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::core::event::{Event, EventPhase, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size, snap_to_physical};
use crate::core::text_engine::GlyphRun;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::tabular::row_expansion::ExpandedHeightPolicy;
use crate::utils::id::WidgetInternalId;
use crate::widgets::tabular_view::column::{ColumnId, ColumnScrollDomain};
use crate::widgets::tabular_view::data_adapter::{DataSource, ValueState};
use crate::widgets::tabular_view::expandable_row_host::ExpandableRowHost;
use crate::widgets::tabular_view::intent_policy::{IntentContext, IntentInput};
use crate::widgets::tabular_view::intents::{ActivationIntent, SelectionIntent, TabularIntent};

use super::cell_painter::cell_value_text;
use super::core::{ListViewCore, RowId};

/// Separator hit zone half-width (±3px from separator center).
/// Must match ListView::SEPARATOR_HIT_HALF_WIDTH for consistent behavior.
const SEPARATOR_HIT_HALF_WIDTH: f32 = 3.0;

/// SPEC-PM-016: a shaped cell run plus the source text it was shaped from.
/// `text` lets layout detect when a cell's content changed and re-shape only
/// then; unchanged cells reuse the cached run across frames.
struct CachedRun {
    text: String,
    run: GlyphRun,
}

/// Body widget that renders rows inside ScrollArea.
///
/// This widget paints at layout positions WITHOUT scroll arithmetic.
/// ScrollArea handles all scroll transforms via its scroll_offset().
pub struct ListViewBody<S: DataSource> {
    id: WidgetInternalId,
    /// Shared core state with ListView.
    core: Rc<RefCell<ListViewCore<S>>>,

    // =========================================================================
    // SPEC-HAL-135: Drag Selection State (mirrors List)
    // Uses RowId (not index) for invariant-safety under reordering.
    //
    // INVARIANTS (P0 hardening):
    //
    // INV-DRAG-RANGE: Drag-range selection ONLY occurs when the policy
    //   interprets the click as a range operation (ExtendToRow).
    //   Plain drag is inert after click selection completes.
    //   Enforced: Move handler checks `drag_active && drag_is_range`.
    //
    // INV-ANCHOR-AUTHORITY: Substrate owns the selection anchor.
    //   - Plain click → action_select_row() → SelectRow sets anchor
    //   - Range click (no drag) → action_extend_to_row() extends FROM substrate anchor
    //   - Range drag → first Move calls action_select_row(drag_anchor) to set anchor,
    //     then action_extend_to_row() extends to current row
    //   - Keyboard extend → uses same substrate anchor via ExtendToRow
    //
    // INV-CAPTURE-DISCIPLINE: Drag logic requires:
    //   - Pointer captured (via cx.capture_pointer on range Down)
    //   - drag_active == true
    //   - drag_is_range == true
    //   On finalize: all 5 drag fields cleared deterministically.
    //
    // =========================================================================
    /// Drag selection active.
    drag_active: bool,
    /// Drag anchor row (row where drag started).
    drag_anchor: Option<RowId>,
    /// Last row during drag (for change detection).
    drag_last: Option<RowId>,
    /// Whether drag extended selection (moved to different row).
    drag_did_extend: bool,
    /// Whether this drag is a range operation (policy returned ExtendToRow).
    drag_is_range: bool,

    /// Currently hovered row (identity). Set on pointer Move, read by paint to draw
    /// the row-hover band. Identity-based (RowId), robust under virtualization —
    /// mirrors `drag_anchor` and row_id-based selection. `None` when the pointer is
    /// not over a row.
    hovered_row: Option<RowId>,

    /// SPEC-HAL-313 §3.4: Manages per-row widget subtrees for expanded rows.
    host: ExpandableRowHost,

    /// SPEC-PM-016: shaped run per realized cell, keyed by (RowId, ColumnId).
    /// Persists across layouts: a cell re-shapes only when its text changes
    /// (`CachedRun::text`) or the font size changes (`shaped_font_size`); cells
    /// that leave the realized window are evicted. Read in paint. The widget
    /// owns shaping; the substrate never holds glyph runs (purity invariant).
    shaped_runs: HashMap<(RowId, ColumnId), CachedRun>,
    /// Font size the cached runs were shaped at. A change invalidates all runs.
    shaped_font_size: f32,
}

impl<S: DataSource> ListViewBody<S> {
    pub fn new(core: Rc<RefCell<ListViewCore<S>>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            core,
            drag_active: false,
            drag_anchor: None,
            drag_last: None,
            drag_did_extend: false,
            drag_is_range: false,
            hovered_row: None,
            host: ExpandableRowHost::new(),
            shaped_runs: HashMap::new(),
            shaped_font_size: 0.0,
        }
    }

    // =========================================================================
    // Hit Testing
    // =========================================================================

    /// Hit-test to find the RowId at a given local Y coordinate.
    /// Returns None if outside content.
    fn hit_test_row(&self, local_y: f32) -> Option<RowId> {
        // INV-ROW-GEOM-SINGLE-SOURCE / INV-TV-HITTEST-SPACE-EXPLICIT: route row
        // hit-testing through the row-model viewport-Y path (the same path List
        // uses). body_hit_test gates on body.viewport.contains_point(x, y); called
        // with x = 0.0 that collapses to a height-only bound and rejects valid hits
        // when the body viewport height lags a vertical resize — silently disabling
        // hover. The row-model path carries no such gate.
        let core = self.core.borrow();
        core.substrate.hit_test_row_id_viewport_y(local_y)
    }

    /// Check if a local X coordinate is within a separator hit zone.
    ///
    /// INV-RESIZE-EXCLUSIVE: PointerDown on separator must NOT trigger row interaction.
    /// This check allows row interaction logic to yield to resize arming.
    ///
    /// Domain-aware: widget_global_rect() returns absolute_paint_rect (no scroll baked in),
    /// so local_x = pe.global_pos.0 - rect.x is viewport-local, NOT content-local.
    /// - Pinned separators: viewport-local matches pinned position (no adjustment)
    /// - Scrollable separators: add scroll_x to convert viewport → content
    fn is_in_separator_hit_zone(&self, local_x: f32) -> bool {
        let core = self.core.borrow();
        let scroll_x = core
            .horizontal_scroll_link
            .as_ref()
            .map_or(0.0, |l| l.get());
        // INV-SEPARATOR-PLACEMENT: Only between adjacent columns, not after last.
        let all_slots: Vec<_> = core.substrate.geometry_view().header_slots().collect();
        for slot in &all_slots[..all_slots.len().saturating_sub(1)] {
            let sep_x = slot.x + slot.width - 1.0;
            let test_x = if slot.scroll_domain != ColumnScrollDomain::Scrollable {
                local_x // pinned (left or right): viewport-local matches pinned position
            } else {
                local_x + scroll_x // scrollable: viewport → content
            };
            if (test_x - sep_x).abs() <= SEPARATOR_HIT_HALF_WIDTH {
                return true;
            }
        }
        false
    }

    // =========================================================================
    // Drag State Cleanup
    // =========================================================================

    /// Finalize drag and clean up transient drag state.
    fn finalize_drag(&mut self) {
        self.drag_active = false;
        self.drag_anchor = None;
        self.drag_last = None;
        self.drag_did_extend = false;
        self.drag_is_range = false;
    }

    /// Check if a viewport-local Y position falls within the expansion
    /// region of an expanded row (below the collapsed strip).
    ///
    /// Callers pass viewport-relative Y (global_y - rect.y).
    /// Row offsets from realized_rows are content-relative.
    /// We add scroll_y to convert viewport → content space.
    fn is_y_in_expansion(viewport_local_y: f32, core: &ListViewCore<S>) -> bool {
        let collapsed_h = core.item_height;
        let scroll_y = core.substrate.body().scroll_y();
        let content_y = viewport_local_y + scroll_y;
        for row in core.substrate.body().realized_rows() {
            if content_y >= row.y_offset && content_y < row.y_offset + row.height {
                // Found the row containing this Y.
                if row.height > collapsed_h {
                    // Row is expanded. Is Y in the expansion part?
                    return content_y >= row.y_offset + collapsed_h;
                }
                return false;
            }
        }
        false
    }

    /// Paint a separator as segments, skipping expansion Y-ranges.
    ///
    /// Instead of one tall rect, paints multiple rects that skip
    /// expansion regions where separators should not be visible.
    fn paint_segmented_separator(
        scene: &mut dyn crate::core::paint::PaintSink,
        sep_x: f32,
        body_y: f32,
        body_height: f32,
        sep_width: f32,
        color: crate::core::paint::Color,
        z: u32,
        expansion_ranges: &[(f32, f32)],
    ) {
        if expansion_ranges.is_empty() {
            // No expansions: single rect (fast path).
            scene.push_rect(
                RectF::new(sep_x, body_y, sep_width, body_height),
                color,
                z,
                None,
            );
            return;
        }

        // Paint segments between expansion gaps.
        let body_bottom = body_y + body_height;
        let mut seg_top = body_y;

        for &(exp_top_offset, exp_bottom_offset) in expansion_ranges {
            let exp_top = body_y + exp_top_offset;
            let exp_bottom = body_y + exp_bottom_offset;

            if exp_top > seg_top {
                // Paint segment from seg_top to exp_top.
                let h = exp_top - seg_top;
                if h > 0.5 {
                    scene.push_rect(RectF::new(sep_x, seg_top, sep_width, h), color, z, None);
                }
            }
            seg_top = exp_bottom;
        }

        // Paint final segment after last expansion.
        if seg_top < body_bottom {
            let h = body_bottom - seg_top;
            if h > 0.5 {
                scene.push_rect(RectF::new(sep_x, seg_top, sep_width, h), color, z, None);
            }
        }
    }
}

impl<S: DataSource + 'static> WidgetDowncast for ListViewBody<S> {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl<S: DataSource + 'static> Widget for ListViewBody<S> {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let available_width = constraints.max_width;
        #[cfg(debug_assertions)]
        let hb_t0 = std::time::Instant::now();

        // SPEC-HAL-312A: Sync DataSource invalidation events into substrate RowModel.
        // Must run BEFORE resolve_layout_geometry so newly added/removed rows are
        // present in RowModel when VirtualizationEngine computes visible range.
        {
            let mut core = self.core.borrow_mut();
            core.sync_data_source();
        }

        // SPEC-HAL-313 §3.4: Transfer factory from core to host (once).
        // ListView::set_row_widget_factory stores on core; body takes it here
        // so the host owns it for the rest of the widget's lifetime.
        {
            let mut core = self.core.borrow_mut();
            if let Some(factory) = core.row_widget_factory.take() {
                self.host.set_factory(factory);
            }
        }

        // SPEC-HAL-313 §3.4: Sync expansion state → mount/unmount child widgets.
        // Must run BEFORE resolve_layout_geometry so heights reflect expansions.
        let body_node = cx
            .current_node()
            .expect("SPEC-HAL-313: ListViewBody must have current_node set during layout");
        let expansion_changes = {
            let core = self.core.borrow();
            let expansion = core.substrate.expansion();
            self.host.sync(expansion, cx.tree, body_node)
        };

        // SPEC-HAL-313: Apply height changes for mounted/unmounted rows.
        if !expansion_changes.is_empty() {
            let mut core = self.core.borrow_mut();
            let collapsed_h = core.item_height;

            // Promote to variable-height mode if still in fixed mode.
            let is_fixed = core.substrate.body().row_model().fixed_height().is_some();
            if is_fixed {
                core.substrate
                    .body_mut()
                    .row_model_mut()
                    .heights_mut()
                    .promote_to_variable();
            }

            let height_policy = core.substrate.expansion().height_policy();
            let expanded_add = match height_policy {
                ExpandedHeightPolicy::Fixed(h) => h,
                ExpandedHeightPolicy::Cap(cap) => cap,
                ExpandedHeightPolicy::Natural => 200.0,
            };

            for &(row_id, is_mounted) in &expansion_changes {
                if let Some(index) = core.substrate.body().row_model().index_of(row_id) {
                    let new_height = if is_mounted {
                        collapsed_h + expanded_add
                    } else {
                        collapsed_h
                    };
                    core.substrate
                        .body_mut()
                        .row_model_mut()
                        .set_height(index, new_height);
                }
            }
            drop(core);

            // For Natural policy: measure newly mounted children NOW
            // to get the real height BEFORE resolve_layout_geometry.
            if matches!(height_policy, ExpandedHeightPolicy::Natural) {
                let left_indent = 24.0_f32;
                for &(row_id, is_mounted) in &expansion_changes {
                    if !is_mounted {
                        continue;
                    }
                    if let Some(child_node) = self.host.mounted_node(row_id) {
                        let child_w = (available_width - left_indent).max(0.0);
                        let probe = Constraints::new(child_w, child_w, 0.0, f32::INFINITY);
                        let result = cx.layout_child(child_node, probe);
                        let natural_h = result.height;
                        let real_height = collapsed_h + natural_h;

                        let mut core = self.core.borrow_mut();
                        if let Some(index) = core.substrate.body().row_model().index_of(row_id) {
                            core.substrate
                                .body_mut()
                                .row_model_mut()
                                .set_height(index, real_height);
                        }
                    }
                }
            }
        }

        #[cfg(debug_assertions)]
        let hb_pre = hb_t0.elapsed();
        // SPEC-HAL-168: Invoke TabularSubstrate layout-phase geometry resolution.
        {
            let mut core = self.core.borrow_mut();
            let sf = core.scale_factor;
            core.substrate.resolve_layout_geometry(available_width, sf);
        }

        #[cfg(debug_assertions)]
        let hb_resolve = hb_t0.elapsed();
        // SPEC-HAL-167: Resolve cell values for realized cells.
        // Reads the data adapter once per realized (row, column), caching into
        // the substrate body. Pass 2 and Pass 3 of paint then read from cache
        // instead of calling adapter.read_cell per cell per frame. Aligns
        // ListView with TreeView's "values at layout, not paint" model.
        {
            let mut core = self.core.borrow_mut();
            let core: &mut ListViewCore<S> = &mut *core;
            let substrate = &mut core.substrate;
            let adapter = &core.adapter;
            substrate
                .body_mut()
                .populate_cell_values(|row, col| adapter.read_cell(row, col));
        }

        #[cfg(debug_assertions)]
        let hb_populate = hb_t0.elapsed();
        // SPEC-PM-016: Resolve the shaped GlyphRun for every realized cell at
        // layout (R1: realized content includes the pre-shaped run). Mirrors the
        // SPEC-HAL-167 value resolution above. Keyed by (RowId, ColumnId) (R3).
        // The cache PERSISTS across layouts: a cell re-shapes only when its text
        // changes or the font size changes, and cells that leave the realized
        // window are evicted. A stationary viewport therefore re-shapes nothing.
        // Paint reads these and never shapes. Shaping lives here in the widget,
        // never in the substrate.
        {
            let core = self.core.borrow();
            let font_size = cx.theme.typography.font_size;

            // Font size governs glyph geometry. If it changed since the cached
            // runs were shaped, every run is stale — drop the whole cache.
            if self.shaped_font_size != font_size {
                self.shaped_runs.clear();
                self.shaped_font_size = font_size;
            }

            // Column ids paint will iterate (scrollable in Pass 2, pinned in Pass 3).
            let mut column_ids: Vec<ColumnId> = core
                .substrate
                .geometry_view()
                .scrollable_slots()
                .map(|s| s.column_id)
                .collect();
            column_ids.extend(
                core.substrate
                    .geometry_view()
                    .pinned_slots()
                    .map(|s| s.column_id),
            );

            // Collect (row, col, text) for every realized cell under the core
            // borrow, then shape after dropping it so the &mut text_engine borrow
            // does not overlap the core borrow. `realized` is the live key set.
            let mut pending: Vec<(RowId, ColumnId, String)> = Vec::new();
            let mut realized: HashSet<(RowId, ColumnId)> = HashSet::new();
            for rp in core.substrate.body().realized_rows() {
                for &col in &column_ids {
                    if let Some(value) = core.substrate.body().cell_value(rp.row_id, col) {
                        realized.insert((rp.row_id, col));
                        pending.push((rp.row_id, col, cell_value_text(value)));
                    }
                }
            }
            drop(core);

            // Evict runs for cells no longer realized (rows scrolled out). Bounds
            // the cache to the realized window.
            self.shaped_runs.retain(|key, _| realized.contains(key));

            // Shape only cells that are absent or whose text changed; reuse the
            // rest. This removes the per-frame re-shape.
            for (row_id, col, text) in pending {
                let key = (row_id, col);
                let fresh = self
                    .shaped_runs
                    .get(&key)
                    .map_or(false, |cached| cached.text == text);
                if !fresh {
                    let run = cx.text_engine.shape(&text, font_size);
                    self.shaped_runs.insert(key, CachedRun { text, run });
                }
            }
        }

        #[cfg(debug_assertions)]
        let hb_shape = hb_t0.elapsed();
        // SPEC-HAL-313 §3.4: Lay out mounted expansion children.
        // INV-PAINT-REQUIRES-LAYOUT-EPOCH: Every mounted child MUST be laid out
        // because paint_node iterates ALL tree children and asserts layout_epoch.
        // Visible rows get full layout; non-visible get minimal zero-height layout.
        if self.host.mounted_count() > 0 {
            let core = self.core.borrow();
            let collapsed_h = core.item_height;
            let height_policy = core.substrate.expansion().height_policy();
            let realized_rows = core.substrate.body().realized_rows();

            let left_indent = 24.0_f32;
            let mounted_entries: Vec<(RowId, NodeId)> = self.host.mounted_entries().collect();

            // Collect height corrections to apply after layout.
            let mut height_corrections: Vec<(RowId, f32)> = Vec::new();

            for (row_id, child_node) in mounted_entries {
                if let Some(row_projection) = realized_rows.iter().find(|rp| rp.row_id == row_id) {
                    let expanded_h = row_projection.height - collapsed_h;
                    if expanded_h <= 0.0 {
                        continue;
                    }

                    let child_w = (available_width - left_indent).max(0.0);

                    // Lay out with unconstrained height to measure natural size.
                    let natural_constraints =
                        Constraints::new(child_w, child_w, 0.0, f32::INFINITY);
                    let result = cx.layout_child(child_node, natural_constraints);
                    let natural_h = result.height;

                    // Determine display height based on policy.
                    let display_h = match height_policy {
                        ExpandedHeightPolicy::Fixed(h) => h,
                        ExpandedHeightPolicy::Cap(cap) => natural_h.min(cap),
                        ExpandedHeightPolicy::Natural => natural_h,
                    };

                    let child_rect = RectF::new(
                        left_indent,
                        row_projection.y_offset + collapsed_h,
                        child_w,
                        display_h,
                    );
                    cx.set_child_rect(child_node, child_rect);

                    // If the row height doesn't match, schedule a correction.
                    let expected_row_h = collapsed_h + display_h;
                    if (row_projection.height - expected_row_h).abs() > 1.0 {
                        height_corrections.push((row_id, expected_row_h));
                    }
                } else {
                    // Non-visible row: minimal layout to satisfy epoch assertion.
                    let zero_constraints = Constraints::new(0.0, 0.0, 0.0, 0.0);
                    cx.layout_child(child_node, zero_constraints);
                    cx.set_child_rect(child_node, RectF::new(0.0, -10000.0, 0.0, 0.0));
                }
            }

            // Apply height corrections outside the core borrow.
            if !height_corrections.is_empty() {
                drop(core);
                let mut core = self.core.borrow_mut();
                for (row_id, new_h) in height_corrections {
                    if let Some(index) = core.substrate.body().row_model().index_of(row_id) {
                        core.substrate
                            .body_mut()
                            .row_model_mut()
                            .set_height(index, new_h);
                    }
                }
            }
        }

        #[cfg(debug_assertions)]
        {
            let hb_explayout = hb_t0.elapsed();
            if hb_explayout.as_micros() as u64 > 8_000 {
                let ms = |a: std::time::Duration, b: std::time::Duration| {
                    (a.as_micros().saturating_sub(b.as_micros())) as f64 / 1000.0
                };
                eprintln!(
                    "[HAL-BODY] total={:.1} pre={:.1} resolve={:.1} populate={:.1} shape={:.1} explayout={:.1} ms",
                    hb_explayout.as_micros() as f64 / 1000.0,
                    hb_pre.as_micros() as f64 / 1000.0,
                    ms(hb_resolve, hb_pre),
                    ms(hb_populate, hb_resolve),
                    ms(hb_shape, hb_populate),
                    ms(hb_explayout, hb_shape),
                );
            }
        }
        // Read resolved state for layout result.
        let core = self.core.borrow();
        let content_height = core.substrate.body().content_height();
        let total_width = core.substrate.content_width();
        let size = Size::new(available_width, content_height);
        let content_size = Size::new(total_width, content_height);
        LayoutResult::new(size, content_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let core = self.core.borrow();

        let list_colors = &cx.theme.colors.list;
        let text_padding = cx.theme.list_geom.padding_x;
        let font_size = cx.theme.typography.font_size;

        // Get realized rows from substrate.
        let realized_rows = core.substrate.body().realized_rows();

        // Whether the ListView has keyboard focus (affects selection appearance).
        let list_focused = core.focused;

        // Row backgrounds must span the wider of content or viewport so zebra
        // stripes cover all columns when scrolled AND fill the viewport when wide.
        let row_bg_width = core.substrate.content_width().max(rect.width);

        // Read scroll_x for pinned column counteraction and scrollable clip.
        // Body is inside ScrollArea which applies -scroll_x to everything.
        // Pinned columns must counteract with +scroll_x to stay fixed.
        let scroll_x = core
            .horizontal_scroll_link
            .as_ref()
            .map_or(0.0, |l| l.get());
        let pinned_width = core.substrate.geometry_view().pinned_width();

        // PIXEL-SNAP: Floor the column base X so geometry-snapped column positions
        // land on pixel boundaries. Prevents sub-pixel jitter during window resize.
        let sf = cx.scene.scale_factor();
        let phys_px = 1.0 / sf;
        let base_x = snap_to_physical(rect.x, sf);

        // SPEC-HAL-313: Collapsed row height for cell painting.
        // Cells always occupy the collapsed strip. Expanded rows have height =
        // collapsed_h + expanded_h, but cell painting must NOT stretch into the
        // expanded region (FORBID-313-SELECTION-OVERLAY-BLEED-1).
        let collapsed_h = core.item_height;

        // Build list of expansion Y-ranges for separator segmentation.
        // Separators must NOT paint through expansion regions.
        let expansion_ranges: Vec<(f32, f32)> = realized_rows
            .iter()
            .filter_map(|rp| {
                if self.host.is_mounted(rp.row_id) && rp.height > collapsed_h {
                    let exp_top = rp.y_offset + collapsed_h;
                    let exp_bottom = rp.y_offset + rp.height;
                    Some((exp_top, exp_bottom))
                } else {
                    None
                }
            })
            .collect();

        // =====================================================================
        // Pass 1: Row backgrounds and focus outlines (full width, no domain clip)
        // SPEC-PM-002: Paint at layout-assigned positions.
        // =====================================================================
        for row_projection in realized_rows {
            let row_y = rect.y + row_projection.y_offset;
            let row_height = row_projection.height;
            // SPEC-HAL-313: Cell strip uses collapsed height; expanded region is
            // painted by the child widget, not by cell painter backgrounds.
            let cell_h = if self.host.is_mounted(row_projection.row_id) {
                collapsed_h
            } else {
                row_height
            };
            let row_rect = RectF::new(rect.x, row_y, row_bg_width, cell_h);

            let is_selected = core
                .substrate
                .ordered_selection()
                .is_selected(row_projection.row_id);
            let is_focused = core.is_row_focused(row_projection.row_id);
            let is_hovered = Some(row_projection.row_id) == self.hovered_row;

            let bg_color = if is_selected {
                if list_focused {
                    list_colors.row_selected
                } else {
                    list_colors.row_selected_inactive
                }
            } else if is_hovered {
                list_colors.row_hover
            } else if row_projection.row_index % 2 == 1 {
                list_colors.row_background_alt
            } else {
                list_colors.row_background
            };
            cx.scene.push_rect(row_rect, bg_color, 0, None);

            if is_focused {
                cx.scene
                    .push_border_rect(row_rect, cx.theme.colors.borders.focus, 1.0, 4, None);
            }
        }

        // =====================================================================
        // Pass 2: Scrollable cells (clipped to area right of pinned boundary)
        //
        // In content space, the pinned boundary maps to viewport pinned_width.
        // Scrollable clip starts at rect.x + pinned_width + scroll_x so that
        // in viewport coordinates (after ScrollArea's -scroll_x) the clip is
        // at rect.x + pinned_width.
        // =====================================================================
        {
            let scrollable_clip_x = base_x + pinned_width + scroll_x;
            let scrollable_clip_w = (rect.x + rect.width - base_x - pinned_width).max(0.0);
            let scrollable_clip =
                RectF::new(scrollable_clip_x, rect.y, scrollable_clip_w, rect.height);
            cx.scene.begin_clip(scrollable_clip, None);

            for row_projection in realized_rows {
                let row_y = rect.y + row_projection.y_offset;
                let row_height = row_projection.height;
                let cell_h = if self.host.is_mounted(row_projection.row_id) {
                    collapsed_h
                } else {
                    row_height
                };
                let is_selected = core
                    .substrate
                    .ordered_selection()
                    .is_selected(row_projection.row_id);

                for slot in core.substrate.geometry_view().scrollable_slots() {
                    // Skip dragged column — suppressed during drag-reorder.
                    if core.dragged_column_id == Some(slot.column_id) {
                        continue;
                    }
                    let visual_x = core
                        .drag_visual_offsets
                        .as_ref()
                        .and_then(|o| o.get(&slot.column_id).copied())
                        .unwrap_or(slot.x);
                    let cell_x = base_x + visual_x;
                    // Compute clip rect trimmed to exclude ghost overlap area.
                    let text_clip = if let Some((gs, ge)) = core.ghost_occlude_range {
                        let cs = visual_x;
                        let ce = visual_x + slot.width;
                        if cs >= ge || ce <= gs {
                            None
                        } else if cs >= gs && ce <= ge {
                            continue;
                        } else if cs < gs {
                            Some(RectF::new(cell_x, row_y, gs - cs, cell_h))
                        } else {
                            Some(RectF::new(cell_x + (ge - cs), row_y, ce - ge, cell_h))
                        }
                    } else {
                        None
                    };
                    let cell_value = core
                        .substrate
                        .body()
                        .cell_value(row_projection.row_id, slot.column_id)
                        .cloned()
                        .unwrap_or(ValueState::Missing);
                    let cell_rect = RectF::new(cell_x, row_y, slot.width, cell_h);
                    cx.scene.begin_clip(text_clip.unwrap_or(cell_rect), None);
                    core.cell_painter.paint_cell(
                        cx,
                        cell_rect,
                        row_projection.row_id,
                        slot.column_id,
                        cell_value,
                        self.shaped_runs
                            .get(&(row_projection.row_id, slot.column_id))
                            .map(|c| &c.run),
                        is_selected,
                        font_size,
                        text_padding,
                    );
                    cx.scene.end_clip();
                }
            }

            cx.scene.end_clip(); // End scrollable clip
        }

        // =====================================================================
        // Pass 3: Pinned cells (counteract ScrollArea's -scroll_x)
        //
        // Painted after scrollable cells so pinned content is on top in the
        // pinned area. Scrollable clip already prevents scrollable content
        // from appearing in the pinned area.
        // =====================================================================
        let pinned_tint = cx.theme.colors.list.pinned_tint;
        for row_projection in realized_rows {
            let row_y = rect.y + row_projection.y_offset;
            let row_height = row_projection.height;
            let cell_h = if self.host.is_mounted(row_projection.row_id) {
                collapsed_h
            } else {
                row_height
            };
            let is_selected = core
                .substrate
                .ordered_selection()
                .is_selected(row_projection.row_id);

            // Pinned background tint per row: after row background, before cell text.
            // Selection/focus overlays from Pass 1 remain dominant underneath.
            if pinned_width > 0.0 {
                let tint_rect = RectF::new(base_x + scroll_x, row_y, pinned_width, cell_h);
                cx.scene.push_rect(tint_rect, pinned_tint, 0, None);
            }

            for slot in core.substrate.geometry_view().pinned_slots() {
                // Skip dragged column — suppressed during drag-reorder.
                if core.dragged_column_id == Some(slot.column_id) {
                    continue;
                }
                let visual_x = core
                    .drag_visual_offsets
                    .as_ref()
                    .and_then(|o| o.get(&slot.column_id).copied())
                    .unwrap_or(slot.x);
                let cell_x = base_x + visual_x + scroll_x;
                // Compute clip rect trimmed to exclude ghost overlap area.
                let text_clip = if let Some((gs, ge)) = core.ghost_occlude_range {
                    let cs = visual_x;
                    let ce = visual_x + slot.width;
                    if cs >= ge || ce <= gs {
                        None
                    } else if cs >= gs && ce <= ge {
                        continue;
                    } else if cs < gs {
                        Some(RectF::new(cell_x, row_y, gs - cs, cell_h))
                    } else {
                        Some(RectF::new(cell_x + (ge - cs), row_y, ce - ge, cell_h))
                    }
                } else {
                    None
                };
                let cell_value = core
                    .substrate
                    .body()
                    .cell_value(row_projection.row_id, slot.column_id)
                    .cloned()
                    .unwrap_or(ValueState::Missing);
                let cell_rect = RectF::new(cell_x, row_y, slot.width, cell_h);
                cx.scene.begin_clip(text_clip.unwrap_or(cell_rect), None);
                core.cell_painter.paint_cell(
                    cx,
                    cell_rect,
                    row_projection.row_id,
                    slot.column_id,
                    cell_value,
                    self.shaped_runs
                        .get(&(row_projection.row_id, slot.column_id))
                        .map(|c| &c.run),
                    is_selected,
                    font_size,
                    text_padding,
                );
                cx.scene.end_clip();
            }
        }

        // =====================================================================
        // Separators: scrollable in clip, pinned outside
        //
        // INV-SEP-Z-PRIORITY: Active > Hovered > Normal
        // INV-RESIZE-SHARED-READONLY: Body observes resize state but never mutates it.
        // INV-RESIZE-VISUAL-CONSISTENCY: Header, body, footer render identically.
        // =====================================================================
        let sep_slots: Vec<_> = core.substrate.geometry_view().header_slots().collect();
        let inter_column_slots = &sep_slots[..sep_slots.len().saturating_sub(1)];

        // Boundary separator: last PinnedLeft slot = pinned→scrollable transition.
        let boundary_left_column_id = inter_column_slots
            .iter()
            .rev()
            .find(|s| s.scroll_domain == ColumnScrollDomain::PinnedLeft)
            .map(|s| s.column_id);
        // Boundary separator: first PinnedRight slot = scrollable→pinned transition.
        let boundary_right_column_id = inter_column_slots
            .iter()
            .find(|s| s.scroll_domain == ColumnScrollDomain::PinnedRight)
            .and_then(|right_slot| {
                // The boundary is the scrollable slot just BEFORE the first PinnedRight
                inter_column_slots
                    .iter()
                    .rev()
                    .find(|s| s.scroll_domain == ColumnScrollDomain::Scrollable)
                    .map(|s| s.column_id)
            });

        // ---- Scrollable separators (inside scrollable clip) ----
        {
            let scrollable_clip_x = base_x + pinned_width + scroll_x;
            let scrollable_clip_w = (rect.x + rect.width - base_x - pinned_width).max(0.0);
            let scrollable_clip =
                RectF::new(scrollable_clip_x, rect.y, scrollable_clip_w, rect.height);
            cx.scene.begin_clip(scrollable_clip, None);

            for slot in inter_column_slots
                .iter()
                .filter(|s| s.scroll_domain == ColumnScrollDomain::Scrollable)
            {
                // Skip dragged column's separator during drag-reorder.
                if core.dragged_column_id == Some(slot.column_id) {
                    continue;
                }
                let is_active = core.active_resize_separator == Some(slot.column_id);
                let is_hovered = core.hovered_separator == Some(slot.column_id);
                if is_active || is_hovered {
                    continue;
                }
                let visual_x = core
                    .drag_visual_offsets
                    .as_ref()
                    .and_then(|o| o.get(&slot.column_id).copied())
                    .unwrap_or(slot.x);
                let sep_x = snap_to_physical(base_x + visual_x + slot.width, sf) - phys_px;
                Self::paint_segmented_separator(
                    cx.scene,
                    sep_x,
                    rect.y,
                    rect.height,
                    phys_px,
                    cx.theme.colors.borders.subtle,
                    1,
                    &expansion_ranges,
                );
            }
            for slot in inter_column_slots
                .iter()
                .filter(|s| s.scroll_domain == ColumnScrollDomain::Scrollable)
            {
                if core.dragged_column_id == Some(slot.column_id) {
                    continue;
                }
                let is_active = core.active_resize_separator == Some(slot.column_id);
                let is_hovered = core.hovered_separator == Some(slot.column_id);
                if !is_active && !is_hovered {
                    continue;
                }
                let visual_x = core
                    .drag_visual_offsets
                    .as_ref()
                    .and_then(|o| o.get(&slot.column_id).copied())
                    .unwrap_or(slot.x);
                let sep_x = snap_to_physical(base_x + visual_x + slot.width, sf) - phys_px;
                let (sep_width, sep_color) = if is_active {
                    (2.0 * phys_px, cx.theme.colors.borders.focus)
                } else {
                    (2.0 * phys_px, cx.theme.colors.borders.default)
                };
                Self::paint_segmented_separator(
                    cx.scene,
                    sep_x,
                    rect.y,
                    rect.height,
                    sep_width,
                    sep_color,
                    2,
                    &expansion_ranges,
                );
            }

            cx.scene.end_clip(); // End scrollable separator clip
        }

        // ---- Pinned separators (outside scrollable clip) ----
        for slot in inter_column_slots
            .iter()
            .filter(|s| s.scroll_domain != ColumnScrollDomain::Scrollable)
        {
            if core.dragged_column_id == Some(slot.column_id) {
                continue;
            }
            let is_active = core.active_resize_separator == Some(slot.column_id);
            let is_hovered = core.hovered_separator == Some(slot.column_id);
            if is_active || is_hovered {
                continue;
            }
            let visual_x = core
                .drag_visual_offsets
                .as_ref()
                .and_then(|o| o.get(&slot.column_id).copied())
                .unwrap_or(slot.x);
            let sep_x = snap_to_physical(base_x + visual_x + slot.width + scroll_x, sf) - phys_px;
            let is_boundary = boundary_left_column_id == Some(slot.column_id)
                || boundary_right_column_id == Some(slot.column_id);
            let sep_color = if is_boundary {
                cx.theme.colors.borders.strong
            } else {
                cx.theme.colors.borders.default
            };
            Self::paint_segmented_separator(
                cx.scene,
                sep_x,
                rect.y,
                rect.height,
                phys_px,
                sep_color,
                1,
                &expansion_ranges,
            );
        }
        for slot in inter_column_slots
            .iter()
            .filter(|s| s.scroll_domain != ColumnScrollDomain::Scrollable)
        {
            if core.dragged_column_id == Some(slot.column_id) {
                continue;
            }
            let is_active = core.active_resize_separator == Some(slot.column_id);
            let is_hovered = core.hovered_separator == Some(slot.column_id);
            if !is_active && !is_hovered {
                continue;
            }
            let visual_x = core
                .drag_visual_offsets
                .as_ref()
                .and_then(|o| o.get(&slot.column_id).copied())
                .unwrap_or(slot.x);
            let sep_x = snap_to_physical(base_x + visual_x + slot.width + scroll_x, sf) - phys_px;
            let (sep_width, sep_color) = if is_active {
                (2.0 * phys_px, cx.theme.colors.borders.focus)
            } else {
                (2.0 * phys_px, cx.theme.colors.borders.default)
            };
            Self::paint_segmented_separator(
                cx.scene,
                sep_x,
                rect.y,
                rect.height,
                sep_width,
                sep_color,
                2,
                &expansion_ranges,
            );
        }

        // =====================================================================
        // Pass 5a: Selected row overlay
        //
        // Re-paints selected row backgrounds AFTER the separator section
        // at z=2, covering normal separators (z=1). Cell text at z=3
        // paints on top of this overlay.
        // =====================================================================
        for row_projection in realized_rows {
            let is_selected = core
                .substrate
                .ordered_selection()
                .is_selected(row_projection.row_id);
            let is_hovered = Some(row_projection.row_id) == self.hovered_row;
            // Re-paint selected OR hovered row backgrounds at z=2 so they survive
            // the clip-layer compositing of the cell/separator passes, which lands
            // on top of the z=0 Pass-1 backgrounds regardless of z-index. Without
            // this re-paint the hover band (painted only at z=0 in Pass 1) is buried
            // and only appears intermittently depending on geometry. Selection has
            // visual priority over hover (mirrors Pass 1 precedence).
            let overlay_color = if is_selected {
                if list_focused {
                    list_colors.row_selected
                } else {
                    list_colors.row_selected_inactive
                }
            } else if is_hovered {
                list_colors.row_hover
            } else {
                continue;
            };
            let row_y = rect.y + row_projection.y_offset;
            let cell_h = if self.host.is_mounted(row_projection.row_id) {
                collapsed_h
            } else {
                row_projection.height
            };
            let row_rect = RectF::new(rect.x, row_y, row_bg_width, cell_h);
            cx.scene.push_rect(row_rect, overlay_color, 2, None);
        }

        // =====================================================================
        // Pass 5: Expansion visual structure
        //
        // MUST be painted AFTER separator section. Column separators are
        // painted inside begin_clip/end_clip blocks — clip layers composite
        // ON TOP of earlier content regardless of z-index. Painting expansion
        // backgrounds and borders here ensures they render above separator
        // clip layers.
        // =====================================================================
        for row_projection in realized_rows {
            let row_y = rect.y + row_projection.y_offset;
            let row_height = row_projection.height;

            if self.host.is_mounted(row_projection.row_id) && row_height > collapsed_h {
                let expansion_y = row_y + collapsed_h;
                let expansion_h = row_height - collapsed_h;
                let sep_y = snap_to_physical(expansion_y, sf);

                // Background fill.
                let expansion_rect = RectF::new(rect.x, sep_y, row_bg_width, expansion_h);
                cx.scene
                    .push_rect(expansion_rect, cx.theme.colors.surfaces.content, 3, None);

                cx.scene.push_rect(
                    RectF::new(rect.x, sep_y, row_bg_width, phys_px * 2.0),
                    cx.theme.colors.borders.subtle,
                    5,
                    None,
                );

                // Per-column expansion decoration via CellPainter.
                let exp_slots: Vec<_> = core.substrate.geometry_view().header_slots().collect();
                for slot in &exp_slots {
                    let col_x = if slot.scroll_domain == ColumnScrollDomain::Scrollable {
                        base_x + slot.x
                    } else {
                        base_x + slot.x + scroll_x
                    };
                    let col_rect = RectF::new(col_x, sep_y, slot.width, expansion_h);
                    core.cell_painter.paint_expansion(
                        cx,
                        col_rect,
                        row_projection.row_id,
                        slot.column_id,
                    );
                }

                // First column separator through expansion region.
                if let Some(first_slot) = exp_slots.first() {
                    if exp_slots.len() > 1 {
                        let visual_x = core
                            .drag_visual_offsets
                            .as_ref()
                            .and_then(|o| o.get(&first_slot.column_id).copied())
                            .unwrap_or(first_slot.x);
                        let sep_x = if first_slot.scroll_domain == ColumnScrollDomain::Scrollable {
                            snap_to_physical(base_x + visual_x + first_slot.width, sf) - phys_px
                        } else {
                            snap_to_physical(base_x + visual_x + first_slot.width + scroll_x, sf)
                                - phys_px
                        };
                        cx.scene.push_rect(
                            RectF::new(sep_x, sep_y, phys_px, expansion_h),
                            cx.theme.colors.borders.subtle,
                            4,
                            None,
                        );
                    }
                }

                // Bottom border.
                let bottom_sep_y = snap_to_physical(expansion_y + expansion_h - phys_px, sf);
                cx.scene.push_rect(
                    RectF::new(rect.x, bottom_sep_y, row_bg_width, phys_px * 2.0),
                    cx.theme.colors.borders.subtle,
                    5,
                    None,
                );
            }
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Store widget_id in core for ListView to invalidate us when column widths change.
        // Only needs to happen once (check avoids borrow_mut on every event).
        if self.core.borrow().body_widget_id.is_none() {
            self.core.borrow_mut().body_widget_id = Some(cx.widget_id);
        }

        let Some(rect) = cx.widget_global_rect() else {
            return false;
        };

        // Handle pointer events for selection and drag.
        if let Event::Pointer(pe) = event {
            // Compute local coordinates for hit-testing.
            let _local_x = pe.global_pos.0 - rect.x;
            let local_y = pe.global_pos.1 - rect.y;

            // Set expansion region flag for ListView separator suppression.
            {
                let core_ref = self.core.borrow();
                let in_expansion = Self::is_y_in_expansion(local_y, &core_ref);
                drop(core_ref);
                self.core.borrow_mut().pointer_in_expansion_region = in_expansion;
            }

            match pe.kind {
                // =============================================================
                // Move: Drag selection update (Capture + Target phases)
                // INV-DRAG-RANGE: Only process if policy indicated range at drag start.
                // INV-RESIZE-EXCLUSIVE: No row interaction while resize is active.
                // =============================================================
                PointerEventKind::Move => {
                    if phase == EventPhase::Capture || phase == EventPhase::Target {
                        // INV-RESIZE-EXCLUSIVE: No row interaction while resize is active.
                        if self.core.borrow().active_resize_separator.is_some() {
                            return false;
                        }

                        // Hover tracking (mirrors List/TreeView). Identity-based (RowId),
                        // robust under virtualization. Rendering is input-driven, so updating
                        // the field is enough — the input frame repaints and paint reads it.
                        let hovered = self.hit_test_row(local_y);
                        if self.hovered_row != hovered {
                            self.hovered_row = hovered;
                        }

                        if self.drag_active && self.drag_is_range {
                            let hit_row = self.hit_test_row(local_y);
                            if let (Some(anchor), Some(current_row)) = (self.drag_anchor, hit_row) {
                                if self.drag_last != hit_row {
                                    let mut core = self.core.borrow_mut();
                                    // On first extension, set anchor to drag start row.
                                    if !self.drag_did_extend {
                                        core.action_select_row(anchor);
                                    }
                                    // Extend selection to current row.
                                    core.action_extend_to_row(current_row);
                                    if self.drag_anchor != hit_row {
                                        self.drag_did_extend = true;
                                    }
                                    self.drag_last = hit_row;
                                }
                            }
                        }
                    }
                    false
                }

                // =============================================================
                // Down: Start drag session (Target phase for ListViewBody)
                //
                // INV-RESIZE-EXCLUSIVE: If PointerDown is in separator hit zone,
                //   skip all row interaction. Resize arming takes precedence.
                // =============================================================
                PointerEventKind::Down if pe.button == Some(PointerButton::Primary) => {
                    if phase == EventPhase::Target {
                        // INV-RESIZE-EXCLUSIVE: No row interaction while resize is active.
                        // Defensive check - normally we won't receive Target events during
                        // capture, but this ensures correctness.
                        if self.core.borrow().active_resize_separator.is_some() {
                            return false;
                        }

                        // Check separator hit zone BEFORE row interaction.
                        // INV-RESIZE-EXCLUSIVE: Separator clicks must not trigger row selection.
                        let local_x = pe.global_pos.0 - rect.x;
                        if self.is_in_separator_hit_zone(local_x) {
                            // In separator zone: yield to resize arming (handled by ListView).
                            // Return false to allow event to bubble to ListView.
                            return false;
                        }

                        // Suppress row interaction in expansion content.
                        if Self::is_y_in_expansion(local_y, &self.core.borrow()) {
                            return false;
                        }

                        let hit_row = self.hit_test_row(local_y);

                        if let Some(row_id) = hit_row {
                            // SPEC-HAL-200: Interpret click through policy (no modifier checks).
                            let (policy, context) = {
                                let core = self.core.borrow();
                                let policy = core.intent_policy;
                                let context = IntentContext {
                                    focused: core.focused,
                                    has_anchor: false,
                                    is_editing: false,
                                    focused_row: core
                                        .substrate
                                        .focus_state()
                                        .focused()
                                        .map(|c| c.row_id),
                                    focused_row_expanded: false,
                                };
                                (policy, context)
                            };
                            let input = IntentInput::Click {
                                target: row_id,
                                modifiers: pe.modifiers,
                                is_subcontrol: false,
                            };
                            let intents = policy.interpret(&input, &context);

                            // Check if policy indicates a range operation (arm drag).
                            let is_range = intents.iter().any(|i| {
                                matches!(
                                    i,
                                    TabularIntent::Selection(SelectionIntent::ExtendToRow { .. })
                                )
                            });

                            if is_range {
                                // Range operation: capture pointer for potential drag.
                                // Don't change selection until Move (preserves anchor for click-only).
                                cx.capture_pointer(PointerButton::Primary);
                                self.drag_active = true;
                                self.drag_anchor = Some(row_id);
                                self.drag_last = Some(row_id);
                                self.drag_did_extend = false;
                                self.drag_is_range = true;
                            } else {
                                // Non-range: dispatch intents immediately.
                                let mut core = self.core.borrow_mut();
                                for intent in &intents {
                                    core.substrate.handle_intent(intent);
                                }
                                core.set_focus_by_row_id(row_id);
                            }
                        } else {
                            // Clicked empty space - finalize any drag session.
                            self.finalize_drag();
                        }
                    }
                    false
                }

                // =============================================================
                // Up: End drag session (Capture + Target phases)
                // =============================================================
                PointerEventKind::Up if pe.button == Some(PointerButton::Primary) => {
                    if phase == EventPhase::Capture || phase == EventPhase::Target {
                        if self.drag_active {
                            let did_extend = self.drag_did_extend;
                            let anchor_row = self.drag_anchor;
                            let was_range = self.drag_is_range;

                            // Clear drag state.
                            self.finalize_drag();

                            if was_range && !did_extend {
                                // Range click with no drag movement: extend from ORIGINAL anchor.
                                // This preserves standard range-click behavior (extend selection).
                                if let Some(row_id) = anchor_row {
                                    let mut core = self.core.borrow_mut();
                                    core.action_extend_to_row(row_id);
                                }
                            }
                            // Range gestures never activate, return consumed.
                            if was_range {
                                return true;
                            }
                        }
                    }
                    false
                }

                // =============================================================
                // DoubleClick: Expansion toggle (SPEC-HAL-313 §9)
                //
                // IntentPolicy handles the decision: if expansion_enabled,
                // emits ExpansionIntent::Toggle; otherwise falls back to
                // ActivationIntent::Activate (if activation_mode == OnDoubleClick).
                // =============================================================
                PointerEventKind::DoubleClick if pe.button == Some(PointerButton::Primary) => {
                    if phase != EventPhase::Target {
                        return false;
                    }

                    // INV-RESIZE-EXCLUSIVE: No row interaction while resize is active.
                    if self.core.borrow().active_resize_separator.is_some() {
                        return false;
                    }

                    // Separator zone check: yield to ListView's auto-size handler.
                    let local_x = pe.global_pos.0 - rect.x;
                    if self.is_in_separator_hit_zone(local_x) {
                        return false;
                    }

                    let hit_row = self.hit_test_row(local_y);
                    let Some(row_id) = hit_row else {
                        return false;
                    };

                    // Suppress expansion toggle in expansion content region.
                    // Double-clicking the expansion area must NOT collapse the row.
                    if Self::is_y_in_expansion(local_y, &self.core.borrow()) {
                        return false;
                    }

                    // Interpret through policy.
                    let (policy, context) = {
                        let core = self.core.borrow();
                        let policy = core.intent_policy;
                        let context = IntentContext {
                            focused: core.focused,
                            has_anchor: false,
                            is_editing: false,
                            focused_row: core.substrate.focus_state().focused().map(|c| c.row_id),
                            focused_row_expanded: core.substrate.expansion().is_expanded(row_id),
                        };
                        (policy, context)
                    };
                    let input = IntentInput::DoubleClick { target: row_id };
                    let intents = policy.interpret(&input, &context);

                    if intents.is_empty() {
                        return false;
                    }

                    // Dispatch intents.
                    let callback = {
                        let mut core = self.core.borrow_mut();
                        for intent in &intents {
                            core.substrate.handle_intent(intent);
                        }
                        core.activation_callback.clone()
                    };

                    // Activation callback (if any).
                    let mut needs_invalidation = false;
                    if let Some(cb) = callback {
                        for intent in &intents {
                            if let TabularIntent::Activation(ActivationIntent::Activate {
                                row_id,
                            }) = intent
                            {
                                cb(*row_id);
                                needs_invalidation = true;
                            }
                        }
                    }

                    // Expansion intents require subtree invalidation.
                    for intent in &intents {
                        if matches!(intent, TabularIntent::Expansion(_)) {
                            needs_invalidation = true;
                            break;
                        }
                    }

                    if needs_invalidation {
                        cx.invalidate_subtree();
                    }

                    true
                }

                _ => false,
            }
        } else {
            false
        }
    }

    fn debug_type_name(&self) -> &'static str {
        "ListViewBody"
    }

    /// Sync scroll position from ScrollArea to substrate.
    ///
    /// Uses the non-token scroll setter: updates scroll state without producing
    /// a VisibleRangeToken. Row realization happens in resolve_layout_geometry()
    /// during the layout pass. Returning true causes app.rs to mark layout dirty,
    /// which guarantees resolve_layout_geometry() runs this frame.
    fn sync_scroll(&mut self, scroll_y: f32) -> bool {
        let mut core = self.core.borrow_mut();
        core.substrate.set_scroll_y_from_scroll_area(scroll_y)
    }

    /// Take requested scroll Y for focus-driven auto-scroll.
    fn take_requested_scroll_y(&mut self) -> Option<f32> {
        self.core.borrow_mut().take_requested_scroll_y()
    }

    /// Return separator X positions in content-space coordinates.
    ///
    /// Used by ScrollArea for INV-RESIZE-ARM-FORWARDING: scoped PointerDown bubbling.
    /// ScrollArea adds its own content offset (root_inset) to convert to ScrollArea-local.
    ///
    /// Domain-aware: pinned separators are at fixed viewport positions, which in
    /// content-space shift with scroll_x. Scrollable separators are at fixed
    /// content-space positions.
    fn separator_hit_bands(&self) -> Option<Vec<f32>> {
        let core = self.core.borrow();
        // Guard: geometry must be resolved for the current epoch before reads.
        // Post-layout sync may call this before TabularSubstrate::layout() has run.
        if !core.substrate.geometry_resolved_for_current_epoch() {
            return None;
        }
        let scroll_x = core
            .horizontal_scroll_link
            .as_ref()
            .map_or(0.0, |l| l.get());
        // INV-SEPARATOR-PLACEMENT: Only between adjacent columns, not after last.
        let all_slots: Vec<_> = core.substrate.geometry_view().header_slots().collect();
        let bands: Vec<f32> = all_slots[..all_slots.len().saturating_sub(1)]
            .iter()
            .map(|slot| {
                if slot.scroll_domain != ColumnScrollDomain::Scrollable {
                    slot.x + slot.width - 1.0 + scroll_x // pinned viewport → content-space
                } else {
                    slot.x + slot.width - 1.0 // already content-space
                }
            })
            .collect();

        if bands.is_empty() { None } else { Some(bands) }
    }
}
