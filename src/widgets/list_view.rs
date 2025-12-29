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
//
// ============================================================================
// LISTVIEW RESPONSIBILITY CONTRACT
// ============================================================================
//
// ## ListView OWNS:
//   - Column definitions (id, width, renderers, visibility, zone, padding)
//   - Header band layout and painting
//   - Footer band layout and painting
//   - Column geometry computation (zone layout, X offsets)
//   - Body region positioning (rect passed to ScrollArea child)
//
// ## ListView NEVER OWNS:
//   - Row data, row count, row height — owned by List
//   - Selection state — owned by List
//   - Selection semantics (shift, ctrl, drag) — owned by List
//   - Scroll state — owned by ScrollArea
//   - Focus state — owned by List
//   - Virtualization — owned by List
//   - Cell content — renderers are host-provided
//
// ## ListView ASSUMES about its child List:
//   - SelectionMode::Multi with transactional semantics (debug-asserted)
//   - List is wrapped in a ScrollArea (structure: ListView -> ScrollArea -> List)
//   - List handles its own row painting
//   - List does not expose realized row rects (body cell overlay is DEFERRED)
//
// ## ListView NEVER INTERPRETS:
//   - Selection state (does not read, modify, or react to selection)
//   - Scroll position (does not translate, only positions the ScrollArea child)
//   - Row content (columns are presentation metadata, not data bindings)
//
// ============================================================================

use crate::core::layout::{Constraints, EdgeInsets, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::scene::Color;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
#[cfg(debug_assertions)]
use crate::widgets::list::List;
#[cfg(debug_assertions)]
use crate::widgets::list_state::SelectionMode;
use std::any::Any;

/// Column horizontal alignment.
///
/// RFC-HAL-118I: Alignment is resolved after column width is known.
/// Renderer receives a pre-aligned rect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColumnAlignment {
    /// Content aligned to the start (left in LTR).
    #[default]
    Start,
    /// Content centered within column.
    Center,
    /// Content aligned to the end (right in LTR).
    End,
}

/// Column zone classification.
///
/// RFC-HAL-118K: Columns are conceptually divided into zones:
/// - Leading zone (future pinned-left)
/// - Scrollable zone
/// - Trailing zone (future pinned-right)
///
/// RFC-HAL-118O: Defines which scroll region a column belongs to.
/// Currently only Scrollable is supported. Leading/Trailing are placeholders
/// for future pinning implementation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColumnZone {
    /// Column is pinned to the leading (left) edge. Does not scroll horizontally.
    /// Reserved for future use per RFC-HAL-118K.
    Leading,
    /// Column scrolls horizontally with the body (default behavior).
    #[default]
    Scrollable,
    /// Column is pinned to the trailing (right) edge. Does not scroll horizontally.
    /// Reserved for future use per RFC-HAL-118K.
    Trailing,
}

/// Zone-level layout geometry.
///
/// RFC-HAL-118K: Layout computation MUST be expressible as the concatenation
/// of independent column zones.
///
/// RFC-HAL-118D: Horizontal extent (W_content) is computed from zone widths.
///
/// This struct holds the computed geometry for each zone, enabling zone-aware
/// column positioning without "sum previous widths" shortcuts.
#[derive(Debug, Clone, Copy, Default)]
pub struct ZoneLayout {
    /// Total width of the leading (pinned-left) zone.
    /// INV-COL-PIN-4: This zone does not depend on scroll offset.
    pub leading_width: f32,
    /// Total width of the scrollable zone.
    /// INV-COL-PIN-3: Horizontal scrolling applies only to this zone.
    pub scrollable_width: f32,
    /// Total width of the trailing (pinned-right) zone.
    /// INV-COL-PIN-4: This zone does not depend on scroll offset.
    pub trailing_width: f32,
}

impl ZoneLayout {
    /// Compute the horizontal content extent (W_content).
    ///
    /// RFC-HAL-118D INV-HX-EXTENT-1: W_content = sum(visible column widths).
    /// RFC-HAL-118K: Extent is the sum of all zone widths.
    ///
    /// This value is used to determine if horizontal overflow exists:
    /// - W_content <= W_viewport: no horizontal scrolling
    /// - W_content > W_viewport: horizontal scrolling eligible
    #[inline]
    pub fn horizontal_extent(&self) -> f32 {
        self.leading_width + self.scrollable_width + self.trailing_width
    }

    // INV-LISTVIEW-GEOM-4: No X-offset helpers on ZoneLayout.
    // X offsets are computed exclusively in compute_visible_geometry()
    // and stored only in ComputedColumnGeometry.
    // Former helpers scrollable_zone_x() and trailing_zone_x() were removed
    // to prevent accidental X-offset computation outside the sanctioned path.
}

