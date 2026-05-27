// =============================================================================
// TreeViewBody: Row content widget for TreeView body region
// =============================================================================
//
// This widget paints tree rows and is the content of ScrollArea.
// It shares state with TreeView via Rc<RefCell<TreeViewCore>>.
//
// ScrollArea handles:
// - Scroll state and smooth scrolling
// - Scroll event handling
// - Clipping
// - Scrollbar rendering
//
// TreeViewBody handles:
// - Row painting at layout positions (NO scroll math — ScrollArea does that)
// - Tree guide lines
// - Disclosure triangles (expand/collapse)
// - Row hit-testing and expand/collapse events
//
// Mirrors ListViewBody (src/widgets/list_view/body.rs) structurally.
// =============================================================================

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::core::event::{Event, EventPhase, PointerButton, PointerEventKind};
use crate::core::icon::IconId;
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size, snap_to_physical};
use crate::core::ordered_selection::{
    OrderedSelectionAction, OrderedSelectionState, reduce_ordered_selection,
};
use crate::core::paint::LAYER_CONTENT;
use crate::core::text_engine::compute_control_text_baseline_y;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget};
use crate::core::widget_tree::WidgetKey;
use crate::engines::cell_source::{Cell, CellSource, PropertyValue, Severity};
use crate::engines::hierarchical::{HierarchicalTabularSubstrate, VisibleRow};
use crate::model::tabular::row_expansion::{ExpandedHeightPolicy, ExpansionPolicy};
use crate::widgets::tabular_view::expandable_row_host::ExpandableRowHost;

use super::tree_view::{SEPARATOR_HIT_HALF_WIDTH, ensure_focus_visible};
use crate::utils::id::{TreeWidgetId, WidgetInternalId};
use crate::widgets::disclosure_toggle::DisclosureToggle;
use crate::widgets::tabular_view::column::ColumnId;
use crate::widgets::tabular_view::row::{RowId, RowProjection};
use crate::widgets::tabular_view::tree_paint::{self, TreeRenderData};

/// Tree indentation per depth level (pixels).
pub(super) const TREE_INDENT_STEP: f32 = 20.0;

/// Width of tree control zone (disclosure triangle hit area).
pub(super) const TREE_CONTROL_WIDTH: f32 = 16.0;

/// Width of guide lines (pixels).
const GUIDE_LINE_WIDTH: f32 = 1.0;

// =============================================================================
// Shared state between TreeView (composite) and TreeViewBody (content widget).
// Mirrors ListViewCore pattern (Rc<RefCell> shared ownership).
// =============================================================================

pub(crate) struct TreeViewCore {
    pub(crate) hts: HierarchicalTabularSubstrate,
    pub(crate) tree_column_id: Option<ColumnId>,
    pub(crate) column_titles: HashMap<ColumnId, String>,
    /// Selection state (identity-based, survives virtualization). Routes through reducer.
    pub(crate) selection: OrderedSelectionState<u64>,
    /// Drag-select anchor node_id (set on shift+pointer-down, cleared on pointer-up).
    pub(crate) selection_drag_anchor: Option<u64>,
    /// Whether a drag-select gesture is currently active (pointer captured).
    pub(crate) selection_drag_active: bool,
    /// Whether the pointer actually moved to a different row during drag.
    pub(crate) selection_drag_did_extend: bool,
    /// Currently hovered column separator (if any). Set by TreeView, read by body for paint.
    pub(crate) hovered_separator: Option<ColumnId>,
    /// Currently resizing column separator (if any). Active resize visual has priority over hover.
    pub(crate) active_resize_separator: Option<ColumnId>,
    /// Horizontal scroll link for header alignment with body scroll.
    pub(crate) horizontal_scroll_link: Option<crate::core::scroll_container::HorizontalScrollLink>,
    /// Whether the parent TreeView currently has keyboard focus.
    /// Set by TreeView::on_focus / on_blur. Paint uses this to choose
    /// row_selected vs row_selected_inactive (mirrors ListView's core.focused).
    pub(crate) focused: bool,
    /// Body widget's TreeWidgetId for layout invalidation.
    ///
    /// Set by TreeViewBody on first event dispatch. Used by TreeView to mark
    /// Body dirty when column widths change (Body must re-resolve geometry).
    pub(crate) body_widget_id: Option<TreeWidgetId>,
    /// Requested scroll Y for focus reveal after keyboard navigation.
    /// Set by TreeView::handle_keyboard, consumed by TreeViewBody::take_requested_scroll_y.
    pub(super) requested_scroll_y: Option<f32>,
    /// Cached scale factor for geometry resolution.
    pub(crate) scale_factor: f32,
    /// SPEC-HAL-313 §3.5: Pending row widget factory.
    /// Set by TreeView::set_row_widget_factory(). Will be taken by TreeViewBody
    /// when HTS variable-height support enables body integration.
    pub(crate) row_widget_factory:
        Option<Box<dyn Fn(RowId) -> Box<dyn crate::core::widget::Widget>>>,
    /// Cell content source for non-tree columns. Read-only at this stage.
    ///
    /// `None` means data columns paint empty (legacy behavior preserved).
    /// `Some` enables per-variant cell rendering from `PropertyValue`.
    ///
    /// SPEC-HAL-188 (CellReader contract). `TreeViewBody` populates a
    /// per-realization `realized_cell_values` cache at end of layout from
    /// this source; paint reads only from the cache (SPEC-PM-016-R1).
    pub(crate) cell_source: Option<Rc<RefCell<dyn CellSource>>>,
}

