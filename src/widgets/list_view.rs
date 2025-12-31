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

// ============================================================================
// Interaction Intent Model (Stage 5)
// ============================================================================
//
// INV-LV-INTERACT-1: Hit-testing is descriptive only.
// Interaction intent is decided centrally by resolve_interaction().
//
// FORBID-LV-INTERACT-1: External code must not infer interaction behavior
// directly from hit zones.

/// Resolved interaction intent for ListView.
///
/// This is the **only** interaction output from ListView's interaction resolver.
/// External code MUST use resolve_interaction() to get this, and MUST NOT
/// infer behavior directly from ListViewHit zones.
///
/// INV-LV-INTERACT-1: Intent is decided centrally, not by callers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListViewInteraction {
    /// No interaction at this point.
    None,
    /// Hovering over a column header cell (not resize zone).
    HoverColumnHeader {
        /// Stable column identity.
        column_id: ColumnId,
        /// Visual position (transient).
        column_index: ColumnIndex,
    },
    /// Resize interaction (either hovering resize zone or active resize).
    Resize {
        /// Column being resized.
        column_id: ColumnId,
        /// Which edge is being resized.
        edge: ResizeEdge,
    },
}

/// Cursor icons for ListView interactions.
///
/// INV-LV-INTERACT-3: Cursor semantics are derived ONLY from interaction intent.
/// This enum is returned by cursor_for_interaction() and represents the cursor
/// that should be displayed for a given interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListViewCursor {
    /// Default cursor (arrow).
    Default,
    /// Column resize cursor (horizontal resize indicator).
    ColResize,
}

// ============================================================================
// Interaction Phase Model (Stage 6)
// ============================================================================
//
// INV-LV-PHASE-1: Resize intent in Active or Drag phase SUPPRESSES all non-resize intents.
// INV-LV-PHASE-2: Hover phase is informational only — no mutation implied.
// INV-LV-PHASE-3: Capture authority belongs to ListView iff phase is Active and intent is Resize.
// FORBID-LV-PHASE-1: No phase inference from geometry alone.
//
// Phase is orthogonal to intent:
// - Intent comes from geometry (hit-testing)
// - Phase comes from pointer lifecycle (to be driven by event routing later)

/// Interaction phase for ListView pointer interactions.
///
/// Phase represents **where we are in the pointer lifecycle**, not **what** the
/// pointer is over. Phase is orthogonal to intent.
///
/// # Invariants
///
/// - INV-LV-PHASE-1: Resize intent in `Active` or `Drag` phase suppresses all non-resize intents.
/// - INV-LV-PHASE-2: `Hover` phase is informational only — no mutation implied.
/// - FORBID-LV-PHASE-1: Phase must NOT be inferred from geometry alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionPhase {
    /// Pointer is over the element but no button pressed.
    /// Informational only — no mutation, no capture.
    Hover,
    /// Button pressed but not yet moved significantly.
    /// May transition to Drag or remain Press until release.
    Press,
    /// Pointer moved while button held.
    /// Indicates active manipulation in progress.
    Drag,
    /// Interaction is fully captured and active.
    /// For resize: ListView owns pointer capture.
    Active,
}

/// Resolved interaction with both intent and phase.
///
/// Combines **spatial intent** (what the pointer is over) with **lifecycle phase**
/// (where we are in the interaction).
///
/// # Invariants
///
/// - Intent ≠ phase (orthogonal axes)
/// - Intent comes from geometry (hit-testing)
/// - Phase comes from pointer lifecycle (driven by event routing)
/// - INV-LV-PHASE-3: Capture authority belongs to ListView iff phase is `Active` and intent is `Resize`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedInteraction {
    /// Spatial intent — what the pointer is over.
    pub intent: ListViewInteraction,
    /// Lifecycle phase — where we are in the interaction.
    pub phase: InteractionPhase,
}

// ============================================================================
// Pointer Routing Directive Model (Stage 8)
// ============================================================================
//
// INV-LV-ROUTE-1: Capture is requested ONLY ONCE on transition into Active + Resize.
// INV-LV-ROUTE-2: Capture is released ONLY on transition out of Active.
// FORBID-LV-ROUTE-1: No routing decisions based on geometry or hit-testing.
// FORBID-LV-ROUTE-2: No direct calls into router or platform APIs.
//
// This model allows the router to query ListView for directives without
// ListView knowing anything about routing mechanics.

/// Directive from ListView to the pointer event router.
///
/// This is the **output** of `pointer_directive()`. The router consumes these
/// directives to manage capture lifecycle.
///
/// # Invariants
///
/// - INV-LV-ROUTE-1: `RequestCapture` emitted only once per capture session.
/// - INV-LV-ROUTE-2: `ReleaseCapture` emitted only on transition out of Active.
/// - FORBID-LV-ROUTE-1: No routing decisions based on geometry or hit-testing.
/// - FORBID-LV-ROUTE-2: No direct calls into router or platform APIs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListViewPointerDirective {
    /// ListView does not care about this pointer event.
    Ignore,
    /// ListView wants pointer capture.
    RequestCapture,
    /// ListView wants to release pointer capture.
    ReleaseCapture,
}

// ============================================================================
// Column Interaction Intent Model (Stage 11)
// ============================================================================
//
// DESIGN PRINCIPLE:
//
// Stage 11 defines *what the user intends to do with columns*, not *what actually happens*.
// Execution is deferred to later stages (router / controller / model owner).
//
// INVARIANTS:
//
// INV-LV-COL-INTENT-1: Column interaction resolution is intent-only and side-effect free.
// INV-LV-COL-INTENT-2: Column interaction does NOT reorder, resize, or mutate columns.
// INV-LV-COL-INTENT-3: DragHeader intent does not imply capture or mutation.
//
// FORBIDDEN:
//
// FORBID-LV-COL-INTENT-1: No column order or width changes in Stage 11.

/// Column-level interaction intents (Stage 11).
///
/// This enum represents **pure, declarative signals** about column header interactions.
/// It does NOT cause any mutation — it describes what the user intends to do.
///
/// # Invariants
///
/// - INV-LV-COL-INTENT-1: Resolution is side-effect free.
/// - INV-LV-COL-INTENT-2: No column mutation.
/// - INV-LV-COL-INTENT-3: DragHeader does not imply capture.
/// - FORBID-LV-COL-INTENT-1: No column order/width changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColumnInteractionIntent {
    /// No column interaction at this point.
    None,

    /// Pointer is over column header body (not resize edge).
    HoverHeader {
        /// Stable column identity.
        column_id: ColumnId,
        /// Visual position (transient).
        column_index: ColumnIndex,
    },

    /// Press on header body (potential drag/reorder candidate).
    PressHeader {
        /// Stable column identity.
        column_id: ColumnId,
        /// Visual position (transient).
        column_index: ColumnIndex,
    },

    /// Drag gesture detected on header body (intent to reorder).
    DragHeader {
        /// Stable column identity.
        column_id: ColumnId,
        /// Visual position (transient).
        column_index: ColumnIndex,
        /// Horizontal drag delta from press point.
        delta_x: f32,
    },

    /// Context/menu request (right click or equivalent).
    HeaderContext {
        /// Stable column identity.
        column_id: ColumnId,
        /// Visual position (transient).
        column_index: ColumnIndex,
    },
}

// ============================================================================
// Column Resize Interaction State Machine (Stage 2)
// ============================================================================
//
// DESIGN PRINCIPLES:
//
// 1. State only - no width mutation during drag
// 2. Pure proposal function - deterministic, no side effects
// 3. Transactional - can cancel without effect
//
// INVARIANTS:
//
// INV-LV-RESIZE-STATE-1: Resize state is explicit struct, not scattered fields.
// INV-LV-RESIZE-STATE-2: Active resize captures immutable snapshot of initial widths.
// INV-LV-RESIZE-PURE-1: compute_proposed_widths() is pure - same inputs → same outputs.
// INV-LV-RESIZE-BOUND-1: No proposed width may go below MIN_COLUMN_WIDTH_PX.
// INV-LV-RESIZE-SCOPE-1: Resize affects exactly one column width (the one being resized).
//
// FORBIDDEN:
//
// FORBID-LV-RESIZE-1: Mutating column widths during drag.
// FORBID-LV-RESIZE-2: Cross-column width redistribution.
// FORBID-LV-RESIZE-3: Closures or callbacks in resize state.

/// Minimum column width in pixels.
///
/// INV-LV-RESIZE-BOUND-1: No column may be resized below this value.
/// This prevents zero-width columns and maintains visual usability.
pub const MIN_COLUMN_WIDTH_PX: f32 = 20.0;

/// Which edge of a column is being resized.
///
/// Note: ResizeLeft means dragging the left edge of column N,
/// which actually resizes column N-1 (the column to the left).
/// ResizeRight means dragging the right edge of column N,
/// which resizes column N itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeEdge {
    /// Resizing via left edge (affects previous column).
    Left,
    /// Resizing via right edge (affects this column).
    Right,
}

/// Snapshot of column widths at resize start.
///
/// INV-LV-RESIZE-STATE-2: Immutable after creation.
/// Used to compute proposed widths from pointer delta.
#[derive(Debug, Clone)]
pub struct ColumnWidthSnapshot {
    /// Widths indexed by visual position (ColumnIndex).
    /// Only visible columns are included.
    widths: Vec<f32>,
}

impl ColumnWidthSnapshot {
    /// Create a snapshot from current visible column widths.
    pub fn capture(columns: &[ColumnDef]) -> Self {
        let widths = columns
            .iter()
            .filter(|c| c.visible)
            .map(|c| c.width)
            .collect();
        Self { widths }
    }

    /// Get width at visual index.
    pub fn get(&self, index: usize) -> Option<f32> {
        self.widths.get(index).copied()
    }

    /// Number of columns in snapshot.
    pub fn len(&self) -> usize {
        self.widths.len()
    }

    /// Whether snapshot is empty.
    pub fn is_empty(&self) -> bool {
        self.widths.is_empty()
    }
}

/// Active column resize interaction state.
///
/// INV-LV-RESIZE-STATE-1: All resize state is contained here.
/// Created when resize starts, consumed when resize ends.
#[derive(Debug, Clone)]
pub struct ResizeInteractionState {
    /// Visual index of the column being resized.
    ///
    /// For ResizeEdge::Right, this is the column whose width changes.
    /// For ResizeEdge::Left, this is the column to the RIGHT of the separator;
    /// the column that actually resizes is `target_column_index - 1`.
    pub target_column_index: ColumnIndex,

    /// Which edge initiated the resize.
    pub edge: ResizeEdge,

    /// Initial pointer X position (in ListView-local coordinates).
    pub initial_pointer_x: f32,

    /// Snapshot of all column widths at resize start.
    pub initial_widths: ColumnWidthSnapshot,
}

impl ResizeInteractionState {
    /// Create new resize state.
    ///
    /// # Arguments
    /// * `target_column_index` - Visual index of column where resize started
    /// * `edge` - Which edge (left/right) is being dragged
    /// * `initial_pointer_x` - Pointer X at drag start
    /// * `columns` - Current column definitions (for snapshot)
    pub fn new(
        target_column_index: ColumnIndex,
        edge: ResizeEdge,
        initial_pointer_x: f32,
        columns: &[ColumnDef],
    ) -> Self {
        Self {
            target_column_index,
            edge,
            initial_pointer_x,
            initial_widths: ColumnWidthSnapshot::capture(columns),
        }
    }

    /// Get the visual index of the column whose width actually changes.
    ///
    /// For ResizeRight, this is the target column.
    /// For ResizeLeft, this is the column before the target.
    pub fn resized_column_index(&self) -> Option<ColumnIndex> {
        match self.edge {
            ResizeEdge::Right => Some(self.target_column_index),
            ResizeEdge::Left => {
                // Left edge of column N resizes column N-1
                if self.target_column_index.0 > 0 {
                    Some(ColumnIndex(self.target_column_index.0 - 1))
                } else {
                    // First column has no left resize (shouldn't happen per hit-test)
                    None
                }
            }
        }
    }
}

/// Proposed column widths from a resize operation.
///
/// INV-LV-RESIZE-PURE-1: Output of pure computation, not applied state.
/// The caller decides whether to commit these widths.
#[derive(Debug, Clone)]
pub struct ProposedColumnWidths {
    /// Proposed widths indexed by visual position.
    pub widths: Vec<f32>,
    /// Index of the column that was resized.
    pub resized_index: ColumnIndex,
    /// Delta applied to the resized column.
    pub delta: f32,
    /// Whether the resize was clamped by MIN_COLUMN_WIDTH_PX.
    pub was_clamped: bool,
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