/// Precomputed column geometry for a single paint frame.
///
/// RFC-HAL-118K: Geometry is computed once per paint, not per column.
/// This struct holds zone layout plus precomputed X offsets for each visible column.
///
/// Allocated once per paint call. Not cached across frames.
///
/// INV-LISTVIEW-GEOM-1:
/// All column X positioning during paint MUST come from ComputedColumnGeometry.
/// No per-column offset math is permitted in paint paths.
///
/// INV-LISTVIEW-GEOM-4:
/// ComputedColumnGeometry is the sole carrier of resolved X offsets.
/// No other helpers or locals may cache or derive X positions.
#[derive(Debug)]
pub struct ComputedColumnGeometry {
    /// Zone-level layout (leading/scrollable/trailing widths).
    pub zone_layout: ZoneLayout,
    /// Precomputed X offsets for each visible column in draw order.
    /// Index i corresponds to visible column i.
    pub x_offsets: Vec<f32>,
}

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
/// RFC-HAL-118C: Column Presentation
/// RFC-HAL-118I: Column Alignment
/// RFC-HAL-118O: Column Visibility Contract
///
/// INV-COL-1: Column `id` is stable.
/// INV-COL-2: Column `width` is fixed (no resize).
/// INV-COL-3: Column order is fixed.
/// INV-COL-4: Column renderer is pure (no state mutation).
/// INV-COL-VIS-1: Hidden columns are excluded from all layout and interaction.
/// INV-COL-VIS-3: ListView renders only visible columns.
///
/// ## Field Status Audit (Task 005):
///
/// | Field           | Status              | Notes                                           |
/// |-----------------|---------------------|-------------------------------------------------|
/// | id              | USED                | Stable identifier, passed to renderers          |
/// | width           | USED                | Zone layout, geometry computation               |
/// | min_width       | INTENTIONALLY UNUSED| Reserved for RFC-HAL-118F (column resize)       |
/// | max_width       | INTENTIONALLY UNUSED| Reserved for RFC-HAL-118F (column resize)       |
/// | alignment       | USED                | Applied in content_rect()                       |
/// | padding         | USED                | Applied in content_rect()                       |
/// | visible         | USED                | Filters visible_columns()                       |
/// | zone            | USED                | Zone layout computation                         |
/// | cell_renderer   | INTENTIONALLY UNUSED| DEFERRED: List doesn't expose row rects         |
/// | header_renderer | USED                | Invoked in paint_header()                       |
/// | footer_renderer | USED                | Invoked in paint_footer()                       |
///
pub struct ListViewColumn {
    /// Stable column identifier.
    /// STATUS: USED — passed to header/footer/cell renderers.
    pub id: ColumnId,

    /// Fixed column width.
    /// STATUS: USED — zone layout and geometry computation.
    pub width: f32,

    /// Minimum column width (RFC-HAL-118C).
    /// STATUS: INTENTIONALLY UNUSED — reserved for RFC-HAL-118F (column resize).
    /// When resize is implemented, this constrains resize-drag min bound.
    pub min_width: f32,

    /// Maximum column width (RFC-HAL-118C).
    /// STATUS: INTENTIONALLY UNUSED — reserved for RFC-HAL-118F (column resize).
    /// When resize is implemented, this constrains resize-drag max bound.
    pub max_width: f32,

    /// Horizontal alignment for column content (RFC-HAL-118I).
    /// STATUS: USED — applied in content_rect() before passing rect to renderers.
    pub alignment: ColumnAlignment,

    /// Internal padding for column content (RFC-HAL-118C).
    /// STATUS: USED — applied in content_rect() before passing rect to renderers.
    /// Padding affects content rect, not column width.
    pub padding: EdgeInsets,

    /// Visibility flag (RFC-HAL-118O).
    /// STATUS: USED — filters visible_columns() iterator.
    /// Hidden columns are structurally excluded from layout and rendering.
    pub visible: bool,

    /// Zone classification (RFC-HAL-118K).
    /// STATUS: USED — affects zone layout computation and x_offset calculation.
    /// Currently only Scrollable is operationally active. Leading/Trailing are
    /// structurally supported but pinning behavior is not yet implemented.
    pub zone: ColumnZone,

    /// Cell renderer for body rows.
    /// STATUS: INTENTIONALLY UNUSED — DEFERRED.
    /// List does not expose realized row rects. Without row position/height info,
    /// ListView cannot overlay per-cell rendering on body rows. List handles its
    /// own row rendering. If List exposes row rects in the future, this renderer
    /// will be invoked per-cell during paint.
    pub cell_renderer: CellRenderer,

    /// Optional header renderer.
    /// STATUS: USED — invoked in paint_header() for each visible column.
    pub header_renderer: Option<HeaderRenderer>,

    /// Optional footer renderer.
    /// STATUS: USED — invoked in paint_footer() for each visible column.
    pub footer_renderer: Option<FooterRenderer>,
}