// =============================================================================
// INV-TV-3 / INV-TV-6: O(1) TreeRenderData impl for Vec<VisibleRow>.
// Index parameter is the visible index (position in the Vec), NOT physical row index.
// =============================================================================

impl TreeRenderData for Vec<VisibleRow> {
    fn depth(&self, row_index: usize) -> u32 {
        self[row_index].depth
    }

    fn has_children(&self, row_index: usize) -> bool {
        self[row_index].has_children
    }

    fn guide_mask(&self, row_index: usize) -> u64 {
        self[row_index].guide_mask
    }

    fn stem_down(&self, row_index: usize) -> bool {
        self[row_index].stem_down
    }
}

/// TreeViewBody — row content widget inside ScrollArea.
///
/// Paints tree rows with indentation, disclosure triangles, and guide lines.
/// Handles expand/collapse clicks. Does NOT own scroll state.
///
/// INV-TV-1: HTS is sole topology authority.
/// INV-TV-2: Widget does not store expansion state.
/// INV-TV-3: Paint path O(n_visible).
/// INV-TV-6: No physical row_index search in paint or hit-test.
pub struct TreeViewBody {
    id: WidgetInternalId,
    core: Rc<RefCell<TreeViewCore>>,
    /// Cached visible rows from last layout.
    visible_rows: Vec<VisibleRow>,
    /// Sorted index of the first visible row, computed during layout.
    /// Paint and hit-test read this — never recompute from scroll offset.
    first_sorted: usize,
    /// Viewport height from last layout.
    viewport_height: f32,
    /// Cached content height from last layout (total_count * row_height).
    /// Used by paint for background that covers the full content extent.
    content_height: f32,
    /// Disclosure toggle child widget nodes keyed by stable node_id (INV-UI-IDENTITY-STABLE).
    disclosure_nodes: HashMap<u64, crate::core::widget_tree::NodeId>,
    /// Cached tree-column clip rect (widget-local) for framework child clipping via clip_bounds().
    /// Constrains all DisclosureToggle children to the tree column boundary.
    tree_col_clip: Option<RectF>,
    /// Realized cell content for visible non-tree cells, populated at the
    /// end of every layout pass and read by paint.
    ///
    /// Keyed by stable `(node_id, column_id)` — virtualization shifts the
    /// visible window but identity is invariant (SPEC-PM-016-R3).
    /// Cleared at the start of every layout pass (SPEC-PM-016-R4).
    /// Paint reads this cache and never re-queries the source
    /// (SPEC-PM-016-R1 / R2).
    realized_cell_values: HashMap<(u64, ColumnId), Option<Cell>>,
    /// Debug-only: paint metadata query counter (INV-TV-3 enforcement).
    #[cfg(debug_assertions)]
    paint_query_count: std::cell::Cell<usize>,
    /// SPEC-HAL-313 §3.4: Manages per-row widget subtrees for expanded rows.
    /// Body integration deferred until HTS supports variable row heights.
    host: ExpandableRowHost,
}

impl TreeViewBody {
    pub(crate) fn new(core: Rc<RefCell<TreeViewCore>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            core,
            visible_rows: Vec::new(),
            first_sorted: 0,
            viewport_height: 0.0,
            content_height: 0.0,
            disclosure_nodes: HashMap::new(),
            tree_col_clip: None,
            realized_cell_values: HashMap::new(),
            #[cfg(debug_assertions)]
            paint_query_count: std::cell::Cell::new(0),
            host: ExpandableRowHost::new(),
        }
    }

    /// Hit-test: viewport-local Y → visible row index.
    ///
    /// `local_y` is viewport-local (pe.global_pos.1 - widget_global_rect.y).
    /// Adds scroll offset to convert to content Y, then maps to sorted index.
    fn hit_test_row(&self, local_y: f32) -> Option<usize> {
        let core = self.core.borrow();
        let row_height = core.hts.row_height();
        let scroll_offset = core.hts.scroll_offset();
        drop(core);

        if row_height <= 0.0 || local_y < 0.0 || local_y >= self.viewport_height {
            return None;
        }

        let content_y = local_y + scroll_offset;
        let sorted_index = (content_y / row_height).floor() as usize;

        if sorted_index < self.first_sorted {
            return None;
        }
        let vi = sorted_index - self.first_sorted;
        if vi < self.visible_rows.len() {
            Some(vi)
        } else {
            None
        }
    }

    /// Check if viewport-local X is on a column separator.
    ///
    /// Used to prevent row selection from consuming PointerDown events
    /// that should bubble to TreeView for column resize arming.
    fn is_on_separator(&self, local_x: f32) -> bool {
        let core = self.core.borrow();
        let scroll_x = core
            .horizontal_scroll_link
            .as_ref()
            .map_or(0.0, |l| l.get());
        let Some(layout) = core.hts.try_column_layout() else {
            return false;
        };
        let slots: Vec<_> = layout.header_slots().collect();
        drop(core);

        if slots.len() <= 1 {
            return false;
        }

        let geometry_x = local_x + scroll_x;
        slots[..slots.len() - 1].iter().any(|slot| {
            (geometry_x - (slot.x + slot.width - 1.0)).abs() <= SEPARATOR_HIT_HALF_WIDTH
        })
    }
}

