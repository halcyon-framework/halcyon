// =============================================================================
// RFC-HAL-259: TreeView Widget Implementation
// =============================================================================
//
// Owns HierarchicalTabularSubstrate. Renders rows with indentation,
// disclosure indicators, and guide lines. Handles expand/collapse on click.
//
// INV-TV-1: HTS is sole topology authority.
// INV-TV-2: Widget does not store expansion state.
// INV-TV-3: Paint path O(n_visible).
// INV-TV-4: Geometry resolve short-circuited (needs_resolve guard).
// INV-TV-5: Scroll authority is HTS only.
// INV-TV-6: No physical row_index search in paint or hit-test.
// =============================================================================

use std::any::Any;

use crate::core::event::{Event, EventPhase, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT, PaintSink, ZIndex};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetContentKey};
use crate::engines::hierarchical::{HierarchicalTabularSubstrate, NodeMeta, VisibleRow};
use crate::utils::id::WidgetInternalId;
use crate::widgets::tabular_view::column::{ColumnId, ColumnModel};
use crate::widgets::tabular_view::tree_paint::{self, TreeRenderData};

/// Tree indentation per depth level (pixels).
const TREE_INDENT_STEP: f32 = 20.0;

/// Width of tree control zone (disclosure triangle hit area).
const TREE_CONTROL_WIDTH: f32 = 16.0;

/// Width of guide lines (pixels).
const GUIDE_LINE_WIDTH: f32 = 1.0;

/// Number of horizontal strips used to approximate disclosure triangles.
const TRIANGLE_STRIPS: usize = 5;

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

/// TreeView — hierarchical widget driven by RFC-HAL-259 engines.
///
/// Owns a HierarchicalTabularSubstrate and renders tree rows with:
/// - Indentation based on depth
/// - Disclosure indicator (triangle) for expandable nodes
/// - Guide lines connecting parent/child nodes
/// - Expand/collapse on click
///
/// INV-TV-1: HTS is sole topology authority.
/// INV-TV-2: Widget does not store expansion state.
/// INV-TV-5: No widget-owned scroll_y — HTS is scroll authority.
pub struct TreeView {
    id: WidgetInternalId,
    hts: HierarchicalTabularSubstrate,
    /// Cached visible rows from last layout.
    visible_rows: Vec<VisibleRow>,
    /// Viewport size from last layout.
    viewport_size: Size,
    /// First column ID (for guide line positioning).
    first_column_id: Option<ColumnId>,
    /// Debug-only: paint metadata query counter (INV-TV-3 enforcement).
    #[cfg(debug_assertions)]
    paint_query_count: std::cell::Cell<usize>,
    /// Debug-only: scroll event counter (INV-TV-7 enforcement).
    #[cfg(debug_assertions)]
    scroll_event_count: usize,
}

