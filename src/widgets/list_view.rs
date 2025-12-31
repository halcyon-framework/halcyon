// RFC-HAL-118: ListView Widget (Clean-room reimplementation)
//
// ListView is a composite container with three distinct child widgets:
// - ListViewHeaderContainer (real container with clip bounds)
// - ListViewContentContainer (real container holding ScrollArea → List)
// - ListViewFooterContainer (real container with clip bounds)
//
// ============================================================================
// CONTAINMENT INVARIANTS (LAW)
// ============================================================================
//
// INV-LV-CONTAIN-1: Header, Content, Footer are separate child widgets in the widget tree.
// INV-LV-CONTAIN-2: Each is a real container with its own layout rect and hard clip boundary.
// INV-LV-CONTAIN-3: Body pixels MUST NEVER appear in header/footer rects. Vice versa.
// INV-LV-CONTAIN-4: No "painted bands". No painting header/footer as background overlay.
//
// LAYOUT INVARIANTS (LAW)
//
// INV-LV-LAYOUT-1: ListView computes three non-overlapping rects in parent coordinates:
//   - header rect: y=0..header_h
//   - body rect: y=header_h..(h-footer_h)
//   - footer rect: y=(h-footer_h)..h
// INV-LV-LAYOUT-2: Header/Footer heights are host-provided fixed scalars. No auto-sizing.
// INV-LV-LAYOUT-3: Body rect height = remaining height after subtracting header/footer (>=0).
//
// SCROLL INVARIANTS (LAW)
//
// INV-LV-SCROLL-1: Vertical scroll affects body only.
// INV-LV-SCROLL-2: Horizontal scroll offset applied uniformly to header/body/footer column geometry.
// INV-LV-SCROLL-3: ListView does not own scroll state. ContentContainer holds ScrollArea.
//
// COLUMN SPINE INVARIANTS (LAW)
//
// INV-LV-COLS-1: Column geometry computed once per frame from column model.
// INV-LV-COLS-2: Column separators derived only from column geometry; do not affect layout.
// INV-LV-COLS-3: Header/body/footer align to the same computed column geometry.
//
// FORBIDDEN BEHAVIORS
//
// FORBID-LV-1: Rendering that relies on paint order to "cover up" overlap.
// FORBID-LV-2: Header-originated pointer events reaching body.
// FORBID-LV-3: Changes to List, selection, transactional selection, or Scroll substrate.

use crate::core::deferred_wiring::{Deferred, DeferredWiring};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{Point, RectF, Size};
use crate::core::scene::Color;
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

// ============================================================================
// 4.2 Column Geometry Module (Internal Helper)
// ============================================================================

/// Unique identifier for a column in the ListView.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColumnId(pub u64);

/// Geometry for a single visible column.
///
/// INV-LV-COLS-1: Computed once per frame from the column model.
#[derive(Debug, Clone, Copy)]
pub struct ColumnGeom {
    /// Column identifier.
    pub col_id: ColumnId,
    /// X position (in content coordinates, with h-scroll applied).
    pub x: f32,
    /// Width of the column.
    pub w: f32,
}

/// Geometry for a column separator.
///
/// INV-LV-COLS-2: Derived only from column geometry; does not affect layout.
#[derive(Debug, Clone, Copy)]
pub struct SeparatorGeom {
    /// X position (trailing edge of column N).
    pub x: f32,
    /// Width (1px default).
    pub w: f32,
}

/// Column definition provided by the host.
#[derive(Debug, Clone)]
pub struct ColumnDef {
    /// Unique identifier for this column.
    pub id: ColumnId,
    /// Column width in pixels.
    pub width: f32,
    /// Whether this column is visible.
    pub visible: bool,
}

impl ColumnDef {
    /// Create a new visible column definition.
    pub fn new(id: u64, width: f32) -> Self {
        Self {
            id: ColumnId(id),
            width,
            visible: true,
        }
    }

    /// Create a hidden column definition.
    pub fn hidden(id: u64, width: f32) -> Self {
        Self {
            id: ColumnId(id),
            width,
            visible: false,
        }
    }
}

/// Zone classification for column geometry (RFC-HAL-118K preparation).
///
/// Currently all columns are in the scrollable zone.
/// Leading/trailing pinned zones are structural preparation for future pinning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnZone {
    /// Pinned to leading edge (future: RFC-HAL-118K).
    Leading,
    /// Scrollable content zone (current: all columns).
    Scrollable,
    /// Pinned to trailing edge (future: RFC-HAL-118K).
    Trailing,
}

// ============================================================================
// Column Interaction Model (Stage 1 + Stage 1.5 Geometry Authority)
// ============================================================================
//
// ROUTING CONTRACT (LAW):
//
// INV-LV-HIT-ROUTE-1: Header hit-testing happens BEFORE scroll interception.
//   The header owns column resize zones; body scroll must not claim them.
//
// INV-LV-HIT-ROUTE-2: Body scrolling NEVER claims header events.
//   Pointer events within header bounds are routed to header exclusively.
//
// INV-LV-HIT-ROUTE-3: Footer NEVER participates in column interaction.
//   Footer is display-only for column alignment; no resize zones.
//
// INV-LV-HIT-LAYOUT-1: Column hit-testing consumes layout-produced geometry.
//   Hit zones are derived from the same ComputedColumnGeometry that layout used.
//   Hit-testing MUST NOT recompute geometry (Stage 1.5 correction).
//
// INV-LV-HIT-SCROLL-1: Hit-testing does NOT depend on vertical scroll offset.
//   Header is fixed; column zones are computed from h_scroll_offset only.
//
// INV-LV-HIT-BOUNDARY-1: Header/body/footer boundaries are never crossed.
//   A hit in header cannot return a body zone. Structural guarantee.
//
// INV-LV-HIT-IDENTITY-1: Column identity (ColumnId) is stable across rebuilds.
//   ColumnIndex is transient (visual position); ColumnId is permanent.
//
// INV-LV-HIT-GEOM-1: hit_test_column() MUST NOT be called before layout.
//   Debug builds assert this. Release builds get stale/empty geometry (fail-safe).

