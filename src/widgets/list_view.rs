// RFC-HAL-118B: ListView — Columnar List Contract
//
// ListView is a columnar, table-like view built strictly on top of List.
// It introduces columns and headers only. It does NOT introduce hierarchy,
// collapse/expand, or new interaction semantics.
//
// Core Principle:
//   ListView = List + column layout
//   Nothing more. Nothing less.
//
// Structural Invariant:
//   ListView
//    ├── HeaderBand (optional, visual-only)
//    ├── List       (authoritative, interactive)
//    └── FooterBand (optional, visual-only)
//
// Non-Goals:
//   - Hierarchy or parent/child relationships
//   - Expand/collapse
//   - Column resizing
//   - Sorting or grouping
//   - Data models or adapters
//   - Policy decisions
//
// Selection, focus, scroll, and virtualization are owned entirely by List.
// ListView is a presentation/layout specialization only.

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::scene::Color;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use std::any::Any;

/// Unique identifier for a column.
///
/// RFC-HAL-118B Section 7.2: Column `id` is stable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColumnId(pub u64);

impl ColumnId {
    pub fn new(id: u64) -> Self {
        Self(id)
    }
}

/// Cell renderer function type.
///
/// RFC-HAL-118B Section 7.1: Column renderer is pure (no state mutation).
/// Takes (row_index, column_id, cell_rect, paint_context) and paints the cell.
pub type CellRenderer = Box<dyn Fn(usize, ColumnId, RectF, &mut PaintContext)>;

/// Header renderer function type.
///
/// Takes (column_id, cell_rect, paint_context) and paints the header cell.
pub type HeaderRenderer = Box<dyn Fn(ColumnId, RectF, &mut PaintContext)>;

/// Footer renderer function type.
///
/// Takes (column_id, cell_rect, paint_context) and paints the footer cell.
pub type FooterRenderer = Box<dyn Fn(ColumnId, RectF, &mut PaintContext)>;

/// Column definition for ListView.
///
/// RFC-HAL-118B Section 7: Column Model
///
/// INV-COL-1: Column `id` is stable.
/// INV-COL-2: Column `width` is fixed (no resize).
/// INV-COL-3: Column order is fixed.
/// INV-COL-4: Column renderer is pure (no state mutation).
pub struct ListViewColumn {
    /// Stable column identifier.
    pub id: ColumnId,
    /// Fixed column width.
    pub width: f32,
    /// Cell renderer for body rows.
    pub cell_renderer: CellRenderer,
    /// Optional header renderer.
    pub header_renderer: Option<HeaderRenderer>,
    /// Optional footer renderer.
    pub footer_renderer: Option<FooterRenderer>,
}

impl ListViewColumn {
    /// Create a new column with the given id, width, and cell renderer.
    pub fn new(id: ColumnId, width: f32, cell_renderer: CellRenderer) -> Self {
        Self {
            id,
            width,
            cell_renderer,
            header_renderer: None,
            footer_renderer: None,
        }
    }

    /// Set the header renderer for this column.
    pub fn with_header_renderer(mut self, renderer: HeaderRenderer) -> Self {
        self.header_renderer = Some(renderer);
        self
    }

    /// Set the footer renderer for this column.
    pub fn with_footer_renderer(mut self, renderer: FooterRenderer) -> Self {
        self.footer_renderer = Some(renderer);
        self
    }
}