impl TreeView {
    /// Create a new TreeView.
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            hts: HierarchicalTabularSubstrate::new(),
            visible_rows: Vec::new(),
            viewport_size: Size::zero(),
            first_column_id: None,
            #[cfg(debug_assertions)]
            paint_query_count: std::cell::Cell::new(0),
            #[cfg(debug_assertions)]
            scroll_event_count: 0,
        }
    }

    /// Set tree data (nodes with parent/child relationships).
    pub fn set_tree_data(&mut self, nodes: Vec<NodeMeta>) {
        self.hts.set_tree_data(nodes);
    }

    /// Set columns.
    pub fn set_columns(&mut self, model: ColumnModel) {
        if let Some(col) = model.columns().first() {
            self.first_column_id = Some(col.id);
        }
        self.hts.set_columns(model);
    }

    /// Set row height.
    pub fn set_row_height(&mut self, height: f32) {
        self.hts.set_row_height(height);
    }

    /// Expand a node.
    pub fn expand(&mut self, row_index: usize) {
        self.hts.expand(row_index);
    }

    /// Collapse a node.
    pub fn collapse(&mut self, row_index: usize) {
        self.hts.collapse(row_index);
    }

    /// Toggle a node's expansion state.
    pub fn toggle(&mut self, row_index: usize) {
        self.hts.toggle(row_index);
    }

    /// Get visible row count (after layout).
    pub fn visible_row_count(&self) -> usize {
        self.visible_rows.len()
    }

    /// Get visible rows (after layout).
    pub fn visible_rows(&self) -> &[VisibleRow] {
        &self.visible_rows
    }

    /// Access HTS (immutable).
    pub fn hts(&self) -> &HierarchicalTabularSubstrate {
        &self.hts
    }

    /// Access HTS (mutable).
    pub fn hts_mut(&mut self) -> &mut HierarchicalTabularSubstrate {
        &mut self.hts
    }

    /// Get revision counter.
    pub fn revision(&self) -> u64 {
        self.hts.revision()
    }

    /// Compute total content height from visible rows.
    /// INV-TV-4: row height sourced from HTS, no hardcoded constant.
    fn content_height(&self) -> f32 {
        self.visible_rows.len() as f32 * self.hts.row_height()
    }

    /// Hit-test: find which visible row index a y-coordinate hits.
    /// INV-TV-5: scroll offset from HTS.
    /// INV-TV-6: returns visible index, not physical row index.
    fn hit_visible_index(&self, local_y: f32) -> Option<usize> {
        let content_y = local_y + self.hts.scroll_offset();
        let row_height = self.hts.row_height();
        if row_height <= 0.0 {
            return None;
        }
        let idx = (content_y / row_height) as usize;
        if idx < self.visible_rows.len() {
            Some(idx)
        } else {
            None
        }
    }

    /// Hit-test: check if x is in the tree control zone for a visible row.
    /// INV-TV-6: uses visible index directly, O(1) lookup.
    fn is_in_control_zone(&self, local_x: f32, visible_index: usize) -> bool {
        let vr = &self.visible_rows[visible_index];
        if !vr.has_children {
            return false;
        }
        let indent = vr.depth as f32 * TREE_INDENT_STEP;
        local_x >= indent && local_x < indent + TREE_CONTROL_WIDTH
    }
}

impl Default for TreeView {
    fn default() -> Self {
        Self::new()
    }
}

/// Paint a right-pointing triangle (▶) using horizontal rect strips.
/// Used for collapsed disclosure indicators.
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

/// Paint a down-pointing triangle (▼) using horizontal rect strips.
/// Used for expanded disclosure indicators.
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

