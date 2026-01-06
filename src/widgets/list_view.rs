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
//
// ============================================================================
// STAGE 42E: INTERACTION-DRIVEN COLUMN PREVIEW GEOMETRY
// ============================================================================
//
// Stage 42E makes pointer interaction authoritative for preview geometry.
// During resize drag, resize_pointer_x is the ONLY authority for separator X.
//
// INV-LV-42E-1 (Authority): While a column resize drag is active, resize_pointer_x
//   is the ONLY authority for separator X.
//
// INV-LV-42E-2 (Projection): Drag state MUST project into ComputedColumnGeometry
//   every frame during drag.
//
// INV-LV-42E-3 (Hover Isolation): Hover affects visual state only. Hover MUST NOT
//   mutate geometry.
//
// INV-LV-42E-4 (Scroll Isolation): Scroll input MUST NOT mutate column geometry
//   or preview widths.
//
// INV-LV-42E-5 (Single Geometry Source): Header, body, footer MUST consume the
//   same frame-local geometry instance.
//
// INV-LV-42E-6 (No Implicit X Injection): Separator X MUST NEVER be derived from:
//   - window width
//   - scroll events
//   - raw pointer position
//   unless active_resize.is_some() AND via the resize projection path.
//
// INV-LV-42E-7 (Layout Scheduling): Any pointer move that mutates resize
//   interaction state MUST request layout via cx.invalidate_layout().
//   Without this, geometry updates only happen incidentally (e.g., on scroll).
//
// INV-LV-42E-8 (Resize Drag Lifetime): If active_resize.is_some(), the drag
//   MUST end on PointerUp of the initiating pointer OR Cancel/LostCapture.
//   No hit-testing is allowed to gate termination.
//
// INV-LV-42E-9 (Pointer Capture): Resize drag MUST acquire pointer capture on
//   start and MUST release capture on end. While captured, ListView receives
//   move/up even when cursor leaves the header area.
//
// INV-LV-42E-10 (Button Gating): During resize drag, PointerMove MUST update
//   resize_pointer_x only while the primary button is down. Termination is
//   driven by Up/Cancel events and capture-loss only.
//
// INV-LV-42E-11 (Scroll Isolation During Resize): Wheel/scroll events MUST NOT
//   mutate resize state. ListView does not handle scroll events (delegated to
//   ScrollArea), so this is naturally satisfied.
//
// ============================================================================
// STAGE 42F: UNIFIED RESIZE HIT-ZONES + SEPARATOR STYLING + HARD CLIP
// ============================================================================
//
// INV-LV-42F-1 (Unified resize affordance): Resize hover + resize drag start
//   MUST work identically in header, body, and footer. Same zones, same
//   separator index mapping.
//
// INV-LV-42F-2 (Single hover source): There is exactly one
//   resize_hover_separator_index used by all bands. Any band can set it.
//
// INV-LV-42F-3 (Single active resize source): There is exactly one
//   active_resize for the ListView. Any band can initiate it.
//
// INV-LV-42F-4 (Cell hard clip): During paint, each cell's content MUST be
//   hard-clipped to its column rect (minus padding), so adjacent column text
//   can never overlap even during live resize.
//
// INV-LV-42F-5 (Separator styling): Separator thickness rules:
//   - normal: SEPARATOR_WIDTH_NORMAL (1.0 px)
//   - hover: SEPARATOR_WIDTH_HOVER (4.0 px, +1 from old 3.0)
//   - active resize: SEPARATOR_WIDTH_ACTIVE (5.0 px, +1 from old 4.0)
//
// INV-LV-42F-6 (Min-width clamp visibility): If resize is clamped by min width,
//   the separator must still track the pointer up to the clamp; no "stuck"
//   behavior that looks like input died.
//
// INV-LV-42F-7 (No new animation yet): No smoothing/interpolation for now.
//   Fix correctness first.
//
// ============================================================================
// STAGE 43: BAND OWNERSHIP (ROOT CAUSE FIX)
// ============================================================================
//
// Stage 43 fixes the root cause of several ListView bugs by making each band
// (header, body, footer) a true spatial authority that owns its vertical space.
//
// DIAGNOSIS: Header/footer were "visually present but spatially non-authoritative":
//   - Body content could be selected "through" header/footer
//   - Hit-testing didn't respect band boundaries
//   - Events leaked from header/footer to body children
//
// ROOT CAUSE: ListView's handle_event only blocked events in resize zones,
// allowing all other header/footer events to pass through to List.
//
// FIX: In Capture phase, ListView now blocks ALL PointerDown events in
// header/footer bands (not just resize zones). This ensures:
//   - Clicking header/footer NEVER selects a body row
//   - Rows cannot be selected "through" header/footer
//   - Body band is the ONLY band that can trigger selection
//
// INVARIANTS:
//
// INV-LV-43-BAND-1 (Header band ownership): Header band owns y = [0, frame_header_height).
//   Events in this range MUST NOT reach body children (List).
//
// INV-LV-43-BAND-2 (Footer band ownership): Footer band owns y >= (frame_header_height + frame_body_height).
//   Events in this range MUST NOT reach body children (List).
//
// INV-LV-43-BAND-3 (Body band pass-through): Only body band events
//   (y in [frame_header_height, frame_header_height + frame_body_height)) may reach List.
//
// INV-LV-43-BAND-4 (Resize preemption): Resize zones in ANY band still work.
//   Band blocking happens AFTER resize check, so resize is not affected.
//
// INV-LV-43-BAND-5 (Hard vertical space): The three bands have zero overlap:
//   - Header: [0, H)
//   - Body: [H, H + B)
//   - Footer: [H + B, H + B + F)
//   where H = header_height, B = body_height, F = footer_height.
//
// ACCEPTANCE CRITERIA (from Stage 43 spec):
//   1. Scrolling never produces blank selectable rows (virtualization fix)
//   2. Body text is never visible under header or footer (clip fix)
//   3. Clicking header/footer never selects a row (band ownership fix ✓)
//   4. Resize drag works from header AND body (resize fix ✓)
//   5. Resize drag preempts list selection (resize preemption fix ✓)
//   6. Virtualization is stable at all scroll positions (virtualization fix)
//

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use crate::core::deferred_wiring::{Deferred, DeferredWiring};
use crate::core::event::{Event, EventPhase, PointerButton};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{Point, RectF, Size};
use crate::core::scene::Color;
use crate::core::scroll_container::HorizontalScrollLink;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::{ColumnId, ColumnIndex, ColumnStructureDirective};
use crate::utils::id::WidgetInternalId;

// Stage 28: Import frozen column reorder intent state machine.
use crate::widgets::list_view_intent::{ColumnReorderIntentState, ReorderIntentEvent, transition};

// ============================================================================
// 4.2 Column Geometry Module (Internal Helper)
// ============================================================================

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

// ============================================================================
// Stage 42C: Shared Pixel-Snap Helper for Separator Rendering
// ============================================================================
//
// INV-LV-42C-SNAP-1: All separator rendering uses this SINGLE helper.
// INV-LV-42C-SNAP-2: Convention: separator is LEFT-ALIGNED at floor(sep_x).
// INV-LV-42C-SNAP-3: Width is always ceil(sep_w) to ensure visibility.
//
// This ensures header, body, and footer separators align to the SAME pixels.
// ============================================================================

/// Compute snapped separator position and width for consistent rendering.
///
/// # Arguments
/// * `sep_x` - Logical X position of separator (trailing edge of column)
/// * `sep_w` - Logical width of separator
///
/// # Returns
/// `(snapped_x, snapped_w)` - Pixel-snapped position and width
///
/// # Convention
/// Separators are LEFT-ALIGNED at `floor(sep_x)`. This avoids sub-pixel
/// centering differences between zones. Width is `ceil(sep_w)` minimum 1.0.
#[inline]
pub fn snap_separator(sep_x: f32, sep_w: f32) -> (f32, f32) {
    let snapped_x = sep_x.floor();
    let snapped_w = sep_w.ceil().max(1.0);
    (snapped_x, snapped_w)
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
    /// Header label text (displayed in header row).
    pub header: String,
}

impl ColumnDef {
    /// Create a new visible column definition with header label.
    pub fn new(id: u64, width: f32, header: impl Into<String>) -> Self {
        Self {
            id: ColumnId(id),
            width,
            visible: true,
            header: header.into(),
        }
    }

    /// Create a hidden column definition.
    pub fn hidden(id: u64, width: f32, header: impl Into<String>) -> Self {
        Self {
            id: ColumnId(id),
            width,
            visible: false,
            header: header.into(),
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
// INV-LV-HIT-SCROLL-1: Hit-testing does NOT depend on scroll offset.
//   Stage 44: Horizontal scrolling removed; ScrollArea is sole scroll authority.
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

// ============================================================================
// Stage 42F: Separator Width Constants
// ============================================================================
//
// INV-LV-42F-5: Separator thickness rules are enforced by these constants.
// All separator drawing code MUST use these constants.
//
// These values are +1 px from Stage 42C values to make separators more visible:
// - Normal: 1.0 (unchanged)
// - Hover: 4.0 (was 3.0, +1 px)
// - Active: 5.0 (was 4.0, +1 px)

/// Normal separator width (when not hovered or active).
pub const SEPARATOR_WIDTH_NORMAL: f32 = 1.0;

/// Hover separator width (when pointer is in resize zone).
/// INV-LV-42F-5: hover = old hover (3.0) + 1 px = 4.0 px.
pub const SEPARATOR_WIDTH_HOVER: f32 = 4.0;

/// Active resize separator width (during drag).
/// INV-LV-42F-5: active = old active (4.0) + 1 px = 5.0 px.
pub const SEPARATOR_WIDTH_ACTIVE: f32 = 5.0;

/// Which band of the ListView was hit.
///
/// INV-LV-42F-1: Used to identify which band originated a resize interaction.
/// All bands use the same separator index mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListViewBand {
    /// Header band (y = 0..header_h).
    Header,
    /// Body band (y = header_h..header_h + body_h).
    Body,
    /// Footer band (y = header_h + body_h..total_h).
    Footer,
}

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

/// Maximum click arity for a given interaction zone.
///
/// This is a recipient-aware policy: different zones care about different
/// numbers of clicks. Separators only care about double-click (auto-size),
/// while cell areas may care about triple-click (text selection).
///
/// INV-LV-ARITY-POLICY-1: Zone determines max click arity, not global config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClickArity {
    /// Single-click only (e.g., buttons).
    One,
    /// Up to double-click (e.g., separators for auto-size).
    Two,
    /// Unlimited (e.g., text cells for word/line/paragraph selection).
    Unlimited,
}

impl ColumnHeaderZone {
    /// Returns the maximum click arity this zone cares about.
    ///
    /// INV-LV-SEP-ARITY-2: Separators have max_click_arity = 2.
    /// Triple-click is meaningless for separators.
    pub(crate) fn max_click_arity(self) -> ClickArity {
        match self {
            ColumnHeaderZone::ResizeLeft | ColumnHeaderZone::ResizeRight => ClickArity::Two,
            ColumnHeaderZone::Cell => ClickArity::Unlimited,
        }
    }
}

/// Pending semantic column action.
///
/// This is distinct from drag-resize: semantic actions like auto-size are
/// frame-scheduled intents, not pointer gestures.
///
/// INV-LV-ACTION-SEMANTIC-1: These are semantic actions, not gesture states.
/// INV-LV-ACTION-DISTINCT-1: AutoSize is structurally distinct from drag Resize.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PendingColumnAction {
    /// Auto-size a column to fit content (DoubleClick on separator).
    AutoSize { column: ColumnIndex },
    /// Auto-size ALL columns (SHIFT + DoubleClick on separator).
    ///
    /// INV-LV-SEP-SHIFT-ALL: SHIFT modifies scope, not semantics.
    /// DoubleClick remains terminal; SHIFT expands target set.
    AutoSizeAll,
    /// Reset ALL columns to default width (ALT + DoubleClick on separator).
    ResetWidths,
}

/// Result of hit-testing a point against ListView column structure.
///
/// INV-LV-HIT-BOUNDARY-1: Each variant is exclusive; no cross-boundary hits.
/// INV-LV-42F-1: All bands use the same zone and separator index mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListViewHit {
    /// Hit in a column region (header, body, or footer).
    ///
    /// Stage 42F: Unified across all bands. Same zones, same separator mapping.
    Column {
        /// Which band was hit (header/body/footer).
        band: ListViewBand,
        /// Stable column identity.
        column_id: ColumnId,
        /// Visual position (transient).
        column_index: ColumnIndex,
        /// Zone within the cell (Cell, ResizeLeft, ResizeRight).
        zone: ColumnHeaderZone,
    },
}

/// Legacy alias for backward compatibility during Stage 42F migration.
/// TODO: Remove after all callers are updated.
impl ListViewHit {
    /// Create a ColumnHeader hit (legacy helper).
    #[inline]
    pub fn column_header(
        column_id: ColumnId,
        column_index: ColumnIndex,
        zone: ColumnHeaderZone,
    ) -> Self {
        ListViewHit::Column {
            band: ListViewBand::Header,
            column_id,
            column_index,
            zone,
        }
    }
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
// Column Reorder Intent Model (Stage 12)
// ============================================================================
//
// DESIGN PRINCIPLE:
//
// Stage 12 defines *what the user intends to do with column reordering*, not
// *what actually happens*. This is intent + directive only, with ZERO structural
// mutation.
//
// INVARIANTS:
//
// INV-LV-REORDER-1: Column reorder resolution is intent-only and side-effect free.
// INV-LV-REORDER-2: Column reorder does NOT mutate column order, insert, or remove columns.
// INV-LV-REORDER-3: ColumnReorderDirective is a permission signal, not execution.
// INV-LV-REORDER-4: All geometry queries during reorder resolution are read-only.
//
// FORBIDDEN:
//
// FORBID-LV-REORDER-1: No column movement, insertion, or removal.
// FORBID-LV-REORDER-2: No visual displacement or animation.
// FORBID-LV-REORDER-3: No state mutation or drag capture in Stage 12.
// FORBID-LV-REORDER-4: No layout invalidation.

/// Column reorder intent (Stage 12).
///
/// This enum represents **pure, declarative signals** about column reorder interactions.
/// It does NOT cause any mutation — it describes what the user intends to do.
///
/// # Invariants
///
/// - INV-LV-REORDER-1: Resolution is side-effect free.
/// - INV-LV-REORDER-2: No column mutation.
/// - FORBID-LV-REORDER-1: No column movement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColumnReorderIntent {
    /// No reorder interaction at this point.
    None,

    /// User has initiated a drag on a column header (potential reorder candidate).
    /// This is signaled when a press transitions to drag on a column header body.
    DragCandidate {
        /// Stable column identity.
        column_id: ColumnId,
        /// Visual position at drag start (transient).
        column_index: ColumnIndex,
    },

    /// User is actively dragging a column across other columns.
    /// The hover_index indicates which column slot the dragged column is over.
    Dragging {
        /// Stable column identity of the column being dragged.
        column_id: ColumnId,
        /// Original visual position at drag start.
        from_index: ColumnIndex,
        /// Current visual position the column is hovering over.
        hover_index: ColumnIndex,
    },

    /// User has released the drag over a valid drop target.
    /// This signals intent to reorder, but does NOT execute it.
    DropCandidate {
        /// Stable column identity of the column being dropped.
        column_id: ColumnId,
        /// Original visual position at drag start.
        from_index: ColumnIndex,
        /// Target visual position for the drop.
        to_index: ColumnIndex,
    },
}

/// Column reorder directive (Stage 12).
///
/// This enum represents **permission signals** for column reorder operations.
/// It does NOT execute anything — it signals what *could* happen if approved.
///
/// # Invariants
///
/// - INV-LV-REORDER-3: Directive is a permission signal, not execution.
/// - FORBID-LV-REORDER-1: No column movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnReorderDirective {
    /// No reorder action requested.
    None,

    /// Caller MAY reorder the column if desired.
    /// This is a permission signal, not an execution command.
    WantsReorder {
        /// Stable column identity of the column to move.
        column_id: ColumnId,
        /// Original visual position.
        from: ColumnIndex,
        /// Target visual position.
        to: ColumnIndex,
    },
}

// ============================================================================
// Column Structure Directive (Stage 13)
// ============================================================================
//
// Stage 13 introduces a *generalized* column structure directive that unifies
// all structural column operations (reorder, insert, remove, replace, visibility).
// This stage implements ONLY the reorder → structure directive mapping.
//
// INVARIANTS:
//
// INV-LV-STRUCT-1: Column structure directives are declarative and side-effect free.
// INV-LV-STRUCT-2: No column mutation — directives describe intent, not execution.
// INV-LV-STRUCT-3: Stage 13 is additive — Stage 12 semantics remain valid.
//
// FORBIDDEN:
//
// FORBID-LV-STRUCT-1: No column mutation (order, width, visibility, layout).
// FORBID-LV-STRUCT-2: No controller logic.
// FORBID-LV-STRUCT-3: No persistence, undo/redo, or model ownership.
//
// NOTE: ColumnStructureDirective is defined in crate::model::column_controller
// and re-exported via crate::model. ListView imports it from there.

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

/// Minimum column width in pixels (for manual resize).
///
/// INV-LV-RESIZE-BOUND-1: No column may be resized below this value.
/// This prevents zero-width columns and maintains visual usability.
pub const MIN_COLUMN_WIDTH_PX: f32 = 20.0;

// ============================================================================
// Phase 2: Content-Based Column Auto-Sizing Constants
// ============================================================================

/// Minimum column width for auto-sizing.
///
/// INV-LV-AUTOSIZE-CLAMP-2: Auto-sized columns are clamped to this minimum.
/// Higher than MIN_COLUMN_WIDTH_PX because auto-size should produce usable columns.
/// Since we can only measure header text (not cell content), a practical minimum
/// ensures columns don't become too narrow for typical cell content.
pub const MIN_AUTO_COLUMN_WIDTH: f32 = 80.0;

/// Maximum column width for auto-sizing.
///
/// INV-LV-AUTOSIZE-CLAMP-1: Auto-sized columns are clamped to this maximum.
/// Prevents excessively wide columns from content like long URLs or paths.
pub const MAX_AUTO_COLUMN_WIDTH: f32 = 400.0;

/// Default column width for reset operations.
///
/// Used by ALT + DoubleClick to reset columns to a sensible default.
pub const DEFAULT_COLUMN_WIDTH: f32 = 100.0;

/// Horizontal padding within header cells for auto-size calculation.
///
/// Total cell width = text_width + (2 * HEADER_CELL_PADDING_X).
/// This matches the padding_x used in ListViewHeaderContainer::paint().
pub const HEADER_CELL_PADDING_X: f32 = 8.0;