/// ListView — Columnar projection over List.
///
/// RFC-HAL-118B: ListView is a distinct widget that internally owns exactly
/// one List instance. List identity and lifecycle remain authoritative.
///
/// Structural Invariant:
/// ```text
/// ListView
///  ├── HeaderBand (optional, visual-only)
///  ├── List       (authoritative, interactive)
///  └── FooterBand (optional, visual-only)
/// ```
///
/// INV-LISTVIEW-SEL-1: Selection state is owned by List.
/// INV-LISTVIEW-SCROLL-1: Scroll input flows through internal BodyViewport (ScrollArea).
/// INV-LISTVIEW-FOCUS-1: Focus state is owned by List.
/// INV-LISTVIEW-VIRT-1: Virtualization is fully owned by List.
/// INV-VIEWPORT-1: HeaderBand and FooterBand are outside the scrollable viewport.
///                 ListView MUST NOT be wrapped by an external ScrollArea.
///                 ListView's child MUST be a ScrollArea containing the List.
///
/// RFC-HAL-118B Section 5.4 Structural Invariant:
/// ```text
/// ListView
///  ├── HeaderBand (fixed, visual-only, painted by ListView)
///  ├── BodyViewport (ScrollArea child, scrollable) → List
///  └── FooterBand (fixed, visual-only, painted by ListView)
/// ```
///
/// INV-SCROLL-AUTH-1: A subtree must not contain more than one widget applying
/// scroll translation. ListView does NOT apply scroll - that is ScrollArea's job.
pub struct ListView {
    id: WidgetInternalId,
    /// Immutable column definitions.
    columns: Vec<ListViewColumn>,
    /// Header height (0.0 = no header).
    header_height: f32,
    /// Footer height (0.0 = no footer).
    footer_height: f32,
    /// Cached ScrollArea child node ID (set during layout).
    /// The ScrollArea should contain the List as its child.
    scroll_area_node_id: Option<NodeId>,
}

/// Colors for ListView rendering.
const HEADER_BACKGROUND: Color = Color::new(0.18, 0.18, 0.18, 1.0);
const FOOTER_BACKGROUND: Color = Color::new(0.15, 0.15, 0.15, 1.0);
const HEADER_BORDER: Color = Color::new(0.25, 0.25, 0.25, 1.0);
const FOOTER_BORDER: Color = Color::new(0.25, 0.25, 0.25, 1.0);

impl ListView {
    /// Create a new ListView with the given columns.
    ///
    /// The List child must be added to the tree separately. ListView will
    /// recognize the first child as the authoritative List.
    ///
    /// RFC-HAL-118B Section 16: No mutation APIs for columns in v1.
    pub fn new(columns: Vec<ListViewColumn>) -> Self {
        // RFC-HAL-118B Section 18: Fail fast if column widths sum to NaN or negative.
        #[cfg(debug_assertions)]
        {
            let total_width: f32 = columns.iter().map(|c| c.width).sum();
            debug_assert!(
                total_width.is_finite() && total_width >= 0.0,
                "RFC-HAL-118B VIOLATION: Column widths sum to {} (must be finite and non-negative)",
                total_width
            );

            // RFC-HAL-118B Section 18: Fail fast if duplicate column IDs.
            let mut ids = std::collections::HashSet::new();
            for col in &columns {
                debug_assert!(
                    ids.insert(col.id),
                    "RFC-HAL-118B VIOLATION: Duplicate column ID {:?}",
                    col.id
                );
            }
        }

        Self {
            id: WidgetInternalId::new(),
            columns,
            header_height: 0.0,
            footer_height: 0.0,
            scroll_area_node_id: None,
        }
    }

    /// Set the header height. Set to 0.0 to disable header.
    ///
    /// RFC-HAL-118B Section 8.1: Header height is fixed.
    pub fn set_header_height(&mut self, height: f32) {
        self.header_height = height;
    }

    /// Get the header height.
    pub fn header_height(&self) -> f32 {
        self.header_height
    }

    /// Set the footer height. Set to 0.0 to disable footer.
    ///
    /// RFC-HAL-118B Section 9.1: FooterBand is fixed-position.
    pub fn set_footer_height(&mut self, height: f32) {
        self.footer_height = height;
    }

    /// Get the footer height.
    pub fn footer_height(&self) -> f32 {
        self.footer_height
    }

    /// Get the columns.
    pub fn columns(&self) -> &[ListViewColumn] {
        &self.columns
    }