    // ========================================================================
    // Column Resize State (Stage 2 + Stage 3 + Stage 10)
    // ========================================================================
    //
    // INV-LV-RESIZE-STATE-1: Resize state is explicit struct, not scattered fields.
    // FORBID-LV-RESIZE-1: Mutating column widths during drag.
    //
    // STAGE 10 — RESIZE STATE BOUNDARY (Router-Driven Enforcement)
    //
    // INV-LV-RESIZE-BOUNDARY-1: Resize state transitions occur ONLY via explicit
    //   mutation methods: begin_resize(), update_resize_position(), cancel_resize(),
    //   commit_resize().
    //
    // INV-LV-RESIZE-BOUNDARY-2: The following methods are PURE QUERY FUNCTIONS
    //   and MUST NEVER mutate resize state:
    //     - hit_test_column()
    //     - resolve_interaction()
    //     - resolve_interaction_with_phase()
    //     - cursor_for_interaction()
    //     - wants_pointer_capture()
    //     - pointer_directive()
    //   (This is structurally guaranteed by Rust's &self signature.)
    //
    // INV-LV-RESIZE-BOUNDARY-3: EventRouter is the sole authority deciding WHEN
    //   resize begins/ends. ListView provides directives; router executes them.
    //
    // FORBID-LV-RESIZE-BOUNDARY-1: Implicit resize state recovery is forbidden.
    //   No method may silently "fix" invalid resize state.
    //
    // FORBID-LV-RESIZE-BOUNDARY-2: Geometry queries MUST NOT call resize mutation APIs.
    /// Active resize interaction, if any.
    ///
    /// None = no resize in progress.
    /// Some = resize active, contains snapshot and tracking state.
    ///
    /// State is created by begin_resize(), consumed by cancel_resize() or
    /// commit_resize().
    active_resize: Option<ResizeInteractionState>,

    /// Current pointer X position during resize.
    ///
    /// Set by begin_resize() to initial position, updated by update_resize_position()
    /// during drag. Used by commit_resize() to compute final widths.
    resize_pointer_x: f32,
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
            // Stage 2 + Stage 3: Resize interaction state
            active_resize: None,
            resize_pointer_x: 0.0,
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

    // ========================================================================
    // Column Resize Methods (Stage 2)
    // ========================================================================

    /// Check if a resize operation is currently active.
    pub fn is_resizing(&self) -> bool {
        self.active_resize.is_some()
    }

    /// Get the active resize state, if any.
    pub fn active_resize(&self) -> Option<&ResizeInteractionState> {
        self.active_resize.as_ref()
    }

    /// Begin a column resize operation.
    ///
    /// Captures the initial state (pointer position, column widths snapshot).
    /// Does NOT mutate any column widths.
    ///
    /// # Arguments
    /// * `column_index` - Visual index of the column where resize started
    /// * `edge` - Which edge (left/right) is being dragged
    /// * `pointer_x` - Initial pointer X position
    ///
    /// # Returns
    /// * `true` if resize was started
    /// * `false` if resize could not start (invalid column, already resizing)
    ///
    /// # Invariants Enforced
    /// * INV-LV-RESIZE-STATE-2: Captures immutable snapshot of initial widths
    /// * FORBID-LV-RESIZE-1: Does not mutate column widths
    pub fn begin_resize(
        &mut self,
        column_index: ColumnIndex,
        edge: ResizeEdge,
        pointer_x: f32,
    ) -> bool {
        // Already resizing? Don't start a new one.
        if self.active_resize.is_some() {
            return false;
        }

        // Validate column index.
        let visible_count = self.columns.iter().filter(|c| c.visible).count();
        if column_index.0 >= visible_count {
            return false;
        }

        // Validate edge constraints.
        match edge {
            ResizeEdge::Left => {
                // Left edge of first column cannot be resized.
                if column_index.0 == 0 {
                    return false;
                }
            }
            ResizeEdge::Right => {
                // Right edge of last column cannot be resized (no separator).
                // Actually, per Stage 1 hit-test logic, last column has no ResizeRight zone.
                // But we allow it here for flexibility - the caller controls this.
            }
        }

        // Create resize state and track initial pointer position.
        self.active_resize = Some(ResizeInteractionState::new(
            column_index,
            edge,
            pointer_x,
            &self.columns,
        ));
        self.resize_pointer_x = pointer_x;

        true
    }

    /// Compute proposed column widths from current pointer position.
    ///
    /// This is a PURE function:
    /// - Same inputs → same outputs
    /// - No side effects
    /// - Does NOT mutate column widths
    ///
    /// # Arguments
    /// * `current_pointer_x` - Current pointer X position
    ///
    /// # Returns
    /// * `Some(ProposedColumnWidths)` if resize is active
    /// * `None` if no resize is active
    ///
    /// # Invariants Enforced
    /// * INV-LV-RESIZE-PURE-1: Pure computation, no side effects
    /// * INV-LV-RESIZE-BOUND-1: Width clamped to MIN_COLUMN_WIDTH_PX
    /// * INV-LV-RESIZE-SCOPE-1: Only one column width changes
    pub fn compute_proposed_widths(&self, current_pointer_x: f32) -> Option<ProposedColumnWidths> {
        let state = self.active_resize.as_ref()?;

        // Compute delta from initial position.
        let delta = current_pointer_x - state.initial_pointer_x;

        // Get the column index that actually changes.
        let resized_index = state.resized_column_index()?;

        // Get initial width of the column being resized.
        let initial_width = state.initial_widths.get(resized_index.0)?;

        // Compute new width with clamping.
        // For right edge: positive delta increases width.
        // For left edge: positive delta (moving right) decreases width of left column.
        let width_delta = match state.edge {
            ResizeEdge::Right => delta,
            ResizeEdge::Left => -delta, // Inverted: moving right shrinks the left column
        };

        let proposed_width = initial_width + width_delta;
        let clamped_width = proposed_width.max(MIN_COLUMN_WIDTH_PX);
        let was_clamped = clamped_width != proposed_width;

        // Compute actual delta after clamping.
        let actual_delta = clamped_width - initial_width;

        // Build proposed widths array (copy initial, modify one).
        let mut widths: Vec<f32> = (0..state.initial_widths.len())
            .map(|i| state.initial_widths.get(i).unwrap_or(0.0))
            .collect();

        widths[resized_index.0] = clamped_width;

        Some(ProposedColumnWidths {
            widths,
            resized_index,
            delta: actual_delta,
            was_clamped,
        })
    }

    /// Cancel the active resize operation without applying changes.
    ///
    /// # Invariants Enforced
    /// * FORBID-LV-RESIZE-1: Column widths remain unchanged
    pub fn cancel_resize(&mut self) {
        self.active_resize = None;
    }

    // ========================================================================
    // Column Resize Commit (Stage 3)
    // ========================================================================
    //
    // INVARIANTS:
    //
    // INV-LV-RESIZE-COMMIT-1: Commit mutates column model, not geometry.
    //   Width is written to self.columns[idx].width, not to ComputedColumnGeometry.
    //   Geometry refresh happens via subsequent layout pass.
    //
    // INV-LV-RESIZE-COMMIT-2: Commit clears resize state atomically.
    //   active_resize is consumed in a single operation (Option::take).
    //   No partial state can exist after commit.
    //
    // INV-LV-RESIZE-COMMIT-3: Commit invalidates layout exactly once.
    //   layout_performed is set to false, triggering geometry recomputation.
    //
    // FORBIDDEN:
    //
    // FORBID-LV-RESIZE-COMMIT-1: Commit without active resize.
    //   commit_resize() returns false if no resize is active.
    //
    // FORBID-LV-RESIZE-COMMIT-2: Mutating more than one column.
    //   Exactly one column width is modified per commit.

    // ========================================================================
    // Resize → Layout → Geometry Reconciliation (Stage 4)
    // ========================================================================
    //
    // INVARIANTS:
    //
    // INV-LV-RESIZE-LAYOUT-1: After commit_resize(), the NEXT layout():
    //   - Recomputes ComputedColumnGeometry exactly once
    //   - Stores it in frame_column_geometry
    //   - Propagates it to header, body, and footer atomically
    //
    // INV-LV-RESIZE-LAYOUT-2: No consumer (hit-testing, paint, child widgets)
    //   may observe:
    //   - Stale geometry
    //   - Partially-updated geometry
    //   Access to frame_column_geometry MUST be guarded by layout_performed check.
    //
    // FORBID-LV-RESIZE-LAYOUT-1: Geometry recomputation outside layout() is forbidden.
    //   ComputedColumnGeometry::compute() is called ONLY in layout().
    //   (Stage 1.5 rule remains intact.)
    //
    // INV-LV-RESIZE-SCROLL-1: Resize MUST NOT mutate:
    //   - h_scroll_offset
    //   - vertical scroll state (directly or indirectly)
    //   Scroll state is orthogonal to column widths.

    /// Get computed column geometry with layout guard.
    ///
    /// INV-LV-RESIZE-LAYOUT-2: Access to geometry is guarded by layout_performed check.
    /// This method ensures no consumer observes stale or partially-updated geometry.
    ///
    /// # Returns
    /// Reference to the computed column geometry from the last layout pass.
    ///
    /// # Panics (debug builds only)
    /// Panics if called before layout() has been performed.
    /// In release builds, returns stale/empty geometry (fail-safe).
    pub fn column_geometry(&self) -> &ComputedColumnGeometry {
        // INV-LV-RESIZE-LAYOUT-2: Guard against stale geometry access.
        debug_assert!(
            self.layout_performed,
            "column_geometry() called before layout() (INV-LV-RESIZE-LAYOUT-2)"
        );
        &self.frame_column_geometry
    }

    /// Check if layout has been performed.
    ///
    /// Returns true if geometry is valid and safe to access.
    /// Consumers should check this before accessing column_geometry() in
    /// scenarios where layout may not have run yet.
    pub fn is_layout_performed(&self) -> bool {
        self.layout_performed
    }

    /// Get the current horizontal scroll offset.
    ///
    /// INV-LV-RESIZE-SCROLL-1: This value is NOT affected by resize operations.
    pub fn h_scroll_offset(&self) -> f32 {
        self.h_scroll_offset
    }

    /// Update the current pointer position during resize.
    ///
    /// Call this during drag to track the pointer position for commit_resize().
    /// compute_proposed_widths() remains pure; this method tracks state for commit.
    ///
    /// # Arguments
    /// * `pointer_x` - Current pointer X position (ListView-local coordinates)
    pub fn update_resize_position(&mut self, pointer_x: f32) {
        self.resize_pointer_x = pointer_x;
    }

    /// Commit the active resize operation.
    ///
    /// Applies the final column width to the column model and invalidates layout.
    /// The width applied is the clamped value computed from the current pointer
    /// position (tracked via update_resize_position or begin_resize).
    ///
    /// # Returns
    /// * `true` if resize was committed successfully
    /// * `false` if no resize was active (FORBID-LV-RESIZE-COMMIT-1)
    ///
    /// # Invariants Enforced
    /// * INV-LV-RESIZE-COMMIT-1: Mutates column model (self.columns), not geometry
    /// * INV-LV-RESIZE-COMMIT-2: Clears resize state atomically
    /// * INV-LV-RESIZE-COMMIT-3: Invalidates layout exactly once
    /// * INV-LV-RESIZE-SCROLL-1: Does NOT mutate h_scroll_offset or scroll state
    /// * FORBID-LV-RESIZE-COMMIT-2: Only one column width changes
    ///
    /// # Post-conditions
    /// * active_resize is None
    /// * layout_performed is false (layout must be re-run)
    /// * Exactly one column in self.columns has modified width
    /// * h_scroll_offset is unchanged
    pub fn commit_resize(&mut self) -> bool {
        // FORBID-LV-RESIZE-COMMIT-1: No commit without active resize.
        // INV-LV-RESIZE-COMMIT-2: Atomic clear via Option::take().
        let state = match self.active_resize.take() {
            Some(s) => s,
            None => return false,
        };

        // Get the visual index of the column being resized.
        let resized_visual_idx = match state.resized_column_index() {
            Some(idx) => idx.0,
            None => return false, // Invalid state (left edge of column 0)
        };

        // Get initial width from snapshot.
        let initial_width = match state.initial_widths.get(resized_visual_idx) {
            Some(w) => w,
            None => return false, // Invalid state
        };

        // Compute delta from initial position to current tracked position.
        let delta = self.resize_pointer_x - state.initial_pointer_x;

        // Compute new width with same clamping as Stage 2.
        // INV-LV-RESIZE-BOUND-1: No width below MIN_COLUMN_WIDTH_PX.
        let width_delta = match state.edge {
            ResizeEdge::Right => delta,
            ResizeEdge::Left => -delta, // Inverted: moving right shrinks left column
        };
        let proposed_width = initial_width + width_delta;
        let final_width = proposed_width.max(MIN_COLUMN_WIDTH_PX);

        // Map visual index to model index.
        // FORBID-LV-RESIZE-COMMIT-2: We identify exactly one column to modify.
        let model_idx = match self.visual_to_model_index(resized_visual_idx) {
            Some(idx) => idx,
            None => return false, // Column no longer exists
        };

        // INV-LV-RESIZE-COMMIT-1: Mutate column model, not geometry.
        // FORBID-LV-RESIZE-COMMIT-2: Apply to exactly one column.
        self.columns[model_idx].width = final_width;

        // INV-LV-RESIZE-COMMIT-3: Invalidate layout exactly once.
        // Next layout() call will recompute frame_column_geometry.
        self.layout_performed = false;

        // INV-LV-RESIZE-SCROLL-1: h_scroll_offset is intentionally NOT modified.
        // Scroll state is orthogonal to column widths; layout will recompute
        // geometry with the same scroll offset.

        // active_resize already cleared by .take() above.
        true
    }