/// Default text size for header measurement.
///
/// Matches the default text_size in ListViewHeaderContainer.
/// Used when measuring header text width for auto-sizing.
pub const DEFAULT_HEADER_TEXT_SIZE: f32 = 14.0;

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

// ============================================================================
// Armed Resize State (Stage 45: Separator Interaction Fix)
// ============================================================================
//
// INV-LV-SEP-ARMED-1: Armed state indicates potential resize, does NOT change visuals.
// INV-LV-SEP-ARMED-2: Armed state transitions to active resize only after drag motion.
// INV-LV-SEP-ARMED-3: Armed state is cleared on PointerUp without drag (click).
// INV-LV-SEP-ARMED-4: Armed state does NOT depend on PointerUp for safety.
//
// DESIGN RATIONALE:
// Previously, begin_resize() was called immediately on PointerDown, which set
// active_resize and caused immediate visual feedback. If PointerUp was never
// delivered (escape, window focus loss, etc.), the visual state became stuck.
//
// The armed state separates "intent to resize" from "active resize":
// - Armed: pointer pressed in resize zone, waiting for drag motion
// - Active: actual drag is occurring, visual feedback shown
//
// This ensures a simple click (Down + Up without drag) has no visual effect,
// and visual state only activates when actual drag motion is detected.

/// Armed resize state - indicates potential resize before drag motion detected.
///
/// INV-LV-SEP-ARMED-1: This state does NOT produce visual changes.
/// INV-LV-SEP-ARMED-2: Transitions to active resize only after PointerMove with delta.
#[derive(Debug, Clone)]
pub struct ArmedResizeState {
    /// Visual index of the column that would be resized.
    pub target_column_index: ColumnIndex,
    /// Which edge would be dragged.
    pub edge: ResizeEdge,
    /// Pointer X position at arm time.
    pub initial_pointer_x: f32,
}

impl ArmedResizeState {
    /// Create armed state from hit result.
    pub fn new(target_column_index: ColumnIndex, edge: ResizeEdge, pointer_x: f32) -> Self {
        Self {
            target_column_index,
            edge,
            initial_pointer_x: pointer_x,
        }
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
///
/// # Stage 42: Interaction State
///
/// This struct now includes interaction state for visual feedback:
/// - `resize_hover_separator_index`: Which separator is being hovered for resize
/// - `resize_active_separator_index`: Which separator is being actively resized
/// - `reorder_dragging_column_id`: Which column is being dragged for reorder
/// - `reorder_target_index`: Where the dragged column would land
///
/// This allows header/body/footer to render consistent interaction visuals.
///
/// # Stage 42E: Interaction-Driven Preview Geometry
///
/// During active resize, column widths and separator positions are computed from
/// `resize_pointer_x` via `compute_with_preview_widths()`. This ensures:
///
/// - INV-LV-42E-1: resize_pointer_x is the ONLY authority for separator X during drag
/// - INV-LV-42E-2: Drag state projects into geometry every frame
/// - INV-LV-42E-5: Header, body, footer consume the same geometry instance
///
/// Separator X is computed from accumulated column widths, NOT from raw pointer position.
#[derive(Debug, Clone, Default)]
pub struct ComputedColumnGeometry {
    /// Visible columns with computed positions.
    pub visible_columns: Vec<ColumnGeom>,
    /// Header labels for visible columns (parallel array to visible_columns).
    pub header_labels: Vec<String>,
    /// Separators between columns.
    pub separators: Vec<SeparatorGeom>,
    /// Total content width (sum of all visible column widths).
    pub total_width: f32,
    /// Zone boundaries (for future pinning support).
    pub leading_width: f32,
    pub scrollable_width: f32,
    pub trailing_width: f32,

    // ========================================================================
    // Stage 42: Interaction State for Visual Binding
    // ========================================================================
    /// Separator index being hovered for resize (0 = separator after first column).
    /// Used by header paint to show resize handle highlight.
    pub resize_hover_separator_index: Option<usize>,

    /// Separator index being actively resized.
    /// When Some, the geometry reflects live preview widths.
    pub resize_active_separator_index: Option<usize>,

    /// Column being dragged for reorder.
    /// When Some, visual overlays should be rendered.
    pub reorder_dragging_column_id: Option<ColumnId>,

    /// Target index where dragged column would land.
    /// Used for drop indicator rendering.
    pub reorder_target_index: Option<usize>,

    // ========================================================================
    // Stage 42D: Layout Width Tracking for Invalidation
    // ========================================================================
    /// Layout width this geometry was computed for.
    ///
    /// INV-LV-42D-WIDTH-1: Geometry is only valid for this specific layout width.
    /// INV-LV-42D-WIDTH-2: If current layout width differs, geometry MUST be
    ///   recomputed before use.
    ///
    /// This field enables detection of stale geometry after window resize.
    pub layout_width: f32,
}

impl ComputedColumnGeometry {
    /// Compute column geometry from column definitions.
    ///
    /// INV-LV-COLS-1: This is the single source of truth for column positions.
    /// INV-LV-42D-WIDTH-1: Geometry bound to specific layout width.
    ///
    /// RFC-HAL-118D INV-HX-SCROLL-1: ListView does NOT apply horizontal offset.
    /// Horizontal scrolling is handled by ScrollArea via ScrollNode transform.
    /// All geometry starts at x=0; ScrollArea translates the entire subtree.
    ///
    /// # Arguments
    /// * `columns` - Column definitions
    /// * `layout_width` - Current layout width (for invalidation tracking)
    pub fn compute(columns: &[ColumnDef], layout_width: f32) -> Self {
        let mut visible_columns = Vec::with_capacity(columns.len());
        let mut header_labels = Vec::with_capacity(columns.len());
        let mut separators = Vec::new();
        let mut x = 0.0; // Columns start at x=0; ScrollArea handles horizontal translation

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
            header_labels.push(col.header.clone());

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
            header_labels,
            separators,
            total_width,
            // All columns are currently in scrollable zone (RFC-HAL-118K preparation).
            leading_width: 0.0,
            scrollable_width: total_width,
            trailing_width: 0.0,
            // Stage 42: Interaction state (default to no interaction)
            resize_hover_separator_index: None,
            resize_active_separator_index: None,
            reorder_dragging_column_id: None,
            reorder_target_index: None,
            // Stage 42D: Track layout width for invalidation
            layout_width,
        }
    }

    /// Compute column geometry with preview widths for live resize feedback.
    ///
    /// Stage 42: This variant is used during active resize to show live geometry
    /// changes without modifying the actual column model.
    /// INV-LV-42D-WIDTH-1: Geometry bound to specific layout width.
    ///
    /// RFC-HAL-118D INV-HX-SCROLL-1: ListView does NOT apply horizontal offset.
    /// Horizontal scrolling is handled by ScrollArea via ScrollNode transform.
    ///
    /// # Arguments
    /// * `columns` - Column definitions
    /// * `preview_widths` - Proposed column widths (indexed by visual position)
    /// * `resized_separator_index` - Which separator is being resized
    /// * `layout_width` - Current layout width (for invalidation tracking)
    pub fn compute_with_preview_widths(
        columns: &[ColumnDef],
        preview_widths: &[f32],
        resized_separator_index: usize,
        layout_width: f32,
    ) -> Self {
        let mut visible_columns = Vec::with_capacity(columns.len());
        let mut header_labels = Vec::with_capacity(columns.len());
        let mut separators = Vec::new();
        let mut x = 0.0; // Columns start at x=0; ScrollArea handles horizontal translation
        let mut visual_idx = 0;

        for col in columns {
            if !col.visible {
                continue;
            }

            // Use preview width if available, otherwise use actual width
            let width = preview_widths.get(visual_idx).copied().unwrap_or(col.width);

            visible_columns.push(ColumnGeom {
                col_id: col.id,
                x,
                w: width,
            });
            header_labels.push(col.header.clone());
            x += width;
            visual_idx += 1;
        }

        // Generate separators
        for i in 0..visible_columns.len().saturating_sub(1) {
            let col = &visible_columns[i];
            separators.push(SeparatorGeom {
                x: col.x + col.w,
                w: 1.0,
            });
        }

        let total_width = visible_columns.iter().map(|c| c.w).sum();

        Self {
            visible_columns,
            header_labels,
            separators,
            total_width,
            leading_width: 0.0,
            scrollable_width: total_width,
            trailing_width: 0.0,
            // Stage 42: Mark that this is an active resize preview
            resize_hover_separator_index: None,
            resize_active_separator_index: Some(resized_separator_index),
            reorder_dragging_column_id: None,
            reorder_target_index: None,
            // Stage 42D: Track layout width for invalidation
            layout_width,
        }
    }

    /// Compute column geometry with preview column order for live reorder feedback.
    ///
    /// Stage 42: This variant is used during active reorder to show columns
    /// in their preview positions without modifying the actual column model.
    /// INV-LV-42D-WIDTH-1: Geometry bound to specific layout width.
    ///
    /// RFC-HAL-118D INV-HX-SCROLL-1: ListView does NOT apply horizontal offset.
    /// Horizontal scrolling is handled by ScrollArea via ScrollNode transform.
    ///
    /// # Arguments
    /// * `columns` - Column definitions
    /// * `from_index` - Original position of dragged column
    /// * `to_index` - Target position for dragged column
    /// * `dragging_column_id` - ColumnId of the column being dragged
    /// * `layout_width` - Current layout width (for invalidation tracking)
    pub fn compute_with_preview_order(
        columns: &[ColumnDef],
        from_index: usize,
        to_index: usize,
        dragging_column_id: ColumnId,
        layout_width: f32,
    ) -> Self {
        // Collect visible columns first
        let visible: Vec<&ColumnDef> = columns.iter().filter(|c| c.visible).collect();

        // Reorder visible columns: move from_index to to_index
        let mut reordered: Vec<&ColumnDef> = Vec::with_capacity(visible.len());
        let dragged = visible.get(from_index);

        for (i, col) in visible.iter().enumerate() {
            if i == from_index {
                // Skip the dragged column in its original position
                continue;
            }
            if i == to_index && to_index < from_index {
                // Insert dragged column before current if moving left
                if let Some(d) = dragged {
                    reordered.push(d);
                }
            }
            reordered.push(col);
            if i == to_index && to_index > from_index {
                // Insert dragged column after current if moving right
                if let Some(d) = dragged {
                    reordered.push(d);
                }
            }
        }

        // Handle edge case: to_index is at the end
        if to_index >= visible.len() {
            if let Some(d) = dragged {
                reordered.push(d);
            }
        }

        // Fallback: if from == to, just use original order
        let reordered = if from_index == to_index {
            visible
        } else {
            reordered
        };

        // Build geometry from reordered columns
        let mut visible_columns = Vec::with_capacity(reordered.len());
        let mut header_labels = Vec::with_capacity(reordered.len());
        let mut separators = Vec::new();
        let mut x = 0.0; // Columns start at x=0; ScrollArea handles horizontal translation

        for col in &reordered {
            visible_columns.push(ColumnGeom {
                col_id: col.id,
                x,
                w: col.width,
            });
            header_labels.push(col.header.clone());
            x += col.width;
        }

        for i in 0..visible_columns.len().saturating_sub(1) {
            let col = &visible_columns[i];
            separators.push(SeparatorGeom {
                x: col.x + col.w,
                w: 1.0,
            });
        }

        let total_width = visible_columns.iter().map(|c| c.w).sum();

        Self {
            visible_columns,
            header_labels,
            separators,
            total_width,
            leading_width: 0.0,
            scrollable_width: total_width,
            trailing_width: 0.0,
            resize_hover_separator_index: None,
            resize_active_separator_index: None,
            reorder_dragging_column_id: Some(dragging_column_id),
            reorder_target_index: Some(to_index),
            // Stage 42D: Track layout width for invalidation
            layout_width,
        }
    }
}

// ============================================================================
// Phase 3: Column Content Width Sink (Slot → ListView Feedback Channel)
// ============================================================================
//
// INV-AUTOSIZE-OWNERSHIP-1: ListView must NEVER fabricate or assume cell content.
// INV-AUTOSIZE-OWNERSHIP-2: ListView must NOT measure strings it does not render.
// INV-AUTOSIZE-DATAFLOW-1: Auto-size width derived from ACTUAL rendered content.
// INV-AUTOSIZE-BOUNDARY-1: Cell content measurement owned by slots, not ListView.
//
// This is a one-way feedback channel from slots to ListView:
//   - Slots report actual rendered cell widths during paint
//   - ListView consumes these reports during next layout
//   - Only visible rows contribute (natural constraint of virtualization)
//
// Design:
//   - Aggregation: max width per column (not per-row data)
//   - Clearing: ListView clears at frame start
//   - Thread-safety: RefCell (single-threaded UI)
// ============================================================================

/// Width report for a single column from a rendered cell.
///
/// INV-AUTOSIZE-BOUNDARY-1: This is the boundary crossing type.
/// Slots produce these; ListView consumes them.
#[derive(Debug, Clone, Copy)]
pub struct ColumnWidthReport {
    /// Column identifier.
    pub column_id: ColumnId,
    /// Rendered cell width including padding (ready for clamp comparison).
    pub rendered_width: f32,
}

/// Sink for column content width reports from slots.
///
/// INV-AUTOSIZE-OWNERSHIP-2: ListView does not measure cell content.
/// Slots report actual rendered widths via this sink.
///
/// # Usage Pattern
/// ```ignore
/// // Demo/test setup:
/// let sink = Rc::new(RefCell::new(ColumnContentWidthSink::new()));
/// list_view.set_column_width_sink(Rc::clone(&sink));
/// slot.set_column_width_sink(Rc::clone(&sink));
///
/// // During slot paint:
/// sink.borrow_mut().report(ColumnWidthReport {
///     column_id: col.col_id,
///     rendered_width: text_width + 2.0 * padding,
/// });
///
/// // During ListView layout:
/// let max_widths = sink.borrow().drain_max_widths();
/// ```
#[derive(Debug, Default)]
pub struct ColumnContentWidthSink {
    /// Max reported width per column.
    ///
    /// Keyed by ColumnId. Value is the maximum rendered_width seen.
    max_widths: HashMap<ColumnId, f32>,
}

impl ColumnContentWidthSink {
    /// Create a new empty sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// Report a rendered cell width.
    ///
    /// INV-AUTOSIZE-BOUNDARY-1: Called by slots during paint.
    /// Takes max of existing and new width.
    pub fn report(&mut self, report: ColumnWidthReport) {
        let entry = self.max_widths.entry(report.column_id).or_insert(0.0);
        *entry = entry.max(report.rendered_width);
    }

    /// Get max width for a column (if any reports exist).
    pub fn get(&self, column_id: ColumnId) -> Option<f32> {
        self.max_widths.get(&column_id).copied()
    }

    /// Clear all reports.
    ///
    /// Called by ListView at frame start to reset for new measurements.
    pub fn clear(&mut self) {
        self.max_widths.clear();
    }