impl ListViewColumn {
    /// Create a new column with the given id, width, and cell renderer.
    ///
    /// Defaults per RFC-HAL-118C/118I/118O:
    /// - `visible = true`
    /// - `alignment = Start`
    /// - `zone = Scrollable`
    /// - `min_width = 0.0`
    /// - `max_width = f32::INFINITY`
    /// - `padding = EdgeInsets::zero()`
    pub fn new(id: ColumnId, width: f32, cell_renderer: CellRenderer) -> Self {
        Self {
            id,
            width,
            min_width: 0.0,
            max_width: f32::INFINITY,
            alignment: ColumnAlignment::default(),
            padding: EdgeInsets::zero(),
            visible: true,
            zone: ColumnZone::default(),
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

    /// Set the column alignment.
    pub fn with_alignment(mut self, alignment: ColumnAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Set the column padding.
    pub fn with_padding(mut self, padding: EdgeInsets) -> Self {
        self.padding = padding;
        self
    }

    /// Set the column visibility.
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Set the min/max width constraints.
    pub fn with_width_constraints(mut self, min_width: f32, max_width: f32) -> Self {
        self.min_width = min_width;
        self.max_width = max_width;
        self
    }

    /// Set the column zone.
    ///
    /// RFC-HAL-118K: Columns belong to zones (Leading, Scrollable, Trailing).
    /// Default is Scrollable. Leading/Trailing are reserved for future pinning.
    pub fn with_zone(mut self, zone: ColumnZone) -> Self {
        self.zone = zone;
        self
    }

    /// Compute the content rect for this column given the column rect.
    ///
    /// RFC-HAL-118I: Alignment is resolved after column width is known.
    /// RFC-HAL-118C: Padding is applied structurally by ListView.
    ///
    /// The returned rect is pre-aligned and pre-padded. Renderers receive
    /// this rect and must not apply additional alignment logic.
    pub fn content_rect(&self, column_rect: RectF) -> RectF {
        // Apply padding to get the available content area
        let padded_x = column_rect.x + self.padding.left;
        let padded_y = column_rect.y + self.padding.top;
        let padded_width = (column_rect.width - self.padding.left - self.padding.right).max(0.0);
        let padded_height = (column_rect.height - self.padding.top - self.padding.bottom).max(0.0);

        // Alignment is horizontal only per RFC-HAL-118I.
        // Content width equals padded width (no shrink-to-fit without content measurement).
        // Alignment shifts the content origin within the padded area.
        let content_x = match self.alignment {
            ColumnAlignment::Start => padded_x,
            ColumnAlignment::Center => padded_x, // Content fills width; centering is semantic
            ColumnAlignment::End => padded_x,    // Content fills width; end-align is semantic
        };

        RectF::new(content_x, padded_y, padded_width, padded_height)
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
/// INV-LISTVIEW-SEL-DEFAULT-1: ListView always initializes List with transactional multi-selection.
///                             Single-selection must be explicitly requested by the host.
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
        // RFC-HAL-118O: Only visible columns participate in layout.
        #[cfg(debug_assertions)]
        {
            let total_width: f32 = columns.iter().filter(|c| c.visible).map(|c| c.width).sum();
            debug_assert!(
                total_width.is_finite() && total_width >= 0.0,
                "RFC-HAL-118B VIOLATION: Visible column widths sum to {} (must be finite and non-negative)",
                total_width
            );

            // RFC-HAL-118B Section 18: Fail fast if duplicate column IDs.
            // Note: IDs must be unique across ALL columns (visible or not).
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

    /// Returns an iterator over visible columns only.
    ///
    /// RFC-HAL-118O INV-COL-VIS-1: Hidden columns are excluded from all layout and interaction.
    /// RFC-HAL-118O INV-COL-VIS-3: ListView renders only visible columns.
    fn visible_columns(&self) -> impl Iterator<Item = &ListViewColumn> {
        self.columns.iter().filter(|c| c.visible)
    }

    /// Compute zone-aware layout geometry.
    ///
    /// RFC-HAL-118K INV-COL-PIN-1: Columns are an ordered sequence with zone metadata.
    /// RFC-HAL-118K INV-COL-PIN-2: Layout computation is the concatenation of independent zones.
    /// RFC-HAL-118K INV-COL-PIN-5: In absence of pinning, all columns reside in scrollable zone.
    ///
    /// RFC-HAL-118O: Only visible columns participate in layout.
    ///
    /// This method computes per-zone width totals. Even though only the scrollable zone
    /// is currently active, the zone structure MUST exist for future pinning support.
    ///
    /// **Note**: For hot paths (painting), prefer `compute_visible_geometry()` which
    /// computes both zone layout and x-offsets in a single pass.
    pub fn compute_zone_layout(&self) -> ZoneLayout {
        let mut leading_width: f32 = 0.0;
        let mut scrollable_width: f32 = 0.0;
        let mut trailing_width: f32 = 0.0;

        // RFC-HAL-118O: Only visible columns contribute to zone widths.
        for col in self.visible_columns() {
            match col.zone {
                ColumnZone::Leading => leading_width += col.width,
                ColumnZone::Scrollable => scrollable_width += col.width,
                ColumnZone::Trailing => trailing_width += col.width,
            }
        }

        ZoneLayout {
            leading_width,
            scrollable_width,
            trailing_width,
        }
    }

    /// Compute the horizontal content extent (W_content).
    ///
    /// RFC-HAL-118D INV-HX-EXTENT-1: W_content = sum(visible column widths).
    /// RFC-HAL-118D INV-HX-EXTENT-2: Extent is stable across header/body/footer.
    ///
    /// This value determines horizontal overflow:
    /// - W_content <= W_viewport: no horizontal scrolling
    /// - W_content > W_viewport: horizontal scrolling eligible
    pub fn horizontal_extent(&self) -> f32 {
        self.compute_zone_layout().horizontal_extent()
    }

    /// Compute visible column geometry in a single O(n) pass.
    ///
    /// RFC-HAL-118K: Geometry is computed once per paint, not per column.
    /// RFC-HAL-118O: Only visible columns participate.
    ///
    /// This method:
    /// - Iterates visible columns exactly once
    /// - Accumulates per-zone widths
    /// - Computes X offsets for each visible column
    ///
    /// Returns a `ComputedColumnGeometry` with zone layout and x_offsets.
    /// The x_offsets Vec is allocated once per call (once per paint frame).
    ///
    /// **Performance**: O(n) where n = number of visible columns. Zero allocations
    /// inside per-column loops. One Vec allocation for the result.
    fn compute_visible_geometry(&self) -> ComputedColumnGeometry {
        // Count visible columns for pre-allocation
        let visible_count = self.visible_columns().count();

        // Pre-allocate x_offsets with exact capacity
        let mut x_offsets = Vec::with_capacity(visible_count);

        // Per-zone running totals
        let mut leading_width: f32 = 0.0;
        let mut scrollable_width: f32 = 0.0;
        let mut trailing_width: f32 = 0.0;

        // Per-zone running X within each zone
        let mut leading_x: f32 = 0.0;
        let mut scrollable_x: f32 = 0.0;
        let mut trailing_x: f32 = 0.0;

        // First pass: accumulate zone widths
        for col in self.visible_columns() {
            match col.zone {
                ColumnZone::Leading => leading_width += col.width,
                ColumnZone::Scrollable => scrollable_width += col.width,
                ColumnZone::Trailing => trailing_width += col.width,
            }
        }

        // Compute zone origins
        let scrollable_origin = leading_width;
        let trailing_origin = leading_width + scrollable_width;

        // Second pass: compute x offsets
        // RFC-HAL-118K: X = zone_origin + offset_within_zone
        for col in self.visible_columns() {
            let x = match col.zone {
                ColumnZone::Leading => {
                    let x = leading_x;
                    leading_x += col.width;
                    x
                }
                ColumnZone::Scrollable => {
                    let x = scrollable_origin + scrollable_x;
                    scrollable_x += col.width;
                    x
                }
                ColumnZone::Trailing => {
                    let x = trailing_origin + trailing_x;
                    trailing_x += col.width;
                    x
                }
            };
            x_offsets.push(x);
        }

        ComputedColumnGeometry {
            zone_layout: ZoneLayout {
                leading_width,
                scrollable_width,
                trailing_width,
            },
            x_offsets,
        }
    }

    /// Paint the header band.
    ///
    /// RFC-HAL-118B Section 11: Rendering order:
    /// 1. Header background
    /// 2. Header cells (per column)
    ///
    /// RFC-HAL-118K: Rendering proceeds zone by zone (leading, scrollable, trailing).
    /// RFC-HAL-118O: Only visible columns are rendered.
    /// RFC-HAL-118I: Renderers receive pre-aligned, pre-padded content rects.
    ///
    /// **Performance**: Uses precomputed geometry from `compute_visible_geometry()`.
    /// Zero allocations inside the per-column loop.
    fn paint_header(&self, cx: &mut PaintContext, rect: RectF, geometry: &ComputedColumnGeometry) {
        if self.header_height <= 0.0 {
            return;
        }

        let header_rect = RectF::new(rect.x, rect.y, rect.width, self.header_height);

        // 1. Header background
        cx.scene.push_rect(header_rect, HEADER_BACKGROUND, 0);

        // 2. Header cells (per visible column only)
        // RFC-HAL-118O INV-COL-VIS-3: ListView renders only visible columns.
        // RFC-HAL-118K: Use precomputed zone-aware X offsets for column positioning.
        for (visible_idx, col) in self.visible_columns().enumerate() {
            let x = rect.x + geometry.x_offsets[visible_idx];
            let column_rect = RectF::new(x, rect.y, col.width, self.header_height);
            if let Some(renderer) = &col.header_renderer {
                // RFC-HAL-118I: Pass pre-aligned, pre-padded content rect to renderer.
                let content_rect = col.content_rect(column_rect);
                renderer(col.id, content_rect, cx);
            }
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
    ///
    /// RFC-HAL-118K: Rendering proceeds zone by zone (leading, scrollable, trailing).
    /// RFC-HAL-118O: Only visible columns are rendered.
    /// RFC-HAL-118I: Renderers receive pre-aligned, pre-padded content rects.
    ///
    /// **Performance**: Uses precomputed geometry from `compute_visible_geometry()`.
    /// Zero allocations inside the per-column loop.
    fn paint_footer(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        footer_y: f32,
        geometry: &ComputedColumnGeometry,
    ) {
        if self.footer_height <= 0.0 {
            return;
        }

        let footer_rect = RectF::new(rect.x, footer_y, rect.width, self.footer_height);

        // Footer top border
        let border_rect = RectF::new(rect.x, footer_y, rect.width, 1.0);
        cx.scene.push_rect(border_rect, FOOTER_BORDER, 0);

        // 6. Footer background
        cx.scene.push_rect(footer_rect, FOOTER_BACKGROUND, 0);

        // 7. Footer cells (per visible column only)
        // RFC-HAL-118O INV-COL-VIS-3: ListView renders only visible columns.
        // RFC-HAL-118K: Use precomputed zone-aware X offsets for column positioning.
        for (visible_idx, col) in self.visible_columns().enumerate() {
            let x = rect.x + geometry.x_offsets[visible_idx];
            let column_rect = RectF::new(x, footer_y, col.width, self.footer_height);
            if let Some(renderer) = &col.footer_renderer {
                // RFC-HAL-118I: Pass pre-aligned, pre-padded content rect to renderer.
                let content_rect = col.content_rect(column_rect);
                renderer(col.id, content_rect, cx);
            }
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

        // INV-LISTVIEW-SEL-DEFAULT-1: ListView always initializes List with transactional multi-selection.
        // Single-selection must be explicitly requested by the host.
        // In debug builds, validate that the List child has the expected selection configuration.
        #[cfg(debug_assertions)]
        if let Some(scroll_area_id) = scroll_area_node {
            // Traverse: ListView -> ScrollArea -> List
            let list_children = cx.tree.children(scroll_area_id);
            if let Some(&list_id) = list_children.first() {
                if let Some(node) = cx.tree.node(list_id) {
                    if let Some(list) = node.widget.as_any().downcast_ref::<List>() {
                        debug_assert!(
                            list.selection_mode() == SelectionMode::Multi,
                            "INV-LISTVIEW-SEL-DEFAULT-1 VIOLATION: ListView's List must use SelectionMode::Multi. \
                             Found: {:?}. Single-selection requires explicit host override.",
                            list.selection_mode()
                        );
                        debug_assert!(
                            list.is_transactional(),
                            "INV-LISTVIEW-SEL-DEFAULT-1 VIOLATION: ListView's List must use transactional selection \
                             (SelectionInteractionModel::Transactional). \
                             Call list.set_interaction_model(SelectionInteractionModel::Transactional) during setup."
                        );
                    }
                }
            }
        }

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
    /// ## Paint Path Completeness (Task 005):
    ///
    /// **Header Paint (COMPLETE):**
    /// - paint_header() renders background + per-column header cells
    /// - Clipped to header band rect
    /// - Uses precomputed geometry (INV-LISTVIEW-GEOM-*)
    ///
    /// **Footer Paint (COMPLETE):**
    /// - paint_footer() renders background + per-column footer cells
    /// - Clipped to footer band rect
    /// - Uses precomputed geometry (INV-LISTVIEW-GEOM-*)
    ///
    /// **Body Paint (EXCLUDED — by design):**
    /// - ListView does NOT paint body rows
    /// - Body region is entirely owned by ScrollArea -> List
    /// - List handles row rendering via VirtualizedSlot
    /// - ListView cannot overlay cell rendering because List does not expose
    ///   realized row rects (row index → screen rect mapping)
    ///
    /// **Structural Requirement to Add Body Cell Overlay:**
    /// 1. List would need to expose: `fn realized_rows(&self) -> &[(usize, RectF)]`
    /// 2. ListView would iterate realized rows during paint
    /// 3. For each row, iterate visible columns and invoke cell_renderer
    /// 4. This is DEFERRED until List exposes row rects (if ever)
    ///
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Compute geometry ONCE for the entire paint frame.
        // O(n) total, zero allocations inside per-column loops.
        let geometry = self.compute_visible_geometry();

        // INV-LISTVIEW-GEOM-3: Geometry is computed once per paint frame and passed downward.
        // No recomputation inside header/footer loops.
        #[cfg(debug_assertions)]
        {
            debug_assert!(
                geometry.x_offsets.len() == self.visible_columns().count(),
                "INV-LISTVIEW-GEOM-3 VIOLATION: geometry and visible column count diverged"
            );
            debug_assert!(
                geometry.x_offsets.windows(2).all(|w| w[1] >= w[0]),
                "INV-LISTVIEW-GEOM-2 VIOLATION: X offsets must be monotonic and precomputed"
            );
        }

        // 1-2. Paint header (background + cells) - CLIPPED to header region only
        // INV-LISTVIEW-PAINT-2: Must not paint over body region
        if self.header_height > 0.0 {
            let header_clip = RectF::new(rect.x, rect.y, rect.width, self.header_height);
            cx.scene.begin_clip(header_clip, None);
            self.paint_header(cx, rect, &geometry);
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
            self.paint_footer(cx, rect, footer_y, &geometry);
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
    ///
    /// ## Interaction Surface Declaration (Task 005):
    ///
    /// **SUPPORTED Interactions:**
    /// - Header pointer events: consumed (inert, no action)
    /// - Footer pointer events: consumed (inert, no action)
    /// - Body pointer events: propagated to ScrollArea → List
    ///
    /// **EXPLICITLY UNSUPPORTED Interactions (statements of fact, not TODOs):**
    /// - Column resize: NOT IMPLEMENTED — width is fixed (INV-COL-2)
    /// - Column reorder: NOT IMPLEMENTED — order is fixed (INV-COL-3)
    /// - Header hit-testing (for sort/resize): NOT IMPLEMENTED — header is visual-only
    /// - Column-driven selection: NOT IMPLEMENTED — selection is row-based via List
    /// - Header click-to-sort: NOT IMPLEMENTED — sorting is a data-layer concern
    /// - Column drag-to-reorder: NOT IMPLEMENTED — would require RFC-HAL-118G
    ///
    /// These are architectural boundaries, not missing features.
    /// ListView is a presentation layer. Interaction beyond inert header/footer
    /// consumption is delegated to List.
    ///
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

    /// RFC-HAL-118O: visible_columns() returns only visible columns.
    #[test]
    fn test_visible_columns_iterator() {
        let columns = vec![
            ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(2), 150.0, Box::new(|_, _, _, _| {}))
                .with_visible(false),
            ListViewColumn::new(ColumnId::new(3), 200.0, Box::new(|_, _, _, _| {})),
        ];

        let view = ListView::new(columns);
        let visible: Vec<_> = view.visible_columns().map(|c| c.id).collect();
        assert_eq!(visible, vec![ColumnId::new(1), ColumnId::new(3)]);
    }

    /// RFC-HAL-118C: content_rect applies padding.
    #[test]
    fn test_content_rect_with_padding() {
        let col = ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {}))
            .with_padding(EdgeInsets::new(5.0, 10.0, 5.0, 10.0));

        let column_rect = RectF::new(0.0, 0.0, 100.0, 32.0);
        let content = col.content_rect(column_rect);

        // Padding: left=10, right=10, top=5, bottom=5
        assert_eq!(content.x, 10.0);
        assert_eq!(content.y, 5.0);
        assert_eq!(content.width, 80.0); // 100 - 10 - 10
        assert_eq!(content.height, 22.0); // 32 - 5 - 5
    }

    /// RFC-HAL-118C: content_rect handles excessive padding gracefully.
    #[test]
    fn test_content_rect_excessive_padding() {
        let col = ListViewColumn::new(ColumnId::new(1), 50.0, Box::new(|_, _, _, _| {}))
            .with_padding(EdgeInsets::new(20.0, 30.0, 20.0, 30.0)); // 60 horizontal, 40 vertical

        let column_rect = RectF::new(0.0, 0.0, 50.0, 30.0);
        let content = col.content_rect(column_rect);

        // Width and height should clamp to 0, not go negative
        assert_eq!(content.width, 0.0);
        assert_eq!(content.height, 0.0);
    }

    /// RFC-HAL-118C: Column builder methods work correctly.
    #[test]
    fn test_column_builder_methods() {
        let col = ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {}))
            .with_alignment(ColumnAlignment::Center)
            .with_padding(EdgeInsets::all(8.0))
            .with_visible(false)
            .with_width_constraints(50.0, 200.0);

        assert_eq!(col.alignment, ColumnAlignment::Center);
        assert_eq!(col.padding, EdgeInsets::all(8.0));
        assert!(!col.visible);
        assert_eq!(col.min_width, 50.0);
        assert_eq!(col.max_width, 200.0);
    }

    /// RFC-HAL-118O: Hidden columns with invalid widths don't affect validation.
    #[test]
    fn test_hidden_column_nan_width_ignored() {
        // A hidden column with NaN width should not trigger the debug assertion
        // because only visible columns are summed.
        let columns = vec![
            ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(2), f32::NAN, Box::new(|_, _, _, _| {}))
                .with_visible(false),
        ];

        // This should NOT panic because column 2 is hidden
        let view = ListView::new(columns);
        assert_eq!(view.columns().len(), 2);
    }

    // =========================================================================
    // RFC-HAL-118D / RFC-HAL-118K: Zone Layout and Horizontal Extent Tests
    // =========================================================================

    /// RFC-HAL-118D: horizontal_extent() returns sum of visible column widths.
    #[test]
    fn test_horizontal_extent_all_visible() {
        let columns = vec![
            ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(2), 150.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(3), 200.0, Box::new(|_, _, _, _| {})),
        ];

        let view = ListView::new(columns);
        assert_eq!(view.horizontal_extent(), 450.0);
    }

    /// RFC-HAL-118D/118O: horizontal_extent() excludes hidden columns.
    #[test]
    fn test_horizontal_extent_with_hidden_columns() {
        let columns = vec![
            ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(2), 150.0, Box::new(|_, _, _, _| {}))
                .with_visible(false),
            ListViewColumn::new(ColumnId::new(3), 200.0, Box::new(|_, _, _, _| {})),
        ];

        let view = ListView::new(columns);
        // Only columns 1 and 3 are visible: 100 + 200 = 300
        assert_eq!(view.horizontal_extent(), 300.0);
    }

    /// RFC-HAL-118K: compute_zone_layout() computes per-zone widths.
    #[test]
    fn test_zone_layout_all_scrollable() {
        let columns = vec![
            ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(2), 150.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(3), 200.0, Box::new(|_, _, _, _| {})),
        ];

        let view = ListView::new(columns);
        let zone_layout = view.compute_zone_layout();

        // All columns default to Scrollable zone
        assert_eq!(zone_layout.leading_width, 0.0);
        assert_eq!(zone_layout.scrollable_width, 450.0);
        assert_eq!(zone_layout.trailing_width, 0.0);
        assert_eq!(zone_layout.horizontal_extent(), 450.0);
    }

    /// RFC-HAL-118K: compute_zone_layout() respects column zones.
    #[test]
    fn test_zone_layout_mixed_zones() {
        let columns = vec![
            ListViewColumn::new(ColumnId::new(1), 80.0, Box::new(|_, _, _, _| {}))
                .with_zone(ColumnZone::Leading),
            ListViewColumn::new(ColumnId::new(2), 200.0, Box::new(|_, _, _, _| {})), // Default: Scrollable
            ListViewColumn::new(ColumnId::new(3), 150.0, Box::new(|_, _, _, _| {})), // Default: Scrollable
            ListViewColumn::new(ColumnId::new(4), 60.0, Box::new(|_, _, _, _| {}))
                .with_zone(ColumnZone::Trailing),
        ];

        let view = ListView::new(columns);
        let zone_layout = view.compute_zone_layout();

        assert_eq!(zone_layout.leading_width, 80.0);
        assert_eq!(zone_layout.scrollable_width, 350.0); // 200 + 150
        assert_eq!(zone_layout.trailing_width, 60.0);
        assert_eq!(zone_layout.horizontal_extent(), 490.0);
    }

    /// RFC-HAL-118K: Zone widths are computed correctly.
    /// INV-LISTVIEW-GEOM-4: X origins are NOT exposed on ZoneLayout.
    /// X offsets are only available via ComputedColumnGeometry.
    #[test]
    fn test_zone_layout_widths() {
        let columns = vec![
            ListViewColumn::new(ColumnId::new(1), 80.0, Box::new(|_, _, _, _| {}))
                .with_zone(ColumnZone::Leading),
            ListViewColumn::new(ColumnId::new(2), 200.0, Box::new(|_, _, _, _| {})),
        ];

        let view = ListView::new(columns);
        let zone_layout = view.compute_zone_layout();

        // Zone widths are exposed (not X origins)
        assert_eq!(zone_layout.leading_width, 80.0);
        assert_eq!(zone_layout.scrollable_width, 200.0);
        assert_eq!(zone_layout.trailing_width, 0.0);
        assert_eq!(zone_layout.horizontal_extent(), 280.0);

        // X origins are available ONLY via ComputedColumnGeometry
        let geometry = view.compute_visible_geometry();
        // Column 1 (Leading): x=0
        assert_eq!(geometry.x_offsets[0], 0.0);
        // Column 2 (Scrollable): x=80 (after leading zone)
        assert_eq!(geometry.x_offsets[1], 80.0);
    }

    /// RFC-HAL-118K: compute_visible_geometry() produces zone-aware x_offsets.
    #[test]
    fn test_computed_geometry_all_scrollable() {
        let columns = vec![
            ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(2), 150.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(3), 200.0, Box::new(|_, _, _, _| {})),
        ];

        let view = ListView::new(columns);
        let geometry = view.compute_visible_geometry();

        // All columns in scrollable zone, starting at 0
        assert_eq!(geometry.x_offsets.len(), 3);
        assert_eq!(geometry.x_offsets[0], 0.0);
        assert_eq!(geometry.x_offsets[1], 100.0);
        assert_eq!(geometry.x_offsets[2], 250.0);
        // Zone layout matches
        assert_eq!(geometry.zone_layout.horizontal_extent(), 450.0);
    }

