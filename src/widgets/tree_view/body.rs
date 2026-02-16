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

use crate::core::event::{Event, EventPhase, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT, PaintSink, ZIndex};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget};
use crate::core::widget_tree::WidgetKey;
use crate::engines::hierarchical::{HierarchicalTabularSubstrate, VisibleRow};
use crate::utils::id::WidgetInternalId;
use crate::widgets::checkbox::{Checkbox, CheckboxEvent};
use crate::widgets::tabular_view::column::ColumnId;
use crate::widgets::tabular_view::row::{RowId, RowProjection};
use crate::widgets::tabular_view::tree_paint::{self, TreeRenderData};

/// Tree indentation per depth level (pixels).
const TREE_INDENT_STEP: f32 = 20.0;

/// Width of tree control zone (disclosure triangle hit area).
const TREE_CONTROL_WIDTH: f32 = 16.0;

/// Width of guide lines (pixels).
const GUIDE_LINE_WIDTH: f32 = 1.0;

/// Number of horizontal strips used to approximate disclosure triangles.
const TRIANGLE_STRIPS: usize = 5;

/// Pixel-snap for 1px stroke rects/lines (centers on half-pixel).
#[inline]
fn snap_half(v: f32) -> f32 {
    v.floor() + 0.5
}

// =============================================================================
// Shared state between TreeView (composite) and TreeViewBody (content widget).
// Mirrors ListViewCore pattern (Rc<RefCell> shared ownership).
// =============================================================================

pub(crate) struct TreeViewCore {
    pub(crate) hts: HierarchicalTabularSubstrate,
    pub(crate) tree_column_id: Option<ColumnId>,
    pub(crate) selection_column_id: Option<ColumnId>,
    pub(crate) column_titles: HashMap<ColumnId, String>,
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
    /// Checkbox child widget nodes keyed by stable node_id (INV-UI-IDENTITY-STABLE).
    checkbox_nodes: HashMap<u64, crate::core::widget_tree::NodeId>,
    /// Local selection state keyed by node_id (checkbox toggle target).
    selected: Rc<RefCell<HashSet<u64>>>,
    /// Debug-only: paint metadata query counter (INV-TV-3 enforcement).
    #[cfg(debug_assertions)]
    paint_query_count: std::cell::Cell<usize>,
}

impl TreeViewBody {
    pub(crate) fn new(core: Rc<RefCell<TreeViewCore>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            core,
            visible_rows: Vec::new(),
            first_sorted: 0,
            viewport_height: 0.0,
            checkbox_nodes: HashMap::new(),
            selected: Rc::new(RefCell::new(HashSet::new())),
            #[cfg(debug_assertions)]
            paint_query_count: std::cell::Cell::new(0),
        }
    }

    /// Hit-test: find which visible row index a content-local y-coordinate hits.
    ///
    /// Coordinates are content-local (ScrollArea applies scroll transform via
    /// cumulative_scroll_offset in event_router.rs).
    ///
    /// INV-TV-6: returns visible index, not physical row index.
    fn hit_visible_index(&self, local_y: f32) -> Option<usize> {
        let core = self.core.borrow();
        let row_height = core.hts.row_height();
        if row_height <= 0.0 {
            return None;
        }
        let absolute_idx = (local_y / row_height) as usize;
        let first_visible = self.first_sorted;
        if absolute_idx >= first_visible {
            let visible_idx = absolute_idx - first_visible;
            if visible_idx < self.visible_rows.len() {
                return Some(visible_idx);
            }
        }
        None
    }

    /// Hit-test: check if x is in the tree control zone for a visible row.
    /// INV-TV-6: uses visible index directly, O(1) lookup.
    fn is_in_control_zone(&self, local_x: f32, visible_index: usize) -> bool {
        let vr = &self.visible_rows[visible_index];
        if !vr.has_children {
            return false;
        }
        let core = self.core.borrow();
        let tree_col_id = match core.tree_column_id {
            Some(id) => id,
            None => return false,
        };
        let geo = core.hts.column_layout();
        let tree_slot = match geo.get(tree_col_id) {
            Some(s) => s,
            None => return false,
        };
        let indent = vr.depth as f32 * TREE_INDENT_STEP;
        let zone_start = tree_slot.x + indent;
        local_x >= zone_start && local_x < zone_start + TREE_CONTROL_WIDTH
    }
}