    /// Compute the X offset for a column by index.
    fn column_x_offset(&self, column_index: usize) -> f32 {
        self.columns
            .iter()
            .take(column_index)
            .map(|c| c.width)
            .sum()
    }

    /// Paint the header band.
    ///
    /// RFC-HAL-118B Section 11: Rendering order:
    /// 1. Header background
    /// 2. Header cells (per column)
    fn paint_header(&self, cx: &mut PaintContext, rect: RectF) {
        if self.header_height <= 0.0 {
            return;
        }

        let header_rect = RectF::new(rect.x, rect.y, rect.width, self.header_height);

        // 1. Header background
        cx.scene.push_rect(header_rect, HEADER_BACKGROUND, 0);

        // 2. Header cells (per column)
        let mut x = rect.x;
        for col in &self.columns {
            let cell_rect = RectF::new(x, rect.y, col.width, self.header_height);
            if let Some(renderer) = &col.header_renderer {
                renderer(col.id, cell_rect, cx);
            }
            x += col.width;
        }

        // Header bottom border
        let border_rect = RectF::new(rect.x, rect.y + self.header_height - 1.0, rect.width, 1.0);
        cx.scene.push_rect(border_rect, HEADER_BORDER, 1);
    }

    /// Paint the footer band.
    ///
    /// RFC-HAL-118B Section 11: Rendering order:
    /// 6. Footer background
    /// 7. Footer cells (per column)
    ///
    /// RFC-HAL-118B Section 9.1:
    /// - FooterBand is fixed-position
    /// - FooterBand does not scroll
    /// - FooterBand is purely visual
    /// - FooterBand aligns column geometry exactly with header and body
    fn paint_footer(&self, cx: &mut PaintContext, rect: RectF, footer_y: f32) {
        if self.footer_height <= 0.0 {
            return;
        }

        let footer_rect = RectF::new(rect.x, footer_y, rect.width, self.footer_height);

        // Footer top border
        let border_rect = RectF::new(rect.x, footer_y, rect.width, 1.0);
        cx.scene.push_rect(border_rect, FOOTER_BORDER, 0);

        // 6. Footer background
        cx.scene.push_rect(footer_rect, FOOTER_BACKGROUND, 0);

        // 7. Footer cells (per column)
        let mut x = rect.x;
        for col in &self.columns {
            let cell_rect = RectF::new(x, footer_y, col.width, self.footer_height);
            if let Some(renderer) = &col.footer_renderer {
                renderer(col.id, cell_rect, cx);
            }
            x += col.width;
        }
    }
}

impl WidgetDowncast for ListView {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Widget for ListView {
    /// RFC-HAL-118B Section 10: Layout Model
    ///
    /// INV-LISTVIEW-LAYOUT-1: Vertical layout is delegated entirely to List.
    /// INV-LISTVIEW-LAYOUT-2: ListView MUST NOT compute row Y positions.
    /// INV-LISTVIEW-LAYOUT-3: Columns define horizontal segmentation.
    ///
    /// RFC-HAL-118B Section 5.4: ListView positions its ScrollArea child in the body region.
    /// The ScrollArea handles scroll input and clipping. Header/footer are fixed.
    ///
    /// INV-SCROLL-AUTH-1: ListView does NOT apply scroll translation.
    /// ScrollArea (the child) is the sole scroll authority for the body region.
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        // RFC-HAL-118B Section 5.4: The first child should be a ScrollArea containing the List.
        let scroll_area_node = children.first().copied();
        self.scroll_area_node_id = scroll_area_node;

        // Compute available height for body (subtract header and footer)
        let header_space = self.header_height;
        let footer_space = self.footer_height;
        let body_height = (constraints.max_height - header_space - footer_space).max(0.0);
        let width = constraints.max_width;