    /// Map visual column index to model index.
    ///
    /// Visual index is the position among visible columns (0, 1, 2...).
    /// Model index is the position in self.columns (may differ due to hidden columns).
    ///
    /// # Returns
    /// * `Some(model_idx)` if the visual index maps to a valid column
    /// * `None` if the visual index is out of bounds
    fn visual_to_model_index(&self, visual_idx: usize) -> Option<usize> {
        self.columns
            .iter()
            .enumerate()
            .filter(|(_, c)| c.visible)
            .nth(visual_idx)
            .map(|(model_idx, _)| model_idx)
    }

    // ========================================================================
    // Interaction Routing & Cursor Semantics (Stage 5)
    // ========================================================================
    //
    // INVARIANTS:
    //
    // INV-LV-INTERACT-1: Hit-testing is descriptive only.
    //   Interaction intent is decided centrally by resolve_interaction().
    //   Callers do not infer behavior from hit zones.
    //
    // INV-LV-INTERACT-2: While resize is active:
    //   - Only resize interactions are allowed
    //   - All other header/column interactions are suppressed
    //   - resolve_interaction() returns Resize or None, never HoverColumnHeader
    //
    // INV-LV-INTERACT-3: Cursor semantics are derived ONLY from interaction intent.
    //   cursor_for_interaction() is the single source of cursor decisions.
    //   No ad-hoc cursor logic outside this method.
    //
    // FORBIDDEN:
    //
    // FORBID-LV-INTERACT-1: External code must not infer interaction behavior
    //   directly from hit zones. All behavior inference goes through
    //   resolve_interaction().

    /// Resolve the interaction intent for a given point.
    ///
    /// This is the **single authoritative entry point** for interaction decisions.
    /// It interprets hit-test results, applies visibility rules, enforces resize
    /// exclusivity, and returns exactly one interaction intent.
    ///
    /// # Semantic Boundaries (Stage 5)
    ///
    /// **Hover ≠ Activation**: `HoverColumnHeader` is **informational**, not actionable.
    /// It indicates the cursor is over a column header, but does not imply click,
    /// selection, or any mutation.
    ///
    /// **InteractionPhase deferred**: Stage 6 will introduce `InteractionPhase`
    /// (Hover / Press / Drag / Active) to distinguish between pointer states.
    /// This method currently returns **spatial intent** only, not phase.
    ///
    /// # Arguments
    /// * `point` - Point in ListView-local coordinates
    ///
    /// # Returns
    /// The resolved interaction intent, or `ListViewInteraction::None` if no
    /// interaction applies at this point.
    ///
    /// # Invariants Enforced
    /// * INV-LV-INTERACT-1: Hit-testing is descriptive; intent is decided here
    /// * INV-LV-INTERACT-2: Resize exclusivity - no hover during active resize
    /// * INV-LV-HIT-GEOM-1: Debug assertion if called before layout
    ///
    /// # Side Effects
    /// None. This is a pure query function.
    pub fn resolve_interaction(&self, point: Point) -> ListViewInteraction {
        // INV-LV-INTERACT-2: Resize exclusivity enforcement.
        // While resize is active, ONLY resize interactions are allowed.
        if self.is_resizing() {
            // During active resize, return the current resize interaction.
            // The point is irrelevant - resize owns all interaction.
            if let Some(resize_state) = &self.active_resize {
                debug_assert!(
                    self.is_resizing(),
                    "INV-LV-INTERACT-2: resolve_interaction during resize must return Resize only"
                );
                return ListViewInteraction::Resize {
                    column_id: self.get_resizing_column_id(resize_state),
                    edge: resize_state.edge,
                };
            }
        }

        // Not resizing: use hit-testing to determine interaction.
        // INV-LV-INTERACT-1: Hit-testing is descriptive; we interpret results here.
        let hit = match self.hit_test_column(point) {
            Some(h) => h,
            None => return ListViewInteraction::None,
        };

        // Interpret hit result into interaction intent.
        match hit {
            ListViewHit::ColumnHeader {
                column_id,
                column_index,
                zone,
            } => {
                match zone {
                    ColumnHeaderZone::ResizeLeft | ColumnHeaderZone::ResizeRight => {
                        // Resize zone: return Resize interaction.
                        let edge = match zone {
                            ColumnHeaderZone::ResizeLeft => ResizeEdge::Left,
                            ColumnHeaderZone::ResizeRight => ResizeEdge::Right,
                            _ => unreachable!(),
                        };
                        ListViewInteraction::Resize { column_id, edge }
                    }
                    ColumnHeaderZone::Cell => {
                        // Cell zone: return Hover interaction.
                        ListViewInteraction::HoverColumnHeader {
                            column_id,
                            column_index,
                        }
                    }
                }
            } // Future: Body, Footer variants would be handled here
        }
    }

    /// Get the ColumnId for the column being resized.
    ///
    /// Helper for resolve_interaction() during active resize.
    ///
    /// # Panics
    /// Panics if resize state doesn't resolve to a valid column.
    /// INV-LV-INTERACT-2: During active resize, state MUST correspond to a valid column.
    fn get_resizing_column_id(&self, state: &ResizeInteractionState) -> ColumnId {
        // INV-LV-INTERACT-2: During active resize, the resize state MUST resolve to a valid column.
        // Fabricating ColumnId(0) would hide invariant violations and route interaction incorrectly.

        // Get the visual index of the column being resized.
        let visual_idx = match state.resized_column_index() {
            Some(idx) => idx.0,
            None => {
                debug_assert!(
                    false,
                    "INV-LV-INTERACT-2 violation: active resize without resolved column index"
                );
                unreachable!("active resize state must have valid column index")
            }
        };

        // Find the ColumnId at this visual index.
        self.columns
            .iter()
            .filter(|c| c.visible)
            .nth(visual_idx)
            .unwrap_or_else(|| {
                debug_assert!(
                    false,
                    "INV-LV-INTERACT-2 violation: resize column index {} out of bounds",
                    visual_idx
                );
                unreachable!("resize column index must exist in visible columns")
            })
            .id
    }

    /// Resolve interaction with both intent and phase.
    ///
    /// This method extends `resolve_interaction()` to include phase information.
    /// It does NOT recompute geometry — it delegates to `resolve_interaction()`.
    ///
    /// # Arguments
    /// * `point` - The pointer position in ListView coordinates.
    /// * `phase` - The current interaction phase (from pointer lifecycle).
    ///
    /// # Returns
    /// A `ResolvedInteraction` combining spatial intent with lifecycle phase.
    ///
    /// # Invariants
    ///
    /// - **INV-LV-PHASE-1**: Resize intent in `Active` or `Drag` phase suppresses all non-resize intents.
    /// - **INV-LV-PHASE-2**: `Hover` phase is informational only — no mutation implied.
    /// - **INV-LV-PHASE-3**: Capture authority belongs to ListView iff phase is `Active` and intent is `Resize`.
    /// - **FORBID-LV-PHASE-1**: Phase must NOT be inferred from geometry alone.
    ///
    /// # Side Effects
    /// None. This is a pure query function.
    pub fn resolve_interaction_with_phase(
        &self,
        point: Point,
        phase: InteractionPhase,
    ) -> ResolvedInteraction {
        // INV-LV-PHASE-1: Resize intent in Active or Drag phase SUPPRESSES all non-resize intents.
        // If we're in Active/Drag phase AND resize is active, the intent is always Resize
        // regardless of where the pointer actually is.
        let suppress_non_resize =
            matches!(phase, InteractionPhase::Active | InteractionPhase::Drag);

        // Get spatial intent from existing resolver (no geometry recomputation).
        // Note: resolve_interaction() already handles resize suppression when is_resizing() is true.
        let intent = self.resolve_interaction(point);

        // Debug assertions for invariant enforcement.
        // INV-LV-PHASE-1: During Active/Drag with active resize, intent must be Resize.
        debug_assert!(
            !(suppress_non_resize && self.is_resizing())
                || matches!(intent, ListViewInteraction::Resize { .. }),
            "INV-LV-PHASE-1 violation: Active/Drag phase with resize must yield Resize intent"
        );

        // INV-LV-PHASE-3: Capture authority check (debug only, actual capture is in event routing).
        // This assertion documents the contract but doesn't enforce it at runtime.
        #[cfg(debug_assertions)]
        if phase == InteractionPhase::Active {
            if matches!(intent, ListViewInteraction::Resize { .. }) {
                // Capture should belong to ListView — this is correct state.
            }
            // Future: could assert that non-resize Active phase is invalid for ListView.
        }

        ResolvedInteraction { intent, phase }
    }

    /// Derive cursor icon from interaction intent.
    ///
    /// INV-LV-INTERACT-3: This is the **single source of truth** for cursor decisions.
    /// No cursor logic exists outside this method.
    ///
    /// # Arguments
    /// * `interaction` - The resolved interaction intent
    ///
    /// # Returns
    /// The cursor icon appropriate for this interaction.
    ///
    /// # Side Effects
    /// None. This is a pure function.
    pub fn cursor_for_interaction(&self, interaction: &ListViewInteraction) -> ListViewCursor {
        match interaction {
            ListViewInteraction::Resize { .. } => ListViewCursor::ColResize,
            ListViewInteraction::HoverColumnHeader { .. } => ListViewCursor::Default,
            ListViewInteraction::None => ListViewCursor::Default,
        }
    }

    /// Query whether ListView wants pointer capture for the given interaction.
    ///
    /// This is a **pure policy query** — no mutation, no side effects, no event dispatch.
    ///
    /// # Arguments
    /// * `interaction` - The resolved interaction (intent + phase).
    ///
    /// # Returns
    /// `true` iff ListView should own pointer capture for this interaction.
    ///
    /// # Invariants
    ///
    /// - **INV-LV-CAPTURE-1**: ListView requests pointer capture **only** during active resize.
    /// - **INV-LV-CAPTURE-2**: Hover / Press / Drag phases never request capture.
    /// - **FORBID-LV-CAPTURE-1**: Capture authority must NOT be inferred from hit-testing or geometry.
    ///
    /// # Semantics
    ///
    /// Returns `true` **iff**:
    /// * `interaction.phase == InteractionPhase::Active`
    /// * `interaction.intent == ListViewInteraction::Resize { .. }`
    ///
    /// Nothing else qualifies. No exceptions.
    ///
    /// # Side Effects
    /// None. This is a pure query function.
    pub fn wants_pointer_capture(&self, interaction: &ResolvedInteraction) -> bool {
        // INV-LV-CAPTURE-1: ListView requests pointer capture ONLY during active resize.
        // INV-LV-CAPTURE-2: Hover / Press / Drag phases NEVER request capture.
        // FORBID-LV-CAPTURE-1: Capture authority must NOT be inferred from hit-testing or geometry.

        let is_active_phase = interaction.phase == InteractionPhase::Active;
        let is_resize_intent = matches!(interaction.intent, ListViewInteraction::Resize { .. });

        // Both conditions must be true — no exceptions.
        let wants_capture = is_active_phase && is_resize_intent;

        // Debug assertions to verify invariants.
        debug_assert!(
            !wants_capture || is_active_phase,
            "INV-LV-CAPTURE-1 violation: capture requested outside Active phase"
        );
        debug_assert!(
            !wants_capture || is_resize_intent,
            "INV-LV-CAPTURE-1 violation: capture requested for non-resize intent"
        );
        debug_assert!(
            !(interaction.phase == InteractionPhase::Hover && wants_capture),
            "INV-LV-CAPTURE-2 violation: Hover phase must never request capture"
        );
        debug_assert!(
            !(interaction.phase == InteractionPhase::Press && wants_capture),
            "INV-LV-CAPTURE-2 violation: Press phase must never request capture"
        );
        debug_assert!(
            !(interaction.phase == InteractionPhase::Drag && wants_capture),
            "INV-LV-CAPTURE-2 violation: Drag phase must never request capture"
        );

        wants_capture
    }

    /// Compute the pointer directive for ListView based on interaction state transition.
    ///
    /// This is a **pure state comparison** — no mutation, no side effects, no event dispatch,
    /// no router imports, no platform API calls.
    ///
    /// The router calls this to determine what action (if any) to take regarding
    /// pointer capture.
    ///
    /// # Arguments
    /// * `interaction` - The resolved interaction (intent + phase).
    /// * `prev_phase` - The previous interaction phase, if any.
    ///
    /// # Returns
    /// A directive telling the router what to do:
    /// - `Ignore` — ListView does not care about this event
    /// - `RequestCapture` — ListView wants to acquire pointer capture
    /// - `ReleaseCapture` — ListView wants to release pointer capture
    ///
    /// # Semantics
    ///
    /// | Condition                             | Directive        |
    /// | ------------------------------------- | ---------------- |
    /// | Active + Resize + prev_phase ≠ Active | `RequestCapture` |
    /// | Phase transitions **out of Active**   | `ReleaseCapture` |
    /// | All other cases                       | `Ignore`         |
    ///
    /// # Invariants
    ///
    /// - **INV-LV-ROUTE-1**: Capture is requested **only once** on transition into `Active + Resize`.
    /// - **INV-LV-ROUTE-2**: Capture is released **only** on transition out of `Active`.
    /// - **FORBID-LV-ROUTE-1**: No routing decisions based on geometry or hit-testing.
    /// - **FORBID-LV-ROUTE-2**: No direct calls into router or platform APIs.
    ///
    /// # Side Effects
    /// None. This is a pure function.
    pub fn pointer_directive(
        &self,
        interaction: &ResolvedInteraction,
        prev_phase: Option<InteractionPhase>,
    ) -> ListViewPointerDirective {
        // INV-LV-ROUTE-1: Capture requested ONLY ONCE on transition into Active + Resize.
        // INV-LV-ROUTE-2: Capture released ONLY on transition out of Active.
        // FORBID-LV-ROUTE-1: No routing decisions based on geometry or hit-testing.
        // FORBID-LV-ROUTE-2: No direct calls into router or platform APIs.

        let is_active_phase = interaction.phase == InteractionPhase::Active;
        let is_resize_intent = matches!(interaction.intent, ListViewInteraction::Resize { .. });
        let was_active = prev_phase == Some(InteractionPhase::Active);

        // RequestCapture: Active + Resize + prev_phase ≠ Active
        // This ensures we request capture exactly once on transition INTO Active.
        if is_active_phase && is_resize_intent && !was_active {
            return ListViewPointerDirective::RequestCapture;
        }

        // ReleaseCapture: Phase transitions OUT of Active
        // This ensures we release capture when leaving Active phase.
        if was_active && !is_active_phase {
            return ListViewPointerDirective::ReleaseCapture;
        }

        // All other cases: Ignore
        ListViewPointerDirective::Ignore
    }