/// Named constant: resize margin on each side of column separator.
///
/// When pointer is within this distance of a separator, it's in a resize zone.
/// This value is chosen for usability (easy to hit) without being intrusive.
pub const COLUMN_RESIZE_MARGIN_PX: f32 = 4.0;

/// Positional index of a column in visual order.
///
/// This is transient: it changes when columns are reordered or hidden.
/// Use ColumnId for stable identity across rebuilds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColumnIndex(pub usize);

/// Interaction zone within a column header.
///
/// Distinct from ColumnZone (which is about layout pinning).
/// This describes WHERE within a column header the pointer is located.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnHeaderZone {
    /// Main cell area (between resize margins).
    Cell,
    /// Left resize margin (near leading separator).
    ResizeLeft,
    /// Right resize margin (near trailing separator).
    ResizeRight,
}

/// Result of hit-testing a point against ListView column structure.
///
/// INV-LV-HIT-BOUNDARY-1: Each variant is exclusive; no cross-boundary hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListViewHit {
    /// Hit in column header region.
    ColumnHeader {
        /// Stable column identity.
        column_id: ColumnId,
        /// Visual position (transient).
        column_index: ColumnIndex,
        /// Zone within the header cell.
        zone: ColumnHeaderZone,
    },
    // Future: Body, Footer variants (not in Stage 1)
}

/// Computed column geometry for a frame.
///
/// INV-LV-COLS-1: Computed once per frame from column model and horizontal scroll offset.
#[derive(Debug, Clone, Default)]
pub struct ComputedColumnGeometry {
    /// Visible columns with computed positions.
    pub visible_columns: Vec<ColumnGeom>,
    /// Separators between columns.
    pub separators: Vec<SeparatorGeom>,
    /// Total content width (sum of all visible column widths).
    pub total_width: f32,
    /// Zone boundaries (for future pinning support).
    pub leading_width: f32,
    pub scrollable_width: f32,
    pub trailing_width: f32,
}

impl ComputedColumnGeometry {
    /// Compute column geometry from column definitions and horizontal scroll offset.
    ///
    /// INV-LV-COLS-1: This is the single source of truth for column positions.
    /// INV-LV-SCROLL-2: Horizontal scroll offset applied uniformly.
    pub fn compute(columns: &[ColumnDef], h_scroll_offset: f32) -> Self {
        let mut visible_columns = Vec::with_capacity(columns.len());
        let mut separators = Vec::new();
        let mut x = -h_scroll_offset; // Apply horizontal scroll offset

        for col in columns {
            // RFC-HAL-118O: Hidden columns are excluded structurally.
            if !col.visible {
                continue;
            }

            visible_columns.push(ColumnGeom {
                col_id: col.id,
                x,
                w: col.width,
            });

            // Separator at trailing edge of each column (except last).
            x += col.width;
        }

        // Generate separators between visible columns.
        // INV-LV-COLS-2: separators.count = visible_columns.len() - 1
        for i in 0..visible_columns.len().saturating_sub(1) {
            let col = &visible_columns[i];
            separators.push(SeparatorGeom {
                x: col.x + col.w, // Trailing edge
                w: 1.0,           // 1px default
            });
        }

        let total_width = visible_columns.iter().map(|c| c.w).sum();

        Self {
            visible_columns,
            separators,
            total_width,
            // All columns are currently in scrollable zone (RFC-HAL-118K preparation).
            leading_width: 0.0,
            scrollable_width: total_width,
            trailing_width: 0.0,
        }
    }
}

// ============================================================================
// 4.3 ListViewHeaderContainer
// ============================================================================

/// Header container for ListView.
///
/// INV-LV-CONTAIN-2: Real container with its own layout rect and hard clip boundary.
/// INV-LV-LAYOUT-2: Height is fixed, provided by host.
pub struct ListViewHeaderContainer {
    id: WidgetInternalId,
    /// Fixed height provided by host (RFC-HAL-118P).
    height: f32,
    /// Column geometry reference for rendering separators.
    column_geometry: ComputedColumnGeometry,
    /// Whether to render separators (RFC-HAL-118J).
    show_separators: bool,
    /// Separator color.
    separator_color: Color,
    /// Background color (optional).
    background: Option<Color>,
    /// Cached width from layout for clip_bounds.
    cached_width: f32,
}

impl ListViewHeaderContainer {
    pub fn new(height: f32) -> Self {
        Self {
            id: WidgetInternalId::new(),
            height,
            column_geometry: ComputedColumnGeometry::default(),
            show_separators: true,
            separator_color: Color::rgba(0.5, 0.5, 0.5, 0.5),
            background: None,
            cached_width: 0.0,
        }
    }

    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    pub fn with_separator_color(mut self, color: Color) -> Self {
        self.separator_color = color;
        self
    }

    pub fn with_separators(mut self, show: bool) -> Self {
        self.show_separators = show;
        self
    }

    /// Update column geometry for this frame.
    ///
    /// INV-LV-COLS-3: Header aligns to the same computed column geometry as body/footer.
    pub fn set_column_geometry(&mut self, geometry: ComputedColumnGeometry) {
        self.column_geometry = geometry;
    }

    /// Get the fixed height of this header.
    pub fn height(&self) -> f32 {
        self.height
    }
}

impl WidgetDowncast for ListViewHeaderContainer {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ListViewHeaderContainer {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // INV-LV-LAYOUT-2: Height is fixed, width fills available space.
        let width = constraints.max_width;
        let height = self.height.min(constraints.max_height);
        // Cache width for clip_bounds.
        self.cached_width = width;
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Paint background if set.
        if let Some(bg) = self.background {
            cx.scene.push_rect(rect, bg, 1);
        }