    /// Drain all max widths and clear.
    ///
    /// Returns the HashMap of column_id → max_width.
    /// Sink is empty after this call.
    #[allow(dead_code)]
    pub fn drain(&mut self) -> HashMap<ColumnId, f32> {
        std::mem::take(&mut self.max_widths)
    }
}

// ============================================================================
// 4.3 ListViewHeaderContainer
// ============================================================================

/// Stage 42B: Header container for ListView.
///
/// INV-LV-CONTAIN-2: Real container with its own layout rect and hard clip boundary.
/// INV-LV-LAYOUT-2: Height is fixed, provided by host.
///
/// # Stage 42B Geometry Authority
///
/// INV-LV-42B-GEOM-1: Column geometry is read from a shared source, NOT owned.
/// INV-LV-42B-GEOM-2: Header, body, and footer all read from the SAME geometry instance.
/// INV-LV-42B-GEOM-3: No local geometry copy - prevents desync.
pub struct ListViewHeaderContainer {
    id: WidgetInternalId,
    /// Fixed height provided by host (RFC-HAL-118P).
    height: f32,
    /// Stage 42B: Shared column geometry source.
    ///
    /// INV-LV-42B-GEOM-1: Read from shared reference, not owned.
    /// This is the SAME instance used by body slots and footer.
    column_geometry_source: Option<Rc<RefCell<ComputedColumnGeometry>>>,
    /// RFC-HAL-086 Stage N: Horizontal scroll link for body alignment.
    ///
    /// When set, header reads the horizontal scroll offset from this link
    /// and applies the same X translation as the body.
    horizontal_scroll_link: Option<HorizontalScrollLink>,
    /// Whether to render separators (RFC-HAL-118J).
    show_separators: bool,
    /// Separator color.
    separator_color: Color,
    /// Background color (optional).
    background: Option<Color>,
    /// Header text color.
    text_color: Color,
    /// Header text size.
    text_size: f32,
    /// Cached width from layout for clip_bounds.
    cached_width: f32,
}

impl ListViewHeaderContainer {
    pub fn new(height: f32) -> Self {
        Self {
            id: WidgetInternalId::new(),
            height,
            column_geometry_source: None,
            horizontal_scroll_link: None,
            show_separators: true,
            separator_color: Color::rgba(0.5, 0.5, 0.5, 0.5),
            background: None,
            text_color: Color::WHITE,
            text_size: 14.0,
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

    pub fn with_text_color(mut self, color: Color) -> Self {
        self.text_color = color;
        self
    }

    pub fn with_text_size(mut self, size: f32) -> Self {
        self.text_size = size;
        self
    }

    /// Stage 42B: Wire shared column geometry source.
    ///
    /// INV-LV-42B-GEOM-1: Header reads from this shared source during paint.
    /// INV-LV-42B-GEOM-2: This is the SAME source used by body slots and footer.
    ///
    /// # Stage 42B Change
    /// Replaces set_column_geometry() which took a copy.
    /// Now header reads from the same Rc<RefCell<>> as all other consumers.
    pub fn wire_column_geometry_source(&mut self, source: Rc<RefCell<ComputedColumnGeometry>>) {
        self.column_geometry_source = Some(source);
    }

    /// RFC-HAL-086 Stage N: Wire horizontal scroll link for body alignment.
    ///
    /// When set, header applies the same horizontal scroll offset as the body.
    /// This ensures header labels and separators move in sync with body content.
    ///
    /// INV-HSCROLL-LINK-2: Header only reads from the link, never writes.
    pub fn wire_horizontal_scroll_link(&mut self, link: HorizontalScrollLink) {
        self.horizontal_scroll_link = Some(link);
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

        // Stage 42B: Borrow shared geometry for paint.
        // INV-LV-42B-GEOM-1: Read from shared source, same instance as body/footer.
        let Some(ref source) = self.column_geometry_source else {
            // No geometry source wired - nothing to render.
            #[cfg(debug_assertions)]
            tracing::warn!("ListViewHeaderContainer::paint: no geometry source wired");
            return;
        };
        let geom = source.borrow();

        // RFC-HAL-086 Stage N: Read horizontal scroll offset for body alignment.
        // INV-HSCROLL-LINK-2: Header only reads, never writes.
        let scroll_x = self
            .horizontal_scroll_link
            .as_ref()
            .map(|link| link.get())
            .unwrap_or(0.0);

        // Render header cell labels at each column position.
        // Stage 44: Per-column clip enforces text does not overflow column bounds.
        // Uses scoped with_clip for panic-safe cleanup.
        //
        // INV-CLIP-HEADER-1: Every text draw MUST be inside a with_clip scope.
        // INV-CLIP-HEADER-2: No nested clips — one clip per column label.
        // INV-CLIP-HEADER-3: No manual begin_clip/end_clip — with_clip only.
        let padding_x = 8.0; // Horizontal padding within cell
        for (i, col) in geom.visible_columns.iter().enumerate() {
            // Get header label (parallel array).
            if let Some(label) = geom.header_labels.get(i) {
                if !label.is_empty() {
                    // Compute column clip rect (tight to column width, full header height).
                    // RFC-HAL-086 Stage N: Apply horizontal scroll offset.
                    let column_rect =
                        RectF::new(rect.x + col.x - scroll_x, rect.y, col.w, rect.height);

                    // Only render if column intersects visible rect.
                    if column_rect.x < rect.x + rect.width
                        && column_rect.x + column_rect.width > rect.x
                    {
                        // Cell position with padding.
                        // RFC-HAL-086 Stage N: Apply horizontal scroll offset.
                        let text_x = rect.x + col.x - scroll_x + padding_x;
                        // Vertically center text in header.
                        let metrics = cx.text_engine.metrics(label, self.text_size);
                        let text_y = rect.y + (rect.height - metrics.line_height) / 2.0;

                        // Shape text before clip scope (doesn't need scene).
                        let run = cx.text_engine.shape(label, self.text_size);
                        let text_color = self.text_color;

                        // Reborrow text_engine to allow disjoint borrow of scene.
                        let text_engine = &mut *cx.text_engine;

                        // Scoped clip: end_clip guaranteed even on panic.
                        cx.scene.with_clip(column_rect, None, |scene| {
                            text_engine.draw(&run, text_x, text_y, text_color, scene);
                        });
                    }
                }
            }
        }

        // RFC-HAL-118J: Render separators in header region.
        // Stage 42: Highlight separators during resize hover/active.
        // Stage 42C: Use shared pixel-snap helper for consistent alignment.
        if self.show_separators {
            for (i, sep) in geom.separators.iter().enumerate() {
                // Stage 42: Determine separator style based on interaction state
                let is_hover = geom.resize_hover_separator_index == Some(i);
                let is_active = geom.resize_active_separator_index == Some(i);

                // Stage 42F: Use constants for separator thickness.
                // INV-LV-42F-5: Separator thickness rules enforced via constants.
                let (sep_color, logical_width, z_order) = if is_active {
                    // Active resize: bright highlight, wide
                    (Color::rgba(0.2, 0.8, 1.0, 1.0), SEPARATOR_WIDTH_ACTIVE, 10)
                } else if is_hover {
                    // Hover: visible highlight, slightly wider
                    (Color::rgba(0.4, 0.7, 0.9, 0.9), SEPARATOR_WIDTH_HOVER, 5)
                } else {
                    // Normal: default separator style
                    (self.separator_color, SEPARATOR_WIDTH_NORMAL, 2)
                };

                // Stage 42C: Apply shared pixel-snap rule.
                // INV-LV-42C-SNAP-1: All zones use snap_separator().
                let (snapped_x, snapped_w) = snap_separator(sep.x, logical_width);
                // RFC-HAL-086 Stage N: Apply horizontal scroll offset.
                let sep_x = rect.x + snapped_x - scroll_x;

                // Only render if separator is within visible rect.
                if sep_x >= rect.x && sep_x < rect.x + rect.width {
                    let sep_rect = RectF::new(sep_x, rect.y, snapped_w, rect.height);
                    cx.scene.push_rect(sep_rect, sep_color, z_order);
                }
            }
        }

        // Stage 42: Render ghost column during reorder drag
        if let Some(dragging_id) = geom.reorder_dragging_column_id {
            // Find the dragged column in geometry
            if let Some(col) = geom
                .visible_columns
                .iter()
                .find(|c| c.col_id == dragging_id)
            {
                // RFC-HAL-086 Stage N: Apply horizontal scroll offset.
                let ghost_rect = RectF::new(rect.x + col.x - scroll_x, rect.y, col.w, rect.height);
                // Semi-transparent overlay for dragged column
                let ghost_color = Color::rgba(0.3, 0.5, 0.8, 0.4);
                cx.scene.push_rect(ghost_rect, ghost_color, 100);
            }
        }

        // Stage 42: Render drop indicator during reorder
        if geom.reorder_dragging_column_id.is_some() {
            if let Some(target_idx) = geom.reorder_target_index {
                let indicator_x = if target_idx < geom.visible_columns.len() {
                    geom.visible_columns[target_idx].x
                } else {
                    geom.total_width
                };

                // RFC-HAL-086 Stage N: Apply horizontal scroll offset.
                let indicator_rect = RectF::new(
                    rect.x + indicator_x - scroll_x - 1.5,
                    rect.y,
                    3.0,
                    rect.height,
                );
                let indicator_color = Color::rgba(1.0, 0.6, 0.0, 0.9);
                cx.scene.push_rect(indicator_rect, indicator_color, 101);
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
///
/// Content container for ListView (vertical clip only).
///
/// Separators are NOT drawn here. They are drawn by ListViewBodySeparators
/// inside ScrollArea's transform space, so they scroll with content.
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
        // Content container no longer paints separators.
        // Separators are now drawn by ListViewBodySeparators inside ScrollArea's
        // transform space, so they scroll horizontally with content.
        //
        // Children (ScrollArea → Adapter → List) paint themselves via tree traversal.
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
// 4.4A ListViewBodySeparators (Body Separator Rendering in Scroll Space)
// ============================================================================
//
// This widget renders column separators INSIDE ScrollArea's transform space.
// This ensures separators scroll horizontally together with list content.
//
// ARCHITECTURAL INVARIANTS:
//
// INV-BODYSEP-1: Separators are painted inside ScrollArea horizontal transform.
//   Horizontal scroll moves list content AND separators together.
//
// INV-BODYSEP-2: Separators use shared ComputedColumnGeometry.
//   Same geometry as header/footer for perfect alignment.
//
// INV-BODYSEP-3: Separators do not affect layout.
//   Size is (0, 0) or matches viewport; no content contribution.
//
// INV-BODYSEP-4: Separators do not handle events.
//   Resize interaction is handled by ListView, not separators.

/// Body separator widget for ListView.
///
/// Renders column separators inside ScrollArea's transform space so they
/// scroll horizontally with the list content. This is a sibling of List
/// inside ListViewBodyContentAdapter.
///
/// # Architecture
///
/// ```text
/// ScrollArea (scroll authority)
///   └── BodyContentAdapter (extent authority)
///       ├── BodySeparators (THIS WIDGET - separator rendering)
///       └── List
/// ```
///
/// Separators are painted at z-order 2 (behind row content).
pub struct ListViewBodySeparators {
    id: WidgetInternalId,
    /// Shared column geometry source.
    /// Same instance used by header/footer for perfect alignment.
    column_geometry_source: Option<Rc<RefCell<ComputedColumnGeometry>>>,
    /// Separator color for normal state.
    separator_color: Color,
    /// Cached height for painting (set during layout).
    cached_height: f32,
}

impl ListViewBodySeparators {
    /// Create a new body separator widget.
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            column_geometry_source: None,
            separator_color: Color::rgba(0.4, 0.4, 0.5, 0.6),
            cached_height: 0.0,
        }
    }

    /// Wire column geometry source for separator rendering.
    pub fn wire_column_geometry_source(&mut self, source: Rc<RefCell<ComputedColumnGeometry>>) {
        self.column_geometry_source = Some(source);
    }

    /// Set separator color.
    pub fn with_separator_color(mut self, color: Color) -> Self {
        self.separator_color = color;
        self
    }

    /// Set cached height (called by adapter during layout).
    pub fn set_height(&mut self, height: f32) {
        self.cached_height = height;
    }
}

impl Default for ListViewBodySeparators {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for ListViewBodySeparators {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ListViewBodySeparators {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // INV-BODYSEP-3: Separators do not affect layout.
        // Return zero size so List determines adapter's size.
        // Height is cached for paint.
        self.cached_height = constraints.max_height;
        LayoutResult::fit(Size::new(0.0, 0.0))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // INV-BODYSEP-1: Paint separators inside ScrollArea transform.
        // rect.x is 0 in scroll content space (ScrollArea applies transform).
        let Some(ref source) = self.column_geometry_source else {
            return;
        };
        let geom = source.borrow();

        for (i, sep) in geom.separators.iter().enumerate() {
            // Determine separator style based on interaction state.
            let is_hover = geom.resize_hover_separator_index == Some(i);
            let is_active = geom.resize_active_separator_index == Some(i);

            let (sep_color, logical_width, z_order) = if is_active {
                // Active resize: bright highlight, wide
                (Color::rgba(0.2, 0.8, 1.0, 1.0), SEPARATOR_WIDTH_ACTIVE, 10)
            } else if is_hover {
                // Hover: visible highlight, slightly wider
                (Color::rgba(0.4, 0.7, 0.9, 0.9), SEPARATOR_WIDTH_HOVER, 5)
            } else {
                // Normal: default separator style
                (self.separator_color, SEPARATOR_WIDTH_NORMAL, 2)
            };

            // INV-LV-42C-SNAP-1: Use shared pixel-snap helper.
            let (snapped_x, snapped_w) = snap_separator(sep.x, logical_width);

            // Paint separator at snapped X, full visible viewport height.
            // Use rect.height (visible ScrollArea viewport) instead of cached_height (from layout).
            // This ensures separators span the full visible area during vertical scroll.
            let sep_rect = RectF::new(rect.x + snapped_x, rect.y, snapped_w, rect.height);
            cx.scene.push_rect(sep_rect, sep_color, z_order);
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        // INV-BODYSEP-4: Separators do not handle events.
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        // Allow hit testing to pass through to siblings.
        false
    }
}

// ============================================================================
// 4.4B ListViewBodyContentAdapter (Extent Authority for ScrollArea)
// ============================================================================
//
// This is a thin adapter widget that is the IMMEDIATE CONTENT of ScrollArea.
// Its job is to report the authoritative horizontal content extent and host
// both the List and BodySeparators widgets.
//
// ARCHITECTURAL INVARIANTS:
//
// INV-ADAPTER-1: Adapter is the immediate content of ScrollArea (tree child).
//   ScrollArea reads extent from its content's LayoutResult.content_size.
//
// INV-ADAPTER-2: Adapter receives horizontal extent from ListView.
//   ListView passes extent via set_horizontal_content_extent() before layout.
//
// INV-ADAPTER-3: Adapter returns extent in LayoutResult.content_size.width.
//   This is how ScrollArea learns the authoritative horizontal extent.
//
// INV-ADAPTER-4: Adapter does NOT handle scroll events.
//   ScrollArea is the scroll authority. Adapter reports extent and lays out children.
//
// INV-ADAPTER-5: Adapter hosts both BodySeparators and List as siblings.
//   Separators are inside ScrollArea transform, so they scroll with content.

/// Body content adapter for ListView - reports authoritative horizontal extent.
///
/// This widget is the immediate content of ScrollArea. It lays out both the
/// List and BodySeparators widgets, and returns a LayoutResult whose
/// content_size.width is the authoritative horizontal extent computed by ListView.
///
/// # Architecture
///
/// ```text
/// ContentContainer (vertical clip only)
///   └── ScrollArea (TREE NODE - scroll authority)
///       └── BodyContentAdapter (THIS WIDGET - extent authority)
///           ├── BodySeparators (sibling - separator rendering)
///           └── List (TREE NODE)
/// ```
///
/// # Horizontal Extent Flow
///
/// 1. ListView computes authoritative horizontal extent in layout()
/// 2. ListView calls set_horizontal_content_extent() on Adapter (via tree access)
/// 3. Adapter returns extent in LayoutResult.content_size.width
/// 4. ScrollArea reads content_size from content during layout
/// 5. ScrollArea uses correct extent for scrollbar visibility
///
/// This fixes the original bug: ScrollArea now gets correct extent from its
/// immediate content, per the scroll substrate contract.
pub struct ListViewBodyContentAdapter {
    id: WidgetInternalId,
    /// List content NodeId (tree child of this widget).
    list_content: Deferred<NodeId>,
    /// Body separators NodeId (tree child of this widget, sibling of List).
    /// Optional: if not wired, separators are not rendered in body.
    body_separators: Option<NodeId>,
    /// Authoritative horizontal content extent.
    /// INV-ADAPTER-2: Set directly by ListView before layout.
    horizontal_content_extent: f32,
    /// Sealing complete flag.
    sealed: bool,
    /// Background color for the scroll backing plane.
    /// Materializes the full horizontal extent so ScrollArea never scrolls into void.
    background_color: Color,
    /// Cached content height from layout for use in paint().
    cached_content_height: f32,
}

impl ListViewBodyContentAdapter {
    /// Create a new body content adapter.
    ///
    /// The list content must be wired via `wire_list_content()` after tree mount.
    /// Body separators are optional and can be wired via `wire_body_separators()`.
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            list_content: Deferred::new(),
            body_separators: None,
            horizontal_content_extent: 0.0,
            sealed: false,
            background_color: Color::TRANSPARENT,
            cached_content_height: 0.0,
        }
    }

    /// Set the background color for the scroll backing plane.
    ///
    /// This color fills the full horizontal content extent, preventing
    /// black void when scrolling horizontally.
    pub fn with_background(mut self, color: Color) -> Self {
        self.background_color = color;
        self
    }

    /// Wire the List content NodeId (deferred wiring phase only).
    ///
    /// # Panics
    /// Panics if called after seal.
    pub fn wire_list_content(&mut self, list_id: NodeId) {
        assert!(
            !self.is_sealed(),
            "ListViewBodyContentAdapter::wire_list_content called after seal"
        );
        self.list_content.set(list_id);
    }

    /// Wire the body separators NodeId (deferred wiring phase only).
    ///
    /// The separators widget is a sibling of List inside this adapter.
    /// It renders column separators inside ScrollArea's transform space.
    ///
    /// # Panics
    /// Panics if called after seal.
    pub fn wire_body_separators(&mut self, separators_id: NodeId) {
        assert!(
            !self.is_sealed(),
            "ListViewBodyContentAdapter::wire_body_separators called after seal"
        );
        self.body_separators = Some(separators_id);
    }

    /// Set the authoritative horizontal content extent.
    ///
    /// INV-ADAPTER-2: Called directly by ListView during layout.
    /// This value is returned in LayoutResult.content_size.width.
    pub fn set_horizontal_content_extent(&mut self, extent: f32) {
        self.horizontal_content_extent = extent;
    }
}

impl Default for ListViewBodyContentAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl DeferredWiring for ListViewBodyContentAdapter {
    fn is_fully_wired(&self) -> bool {
        self.list_content.is_set()
    }

    fn seal(&mut self) {
        assert!(
            self.is_fully_wired(),
            "ListViewBodyContentAdapter::seal called before fully wired"
        );
        self.list_content.seal();
        self.sealed = true;
    }

    fn is_sealed(&self) -> bool {
        self.sealed
    }
}

impl WidgetDowncast for ListViewBodyContentAdapter {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ListViewBodyContentAdapter {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Get the List child NodeId.
        let list_id = self.list_content.get();

        // Layout the List. Use layout_child_full to get the full LayoutResult
        // including content_size (which List uses to report total scrollable height).
        let list_result = cx.layout_child_full(list_id, constraints);

        // Position List at (0, 0) relative to adapter.
        cx.set_child_rect(
            list_id,
            RectF::new(0.0, 0.0, list_result.size.width, list_result.size.height),
        );

        // INV-ADAPTER-5: Layout body separators (sibling of List).
        // Separators are inside ScrollArea transform, so they scroll with content.
        // Separators return (0, 0) size; they don't affect adapter size.
        if let Some(sep_id) = self.body_separators {
            // Layout separators with same constraints as List.
            // Separators need height for painting.
            let _sep_size = cx.layout_child(sep_id, constraints);
            // Position separators at (0, 0) - they overlay the List.
            cx.set_child_rect(
                sep_id,
                RectF::new(0.0, 0.0, list_result.size.width, list_result.size.height),
            );
        }

        // Cache content height for paint() to use when rendering backing plane.
        self.cached_content_height = list_result.content_size.height;

        // INV-ADAPTER-3: Return extent in content_size.width.
        // - size = List's realized size (constrained by ScrollArea's viewport)
        // - content_size.width = authoritative horizontal extent from ListView
        // - content_size.height = List's content height (total scrollable height)
        LayoutResult::new(
            list_result.size,
            Size::new(
                self.horizontal_content_extent,
                list_result.content_size.height,
            ),
        )
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Paint backing plane spanning full horizontal extent.
        // This materializes the scroll space so ScrollArea never scrolls into void.
        // Z-order 0: painted first, so children (List, separators) paint on top.
        if self.background_color.a > 0.0 && self.horizontal_content_extent > 0.0 {
            let backing_rect = RectF::new(
                0.0,
                0.0,
                self.horizontal_content_extent,
                rect.height.max(self.cached_content_height),
            );
            cx.scene.push_rect(backing_rect, self.background_color, 0);
        }
        // Children (BodySeparators, List) paint via standard tree traversal.
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        // INV-ADAPTER-4: Adapter does NOT handle events.
        // ScrollArea handles scroll events; List handles selection events.
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        // Allow hit testing to pass through to List child.
        true
    }

    fn clip_bounds(&self) -> Option<RectF> {
        // Expand clip rect for children to full horizontal content extent.
        // This allows List rows to paint into the extended scroll space
        // even though their layout width equals viewport width.
        //
        // Without this, children are implicitly clipped to their layout bounds,
        // causing rows to truncate when scrolled horizontally.
        if self.horizontal_content_extent > 0.0 {
            Some(RectF::new(
                0.0,
                0.0,
                self.horizontal_content_extent,
                self.cached_content_height,
            ))
        } else {
            None
        }
    }

    fn deferred_wiring_mut(&mut self) -> Option<&mut dyn DeferredWiring> {
        Some(self)
    }

    fn deferred_wiring(&self) -> Option<&dyn DeferredWiring> {
        Some(self)
    }
}

// ============================================================================
// 4.5 ListViewFooterContainer
// ============================================================================

/// Stage 42B: Footer container for ListView.
///
/// INV-LV-CONTAIN-2: Real container with its own layout rect and hard clip boundary.
/// INV-LV-LAYOUT-2: Height is fixed, provided by host.
///
/// # Stage 42B Geometry Authority
///
/// INV-LV-42B-GEOM-1: Column geometry is read from a shared source, NOT owned.
/// INV-LV-42B-GEOM-2: Header, body, and footer all read from the SAME geometry instance.
/// INV-LV-42B-GEOM-3: No local geometry copy - prevents desync.
pub struct ListViewFooterContainer {
    id: WidgetInternalId,
    /// Fixed height provided by host (RFC-HAL-118P).
    height: f32,
    /// Stage 42B: Shared column geometry source.
    ///
    /// INV-LV-42B-GEOM-1: Read from shared reference, not owned.
    /// This is the SAME instance used by header and body slots.
    column_geometry_source: Option<Rc<RefCell<ComputedColumnGeometry>>>,
    /// RFC-HAL-086 Stage N: Horizontal scroll link for body alignment.
    ///
    /// When set, footer reads the horizontal scroll offset from this link
    /// and applies the same X translation as the body.
    horizontal_scroll_link: Option<HorizontalScrollLink>,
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
            column_geometry_source: None,
            horizontal_scroll_link: None,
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

    /// Stage 42B: Wire shared column geometry source.
    ///
    /// INV-LV-42B-GEOM-1: Footer reads from this shared source during paint.
    /// INV-LV-42B-GEOM-2: This is the SAME source used by header and body slots.
    ///
    /// # Stage 42B Change
    /// Replaces set_column_geometry() which took a copy.
    /// Now footer reads from the same Rc<RefCell<>> as all other consumers.
    pub fn wire_column_geometry_source(&mut self, source: Rc<RefCell<ComputedColumnGeometry>>) {
        self.column_geometry_source = Some(source);
    }

    /// RFC-HAL-086 Stage N: Wire horizontal scroll link for body alignment.
    ///
    /// When set, footer applies the same horizontal scroll offset as the body.
    /// This ensures footer separators move in sync with body content.
    ///
    /// INV-HSCROLL-LINK-2: Footer only reads from the link, never writes.
    pub fn wire_horizontal_scroll_link(&mut self, link: HorizontalScrollLink) {
        self.horizontal_scroll_link = Some(link);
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

        // Stage 44 clip parity: Footer paints NO text/icons — only separators and drop indicator.
        // Per-column clipping not required here. If footer ever paints per-column text,
        // apply the same with_clip pattern used in ListViewHeaderContainer::paint().

        // Stage 42B: Borrow shared geometry for paint.
        // INV-LV-42B-GEOM-1: Read from shared source, same instance as header/body.
        let Some(ref source) = self.column_geometry_source else {
            // No geometry source wired - nothing to render.
            #[cfg(debug_assertions)]
            tracing::warn!("ListViewFooterContainer::paint: no geometry source wired");
            return;
        };
        let geom = source.borrow();

        // RFC-HAL-086 Stage N: Read horizontal scroll offset for body alignment.
        // INV-HSCROLL-LINK-2: Footer only reads, never writes.
        let scroll_x = self
            .horizontal_scroll_link
            .as_ref()
            .map(|link| link.get())
            .unwrap_or(0.0);

        // RFC-HAL-118J: Render separators in footer region.
        // Stage 42: Highlight separators during resize hover/active.
        // Stage 42C: Use shared pixel-snap helper for consistent alignment.
        if self.show_separators {
            for (i, sep) in geom.separators.iter().enumerate() {
                // Stage 42: Determine separator style based on interaction state
                let is_hover = geom.resize_hover_separator_index == Some(i);
                let is_active = geom.resize_active_separator_index == Some(i);

                // Stage 42F: Use constants for separator thickness.
                // INV-LV-42F-5: Separator thickness rules enforced via constants.
                let (sep_color, logical_width, z_order) = if is_active {
                    (Color::rgba(0.2, 0.8, 1.0, 1.0), SEPARATOR_WIDTH_ACTIVE, 10)
                } else if is_hover {
                    (Color::rgba(0.4, 0.7, 0.9, 0.9), SEPARATOR_WIDTH_HOVER, 5)
                } else {
                    (self.separator_color, SEPARATOR_WIDTH_NORMAL, 2)
                };

                // Stage 42C: Apply shared pixel-snap rule.
                // INV-LV-42C-SNAP-1: All zones use snap_separator().
                let (snapped_x, snapped_w) = snap_separator(sep.x, logical_width);
                // RFC-HAL-086 Stage N: Apply horizontal scroll offset.
                let sep_x = rect.x + snapped_x - scroll_x;

                // Only render if separator is within visible rect.
                if sep_x >= rect.x && sep_x < rect.x + rect.width {
                    let sep_rect = RectF::new(sep_x, rect.y, snapped_w, rect.height);
                    cx.scene.push_rect(sep_rect, sep_color, z_order);
                }
            }
        }

        // Stage 42: Render drop indicator during reorder
        if geom.reorder_dragging_column_id.is_some() {
            if let Some(target_idx) = geom.reorder_target_index {
                let indicator_x = if target_idx < geom.visible_columns.len() {
                    geom.visible_columns[target_idx].x
                } else {
                    geom.total_width
                };

                // RFC-HAL-086 Stage N: Apply horizontal scroll offset.
                let indicator_rect = RectF::new(
                    rect.x + indicator_x - scroll_x - 1.5,
                    rect.y,
                    3.0,
                    rect.height,
                );
                let indicator_color = Color::rgba(1.0, 0.6, 0.0, 0.9);
                cx.scene.push_rect(indicator_rect, indicator_color, 101);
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
    /// Body content adapter NodeId (deferred wiring).
    ///
    /// This is the ListViewBodyContentAdapter inside ScrollArea.
    /// ListView passes horizontal extent to the adapter before layout.
    body_content_adapter: Deferred<NodeId>,
    /// Column definitions (externally owned per RFC-HAL-118N).
    pub(crate) columns: Vec<ColumnDef>,
    /// Header height (fixed scalar per RFC-HAL-118P).
    header_height: f32,
    /// Footer height (fixed scalar per RFC-HAL-118P).
    footer_height: f32,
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

    /// Resolved body height from layout() this frame.
    ///
    /// Stage 42F: Used by hit_test_column() for band boundary checks.
    frame_body_height: f32,

    /// Whether layout() has been called at least once.
    ///
    /// INV-LV-HIT-GEOM-1: Debug assertion - hit_test_column() before layout is a bug.
    /// In release builds, stale/empty geometry results in safe "no hit" returns.
    pub(crate) layout_performed: bool,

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

    /// Armed resize state - potential resize before drag motion detected.
    ///
    /// Stage 45: Armed state separates "intent to resize" from "active resize".
    /// INV-LV-SEP-ARMED-1: Armed state does NOT produce visual changes.
    /// INV-LV-SEP-ARMED-2: Transitions to active_resize only after drag motion.
    ///
    /// State is created by arm_resize(), transitions to active_resize on drag,
    /// or cleared on PointerUp without drag.
    armed_resize: Option<ArmedResizeState>,

    /// Current pointer X position during resize (frame-latched).
    ///
    /// Post-42F Frame-Latch Pattern:
    /// - Updated ONLY at start of layout() from resize_intent_x
    /// - Stable for entire layout/paint cycle
    /// - Used by compute_proposed_widths() and commit_resize()
    ///
    /// INV-FRAME-LATCH-1: resize_pointer_x is stable within a frame.
    /// INV-FRAME-LATCH-2: Pointer events write to resize_intent_x, not here.
    pub(crate) resize_pointer_x: f32,

    /// Resize intent X position (pending latch).
    ///
    /// Post-42F Frame-Latch Pattern:
    /// - Written by handle_event on PointerMove during active resize
    /// - Latched into resize_pointer_x at start of layout()
    /// - Never read outside of latch point
    ///
    /// INV-FRAME-LATCH-3: Input events update intent, layout latches intent.
    resize_intent_x: f32,

    /// Pending resize directive emitted by commit_resize().
    ///
    /// Stage 44: Instead of directly mutating column width, ListView emits
    /// a directive that external code (ColumnStructureController) applies.
    ///
    /// INV-LV-44-RESIZE-1: commit_resize() sets this, never mutates columns.
    /// INV-LV-44-RESIZE-2: External code polls via take_pending_resize_directive().
    pending_resize_directive: Option<ColumnStructureDirective>,

    /// Pending semantic column action (e.g., auto-size from DoubleClick).
    ///
    /// Stage 45B: Semantic actions are distinct from drag-resize gestures.
    /// Auto-size is a frame-scheduled intent, not a pointer gesture.
    ///
    /// INV-LV-ACTION-SEMANTIC-1: Actions here are semantic, not gesture states.
    /// INV-LV-ACTION-PIPELINE-1: External code polls via take_pending_column_action().
    pending_column_action: Option<PendingColumnAction>,

    // ========================================================================
    // Column Reorder Intent State Machine (Stage 28)
    // ========================================================================
    //
    // INV-LV-28-STATE-1: Column reorder intent state is tracked via the frozen
    //   state machine from list_view_intent.rs.
    // INV-LV-28-STATE-2: All intent evolution goes through transition().
    // INV-LV-28-STATE-3: ColumnReorderIntentState is the sole source of truth
    //   for reorder intent lifecycle.
    //
    // Uses Cell for interior mutability: resolve_column_reorder_intent is &self
    // but needs to update state for lifecycle tracking.
    /// Column reorder intent state machine state.
    ///
    /// Tracks the lifecycle of column reorder interactions via the frozen
    /// state machine from list_view_intent.rs (Stage 26).
    ///
    /// Uses Cell for interior mutability to allow state updates from &self methods.
    reorder_intent_state: Cell<ColumnReorderIntentState>,

    // ========================================================================
    // Stage 41: External Column Geometry Sink (Body Columnization)
    // ========================================================================
    //
    // INV-LV-GEOM-SINK-1: External geometry sink receives updated geometry
    //   during each layout() pass.
    // INV-LV-GEOM-SINK-2: Sink is optional; if None, no external propagation.
    // INV-LV-GEOM-SINK-3: Used by slot widgets (e.g., VirtualizedSlot) to render
    //   cells per column without modifying List virtualization.
    //
    /// External geometry sink for sharing column geometry with body slots.
    ///
    /// When set, layout() updates this shared reference, allowing slot widgets
    /// to read column geometry and render cells per column.
    external_geometry_sink: Option<Rc<RefCell<ComputedColumnGeometry>>>,

    // ========================================================================
    // Stage 42: Resize Hover State
    // ========================================================================
    //
    // INV-LV-42-HOVER-1: Tracks which separator is being hovered for resize.
    // INV-LV-42-HOVER-2: Set by external event handler based on pointer position.
    // INV-LV-42-HOVER-3: Used by layout to set geometry.resize_hover_separator_index.
    //
    /// Separator index being hovered for resize.
    /// Set via `set_resize_hover()`, read during layout.
    resize_hover_separator_index: Option<usize>,

    // ========================================================================
    // Phase 3: Content-Based Column Auto-Sizing (Architecture Cleanup)
    // ========================================================================
    //
    // INV-AUTOSIZE-OWNERSHIP-1: ListView NEVER fabricates cell content.
    // INV-AUTOSIZE-OWNERSHIP-2: ListView does NOT measure strings it doesn't render.
    // INV-AUTOSIZE-DATAFLOW-1: Auto-size width derived from ACTUAL rendered content.
    // INV-AUTOSIZE-BOUNDARY-1: Cell measurement owned by slots, not ListView.
    //
    // INV-AUTOSIZE-DOUBLE-BUFFER-1: Cell widths use double-buffering for frame stability.
    // INV-AUTOSIZE-DOUBLE-BUFFER-2: Write sink receives reports during paint.
    // INV-AUTOSIZE-DOUBLE-BUFFER-3: Read sink provides data during layout (previous frame).
    // INV-AUTOSIZE-DOUBLE-BUFFER-4: Swap occurs at frame boundary, before layout reads.
    //
    // Data flow (double-buffered):
    //   1. Frame N paint: Slots report rendered cell widths to column_width_sink (write)
    //   2. Frame N+1 layout start: Swap write→read, clear write
    //   3. Frame N+1 layout: Read from column_width_sink_read (Frame N's data)
    //   4. Result stored in cached_column_content_widths, used by auto-size
    //
    /// Cached column content widths (max of header and reported cell widths).
    ///
    /// Indexed by model index (parallel to self.columns).
    /// Updated during layout():
    ///   - Header width: measured via text_engine (ListView owns header rendering)
    ///   - Cell width: consumed from column_width_sink_read (previous frame's reports)
    /// Used by take_pending_column_action() to compute auto-size widths.
    cached_column_content_widths: Vec<f32>,

    /// Column content width sink for receiving slot width reports (WRITE sink).
    ///
    /// INV-AUTOSIZE-BOUNDARY-1: Slots report rendered widths here during paint.
    /// INV-AUTOSIZE-DOUBLE-BUFFER-2: This is the write sink; never read during layout.
    ///
    /// None = auto-sizing falls back to header-only width.
    /// Some = full content-based auto-sizing with slot feedback.
    column_width_sink: Option<Rc<RefCell<ColumnContentWidthSink>>>,

    /// Column content width sink for auto-size consumption (READ sink).
    ///
    /// INV-AUTOSIZE-DOUBLE-BUFFER-3: This holds PREVIOUS frame's cell width reports.
    /// INV-AUTOSIZE-DOUBLE-BUFFER-4: Populated by swap at frame boundary.
    ///
    /// Layout reads from this sink, never from column_width_sink directly.
    /// This guarantees auto-size always uses measured data, not an empty sink.
    column_width_sink_read: ColumnContentWidthSink,

    // ========================================================================
    // Horizontal Content Extent (Single Authoritative Value)
    // ========================================================================
    //
    // INV-HEXTENT-SINGLE-1: This is the ONLY authoritative horizontal content extent.
    // INV-HEXTENT-SINGLE-2: ScrollArea consumes it ONLY via LayoutResult.content_size.width.
    // INV-HEXTENT-SINGLE-3: No other component may compute, infer, clamp, or modify extent.
    //
    // Definition:
    //   horizontal_content_extent = max(
    //       right_edge_of_last_column_geometry,
    //       max_right_edge_of_all_measured_cell_content
    //   )
    //
    // This captures both:
    //   - Column geometry extent (frame_column_geometry.total_width)
    //   - Actual content extent (column.x + measured_content_width for each column)
    //
    /// Single authoritative horizontal content extent.
    ///
    /// Computed during layout from max(column geometry, measured content).
    /// Reported to ScrollArea via LayoutResult.content_size.width.
    horizontal_content_extent: f32,
}

// ============================================================================
// Stage 24/25: Intent–Directive Surface Freeze (Sealed Marker Traits)
// ============================================================================
//
// These sealed marker traits enforce mechanical exclusivity. Only ListView can
// implement them because the Sealed supertrait lives in a private module.
//
// - External crates: cannot see pub(crate) traits.
// - Internal modules: cannot name lv_stage24_sealed::Sealed (private module).
// - Only this file can impl Sealed, so only ListView can satisfy the bounds.
//
// ENFORCES: INV-LV-11-PIPELINE-1, INV-LV-11-BOUNDARY-1

mod lv_stage24_sealed {
    pub trait Sealed {}
}

/// Marker trait: Intent resolution authority.
///
/// Only ListView implements this. The Sealed supertrait prevents any other
/// type from implementing this trait, even within this crate.
pub(crate) trait ListViewIntentResolver: lv_stage24_sealed::Sealed {}

/// Marker trait: Directive mapping authority.
///
/// Only ListView implements this. The Sealed supertrait prevents any other
/// type from implementing this trait, even within this crate.
pub(crate) trait ListViewDirectiveMapper: lv_stage24_sealed::Sealed {}

impl lv_stage24_sealed::Sealed for ListView {}
impl ListViewIntentResolver for ListView {}
impl ListViewDirectiveMapper for ListView {}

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
            body_content_adapter: Deferred::new(),
            columns: Vec::new(),
            header_height,
            footer_height,
            sealed: false,
            // Stage 1.5: Frame-local geometry storage (empty until layout)
            frame_column_geometry: ComputedColumnGeometry::default(),
            frame_header_height: 0.0,
            // Stage 42F: Body height for band hit-testing
            frame_body_height: 0.0,
            layout_performed: false,
            // Stage 2 + Stage 3: Resize interaction state
            active_resize: None,
            // Stage 45: Armed resize state (before drag motion detected)
            armed_resize: None,
            resize_pointer_x: 0.0,
            resize_intent_x: 0.0,
            // Stage 44: Pending resize directive (no direct column mutation)
            pending_resize_directive: None,
            // Stage 45B: Pending semantic column action (e.g., auto-size)
            pending_column_action: None,
            // Stage 28: Column reorder intent state machine
            reorder_intent_state: Cell::new(ColumnReorderIntentState::Idle),
            // Stage 41: External geometry sink for body slots
            external_geometry_sink: None,
            resize_hover_separator_index: None,
            // Phase 3: Content-based auto-sizing (architecture cleanup)
            // INV-AUTOSIZE-DOUBLE-BUFFER-1: Double-buffered cell width reporting.
            cached_column_content_widths: Vec::new(),
            column_width_sink: None,
            column_width_sink_read: ColumnContentWidthSink::new(),
            // INV-HEXTENT-SINGLE-1: Single authoritative horizontal content extent.
            horizontal_content_extent: 0.0,
        }
    }

    // ========================================================================
    // Stage 42: Resize Hover State API
    // ========================================================================

    /// Set the resize hover state.
    ///
    /// Stage 42: Called by external event handler when pointer is in a resize zone.
    /// This sets which separator should be visually highlighted.
    ///
    /// # Arguments
    /// * `separator_index` - The separator being hovered (None to clear)
    ///
    /// # Usage
    /// Call this with `Some(idx)` when pointer is in a ResizeLeft/ResizeRight zone.
    /// Call with `None` when pointer leaves resize zones.
    pub fn set_resize_hover(&mut self, separator_index: Option<usize>) {
        self.resize_hover_separator_index = separator_index;
    }

    /// Get the current resize hover state.
    pub fn resize_hover(&self) -> Option<usize> {
        self.resize_hover_separator_index
    }

    /// Resolve which separator index should be hovered given a point.
    ///
    /// Stage 42F: Factored helper for hover/resize logic. Used by Move and Down
    /// handlers. Works for all bands (header/body/footer).
    ///
    /// INV-LV-42F-1: Same zone classification and separator mapping for all bands.
    /// INV-LV-42F-2: Returns the single hover index used by all bands.
    fn resolve_hover_separator_index(&self, point: Point) -> Option<usize> {
        if let Some(hit) = self.hit_test_column(point) {
            match hit {
                ListViewHit::Column {
                    column_index, zone, ..
                } => match zone {
                    ColumnHeaderZone::ResizeLeft => {
                        // Left edge of column N = separator N-1
                        if column_index.0 > 0 {
                            Some(column_index.0 - 1)
                        } else {
                            None
                        }
                    }
                    ColumnHeaderZone::ResizeRight => Some(column_index.0),
                    ColumnHeaderZone::Cell => None,
                },
            }
        } else {
            None
        }
    }

    /// Arm a resize interaction from a hit result.
    ///
    /// Stage 45: Changed from begin_resize to arm_resize.
    /// INV-LV-SEP-ARMED-1: Arming does NOT produce visual changes.
    /// INV-LV-SEP-ARMED-2: Will transition to active on drag motion in PointerMove.
    ///
    /// Returns true if resize was armed, false otherwise.
    fn try_start_resize_from_hit(
        &mut self,
        hit: ListViewHit,
        pointer_x: f32,
        cx: &mut crate::core::widget::EventContext,
    ) -> bool {
        #[cfg(debug_assertions)]
        tracing::debug!("[45-ARM-RESIZE] hit={:?} pointer_x={:.1}", hit, pointer_x);

        match hit {
            ListViewHit::Column {
                column_index, zone, ..
            } => match zone {
                ColumnHeaderZone::ResizeLeft => {
                    // Stage 45: Arm resize on the column to the left.
                    // Capture pointer to track motion, but NO visual effect yet.
                    if column_index.0 > 0 {
                        let target_idx = ColumnIndex(column_index.0 - 1);
                        #[cfg(debug_assertions)]
                        tracing::debug!(
                            "[45-ARM-RESIZE] Arming ResizeLeft on column {}",
                            target_idx.0
                        );
                        self.arm_resize(target_idx, ResizeEdge::Right, pointer_x);
                        cx.capture_pointer(PointerButton::Primary);
                        return true;
                    }
                }
                ColumnHeaderZone::ResizeRight => {
                    // Stage 45: Arm resize. Capture pointer, NO visual effect yet.
                    #[cfg(debug_assertions)]
                    tracing::debug!(
                        "[45-ARM-RESIZE] Arming ResizeRight on column {}",
                        column_index.0
                    );
                    self.arm_resize(column_index, ResizeEdge::Right, pointer_x);
                    cx.capture_pointer(PointerButton::Primary);
                    return true;
                }
                ColumnHeaderZone::Cell => {
                    // Cell zone: potential reorder start (handled elsewhere)
                    #[cfg(debug_assertions)]
                    tracing::debug!("[45-ARM-RESIZE] Cell zone - no resize");
                }
            },
        }
        false
    }

    /// Set external geometry sink for sharing column geometry with body slots.
    ///
    /// When set, layout() updates this shared reference each frame, allowing slot
    /// widgets (e.g., VirtualizedSlot) to read column geometry and render cells
    /// per column.
    ///
    /// # Stage 41 Usage
    ///
    /// This enables columnized body rendering without modifying List virtualization:
    /// 1. Demo creates `Rc<RefCell<ComputedColumnGeometry>>`
    /// 2. Wire it to ListView via this method
    /// 3. Slot factory captures the same Rc and passes to each slot
    /// 4. During layout(), ListView updates the shared geometry
    /// 5. During paint(), slots read the shared geometry and render cells
    pub fn set_external_geometry_sink(&mut self, sink: Rc<RefCell<ComputedColumnGeometry>>) {
        self.external_geometry_sink = Some(sink);
    }

    /// Set column content width sink for receiving slot width reports (WRITE sink).
    ///
    /// Phase 3: When set, slots can report their rendered cell widths to this sink.
    /// ListView consumes these reports during layout to compute accurate auto-size widths.
    ///
    /// INV-AUTOSIZE-BOUNDARY-1: Slots own cell measurement; ListView reads reports.
    /// INV-AUTOSIZE-DOUBLE-BUFFER-2: This is the WRITE sink; slots report here during paint.
    ///
    /// The double-buffer design ensures auto-size always reads completed measurements:
    /// - Frame N paint: Slots report widths to this sink
    /// - Frame N+1 layout: ListView swaps write→read, then reads from internal read sink
    /// - This prevents the bug where sink is cleared before consumption
    ///
    /// # Setup Pattern
    /// ```ignore
    /// let sink = Rc::new(RefCell::new(ColumnContentWidthSink::new()));
    /// list_view.set_column_width_sink(Rc::clone(&sink));
    /// // Wire same sink to slots via slot.set_column_width_sink(Rc::clone(&sink))
    /// ```
    pub fn set_column_width_sink(&mut self, sink: Rc<RefCell<ColumnContentWidthSink>>) {
        self.column_width_sink = Some(sink);
    }

    /// Set column definitions.
    ///
    /// INV-LV-COLS-1: Column geometry computed from these definitions each frame.
    /// RFC-HAL-118N: Column state is externally owned; ListView treats as immutable config.
    pub fn set_columns(&mut self, columns: Vec<ColumnDef>) {
        self.columns = columns;
        // Phase 3: Clear cached measurements when columns change.
        // Cache will be repopulated during next layout().
        self.cached_column_content_widths.clear();
    }

    /// Get column definitions (for patching).
    ///
    /// Stage 44: Allows Screen to snapshot current ColumnDefs for patch-in-place updates.
    /// Gated behind `widget-demo` feature to prevent API leak into production code.
    #[cfg(feature = "widget-demo")]
    pub fn columns(&self) -> &[ColumnDef] {
        &self.columns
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

    /// Wire body content adapter NodeId (deferred wiring phase only).
    ///
    /// The adapter is a ListViewBodyContentAdapter inside ScrollArea.
    /// ListView passes horizontal extent to the adapter before layout.
    ///
    /// # Panics
    /// Panics if called after seal (RFC-HAL-154).
    pub fn wire_body_content_adapter(&mut self, adapter: NodeId) {
        assert!(
            !self.is_sealed(),
            "ListView::wire_body_content_adapter called after seal (RFC-HAL-154: wiring phase violation)"
        );
        self.body_content_adapter.set(adapter);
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
    /// This is for testing/demo purposes only. Production code must use layout().
    ///
    /// # Arguments
    /// * `constrained_header_height` - Header height after constraint clamping
    /// * `layout_width` - Layout width for geometry (Stage 42D)
    #[doc(hidden)]
    pub fn prepare_test_geometry(&mut self, constrained_header_height: f32, layout_width: f32) {
        // Same geometry computation as layout().
        // RFC-HAL-118D: ListView does not apply h_scroll_offset; ScrollArea handles it.
        self.frame_column_geometry = ComputedColumnGeometry::compute(&self.columns, layout_width);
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
    /// * `Some(ListViewHit)` - If point hits a column in any band (header/body/footer)
    /// * `None` - If point is outside all bands or between columns
    ///
    /// # Invariants Enforced
    /// * INV-LV-42F-1: All bands use the same zone and separator mapping
    /// * INV-LV-HIT-LAYOUT-1: Consumes layout-produced geometry (never recomputes)
    /// * INV-LV-HIT-SCROLL-1: Uses h_scroll_offset only, not v_scroll
    /// * INV-LV-HIT-BOUNDARY-1: Band boundaries are never crossed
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

        // Stage 42F: Determine which band the point is in.
        // Band boundaries:
        //   Header: y = 0..frame_header_height
        //   Body:   y = frame_header_height..(frame_header_height + frame_body_height)
        //   Footer: y = (frame_header_height + frame_body_height)..total
        let band = if point.y < 0.0 {
            return None; // Above header
        } else if point.y < self.frame_header_height {
            ListViewBand::Header
        } else if point.y < self.frame_header_height + self.frame_body_height {
            ListViewBand::Body
        } else {
            // In footer region (or below, which is still footer for hit purposes)
            ListViewBand::Footer
        };

        // INV-LV-42F-1: All bands use the same column geometry and zone classification.
        self.hit_test_column_in_band(point, band)
    }

    /// Hit-test a point against columns within a specific band.
    ///
    /// Stage 42F: Factored helper to avoid duplication. All bands use the same
    /// column geometry and zone classification.
    fn hit_test_column_in_band(&self, point: Point, band: ListViewBand) -> Option<ListViewHit> {
        // INV-LV-HIT-LAYOUT-1: Consume layout-produced geometry (Stage 1.5).
        // This is the SAME geometry that layout() computed and propagated to children.
        let geometry = &self.frame_column_geometry;

        // No columns? No hit.
        if geometry.visible_columns.is_empty() {
            #[cfg(debug_assertions)]
            tracing::debug!("[43-BODY-HIT] No columns in geometry");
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
            // INV-LV-42F-1: Same zone classification for all bands.
            let zone = self.classify_column_zone(point.x, col_left, col_right, index, geometry);

            #[cfg(debug_assertions)]
            tracing::debug!(
                "[43-BODY-HIT] band={:?} point=({:.1}, {:.1}) col={} x=[{:.1}, {:.1}) zone={:?}",
                band,
                point.x,
                point.y,
                index,
                col_left,
                col_right,
                zone
            );

            return Some(ListViewHit::Column {
                band,
                column_id: col.col_id,
                column_index: ColumnIndex(index),
                zone,
            });
        }

        // Point is outside all column bounds (e.g., past trailing edge).
        #[cfg(debug_assertions)]
        tracing::debug!(
            "[43-BODY-HIT] No column match for x={:.1} (columns: {:?})",
            point.x,
            geometry
                .visible_columns
                .iter()
                .map(|c| (c.x, c.x + c.w))
                .collect::<Vec<_>>()
        );
        None
    }

    /// Classify which zone within a column the x coordinate falls into.
    ///
    /// Stage 42F: Used by all bands (header/body/footer) with the same logic.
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
    fn classify_column_zone(
        &self,
        x: f32,
        col_left: f32,
        col_right: f32,
        col_index: usize,
        _geometry: &ComputedColumnGeometry,
    ) -> ColumnHeaderZone {
        let margin = COLUMN_RESIZE_MARGIN_PX;

        // ResizeLeft zone: near left edge, but NOT for first column.
        // First column has no left separator to resize.
        if col_index > 0 && x < col_left + margin {
            return ColumnHeaderZone::ResizeLeft;
        }

        // ResizeRight zone: near right edge.
        // All columns can be resized via their right edge.
        if x >= col_right - margin {
            return ColumnHeaderZone::ResizeRight;
        }

        // Default: Cell zone (main clickable area).
        ColumnHeaderZone::Cell
    }

    // ========================================================================
    // Column Resize Methods (Stage 2 + Stage 45)
    // ========================================================================

    /// Check if a resize operation is currently active.
    pub fn is_resizing(&self) -> bool {
        self.active_resize.is_some()
    }

    /// Get the active resize state, if any.
    pub fn active_resize(&self) -> Option<&ResizeInteractionState> {
        self.active_resize.as_ref()
    }

    // ========================================================================
    // Armed Resize Methods (Stage 45: Separator Interaction Fix)
    // ========================================================================

    /// Check if resize is armed (awaiting drag motion).
    ///
    /// INV-LV-SEP-ARMED-1: Armed state does NOT produce visual changes.
    pub fn is_armed(&self) -> bool {
        self.armed_resize.is_some()
    }

    /// Arm resize - set potential resize intent without visual effect.
    ///
    /// Stage 45: Called on PointerDown in resize zone. Does NOT start active
    /// resize or produce visual feedback. Pointer is captured to track motion.
    ///
    /// INV-LV-SEP-ARMED-1: No visual changes on arm.
    /// INV-LV-SEP-ARMED-2: Will transition to active on drag motion.
    ///
    /// # Arguments
    /// * `column_index` - Visual index of column that would be resized
    /// * `edge` - Which edge would be dragged
    /// * `pointer_x` - Pointer X at arm time
    ///
    /// # Returns
    /// * `true` if armed successfully
    /// * `false` if already armed or already resizing
    pub fn arm_resize(
        &mut self,
        column_index: ColumnIndex,
        edge: ResizeEdge,
        pointer_x: f32,
    ) -> bool {
        // Already armed or resizing? Don't arm again.
        if self.armed_resize.is_some() || self.active_resize.is_some() {
            return false;
        }

        // Validate column index.
        let visible_count = self.columns.iter().filter(|c| c.visible).count();
        if column_index.0 >= visible_count {
            return false;
        }

        // Validate edge constraints (same as begin_resize).
        if matches!(edge, ResizeEdge::Left) && column_index.0 == 0 {
            return false; // Left edge of first column cannot be resized.
        }

        self.armed_resize = Some(ArmedResizeState::new(column_index, edge, pointer_x));
        true
    }

    /// Disarm resize - clear armed state without effect.
    ///
    /// Stage 45: Called on PointerUp when no drag occurred (click without drag).
    /// INV-LV-SEP-ARMED-3: Armed state cleared, no visual residue.
    pub fn disarm_resize(&mut self) {
        self.armed_resize = None;
    }

    /// Activate armed resize - transition from armed to active resize.
    ///
    /// Stage 45: Called on PointerMove when drag motion detected while armed.
    /// INV-LV-SEP-ARMED-2: Transitions armed → active.
    ///
    /// # Returns
    /// * `true` if activation succeeded (was armed, now active)
    /// * `false` if not armed or already resizing
    pub fn activate_armed_resize(&mut self) -> bool {
        // Must be armed and not already resizing.
        let armed = match self.armed_resize.take() {
            Some(a) => a,
            None => return false,
        };

        if self.active_resize.is_some() {
            // Shouldn't happen, but be safe.
            return false;
        }

        // Transition armed → active.
        // Re-use begin_resize logic but with armed state values.
        self.active_resize = Some(ResizeInteractionState::new(
            armed.target_column_index,
            armed.edge,
            armed.initial_pointer_x,
            &self.columns,
        ));
        self.resize_pointer_x = armed.initial_pointer_x;
        self.resize_intent_x = armed.initial_pointer_x;

        true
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
        // Post-42F: Initialize both intent and latched pointer_x for first frame.
        self.active_resize = Some(ResizeInteractionState::new(
            column_index,
            edge,
            pointer_x,
            &self.columns,
        ));
        self.resize_pointer_x = pointer_x;
        self.resize_intent_x = pointer_x;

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

    /// Update the resize intent position during resize drag.
    ///
    /// Post-42F Frame-Latch Pattern:
    /// This writes to resize_intent_x, NOT resize_pointer_x directly.
    /// Layout will latch intent into pointer_x at frame start.
    ///
    /// INV-FRAME-LATCH-2: Pointer events write to resize_intent_x.
    /// INV-FRAME-LATCH-3: Input events update intent, layout latches intent.
    ///
    /// # Arguments
    /// * `pointer_x` - Current pointer X position (ListView-local coordinates)
    pub fn update_resize_position(&mut self, pointer_x: f32) {
        self.resize_intent_x = pointer_x;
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
    /// * pending_resize_directive is set (external code must apply it)
    ///
    /// # Stage 44: Pipeline-Compliant Resize
    ///
    /// Instead of directly mutating column width, this method now emits a
    /// `ColumnStructureDirective::Resize` that external code (ColumnStructureController)
    /// must apply. This fixes the RFC-118Q pipeline violation.
    ///
    /// External code should call `take_pending_resize_directive()` to retrieve
    /// and apply the emitted directive.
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

        // Map visual index to model index to get column_id.
        // FORBID-LV-RESIZE-COMMIT-2: We identify exactly one column.
        let model_idx = match self.visual_to_model_index(resized_visual_idx) {
            Some(idx) => idx,
            None => return false, // Column no longer exists
        };

        // Get the column_id for the directive.
        let column_id = self.columns[model_idx].id;

        // Stage 44: Emit directive instead of direct mutation.
        // INV-LV-44-RESIZE-1: No direct column mutation in ListView.
        // FORBID-LV-11-SHORTCUT-2: ListView must not mutate column width directly.
        let directive = ColumnStructureDirective::Resize {
            column_id,
            new_width: final_width,
        };

        // Store locally for take_pending_resize_directive()
        self.pending_resize_directive = Some(directive);

        // INV-LV-RESIZE-COMMIT-3: Invalidate layout exactly once.
        // Next layout() call will recompute frame_column_geometry.
        self.layout_performed = false;

        // active_resize already cleared by .take() above.
        true
    }

    /// Take the pending resize directive, if any.
    ///
    /// Stage 44: After commit_resize() emits a directive, external code must
    /// call this method to retrieve the directive and apply it via
    /// ColumnStructureController.
    ///
    /// # Returns
    /// * `Some(directive)` - The pending resize directive to apply
    /// * `None` - No pending resize
    ///
    /// # Invariants Enforced
    /// * INV-LV-44-RESIZE-2: Directive is consumed exactly once.
    pub fn take_pending_resize_directive(&mut self) -> Option<ColumnStructureDirective> {
        self.pending_resize_directive.take()
    }

    /// Take the pending column action, converting it to directives.
    ///
    /// Stage 45B: Semantic column actions (like auto-size) are stored as
    /// `PendingColumnAction` and converted to `ColumnStructureDirective` here.
    ///
    /// Phase 1: Column Width Authority Repair
    /// - ListView NEVER mutates column widths directly.
    /// - All width changes flow through directives → controller → sync-back.
    /// - Single-column actions return one directive.
    /// - Bulk actions (AutoSizeAll, ResetWidths) return one directive per visible column.
    ///
    /// Phase 2: Content-Based Column Auto-Sizing
    /// - Auto-size width is computed from cached header content measurements.
    /// - Width formula: text_width + (2 * HEADER_CELL_PADDING_X)
    /// - Clamped to [MIN_COLUMN_WIDTH_PX, MAX_AUTO_COLUMN_WIDTH]
    ///
    /// # Invariants Enforced
    /// * INV-A: Column widths are owned ONLY by the column controller/model.
    /// * INV-B: ListView may enqueue semantic intent only; conversion happens here.
    /// * INV-C: All actions (single, bulk) follow the same directive path.
    /// * INV-LV-ACTION-PIPELINE-1: Action is consumed exactly once.
    /// * INV-LV-AUTOSIZE-CLAMP-1: Auto-sized columns clamped to [min, max].
    pub fn take_pending_column_action(&mut self) -> Vec<ColumnStructureDirective> {
        let Some(action) = self.pending_column_action.take() else {
            return Vec::new();
        };

        /// Compute auto-size width from measured header content width.
        ///
        /// Formula: text_width + (2 * padding) clamped to [min_auto, max_auto].
        /// Uses MIN_AUTO_COLUMN_WIDTH (80px) not MIN_COLUMN_WIDTH_PX (20px).
        #[inline]
        fn compute_auto_width(text_width: f32) -> f32 {
            let raw_width = text_width + (2.0 * HEADER_CELL_PADDING_X);
            raw_width.clamp(MIN_AUTO_COLUMN_WIDTH, MAX_AUTO_COLUMN_WIDTH)
        }

        match action {
            PendingColumnAction::AutoSize { column } => {
                // Convert AutoSize action to Resize directive.
                // Phase 3: Use cached content width (from header + slot reports).

                // Map visual index to model index to get column_id.
                let Some(model_idx) = self.visual_to_model_index(column.0) else {
                    return Vec::new();
                };
                let column_id = self.columns[model_idx].id;

                // Get cached column content width (measured during layout).
                // Phase 3: This includes max of header width and slot-reported cell width.
                let content_width = self
                    .cached_column_content_widths
                    .get(model_idx)
                    .copied()
                    .unwrap_or(0.0);
                let final_width = compute_auto_width(content_width);

                #[cfg(feature = "trace-listview")]
                tracing::debug!(
                    "[LV-COMMIT] AutoSize: visual_idx={} → column_id={:?} content_w={:.1} final_w={:.1}",
                    column.0,
                    column_id,
                    content_width,
                    final_width
                );

                vec![ColumnStructureDirective::Resize {
                    column_id,
                    new_width: final_width,
                }]
            }

            PendingColumnAction::AutoSizeAll => {
                // Emit one Resize directive per visible column.
                // Phase 3: Use cached content widths (header + slot reports).
                // INV-A: ListView is read-only with respect to width.
                // INV-B: Conversion to directive happens here; application happens outside.
                let directives: Vec<ColumnStructureDirective> = self
                    .columns
                    .iter()
                    .enumerate()
                    .filter(|(_, def)| def.visible)
                    .map(|(model_idx, def)| {
                        let content_width = self
                            .cached_column_content_widths
                            .get(model_idx)
                            .copied()
                            .unwrap_or(0.0);
                        let final_width = compute_auto_width(content_width);
                        ColumnStructureDirective::Resize {
                            column_id: def.id,
                            new_width: final_width,
                        }
                    })
                    .collect();

                #[cfg(feature = "trace-listview")]
                tracing::debug!(
                    "[LV-COMMIT] AutoSizeAll → emitting {} resize directives",
                    directives.len()
                );

                directives
            }

            PendingColumnAction::ResetWidths => {
                // Emit one Resize directive per visible column.
                // Reset uses DEFAULT_COLUMN_WIDTH, not content-based measurement.
                // INV-A: ListView is read-only with respect to width.
                // INV-B: Conversion to directive happens here; application happens outside.
                let directives: Vec<ColumnStructureDirective> = self
                    .columns
                    .iter()
                    .filter(|def| def.visible)
                    .map(|def| ColumnStructureDirective::Resize {
                        column_id: def.id,
                        new_width: DEFAULT_COLUMN_WIDTH,
                    })
                    .collect();

                #[cfg(feature = "trace-listview")]
                tracing::debug!(
                    "[LV-COMMIT] ResetWidths → emitting {} resize directives (width={:.1})",
                    directives.len(),
                    DEFAULT_COLUMN_WIDTH
                );

                directives
            }
        }
    }

    /// Map visual column index to model index.
    ///
    /// Visual index is the position among visible columns (0, 1, 2...).
    /// Model index is the position in self.columns (may differ due to hidden columns).
    ///
    /// # Returns
    /// * `Some(model_idx)` if the visual index maps to a valid column
    /// * `None` if the visual index is out of bounds
    pub(crate) fn visual_to_model_index(&self, visual_idx: usize) -> Option<usize> {
        self.columns
            .iter()
            .enumerate()
            .filter(|(_, c)| c.visible)
            .nth(visual_idx)
            .map(|(model_idx, _)| model_idx)
    }

    // ========================================================================
    // Stage 42I: Resize Pointer Clamping
    // ========================================================================
    //
    // Stage 44: Horizontal scroll removed from ListView (RFC-118E compliance).
    // ScrollArea is now sole scroll authority. Only resize pointer clamping remains.
    //
    // INV-42I-HSCROLL-5: During resize, pointer_x is clamped to [0, viewport_w].

    /// Compute clamped pointer X for resize operations.
    ///
    /// Stage 42I: During active resize, pointer_x is clamped to prevent
    /// dragging the first column off-screen.
    ///
    /// # Arguments
    /// * `raw_pointer_x` - Raw pointer X position
    /// * `viewport_w` - Current viewport width
    ///
    /// # Returns
    /// Clamped pointer X in [0, viewport_w]
    fn clamp_resize_pointer_x(&self, raw_pointer_x: f32, viewport_w: f32) -> f32 {
        raw_pointer_x.clamp(0.0, viewport_w)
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
        // Stage 42F: All bands use the same interaction logic.
        match hit {
            ListViewHit::Column {
                column_id,
                column_index,
                zone,
                ..
            } => {
                match zone {
                    ColumnHeaderZone::ResizeLeft | ColumnHeaderZone::ResizeRight => {
                        // Resize zone: return Resize interaction.
                        // INV-LV-42F-1: Same for all bands.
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
            }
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
    // ENFORCES: FORBID-LV-11-SHORTCUT-*
    // REQUIRES: ListViewIntentResolver + ListViewDirectiveMapper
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
        // Stage 42F: All bands use the same logic.
        let (column_id, column_index) = match hit {
            ListViewHit::Column {
                column_id,
                column_index,
                zone: ColumnHeaderZone::Cell,
                ..
            } => (column_id, column_index),

            // Resize zones → no column interaction intent.
            ListViewHit::Column {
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

    // ========================================================================
    // Column Reorder Intent Resolver (Stage 12 + Stage 28)
    // ========================================================================
    //
    // INV-LV-REORDER-1: Column reorder resolution is intent-only (no column mutation).
    // INV-LV-REORDER-2: Column reorder does NOT mutate column order.
    // INV-LV-REORDER-4: All geometry queries are read-only.
    // FORBID-LV-REORDER-1: No column movement.
    //
    // Stage 28 Integration:
    // INV-LV-28-STATE-2: All intent evolution goes through transition().
    // INV-LV-28-STATE-3: ColumnReorderIntentState is the sole source of truth.
    //
    // The method now tracks interaction lifecycle via the frozen state machine
    // (list_view_intent.rs), using Cell for interior mutability. Output semantics
    // are unchanged from Stage 12.

    /// Resolve column reorder intent for a given point and phase.
    ///
    /// This method produces **pure, declarative intents** for column reorder interactions.
    /// It does NOT mutate column order — it describes what the user intends to do.
    ///
    /// # Stage 28 Integration
    ///
    /// Intent lifecycle is now tracked via the frozen state machine from
    /// `list_view_intent.rs`. The state machine is updated internally via Cell,
    /// but output semantics remain unchanged from Stage 12.
    ///
    /// # Semantic Boundaries (Stage 12)
    ///
    /// - **Resize edges take precedence**: If the point is in a resize zone, returns `None`.
    /// - **During active resize**: Returns `None` — resize owns all interaction.
    /// - **Header Cell zone only**: Only Cell zone of column headers produces reorder intents.
    /// - **Phase determines intent type**:
    ///   - Press → DragCandidate
    ///   - Drag → Dragging (with hover_index computed from geometry)
    ///   - Active after drag → DropCandidate
    ///
    /// # Arguments
    /// * `point` - Point in ListView-local coordinates.
    /// * `phase` - The current interaction phase (from pointer lifecycle).
    /// * `drag_origin` - Optional: the column being dragged (for Dragging/DropCandidate).
    ///   Must be provided when phase is Drag or Active and a reorder is in progress.
    ///
    /// # Returns
    /// The resolved column reorder intent, or `ColumnReorderIntent::None` if:
    /// - Point is not in header Cell zone (resize zones excluded)
    /// - Active resize is in progress
    /// - Point is outside all columns
    ///
    /// # Invariants Enforced
    ///
    /// - INV-LV-REORDER-1: Resolution does not mutate column order.
    /// - INV-LV-REORDER-2: No column mutation.
    /// - INV-LV-REORDER-4: All geometry queries are read-only.
    /// - INV-LV-REORDER-5: InteractionPhase::Active is treated as a drop-complete signal
    ///   for column reordering. This assumes pointer lifecycle maps Active to release
    ///   in this context.
    /// - INV-LV-28-STATE-2: All intent evolution goes through transition().
    /// - FORBID-LV-REORDER-1: No column movement.
    ///
    /// # Side Effects
    /// Updates internal `reorder_intent_state` via Cell (lifecycle tracking only).
    /// No column order mutation.
    // ENFORCES: FORBID-LV-11-SHORTCUT-*
    // REQUIRES: ListViewIntentResolver + ListViewDirectiveMapper
    pub fn resolve_column_reorder_intent(
        &self,
        point: Point,
        phase: InteractionPhase,
        drag_origin: Option<(ColumnId, ColumnIndex)>,
    ) -> ColumnReorderIntent {
        // Stage 36: Geometry-prepared tripwire.
        // Reorder resolution requires layout-produced column geometry.
        #[cfg(debug_assertions)]
        debug_assert!(
            self.layout_performed,
            "resolve_column_reorder_intent() called before layout/prepare_test_geometry (Stage 36)"
        );

        // Stage 37: Phase authority tripwire.
        // Enforces valid phase progression for column reorder.
        #[cfg(debug_assertions)]
        {
            match phase {
                InteractionPhase::Press => {
                    debug_assert!(
                        drag_origin.is_none(),
                        "Press phase received drag_origin (Stage 37)"
                    );
                }
                InteractionPhase::Drag => {
                    debug_assert!(
                        drag_origin.is_some(),
                        "Drag phase without drag_origin (Stage 37)"
                    );
                }
                InteractionPhase::Active => {
                    debug_assert!(
                        drag_origin.is_some(),
                        "Active phase without drag_origin (Stage 37)"
                    );
                }
                InteractionPhase::Hover => {}
            }
        }

        // Stage 38: Resize vs reorder mutual exclusion.
        // Non-hover reorder phases are forbidden during active resize.
        #[cfg(debug_assertions)]
        debug_assert!(
            !(self.is_resizing() && phase != InteractionPhase::Hover),
            "Column reorder attempted during active resize (Stage 38)"
        );

        // INV-LV-REORDER-1: This is a pure query function — no mutation.

        // During active resize, reorder interaction is suppressed.
        // Stage 29: Reset state machine on interaction abort (resize takes precedence).
        if self.is_resizing() {
            self.reset_reorder_intent_state();
            // Stage 31: Verify reset produced Idle state.
            #[cfg(debug_assertions)]
            debug_assert!(
                matches!(
                    self.reorder_intent_state.get(),
                    ColumnReorderIntentState::Idle
                ),
                "Stage 31: State must be Idle after reset (resize path)"
            );
            return ColumnReorderIntent::None;
        }

        // Use existing hit-testing infrastructure.
        // Stage 29: Reset state machine on pointer exit from header region.
        let hit = match self.hit_test_column(point) {
            Some(h) => h,
            None => {
                self.reset_reorder_intent_state();
                // Stage 31: Verify reset produced Idle state.
                #[cfg(debug_assertions)]
                debug_assert!(
                    matches!(
                        self.reorder_intent_state.get(),
                        ColumnReorderIntentState::Idle
                    ),
                    "Stage 31: State must be Idle after reset (exit path)"
                );
                return ColumnReorderIntent::None;
            }
        };

        // Only process Cell zone — resize zones are handled by resize interaction path.
        // Stage 42F: All bands use the same logic.
        let (column_id, column_index) = match hit {
            ListViewHit::Column {
                column_id,
                column_index,
                zone: ColumnHeaderZone::Cell,
                ..
            } => (column_id, column_index),

            // Resize zones → no reorder interaction intent.
            // Stage 29: Reset state machine on interaction abort (resize zone).
            ListViewHit::Column {
                zone: ColumnHeaderZone::ResizeLeft | ColumnHeaderZone::ResizeRight,
                ..
            } => {
                self.reset_reorder_intent_state();
                // Stage 31: Verify reset produced Idle state.
                #[cfg(debug_assertions)]
                debug_assert!(
                    matches!(
                        self.reorder_intent_state.get(),
                        ColumnReorderIntentState::Idle
                    ),
                    "Stage 31: State must be Idle after reset (resize zone path)"
                );
                return ColumnReorderIntent::None;
            }
        };

        // ====================================================================
        // Stage 28: State Machine Integration
        // ====================================================================
        //
        // INV-LV-28-STATE-2: All intent evolution goes through transition().
        // INV-LV-28-STATE-3: ColumnReorderIntentState is the sole source of truth.
        //
        // The state machine tracks the interaction lifecycle:
        //   Idle → Hover → Dragging → DropCandidate → (Reset) → Idle
        //
        // Event derivation maps (current_state, phase) to ReorderIntentEvent.
        // Output intent is derived from the NEW state, preserving exact semantics.

        let current_state = self.reorder_intent_state.get();

        // Derive event from current state and phase.
        // This replaces ad-hoc phase branching with explicit state machine events.
        let event = match (current_state, phase) {
            // From Idle: any interaction on header starts with EnterHover
            (ColumnReorderIntentState::Idle, InteractionPhase::Hover) => {
                ReorderIntentEvent::EnterHover { column_id }
            }
            (ColumnReorderIntentState::Idle, InteractionPhase::Press) => {
                ReorderIntentEvent::EnterHover { column_id }
            }
            (ColumnReorderIntentState::Idle, InteractionPhase::Drag) => {
                // Edge case: drag without prior hover (shouldn't happen normally)
                ReorderIntentEvent::EnterHover { column_id }
            }
            (ColumnReorderIntentState::Idle, InteractionPhase::Active) => {
                // Edge case: active without prior interaction
                ReorderIntentEvent::EnterHover { column_id }
            }

            // From Hover: track column changes and drag initiation
            (ColumnReorderIntentState::Hover { .. }, InteractionPhase::Hover) => {
                // Staying in hover, possibly switching to different column
                ReorderIntentEvent::EnterHover { column_id }
            }
            (ColumnReorderIntentState::Hover { .. }, InteractionPhase::Press) => {
                // Pressed on hover - stay in hover (drag hasn't started yet)
                ReorderIntentEvent::EnterHover { column_id }
            }
            (ColumnReorderIntentState::Hover { .. }, InteractionPhase::Drag) => {
                // Drag started from hover
                let origin_idx = drag_origin.map(|(_, idx)| idx.0).unwrap_or(column_index.0);
                ReorderIntentEvent::StartDrag {
                    origin_index: origin_idx,
                }
            }
            (ColumnReorderIntentState::Hover { .. }, InteractionPhase::Active) => {
                // Active without drag phase (click-release) - stay in hover
                ReorderIntentEvent::EnterHover { column_id }
            }

            // From Dragging: track drop target updates
            (ColumnReorderIntentState::Dragging { .. }, InteractionPhase::Hover) => {
                // Hover during drag - continue dragging, update target
                ReorderIntentEvent::UpdateDropTarget {
                    target_index: column_index.0,
                }
            }
            (ColumnReorderIntentState::Dragging { .. }, InteractionPhase::Press) => {
                // Press during drag - continue dragging
                ReorderIntentEvent::UpdateDropTarget {
                    target_index: column_index.0,
                }
            }
            (ColumnReorderIntentState::Dragging { .. }, InteractionPhase::Drag) => {
                // Continued drag - update drop target
                ReorderIntentEvent::UpdateDropTarget {
                    target_index: column_index.0,
                }
            }
            (ColumnReorderIntentState::Dragging { .. }, InteractionPhase::Active) => {
                // Drop - update target (transitions to DropCandidate)
                ReorderIntentEvent::UpdateDropTarget {
                    target_index: column_index.0,
                }
            }

            // From DropCandidate: allow target updates or restart
            (ColumnReorderIntentState::DropCandidate { .. }, InteractionPhase::Drag) => {
                // Still dragging after identifying candidate - update target
                ReorderIntentEvent::UpdateDropTarget {
                    target_index: column_index.0,
                }
            }
            (ColumnReorderIntentState::DropCandidate { .. }, _) => {
                // Other phases - update target
                ReorderIntentEvent::UpdateDropTarget {
                    target_index: column_index.0,
                }
            }

            // From Cancelled: can restart interaction
            (ColumnReorderIntentState::Cancelled, _) => {
                ReorderIntentEvent::EnterHover { column_id }
            }
        };

        // Transition state via the frozen state machine.
        // INV-LV-28-STATE-2: All intent evolution goes through transition().
        let new_state = transition(current_state, event);

        // Stage 31: Debug-only verification and tracing.
        #[cfg(debug_assertions)]
        {
            // Log state transitions in debug builds.
            tracing::debug!(
                old_state = ?current_state,
                event = ?event,
                new_state = ?new_state,
                "column reorder intent state transition"
            );

            // Assert: DropCandidate can only be reached from Dragging or DropCandidate.
            // This verifies the state machine invariant: no "teleport" to DropCandidate.
            if matches!(new_state, ColumnReorderIntentState::DropCandidate { .. }) {
                debug_assert!(
                    matches!(current_state, ColumnReorderIntentState::Dragging { .. })
                        || matches!(
                            current_state,
                            ColumnReorderIntentState::DropCandidate { .. }
                        ),
                    "Stage 31: DropCandidate must be reached from Dragging or DropCandidate, got {:?} via {:?}",
                    current_state,
                    event
                );
            }
        }

        self.reorder_intent_state.set(new_state);

        // Map (new_state, phase, inputs) to ColumnReorderIntent.
        // Preserves EXACT output semantics from Stage 12:
        // - Hover phase → None
        // - Press phase → DragCandidate
        // - Drag phase → Dragging (requires drag_origin)
        // - Active phase → DropCandidate (requires drag_origin)
        //
        // The state machine now OWNS the lifecycle tracking, but output
        // intent derivation uses phase for backwards compatibility.
        match phase {
            InteractionPhase::Hover => {
                // Hover doesn't initiate reorder — no intent.
                ColumnReorderIntent::None
            }
            InteractionPhase::Press => {
                // Press on header body → potential drag candidate.
                ColumnReorderIntent::DragCandidate {
                    column_id,
                    column_index,
                }
            }
            InteractionPhase::Drag => {
                // Active drag → Dragging intent.
                // drag_origin is REQUIRED for Drag phase — no inference allowed.
                let (origin_id, origin_index) = match drag_origin {
                    Some(v) => v,
                    None => return ColumnReorderIntent::None,
                };
                ColumnReorderIntent::Dragging {
                    column_id: origin_id,
                    from_index: origin_index,
                    hover_index: column_index,
                }
            }
            InteractionPhase::Active => {
                // Active phase after drag → DropCandidate intent.
                // INV-LV-REORDER-5: Active is treated as drop-complete signal.
                // drag_origin is REQUIRED for Active phase — no inference allowed.
                let (origin_id, origin_index) = match drag_origin {
                    Some(v) => v,
                    None => return ColumnReorderIntent::None,
                };
                ColumnReorderIntent::DropCandidate {
                    column_id: origin_id,
                    from_index: origin_index,
                    to_index: column_index,
                }
            }
        }
    }

    // ========================================================================
    // Column Reorder Intent State Reset (Stage 29)
    // ========================================================================
    //
    // INV-LV-29-RESET-1: State reset always goes through transition().
    // INV-LV-29-RESET-2: Reset returns state to Idle.
    // INV-LV-29-RESET-3: No ad-hoc state assignment.
    //
    // This method is called at pointer lifecycle termination points:
    // - Pointer exit from header region
    // - Pointer cancel / capture loss
    // - Interaction abort (resize takes precedence, resize zone entered)

    /// Reset the column reorder intent state machine to Idle.
    ///
    /// This method should be called when the pointer lifecycle terminates
    /// without completing a reorder operation. It ensures no intent state
    /// remains "stuck" across pointer lifecycles.
    ///
    /// # Stage 29 Integration
    ///
    /// All state reset goes through `transition()` via `ReorderIntentEvent::Reset`.
    /// No direct state assignment is performed.
    ///
    /// # Lifecycle Termination Points
    ///
    /// This method is called internally when:
    /// - Pointer exits header region (hit_test_column returns None)
    /// - Resize takes precedence (is_resizing() is true)
    /// - Pointer enters resize zone
    ///
    /// External callers should invoke this when:
    /// - Pointer capture is lost
    /// - Pointer event is cancelled
    /// - Interaction is explicitly aborted
    ///
    /// # Invariants Enforced
    ///
    /// - INV-LV-29-RESET-1: State reset goes through transition().
    /// - INV-LV-29-RESET-2: Reset returns state to Idle.
    /// - INV-LV-29-RESET-3: No ad-hoc state assignment.
    /// - INV-LV-28-STATE-2: All intent evolution goes through transition().
    ///
    /// # Side Effects
    /// Updates internal `reorder_intent_state` via Cell.
    pub fn reset_reorder_intent_state(&self) {
        // INV-LV-29-RESET-1: All state reset goes through transition().
        // INV-LV-29-RESET-3: No ad-hoc state assignment.
        let current_state = self.reorder_intent_state.get();
        let new_state = transition(current_state, ReorderIntentEvent::Reset);
        self.reorder_intent_state.set(new_state);

        // Stage 31: Debug-only verification that Reset always produces Idle.
        #[cfg(debug_assertions)]
        debug_assert!(
            matches!(new_state, ColumnReorderIntentState::Idle),
            "Stage 31: reset_reorder_intent_state must produce Idle, got {:?}",
            new_state
        );
    }

    /// Map a column reorder intent to a directive.
    ///
    /// This method converts **intent** (what the user wants) to **directive**
    /// (what the system may do). The directive is a permission signal, not execution.
    ///
    /// # Semantic Boundaries (Stage 12)
    ///
    /// - Only `DropCandidate` produces a `WantsReorder` directive.
    /// - All other intents produce `None` directive.
    /// - The directive does NOT execute the reorder — it signals permission.
    ///
    /// # Arguments
    /// * `intent` - The resolved column reorder intent.
    ///
    /// # Returns
    /// The directive for the given intent:
    /// - `DropCandidate` → `WantsReorder` (if from_index != to_index)
    /// - All other intents → `None`
    ///
    /// # Invariants Enforced
    ///
    /// - INV-LV-REORDER-3: Directive is a permission signal, not execution.
    /// - FORBID-LV-REORDER-1: No column movement.
    ///
    /// # Side Effects
    /// None. This is a pure function.
    // ENFORCES: FORBID-LV-11-SHORTCUT-*
    // REQUIRES: ListViewIntentResolver + ListViewDirectiveMapper
    pub fn map_reorder_intent_to_directive(
        &self,
        intent: ColumnReorderIntent,
    ) -> ColumnReorderDirective {
        // INV-LV-REORDER-3: This is a pure query function — no mutation.
        // FORBID-LV-REORDER-1: No column movement — just return the directive.

        let result = match &intent {
            ColumnReorderIntent::DropCandidate {
                column_id,
                from_index,
                to_index,
            } => {
                // Only emit WantsReorder if indices differ.
                if from_index != to_index {
                    ColumnReorderDirective::WantsReorder {
                        column_id: *column_id,
                        from: *from_index,
                        to: *to_index,
                    }
                } else {
                    // Drop on same position → no reorder needed.
                    ColumnReorderDirective::None
                }
            }
            // All other intents → no directive.
            ColumnReorderIntent::None
            | ColumnReorderIntent::DragCandidate { .. }
            | ColumnReorderIntent::Dragging { .. } => ColumnReorderDirective::None,
        };

        // ====================================================================
        // Stage 34 Tripwire: Detect pipeline bypass
        // ====================================================================
        //
        // If DropCandidate with differing indices produces None, the pipeline
        // is broken. This catches future regressions where someone modifies
        // the matching logic incorrectly.
        #[cfg(debug_assertions)]
        if let ColumnReorderIntent::DropCandidate {
            column_id,
            from_index,
            to_index,
        } = &intent
        {
            if from_index != to_index && matches!(result, ColumnReorderDirective::None) {
                panic!(
                    "Column reorder pipeline bypass detected: \
                     DropCandidate(column_id={:?}, from={:?}, to={:?}) produced None directive",
                    column_id, from_index, to_index
                );
            }
        }

        result
    }

    // ========================================================================
    // Column Structure Directive Mapper (Stage 13)
    // ========================================================================
    //
    // INV-LV-STRUCT-1: Structure directives are declarative and side-effect free.
    // INV-LV-STRUCT-2: No column mutation.
    // INV-LV-STRUCT-3: Stage 12 semantics remain valid — this is an additive layer.
    // FORBID-LV-STRUCT-1: No column mutation.

    /// Map a column reorder directive to a column structure directive.
    ///
    /// This method converts Stage 12's `ColumnReorderDirective` to Stage 13's
    /// generalized `ColumnStructureDirective`. This establishes the unified
    /// directive pipeline: Intent → Reorder Directive → Structure Directive.
    ///
    /// # Semantic Boundaries (Stage 13)
    ///
    /// - `WantsReorder` → `Move` (direct 1:1 mapping)
    /// - `None` → `None`
    /// - No inference, no mutation, no geometry access.
    ///
    /// # Arguments
    /// * `reorder_directive` - The Stage 12 reorder directive.
    ///
    /// # Returns
    /// The corresponding column structure directive:
    /// - `WantsReorder { column_id, from, to }` → `Move { column_id, from, to }`
    /// - `None` → `None`
    ///
    /// # Invariants Enforced
    ///
    /// - INV-LV-STRUCT-1: Directive is declarative and side-effect free.
    /// - INV-LV-STRUCT-2: No column mutation.
    /// - INV-LV-STRUCT-3: Stage 12 semantics preserved.
    /// - FORBID-LV-STRUCT-1: No column mutation.
    ///
    /// # Side Effects
    /// None. This is a pure function.
    // ENFORCES: FORBID-LV-11-SHORTCUT-*
    // REQUIRES: ListViewIntentResolver + ListViewDirectiveMapper
    pub fn map_reorder_directive_to_structure_directive(
        &self,
        reorder_directive: ColumnReorderDirective,
    ) -> ColumnStructureDirective {
        // INV-LV-STRUCT-1: This is a pure function — no mutation, no side effects.
        // FORBID-LV-STRUCT-1: No column mutation — just return the mapped directive.

        match reorder_directive {
            ColumnReorderDirective::WantsReorder {
                column_id,
                from,
                to,
            } => {
                // Direct 1:1 mapping: WantsReorder → Move.
                ColumnStructureDirective::Move {
                    column_id,
                    from,
                    to,
                }
            }
            ColumnReorderDirective::None => ColumnStructureDirective::None,
        }
    }
}

impl DeferredWiring for ListView {
    fn is_fully_wired(&self) -> bool {
        self.header.is_set()
            && self.content.is_set()
            && self.footer.is_set()
            && self.body_content_adapter.is_set()
    }

    fn seal(&mut self) {
        assert!(
            self.is_fully_wired(),
            "ListView::seal called before fully wired (RFC-HAL-154: wiring incomplete)"
        );
        self.header.seal();
        self.content.seal();
        self.footer.seal();
        self.body_content_adapter.seal();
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

        // Stage 42D: Capture current layout width for geometry computation.
        // Geometry is always recomputed with current width — no interaction cancellation.
        let current_layout_width = constraints.max_width;

        // ====================================================================
        // Stage 42I: Clamp resize_pointer_x before geometry computation.
        //
        // INV-42I-HSCROLL-5: Clamp pointer_x to prevent lost columns.
        // ====================================================================
        if self.active_resize.is_some() {
            self.resize_pointer_x =
                self.clamp_resize_pointer_x(self.resize_intent_x, current_layout_width);
        }

        // ====================================================================
        // Stage 42/42E: Compute column geometry with preview state during
        // active resize or reorder operations.
        //
        // INV-LV-42-PREVIEW-1: During active resize, geometry uses proposed
        //   widths computed from current pointer position.
        // INV-LV-42-PREVIEW-2: During active reorder, geometry uses preview
        //   column order.
        // INV-LV-42-PREVIEW-3: Preview geometry is propagated to all consumers
        //   (header, body, footer) for synchronized visual feedback.
        // INV-LV-42D-WIDTH-1: All compute methods receive layout_width for
        //   geometry validity tracking.
        //
        // Stage 42E Invariants:
        // INV-LV-42E-1 (Authority): resize_pointer_x is the ONLY authority
        //   for separator X during active resize.
        // INV-LV-42E-2 (Projection): Drag state projects into geometry every
        //   frame via compute_proposed_widths().
        // INV-LV-42E-6 (No Implicit X Injection): Separator X comes ONLY from
        //   accumulated column widths, never from raw pointer position.
        // ====================================================================

        // Check for active resize: use preview widths
        // INV-LV-42E-2: This block runs every layout frame while dragging.
        if let Some(ref resize_state) = self.active_resize {
            if let Some(proposed) = self.compute_proposed_widths(self.resize_pointer_x) {
                // Get separator index (resized column index = separator index)
                let sep_idx = resize_state
                    .resized_column_index()
                    .map(|i| i.0)
                    .unwrap_or(0);

                // RFC-HAL-118D: ListView does not apply h_scroll_offset; ScrollArea handles it.
                self.frame_column_geometry = ComputedColumnGeometry::compute_with_preview_widths(
                    &self.columns,
                    &proposed.widths,
                    sep_idx,
                    current_layout_width,
                );
            } else {
                // Fallback to normal geometry if proposed computation fails
                // RFC-HAL-118D: ListView does not apply h_scroll_offset; ScrollArea handles it.
                self.frame_column_geometry =
                    ComputedColumnGeometry::compute(&self.columns, current_layout_width);
            }
        }
        // Check for active reorder: use preview column order
        else if let ColumnReorderIntentState::Dragging {
            column_id,
            origin_index,
        }
        | ColumnReorderIntentState::DropCandidate {
            column_id,
            target_index: origin_index,
        } = self.reorder_intent_state.get()
        {
            // Get current target index from state
            let target_idx = match self.reorder_intent_state.get() {
                ColumnReorderIntentState::DropCandidate { target_index, .. } => target_index,
                _ => origin_index, // During Dragging, target is same as origin initially
            };

            // RFC-HAL-118D: ListView does not apply h_scroll_offset; ScrollArea handles it.
            self.frame_column_geometry = ComputedColumnGeometry::compute_with_preview_order(
                &self.columns,
                origin_index,
                target_idx,
                column_id,
                current_layout_width,
            );
        }
        // Normal case: no active interaction
        else {
            // INV-LV-COLS-1: Compute column geometry once per frame.
            // Stage 1.5: Store in frame-local geometry for hit_test_column().
            // RFC-HAL-118D: ListView does not apply h_scroll_offset; ScrollArea handles it.
            self.frame_column_geometry =
                ComputedColumnGeometry::compute(&self.columns, current_layout_width);
        }

        // Stage 42: Set hover state on geometry for visual feedback
        // This allows header/footer to highlight the hovered resize handle
        if !self.is_resizing() {
            // Only show hover when not actively resizing
            self.frame_column_geometry.resize_hover_separator_index =
                self.resize_hover_separator_index;
        }

        // ====================================================================
        // Stage 42B: Single Geometry Authority
        //
        // INV-LV-42B-GEOM-1: One shared geometry instance for all consumers.
        // INV-LV-42B-GEOM-2: Header, body slots, and footer all read from
        //   the SAME Rc<RefCell<ComputedColumnGeometry>>.
        // INV-LV-42B-GEOM-3: No cloning to header/footer - they read directly
        //   from the shared sink.
        //
        // The external_geometry_sink (wired by the demo) is the single source.
        // Header and footer have been updated to read from their own
        // wire_column_geometry_source() which should be the SAME Rc.
        // ====================================================================
        if let Some(ref sink) = self.external_geometry_sink {
            *sink.borrow_mut() = self.frame_column_geometry.clone();
        }

        // ====================================================================
        // Phase 3: Compute content widths for auto-sizing (Double-Buffered)
        //
        // INV-AUTOSIZE-OWNERSHIP-1: ListView NEVER fabricates cell content.
        // INV-AUTOSIZE-OWNERSHIP-2: ListView does NOT measure strings it doesn't render.
        // INV-AUTOSIZE-DATAFLOW-1: Auto-size width from ACTUAL rendered content.
        // INV-AUTOSIZE-BOUNDARY-1: Cell measurement owned by slots, not ListView.
        //
        // INV-AUTOSIZE-DOUBLE-BUFFER-1: Cell widths use double-buffering.
        // INV-AUTOSIZE-DOUBLE-BUFFER-2: Write sink receives reports during paint.
        // INV-AUTOSIZE-DOUBLE-BUFFER-3: Read sink provides data during layout.
        // INV-AUTOSIZE-DOUBLE-BUFFER-4: Swap occurs at frame boundary.
        //
        // Data flow (double-buffered):
        //   1. Frame N paint: Slots report cell widths to column_width_sink (write)
        //   2. Frame N+1 layout: Swap write→read, clear write
        //   3. Frame N+1 layout: Read cell widths from column_width_sink_read
        //   4. Combine: max(header_width, cell_width) per column
        //   5. Cache result for use by take_pending_column_action()
        //
        // Note: One-frame lag for slot reports is acceptable. On first frame or
        // after column changes, cell_width may be 0.0, resulting in header-only
        // sizing. Subsequent frames get full content-based sizing.
        // ====================================================================

        // Step 1: Double-buffer swap at frame boundary.
        // INV-AUTOSIZE-DOUBLE-BUFFER-4: Swap write→read before reading.
        // This ensures auto-size reads the PREVIOUS frame's completed measurements,
        // not an empty sink that was just cleared.
        if let Some(ref write_sink) = self.column_width_sink {
            // Swap: Move write sink contents into read sink.
            // The write sink holds reports from the previous frame's paint.
            let write_data = write_sink.borrow_mut().drain();
            self.column_width_sink_read.clear();
            for (column_id, width) in write_data {
                self.column_width_sink_read.report(ColumnWidthReport {
                    column_id,
                    rendered_width: width,
                });
            }
            // Write sink is now empty (drain() cleared it).
            // Slots will report fresh widths to it during this frame's paint.
        }

        // Step 2: Clear and rebuild content width cache.
        self.cached_column_content_widths.clear();
        self.cached_column_content_widths
            .reserve(self.columns.len());

        // Step 3: For each column, compute max(header_width, cell_width).
        for col in &self.columns {
            // Measure header text (ListView renders headers, so this is valid).
            // INV-AUTOSIZE-OWNERSHIP-2: We only measure what we render.
            let (header_width, _) = cx
                .text_engine
                .measure(&col.header, DEFAULT_HEADER_TEXT_SIZE);

            // Get slot-reported cell width from READ sink (previous frame's data).
            // INV-AUTOSIZE-DOUBLE-BUFFER-3: Never read from write sink during layout.
            // INV-AUTOSIZE-BOUNDARY-1: Cell width comes from slots, not fabrication.
            let cell_width = self.column_width_sink_read.get(col.id).unwrap_or(0.0);

            // Combine: max of header and cell content width.
            let content_width = header_width.max(cell_width);
            self.cached_column_content_widths.push(content_width);

            #[cfg(feature = "trace-listview")]
            tracing::trace!(
                "[LV-AUTOSIZE] col={:?} header_w={:.1} cell_w={:.1} → content_w={:.1}",
                col.id,
                header_width,
                cell_width,
                content_width
            );
        }

        // ====================================================================
        // Compute horizontal_content_extent (Single Authoritative Value)
        //
        // INV-HEXTENT-SINGLE-1: This is the ONLY authoritative horizontal extent.
        // INV-HEXTENT-SINGLE-2: ScrollArea consumes via LayoutResult.content_size.width.
        //
        // Definition:
        //   horizontal_content_extent = max(
        //       right_edge_of_last_column_geometry,
        //       max_right_edge_of_all_measured_cell_content
        //   )
        //
        // The max_content_right_edge is computed by iterating visible columns,
        // tracking their x positions (same as geometry computation), and finding
        // max(col.x + content_width) across all columns.
        // ====================================================================
        let mut max_content_right_edge: f32 = 0.0;
        let mut x: f32 = 0.0;
        for (i, col) in self.columns.iter().enumerate() {
            if !col.visible {
                continue;
            }
            // Content width for this column (parallel to self.columns).
            let content_width = self
                .cached_column_content_widths
                .get(i)
                .copied()
                .unwrap_or(0.0);
            // Right edge of content = column x + content width.
            let content_right_edge = x + content_width;
            max_content_right_edge = max_content_right_edge.max(content_right_edge);
            // Advance x by column width (same as geometry computation).
            x += col.width;
        }
        // Column geometry extent = sum of visible column widths.
        let column_geometry_extent = self.frame_column_geometry.total_width;
        // Authoritative extent = max of geometry and content.
        self.horizontal_content_extent = column_geometry_extent.max(max_content_right_edge);

        #[cfg(feature = "trace-listview")]
        tracing::trace!(
            "[LV-HEXTENT] col_geom={:.1} content={:.1} → extent={:.1}",
            column_geometry_extent,
            max_content_right_edge,
            self.horizontal_content_extent
        );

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

        // Stage 42F: Store resolved body height for band hit-testing.
        self.frame_body_height = body_h;

        // Header rect: y=0..header_h
        let header_constraints = Constraints::tight(Size::new(total_width, header_h));
        let header_size = cx.layout_child(header_id, header_constraints);
        cx.set_child_rect(
            header_id,
            RectF::new(0.0, 0.0, header_size.width, header_size.height),
        );

        // Body rect: y=header_h..(h-footer_h)
        //
        // INV-ADAPTER-2: Pass horizontal extent DIRECTLY to BodyContentAdapter.
        // This is done via tree access BEFORE layout_child(), ensuring the
        // adapter's LayoutResult.content_size.width is correct for ScrollArea.
        let adapter_id = self.body_content_adapter.get();
        if let Some(node) = cx.tree.node_mut(adapter_id) {
            if let Some(adapter) = node
                .widget
                .as_any_mut()
                .downcast_mut::<ListViewBodyContentAdapter>()
            {
                adapter.set_horizontal_content_extent(self.horizontal_content_extent);
            }
        }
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

        // INV-HEXTENT-SINGLE-2: Report horizontal_content_extent via content_size.width.
        // - size.width = viewport width (constrained/realized size)
        // - content_size.width = horizontal_content_extent (single authoritative value)
        // ScrollArea uses content_size to detect overflow and enable horizontal scrolling.
        LayoutResult::new(
            Size::new(total_width, total_height),
            Size::new(self.horizontal_content_extent, total_height),
        )
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Stage 39: Visual reorder probe
        //
        // Renders overlay during column reorder:
        // - Ghost: semi-transparent rectangle at dragged column bounds
        // - Drop indicator: vertical line at target drop position
        //
        // Visibility: only when reorder_intent_state ∈ {Dragging, DropCandidate}
        // Data sources: reorder_intent_state + frame_column_geometry
        // No recomputation; fail fast if geometry unavailable.

        let state = self.reorder_intent_state.get();

        // Extract column_id for ghost and optional target_index for indicator.
        let (ghost_column_id, target_index) = match state {
            ColumnReorderIntentState::Dragging { column_id, .. } => (Some(column_id), None),
            ColumnReorderIntentState::DropCandidate {
                column_id,
                target_index,
            } => (Some(column_id), Some(target_index)),
            _ => (None, None),
        };

        // Early exit if not in reorder state.
        let Some(column_id) = ghost_column_id else {
            return;
        };

        // Geometry must be available (layout must have run).
        #[cfg(debug_assertions)]
        debug_assert!(
            self.layout_performed,
            "Stage 39: paint called before layout (no geometry available)"
        );

        let geometry = &self.frame_column_geometry;

        // Find dragged column geometry by column_id.
        let ghost_geom = geometry
            .visible_columns
            .iter()
            .find(|c| c.col_id == column_id);

        #[cfg(debug_assertions)]
        debug_assert!(
            ghost_geom.is_some(),
            "Stage 39: dragged column {:?} not found in geometry",
            column_id
        );

        // Draw ghost: semi-transparent rectangle at column bounds.
        if let Some(col) = ghost_geom {
            let ghost_rect = RectF::new(
                rect.x + col.x,
                rect.y,
                col.w,
                self.frame_header_height, // Ghost covers header height only
            );
            // Semi-transparent blue for ghost (distinct, visible)
            let ghost_color = Color::rgba(0.3, 0.5, 0.8, 0.4);
            cx.scene.push_rect(ghost_rect, ghost_color, 100); // High z-order for overlay
        }

        // Draw drop indicator: vertical line at target position.
        if let Some(target_idx) = target_index {
            let indicator_x = if target_idx < geometry.visible_columns.len() {
                // Left edge of target column
                geometry.visible_columns[target_idx].x
            } else {
                // After last column
                geometry.total_width
            };

            let indicator_rect = RectF::new(
                rect.x + indicator_x - 1.5, // Center 3px line on position
                rect.y,
                3.0, // 3px wide indicator
                rect.height,
            );
            // Distinct orange/yellow for indicator
            let indicator_color = Color::rgba(1.0, 0.6, 0.0, 0.9);
            cx.scene.push_rect(indicator_rect, indicator_color, 101); // Above ghost
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        // Stage 42: ListView handles pointer events for resize/reorder
        true
    }

    /// Stage 42I: ListView wants scroll events for horizontal scrolling.
    fn wants_scroll(&self) -> bool {
        true
    }

    /// Stage 43: Request animation frames during active resize.
    ///
    /// Returns true when a resize drag is active, forcing continuous frame
    /// ticking. This ensures layout runs every frame during resize, not just
    /// on pointer events. The actual geometry update happens in layout() —
    /// this method only ensures frames are requested.
    fn needs_animation(&self) -> bool {
        self.active_resize.is_some()
    }

    /// Stage 42: Handle pointer events for resize and reorder interactions.
    ///
    /// Event handling flow:
    /// 1. Pointer move: Update hover state, update resize position during drag
    /// 2. Pointer down: Start resize or reorder if in appropriate zone
    /// 3. Pointer up: Commit resize or reorder
    ///
    /// Post-42F Interaction Priority:
    /// - Capture phase: Handle Down in resize zones to PREEMPT child selection.
    /// - Target/Bubble phase: Handle Move/Up for ongoing resize (captured).
    ///
    /// INV-INTERACTION-PRIORITY-1: Resize in resize zone preempts list item selection.
    fn handle_event(
        &mut self,
        cx: &mut crate::core::widget::EventContext,
        event: &crate::core::event::Event,
        phase: crate::core::event::EventPhase,
    ) -> bool {
        use crate::core::event::{Event, EventPhase, PointerEventKind};

        let Event::Pointer(ptr) = event else {
            return false;
        };

        // Convert global pos to local coordinates for hit testing
        let point = Point::new(ptr.local_pos.0, ptr.local_pos.1);

        // Stage 43: Debug entry logging for all pointer events
        #[cfg(debug_assertions)]
        if matches!(ptr.kind, PointerEventKind::Down) {
            tracing::debug!(
                "[43-EVENT-ENTRY] ListView handle_event: phase={:?} kind={:?} local=({:.1}, {:.1}) \
                 header_h={:.1} body_h={:.1}",
                phase,
                ptr.kind,
                point.x,
                point.y,
                self.frame_header_height,
                self.frame_body_height,
            );
        }

        match ptr.kind {
            // ================================================================
            // Stage 45B: Pointer Move Handling (Active Resize Only)
            //
            // INV-LV-RESIZE-ACTIVATION: Armed state does NOT transition on Move.
            // INV-LV-42E-1 (Authority): During resize, update resize_pointer_x.
            // INV-LV-42E-3 (Hover Isolation): Hover only sets visual state index.
            // ================================================================
            PointerEventKind::Move => {
                // Stage 45B: Armed state does NOTHING on Move.
                // INV-LV-RESIZE-ACTIVATION: Active resize entered ONLY via DragStart.
                // Move while armed just waits for gesture system to emit DragStart.

                // During active resize: update pointer position for live preview.
                // INV-LV-42E-1: resize_pointer_x is updated here, drives geometry
                // via compute_proposed_widths() in layout().
                // INV-LV-42E-7 (Layout Scheduling): Request layout so geometry updates.
                // INV-42G-3 (Active Resize Frame Pump): Request continuous frames.
                if self.is_resizing() {
                    self.update_resize_position(point.x);
                    cx.invalidate_layout();
                    cx.request_continuous_frames();
                    return true;
                }

                // Not resizing: update hover state for visual feedback.
                // INV-LV-42E-3: Hover sets resize_hover_separator_index (visual
                // state only), does NOT mutate column widths or geometry.
                // INV-LV-42E-7 (Layout Scheduling): Request layout when hover changes.
                // INV-LV-42F-1: Hover works in all bands (header/body/footer).
                if self.layout_performed {
                    let old_hover = self.resize_hover();
                    let new_hover = self.resolve_hover_separator_index(point);

                    // Only invalidate layout if hover state actually changed
                    if old_hover != new_hover {
                        self.set_resize_hover(new_hover);
                        cx.invalidate_layout();
                        return true;
                    }
                }
                false
            }

            PointerEventKind::Down => {
                if !self.layout_performed {
                    return false;
                }

                // ================================================================
                // Stage 45B: Clear stale interaction state on new PointerDown.
                //
                // INV-LV-SEP-ARMED-4: Armed state does NOT depend on PointerUp for safety.
                // INV-LV-RESIZE-HYGIENE: Active resize cleared on new interaction.
                // If a previous interaction ended without PointerUp (escape, window
                // focus loss, DragCancel, etc.), interaction state might be stale.
                // Clear it here so the new interaction can proceed cleanly.
                // ================================================================
                if self.is_armed() {
                    #[cfg(debug_assertions)]
                    tracing::debug!("[45B-HYGIENE] Clearing stale armed state on new PointerDown");
                    self.disarm_resize();
                }
                if self.is_resizing() {
                    #[cfg(debug_assertions)]
                    tracing::debug!(
                        "[45B-HYGIENE] Clearing stale active resize on new PointerDown"
                    );
                    self.cancel_resize();
                }

                // ================================================================
                // Post-42F: Interaction Priority via Capture Phase
                //
                // INV-42G-2 (Resize Preemption in Body): If pointer is in a resize
                //   zone (header/body/footer), then on PointerDown in Capture phase,
                //   ListView MUST start resize and consume the event so children
                //   never see it.
                //
                // When in resize zone:
                //   - Capture phase: ARM resize, consume event, preempt List
                //   - Target/Bubble: n/a (event was consumed in Capture)
                //
                // When NOT in resize zone:
                //   - Capture phase: return false, let List handle selection
                //   - Target/Bubble: n/a (List consumed it)
                // ================================================================
                if phase == EventPhase::Capture {
                    // Stage 42G: Debug logging for capture phase hit testing
                    #[cfg(debug_assertions)]
                    {
                        let hit = self.hit_test_column(point);
                        tracing::debug!(
                            "[42G] ListView handle_event Capture Down: point=({:.1}, {:.1}), \
                             hit={:?}, header_h={:.1}, body_h={:.1}",
                            point.x,
                            point.y,
                            hit,
                            self.frame_header_height,
                            self.frame_body_height,
                        );
                    }

                    // Stage 42F/42G: Resize can start from any band (header/body/footer).
                    // INV-LV-42F-1: Same zone classification and separator mapping for all bands.
                    // INV-LV-42F-3: Single active_resize for the ListView.
                    if let Some(hit) = self.hit_test_column(point) {
                        if self.try_start_resize_from_hit(hit, point.x, cx) {
                            return true;
                        }
                    }

                    // ================================================================
                    // Stage 43: Band Ownership — Block Header/Footer Events
                    //
                    // INV-LV-43-BAND-1: Header band owns y = [0, frame_header_height).
                    //   Events in this range MUST NOT reach body children.
                    // INV-LV-43-BAND-2: Footer band owns y >= (frame_header_height + frame_body_height).
                    //   Events in this range MUST NOT reach body children.
                    // INV-LV-43-BAND-3: Only body band events may reach List for selection.
                    //
                    // This is the root cause fix for:
                    //   - Rows selectable "through" header/footer
                    //   - Clicking header/footer never selects a row
                    //
                    // By consuming events in header/footer bands (even when not in a
                    // resize zone), we prevent them from reaching List in Target phase.
                    // ================================================================
                    let in_header_band = point.y >= 0.0 && point.y < self.frame_header_height;
                    let footer_top = self.frame_header_height + self.frame_body_height;
                    let in_footer_band = point.y >= footer_top;

                    if in_header_band || in_footer_band {
                        // Event is in header/footer band. Consume to block selection in body.
                        // This does NOT block resize (handled above) or future column interactions.
                        return true;
                    }
                }
                false
            }

            PointerEventKind::Up => {
                // ================================================================
                // Stage 45: Handle PointerUp for armed and active resize states.
                //
                // INV-LV-SEP-ARMED-3: Armed state cleared on Up without effect.
                // INV-LV-SEP-2: Click (Down+Up without drag) leaves no visual residue.
                // INV-LV-42E-8 (Resize drag lifetime): End drag on PointerUp.
                // ================================================================

                // Stage 45: If armed (click without drag), just disarm and release.
                // INV-LV-SEP-ARMED-3: Armed state cleared, no visual effect.
                // INV-LV-SEP-2: State identical to before click.
                if self.is_armed() {
                    #[cfg(debug_assertions)]
                    tracing::debug!("[45-ARMED] Disarming on PointerUp (click without drag)");
                    self.disarm_resize();
                    cx.release_pointer();
                    // No layout invalidation needed - armed state had no visual effect.
                    return true;
                }

                // Active resize: commit and clean up.
                // INV-LV-42E-8: End drag unconditionally.
                if self.is_resizing() {
                    self.commit_resize();
                    // INV-LV-42E-9: Release pointer capture on resize end
                    cx.release_pointer();
                    // Clear hover state and invalidate layout for clean geometry
                    self.set_resize_hover(None);
                    cx.invalidate_layout();
                    return true;
                }
                false
            }

            // ================================================================
            // Stage 45B: DragStart Handler — Resize Activation
            //
            // INV-LV-RESIZE-ACTIVATION: Active resize MUST be entered ONLY via DragStart.
            // This is the ONLY path from armed → active.
            // ================================================================
            PointerEventKind::DragStart => {
                // Stage 45B: Activate armed resize on DragStart.
                // INV-LV-RESIZE-ACTIVATION: This is the only activation path.
                if self.is_armed() {
                    if self.activate_armed_resize() {
                        #[cfg(debug_assertions)]
                        tracing::debug!(
                            "[45B-DRAGSTART] Armed → Active resize on DragStart at x={:.1}",
                            point.x
                        );
                        // Now update position and request continuous frames.
                        self.update_resize_position(point.x);
                        cx.invalidate_layout();
                        cx.request_continuous_frames();
                        return true;
                    }
                }
                false
            }

            // ================================================================
            // Stage 45B: DoubleClick Handler — Column Auto-Size
            //
            // INV-LV-AUTOSIZE: Auto-size is a semantic action, not a resize gesture.
            // No arming, no capture, no gesture commit.
            //
            // INV-LV-SEP-ARITY-2: Column separators have max_click_arity = 2.
            // DoubleClick is terminal for separators — execute immediately.
            // Triple-click is meaningless for separators and must not delay action.
            //
            // INV-LV-SEP-NO-GESTURE: Column separator DoubleClick MUST NOT start
            // or finish any pointer gesture (no capture, no drag state, no inertia).
            // ================================================================
            PointerEventKind::DoubleClick => {
                // Step 1 — Log DoubleClick receipt for verification.
                #[cfg(feature = "trace-listview")]
                tracing::debug!(
                    "[LV-DBLCLICK] DoubleClick received at ({:.1}, {:.1})",
                    point.x,
                    point.y
                );

                if !self.layout_performed {
                    return false;
                }

                // Hit-test separator for auto-size target.
                if let Some(ListViewHit::Column {
                    column_index, zone, ..
                }) = self.hit_test_column(point)
                {
                    // Step 2 — Log hit-test result.
                    #[cfg(feature = "trace-listview")]
                    {
                        let zone_str = match zone {
                            ColumnHeaderZone::ResizeLeft => "Left",
                            ColumnHeaderZone::ResizeRight => "Right",
                            ColumnHeaderZone::Cell => "Cell",
                        };
                        tracing::debug!(
                            "[LV-DBLCLICK] Hit-test result: col_idx={} zone={}",
                            column_index.0,
                            zone_str
                        );
                    }

                    // INV-LV-ARITY-POLICY-1: Use zone's max_click_arity for decision.
                    if zone.max_click_arity() == ClickArity::Two {
                        // INV-LV-SEP-SHIFT-ALL: SHIFT modifies scope, not semantics.
                        // DoubleClick remains terminal; SHIFT/ALT expands or changes target set.
                        let action = if ptr.modifiers.alt {
                            // ALT + DoubleClick → reset ALL columns to default width
                            #[cfg(feature = "trace-listview")]
                            tracing::debug!("[LV-DBLCLICK] ALT modifier: reset all widths");
                            PendingColumnAction::ResetWidths
                        } else if ptr.modifiers.shift {
                            // SHIFT + DoubleClick → auto-size ALL columns
                            #[cfg(feature = "trace-listview")]
                            tracing::debug!("[LV-DBLCLICK] SHIFT modifier: auto-size all");
                            PendingColumnAction::AutoSizeAll
                        } else {
                            // Regular DoubleClick → auto-size single column
                            let target_index = match zone {
                                ColumnHeaderZone::ResizeLeft => {
                                    // Left edge of column N resizes column N-1.
                                    if column_index.0 == 0 {
                                        return false; // No column to left of first column
                                    }
                                    column_index.0 - 1
                                }
                                ColumnHeaderZone::ResizeRight => column_index.0,
                                ColumnHeaderZone::Cell => return false,
                            };

                            #[cfg(feature = "trace-listview")]
                            tracing::debug!(
                                "[LV-DBLCLICK] Regular: auto-size single col_idx={}",
                                target_index
                            );

                            PendingColumnAction::AutoSize {
                                column: ColumnIndex(target_index),
                            }
                        };

                        // INV-LV-ACTION-SEMANTIC-1: Store semantic action, not directive.
                        // Directive conversion happens in take_pending_column_action().
                        self.pending_column_action = Some(action);

                        // INV-LV-SEP-ARITY-2: Separator max_click_arity = 2.
                        // Execute immediately — no waiting for TripleClick.
                        // Clear all transient resize state NOW.
                        self.disarm_resize();
                        self.set_resize_hover(None);

                        // Invalidate layout for geometry refresh.
                        self.layout_performed = false;
                        cx.invalidate_layout();
                        return true;
                    } else {
                        // Cell zone — not a separator, no auto-size.
                        #[cfg(feature = "trace-listview")]
                        tracing::debug!("[LV-DBLCLICK] Cell zone — not a separator, no auto-size");
                    }
                }
                false
            }

            // ================================================================
            // Stage 44: Horizontal Scroll Removed
            //
            // RFC-118E compliance: ListView no longer handles horizontal scroll.
            // ScrollArea is the sole scroll authority. Scroll events pass through.
            // ================================================================
            PointerEventKind::Scroll { .. } => {
                // Stage 44: Do not intercept scroll events.
                // ScrollArea handles all scrolling.
                false
            }

            _ => false,
        }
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