    // ========================================================================
    // Column Interaction Intent Resolver (Stage 11)
    // ========================================================================
    //
    // INV-LV-COL-INTENT-1: Column interaction resolution is intent-only and side-effect free.
    // INV-LV-COL-INTENT-2: Column interaction does NOT reorder, resize, or mutate columns.
    // INV-LV-COL-INTENT-3: DragHeader intent does not imply capture or mutation.
    // FORBID-LV-COL-INTENT-1: No column order or width changes in Stage 11.

    /// Resolve column interaction intent for a given point and phase.
    ///
    /// This method produces **pure, declarative intents** for column header interactions.
    /// It does NOT cause any mutation — it describes what the user intends to do.
    ///
    /// # Semantic Boundaries (Stage 11)
    ///
    /// - **Resize edges take precedence**: If the point is in a resize zone, this method
    ///   returns `ColumnInteractionIntent::None` — resize is handled by the existing
    ///   `resolve_interaction()` path.
    ///
    /// - **During active resize**: Returns `None` — resize owns all interaction.
    ///
    /// - **Header body only**: Only the Cell zone of column headers produces column intents.
    ///
    /// # Arguments
    /// * `point` - Point in ListView-local coordinates.
    /// * `phase` - The current interaction phase (from pointer lifecycle).
    ///
    /// # Returns
    /// The resolved column interaction intent, or `ColumnInteractionIntent::None` if:
    /// - Point is not in header body (resize zones excluded)
    /// - Active resize is in progress
    /// - Point is outside all columns
    ///
    /// # Invariants Enforced
    ///
    /// - INV-LV-COL-INTENT-1: Resolution is side-effect free.
    /// - INV-LV-COL-INTENT-2: No column mutation.
    /// - INV-LV-COL-INTENT-3: DragHeader does not imply capture.
    /// - FORBID-LV-COL-INTENT-1: No column order/width changes.
    ///
    /// # Side Effects
    /// None. This is a pure query function.
    pub fn resolve_column_interaction(
        &self,
        point: Point,
        phase: InteractionPhase,
    ) -> ColumnInteractionIntent {
        // INV-LV-COL-INTENT-1: This is a pure query function — no mutation.

        // During active resize, column interaction is suppressed.
        if self.is_resizing() {
            return ColumnInteractionIntent::None;
        }

        // Use existing hit-testing infrastructure.
        let hit = match self.hit_test_column(point) {
            Some(h) => h,
            None => return ColumnInteractionIntent::None,
        };

        // Only process Cell zone — resize zones are handled by resize interaction path.
        let (column_id, column_index) = match hit {
            ListViewHit::ColumnHeader {
                column_id,
                column_index,
                zone: ColumnHeaderZone::Cell,
            } => (column_id, column_index),

            // Resize zones → no column interaction intent.
            ListViewHit::ColumnHeader {
                zone: ColumnHeaderZone::ResizeLeft | ColumnHeaderZone::ResizeRight,
                ..
            } => return ColumnInteractionIntent::None,
        };

        // Map phase to column interaction intent.
        // INV-LV-COL-INTENT-2: No mutation — just return the intent.
        match phase {
            InteractionPhase::Hover => ColumnInteractionIntent::HoverHeader {
                column_id,
                column_index,
            },
            InteractionPhase::Press => ColumnInteractionIntent::PressHeader {
                column_id,
                column_index,
            },
            InteractionPhase::Drag => {
                // INV-LV-COL-INTENT-3: DragHeader does not imply capture or mutation.
                // delta_x would typically come from pointer state tracking; for now,
                // we emit 0.0 since Stage 11 is intent-only.
                ColumnInteractionIntent::DragHeader {
                    column_id,
                    column_index,
                    delta_x: 0.0,
                }
            }
            InteractionPhase::Active => {
                // Active phase for column header → treat as drag continuation.
                // INV-LV-COL-INTENT-3: No capture/mutation implied.
                ColumnInteractionIntent::DragHeader {
                    column_id,
                    column_index,
                    delta_x: 0.0,
                }
            }
        }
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

    // ========================================================================
    // Column Resize State Machine Tests (Stage 2)
    // ========================================================================

    /// Test: begin_resize captures initial state correctly.
    #[test]
    fn test_resize_begin_captures_state() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        assert!(!lv.is_resizing());

        // Begin resize on column 0, right edge.
        let started = lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        assert!(started);
        assert!(lv.is_resizing());

        // Verify captured state.
        let state = lv.active_resize().unwrap();
        assert_eq!(state.target_column_index, ColumnIndex(0));
        assert_eq!(state.edge, ResizeEdge::Right);
        assert_eq!(state.initial_pointer_x, 95.0);
        assert_eq!(state.initial_widths.len(), 2);
        assert_eq!(state.initial_widths.get(0), Some(100.0));
        assert_eq!(state.initial_widths.get(1), Some(150.0));
    }