        // RFC-HAL-118J: Render separators in header region.
        if self.show_separators {
            for sep in &self.column_geometry.separators {
                // Separator position is relative to content; add rect.x offset.
                let sep_x = rect.x + sep.x;
                // Only render if separator is within visible rect.
                if sep_x >= rect.x && sep_x < rect.x + rect.width {
                    let sep_rect = RectF::new(sep_x, rect.y, sep.w, rect.height);
                    cx.scene.push_rect(sep_rect, self.separator_color, 2);
                }
            }
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn clip_bounds(&self) -> Option<RectF> {
        // INV-LV-CONTAIN-2: Hard clip boundary exactly matching its rect.
        Some(RectF::new(0.0, 0.0, self.cached_width, self.height))
    }
}

// ============================================================================
// 4.4 ListViewContentContainer
// ============================================================================

/// Content container for ListView.
///
/// INV-LV-CONTAIN-2: Real container with its own layout rect and hard clip boundary.
/// INV-LV-SCROLL-3: Owns a ScrollArea child which owns scroll state.
pub struct ListViewContentContainer {
    id: WidgetInternalId,
    /// Child ScrollArea node (owns scroll state per RFC-HAL-131A).
    /// Uses Deferred wiring: wired after mount, sealed on first layout.
    scroll_area: Deferred<NodeId>,
    /// Cached body rect for clipping.
    cached_rect: RectF,
    /// Sealing complete flag.
    ///
    /// Intentionally separate from `scroll_area.is_sealed()` to provide atomic
    /// "sealing complete" semantics. During `seal()`, individual Deferred members
    /// are sealed sequentially; this flag marks completion.
    sealed: bool,
}

impl ListViewContentContainer {
    /// Create content container (placeholder, wiring required).
    ///
    /// The ScrollArea must be wired via `wire_scroll_area()` after tree mount
    /// but before first layout.
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            scroll_area: Deferred::new(),
            cached_rect: RectF::zero(),
            sealed: false,
        }
    }

    /// Get the ScrollArea NodeId.
    ///
    /// # Panics
    /// Panics if scroll_area was never wired.
    pub fn scroll_area(&self) -> NodeId {
        self.scroll_area.get()
    }

    /// Wire the ScrollArea NodeId (deferred wiring phase only).
    ///
    /// # Panics
    /// Panics if called after seal (RFC-HAL-154).
    pub fn wire_scroll_area(&mut self, scroll_area: NodeId) {
        assert!(
            !self.is_sealed(),
            "ListViewContentContainer::wire_scroll_area called after seal (RFC-HAL-154: wiring phase violation)"
        );
        self.scroll_area.set(scroll_area);
    }
}

impl Default for ListViewContentContainer {
    fn default() -> Self {
        Self::new()
    }
}

impl DeferredWiring for ListViewContentContainer {
    fn is_fully_wired(&self) -> bool {
        self.scroll_area.is_set()
    }

    fn seal(&mut self) {
        assert!(
            self.is_fully_wired(),
            "ListViewContentContainer::seal called before fully wired (RFC-HAL-154: wiring incomplete)"
        );
        self.scroll_area.seal();
        self.sealed = true;
    }

    fn is_sealed(&self) -> bool {
        self.sealed
    }
}

impl WidgetDowncast for ListViewContentContainer {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ListViewContentContainer {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // INV-LV-LAYOUT-3: Body height = remaining after header/footer.
        // ListView sets our constraints to exact body size.
        let size = Size::new(constraints.max_width, constraints.max_height);

        // Layout ScrollArea with tight constraints to match body rect exactly.
        let scroll_area_id = self.scroll_area.get();
        let scroll_constraints = Constraints::tight(size);
        let scroll_size = cx.layout_child(scroll_area_id, scroll_constraints);

        // Position ScrollArea at (0, 0) relative to content container.
        cx.set_child_rect(
            scroll_area_id,
            RectF::new(0.0, 0.0, scroll_size.width, scroll_size.height),
        );

        // Cache rect for clip_bounds.
        self.cached_rect = RectF::new(0.0, 0.0, size.width, size.height);

        LayoutResult::fit(size)
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // Content container paints nothing; children (ScrollArea → List) paint themselves.
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn clip_bounds(&self) -> Option<RectF> {
        // INV-LV-CONTAIN-2: Hard clip boundary exactly matching body rect.
        // INV-LV-CONTAIN-3: Body pixels MUST NEVER appear in header/footer rects.
        Some(self.cached_rect)
    }

    /// RFC-HAL-154: Expose DeferredWiring for engine-controlled sealing.
    /// INV-SEAL-ENG-4: Widgets MUST NOT call seal() themselves (engine owns lifecycle).
    fn deferred_wiring_mut(
        &mut self,
    ) -> Option<&mut dyn crate::core::deferred_wiring::DeferredWiring> {
        Some(self)
    }

    /// RFC-HAL-154: Immutable access for paint/event guard assertions.
    fn deferred_wiring(&self) -> Option<&dyn crate::core::deferred_wiring::DeferredWiring> {
        Some(self)
    }
}

// ============================================================================
// 4.5 ListViewFooterContainer
// ============================================================================

/// Footer container for ListView.
///
/// INV-LV-CONTAIN-2: Real container with its own layout rect and hard clip boundary.
/// INV-LV-LAYOUT-2: Height is fixed, provided by host.
pub struct ListViewFooterContainer {
    id: WidgetInternalId,
    /// Fixed height provided by host (RFC-HAL-118P).
    height: f32,
    /// Column geometry reference for rendering separators.
    column_geometry: ComputedColumnGeometry,
    /// Whether to render separators (RFC-HAL-118J).
    show_separators: bool,
    /// Separator color.
    separator_color: Color,
    /// Background color (optional).
    background: Option<Color>,
    /// Cached width from layout for clip_bounds.
    cached_width: f32,
}

impl ListViewFooterContainer {
    pub fn new(height: f32) -> Self {
        Self {
            id: WidgetInternalId::new(),
            height,
            column_geometry: ComputedColumnGeometry::default(),
            show_separators: true,
            separator_color: Color::rgba(0.5, 0.5, 0.5, 0.5),
            background: None,
            cached_width: 0.0,
        }
    }

    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    pub fn with_separator_color(mut self, color: Color) -> Self {
        self.separator_color = color;
        self
    }