        // Layout the ScrollArea child in the body region
        let body_size = if let Some(scroll_area_id) = scroll_area_node {
            // ScrollArea receives tight constraints for the body region
            let body_constraints = Constraints {
                min_width: width,
                max_width: width,
                min_height: body_height,
                max_height: body_height,
            };

            let body_result = cx.layout_child_full(scroll_area_id, body_constraints);

            // Position ScrollArea at body origin (below header)
            let body_rect = RectF::new(0.0, header_space, width, body_height);
            cx.set_child_rect(scroll_area_id, body_rect);

            body_result.size
        } else {
            Size::new(width, body_height)
        };

        // Total height = header + body + footer
        let total_height = header_space + body_size.height + footer_space;
        let size = Size::new(width, total_height.min(constraints.max_height));

        // ListView returns simple size (no scroll offset - that's ScrollArea's job)
        LayoutResult::new(size, size)
    }

    /// RFC-HAL-118B Section 11: Rendering Model
    ///
    /// Rendering proceeds in this order:
    /// 1. Header background
    /// 2. Header cells (per column)
    /// 3. List background (delegated to List)
    /// 4. Rows (delegated to List)
    /// 5. Per-cell rendering via column renderers (DEFERRED - see below)
    /// 6. Footer background
    /// 7. Footer cells (per column)
    ///
    /// INV-LISTVIEW-PAINT-1: ListView does NOT render selection visuals directly.
    /// INV-LISTVIEW-PAINT-2: ListView MUST NOT paint over the body region.
    ///
    /// Header and footer painting is explicitly clipped to their respective regions
    /// to ensure the body region (owned by ScrollArea -> List) is never overpainted.
    ///
    /// LIMITATION: Per-cell body rendering (step 5) is DEFERRED.
    /// List does not currently expose realized row rects. Without row position/height
    /// info, ListView cannot overlay per-cell rendering on body rows.
    /// Per RFC instruction: "do not invent framework features" - this limitation is
    /// documented rather than worked around. List handles its own row/cell rendering.
    /// Future: If List exposes realized row rects, ListView can add column-aware overlays.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // 1-2. Paint header (background + cells) - CLIPPED to header region only
        // INV-LISTVIEW-PAINT-2: Must not paint over body region
        if self.header_height > 0.0 {
            let header_clip = RectF::new(rect.x, rect.y, rect.width, self.header_height);
            cx.scene.begin_clip(header_clip, None);
            self.paint_header(cx, rect);
            cx.scene.end_clip();
        }

        // 3-4. List painting is handled by tree traversal (children paint automatically)
        // The List widget handles its own background and row rendering.
        // Body region is NOT painted by ListView - owned entirely by ScrollArea -> List.
        //
        // 5. Per-cell body rendering: DEFERRED (see doc comment above)
        // cell_renderer is defined but not invoked here because List doesn't expose
        // realized row rects. List's own row rendering is sufficient for v1.