    /// Test: begin_resize fails when already resizing.
    #[test]
    fn test_resize_begin_fails_when_active() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        // Start first resize.
        assert!(lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0));

        // Try to start second resize - should fail.
        assert!(!lv.begin_resize(ColumnIndex(1), ResizeEdge::Right, 245.0));
    }

    /// Test: begin_resize fails with invalid column index.
    #[test]
    fn test_resize_begin_fails_invalid_column() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        // Column index 5 doesn't exist.
        assert!(!lv.begin_resize(ColumnIndex(5), ResizeEdge::Right, 100.0));
    }

    /// Test: begin_resize fails for left edge of first column.
    #[test]
    fn test_resize_begin_fails_first_column_left_edge() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        // Left edge of first column has no separator.
        assert!(!lv.begin_resize(ColumnIndex(0), ResizeEdge::Left, 5.0));
    }

    /// Test: compute_proposed_widths returns None when not resizing.
    #[test]
    fn test_resize_compute_none_when_inactive() {
        let lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        assert!(lv.compute_proposed_widths(200.0).is_none());
    }

    /// Test: compute_proposed_widths with positive delta (right edge).
    #[test]
    fn test_resize_compute_positive_delta_right_edge() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        // Begin resize at x=95, right edge of column 0.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);

        // Move pointer right by 20px.
        let proposal = lv.compute_proposed_widths(115.0).unwrap();

        // Column 0 should be wider by 20px.
        assert_eq!(proposal.resized_index, ColumnIndex(0));
        assert!((proposal.delta - 20.0).abs() < 0.01);
        assert!((proposal.widths[0] - 120.0).abs() < 0.01);
        assert!((proposal.widths[1] - 150.0).abs() < 0.01); // Unchanged
        assert!(!proposal.was_clamped);
    }

    /// Test: compute_proposed_widths with negative delta (right edge).
    #[test]
    fn test_resize_compute_negative_delta_right_edge() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        // Begin resize at x=95, right edge of column 0.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);

        // Move pointer left by 30px.
        let proposal = lv.compute_proposed_widths(65.0).unwrap();

        // Column 0 should be narrower by 30px.
        assert_eq!(proposal.resized_index, ColumnIndex(0));
        assert!((proposal.delta - (-30.0)).abs() < 0.01);
        assert!((proposal.widths[0] - 70.0).abs() < 0.01);
        assert!(!proposal.was_clamped);
    }

    /// Test: compute_proposed_widths clamps to minimum width.
    #[test]
    fn test_resize_compute_clamps_to_minimum() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 50.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        // Begin resize at x=45, right edge of column 0.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 45.0);

        // Move pointer left by 100px - would make column negative.
        let proposal = lv.compute_proposed_widths(-55.0).unwrap();

        // Should clamp to MIN_COLUMN_WIDTH_PX.
        assert!((proposal.widths[0] - MIN_COLUMN_WIDTH_PX).abs() < 0.01);
        assert!(proposal.was_clamped);
    }

    /// Test: compute_proposed_widths with left edge (resizes previous column).
    #[test]
    fn test_resize_compute_left_edge() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        // Begin resize at x=105, left edge of column 1.
        // This resizes column 0 (the column to the left of the separator).
        lv.begin_resize(ColumnIndex(1), ResizeEdge::Left, 105.0);

        // Move pointer right by 20px (shrinks column 0).
        let proposal = lv.compute_proposed_widths(125.0).unwrap();

        // Column 0 should be narrower by 20px.
        assert_eq!(proposal.resized_index, ColumnIndex(0));
        assert!((proposal.widths[0] - 80.0).abs() < 0.01);
        assert!((proposal.widths[1] - 150.0).abs() < 0.01); // Unchanged
    }

    /// Test: cancel_resize clears state without side effects.
    #[test]
    fn test_resize_cancel_clears_state() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        // Begin resize.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        assert!(lv.is_resizing());

        // Cancel.
        lv.cancel_resize();
        assert!(!lv.is_resizing());
        assert!(lv.compute_proposed_widths(200.0).is_none());
    }

    /// Test: resize state captures only visible columns.
    #[test]
    fn test_resize_snapshot_visible_only() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![
            ColumnDef::new(1, 100.0),
            ColumnDef::hidden(2, 150.0), // Hidden
            ColumnDef::new(3, 200.0),
        ]);
        lv.prepare_test_geometry(40.0);

        // Begin resize on visible column 1 (which is column ID 3, index 1 in visible).
        lv.begin_resize(ColumnIndex(1), ResizeEdge::Right, 295.0);

        let state = lv.active_resize().unwrap();
        // Snapshot should have 2 visible columns only.
        assert_eq!(state.initial_widths.len(), 2);
        assert_eq!(state.initial_widths.get(0), Some(100.0));
        assert_eq!(state.initial_widths.get(1), Some(200.0));
    }

    /// Test: same inputs produce same outputs (pure function).
    #[test]
    fn test_resize_compute_is_pure() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);

        // Call twice with same input.
        let proposal1 = lv.compute_proposed_widths(115.0).unwrap();
        let proposal2 = lv.compute_proposed_widths(115.0).unwrap();

        // Results should be identical.
        assert_eq!(proposal1.widths, proposal2.widths);
        assert_eq!(proposal1.resized_index, proposal2.resized_index);
        assert!((proposal1.delta - proposal2.delta).abs() < 0.01);
        assert_eq!(proposal1.was_clamped, proposal2.was_clamped);
    }

    /// Test: ResizeInteractionState.resized_column_index() returns correct index.
    #[test]
    fn test_resize_state_resized_column_index() {
        let columns = vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)];

        // Right edge of column 0 resizes column 0.
        let state = ResizeInteractionState::new(ColumnIndex(0), ResizeEdge::Right, 95.0, &columns);
        assert_eq!(state.resized_column_index(), Some(ColumnIndex(0)));

        // Left edge of column 1 resizes column 0.
        let state = ResizeInteractionState::new(ColumnIndex(1), ResizeEdge::Left, 105.0, &columns);
        assert_eq!(state.resized_column_index(), Some(ColumnIndex(0)));

        // Left edge of column 0 returns None (invalid).
        let state = ResizeInteractionState::new(ColumnIndex(0), ResizeEdge::Left, 5.0, &columns);
        assert_eq!(state.resized_column_index(), None);
    }

    // ========================================================================
    // Column Resize Commit Tests (Stage 3)
    // ========================================================================

    /// Test: commit_resize applies width to column model.
    #[test]
    fn test_commit_resize_applies_width() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        // Begin resize on column 0, right edge at x=95.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);

        // Move pointer right by 20px.
        lv.update_resize_position(115.0);

        // Commit.
        let committed = lv.commit_resize();
        assert!(committed);

        // Column 0 should now be 120px (100 + 20).
        assert!((lv.columns[0].width - 120.0).abs() < 0.01);
        // Column 1 unchanged.
        assert!((lv.columns[1].width - 150.0).abs() < 0.01);
    }

    /// Test: commit_resize clears resize state.
    #[test]
    fn test_commit_resize_clears_state() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        assert!(lv.is_resizing());

        lv.update_resize_position(115.0);
        lv.commit_resize();

        // Resize state should be cleared.
        assert!(!lv.is_resizing());
        assert!(lv.active_resize().is_none());
    }

    /// Test: commit_resize returns false when no resize active.
    #[test]
    fn test_commit_resize_returns_false_when_inactive() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        // No resize started.
        let committed = lv.commit_resize();
        assert!(!committed);
    }

    /// Test: commit_resize leaves hidden columns unchanged.
    #[test]
    fn test_commit_resize_hidden_unchanged() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![
            ColumnDef::new(1, 100.0),
            ColumnDef::hidden(2, 999.0), // Hidden column with distinctive width
            ColumnDef::new(3, 200.0),
        ]);
        lv.prepare_test_geometry(40.0);

        // Resize visible column 0 (model index 0).
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        lv.update_resize_position(115.0);
        lv.commit_resize();

        // Hidden column should be completely unchanged.
        assert!((lv.columns[1].width - 999.0).abs() < 0.01);
        assert!(!lv.columns[1].visible);
    }

    /// Test: commit_resize invalidates layout (layout_performed = false).
    #[test]
    fn test_commit_resize_invalidates_layout() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        // Geometry was prepared by make_test_listview.
        assert!(lv.layout_performed);

        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        lv.update_resize_position(115.0);
        lv.commit_resize();

        // Layout should be invalidated.
        assert!(!lv.layout_performed);
    }

    /// Test: commit_resize after clamped resize applies clamped value.
    #[test]
    fn test_commit_resize_applies_clamped_value() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 50.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        // Begin resize at x=45, right edge of column 0.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 45.0);

        // Move pointer left by 100px - would make column negative.
        lv.update_resize_position(-55.0);

        // Commit.
        lv.commit_resize();

        // Column 0 should be clamped to MIN_COLUMN_WIDTH_PX.
        assert!((lv.columns[0].width - MIN_COLUMN_WIDTH_PX).abs() < 0.01);
    }

    /// Test: commit_resize with left edge resizes correct column.
    #[test]
    fn test_commit_resize_left_edge() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        // Begin resize at left edge of column 1 (resizes column 0).
        lv.begin_resize(ColumnIndex(1), ResizeEdge::Left, 105.0);

        // Move pointer right by 20px (shrinks column 0).
        lv.update_resize_position(125.0);

        lv.commit_resize();

        // Column 0 should be 80px (100 - 20).
        assert!((lv.columns[0].width - 80.0).abs() < 0.01);
        // Column 1 unchanged.
        assert!((lv.columns[1].width - 150.0).abs() < 0.01);
    }

    /// Test: visual_to_model_index maps correctly with hidden columns.
    #[test]
    fn test_visual_to_model_index() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![
            ColumnDef::new(1, 100.0),    // Model 0, Visual 0
            ColumnDef::hidden(2, 150.0), // Model 1, not visible
            ColumnDef::new(3, 200.0),    // Model 2, Visual 1
            ColumnDef::hidden(4, 50.0),  // Model 3, not visible
            ColumnDef::new(5, 175.0),    // Model 4, Visual 2
        ]);

        // Visual 0 → Model 0
        assert_eq!(lv.visual_to_model_index(0), Some(0));
        // Visual 1 → Model 2 (skipped hidden at model 1)
        assert_eq!(lv.visual_to_model_index(1), Some(2));
        // Visual 2 → Model 4 (skipped hidden at model 1 and 3)
        assert_eq!(lv.visual_to_model_index(2), Some(4));
        // Visual 3 → None (out of bounds)
        assert_eq!(lv.visual_to_model_index(3), None);
    }

    /// Test: commit_resize with hidden columns maps to correct model index.
    #[test]
    fn test_commit_resize_with_hidden_columns_correct_mapping() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![
            ColumnDef::new(1, 100.0),    // Model 0, Visual 0
            ColumnDef::hidden(2, 150.0), // Model 1, not visible
            ColumnDef::new(3, 200.0),    // Model 2, Visual 1
        ]);
        lv.prepare_test_geometry(40.0);

        // Resize visual column 1 (which is model index 2).
        lv.begin_resize(ColumnIndex(1), ResizeEdge::Right, 295.0);
        lv.update_resize_position(315.0); // +20px

        lv.commit_resize();

        // Model 0 (visual 0) unchanged.
        assert!((lv.columns[0].width - 100.0).abs() < 0.01);
        // Model 1 (hidden) unchanged.
        assert!((lv.columns[1].width - 150.0).abs() < 0.01);
        // Model 2 (visual 1) resized to 220px.
        assert!((lv.columns[2].width - 220.0).abs() < 0.01);
    }

    /// Test: second commit after first commit returns false.
    #[test]
    fn test_commit_resize_twice_returns_false() {
        let mut lv = make_test_listview(
            vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)],
            40.0,
        );

        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        lv.update_resize_position(115.0);

        // First commit succeeds.
        assert!(lv.commit_resize());
        // Second commit fails (no active resize).
        assert!(!lv.commit_resize());
    }

    // ========================================================================
    // Resize → Layout → Geometry Reconciliation Tests (Stage 4)
    // ========================================================================
    //
    // These tests verify the closed, deterministic pipeline:
    // resize → commit → layout → paint
    //
    // INV-LV-RESIZE-LAYOUT-1: Layout recomputes geometry exactly once.
    // INV-LV-RESIZE-LAYOUT-2: No stale or partially-updated geometry observed.
    // INV-LV-RESIZE-SCROLL-1: Scroll state is untouched by resize.

    /// Test: resize → commit → layout updates geometry everywhere.
    ///
    /// INV-LV-RESIZE-LAYOUT-1: After commit, the simulated layout (prepare_test_geometry)
    /// recomputes geometry and stores it in frame_column_geometry.
    #[test]
    fn test_stage4_resize_commit_layout_updates_geometry() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![
            ColumnDef::new(1, 100.0),
            ColumnDef::new(2, 150.0),
            ColumnDef::new(3, 200.0),
        ]);
        lv.prepare_test_geometry(40.0);

        // Initial geometry: col widths = 100, 150, 200.
        let geom = lv.column_geometry();
        assert_eq!(geom.visible_columns.len(), 3);
        assert!((geom.visible_columns[0].w - 100.0).abs() < 0.01);
        assert!((geom.visible_columns[1].w - 150.0).abs() < 0.01);
        assert!((geom.visible_columns[2].w - 200.0).abs() < 0.01);

        // Resize column 0 from 100 to 130.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        lv.update_resize_position(125.0); // +30px delta
        lv.commit_resize();

        // Layout invalidated by commit.
        assert!(!lv.is_layout_performed());

        // Simulate layout (recomputes geometry).
        lv.prepare_test_geometry(40.0);

        // Geometry should now reflect new width.
        let geom = lv.column_geometry();
        assert!((geom.visible_columns[0].w - 130.0).abs() < 0.01);
        assert!((geom.visible_columns[1].w - 150.0).abs() < 0.01);
        assert!((geom.visible_columns[2].w - 200.0).abs() < 0.01);
    }

    /// Test: geometry matches column model widths exactly after layout.
    ///
    /// INV-LV-RESIZE-LAYOUT-1: Geometry is computed from column model.
    /// FORBID-LV-RESIZE-LAYOUT-1: No other source of geometry.
    #[test]
    fn test_stage4_geometry_matches_column_model() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![
            ColumnDef::new(1, 80.0),
            ColumnDef::new(2, 120.0),
            ColumnDef::new(3, 175.0),
        ]);
        lv.prepare_test_geometry(40.0);

        // Resize column 1 from 120 to 90.
        lv.begin_resize(ColumnIndex(1), ResizeEdge::Right, 195.0);
        lv.update_resize_position(165.0); // -30px delta
        lv.commit_resize();

        // Model should be updated.
        assert!((lv.columns[1].width - 90.0).abs() < 0.01);

        // Simulate layout.
        lv.prepare_test_geometry(40.0);

        // Geometry should exactly match model.
        let geom = lv.column_geometry();
        for (i, col_geom) in geom.visible_columns.iter().enumerate() {
            let model_width = lv.columns[i].width;
            assert!(
                (col_geom.w - model_width).abs() < 0.01,
                "Geometry column {} width {} should match model width {}",
                i,
                col_geom.w,
                model_width
            );
        }
    }

    /// Test: scroll offsets before and after resize are identical.
    ///
    /// INV-LV-RESIZE-SCROLL-1: Resize does NOT mutate h_scroll_offset.
    #[test]
    fn test_stage4_scroll_offset_unchanged_after_resize() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.set_h_scroll_offset(50.0);
        lv.prepare_test_geometry(40.0);

        let scroll_before = lv.h_scroll_offset();
        assert!((scroll_before - 50.0).abs() < 0.01);

        // Perform resize.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        lv.update_resize_position(115.0);
        lv.commit_resize();

        // Scroll offset must be unchanged.
        let scroll_after_commit = lv.h_scroll_offset();
        assert!(
            (scroll_after_commit - scroll_before).abs() < 0.01,
            "Scroll offset should not change after commit"
        );

        // Simulate layout.
        lv.prepare_test_geometry(40.0);

        // Scroll offset still unchanged after layout.
        let scroll_after_layout = lv.h_scroll_offset();
        assert!(
            (scroll_after_layout - scroll_before).abs() < 0.01,
            "Scroll offset should not change after layout"
        );
    }

    /// Test: header/body/footer see identical column widths.
    ///
    /// This test verifies that prepare_test_geometry (simulating layout) produces
    /// geometry that would be propagated identically to all zones.
    /// Since we don't have the full widget tree in tests, we verify that:
    /// 1. frame_column_geometry is the single source of truth
    /// 2. Geometry total_width matches sum of column widths
    ///
    /// INV-LV-RESIZE-LAYOUT-2: All consumers see same geometry.
    #[test]
    fn test_stage4_all_zones_see_identical_geometry() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![
            ColumnDef::new(1, 100.0),
            ColumnDef::new(2, 150.0),
            ColumnDef::new(3, 200.0),
        ]);
        lv.prepare_test_geometry(40.0);

        // Resize column 0.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        lv.update_resize_position(145.0); // +50px
        lv.commit_resize();
        lv.prepare_test_geometry(40.0);

        // Get the single geometry that would be propagated to all zones.
        let geom = lv.column_geometry();

        // Verify total_width equals sum of individual widths.
        let sum: f32 = geom.visible_columns.iter().map(|c| c.w).sum();
        assert!(
            (geom.total_width - sum).abs() < 0.01,
            "total_width {} should equal sum of widths {}",
            geom.total_width,
            sum
        );

        // Verify column X positions are monotonically increasing and contiguous.
        for i in 1..geom.visible_columns.len() {
            let prev = &geom.visible_columns[i - 1];
            let curr = &geom.visible_columns[i];
            let expected_x = prev.x + prev.w;
            assert!(
                (curr.x - expected_x).abs() < 0.01,
                "Column {} x ({}) should equal prev column trailing edge ({})",
                i,
                curr.x,
                expected_x
            );
        }
    }

    /// Test: column_geometry() panics in debug if layout not performed.
    ///
    /// INV-LV-RESIZE-LAYOUT-2: Guard against stale geometry access.
    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "column_geometry() called before layout()")]
    fn test_stage4_geometry_access_before_layout_panics() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0)]);
        // Do NOT call prepare_test_geometry.
        let _ = lv.column_geometry();
    }

    /// Test: is_layout_performed() reflects state correctly.
    #[test]
    fn test_stage4_is_layout_performed_flag() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0)]);

        // Initially false.
        assert!(!lv.is_layout_performed());

        // After prepare_test_geometry (simulating layout), true.
        lv.prepare_test_geometry(40.0);
        assert!(lv.is_layout_performed());

        // After commit_resize, false again.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        lv.update_resize_position(115.0);
        lv.commit_resize();
        assert!(!lv.is_layout_performed());

        // After layout again, true.
        lv.prepare_test_geometry(40.0);
        assert!(lv.is_layout_performed());
    }

    /// Test: separators are correctly positioned after resize.
    ///
    /// Separators are derived from column geometry; they must update after resize.
    /// INV-LV-COLS-2: Separators derived only from column geometry.
    #[test]
    fn test_stage4_separators_updated_after_resize() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Initial separator at x = 100 (trailing edge of col 0).
        let geom = lv.column_geometry();
        assert_eq!(geom.separators.len(), 1);
        assert!((geom.separators[0].x - 100.0).abs() < 0.01);

        // Resize column 0 to 120.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        lv.update_resize_position(115.0); // +20px
        lv.commit_resize();
        lv.prepare_test_geometry(40.0);

        // Separator should now be at x = 120.
        let geom = lv.column_geometry();
        assert!((geom.separators[0].x - 120.0).abs() < 0.01);
    }

    // ========================================================================
    // Stage 5 Tests: Interaction Routing & Cursor Semantics
    // ========================================================================

    /// Test: Hover intent is resolved correctly from cell zone.
    ///
    /// INV-LV-INTERACT-1: Hit-testing is descriptive; intent is decided centrally.
    #[test]
    fn test_stage5_hover_intent_from_cell_zone() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point in center of first column cell (away from resize margins).
        let point = Point::new(50.0, 20.0);
        let interaction = lv.resolve_interaction(point);

        match interaction {
            ListViewInteraction::HoverColumnHeader {
                column_id,
                column_index,
            } => {
                assert_eq!(column_id, ColumnId(1));
                assert_eq!(column_index, ColumnIndex(0));
            }
            _ => panic!("Expected HoverColumnHeader, got {:?}", interaction),
        }
    }

    /// Test: Resize intent is resolved correctly from resize zones.
    ///
    /// INV-LV-INTERACT-1: Hit-testing is descriptive; intent is decided centrally.
    #[test]
    fn test_stage5_resize_intent_from_resize_zone() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point near right edge of first column (within resize margin).
        // First column right edge is at x=100, so x=98 is in ResizeRight zone.
        let point = Point::new(98.0, 20.0);
        let interaction = lv.resolve_interaction(point);

        match interaction {
            ListViewInteraction::Resize { column_id, edge } => {
                assert_eq!(column_id, ColumnId(1)); // Column 1 being resized
                assert_eq!(edge, ResizeEdge::Right);
            }
            _ => panic!("Expected Resize, got {:?}", interaction),
        }
    }

    /// Test: Resize intent for left edge zone.
    ///
    /// Left edge of column N resizes column N-1.
    #[test]
    fn test_stage5_resize_intent_left_edge() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point near left edge of second column.
        // Second column starts at x=100, so x=101 is in ResizeLeft zone.
        let point = Point::new(101.0, 20.0);
        let interaction = lv.resolve_interaction(point);

        match interaction {
            ListViewInteraction::Resize { column_id, edge } => {
                assert_eq!(column_id, ColumnId(2)); // Hit column 2
                assert_eq!(edge, ResizeEdge::Left);
            }
            _ => panic!("Expected Resize with Left edge, got {:?}", interaction),
        }
    }

    /// Test: During active resize, hover intents are suppressed.
    ///
    /// INV-LV-INTERACT-2: While resize is active, only resize interactions allowed.
    #[test]
    fn test_stage5_resize_suppresses_hover() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Start resize on column 0.
        assert!(lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0));
        assert!(lv.is_resizing());

        // Point that would normally be HoverColumnHeader (center of column 1).
        let hover_point = Point::new(175.0, 20.0);

        // During resize, this should return Resize, not Hover.
        let interaction = lv.resolve_interaction(hover_point);

        match interaction {
            ListViewInteraction::Resize { column_id, edge } => {
                // The resize is on column 0 (ColumnId 1).
                assert_eq!(column_id, ColumnId(1));
                assert_eq!(edge, ResizeEdge::Right);
            }
            _ => panic!(
                "INV-LV-INTERACT-2 violation: expected Resize during active resize, got {:?}",
                interaction
            ),
        }
    }

    /// Test: During active resize, only resize intent is returned regardless of point.
    ///
    /// INV-LV-INTERACT-2: Point is irrelevant during active resize.
    #[test]
    fn test_stage5_resize_exclusivity_any_point() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Start resize.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);

        // Test various points - all should return Resize.
        let points = vec![
            Point::new(50.0, 20.0),  // Cell center
            Point::new(175.0, 20.0), // Another cell
            Point::new(98.0, 20.0),  // Resize zone
            Point::new(-10.0, 20.0), // Outside columns
        ];

        for point in points {
            let interaction = lv.resolve_interaction(point);
            assert!(
                matches!(interaction, ListViewInteraction::Resize { .. }),
                "INV-LV-INTERACT-2: all points should return Resize during active resize, got {:?} for {:?}",
                interaction,
                point
            );
        }
    }

    /// Test: Cursor mapping - resize gets resize cursor.
    ///
    /// INV-LV-INTERACT-3: Cursor from interaction intent, not ad-hoc.
    #[test]
    fn test_stage5_cursor_for_resize() {
        let lv = ListView::new(40.0, 30.0);

        let interaction = ListViewInteraction::Resize {
            column_id: ColumnId(1),
            edge: ResizeEdge::Right,
        };

        let cursor = lv.cursor_for_interaction(&interaction);
        assert_eq!(cursor, ListViewCursor::ColResize);
    }

    /// Test: Cursor mapping - hover gets default cursor.
    ///
    /// INV-LV-INTERACT-3: Cursor from interaction intent, not ad-hoc.
    #[test]
    fn test_stage5_cursor_for_hover() {
        let lv = ListView::new(40.0, 30.0);

        let interaction = ListViewInteraction::HoverColumnHeader {
            column_id: ColumnId(1),
            column_index: ColumnIndex(0),
        };

        let cursor = lv.cursor_for_interaction(&interaction);
        assert_eq!(cursor, ListViewCursor::Default);
    }

    /// Test: Cursor mapping - none gets default cursor.
    ///
    /// INV-LV-INTERACT-3: Cursor from interaction intent, not ad-hoc.
    #[test]
    fn test_stage5_cursor_for_none() {
        let lv = ListView::new(40.0, 30.0);

        let interaction = ListViewInteraction::None;

        let cursor = lv.cursor_for_interaction(&interaction);
        assert_eq!(cursor, ListViewCursor::Default);
    }

    /// Test: No interaction is returned outside header region.
    ///
    /// Points below header should return None.
    #[test]
    fn test_stage5_no_interaction_outside_header() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point below header (y >= header_height).
        let point = Point::new(50.0, 50.0);
        let interaction = lv.resolve_interaction(point);

        assert_eq!(interaction, ListViewInteraction::None);
    }

    /// Test: No interaction is returned outside column bounds.
    ///
    /// Points past trailing edge of columns should return None.
    #[test]
    fn test_stage5_no_interaction_outside_columns() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point past all columns (total width = 250, so x=300 is outside).
        let point = Point::new(300.0, 20.0);
        let interaction = lv.resolve_interaction(point);

        assert_eq!(interaction, ListViewInteraction::None);
    }

    /// Test: Interaction resolution uses layout geometry.
    ///
    /// INV-LV-HIT-LAYOUT-1: resolve_interaction() relies on hit_test_column()
    /// which consumes layout-produced geometry.
    #[test]
    fn test_stage5_uses_layout_geometry() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0)]);

        // Apply h_scroll offset.
        lv.set_h_scroll_offset(30.0);
        lv.prepare_test_geometry(40.0);

        // Column 0 starts at x=-30 after scroll, ends at x=70.
        // Point at x=50 should hit column cell.
        let point = Point::new(50.0, 20.0);
        let interaction = lv.resolve_interaction(point);

        match interaction {
            ListViewInteraction::HoverColumnHeader { column_id, .. } => {
                assert_eq!(column_id, ColumnId(1));
            }
            _ => panic!(
                "Expected HoverColumnHeader with scroll offset, got {:?}",
                interaction
            ),
        }
    }

    // ========================================================================
    // Stage 6 Tests: Interaction Phase & Capture Boundary
    // ========================================================================

    /// Test: Hover phase + Resize zone → Resize intent, Hover phase.
    ///
    /// FORBID-LV-PHASE-1: Phase is passed in, not inferred from geometry.
    #[test]
    fn test_stage6_hover_phase_resize_zone() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point in resize zone (near right edge of first column).
        let point = Point::new(98.0, 20.0);
        let resolved = lv.resolve_interaction_with_phase(point, InteractionPhase::Hover);

        // Intent should be Resize (from geometry).
        assert!(
            matches!(resolved.intent, ListViewInteraction::Resize { .. }),
            "Expected Resize intent, got {:?}",
            resolved.intent
        );

        // Phase should be Hover (passed in).
        assert_eq!(resolved.phase, InteractionPhase::Hover);
    }

    /// Test: Active phase + Resize active → Resize intent preserved regardless of point.
    ///
    /// INV-LV-PHASE-1: Resize in Active phase suppresses all non-resize intents.
    #[test]
    fn test_stage6_active_phase_resize_preserved() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Start resize.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        assert!(lv.is_resizing());

        // Point in cell zone (center of column 1) — would normally be HoverColumnHeader.
        let point = Point::new(175.0, 20.0);
        let resolved = lv.resolve_interaction_with_phase(point, InteractionPhase::Active);

        // Intent should still be Resize (suppression).
        match resolved.intent {
            ListViewInteraction::Resize { column_id, edge } => {
                assert_eq!(column_id, ColumnId(1)); // Column being resized
                assert_eq!(edge, ResizeEdge::Right);
            }
            _ => panic!(
                "INV-LV-PHASE-1 violation: Expected Resize intent during active resize, got {:?}",
                resolved.intent
            ),
        }

        // Phase should be Active.
        assert_eq!(resolved.phase, InteractionPhase::Active);
    }

    /// Test: Hover phase + Cell zone → HoverColumnHeader intent, Hover phase.
    ///
    /// INV-LV-PHASE-2: Hover phase is informational only.
    #[test]
    fn test_stage6_hover_phase_cell_zone() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point in cell zone (center of first column).
        let point = Point::new(50.0, 20.0);
        let resolved = lv.resolve_interaction_with_phase(point, InteractionPhase::Hover);

        // Intent should be HoverColumnHeader.
        match resolved.intent {
            ListViewInteraction::HoverColumnHeader {
                column_id,
                column_index,
            } => {
                assert_eq!(column_id, ColumnId(1));
                assert_eq!(column_index, ColumnIndex(0));
            }
            _ => panic!(
                "Expected HoverColumnHeader intent, got {:?}",
                resolved.intent
            ),
        }

        // Phase should be Hover.
        assert_eq!(resolved.phase, InteractionPhase::Hover);
    }

    /// Test: Active phase + Cell zone with resize active → Resize intent, Active phase.
    ///
    /// INV-LV-PHASE-1: During active resize, cell zone hits are suppressed to Resize.
    #[test]
    fn test_stage6_active_phase_cell_zone_during_resize() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Start resize on column 0.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);

        // Point in cell zone.
        let point = Point::new(50.0, 20.0);
        let resolved = lv.resolve_interaction_with_phase(point, InteractionPhase::Active);

        // Intent should be Resize (suppression active).
        assert!(
            matches!(resolved.intent, ListViewInteraction::Resize { .. }),
            "INV-LV-PHASE-1: Expected Resize intent during active resize, got {:?}",
            resolved.intent
        );

        // Phase should be Active.
        assert_eq!(resolved.phase, InteractionPhase::Active);
    }

    /// Test: Phase does not change intent classification rules.
    ///
    /// FORBID-LV-PHASE-1: Phase must NOT be inferred from geometry alone.
    /// The same point should yield the same base intent regardless of phase
    /// (unless resize suppression kicks in).
    #[test]
    fn test_stage6_phase_does_not_change_intent_classification() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point in cell zone.
        let cell_point = Point::new(50.0, 20.0);

        // Test all phases with same point (no resize active).
        let phases = [
            InteractionPhase::Hover,
            InteractionPhase::Press,
            InteractionPhase::Drag,
            InteractionPhase::Active,
        ];

        for phase in phases {
            let resolved = lv.resolve_interaction_with_phase(cell_point, phase);

            // Intent should be HoverColumnHeader in all cases (no resize suppression).
            match resolved.intent {
                ListViewInteraction::HoverColumnHeader { column_id, .. } => {
                    assert_eq!(column_id, ColumnId(1));
                }
                _ => panic!(
                    "Phase {:?} changed intent classification: expected HoverColumnHeader, got {:?}",
                    phase, resolved.intent
                ),
            }

            // Phase should match what was passed in.
            assert_eq!(resolved.phase, phase);
        }

        // Point in resize zone.
        let resize_point = Point::new(98.0, 20.0);

        for phase in phases {
            let resolved = lv.resolve_interaction_with_phase(resize_point, phase);

            // Intent should be Resize in all cases (no resize suppression, geometry-based).
            assert!(
                matches!(resolved.intent, ListViewInteraction::Resize { .. }),
                "Phase {:?} changed intent classification: expected Resize, got {:?}",
                phase,
                resolved.intent
            );

            // Phase should match what was passed in.
            assert_eq!(resolved.phase, phase);
        }
    }

    // ==================== Stage 7 Tests ====================
    // Capture authority exposure tests.
    // These verify wants_pointer_capture() returns correct values for all phase/intent combinations.

    /// Stage 7: Active + Resize ⇒ wants_pointer_capture == true
    /// INV-LV-CAPTURE-1: ListView requests pointer capture ONLY during active resize.
    #[test]
    fn test_stage7_active_resize_wants_capture() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::Resize {
                column_id: ColumnId(1),
                edge: ResizeEdge::Right,
            },
            phase: InteractionPhase::Active,
        };

        assert!(
            lv.wants_pointer_capture(&interaction),
            "Active + Resize must request capture"
        );
    }

    /// Stage 7: Active + HoverColumnHeader ⇒ wants_pointer_capture == false
    /// INV-LV-CAPTURE-1: Only resize intent qualifies for capture.
    #[test]
    fn test_stage7_active_hover_column_no_capture() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::HoverColumnHeader {
                column_id: ColumnId(1),
                column_index: ColumnIndex(0),
            },
            phase: InteractionPhase::Active,
        };

        assert!(
            !lv.wants_pointer_capture(&interaction),
            "Active + HoverColumnHeader must NOT request capture"
        );
    }

    /// Stage 7: Drag + Resize ⇒ wants_pointer_capture == false
    /// INV-LV-CAPTURE-2: Drag phase never requests capture.
    #[test]
    fn test_stage7_drag_resize_no_capture() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::Resize {
                column_id: ColumnId(1),
                edge: ResizeEdge::Right,
            },
            phase: InteractionPhase::Drag,
        };

        assert!(
            !lv.wants_pointer_capture(&interaction),
            "Drag + Resize must NOT request capture (INV-LV-CAPTURE-2)"
        );
    }

    /// Stage 7: Hover + Resize ⇒ wants_pointer_capture == false
    /// INV-LV-CAPTURE-2: Hover phase never requests capture.
    #[test]
    fn test_stage7_hover_resize_no_capture() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::Resize {
                column_id: ColumnId(1),
                edge: ResizeEdge::Right,
            },
            phase: InteractionPhase::Hover,
        };

        assert!(
            !lv.wants_pointer_capture(&interaction),
            "Hover + Resize must NOT request capture (INV-LV-CAPTURE-2)"
        );
    }

    /// Stage 7: Press + Resize ⇒ wants_pointer_capture == false
    /// INV-LV-CAPTURE-2: Press phase never requests capture.
    #[test]
    fn test_stage7_press_resize_no_capture() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::Resize {
                column_id: ColumnId(1),
                edge: ResizeEdge::Right,
            },
            phase: InteractionPhase::Press,
        };

        assert!(
            !lv.wants_pointer_capture(&interaction),
            "Press + Resize must NOT request capture (INV-LV-CAPTURE-2)"
        );
    }

    /// Stage 7: No geometry hit implies no capture, regardless of phase.
    /// FORBID-LV-CAPTURE-1: Capture authority must NOT be inferred from geometry.
    #[test]
    fn test_stage7_none_intent_no_capture_any_phase() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let phases = [
            InteractionPhase::Hover,
            InteractionPhase::Press,
            InteractionPhase::Drag,
            InteractionPhase::Active,
        ];

        for phase in phases {
            let interaction = ResolvedInteraction {
                intent: ListViewInteraction::None,
                phase,
            };

            assert!(
                !lv.wants_pointer_capture(&interaction),
                "None intent must NOT request capture regardless of phase ({:?})",
                phase
            );
        }
    }

    // ========================================================================
    // Stage 8: Pointer Directive Tests (Event Routing Contract)
    // ========================================================================
    //
    // These verify pointer_directive() returns correct directives for phase transitions.
    // The directive tells the router what action to take regarding pointer capture.

    /// Stage 8: None → Active + Resize ⇒ RequestCapture
    #[test]
    fn test_stage8_none_to_active_resize_requests_capture() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::Resize {
                column_id: ColumnId(1),
                edge: ResizeEdge::Right,
            },
            phase: InteractionPhase::Active,
        };

        let directive = lv.pointer_directive(&interaction, None);
        assert_eq!(
            directive,
            ListViewPointerDirective::RequestCapture,
            "None → Active + Resize must emit RequestCapture"
        );
    }

    /// Stage 8: Active + Resize → Active + Resize ⇒ Ignore
    #[test]
    fn test_stage8_active_resize_to_active_resize_ignores() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::Resize {
                column_id: ColumnId(1),
                edge: ResizeEdge::Right,
            },
            phase: InteractionPhase::Active,
        };

        let directive = lv.pointer_directive(&interaction, Some(InteractionPhase::Active));
        assert_eq!(
            directive,
            ListViewPointerDirective::Ignore,
            "Active + Resize → Active + Resize must emit Ignore (capture already held)"
        );
    }

    /// Stage 8: Active + Resize → Drag ⇒ ReleaseCapture
    #[test]
    fn test_stage8_active_resize_to_drag_releases_capture() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::Resize {
                column_id: ColumnId(1),
                edge: ResizeEdge::Right,
            },
            phase: InteractionPhase::Drag,
        };

        let directive = lv.pointer_directive(&interaction, Some(InteractionPhase::Active));
        assert_eq!(
            directive,
            ListViewPointerDirective::ReleaseCapture,
            "Active + Resize → Drag must emit ReleaseCapture"
        );
    }

    /// Stage 8: Active + Resize → Hover ⇒ ReleaseCapture
    #[test]
    fn test_stage8_active_resize_to_hover_releases_capture() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::Resize {
                column_id: ColumnId(1),
                edge: ResizeEdge::Right,
            },
            phase: InteractionPhase::Hover,
        };

        let directive = lv.pointer_directive(&interaction, Some(InteractionPhase::Active));
        assert_eq!(
            directive,
            ListViewPointerDirective::ReleaseCapture,
            "Active + Resize → Hover must emit ReleaseCapture"
        );
    }

    /// Stage 8: Hover → Hover ⇒ Ignore
    #[test]
    fn test_stage8_hover_to_hover_ignores() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::HoverColumnHeader {
                column_id: ColumnId(1),
                column_index: ColumnIndex(0),
            },
            phase: InteractionPhase::Hover,
        };

        let directive = lv.pointer_directive(&interaction, Some(InteractionPhase::Hover));
        assert_eq!(
            directive,
            ListViewPointerDirective::Ignore,
            "Hover → Hover must emit Ignore"
        );
    }

    /// Stage 8: Press → Drag without resize ⇒ Ignore
    #[test]
    fn test_stage8_press_to_drag_no_resize_ignores() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::HoverColumnHeader {
                column_id: ColumnId(1),
                column_index: ColumnIndex(0),
            },
            phase: InteractionPhase::Drag,
        };

        let directive = lv.pointer_directive(&interaction, Some(InteractionPhase::Press));
        assert_eq!(
            directive,
            ListViewPointerDirective::Ignore,
            "Press → Drag without resize must emit Ignore"
        );
    }

    // ========================================================================
    // Stage 10: Resize State Boundary Enforcement Tests
    // ========================================================================
    //
    // These tests prove that query methods NEVER mutate resize state.
    // INV-LV-RESIZE-BOUNDARY-2: Query functions are pure.

    /// Helper: Capture resize state snapshot for comparison.
    fn capture_resize_state(lv: &ListView) -> (bool, f32) {
        (lv.is_resizing(), lv.resize_pointer_x)
    }

    /// Stage 10: hit_test_column() does not mutate resize state (idle).
    /// INV-LV-RESIZE-BOUNDARY-2
    #[test]
    fn test_stage10_hit_test_column_pure_idle() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let before = capture_resize_state(&lv);

        // Call hit_test_column at various positions.
        let _ = lv.hit_test_column(Point::new(50.0, 20.0));
        let _ = lv.hit_test_column(Point::new(98.0, 20.0));
        let _ = lv.hit_test_column(Point::new(105.0, 20.0));
        let _ = lv.hit_test_column(Point::new(-10.0, 20.0));

        let after = capture_resize_state(&lv);
        assert_eq!(
            before, after,
            "hit_test_column must not mutate resize state (idle)"
        );
    }

    /// Stage 10: hit_test_column() does not mutate resize state (during resize).
    /// INV-LV-RESIZE-BOUNDARY-2
    #[test]
    fn test_stage10_hit_test_column_pure_during_resize() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Start resize.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        let before = capture_resize_state(&lv);

        // Call hit_test_column at various positions.
        let _ = lv.hit_test_column(Point::new(50.0, 20.0));
        let _ = lv.hit_test_column(Point::new(150.0, 20.0));
        let _ = lv.hit_test_column(Point::new(200.0, 20.0));

        let after = capture_resize_state(&lv);
        assert_eq!(
            before, after,
            "hit_test_column must not mutate resize state (during resize)"
        );
    }

    /// Stage 10: resolve_interaction() does not mutate resize state (idle).
    /// INV-LV-RESIZE-BOUNDARY-2
    #[test]
    fn test_stage10_resolve_interaction_pure_idle() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let before = capture_resize_state(&lv);

        // Call resolve_interaction at various positions.
        let _ = lv.resolve_interaction(Point::new(50.0, 20.0));
        let _ = lv.resolve_interaction(Point::new(98.0, 20.0));
        let _ = lv.resolve_interaction(Point::new(105.0, 20.0));

        let after = capture_resize_state(&lv);
        assert_eq!(
            before, after,
            "resolve_interaction must not mutate resize state (idle)"
        );
    }

    /// Stage 10: resolve_interaction() does not mutate resize state (during resize).
    /// INV-LV-RESIZE-BOUNDARY-2
    #[test]
    fn test_stage10_resolve_interaction_pure_during_resize() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        let before = capture_resize_state(&lv);

        // Call resolve_interaction at various positions (simulating pointer movement).
        let _ = lv.resolve_interaction(Point::new(50.0, 20.0));
        let _ = lv.resolve_interaction(Point::new(150.0, 20.0));
        let _ = lv.resolve_interaction(Point::new(-50.0, 20.0));

        let after = capture_resize_state(&lv);
        assert_eq!(
            before, after,
            "resolve_interaction must not mutate resize state (during resize)"
        );
    }

    /// Stage 10: resolve_interaction_with_phase() does not mutate resize state.
    /// INV-LV-RESIZE-BOUNDARY-2
    #[test]
    fn test_stage10_resolve_interaction_with_phase_pure() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Test idle state.
        let before = capture_resize_state(&lv);

        for phase in [
            InteractionPhase::Hover,
            InteractionPhase::Press,
            InteractionPhase::Drag,
            InteractionPhase::Active,
        ] {
            let _ = lv.resolve_interaction_with_phase(Point::new(50.0, 20.0), phase);
            let _ = lv.resolve_interaction_with_phase(Point::new(98.0, 20.0), phase);
        }

        let after = capture_resize_state(&lv);
        assert_eq!(
            before, after,
            "resolve_interaction_with_phase must not mutate resize state (idle)"
        );

        // Test during resize.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        let before_resize = capture_resize_state(&lv);

        for phase in [
            InteractionPhase::Hover,
            InteractionPhase::Press,
            InteractionPhase::Drag,
            InteractionPhase::Active,
        ] {
            let _ = lv.resolve_interaction_with_phase(Point::new(50.0, 20.0), phase);
            let _ = lv.resolve_interaction_with_phase(Point::new(150.0, 20.0), phase);
        }

        let after_resize = capture_resize_state(&lv);
        assert_eq!(
            before_resize, after_resize,
            "resolve_interaction_with_phase must not mutate resize state (during resize)"
        );
    }

    /// Stage 10: cursor_for_interaction() does not mutate resize state.
    /// INV-LV-RESIZE-BOUNDARY-2
    #[test]
    fn test_stage10_cursor_for_interaction_pure() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Test idle.
        let before = capture_resize_state(&lv);

        let _ = lv.cursor_for_interaction(&ListViewInteraction::None);
        let _ = lv.cursor_for_interaction(&ListViewInteraction::HoverColumnHeader {
            column_id: ColumnId(1),
            column_index: ColumnIndex(0),
        });
        let _ = lv.cursor_for_interaction(&ListViewInteraction::Resize {
            column_id: ColumnId(1),
            edge: ResizeEdge::Right,
        });

        let after = capture_resize_state(&lv);
        assert_eq!(
            before, after,
            "cursor_for_interaction must not mutate resize state (idle)"
        );

        // Test during resize.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        let before_resize = capture_resize_state(&lv);

        let _ = lv.cursor_for_interaction(&ListViewInteraction::None);
        let _ = lv.cursor_for_interaction(&ListViewInteraction::Resize {
            column_id: ColumnId(1),
            edge: ResizeEdge::Right,
        });

        let after_resize = capture_resize_state(&lv);
        assert_eq!(
            before_resize, after_resize,
            "cursor_for_interaction must not mutate resize state (during resize)"
        );
    }

    /// Stage 10: wants_pointer_capture() does not mutate resize state.
    /// INV-LV-RESIZE-BOUNDARY-2
    #[test]
    fn test_stage10_wants_pointer_capture_pure() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let before = capture_resize_state(&lv);

        for phase in [
            InteractionPhase::Hover,
            InteractionPhase::Press,
            InteractionPhase::Drag,
            InteractionPhase::Active,
        ] {
            let interaction = ResolvedInteraction {
                intent: ListViewInteraction::Resize {
                    column_id: ColumnId(1),
                    edge: ResizeEdge::Right,
                },
                phase,
            };
            let _ = lv.wants_pointer_capture(&interaction);
        }

        let after = capture_resize_state(&lv);
        assert_eq!(
            before, after,
            "wants_pointer_capture must not mutate resize state (idle)"
        );

        // During resize.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        let before_resize = capture_resize_state(&lv);

        for phase in [
            InteractionPhase::Hover,
            InteractionPhase::Press,
            InteractionPhase::Drag,
            InteractionPhase::Active,
        ] {
            let interaction = ResolvedInteraction {
                intent: ListViewInteraction::Resize {
                    column_id: ColumnId(1),
                    edge: ResizeEdge::Right,
                },
                phase,
            };
            let _ = lv.wants_pointer_capture(&interaction);
        }

        let after_resize = capture_resize_state(&lv);
        assert_eq!(
            before_resize, after_resize,
            "wants_pointer_capture must not mutate resize state (during resize)"
        );
    }

    /// Stage 10: pointer_directive() does not mutate resize state.
    /// INV-LV-RESIZE-BOUNDARY-2
    #[test]
    fn test_stage10_pointer_directive_pure() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let before = capture_resize_state(&lv);

        // Test various phase transitions.
        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::Resize {
                column_id: ColumnId(1),
                edge: ResizeEdge::Right,
            },
            phase: InteractionPhase::Active,
        };

        let _ = lv.pointer_directive(&interaction, None);
        let _ = lv.pointer_directive(&interaction, Some(InteractionPhase::Hover));
        let _ = lv.pointer_directive(&interaction, Some(InteractionPhase::Press));
        let _ = lv.pointer_directive(&interaction, Some(InteractionPhase::Active));

        let after = capture_resize_state(&lv);
        assert_eq!(
            before, after,
            "pointer_directive must not mutate resize state (idle)"
        );

        // During resize.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        let before_resize = capture_resize_state(&lv);

        let _ = lv.pointer_directive(&interaction, None);
        let _ = lv.pointer_directive(&interaction, Some(InteractionPhase::Active));

        let after_resize = capture_resize_state(&lv);
        assert_eq!(
            before_resize, after_resize,
            "pointer_directive must not mutate resize state (during resize)"
        );
    }

    /// Stage 10: Resize state changes ONLY via explicit mutation methods.
    /// INV-LV-RESIZE-BOUNDARY-1
    #[test]
    fn test_stage10_resize_only_changes_via_explicit_methods() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Initially idle.
        assert!(!lv.is_resizing(), "Should start idle");

        // Query methods do not start resize.
        let _ = lv.resolve_interaction(Point::new(98.0, 20.0)); // Resize zone
        assert!(
            !lv.is_resizing(),
            "resolve_interaction must not start resize"
        );

        // begin_resize() is the ONLY way to start.
        assert!(lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0));
        assert!(lv.is_resizing(), "begin_resize starts resize");

        // Query methods do not cancel resize.
        let _ = lv.resolve_interaction(Point::new(50.0, 20.0));
        let _ = lv.resolve_interaction_with_phase(Point::new(50.0, 20.0), InteractionPhase::Hover);
        assert!(lv.is_resizing(), "Query methods must not cancel resize");

        // cancel_resize() is an explicit way to end.
        lv.cancel_resize();
        assert!(!lv.is_resizing(), "cancel_resize ends resize");

        // Start again to test commit.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        assert!(lv.is_resizing());

        lv.update_resize_position(120.0);
        assert!(
            lv.is_resizing(),
            "update_resize_position does not end resize"
        );

        // commit_resize() is an explicit way to end.
        assert!(lv.commit_resize());
        assert!(!lv.is_resizing(), "commit_resize ends resize");
    }

    /// Stage 10: Router-driven flow simulation.
    /// Verifies that resize lifecycle works correctly when driven by router directives.
    #[test]
    fn test_stage10_router_driven_resize_flow() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Phase 1: Hover over resize zone (no state change).
        let point = Point::new(98.0, 20.0);
        let resolved = lv.resolve_interaction_with_phase(point, InteractionPhase::Hover);
        assert!(matches!(
            resolved.intent,
            ListViewInteraction::Resize { .. }
        ));
        assert!(!lv.is_resizing(), "Hover does not start resize");

        // Phase 2: Press in resize zone (router decides to begin resize).
        let resolved = lv.resolve_interaction_with_phase(point, InteractionPhase::Press);
        assert!(matches!(
            resolved.intent,
            ListViewInteraction::Resize { .. }
        ));

        // Router calls begin_resize based on directive logic.
        assert!(lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 98.0));
        assert!(lv.is_resizing(), "Router-initiated resize is active");

        // Phase 3: Active phase (resize is happening).
        let resolved =
            lv.resolve_interaction_with_phase(Point::new(120.0, 20.0), InteractionPhase::Active);
        assert!(matches!(
            resolved.intent,
            ListViewInteraction::Resize { .. }
        ));
        assert!(lv.is_resizing());

        // Router updates position.
        lv.update_resize_position(120.0);

        // Phase 4: Transition out of Active (router releases capture and commits).
        let resolved =
            lv.resolve_interaction_with_phase(Point::new(120.0, 20.0), InteractionPhase::Hover);
        let directive = lv.pointer_directive(&resolved, Some(InteractionPhase::Active));
        assert_eq!(directive, ListViewPointerDirective::ReleaseCapture);

        // Router commits.
        assert!(lv.commit_resize());
        assert!(!lv.is_resizing(), "Resize ended after commit");

        // Verify column width changed.
        let col0_width = lv
            .columns
            .iter()
            .find(|c| c.id == ColumnId(1))
            .unwrap()
            .width;
        assert!(
            (col0_width - 122.0).abs() < 1.0,
            "Column width should be ~122 (original 100 + delta 22)"
        );
    }

    // ========================================================================
    // Stage 11: Column Interaction Intent Tests
    // ========================================================================
    //
    // These tests prove that resolve_column_interaction() is pure,
    // returns correct intents, and respects resize zone boundaries.
    //
    // INV-LV-COL-INTENT-1: Resolution is side-effect free.
    // INV-LV-COL-INTENT-2: No column mutation.

    /// Stage 11: Hover on header body → HoverHeader.
    #[test]
    fn test_stage11_hover_header_body_returns_hover_intent() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point in middle of first column header (Cell zone).
        let point = Point::new(50.0, 20.0);
        let intent = lv.resolve_column_interaction(point, InteractionPhase::Hover);

        match intent {
            ColumnInteractionIntent::HoverHeader {
                column_id,
                column_index,
            } => {
                assert_eq!(column_id, ColumnId(1));
                assert_eq!(column_index, ColumnIndex(0));
            }
            other => panic!("Expected HoverHeader, got {:?}", other),
        }
    }

    /// Stage 11: Press on header body → PressHeader.
    #[test]
    fn test_stage11_press_header_body_returns_press_intent() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point in middle of second column header (Cell zone).
        let point = Point::new(170.0, 20.0);
        let intent = lv.resolve_column_interaction(point, InteractionPhase::Press);

        match intent {
            ColumnInteractionIntent::PressHeader {
                column_id,
                column_index,
            } => {
                assert_eq!(column_id, ColumnId(2));
                assert_eq!(column_index, ColumnIndex(1));
            }
            other => panic!("Expected PressHeader, got {:?}", other),
        }
    }

    /// Stage 11: Drag phase on header body → DragHeader.
    #[test]
    fn test_stage11_drag_header_body_returns_drag_intent() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point in middle of first column header (Cell zone).
        let point = Point::new(50.0, 20.0);
        let intent = lv.resolve_column_interaction(point, InteractionPhase::Drag);

        match intent {
            ColumnInteractionIntent::DragHeader {
                column_id,
                column_index,
                delta_x,
            } => {
                assert_eq!(column_id, ColumnId(1));
                assert_eq!(column_index, ColumnIndex(0));
                assert_eq!(delta_x, 0.0, "Stage 11 emits delta_x=0.0 (intent only)");
            }
            other => panic!("Expected DragHeader, got {:?}", other),
        }
    }

    /// Stage 11: Active phase on header body → DragHeader.
    #[test]
    fn test_stage11_active_header_body_returns_drag_intent() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point in middle of second column header (Cell zone).
        let point = Point::new(170.0, 20.0);
        let intent = lv.resolve_column_interaction(point, InteractionPhase::Active);

        match intent {
            ColumnInteractionIntent::DragHeader {
                column_id,
                column_index,
                delta_x,
            } => {
                assert_eq!(column_id, ColumnId(2));
                assert_eq!(column_index, ColumnIndex(1));
                assert_eq!(delta_x, 0.0, "Stage 11 emits delta_x=0.0 (intent only)");
            }
            other => panic!("Expected DragHeader, got {:?}", other),
        }
    }

    /// Stage 11: Resize edge never emits column header intents.
    #[test]
    fn test_stage11_resize_edge_returns_none() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point in resize zone (right edge of first column).
        let resize_point = Point::new(98.0, 20.0);

        for phase in [
            InteractionPhase::Hover,
            InteractionPhase::Press,
            InteractionPhase::Drag,
            InteractionPhase::Active,
        ] {
            let intent = lv.resolve_column_interaction(resize_point, phase);
            assert_eq!(
                intent,
                ColumnInteractionIntent::None,
                "Resize zone must return None for phase {:?}",
                phase
            );
        }

        // Point in resize zone (left edge of second column).
        let resize_left_point = Point::new(101.0, 20.0);

        for phase in [
            InteractionPhase::Hover,
            InteractionPhase::Press,
            InteractionPhase::Drag,
            InteractionPhase::Active,
        ] {
            let intent = lv.resolve_column_interaction(resize_left_point, phase);
            assert_eq!(
                intent,
                ColumnInteractionIntent::None,
                "Resize zone (left) must return None for phase {:?}",
                phase
            );
        }
    }

    /// Stage 11: During active resize → no column intents emitted.
    #[test]
    fn test_stage11_during_resize_returns_none() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Start resize.
        assert!(lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0));
        assert!(lv.is_resizing());

        // Point in middle of header body (Cell zone) — should still return None.
        let point = Point::new(50.0, 20.0);

        for phase in [
            InteractionPhase::Hover,
            InteractionPhase::Press,
            InteractionPhase::Drag,
            InteractionPhase::Active,
        ] {
            let intent = lv.resolve_column_interaction(point, phase);
            assert_eq!(
                intent,
                ColumnInteractionIntent::None,
                "During active resize, column intent must be None for phase {:?}",
                phase
            );
        }
    }

    /// Stage 11: Query purity — resolve_column_interaction does not mutate state.
    /// INV-LV-COL-INTENT-1
    #[test]
    fn test_stage11_resolve_column_interaction_pure() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        let before = capture_resize_state(&lv);
        let columns_before: Vec<f32> = lv.columns.iter().map(|c| c.width).collect();

        // Call resolve_column_interaction many times with various inputs.
        let point = Point::new(50.0, 20.0);
        for phase in [
            InteractionPhase::Hover,
            InteractionPhase::Press,
            InteractionPhase::Drag,
            InteractionPhase::Active,
        ] {
            let _ = lv.resolve_column_interaction(point, phase);
        }

        let after = capture_resize_state(&lv);
        let columns_after: Vec<f32> = lv.columns.iter().map(|c| c.width).collect();

        assert_eq!(
            before, after,
            "resolve_column_interaction must not mutate resize state"
        );
        assert_eq!(
            columns_before, columns_after,
            "resolve_column_interaction must not mutate column widths"
        );
    }

    /// Stage 11: Query purity during resize — resolve_column_interaction does not mutate state.
    /// INV-LV-COL-INTENT-1
    #[test]
    fn test_stage11_resolve_column_interaction_pure_during_resize() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Start resize.
        lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
        lv.update_resize_position(110.0);

        let before = capture_resize_state(&lv);
        let columns_before: Vec<f32> = lv.columns.iter().map(|c| c.width).collect();

        // Call resolve_column_interaction many times.
        let point = Point::new(50.0, 20.0);
        for phase in [
            InteractionPhase::Hover,
            InteractionPhase::Press,
            InteractionPhase::Drag,
            InteractionPhase::Active,
        ] {
            let _ = lv.resolve_column_interaction(point, phase);
        }

        let after = capture_resize_state(&lv);
        let columns_after: Vec<f32> = lv.columns.iter().map(|c| c.width).collect();

        assert_eq!(
            before, after,
            "resolve_column_interaction must not mutate resize state during resize"
        );
        assert_eq!(
            columns_before, columns_after,
            "resolve_column_interaction must not mutate column widths during resize"
        );
    }

    /// Stage 11: Point outside header returns None.
    #[test]
    fn test_stage11_point_outside_header_returns_none() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![ColumnDef::new(1, 100.0), ColumnDef::new(2, 150.0)]);
        lv.prepare_test_geometry(40.0);

        // Point below header (in body area).
        let point_body = Point::new(50.0, 50.0);
        let intent = lv.resolve_column_interaction(point_body, InteractionPhase::Hover);
        assert_eq!(
            intent,
            ColumnInteractionIntent::None,
            "Point below header must return None"
        );

        // Point above header (negative Y).
        let point_above = Point::new(50.0, -5.0);
        let intent = lv.resolve_column_interaction(point_above, InteractionPhase::Hover);
        assert_eq!(
            intent,
            ColumnInteractionIntent::None,
            "Point above header must return None"
        );

        // Point to the right of all columns.
        let point_right = Point::new(300.0, 20.0);
        let intent = lv.resolve_column_interaction(point_right, InteractionPhase::Hover);
        assert_eq!(
            intent,
            ColumnInteractionIntent::None,
            "Point right of columns must return None"
        );
    }

    /// Stage 11: Column order is not mutated (FORBID-LV-COL-INTENT-1).
    #[test]
    fn test_stage11_column_order_not_mutated() {
        let mut lv = ListView::new(40.0, 30.0);
        lv.set_columns(vec![
            ColumnDef::new(1, 100.0),
            ColumnDef::new(2, 150.0),
            ColumnDef::new(3, 80.0),
        ]);
        lv.prepare_test_geometry(40.0);

        let order_before: Vec<ColumnId> = lv.columns.iter().map(|c| c.id).collect();

        // Simulate drag gestures on all columns.
        for x in [50.0, 170.0, 280.0] {
            let point = Point::new(x, 20.0);
            let _ = lv.resolve_column_interaction(point, InteractionPhase::Hover);
            let _ = lv.resolve_column_interaction(point, InteractionPhase::Press);
            let _ = lv.resolve_column_interaction(point, InteractionPhase::Drag);
            let _ = lv.resolve_column_interaction(point, InteractionPhase::Active);
        }

        let order_after: Vec<ColumnId> = lv.columns.iter().map(|c| c.id).collect();
        assert_eq!(
            order_before, order_after,
            "FORBID-LV-COL-INTENT-1: Column order must not change in Stage 11"
        );
    }
}