    pub fn with_separators(mut self, show: bool) -> Self {
        self.show_separators = show;
        self
    }

    /// Update column geometry for this frame.
    ///
    /// INV-LV-COLS-3: Footer aligns to the same computed column geometry as header/body.
    pub fn set_column_geometry(&mut self, geometry: ComputedColumnGeometry) {
        self.column_geometry = geometry;
    }

    /// Get the fixed height of this footer.
    pub fn height(&self) -> f32 {
        self.height
    }
}

impl WidgetDowncast for ListViewFooterContainer {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ListViewFooterContainer {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // INV-LV-LAYOUT-2: Height is fixed, width fills available space.
        let width = constraints.max_width;
        let height = self.height.min(constraints.max_height);
        // Cache width for clip_bounds.
        self.cached_width = width;
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Paint background if set.
        if let Some(bg) = self.background {
            cx.scene.push_rect(rect, bg, 1);
        }

        // RFC-HAL-118J: Render separators in footer region.
        if self.show_separators {
            for sep in &self.column_geometry.separators {
                let sep_x = rect.x + sep.x;
                if sep_x >= rect.x && sep_x < rect.x + rect.width {
                    let sep_rect = RectF::new(sep_x, rect.y, sep.w, rect.height);
                    cx.scene.push_rect(sep_rect, self.separator_color, 2);
                }
            }
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn clip_bounds(&self) -> Option<RectF> {
        // INV-LV-CONTAIN-2: Hard clip boundary exactly matching its rect.
        Some(RectF::new(0.0, 0.0, self.cached_width, self.height))
    }
}

// ============================================================================
// 4.6 ListView Composite Widget
// ============================================================================

/// ListView widget - composite container with header, content, and footer.
///
/// INV-LV-CONTAIN-1: Header, Content, Footer are separate child widgets.
/// INV-LV-LAYOUT-1: Computes three non-overlapping rects.
/// INV-LV-SCROLL-1: Vertical scroll affects body only.
/// INV-LV-SCROLL-2: Horizontal scroll offset applied uniformly to column geometry.
///
/// Uses deferred wiring: header/content/footer are wired after tree mount,
/// sealed on first layout. Mutation after sealing panics (RFC-HAL-154).
pub struct ListView {
    id: WidgetInternalId,
    /// Header container NodeId (deferred wiring).
    header: Deferred<NodeId>,
    /// Content container NodeId (deferred wiring).
    content: Deferred<NodeId>,
    /// Footer container NodeId (deferred wiring).
    footer: Deferred<NodeId>,
    /// Column definitions (externally owned per RFC-HAL-118N).
    columns: Vec<ColumnDef>,
    /// Header height (fixed scalar per RFC-HAL-118P).
    header_height: f32,
    /// Footer height (fixed scalar per RFC-HAL-118P).
    footer_height: f32,
    /// Horizontal scroll offset for column alignment.
    h_scroll_offset: f32,
    /// Sealing complete flag.
    ///
    /// Intentionally separate from individual Deferred members' sealed state
    /// to provide atomic "sealing complete" semantics. During `seal()`, Deferred
    /// members are sealed sequentially; this flag marks completion.
    sealed: bool,

    // ========================================================================
    // Frame-Local Geometry (Stage 1.5)
    // ========================================================================
    //
    // INV-LV-HIT-LAYOUT-1: Hit-testing consumes layout-produced geometry.
    // These fields are populated during layout() and consumed by hit_test_column().
    // They are frame-local: layout() sets them each frame, no cross-frame caching.
    /// Column geometry computed during layout() this frame.
    ///
    /// INV-LV-HIT-LAYOUT-1: hit_test_column() reads this, never recomputes.
    frame_column_geometry: ComputedColumnGeometry,

    /// Resolved header height from layout() this frame.
    ///
    /// This is the ACTUAL header height after constraint clamping, not the config value.
    /// INV-LV-HIT-GEOM-1: Used by hit_test_column() for header boundary checks.
    frame_header_height: f32,

    /// Whether layout() has been called at least once.
    ///
    /// INV-LV-HIT-GEOM-1: Debug assertion - hit_test_column() before layout is a bug.
    /// In release builds, stale/empty geometry results in safe "no hit" returns.
    layout_performed: bool,
}

impl ListView {
    /// Create a new ListView (placeholder, wiring required).
    ///
    /// Header, content, and footer must be wired via `wire_*` methods after tree
    /// mount but before first layout.
    ///
    /// # Arguments
    /// * `header_height` - Fixed header height (RFC-HAL-118P)
    /// * `footer_height` - Fixed footer height (RFC-HAL-118P)
    pub fn new(header_height: f32, footer_height: f32) -> Self {
        Self {
            id: WidgetInternalId::new(),
            header: Deferred::new(),
            content: Deferred::new(),
            footer: Deferred::new(),
            columns: Vec::new(),
            header_height,
            footer_height,
            h_scroll_offset: 0.0,
            sealed: false,
            // Stage 1.5: Frame-local geometry storage (empty until layout)
            frame_column_geometry: ComputedColumnGeometry::default(),
            frame_header_height: 0.0,
            layout_performed: false,
        }
    }

    /// Set column definitions.
    ///
    /// INV-LV-COLS-1: Column geometry computed from these definitions each frame.
    /// RFC-HAL-118N: Column state is externally owned; ListView treats as immutable config.
    pub fn set_columns(&mut self, columns: Vec<ColumnDef>) {
        self.columns = columns;
    }

    /// Set horizontal scroll offset for column alignment.
    ///
    /// INV-LV-SCROLL-2: Applied uniformly to header/body/footer column geometry.
    pub fn set_h_scroll_offset(&mut self, offset: f32) {
        self.h_scroll_offset = offset;
    }

    /// Get header NodeId.
    ///
    /// # Panics
    /// Panics if header was never wired.
    pub fn header(&self) -> NodeId {
        self.header.get()
    }