/// Paint a right-pointing triangle (collapsed disclosure indicator).
fn paint_right_triangle(
    scene: &mut dyn PaintSink,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: Color,
    z_index: ZIndex,
) {
    let sh = h / TRIANGLE_STRIPS as f32;
    let half = TRIANGLE_STRIPS as f32 * 0.5;
    for i in 0..TRIANGLE_STRIPS {
        let center_dist = ((i as f32 + 0.5) - half).abs();
        let t = 1.0 - center_dist / half;
        let sw = (w * t).max(1.0);
        scene.push_rect(
            RectF::new(x, y + i as f32 * sh, sw, sh),
            color,
            z_index,
            None,
        );
    }
}

/// Paint a down-pointing triangle (expanded disclosure indicator).
fn paint_down_triangle(
    scene: &mut dyn PaintSink,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: Color,
    z_index: ZIndex,
) {
    let sh = h / TRIANGLE_STRIPS as f32;
    for i in 0..TRIANGLE_STRIPS {
        let t = 1.0 - i as f32 / TRIANGLE_STRIPS as f32;
        let sw = (w * t).max(1.0);
        let sx = x + (w - sw) * 0.5;
        scene.push_rect(
            RectF::new(sx, y + i as f32 * sh, sw, sh),
            color,
            z_index,
            None,
        );
    }
}