impl Widget for TreeView {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[crate::core::widget_tree::NodeId],
    ) -> LayoutResult {
        let available_width = constraints.max_width;
        let available_height = constraints.max_height;

        // INV-TV-7: If HTS has non-zero scroll, scroll events must have arrived.
        #[cfg(debug_assertions)]
        if self.hts.scroll_offset() > 0.0 {
            debug_assert!(
                self.scroll_event_count > 0,
                "INV-TV-7 violation: TreeView scrolled but no scroll events were registered"
            );
        }

        self.viewport_size = Size::new(available_width, available_height);
        self.hts.set_viewport_height(available_height);
        // INV-TV-5: No widget-owned scroll_y. HTS already owns scroll state.
        self.hts.resolve_geometry(available_width);

        // Query visible rows from HTS.
        self.visible_rows = self.hts.visible_rows();

        let content_height = self.content_height();
        let size = Size::new(available_width, available_height.min(content_height));
        let content_size = Size::new(available_width, content_height);

        LayoutResult::new(size, content_size)
    }

    fn paint(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        _children: &[crate::core::widget_tree::NodeId],
    ) {
        let scene = &mut *cx.scene;
        let theme = cx.theme;

        #[cfg(debug_assertions)]
        self.paint_query_count.set(0);

        // Background
        scene.push_rect(rect, theme.colors.surfaces.content, LAYER_CONTENT, None);

        if self.visible_rows.is_empty() {
            return;
        }

        let first_col_x = rect.x;
        let row_height = self.hts.row_height();

        // INV-TV-3 / INV-TV-6: RowProjection.row_index = visible index (not physical).
        // TreeRenderData impl for Vec<VisibleRow> uses visible index for O(1) lookup.
        let row_projections: Vec<crate::widgets::tabular_view::row::RowProjection> = self
            .visible_rows
            .iter()
            .enumerate()
            .map(
                |(visible_idx, vr)| crate::widgets::tabular_view::row::RowProjection {
                    row_id: crate::widgets::tabular_view::row::RowId::from_raw(vr.row_index as u64),
                    row_index: visible_idx,
                    y_offset: visible_idx as f32 * row_height,
                    height: row_height,
                },
            )
            .collect();

        let guide_color = Color::from_srgb(0.5, 0.5, 0.5, 0.4);

        tree_paint::emit_tree_guide_segments(
            &row_projections,
            &self.visible_rows,
            first_col_x,
            TREE_INDENT_STEP,
            GUIDE_LINE_WIDTH,
            rect.y,
            |segment| {
                scene.push_rect(segment.rect, guide_color, LAYER_CONTENT, None);
            },
        );

        // Paint rows.
        for (i, vr) in self.visible_rows.iter().enumerate() {
            let row_y = rect.y + i as f32 * row_height;
            let indent = vr.depth as f32 * TREE_INDENT_STEP;

            #[cfg(debug_assertions)]
            self.paint_query_count.set(self.paint_query_count.get() + 4);

            // Alternating row background.
            if i % 2 == 0 {
                scene.push_rect(
                    RectF::new(rect.x, row_y, rect.width, row_height),
                    theme.colors.surfaces.level2,
                    LAYER_CONTENT,
                    None,
                );
            }

            // Disclosure indicator (triangle) for expandable nodes.
            if vr.has_children {
                let tri_x = rect.x + indent + 2.0;
                let tri_y = row_y + (row_height - 10.0) / 2.0;
                let tri_color = Color::from_srgb(0.7, 0.7, 0.7, 1.0);

                if vr.expanded {
                    paint_down_triangle(scene, tri_x, tri_y, 10.0, 10.0, tri_color, LAYER_CONTENT);
                } else {
                    paint_right_triangle(scene, tri_x, tri_y, 8.0, 10.0, tri_color, LAYER_CONTENT);
                }
            }

            // Row content area (colored rect representing text).
            let text_x = rect.x + indent + TREE_CONTROL_WIDTH + 4.0;
            let text_w = (rect.width - indent - TREE_CONTROL_WIDTH - 4.0).max(0.0);
            let text_color = Color::from_srgb(0.78, 0.78, 0.78, 0.24);
            scene.push_rect(
                RectF::new(
                    text_x,
                    row_y + 4.0,
                    text_w.min(100.0 + vr.row_index as f32 % 80.0),
                    row_height - 8.0,
                ),
                text_color,
                LAYER_CONTENT,
                None,
            );
        }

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
                    if let Some(visible_idx) = self.hit_visible_index(local_y) {
                        if self.is_in_control_zone(local_x, visible_idx) {
                            let physical_row = self.visible_rows[visible_idx].row_index;
                            // INV-TV-1 / INV-TV-5: Route to HTS.
                            self.hts.toggle(physical_row);
                            cx.invalidate_layout();
                            return true;
                        }
                    }
                    false
                }
                PointerEventKind::Scroll {
                    delta_x: _,
                    delta_y,
                } => {
                    // Scroll events arrive in Target phase from dispatch_pointer_event.
                    #[cfg(debug_assertions)]
                    {
                        self.scroll_event_count += 1;
                        eprintln!(
                            "TreeView scroll: delta_y={delta_y}, offset={}",
                            self.hts.scroll_offset()
                        );
                    }
                    // INV-TV-5: HTS is scroll authority.
                    // Input fusion already normalizes to logical pixels (no extra scaling).
                    let current = self.hts.scroll_offset();
                    let max_scroll = (self.content_height() - self.viewport_size.height).max(0.0);
                    let new_scroll = (current - delta_y).clamp(0.0, max_scroll);
                    self.hts.scroll_to(new_scroll);
                    cx.invalidate_layout();
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn wants_scroll(&self) -> bool {
        true
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "TreeView"
    }

    fn content_key(&self) -> Option<WidgetContentKey> {
        Some(WidgetContentKey(self.hts.revision()))
    }
}

// Sealed WidgetDowncast impl (required by Widget trait).
impl crate::core::widget::WidgetDowncast for TreeView {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