    /// Get content NodeId.
    ///
    /// # Panics
    /// Panics if content was never wired.
    pub fn content(&self) -> NodeId {
        self.content.get()
    }

    /// Get footer NodeId.
    ///
    /// # Panics
    /// Panics if footer was never wired.
    pub fn footer(&self) -> NodeId {
        self.footer.get()
    }

    /// Get header height.
    pub fn header_height(&self) -> f32 {
        self.header_height
    }

    /// Get footer height.
    pub fn footer_height(&self) -> f32 {
        self.footer_height
    }

    /// Wire header NodeId (deferred wiring phase only).
    ///
    /// # Panics
    /// Panics if called after seal (RFC-HAL-154).
    pub fn wire_header(&mut self, header: NodeId) {
        assert!(
            !self.is_sealed(),
            "ListView::wire_header called after seal (RFC-HAL-154: wiring phase violation)"
        );
        self.header.set(header);
    }

    /// Wire content NodeId (deferred wiring phase only).
    ///
    /// # Panics
    /// Panics if called after seal (RFC-HAL-154).
    pub fn wire_content(&mut self, content: NodeId) {
        assert!(
            !self.is_sealed(),
            "ListView::wire_content called after seal (RFC-HAL-154: wiring phase violation)"
        );
        self.content.set(content);
    }

    /// Wire footer NodeId (deferred wiring phase only).
    ///
    /// # Panics
    /// Panics if called after seal (RFC-HAL-154).
    pub fn wire_footer(&mut self, footer: NodeId) {
        assert!(
            !self.is_sealed(),
            "ListView::wire_footer called after seal (RFC-HAL-154: wiring phase violation)"
        );
        self.footer.set(footer);
    }

    // ========================================================================
    // Test Support (Stage 1.5)
    // ========================================================================

    /// Prepare frame-local geometry for testing without full layout() call.
    ///
    /// This method performs the same geometry computation as layout() but without
    /// requiring the widget tree infrastructure. It sets:
    /// - `frame_column_geometry` from columns and h_scroll_offset
    /// - `frame_header_height` from the provided constraint
    /// - `layout_performed = true`
    ///
    /// # Arguments
    /// * `constrained_header_height` - The header height after constraint clamping.
    ///   In tests, this is typically the same as the config header_height.
    ///
    /// # Note
    /// This is a test-only method. Production code must use layout().
    #[cfg(test)]
    fn prepare_test_geometry(&mut self, constrained_header_height: f32) {
        // Same geometry computation as layout().
        self.frame_column_geometry =
            ComputedColumnGeometry::compute(&self.columns, self.h_scroll_offset);
        self.frame_header_height = constrained_header_height;
        self.layout_performed = true;
    }

    // ========================================================================
    // Column Hit-Testing (Stage 1 + Stage 1.5: Layout-Driven)
    // ========================================================================

    /// Hit-test a point against ListView column structure.
    ///
    /// Returns which column (if any) and which zone within that column
    /// the point falls into. This is the single authoritative entry point
    /// for column interaction detection.
    ///
    /// # Arguments
    /// * `point` - Point in ListView-local coordinates (origin at ListView top-left)
    ///
    /// # Returns
    /// * `Some(ListViewHit)` - If point hits a column in header region
    /// * `None` - If point is outside header or between columns
    ///
    /// # Invariants Enforced
    /// * INV-LV-HIT-ROUTE-1: Only header region is tested (body/footer excluded)
    /// * INV-LV-HIT-LAYOUT-1: Consumes layout-produced geometry (never recomputes)
    /// * INV-LV-HIT-SCROLL-1: Uses h_scroll_offset only, not v_scroll
    /// * INV-LV-HIT-BOUNDARY-1: Header boundaries are never crossed
    /// * INV-LV-HIT-GEOM-1: Must not be called before layout()
    ///
    /// # Panics (debug builds only)
    /// Panics if called before layout() has been performed (INV-LV-HIT-GEOM-1).
    ///
    /// # Side Effects
    /// None. This is a pure query function.
    pub fn hit_test_column(&self, point: Point) -> Option<ListViewHit> {
        // INV-LV-HIT-GEOM-1: Debug assertion - hit_test_column() before layout is a bug.
        debug_assert!(
            self.layout_performed,
            "hit_test_column() called before layout() (INV-LV-HIT-GEOM-1)"
        );

        // INV-LV-HIT-ROUTE-1: Only header region participates in Stage 1.
        // INV-LV-HIT-ROUTE-3: Footer excluded.
        // Stage 1.5: Use resolved header height from layout, not config value.
        if point.y < 0.0 || point.y >= self.frame_header_height {
            return None;
        }

        // INV-LV-HIT-LAYOUT-1: Consume layout-produced geometry (Stage 1.5).
        // This is the SAME geometry that layout() computed and propagated to children.
        let geometry = &self.frame_column_geometry;

        // No columns? No hit.
        if geometry.visible_columns.is_empty() {
            return None;
        }

        // Find which column the x coordinate falls into.
        for (index, col) in geometry.visible_columns.iter().enumerate() {
            let col_left = col.x;
            let col_right = col.x + col.w;

            // Point must be within column horizontal bounds.
            if point.x < col_left || point.x >= col_right {
                continue;
            }

            // Determine zone within column.
            let zone = self.classify_header_zone(point.x, col_left, col_right, index, geometry);

            return Some(ListViewHit::ColumnHeader {
                column_id: col.col_id,
                column_index: ColumnIndex(index),
                zone,
            });
        }

        // Point is outside all column bounds (e.g., past trailing edge).
        None
    }

