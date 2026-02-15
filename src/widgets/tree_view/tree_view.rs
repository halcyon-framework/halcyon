// =============================================================================
// RFC-HAL-259: TreeView Widget Implementation
// =============================================================================
//
// Owns HierarchicalTabularSubstrate. Renders rows with indentation,
// disclosure indicators, and guide lines. Handles expand/collapse on click.
//
// INV-TREE-1: Single Topology Authority — HTS is sole tree state owner.
// INV-TREE-5: Tree input events route to HTS via toggle().
// =============================================================================

use std::any::Any;

use crate::core::event::{Event, EventPhase, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT};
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

/// Default row height.
const DEFAULT_ROW_HEIGHT: f32 = 24.0;

/// Adapter bridging HTS VisibleRow data to the TreeRenderData trait
/// required by tree_paint helpers and body hit-test functions.
struct VisibleRowTreeData<'a> {
    rows: &'a [VisibleRow],
}

impl<'a> TreeRenderData for VisibleRowTreeData<'a> {
    fn depth(&self, row_index: usize) -> u32 {
        self.rows
            .iter()
            .find(|r| r.row_index == row_index)
            .map_or(0, |r| r.depth)
    }

    fn has_children(&self, row_index: usize) -> bool {
        self.rows
            .iter()
            .find(|r| r.row_index == row_index)
            .map_or(false, |r| r.has_children)
    }

    fn guide_mask(&self, row_index: usize) -> u64 {
        self.rows
            .iter()
            .find(|r| r.row_index == row_index)
            .map_or(0, |r| r.guide_mask)
    }

    fn stem_down(&self, row_index: usize) -> bool {
        self.rows
            .iter()
            .find(|r| r.row_index == row_index)
            .map_or(false, |r| r.stem_down)
    }
}

/// TreeView — hierarchical widget driven by RFC-HAL-259 engines.
///
/// Owns a HierarchicalTabularSubstrate and renders tree rows with:
/// - Indentation based on depth
/// - Disclosure indicator (triangle) for expandable nodes
/// - Guide lines connecting parent/child nodes
/// - Expand/collapse on click
pub struct TreeView {
    id: WidgetInternalId,
    hts: HierarchicalTabularSubstrate,
    /// Cached visible rows from last layout.
    visible_rows: Vec<VisibleRow>,
    /// Scroll offset (vertical).
    scroll_y: f32,
    /// Viewport size from last layout.
    viewport_size: Size,
    /// First column ID (for guide line positioning).
    first_column_id: Option<ColumnId>,
}

impl TreeView {
    /// Create a new TreeView.
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            hts: HierarchicalTabularSubstrate::new(),
            visible_rows: Vec::new(),
            scroll_y: 0.0,
            viewport_size: Size::zero(),
            first_column_id: None,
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
    fn content_height(&self) -> f32 {
        self.visible_rows.len() as f32 * DEFAULT_ROW_HEIGHT
    }

    /// Hit-test: find which row a y-coordinate hits.
    fn hit_row(&self, local_y: f32) -> Option<usize> {
        let content_y = local_y + self.scroll_y;
        let row_idx_in_visible = (content_y / DEFAULT_ROW_HEIGHT) as usize;
        self.visible_rows
            .get(row_idx_in_visible)
            .map(|r| r.row_index)
    }

    /// Hit-test: check if x is in the tree control zone for a given row.
    fn is_in_control_zone(&self, local_x: f32, row_index: usize) -> bool {
        if let Some(row) = self.visible_rows.iter().find(|r| r.row_index == row_index) {
            if !row.has_children {
                return false;
            }
            let indent = row.depth as f32 * TREE_INDENT_STEP;
            local_x >= indent && local_x < indent + TREE_CONTROL_WIDTH
        } else {
            false
        }
    }
}

impl Default for TreeView {
    fn default() -> Self {
        Self::new()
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

        self.viewport_size = Size::new(available_width, available_height);
        self.hts.set_viewport_height(available_height);
        self.hts.scroll_to(self.scroll_y);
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

        // Background
        scene.push_rect(rect, theme.colors.surfaces.content, LAYER_CONTENT, None);

        if self.visible_rows.is_empty() {
            return;
        }

        let first_col_x = rect.x;
        let row_height = DEFAULT_ROW_HEIGHT;

        // Paint guide lines using tree_paint helper.
        // Build RowProjection-compatible data for the emit function.
        let row_projections: Vec<crate::widgets::tabular_view::row::RowProjection> = self
            .visible_rows
            .iter()
            .enumerate()
            .map(|(i, vr)| crate::widgets::tabular_view::row::RowProjection {
                row_id: crate::widgets::tabular_view::row::RowId::from_raw(vr.row_index as u64),
                row_index: vr.row_index,
                y_offset: i as f32 * row_height,
                height: row_height,
            })
            .collect();

        let tree_data = VisibleRowTreeData {
            rows: &self.visible_rows,
        };

        // Guide line color.
        let guide_color = Color::from_srgb(0.5, 0.5, 0.5, 0.4);

        tree_paint::emit_tree_guide_segments(
            &row_projections,
            &tree_data,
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

            // Alternating row background.
            if vr.row_index % 2 == 0 {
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
                    // Down-pointing triangle (expanded): small filled rect as placeholder.
                    scene.push_rect(
                        RectF::new(tri_x, tri_y + 2.0, 10.0, 6.0),
                        tri_color,
                        LAYER_CONTENT,
                        None,
                    );
                } else {
                    // Right-pointing triangle (collapsed): small filled rect as placeholder.
                    scene.push_rect(
                        RectF::new(tri_x + 2.0, tri_y, 6.0, 10.0),
                        tri_color,
                        LAYER_CONTENT,
                        None,
                    );
                }
            }

            // Row label: "Row {row_index} (d={depth})"
            // Paint as a colored rect representing the text area.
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
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Bubble {
            return false;
        }

        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down => {
                    let local_x = pe.local_pos.0;
                    let local_y = pe.local_pos.1;

                    if let Some(row_index) = self.hit_row(local_y) {
                        if self.is_in_control_zone(local_x, row_index) {
                            // INV-TREE-5: Route to HTS.
                            self.hts.toggle(row_index);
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
                    let new_scroll = (self.scroll_y - delta_y * 3.0).max(0.0);
                    let max_scroll = (self.content_height() - self.viewport_size.height).max(0.0);
                    self.scroll_y = new_scroll.min(max_scroll);
                    self.hts.scroll_to(self.scroll_y);
                    cx.invalidate_layout();
                    true
                }
                _ => false,
            },
            _ => false,
        }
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