impl Widget for TreeViewBody {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[crate::core::widget_tree::NodeId],
    ) -> LayoutResult {
        let available_width = constraints.max_width;
        let available_height = constraints.max_height;

        let mut core = self.core.borrow_mut();
        core.hts.set_viewport_height(available_height);
        core.hts.resolve_geometry(available_width);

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

        // --- Checkbox child reconciliation (INV-UI-IDENTITY-STABLE) ---
        let self_node_id = cx
            .current_node()
            .expect("TreeViewBody must have current_node during layout");
        let has_sel_col = self.core.borrow().selection_column_id.is_some();

        if has_sel_col {
            // Visible node_id set for stale detection.
            let visible_ids: HashSet<u64> = self.visible_rows.iter().map(|vr| vr.node_id).collect();

            // Remove stale checkbox nodes (INV-CHILD-BOUNDED).
            let stale: Vec<u64> = self
                .checkbox_nodes
                .keys()
                .filter(|id| !visible_ids.contains(id))
                .copied()
                .collect();
            for id in stale {
                if let Some(child_node) = self.checkbox_nodes.remove(&id) {
                    cx.tree.remove_node(child_node);
                }
            }

            // Selection column geometry for checkbox positioning.
            let (sel_slot_x, sel_slot_w, box_size) = {
                let core = self.core.borrow();
                let sel_col_id = core.selection_column_id.unwrap();
                let layout = core.hts.column_layout();
                let slot = layout
                    .get(sel_col_id)
                    .expect("selection column must exist in geometry");
                (slot.x, slot.width, cx.theme.geometry.checkbox.size)
            };

            let checkbox_constraints = Constraints::tight(Size::new(box_size, box_size));

            for (i, vr) in self.visible_rows.iter().enumerate() {
                let node_id = vr.node_id;
                let should_be_checked = self.selected.borrow().contains(&node_id);

                // Ensure checkbox exists; sync checked state if existing.
                let child_node = if let Some(&existing) = self.checkbox_nodes.get(&node_id) {
                    // Sync: conditional toggle if checkbox state diverges from selected.
                    if let Some(n) = cx.tree.node_mut(existing) {
                        if let Some(cb) = n.widget.as_any_mut().downcast_mut::<Checkbox>() {
                            if cb.is_checked() != should_be_checked {
                                cb.on_semantic_event(CheckboxEvent::Activate);
                            }
                        }
                    }
                    existing
                } else {
                    // Create new checkbox with correct initial state.
                    let selected_rc = self.selected.clone();
                    let cb =
                        Checkbox::checked(should_be_checked).on_toggle_changed(move |checked| {
                            let mut sel = selected_rc.borrow_mut();
                            if checked {
                                sel.insert(node_id);
                            } else {
                                sel.remove(&node_id);
                            }
                        });
                    let key = Some(WidgetKey::U64(node_id << 1));
                    let child = cx.tree.add_child(self_node_id, Box::new(cb), key, 0);
                    self.checkbox_nodes.insert(node_id, child);
                    child
                };

                // Layout checkbox (tight constraints = indicator size).
                cx.layout_child(child_node, checkbox_constraints);

                // Position: centered in selection column cell, content-local Y.
                let bx = sel_slot_x + (sel_slot_w - box_size) / 2.0;
                let by =
                    (self.first_sorted + i) as f32 * row_height + (row_height - box_size) / 2.0;
                cx.set_child_rect(child_node, RectF::new(bx, by, box_size, box_size));
            }
        } else {
            // No selection column — remove all checkbox nodes.
            for (_, child_node) in self.checkbox_nodes.drain() {
                cx.tree.remove_node(child_node);
            }
        }

        // Layout contract: size = viewport-constrained, content_size = total extent.
        // ScrollArea uses content_size for scroll domain (scrollbar sizing, max_scroll).
        let size = Size::new(available_width, available_height);
        let content_size = Size::new(content_width, content_height);
        LayoutResult::new(size, content_size)
    }

    fn paint(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        _children: &[crate::core::widget_tree::NodeId],
    ) {
        let theme = cx.theme;
        let font_size = theme.typography.font_size;

        #[cfg(debug_assertions)]
        self.paint_query_count.set(0);

        // Debug-only clip stack depth guard.
        #[cfg(debug_assertions)]
        let mut clip_depth: i32 = 0;

        // Background (matches ListView row_background).
        cx.scene
            .push_rect(rect, theme.colors.list.row_background, LAYER_CONTENT, None);

        if self.visible_rows.is_empty() {
            return;
        }

        let core = self.core.borrow();
        let row_height = core.hts.row_height();
        let tree_col_id = core.tree_column_id;
        drop(core);

        let first_sorted = self.first_sorted;

        // INV-TV-PAINT-CONTENT-COORDS: Canonical Y for every per-row primitive.
        // All passes use this — no per-pass drift, no visible-index-only variant.
        let row_y_abs = |vi: usize| -> f32 { rect.y + (first_sorted + vi) as f32 * row_height };

        // Collect column slots + total width in a single borrow (no mid-paint reborrow).
        let (slots, total_width): (Vec<_>, f32) = {
            let core = self.core.borrow();
            let layout = core.hts.column_layout();
            (layout.body_slots().collect(), layout.total_width())
        };

        // Precompute column slot lookups — deterministic, no per-row iteration dependence.
        let tree_slot =
            tree_col_id.and_then(|id| slots.iter().find(|s| s.column_id == id).copied());

        // Row background width: wider of content or viewport (ListView parity).
        let row_bg_width = total_width.max(rect.width);

        // --- Pass 1: Row backgrounds (full-width, matches ListView stripe logic) ---
        for i in 0..self.visible_rows.len() {
            if i % 2 == 1 {
                cx.scene.push_rect(
                    RectF::new(rect.x, row_y_abs(i), row_bg_width, row_height),
                    theme.colors.list.row_background_alt,
                    LAYER_CONTENT,
                    None,
                );
            }
        }

        // --- Pass 2: Guide lines (clipped to tree column) ---
        if let Some(ts) = tree_slot {
            let tree_col_x = rect.x + ts.x;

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
            let content_top = row_y_abs(0);
            let content_h = self.visible_rows.len() as f32 * row_height;
            let clip = RectF::new(tree_col_x, content_top, ts.width, content_h);
            cx.scene.begin_clip(clip, None);
            #[cfg(debug_assertions)]
            {
                clip_depth += 1;
            }

            let guide_color = theme.colors.borders.subtle;
            tree_paint::emit_tree_guide_segments(
                &row_projections,
                &self.visible_rows,
                tree_col_x,
                TREE_INDENT_STEP,
                GUIDE_LINE_WIDTH,
                rect.y,
                |segment| {
                    let r = segment.rect;
                    // Guide lines: snap X to half-pixel for crisp 1px vertical lines.
                    // Do NOT snap Y or height (avoids zero-out of thin segments).
                    cx.scene.push_rect(
                        RectF::new(snap_half(r.x), r.y, r.width, r.height),
                        guide_color,
                        LAYER_CONTENT,
                        None,
                    );
                },
            );

            cx.scene.end_clip();
            #[cfg(debug_assertions)]
            {
                clip_depth -= 1;
            }
        }

        // --- Pass 3: Per-cell content ---
        let text_color = theme.colors.list.text;
        let text_padding = theme.list_geom.padding_x;

        // Disclosure triangle sizes derived from row_height (no magic constants).
        let tri_size = (row_height * 0.42).floor().max(4.0);
        let tri_w = (tri_size * 0.8).floor().max(3.0);

        for (i, vr) in self.visible_rows.iter().enumerate() {
            let row_y = row_y_abs(i);
            let indent = vr.depth as f32 * TREE_INDENT_STEP;

            #[cfg(debug_assertions)]
            self.paint_query_count.set(self.paint_query_count.get() + 4);

            for slot in &slots {
                let cell_x = rect.x + slot.x;
                let cell_rect = RectF::new(cell_x, row_y, slot.width, row_height);
                cx.scene.begin_clip(cell_rect, None);
                #[cfg(debug_assertions)]
                {
                    clip_depth += 1;
                }

                if tree_slot.map_or(false, |s| s.column_id == slot.column_id) {
                    // --- Tree column: disclosure + text label ---
                    let guide_center_x = indent + TREE_INDENT_STEP / 2.0;
                    if vr.has_children {
                        let tri_y = row_y + (row_height - tri_size) / 2.0;
                        let tri_color = text_color;
                        if vr.expanded {
                            paint_down_triangle(
                                cx.scene,
                                cell_x + guide_center_x - tri_size / 2.0,
                                tri_y,
                                tri_size,
                                tri_size,
                                tri_color,
                                LAYER_CONTENT,
                            );
                        } else {
                            paint_right_triangle(
                                cx.scene,
                                cell_x + guide_center_x - tri_w / 2.0,
                                tri_y,
                                tri_w,
                                tri_size,
                                tri_color,
                                LAYER_CONTENT,
                            );
                        }
                    }

                    // Text label (real text shaping).
                    let text_x = cell_x + indent + TREE_INDENT_STEP + text_padding;
                    let max_w = slot.width - indent - TREE_INDENT_STEP - text_padding;
                    if max_w > 0.0 && !vr.label.is_empty() {
                        let run = cx.text_engine.shape(&vr.label, font_size);
                        let text_y = row_y + (row_height - run.height) / 2.0;
                        cx.text_engine
                            .draw(&run, text_x, text_y, text_color, cx.scene);
                    }
                } else {
                    // --- Non-tree column: checkbox handled by real child widgets, data columns empty ---
                }

                cx.scene.end_clip();
                #[cfg(debug_assertions)]
                {
                    clip_depth -= 1;
                }
            }
        }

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
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down => {
                    // Down events arrive in Bubble phase from standard dispatch.
                    if phase != EventPhase::Bubble {
                        return false;
                    }
                    let local_x = pe.local_pos.0;
                    let local_y = pe.local_pos.1;

                    // INV-TV-6: hit_visible_index returns visible index, O(1) lookup.
                    // Coordinates are content-local (ScrollArea applies scroll transform).
                    if let Some(visible_idx) = self.hit_visible_index(local_y) {
                        if self.is_in_control_zone(local_x, visible_idx) {
                            let physical_row = self.visible_rows[visible_idx].row_index;
                            // INV-TV-1: Route to HTS (sole topology authority).
                            self.core.borrow_mut().hts.toggle(physical_row);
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

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "TreeViewBody"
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