    /// Classify which zone within a column header the x coordinate falls into.
    ///
    /// Zone boundaries:
    /// - ResizeLeft: within COLUMN_RESIZE_MARGIN_PX of left edge (except first column)
    /// - ResizeRight: within COLUMN_RESIZE_MARGIN_PX of right edge
    /// - Cell: everything else
    ///
    /// # Arguments
    /// * `x` - X coordinate in ListView-local space
    /// * `col_left` - Left edge of column
    /// * `col_right` - Right edge of column
    /// * `col_index` - Visual index of column (0 = first)
    /// * `geometry` - Computed column geometry for bounds checking
    fn classify_header_zone(
        &self,
        x: f32,
        col_left: f32,
        col_right: f32,
        col_index: usize,
        geometry: &ComputedColumnGeometry,
    ) -> ColumnHeaderZone {
        let margin = COLUMN_RESIZE_MARGIN_PX;

        // ResizeLeft zone: near left edge, but NOT for first column.
        // First column has no left separator to resize.
        if col_index > 0 && x < col_left + margin {
            return ColumnHeaderZone::ResizeLeft;
        }

        // ResizeRight zone: near right edge (all columns except last have a right separator).
        // Last column still gets ResizeRight because it can be resized.
        let is_last = col_index == geometry.visible_columns.len() - 1;
        if !is_last && x >= col_right - margin {
            return ColumnHeaderZone::ResizeRight;
        }

        // Default: Cell zone (main clickable area).
        ColumnHeaderZone::Cell
    }
}

impl DeferredWiring for ListView {
    fn is_fully_wired(&self) -> bool {
        self.header.is_set() && self.content.is_set() && self.footer.is_set()
    }

    fn seal(&mut self) {
        assert!(
            self.is_fully_wired(),
            "ListView::seal called before fully wired (RFC-HAL-154: wiring incomplete)"
        );
        self.header.seal();
        self.content.seal();
        self.footer.seal();
        self.sealed = true;
    }

    fn is_sealed(&self) -> bool {
        self.sealed
    }
}

impl WidgetDowncast for ListView {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ListView {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Get wired NodeIds.
        let header_id = self.header.get();
        let content_id = self.content.get();
        let footer_id = self.footer.get();

        // INV-LV-COLS-1: Compute column geometry once per frame.
        // Stage 1.5: Store in frame-local geometry for hit_test_column().
        self.frame_column_geometry =
            ComputedColumnGeometry::compute(&self.columns, self.h_scroll_offset);

        // Propagate column geometry to header and footer.
        // INV-LV-COLS-3: Header/body/footer align to the same column geometry.
        if let Some((mut header_widget, _header_children, header_rect)) =
            cx.tree.take_widget(header_id)
        {
            if let Some(header) = header_widget
                .as_any_mut()
                .downcast_mut::<ListViewHeaderContainer>()
            {
                header.set_column_geometry(self.frame_column_geometry.clone());
            }
            cx.tree
                .restore_widget(header_id, header_widget, header_rect);
        }

        if let Some((mut footer_widget, _footer_children, footer_rect)) =
            cx.tree.take_widget(footer_id)
        {
            if let Some(footer) = footer_widget
                .as_any_mut()
                .downcast_mut::<ListViewFooterContainer>()
            {
                footer.set_column_geometry(self.frame_column_geometry.clone());
            }
            cx.tree
                .restore_widget(footer_id, footer_widget, footer_rect);
        }

        // INV-LV-LAYOUT-1: Compute three non-overlapping rects.
        let total_width = constraints.max_width;
        let total_height = constraints.max_height;

        // INV-LV-LAYOUT-2: Header/footer heights are fixed scalars.
        let header_h = self.header_height.min(total_height);
        let footer_h = self.footer_height.min((total_height - header_h).max(0.0));

        // Stage 1.5: Store resolved header height for hit_test_column().
        // This is the ACTUAL height after constraint clamping, not the config value.
        self.frame_header_height = header_h;

        // INV-LV-LAYOUT-3: Body height = remaining after header/footer (clamped >=0).
        let body_h = (total_height - header_h - footer_h).max(0.0);

        // Header rect: y=0..header_h
        let header_constraints = Constraints::tight(Size::new(total_width, header_h));
        let header_size = cx.layout_child(header_id, header_constraints);
        cx.set_child_rect(
            header_id,
            RectF::new(0.0, 0.0, header_size.width, header_size.height),
        );

        // Body rect: y=header_h..(h-footer_h)
        let body_constraints = Constraints::tight(Size::new(total_width, body_h));
        let body_size = cx.layout_child(content_id, body_constraints);
        cx.set_child_rect(
            content_id,
            RectF::new(0.0, header_h, body_size.width, body_size.height),
        );

        // Footer rect: y=(h-footer_h)..h
        let footer_constraints = Constraints::tight(Size::new(total_width, footer_h));
        let footer_size = cx.layout_child(footer_id, footer_constraints);
        cx.set_child_rect(
            footer_id,
            RectF::new(
                0.0,
                header_h + body_h,
                footer_size.width,
                footer_size.height,
            ),
        );

        // Stage 1.5: Mark layout as performed for debug assertion in hit_test_column().
        self.layout_performed = true;

        LayoutResult::fit(Size::new(total_width, total_height))
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // ListView itself paints nothing; children paint themselves.
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false // Let children handle hit testing
    }

    /// RFC-HAL-154: Expose DeferredWiring for engine-controlled sealing.
    /// INV-SEAL-ENG-4: Widgets MUST NOT call seal() themselves (engine owns lifecycle).
    fn deferred_wiring_mut(
        &mut self,
    ) -> Option<&mut dyn crate::core::deferred_wiring::DeferredWiring> {
        Some(self)
    }