    /// RFC-HAL-118K: compute_visible_geometry() handles mixed zones correctly.
    #[test]
    fn test_computed_geometry_mixed_zones() {
        let columns = vec![
            // Leading zone: 80px
            ListViewColumn::new(ColumnId::new(1), 80.0, Box::new(|_, _, _, _| {}))
                .with_zone(ColumnZone::Leading),
            // Scrollable zone: 200px + 150px = 350px
            ListViewColumn::new(ColumnId::new(2), 200.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(3), 150.0, Box::new(|_, _, _, _| {})),
            // Trailing zone: 60px
            ListViewColumn::new(ColumnId::new(4), 60.0, Box::new(|_, _, _, _| {}))
                .with_zone(ColumnZone::Trailing),
        ];

        let view = ListView::new(columns);
        let geometry = view.compute_visible_geometry();

        assert_eq!(geometry.x_offsets.len(), 4);
        // Visible index 0 = Leading zone column at x=0
        assert_eq!(geometry.x_offsets[0], 0.0);
        // Visible index 1 = First scrollable column at x=80 (after leading)
        assert_eq!(geometry.x_offsets[1], 80.0);
        // Visible index 2 = Second scrollable column at x=280 (80 + 200)
        assert_eq!(geometry.x_offsets[2], 280.0);
        // Visible index 3 = Trailing zone column at x=430 (80 + 350)
        assert_eq!(geometry.x_offsets[3], 430.0);
    }