impl Widget for TreeViewBody {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[crate::core::widget_tree::NodeId],
    ) -> LayoutResult {
        let __diag_t_layout = std::time::Instant::now();
        let available_width = constraints.max_width;
        let available_height = constraints.max_height;

        // SPEC-PM-016-R4: clear realized cell content for the new visible window.
        self.realized_cell_values.clear();

        let mut core = self.core.borrow_mut();
        core.hts.set_viewport_height(available_height);

        // Single engine call — topology evaluated once, returns both visible slice and total count.
        let (visible, total_count) = core.hts.visible_rows_with_total();
        let row_height = core.hts.row_height();
        let scroll_offset = core.hts.scroll_offset();
        let content_width = core.hts.column_layout().total_width();
        drop(core);

        self.visible_rows = visible;
        self.first_sorted = if row_height > 0.0 {
            (scroll_offset / row_height).floor() as usize
        } else {
            0
        };
        self.viewport_height = available_height;
        let content_height = total_count as f32 * row_height;
        self.content_height = content_height;

        // [TV-CLIP-DIAG] Temporary instrumentation. Removed after diagnosis.
        eprintln!(
            "[TV-CLIP-DIAG] avail_h={:.2} viewport_h_after_set={:.2} total={} \
             row_h={:.2} content_h={:.2} scroll_y={:.2} first_sorted={} \
             visible_rows.len={} last_visible_idx={} last_row_bottom_y={:.2} \
             unpainted_below_last_row={:.2}",
            available_height,
            self.viewport_height,
            total_count,
            row_height,
            content_height,
            scroll_offset,
            self.first_sorted,
            self.visible_rows.len(),
            self.first_sorted + self.visible_rows.len(),
            (self.first_sorted + self.visible_rows.len()) as f32 * row_height,
            (scroll_offset + available_height)
                - ((self.first_sorted + self.visible_rows.len()) as f32 * row_height),
        );

        // --- Child widget reconciliation (INV-UI-IDENTITY-STABLE) ---
        let self_node_id = cx
            .current_node()
            .expect("TreeViewBody must have current_node during layout");
        let visible_ids: HashSet<u64> = self.visible_rows.iter().map(|vr| vr.node_id).collect();

        // --- Disclosure toggle reconciliation ---
        let has_tree_col = self.core.borrow().tree_column_id.is_some();

        if has_tree_col {
            // Tree column geometry for disclosure positioning and overflow check.
            // Uses body_slots() — same resolved layout data path as paint + separator bands.
            let (tree_slot_x, tree_slot_width) = {
                let core = self.core.borrow();
                let tree_col_id = core.tree_column_id.unwrap();
                let layout = core.hts.column_layout();
                let slots: Vec<_> = layout.body_slots().collect();
                let tree_slot = slots
                    .iter()
                    .find(|s| s.column_id == tree_col_id)
                    .expect("tree column must exist in body_slots");
                (tree_slot.x, tree_slot.width)
            };

            let effective_right = tree_slot_x + tree_slot_width - 1.0;

            // clip_bounds() child clip: constrain all children (DisclosureToggle) to tree column.
            // Widget-local coords: framework converts via abs_rect.x + clip_rect.x.
            // Height = content_height (not viewport) because this clip lives inside
            // ScrollArea's ScrollNode — content-local Y range must cover all toggle positions.
            // The batcher intersects with ScrollArea's viewport clip, constraining the scissor.
            let clip_w = (effective_right - tree_slot_x).max(0.0);
            self.tree_col_clip = Some(RectF::new(tree_slot_x, 0.0, clip_w, content_height));

            // Nodes eligible for disclosure toggles: visible, has_children, AND fits within
            // the effective clip boundary (same boundary used in paint for tree-column clip).
            let eligible_ids: HashSet<u64> = self
                .visible_rows
                .iter()
                .filter(|vr| vr.has_children)
                .filter(|vr| {
                    let indent = vr.depth as f32 * TREE_INDENT_STEP;
                    let bx = tree_slot_x + indent + (TREE_INDENT_STEP - TREE_CONTROL_WIDTH) * 0.5;
                    bx + TREE_CONTROL_WIDTH <= effective_right
                })
                .map(|vr| vr.node_id)
                .collect();

            // Remove stale disclosure nodes (INV-CHILD-BOUNDED).
            let stale: Vec<u64> = self
                .disclosure_nodes
                .keys()
                .filter(|id| !eligible_ids.contains(id))
                .copied()
                .collect();
            for id in stale {
                if let Some(child_node) = self.disclosure_nodes.remove(&id) {
                    cx.tree.remove_node(child_node);
                }
            }

            let disclosure_constraints =
                Constraints::tight(Size::new(TREE_CONTROL_WIDTH, row_height));

            for (i, vr) in self.visible_rows.iter().enumerate() {
                if !eligible_ids.contains(&vr.node_id) {
                    continue;
                }
                let node_id = vr.node_id;

                let child_node = if let Some(&existing) = self.disclosure_nodes.get(&node_id) {
                    // Sync expanded state from HTS projection.
                    if let Some(n) = cx.tree.node_mut(existing) {
                        if let Some(dt) = n.widget.as_any_mut().downcast_mut::<DisclosureToggle>() {
                            dt.set_expanded(vr.expanded);
                        }
                    }
                    existing
                } else {
                    // Create new disclosure toggle with callback routed to HTS.
                    // Toggle is immediate — HTS is sole topology authority.
                    let core_rc = self.core.clone();
                    let dt = DisclosureToggle::new(vr.expanded).on_toggle(move || {
                        core_rc.borrow_mut().hts.toggle_by_id(node_id);
                    });
                    // Disclosure tag = bit 0 = 0 (`node_id << 1`). Cell-
                    // editor pools use bit 0 = 1, making the two pools
                    // structurally disjoint regardless of node_id range.
                    let key = Some(WidgetKey::U64(node_id << 1));
                    let child = cx.tree.add_child(self_node_id, Box::new(dt), key, 0);
                    self.disclosure_nodes.insert(node_id, child);
                    child
                };

                cx.layout_child(child_node, disclosure_constraints);

                // Position: in tree column at indent offset, content-local Y.
                let indent = vr.depth as f32 * TREE_INDENT_STEP;
                let bx = tree_slot_x + indent + (TREE_INDENT_STEP - TREE_CONTROL_WIDTH) * 0.5;
                let by = (self.first_sorted + i) as f32 * row_height;
                cx.set_child_rect(
                    child_node,
                    RectF::new(bx, by, TREE_CONTROL_WIDTH, row_height),
                );
            }
        } else {
            // No tree column — remove all disclosure nodes.
            for (_, child_node) in self.disclosure_nodes.drain() {
                cx.tree.remove_node(child_node);
            }
            self.tree_col_clip = None;
        }

        // SPEC-PM-016-R1: realize per-cell content alongside per-cell
        // geometry. Layout owns content resolution; paint reads only the
        // cache. Iteration is bounded by visible_rows × non-tree columns.
        // SPEC-PM-016-R5: `cell_source.cell()` MUST be O(1) per call;
        // consumer caches internally if its raw lookup is not.
        let non_tree_col_ids: Vec<ColumnId> = {
            let core = self.core.borrow();
            let tree_col_id = core.tree_column_id;
            core.hts
                .column_layout()
                .body_slots()
                .map(|s| s.column_id)
                .filter(|cid| Some(*cid) != tree_col_id)
                .collect()
        };
        let cell_source_rc: Option<Rc<RefCell<dyn CellSource>>> =
            self.core.borrow().cell_source.clone();
        if let Some(source_rc) = cell_source_rc {
            let source = source_rc.borrow();
            for vr in &self.visible_rows {
                for col_id in &non_tree_col_ids {
                    let cell_opt = source.cell(vr.node_id, *col_id);
                    self.realized_cell_values
                        .insert((vr.node_id, *col_id), cell_opt);
                }
            }
        }

        // Layout contract: size = viewport-constrained, content_size = total extent.
        // ScrollArea uses content_size for scroll domain (scrollbar sizing, max_scroll).
        let size = Size::new(available_width, available_height);
        let content_size = Size::new(content_width, content_height);
        let __diag_result = LayoutResult::new(size, content_size);
        let __diag_dt = __diag_t_layout.elapsed();
        if __diag_dt.as_millis() > 5 {
            eprintln!(
                "[DIAG] TreeViewBody::layout: {}ms  visible_rows={}  content_height={:.0}",
                __diag_dt.as_millis(),
                self.visible_rows.len(),
                self.content_height
            );
        }
        __diag_result
    }

    fn paint(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        _children: &[crate::core::widget_tree::NodeId],
    ) {
        let __diag_t_paint = std::time::Instant::now();
        let theme = cx.theme;
        let font_size = theme.typography.font_size;

        #[cfg(debug_assertions)]
        self.paint_query_count.set(0);

        // Debug-only clip stack depth guard.
        #[cfg(debug_assertions)]
        let mut clip_depth: i32 = 0;

        // Content width for row backgrounds — must span full scrollable width.
        let content_width = self.core.borrow().hts.column_layout().total_width();
        let row_bg_width = content_width.max(rect.width);

        // Background at LAYER_CONTENT - 2: must draw before guides (LAYER_CONTENT - 1)
        // and content (LAYER_CONTENT). Lower z_layer guarantees ordering regardless of
        // clip_hash variance across scroll ticks.
        cx.scene.push_rect(
            RectF::new(
                rect.x,
                rect.y,
                row_bg_width,
                self.content_height.max(rect.height),
            ),
            theme.colors.list.row_background,
            LAYER_CONTENT - 2,
            None,
        );

        if self.visible_rows.is_empty() {
            return;
        }

        let core = self.core.borrow();
        let row_height = core.hts.row_height();
        let tree_col_id = core.tree_column_id;
        let slots: Vec<_> = core.hts.column_layout().body_slots().collect();
        let sep_slots: Vec<_> = core.hts.column_layout().header_slots().collect();
        let hovered_sep = core.hovered_separator;
        let active_sep = core.active_resize_separator;
        let scroll_x = core
            .horizontal_scroll_link
            .as_ref()
            .map_or(0.0, |l| l.get());
        let scroll_y = core.hts.scroll_offset();

        let first_sorted = self.first_sorted;

        let sf = cx.scene.scale_factor();
        let base_x = rect.x;
        let snapped_y = snap_to_physical(rect.y, sf);

        // INV-TV-PAINT-CONTENT-COORDS: Canonical Y for every per-row primitive.
        // All passes use this — no per-pass drift, no visible-index-only variant.
        let row_y_abs = |vi: usize| -> f32 { snapped_y + (first_sorted + vi) as f32 * row_height };

        // Precompute column slot lookups — deterministic, no per-row iteration dependence.
        let tree_slot =
            tree_col_id.and_then(|id| slots.iter().find(|s| s.column_id == id).copied());

        // --- Row selection backgrounds + focus outlines (LAYER_CONTENT - 2) ---
        // Mirrors ListView Pass 1: selection bg over default bg, focus border on top.
        let list_colors = &theme.colors.list;
        for (i, vr) in self.visible_rows.iter().enumerate() {
            let is_selected = core.selection.is_selected(vr.node_id);
            let is_focused = core.selection.is_focused(vr.node_id);
            if is_selected || is_focused {
                let row_y = row_y_abs(i);
                let row_rect = RectF::new(base_x, row_y, row_bg_width, row_height);
                if is_selected {
                    let sel_color = if core.focused {
                        list_colors.row_selected
                    } else {
                        list_colors.row_selected_inactive
                    };
                    cx.scene
                        .push_rect(row_rect, sel_color, LAYER_CONTENT - 2, None);
                }
                if is_focused {
                    cx.scene.push_border_rect(
                        row_rect,
                        theme.colors.borders.focus,
                        1.0,
                        LAYER_CONTENT,
                        None,
                    );
                }
            }
        }

        // --- Guide lines (clipped to tree column) ---
        if let Some(ts) = tree_slot {
            let tree_col_x = base_x + ts.x;

            let row_projections: Vec<_> = self
                .visible_rows
                .iter()
                .enumerate()
                .map(|(vi, vr)| RowProjection {
                    row_id: RowId::from_raw(vr.row_index as u64),
                    row_index: vi,
                    y_offset: (first_sorted + vi) as f32 * row_height,
                    height: row_height,
                })
                .collect();

            // INV-TV-GUIDES-VISIBLE-RANGE: Clip to content-local row extent, not viewport.
            // The batcher shifts all coords inside a ScrollNode by -scroll_offset.
            // A viewport-relative clip (rect.y, rect.height) diverges from content-local
            // guide rects once scroll_offset > viewport_height, clipping them out.
            // Content-local clip stays aligned with guide content through any scroll.
            //
            // INV-CLIP-EDGE-ON-SEPARATOR: Right edge derived from the same canonical
            // separator X used by the separator paint pass (base_x + slot.x + slot.width - 1.0).
            let content_top = row_y_abs(0);
            let content_h = self.visible_rows.len() as f32 * row_height;
            let tree_col_sep_x = snap_to_physical(base_x + ts.x + ts.width - 1.0, sf);
            let tree_clip_w = (tree_col_sep_x - tree_col_x).max(0.0);
            let clip = RectF::new(tree_col_x, content_top, tree_clip_w, content_h);
            cx.scene.begin_clip(clip, None);
            #[cfg(debug_assertions)]
            {
                clip_depth += 1;
            }

            let guide_color = tree_paint::compute_guide_color(
                theme.colors.list.row_background,
                theme.colors.list.text,
            );
            let guide_rects: Vec<RectF> = tree_paint::build_tree_guide_rects(
                &row_projections,
                &self.visible_rows,
                tree_col_x,
                TREE_INDENT_STEP,
                GUIDE_LINE_WIDTH,
                rect.y,
                sf,
            );
            // Guide mesh at LAYER_CONTENT - 1: above background, below disclosure
            // toggles and icons (LAYER_CONTENT). Toggles must render above guides.
            cx.scene
                .push_rect_mesh(&guide_rects, guide_color, LAYER_CONTENT - 1);

            cx.scene.end_clip();
            #[cfg(debug_assertions)]
            {
                clip_depth -= 1;
            }
        }

        // --- Per-cell content (text labels only; disclosure toggles are child widgets) ---
        let text_padding = theme.list_geom.padding_x;

        for (i, vr) in self.visible_rows.iter().enumerate() {
            let row_y = row_y_abs(i);
            let indent = vr.depth as f32 * TREE_INDENT_STEP;
            let is_selected = core.selection.is_selected(vr.node_id);
            let text_color = if is_selected {
                list_colors.text_selected
            } else {
                list_colors.text
            };

            #[cfg(debug_assertions)]
            self.paint_query_count.set(self.paint_query_count.get() + 4);

            for slot in &slots {
                let cell_x = base_x + slot.x;
                // INV-CLIP-EDGE-ON-SEPARATOR: Clip right edge matches separator X.
                let col_sep_x = snap_to_physical(base_x + slot.x + slot.width - 1.0, sf);
                let cell_clip_w = (col_sep_x - cell_x).max(0.0);
                let cell_rect = RectF::new(cell_x, row_y, cell_clip_w, row_height);
                cx.scene.begin_clip(cell_rect, None);
                #[cfg(debug_assertions)]
                {
                    clip_depth += 1;
                }

                if tree_slot.map_or(false, |s| s.column_id == slot.column_id) {
                    // --- Tree column: icon + text label (disclosure handled by child widget) ---
                    let icon_size = (row_height * 0.7).floor().clamp(12.0, 18.0);
                    let icon_gap = 3.0_f32;
                    let icon_x = cell_x + indent + TREE_INDENT_STEP;
                    let icon_y = row_y + (row_height - icon_size) / 2.0;

                    let icon_color = if vr.has_children {
                        cx.theme.colors.icons.folder
                    } else {
                        cx.theme.colors.icons.file
                    };

                    if vr.has_children {
                        let folder_id = if vr.expanded {
                            IconId::FOLDER_OPEN
                        } else {
                            IconId::FOLDER
                        };
                        if let Some(def) = cx.icon_registry.get(folder_id) {
                            cx.scene.push_icon(
                                def,
                                icon_x,
                                icon_y,
                                icon_size,
                                icon_color,
                                LAYER_CONTENT,
                            );
                        }
                    } else {
                        if let Some(def) = cx.icon_registry.get(IconId::FILE) {
                            cx.scene.push_icon(
                                def,
                                icon_x,
                                icon_y,
                                icon_size,
                                icon_color,
                                LAYER_CONTENT,
                            );
                        }
                    }

                    let text_x = cell_x + indent + TREE_INDENT_STEP + icon_size + icon_gap;
                    let max_w = slot.width - indent - TREE_INDENT_STEP - icon_size - icon_gap;
                    if max_w > 0.0 && !vr.label.is_empty() {
                        let run = cx.text_engine.shape(&vr.label, font_size);
                        let text_y = row_y + (row_height - run.height) / 2.0;
                        cx.text_engine
                            .draw(&run, text_x, text_y, text_color, cx.scene);
                    }
                } else {
                    // --- Non-tree column: render cell from realized cache ---
                    //
                    // SPEC-PM-016-R1 / R2: paint reads only the cache; no
                    // per-paint source query. Cache key is stable
                    // `(node_id, column_id)` — virtualization-invariant
                    // (SPEC-PM-016-R3).
                    let cell_opt = self
                        .realized_cell_values
                        .get(&(vr.node_id, slot.column_id))
                        .and_then(|c| c.as_ref());
                    if let Some(cell) = cell_opt {
                        let is_readonly =
                            !cell.editable || matches!(cell.value, PropertyValue::ReadOnly(_));
                        let value_color = if is_readonly {
                            theme.colors.typography.secondary
                        } else if is_selected {
                            list_colors.text_selected
                        } else {
                            list_colors.text
                        };

                        let cell_inner_x = cell_x + text_padding;
                        let mut content_x = cell_inner_x;
                        let mut render_text = true;

                        match &cell.value {
                            PropertyValue::Color(c) => {
                                // Color swatch + hex display_text. Mirrors
                                // PE v2 data-cell pattern
                                // (property_editor_v2/body.rs:1163-1180).
                                let swatch_size = (row_height - 6.0).max(0.0);
                                let swatch_y = row_y + (row_height - swatch_size) / 2.0;
                                cx.scene.push_rect(
                                    RectF::new(cell_inner_x, swatch_y, swatch_size, swatch_size),
                                    *c,
                                    LAYER_CONTENT,
                                    None,
                                );
                                cx.scene.push_border_rect(
                                    RectF::new(cell_inner_x, swatch_y, swatch_size, swatch_size),
                                    theme.colors.borders.subtle,
                                    1.0,
                                    LAYER_CONTENT + 1,
                                    None,
                                );
                                content_x = cell_inner_x + swatch_size + 4.0;
                            }
                            PropertyValue::Bool(b) => {
                                // Bool: rect outline + check icon if true.
                                // Direct paint — no child Checkbox widget at
                                // this stage.
                                let box_size = (row_height - 8.0).max(0.0);
                                let box_x = cell_inner_x;
                                let box_y = row_y + (row_height - box_size) / 2.0;
                                cx.scene.push_border_rect(
                                    RectF::new(box_x, box_y, box_size, box_size),
                                    theme.colors.borders.default,
                                    1.0,
                                    LAYER_CONTENT,
                                    None,
                                );
                                if *b {
                                    if let Some(def) = cx.icon_registry.get(IconId::CHECK) {
                                        cx.scene.push_icon(
                                            def,
                                            box_x,
                                            box_y,
                                            box_size,
                                            value_color,
                                            LAYER_CONTENT + 1,
                                        );
                                    }
                                }
                                render_text = false;
                            }
                            PropertyValue::Badge(label, severity) => {
                                // Severity-colored text. SPEC-HAL-332 §3.
                                // Neutral falls back to the surrounding
                                // value_color (preserves read-only /
                                // selected color rules); the four
                                // semantic roles override with their
                                // theme tokens regardless of selection,
                                // so functional state always reads.
                                let badge_color = match severity {
                                    Severity::Neutral => value_color,
                                    Severity::Success => theme.colors.semantic.success,
                                    Severity::Warning => theme.colors.semantic.warning,
                                    Severity::Error => theme.colors.semantic.error,
                                    Severity::Info => theme.colors.semantic.info,
                                };
                                let run = cx.text_engine.shape(label, font_size);
                                let metrics = cx.text_engine.font_metrics(font_size);
                                let baseline_y = row_y
                                    + compute_control_text_baseline_y(
                                        row_height,
                                        metrics.ascent,
                                        metrics.descent,
                                        theme.typography.baseline_offset,
                                    );
                                let text_y = baseline_y - metrics.ascent;
                                cx.text_engine.draw(
                                    &run,
                                    cell_inner_x,
                                    text_y,
                                    badge_color,
                                    cx.scene,
                                );
                                render_text = false;
                            }
                            PropertyValue::String(_)
                            | PropertyValue::Integer(_)
                            | PropertyValue::Float(_)
                            | PropertyValue::Choice { .. }
                            | PropertyValue::KeyBinding(_)
                            | PropertyValue::ReadOnly(_) => {
                                // Fall through to display_text rendering below.
                            }
                        }

                        if render_text {
                            let display = cell.value.display_text();
                            if !display.is_empty() {
                                let run = cx.text_engine.shape(&display, font_size);
                                let metrics = cx.text_engine.font_metrics(font_size);
                                let baseline_y = row_y
                                    + compute_control_text_baseline_y(
                                        row_height,
                                        metrics.ascent,
                                        metrics.descent,
                                        theme.typography.baseline_offset,
                                    );
                                let text_y = baseline_y - metrics.ascent;
                                cx.text_engine
                                    .draw(&run, content_x, text_y, value_color, cx.scene);
                            }
                        }
                    }
                }

                cx.scene.end_clip();
                #[cfg(debug_assertions)]
                {
                    clip_depth -= 1;
                }
            }
        }

        // --- Column separators (all scrollable, body in ScrollArea content space) ---
        // INV-RESIZE-VISUAL-CONSISTENCY: Separator X matches header separator X.
        // INV-SEP-Z-PRIORITY: Active > Hovered > Normal
        //
        // Slot source: header_slots() — same boundary definition as TreeView header.
        // (header_slots and body_slots return identical data; explicit for parity.)
        //
        // SPEC-PM-007: Separators at LAYER_CONTENT + 1, active/hover at +2.
        // Must be strictly above backgrounds to avoid clip-hash ordering flicker.
        //
        // Separator X: snap in content space. ScrollNode applies
        // -scroll_x automatically. Matches header snap order.
        {
            let inter_column_slots = &sep_slots[..sep_slots.len().saturating_sub(1)];

            // Normal pass: 1px, borders.subtle.
            for slot in inter_column_slots {
                let is_active = active_sep == Some(slot.column_id);
                let is_hovered = hovered_sep == Some(slot.column_id);
                if is_active || is_hovered {
                    continue;
                }
                let sep_x = snap_to_physical(base_x + slot.x + slot.width - 1.0, sf);
                let sep_rect = RectF::new(sep_x, rect.y + scroll_y, 1.0, rect.height);
                cx.scene.push_rect(
                    sep_rect,
                    cx.theme.colors.borders.subtle,
                    LAYER_CONTENT + 1,
                    None,
                );
            }

            // Hovered/active pass: 2px, borders.focus (active) or borders.default (hovered).
            for slot in inter_column_slots {
                let is_active = active_sep == Some(slot.column_id);
                let is_hovered = hovered_sep == Some(slot.column_id);
                if !is_active && !is_hovered {
                    continue;
                }
                let sep_x = snap_to_physical(base_x + slot.x + slot.width - 1.0, sf);
                let (sep_w, sep_color) = if is_active {
                    (2.0, cx.theme.colors.borders.focus)
                } else {
                    (2.0, cx.theme.colors.borders.default)
                };
                let sep_rect = RectF::new(sep_x, rect.y + scroll_y, sep_w, rect.height);
                cx.scene
                    .push_rect(sep_rect, sep_color, LAYER_CONTENT + 2, None);
            }
        }

        drop(core);

        // Clip stack balance assertion.
        #[cfg(debug_assertions)]
        debug_assert_eq!(
            clip_depth, 0,
            "Clip stack imbalance in TreeViewBody::paint()"
        );

        // INV-TV-3: Assert paint metadata queries bounded by O(n_visible).
        #[cfg(debug_assertions)]
        {
            let n = self.visible_rows.len();
            let count = self.paint_query_count.get();
            debug_assert!(
                count <= n * 4,
                "INV-TV-3 violation: paint metadata queries ({}) exceed 4 * visible_rows ({})",
                count,
                n * 4
            );
        }

        let __diag_dt = __diag_t_paint.elapsed();
        if __diag_dt.as_millis() > 5 {
            eprintln!(
                "[DIAG] TreeViewBody::paint: {}ms  visible_rows={}",
                __diag_dt.as_millis(),
                self.visible_rows.len()
            );
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Store widget_id in core for TreeView to invalidate us when column widths change.
        // Only needs to happen once (check avoids borrow_mut on every event).
        if self.core.borrow().body_widget_id.is_none() {
            self.core.borrow_mut().body_widget_id = Some(cx.widget_id);
        }

        // Target-only for non-drag events: when a click lands on a DisclosureToggle child,
        // that child is the Target (and consumes it). TreeViewBody only receives Target for
        // clicks directly on the body surface — no ad-hoc coordinate exclusion needed.
        // Exception: during an active drag-select, Capture-phase Move/Up events must
        // pass through (pointer is captured by this widget).
        let drag_active = self.core.borrow().selection_drag_active;
        if phase != EventPhase::Target && !(drag_active && phase == EventPhase::Capture) {
            return false;
        }

        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }
                    let Some(rect) = cx.widget_global_rect() else {
                        return false;
                    };

                    // If click is on a column separator, don't consume — allow bubble
                    // to TreeView for resize arming (INV-RESIZE-ARM-FORWARDING).
                    let local_x = pe.global_pos.0 - rect.x;
                    if self.is_on_separator(local_x) {
                        return false;
                    }

                    let local_y = pe.global_pos.1 - rect.y;
                    if let Some(vi) = self.hit_test_row(local_y) {
                        let node_id = self.visible_rows[vi].node_id;
                        if pe.modifiers.shift {
                            // Arm drag session — do NOT dispatch selection yet.
                            // Mirrors ListView: defer selection to PointerUp (click-only)
                            // or PointerMove (drag). Preserves existing anchor_key.
                            let mut core = self.core.borrow_mut();
                            core.selection_drag_anchor = Some(node_id);
                            core.selection_drag_active = true;
                            core.selection_drag_did_extend = false;
                            drop(core);
                            cx.capture_pointer(PointerButton::Primary);
                        } else {
                            // Non-shift click: terminate any prior drag session.
                            let action = if pe.modifiers.ctrl || pe.modifiers.meta {
                                OrderedSelectionAction::Toggle { key: node_id }
                            } else {
                                OrderedSelectionAction::Select { key: node_id }
                            };
                            let mut core = self.core.borrow_mut();
                            core.selection_drag_anchor = None;
                            core.selection_drag_active = false;
                            core.selection_drag_did_extend = false;
                            let core_ref = &mut *core;
                            reduce_ordered_selection(
                                &mut core_ref.selection,
                                action,
                                &core_ref.hts,
                            );
                            drop(core);
                            cx.invalidate_layout();
                        }
                        return true;
                    }
                    false
                }
                PointerEventKind::Move => {
                    let core_ref = self.core.borrow();
                    if !core_ref.selection_drag_active {
                        return false;
                    }
                    let anchor = match core_ref.selection_drag_anchor {
                        Some(a) => a,
                        None => return false,
                    };
                    drop(core_ref);

                    let Some(rect) = cx.widget_global_rect() else {
                        return false;
                    };
                    let local_y = pe.global_pos.1 - rect.y;
                    if let Some(vi) = self.hit_test_row(local_y) {
                        let current_id = self.visible_rows[vi].node_id;
                        // Only dispatch when pointer reaches a different row than anchor.
                        if current_id != anchor {
                            let mut core = self.core.borrow_mut();
                            core.selection_drag_did_extend = true;
                            let core_ref = &mut *core;
                            reduce_ordered_selection(
                                &mut core_ref.selection,
                                OrderedSelectionAction::DragSelect {
                                    anchor,
                                    current: current_id,
                                },
                                &core_ref.hts,
                            );
                            drop(core);
                            cx.invalidate_layout();
                        }
                    }
                    true
                }
                PointerEventKind::Up => {
                    let mut core = self.core.borrow_mut();
                    if !core.selection_drag_active {
                        return false;
                    }
                    let did_extend = core.selection_drag_did_extend;
                    let anchor_row = core.selection_drag_anchor;

                    if did_extend {
                        // Actual drag occurred: finalize DragSelect session.
                        let core_ref = &mut *core;
                        reduce_ordered_selection(
                            &mut core_ref.selection,
                            OrderedSelectionAction::DragEnd,
                            &core_ref.hts,
                        );
                    } else if let Some(row_id) = anchor_row {
                        // SHIFT+Click with no movement: extend from existing anchor
                        // to clicked row (mirrors ListView's action_extend_to_row).
                        let core_ref = &mut *core;
                        reduce_ordered_selection(
                            &mut core_ref.selection,
                            OrderedSelectionAction::ExtendTo { key: row_id },
                            &core_ref.hts,
                        );
                    }

                    core.selection_drag_anchor = None;
                    core.selection_drag_active = false;
                    core.selection_drag_did_extend = false;
                    drop(core);
                    cx.release_pointer();
                    cx.invalidate_layout();
                    true
                }
                PointerEventKind::DoubleClick => {
                    if phase != EventPhase::Target {
                        return false;
                    }
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }
                    let Some(rect) = cx.widget_global_rect() else {
                        return false;
                    };

                    // INV-SEPARATOR-DBLCLICK-NOT-CONSUMED: If on separator, bubble.
                    let local_x = pe.global_pos.0 - rect.x;
                    if self.is_on_separator(local_x) {
                        return false;
                    }

                    let local_y = pe.global_pos.1 - rect.y;
                    if let Some(vi) = self.hit_test_row(local_y) {
                        let vr = &self.visible_rows[vi];
                        if vr.has_children {
                            let node_id = vr.node_id;
                            let mut core = self.core.borrow_mut();
                            core.hts.toggle_by_id(node_id);
                            let fresh = core.hts.visible_rows();
                            ensure_focus_visible(&mut core, &fresh);
                            drop(core);
                            cx.invalidate_layout();
                            return true;
                        }
                    }
                    false
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Sync scroll position from ScrollArea to HTS.
    ///
    /// Dispatched by app.rs pre_layout_sync_scroll_to_lists / post_layout_sync_scroll_to_lists.
    /// ScrollArea is detected as scroll anchor automatically (widget_tree.rs:322-323).
    /// TreeViewBody receives sync_scroll as a ScrollArea descendant.
    ///
    /// Returns true if offset changed (caller marks layout dirty).
    fn sync_scroll(&mut self, scroll_y: f32) -> bool {
        let mut core = self.core.borrow_mut();
        let prev = core.hts.scroll_offset();
        if (scroll_y - prev).abs() < 0.01 {
            return false;
        }
        core.hts.scroll_to(scroll_y);
        true
    }

    /// INV-RESIZE-ARM-FORWARDING: Report separator X positions to ScrollArea
    /// so it can geometry-gate PointerDown bubbling for resize arming.
    ///
    /// Positions are in content-local coordinates (all scrollable in TreeView).
    /// Called by app.rs Phase 5 (separator_hit_bands sync).
    fn take_requested_scroll_y(&mut self) -> Option<f32> {
        self.core.borrow_mut().requested_scroll_y.take()
    }

    fn separator_hit_bands(&self) -> Option<Vec<f32>> {
        let core = self.core.borrow();
        let layout = core.hts.try_column_layout()?;
        let slots: Vec<_> = layout.header_slots().collect();
        if slots.len() <= 1 {
            return Some(Vec::new());
        }
        let bands = slots[..slots.len() - 1]
            .iter()
            .map(|slot| slot.x + slot.width - 1.0)
            .collect();
        Some(bands)
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn needs_viewport_constraint(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "TreeViewBody"
    }

    fn clip_bounds(&self) -> Option<RectF> {
        self.tree_col_clip
    }
}

// Sealed WidgetDowncast impl (required by Widget trait).
impl crate::core::widget::WidgetDowncast for TreeViewBody {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