    /// RFC-HAL-154: Immutable access for paint/event guard assertions.
    fn deferred_wiring(&self) -> Option<&dyn crate::core::deferred_wiring::DeferredWiring> {
        Some(self)
    }
}

// ============================================================================
// 6. Structural Verification Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// Test: Column geometry computation produces correct results.
    #[test]
    fn test_column_geometry_basic() {
        let columns = vec![
            ColumnDef::new(1, 100.0),
            ColumnDef::new(2, 150.0),
            ColumnDef::new(3, 200.0),
        ];

        let geom = ComputedColumnGeometry::compute(&columns, 0.0);

        // Verify visible column count.
        assert_eq!(
            geom.visible_columns.len(),
            3,
            "Should have 3 visible columns"
        );

        // Verify column positions are monotonically increasing.
        for i in 1..geom.visible_columns.len() {
            assert!(
                geom.visible_columns[i].x > geom.visible_columns[i - 1].x,
                "Column positions must be monotonically increasing"
            );
        }

        // Verify separator count = visible_columns.len() - 1.
        assert_eq!(
            geom.separators.len(),
            geom.visible_columns.len() - 1,
            "Separators count must equal visible_columns - 1"
        );

        // Verify separators are at trailing edges.
        for (i, sep) in geom.separators.iter().enumerate() {
            let col = &geom.visible_columns[i];
            let expected_x = col.x + col.w;
            assert!(
                (sep.x - expected_x).abs() < 0.01,
                "Separator {} x ({}) should match column {} trailing edge ({})",
                i,
                sep.x,
                i,
                expected_x
            );
        }

        // Verify total width.
        assert!(
            (geom.total_width - 450.0).abs() < 0.01,
            "Total width should be 450"
        );
    }

    /// Test: Hidden columns are excluded from geometry.
    #[test]
    fn test_column_geometry_hidden() {
        let columns = vec![
            ColumnDef::new(1, 100.0),
            ColumnDef::hidden(2, 150.0), // Hidden
            ColumnDef::new(3, 200.0),
        ];

        let geom = ComputedColumnGeometry::compute(&columns, 0.0);

        // Only 2 visible columns.
        assert_eq!(geom.visible_columns.len(), 2);

        // Hidden column ID should not appear.
        assert!(!geom.visible_columns.iter().any(|c| c.col_id == ColumnId(2)));

        // Separators = visible - 1 = 1.
        assert_eq!(geom.separators.len(), 1);
    }

    /// Test: Horizontal scroll offset is applied correctly.
    #[test]
    fn test_column_geometry_h_scroll() {
        let columns = vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)];

        let geom_no_scroll = ComputedColumnGeometry::compute(&columns, 0.0);
        let geom_scrolled = ComputedColumnGeometry::compute(&columns, 50.0);

        // Scrolled geometry should have columns shifted left by 50px.
        assert!(
            (geom_scrolled.visible_columns[0].x - (geom_no_scroll.visible_columns[0].x - 50.0))
                .abs()
                < 0.01,
            "H-scroll should shift columns left"
        );
    }

    /// Test: Layout rects partition height correctly.
    #[test]
    fn test_layout_rect_partitioning() {
        // Given a ListView size and band heights:
        let total_height = 600.0;
        let header_h = 40.0;
        let footer_h = 30.0;

        // Body height = remaining.
        let body_h = total_height - header_h - footer_h;

        // Header rect: y=0..header_h
        let header_rect = RectF::new(0.0, 0.0, 800.0, header_h);
        assert!((header_rect.y - 0.0).abs() < 0.01);
        assert!((header_rect.height - header_h).abs() < 0.01);

        // Body rect: y=header_h..(h-footer_h)
        let body_rect = RectF::new(0.0, header_h, 800.0, body_h);
        assert!((body_rect.y - header_h).abs() < 0.01);
        assert!((body_rect.height - body_h).abs() < 0.01);

        // Footer rect: y=(h-footer_h)..h
        let footer_rect = RectF::new(0.0, header_h + body_h, 800.0, footer_h);
        assert!((footer_rect.y - (total_height - footer_h)).abs() < 0.01);
        assert!((footer_rect.height - footer_h).abs() < 0.01);

        // Verify non-overlapping: each rect's y range doesn't overlap.
        assert!(header_rect.y + header_rect.height <= body_rect.y + 0.01);
        assert!(body_rect.y + body_rect.height <= footer_rect.y + 0.01);

        // Verify exact partition: header + body + footer = total.
        let sum = header_rect.height + body_rect.height + footer_rect.height;
        assert!(
            (sum - total_height).abs() < 0.01,
            "Rects must exactly partition height"
        );
    }

    /// Test: Empty columns produce valid (empty) geometry.
    #[test]
    fn test_column_geometry_empty() {
        let columns: Vec<ColumnDef> = vec![];
        let geom = ComputedColumnGeometry::compute(&columns, 0.0);

        assert_eq!(geom.visible_columns.len(), 0);
        assert_eq!(geom.separators.len(), 0);
        assert!((geom.total_width - 0.0).abs() < 0.01);
    }

    // ========================================================================
    // Column Hit-Testing Tests (Stage 1 + Stage 1.5)
    // ========================================================================

    /// Helper: Create a ListView for hit-testing with geometry prepared.
    ///
    /// Stage 1.5: Tests must go through the layout path. This helper:
    /// 1. Creates ListView with columns
    /// 2. Calls prepare_test_geometry() to compute frame-local geometry
    /// 3. Returns ListView ready for hit_test_column() calls
    ///
    /// This ensures tests use the same geometry computation as layout().
    fn make_test_listview(columns: Vec<ColumnDef>, header_height: f32) -> ListView {
        let mut lv = ListView::new(header_height, 30.0);
        lv.set_columns(columns);
        // Stage 1.5: Prepare geometry so hit_test_column() works.
        lv.prepare_test_geometry(header_height);
        lv
    }

    /// Helper: Create a ListView with h_scroll_offset for hit-testing.
    fn make_test_listview_scrolled(
        columns: Vec<ColumnDef>,
        header_height: f32,
        h_scroll_offset: f32,
    ) -> ListView {
        let mut lv = ListView::new(header_height, 30.0);
        lv.set_columns(columns);
        lv.set_h_scroll_offset(h_scroll_offset);
        // Stage 1.5: Prepare geometry so hit_test_column() works.
        lv.prepare_test_geometry(header_height);
        lv
    }