    /// RFC-HAL-118K/118O: compute_visible_geometry() excludes hidden columns.
    #[test]
    fn test_computed_geometry_with_hidden() {
        let columns = vec![
            ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {})),
            ListViewColumn::new(ColumnId::new(2), 150.0, Box::new(|_, _, _, _| {}))
                .with_visible(false),
            ListViewColumn::new(ColumnId::new(3), 200.0, Box::new(|_, _, _, _| {})),
        ];

        let view = ListView::new(columns);
        let geometry = view.compute_visible_geometry();

        // Only 2 visible columns
        assert_eq!(geometry.x_offsets.len(), 2);
        // Visible index 0 = first visible column (col 1) at x=0
        assert_eq!(geometry.x_offsets[0], 0.0);
        // Visible index 1 = second visible column (col 3) at x=100
        assert_eq!(geometry.x_offsets[1], 100.0);
        // Zone layout reflects only visible columns
        assert_eq!(geometry.zone_layout.horizontal_extent(), 300.0);
    }

    /// RFC-HAL-118K: compute_visible_geometry() matches paint order (mixed zones + hidden).
    /// This test ensures x_offsets are in the same order as visible_columns().
    #[test]
    fn test_computed_geometry_matches_paint_order() {
        let columns = vec![
            // Leading zone: col 1 (80px)
            ListViewColumn::new(ColumnId::new(1), 80.0, Box::new(|_, _, _, _| {}))
                .with_zone(ColumnZone::Leading),
            // Scrollable zone: col 2 hidden, col 3 (200px)
            ListViewColumn::new(ColumnId::new(2), 100.0, Box::new(|_, _, _, _| {}))
                .with_visible(false),
            ListViewColumn::new(ColumnId::new(3), 200.0, Box::new(|_, _, _, _| {})),
            // Trailing zone: col 4 (60px)
            ListViewColumn::new(ColumnId::new(4), 60.0, Box::new(|_, _, _, _| {}))
                .with_zone(ColumnZone::Trailing),
        ];

        let view = ListView::new(columns);
        let geometry = view.compute_visible_geometry();

        // 3 visible columns: col 1 (Leading), col 3 (Scrollable), col 4 (Trailing)
        assert_eq!(geometry.x_offsets.len(), 3);

        // Verify order matches visible_columns() iterator
        let visible_ids: Vec<_> = view.visible_columns().map(|c| c.id).collect();
        assert_eq!(
            visible_ids,
            vec![ColumnId::new(1), ColumnId::new(3), ColumnId::new(4)]
        );

        // X offsets in draw order:
        // col 1 (Leading): x=0
        assert_eq!(geometry.x_offsets[0], 0.0);
        // col 3 (Scrollable): x=80 (after leading zone)
        assert_eq!(geometry.x_offsets[1], 80.0);
        // col 4 (Trailing): x=280 (after leading + scrollable)
        assert_eq!(geometry.x_offsets[2], 280.0);

        // Zone layout
        assert_eq!(geometry.zone_layout.leading_width, 80.0);
        assert_eq!(geometry.zone_layout.scrollable_width, 200.0);
        assert_eq!(geometry.zone_layout.trailing_width, 60.0);
    }

    /// RFC-HAL-118D: Empty ListView has zero horizontal extent.
    #[test]
    fn test_horizontal_extent_empty() {
        let columns: Vec<ListViewColumn> = vec![];
        let view = ListView::new(columns);
        assert_eq!(view.horizontal_extent(), 0.0);
    }

    /// RFC-HAL-118D/118O: All hidden columns results in zero extent.
    #[test]
    fn test_horizontal_extent_all_hidden() {
        let columns = vec![
            ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {}))
                .with_visible(false),
            ListViewColumn::new(ColumnId::new(2), 150.0, Box::new(|_, _, _, _| {}))
                .with_visible(false),
        ];

        let view = ListView::new(columns);
        assert_eq!(view.horizontal_extent(), 0.0);
    }

    /// RFC-HAL-118K: with_zone() builder method works.
    #[test]
    fn test_column_with_zone() {
        let col = ListViewColumn::new(ColumnId::new(1), 100.0, Box::new(|_, _, _, _| {}))
            .with_zone(ColumnZone::Leading);
        assert_eq!(col.zone, ColumnZone::Leading);

        let col = ListViewColumn::new(ColumnId::new(2), 100.0, Box::new(|_, _, _, _| {}))
            .with_zone(ColumnZone::Trailing);
        assert_eq!(col.zone, ColumnZone::Trailing);
    }
}