        // 6-7. Paint footer (fixed position at bottom of visible area) - CLIPPED to footer region only
        // RFC-HAL-118B Section 9.1: FooterBand is fixed-position, does not scroll
        // INV-LISTVIEW-PAINT-2: Must not paint over body region
        if self.footer_height > 0.0 {
            let footer_y = rect.y + rect.height - self.footer_height;
            let footer_clip = RectF::new(rect.x, footer_y, rect.width, self.footer_height);
            cx.scene.begin_clip(footer_clip, None);
            self.paint_footer(cx, rect, footer_y);
            cx.scene.end_clip();
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// RFC-HAL-118B Section 13: Input Routing
    ///
    /// Hit testing follows RFC-HAL-079:
    /// - Row hit → List
    /// - Column awareness is layout-only
    /// - Header receives pointer events but does not modify selection
    /// - Footer receives pointer events but does not modify selection
    fn hit_testable(&self) -> bool {
        true
    }

    fn focusable(&self) -> bool {
        // ListView itself is not focusable; focus goes to the List child
        false
    }

    /// RFC-HAL-118B Section 12: Selection Semantics
    ///
    /// INV-LISTVIEW-SEL-2: ListView forwards all input events unchanged to children.
    /// INV-LISTVIEW-SEL-3: Header/Footer must never alter selection.
    ///
    /// INV-SCROLL-AUTH-1: ListView does NOT handle scroll input.
    /// Scroll events propagate to the ScrollArea child which owns scroll authority.
    fn handle_event(
        &mut self,
        cx: &mut EventContext,
        event: &crate::core::event::Event,
        _phase: crate::core::event::EventPhase,
    ) -> bool {
        use crate::core::event::Event;

        match event {
            Event::Pointer(pe) => {
                let (_, local_y) = pe.local_pos;

                // Header region: consume pointer events (inert, no selection)
                // RFC-HAL-118B Section 8.2: Header does not participate in List selection
                if self.header_height > 0.0 && local_y < self.header_height {
                    return true;
                }

                // Footer region: consume pointer events (inert, no selection)
                // RFC-HAL-118B Section 9.1: FooterBand does not participate in hit-testing for List selection
                if self.footer_height > 0.0 {
                    if let Some(rect) = cx.widget_global_rect() {
                        let footer_start_y = rect.height - self.footer_height;
                        if local_y >= footer_start_y {
                            return true;
                        }
                    }
                }

                // Body region: let events propagate to ScrollArea -> List
                false
            }
            _ => false,
        }
    }

    // INV-SCROLL-AUTH-1: ListView does NOT implement scroll methods.
    // ScrollArea (the child) is the sole scroll authority for the body region.
    // Default Widget trait implementations return None/false for scroll methods.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_column_id_equality() {
        let id1 = ColumnId::new(1);
        let id2 = ColumnId::new(1);
        let id3 = ColumnId::new(2);

        assert_eq!(id1, id2);
        assert_ne!(id1, id3);
    }

    #[test]
    fn test_listview_creation() {
        let columns = vec![
            ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(2), 200.0, Box::new(|_, _, _, _| {})),
        ];

        let view = ListView::new(columns);
        assert_eq!(view.columns().len(), 2);
        assert_eq!(view.header_height(), 0.0);
        assert_eq!(view.footer_height(), 0.0);
    }

    #[test]
    fn test_listview_header_footer() {
        let columns = vec![ListViewColumn::new(
            ColumnId::new(1),
            100.0,
            Box::new(|_, _, _, _| {}),
        )];

        let mut view = ListView::new(columns);
        view.set_header_height(32.0);
        view.set_footer_height(24.0);

        assert_eq!(view.header_height(), 32.0);
        assert_eq!(view.footer_height(), 24.0);
    }

    #[test]
    fn test_column_x_offset() {
        let columns = vec![
            ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(2), 150.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(3), 200.0, Box::new(|_, _, _, _| {})),
        ];

        let view = ListView::new(columns);
        assert_eq!(view.column_x_offset(0), 0.0);
        assert_eq!(view.column_x_offset(1), 100.0);
        assert_eq!(view.column_x_offset(2), 250.0);
        assert_eq!(view.column_x_offset(3), 450.0);
    }

    #[test]
    #[should_panic(expected = "Duplicate column ID")]
    #[cfg(debug_assertions)]
    fn test_duplicate_column_id_panics() {
        let columns = vec![
            ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(1), 200.0, Box::new(|_, _, _, _| {})), // Duplicate!
        ];

        let _view = ListView::new(columns);
    }

    #[test]
    #[should_panic(expected = "Column widths sum to")]
    #[cfg(debug_assertions)]
    fn test_nan_column_width_panics() {
        let columns = vec![ListViewColumn::new(
            ColumnId::new(1),
            f32::NAN,
            Box::new(|_, _, _, _| {}),
        )];

        let _view = ListView::new(columns);
    }

    #[test]
    #[should_panic(expected = "Column widths sum to")]
    #[cfg(debug_assertions)]
    fn test_negative_column_width_panics() {
        let columns = vec![ListViewColumn::new(
            ColumnId::new(1),
            -100.0,
            Box::new(|_, _, _, _| {}),
        )];

        let _view = ListView::new(columns);
    }
}