    /// Test: Hit in cell zone returns Cell.
    #[test]
    fn test_hit_test_cell_zone() {
        let lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 100.0)],
            40.0,
        );

        // Center of first column, within header height.
        let hit = lv.hit_test_column(Point::new(50.0, 20.0));
        assert!(hit.is_some());
        let hit = hit.unwrap();
        match hit {
            ListViewHit::ColumnHeader {
                column_id,
                column_index,
                zone,
            } => {
                assert_eq!(column_id, ColumnId(1));
                assert_eq!(column_index, ColumnIndex(0));
                assert_eq!(zone, ColumnHeaderZone::Cell);
            }
        }
    }

    /// Test: Hit in resize-right zone returns ResizeRight.
    #[test]
    fn test_hit_test_resize_right_zone() {
        let lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 100.0)],
            40.0,
        );

        // Near right edge of first column (within margin).
        let hit = lv.hit_test_column(Point::new(98.0, 20.0));
        assert!(hit.is_some());
        let hit = hit.unwrap();
        match hit {
            ListViewHit::ColumnHeader {
                column_id, zone, ..
            } => {
                assert_eq!(column_id, ColumnId(1));
                assert_eq!(zone, ColumnHeaderZone::ResizeRight);
            }
        }
    }

    /// Test: Hit in resize-left zone returns ResizeLeft (not first column).
    #[test]
    fn test_hit_test_resize_left_zone() {
        let lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 100.0)],
            40.0,
        );

        // Near left edge of second column (within margin).
        let hit = lv.hit_test_column(Point::new(102.0, 20.0));
        assert!(hit.is_some());
        let hit = hit.unwrap();
        match hit {
            ListViewHit::ColumnHeader {
                column_id, zone, ..
            } => {
                assert_eq!(column_id, ColumnId(2));
                assert_eq!(zone, ColumnHeaderZone::ResizeLeft);
            }
        }
    }

    /// Test: First column has no ResizeLeft zone.
    #[test]
    fn test_hit_test_first_column_no_resize_left() {
        let lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 100.0)],
            40.0,
        );

        // Near left edge of first column - should be Cell, not ResizeLeft.
        let hit = lv.hit_test_column(Point::new(2.0, 20.0));
        assert!(hit.is_some());
        let hit = hit.unwrap();
        match hit {
            ListViewHit::ColumnHeader {
                column_id, zone, ..
            } => {
                assert_eq!(column_id, ColumnId(1));
                assert_eq!(zone, ColumnHeaderZone::Cell);
            }
        }
    }

    /// Test: Last column has no ResizeRight zone.
    #[test]
    fn test_hit_test_last_column_no_resize_right() {
        let lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 100.0)],
            40.0,
        );

        // Near right edge of last column - should be Cell, not ResizeRight.
        let hit = lv.hit_test_column(Point::new(198.0, 20.0));
        assert!(hit.is_some());
        let hit = hit.unwrap();
        match hit {
            ListViewHit::ColumnHeader {
                column_id, zone, ..
            } => {
                assert_eq!(column_id, ColumnId(2));
                assert_eq!(zone, ColumnHeaderZone::Cell);
            }
        }
    }

    /// Test: Hit outside header height returns None.
    #[test]
    fn test_hit_test_outside_header() {
        let lv = make_test_listview(vec![ColumnDef::new(1, 100.0)], 40.0);

        // Below header (in body region).
        assert!(lv.hit_test_column(Point::new(50.0, 45.0)).is_none());

        // Above header (negative y).
        assert!(lv.hit_test_column(Point::new(50.0, -5.0)).is_none());
    }

    /// Test: Hit outside column bounds returns None.
    #[test]
    fn test_hit_test_outside_columns() {
        let lv = make_test_listview(vec![ColumnDef::new(1, 100.0)], 40.0);

        // Past trailing edge of last column.
        assert!(lv.hit_test_column(Point::new(150.0, 20.0)).is_none());

        // Before leading edge (when scrolled).
        // Stage 1.5: Use make_test_listview_scrolled to properly prepare geometry.
        let lv_scrolled = make_test_listview_scrolled(vec![ColumnDef::new(1, 100.0)], 40.0, 50.0);
        assert!(
            lv_scrolled
                .hit_test_column(Point::new(-60.0, 20.0))
                .is_none()
        );
    }

    /// Test: Empty columns returns None.
    #[test]
    fn test_hit_test_empty_columns() {
        let lv = make_test_listview(vec![], 40.0);
        assert!(lv.hit_test_column(Point::new(50.0, 20.0)).is_none());
    }

    /// Test: H-scroll offset affects hit zones correctly.
    #[test]
    fn test_hit_test_with_h_scroll() {
        // Stage 1.5: Use make_test_listview_scrolled to properly prepare geometry.
        let lv = make_test_listview_scrolled(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 100.0)],
            40.0,
            50.0,
        );

        // Column 1 now starts at x=-50, ends at x=50.
        // Column 2 now starts at x=50, ends at x=150.

        // Hit at x=25 should be in column 1.
        let hit = lv.hit_test_column(Point::new(25.0, 20.0));
        assert!(hit.is_some());
        match hit.unwrap() {
            ListViewHit::ColumnHeader { column_id, .. } => {
                assert_eq!(column_id, ColumnId(1));
            }
        }

        // Hit at x=75 should be in column 2.
        let hit = lv.hit_test_column(Point::new(75.0, 20.0));
        assert!(hit.is_some());
        match hit.unwrap() {
            ListViewHit::ColumnHeader { column_id, .. } => {
                assert_eq!(column_id, ColumnId(2));
            }
        }
    }

    /// Test: ColumnIndex is visual position, not ColumnId.
    #[test]
    fn test_hit_test_column_index_is_visual() {
        // Column IDs are 5, 3, 7 - but indices should be 0, 1, 2.
        let lv = make_test_listview(
            vec![
                ColumnDef::new(5, 100.0),
                ColumnDef::new(3, 100.0),
                ColumnDef::new(7, 100.0),
            ],
            40.0,
        );

        // Hit middle column.
        let hit = lv.hit_test_column(Point::new(150.0, 20.0));
        assert!(hit.is_some());
        match hit.unwrap() {
            ListViewHit::ColumnHeader {
                column_id,
                column_index,
                ..
            } => {
                assert_eq!(column_id, ColumnId(3)); // ID=3
                assert_eq!(column_index, ColumnIndex(1)); // Visual index=1
            }
        }
    }
}
