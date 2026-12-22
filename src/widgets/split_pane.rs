//! Two-pane allocation, divider interaction and retained auxiliary placement.
//!
//! The first installed child remains primary and the second remains auxiliary,
//! regardless of the auxiliary's physical side. Ratios always measure the first
//! child's share. Constructors only store child IDs; the caller must install two
//! distinct direct children through the owning tree or the ordinary split recipe.
//!
//! Use the owning tree's
//! [placement request](crate::core::widget_tree::WidgetTree::request_split_pane_placement)
//! for a mounted side/collapse change. Submission precedes scoped settlement;
//! the tree retains mount validation and auxiliary-branch participation.
//! [`SplitPaneRatios`] carries settled X/Y preferences without widget ownership;
//! the live callback can instead report a constrained drag preview or cancellation.

use std::cell::Cell;

use crate::{
    core::{
        animation::{Animation, Easing, TransitionHandle},
        event::{CancellationReason, CursorIcon, Event, EventPhase, KeyCode, KeyEvent, PointerButton, PointerEvent, PointerEventKind, PointerId},
        layout::{Axis, Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        style::{DecorationStack, DecorationState, FocusStyle},
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetAccessError},
    },
    utils::id::{TreeWidgetId, WidgetInternalId},
};

/// One sampled divider line and its current interaction presentation.
#[derive(Debug, Clone, Copy, PartialEq)]
struct DividerPaint {
    /// Line geometry in the coordinate space selected by its preparation owner.
    rect: RectF,

    /// Theme color selected from idle, hover or drag state.
    color: crate::core::paint::Color,

    /// Sampled focus-decoration amount.
    focus: f32,

    /// Whether the current visibility policy admits the line.
    visible: bool,
}

/// Prepared shared-surface geometry and paint, qualified by allocation and scale.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SharedDividerPaint {
    /// Exact allocation used for the later paint-consistency assertion.
    allocation: RectF,

    /// Physical pixels per logical unit used during preparation.
    scale: f32,

    /// Sampled paint translated back from viewport to allocation coordinates.
    paint: Option<DividerPaint>,

    /// Outward-grid-rounded footprint of the visible line after clipping.
    footprint: Option<RectF>,

    /// Viewport-space line geometry, retained even when the line is hidden.
    geometry: Option<RectF>,
}

/// Layout gap between panels.
const HANDLE_THICKNESS: f32 = 3.0;

/// Visual thickness of the painted handle bar, centered within the gutter.
const HANDLE_VISUAL_THICKNESS: f32 = 1.0;

/// Interactive hit band for drag initiation, centered on the layout handle.
/// Wider than the visible separator so users do not need pixel-perfect aim.
const HANDLE_HIT_THICKNESS: f32 = 9.0;

/// Keyboard step size in logical pixels.
const KB_STEP: f32 = 8.0;

/// Visibility of the existing divider line, independent of layout and hit testing.
///
/// The default is [`OnInteraction`](Self::OnInteraction). Both modes retain the
/// same line geometry, theme state colors and divider input eligibility.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SplitPaneDividerVisibility {
    /// Show while dragging, hovered or when sampled focus exceeds 0.001.
    #[default]
    OnInteraction,

    /// Also show the existing divider at rest, without changing its input policy.
    Always,
}

/// Construction-time divider presentation for one split, without inherited policy.
///
/// The default uses [`SplitPaneDividerVisibility::OnInteraction`]. Selecting
/// visibility neither creates focus/capture nor changes the gutter or hit band.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SplitPaneInteractionPolicy {
    /// Conditions under which this split's existing divider line is painted.
    pub divider_visibility: SplitPaneDividerVisibility,
}

/// Owned, copyable settled preferences for the original first installed pane.
///
/// Left and Right share the horizontal fraction; Bottom uses the vertical one.
/// This value carries no widget reference or mount identity. Import it from
/// `halcyon::widgets::split_pane::SplitPaneRatios` and use
/// [`SplitPane::with_preferred_ratios()`] to seed a new split.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplitPaneRatios {
    /// Settled first-child share on X, common to Left and Right.
    horizontal: f32,

    /// Settled first-child share on Y, used for Bottom.
    vertical: f32,
}

impl SplitPaneRatios {
    /// Return a pair when both fractions are finite and in inclusive `[0, 1]`.
    ///
    /// Otherwise return `None`; invalid input is not clamped. Each fraction is
    /// the original first pane's share of its axis, before layout constraints.
    pub fn new(horizontal: f32, vertical: f32) -> Option<Self> {
        (horizontal.is_finite() && vertical.is_finite() && (0.0..=1.0).contains(&horizontal) && (0.0..=1.0).contains(&vertical))
            .then_some(Self { horizontal, vertical })
    }

    /// The stored first-pane fraction on X, shared by Left and Right placement.
    pub fn horizontal(&self) -> f32 {
        self.horizontal
    }

    /// The stored first-pane fraction on Y, used by Bottom placement.
    pub fn vertical(&self) -> f32 {
        self.vertical
    }
}

/// Physical side occupied by the original second, auxiliary child.
///
/// The original first child remains primary; changing side does not swap IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitPaneSide {
    /// Place auxiliary before primary on X, reversing physical divider motion.
    Left,

    /// Place auxiliary after primary on Y.
    Bottom,

    /// Place auxiliary after primary on X.
    Right,
}

/// Side and collapsed state of a retained split's auxiliary child.
///
/// Read the committed value with [`SplitPane::placement`]. For a mounted change,
/// submit this value through the owning tree's checked placement request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitPanePlacement {
    /// Physical side of the auxiliary child, retained while it is collapsed.
    pub side: SplitPaneSide,

    /// Whether auxiliary participation is suspended while it stays mounted.
    ///
    /// When committed by the tree, primary receives the allocation and the divider
    /// is absent. This differs from merely assigning an inactive child a zero rect.
    pub collapsed: bool,
}

/// Refusal of the owning tree's checked retained-placement request.
///
/// No successful submission is implied by constructing a [`SplitPanePlacement`].
/// Access failures retain their underlying cause; invalid child roles do not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitPanePlacementError {
    /// The owning tree refused checked access, type, mount or phase admission.
    Access(WidgetAccessError),

    /// The split does not name two distinct installed direct children.
    InvalidChildren,
}

impl std::fmt::Display for SplitPanePlacementError {
    /// Formats the checked access refusal or the required direct-child relationship.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Access(error) => error.fmt(f),
            Self::InvalidChildren => f.write_str("SplitPane requires two distinct installed direct children"),
        }
    }
}

impl std::error::Error for SplitPanePlacementError {
    /// Exposes the underlying access cause; invalid child roles have no nested cause.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Access(error) => Some(error),
            Self::InvalidChildren => None,
        }
    }
}

/// Two installed panes separated by an internal draggable divider.
///
/// [`horizontal`](Self::horizontal) starts with auxiliary on the right;
/// [`vertical`](Self::vertical) starts with it below primary. Both start expanded
/// with 0.5 settled ratios, zero requested minima and a three-logical-unit gutter.
/// Compact mode reserves no gutter. Nominal line thickness is one logical unit;
/// the nine-unit hit band is clipped to the split's extent.
///
/// Layout resolves the current ratio against normalized child minima without
/// rewriting saved preferences. If the minima cannot both fit, their shares are
/// reduced proportionally. Pointer drag previews are provisional until release;
/// cancellation discards them. Focus is requested explicitly on a divider press:
/// this container does not opt into ordinary focus traversal.
///
/// Child identity and retained placement belong to the owning tree. The divider
/// is internal paint/input, not a child widget; panel backgrounds remain with
/// the panels. External preference storage remains application-owned.
pub struct SplitPane {
    /// Stable identity of this container, independent of child placement.
    id: WidgetInternalId,

    /// Original first child and persistent primary area.
    ///
    /// The caller must install it as one of two distinct direct children. Assigning
    /// an ID alone neither installs a subtree nor performs a checked mounted retarget.
    pub leading: NodeId,

    /// Original second child and persistent auxiliary pane.
    ///
    /// Its physical side and participation follow committed placement; the stored ID
    /// remains the auxiliary identity on Left, Right and Bottom.
    pub trailing: NodeId,

    /// Committed side/collapse value, published through tree settlement.
    placement: SplitPanePlacement,

    /// Per-instance construction-time divider visibility.
    interaction_policy: SplitPaneInteractionPolicy,

    /// Whether allocation reserves zero gutter instead of the default three units.
    compact_gutter: bool,

    /// Settled expanded first-child preference on X.
    horizontal_ratio: f32,

    /// Settled expanded first-child preference on Y.
    vertical_ratio: f32,

    /// Authored reset ratio, independent of a later saved preference seed.
    initial_ratio: f32,

    /// Raw first-child minimum along the current split axis, in logical units.
    leading_min: f32,

    /// Raw second-child minimum along the current split axis, in logical units.
    trailing_min: f32,

    /// Drag-start basis and optional qualified preview; absent outside a resize.
    drag_state: Option<DragState>,

    /// Local focus fact used by keyboard handling.
    focused: bool,

    /// Whether the pointer is observed in the divider hit zone.
    handle_hovered: bool,

    /// Last layout size used by divider geometry, clipping and input.
    layout_bounds: Size,

    /// Advisory live-ratio callback, configured with [`Self::on_ratio_changed()`].
    ///
    /// Values may describe a preview or cancellation of an active resize,
    /// resolved against current minima. This is not a commit notification or
    /// preference cache; observe [`Self::preferred_ratios()`] for settled values.
    pub on_ratio_changed: Option<Box<dyn FnMut(f32)>>,

    /// Last sampled focus presentation, also used when animation admission fails.
    focus_t: Cell<f32>,

    /// Optional focus transition sampled by the divider paint owner.
    focus_anim: Cell<Option<TransitionHandle>>,

    /// Prepared divider cache for shared-surface composition.
    shared_divider: Cell<Option<SharedDividerPaint>>,

    /// Neighbor separator runs supplied by the shared-surface owner.
    shared_separators: Cell<crate::core::widget_tree::shared_surfaces::Rects>,
}

/// Pointer-start basis and the latest preview qualified against settled preferences.
struct DragState {
    /// Ratio at press time, used for pointer-delta conversion.
    start_ratio: f32,

    /// Widget-local pointer coordinate at press time along the current axis.
    start_pos: f32,

    /// Available pane extent at press time for delta-to-ratio conversion.
    available: f32,

    /// Latest qualified adjustment, independent of subsequent layout clamps.
    proposal: Option<f32>,
}

impl SplitPane {
    /// Constructs an expanded split with auxiliary to the right of primary.
    ///
    /// Only stores the child IDs; it does not install or validate them. The caller
    /// must supply two distinct installed direct children when mounting.
    pub fn horizontal(leading: NodeId, trailing: NodeId) -> Self {
        Self::new(leading, trailing, SplitPaneSide::Right)
    }

    /// Constructs an expanded split with auxiliary below primary.
    ///
    /// Only stores the child IDs; installation and direct-child validation belong
    /// to the owning tree or ordinary split recipe.
    pub fn vertical(leading: NodeId, trailing: NodeId) -> Self {
        Self::new(leading, trailing, SplitPaneSide::Bottom)
    }

    /// Initializes one uninstalled split without checking child IDs or touching the tree.
    fn new(leading: NodeId, trailing: NodeId, side: SplitPaneSide) -> Self {
        Self {
            id: WidgetInternalId::new(),
            leading,
            trailing,
            placement: SplitPanePlacement { side, collapsed: false },
            interaction_policy: SplitPaneInteractionPolicy::default(),
            compact_gutter: false,
            horizontal_ratio: 0.5,
            vertical_ratio: 0.5,
            initial_ratio: 0.5,
            leading_min: 0.0,
            trailing_min: 0.0,
            drag_state: None,
            focused: false,
            handle_hovered: false,
            layout_bounds: Size::new(0.0, 0.0),
            on_ratio_changed: None,
            focus_t: Cell::new(0.0),
            focus_anim: Cell::new(None),
            shared_divider: Cell::new(None),
            shared_separators: Cell::new(Default::default()),
        }
    }

    /// The committed placement. Mounted requests publish at the next scoped
    /// widget availability settlement.
    pub fn placement(&self) -> SplitPanePlacement {
        self.placement
    }

    /// Cancels any residual resize, clears hover and stores the tree-approved placement.
    ///
    /// Mount revalidation, auxiliary participation and invalidation remain tree-owned.
    pub(crate) fn settle_placement(&mut self, placement: SplitPanePlacement) {
        self.cancel_resize();
        self.clear_handle_hover();
        self.placement = placement;
    }

    /// Selects this instance's divider visibility during construction.
    ///
    /// Does not alter geometry, hit eligibility, ratios or capture/focus behavior.
    pub fn with_interaction_policy(mut self, policy: SplitPaneInteractionPolicy) -> Self {
        self.interaction_policy = policy;
        self
    }

    /// Make the panels meet without the default three-logical-unit gutter.
    ///
    /// SPEC-HAL-267 section 17: this construction-time allocation choice is
    /// independent of divider visibility and preserves the nine-unit hit band.
    pub fn with_compact_gutter(mut self, compact: bool) -> Self {
        self.compact_gutter = compact;
        self
    }

    /// Reports the construction-time zero-gutter allocation choice.
    pub(crate) fn uses_compact_gutter(&self) -> bool {
        self.compact_gutter
    }

    /// Clears local divider hover and reports whether it was previously set.
    pub(crate) fn clear_handle_hover(&mut self) -> bool {
        std::mem::take(&mut self.handle_hovered)
    }

    /// Set both starting axis preferences and the authored double-click reset.
    ///
    /// This legacy raw input clamps out-of-range values and infinities to
    /// `[0, 1]`, but leaves NaN invalid. For a separate saved preference, call
    /// this before [`Self::with_preferred_ratios()`].
    pub fn initial_ratio(mut self, ratio: f32) -> Self {
        let r = ratio.clamp(0.0, 1.0);
        self.horizontal_ratio = r;
        self.vertical_ratio = r;
        self.initial_ratio = r;
        self
    }

    /// Seed both settled preferences when constructing a split.
    ///
    /// Preserves the authored reset, placement and child identities, and invokes
    /// no callback. Call [`Self::initial_ratio()`] first when the reset differs
    /// from this saved pair. This is construction configuration, not a live setter.
    pub fn with_preferred_ratios(mut self, ratios: SplitPaneRatios) -> Self {
        self.horizontal_ratio = ratios.horizontal;
        self.vertical_ratio = ratios.vertical;
        self
    }

    /// Read the settled pair independently of a live drag preview or layout clamp.
    ///
    /// Collapse, rounding and temporary allocation do not change this value.
    /// Reading has no input, layout or callback effect. A primary-button release
    /// settles a qualified proposal without an additional callback; cancelling
    /// an active resize discards it. Supported keyboard/reset adjustments settle
    /// outside a drag and remain provisional during one.
    ///
    /// Returns `None` if [`Self::initial_ratio()`] left an invalid raw value.
    /// Through [`WidgetTree::read_widget`](crate::core::widget_tree::WidgetTree::read_widget),
    /// that is `Ok(None)`, distinct from an access refusal reported as
    /// `Err(WidgetAccessError)`. The checked read requires the current live mount.
    pub fn preferred_ratios(&self) -> Option<SplitPaneRatios> {
        SplitPaneRatios::new(self.horizontal_ratio, self.vertical_ratio)
    }

    /// Whether the existing divider resize transaction is active.
    pub fn is_resize_active(&self) -> bool {
        self.drag_state.is_some()
    }

    /// Stores the raw primary minimum along the current split axis, in logical units.
    ///
    /// Calculations treat negative or nonfinite minima as zero. When both minima
    /// cannot fit, the available extent is divided proportionally rather than
    /// promising either requested minimum.
    pub fn leading_min(mut self, min: f32) -> Self {
        self.leading_min = min;
        self
    }

    /// Stores the raw auxiliary minimum along the current split axis, in logical units.
    ///
    /// Uses the same calculation-time normalization and proportional reduction as
    /// [`leading_min`](Self::leading_min); no layout or live validation runs here.
    pub fn trailing_min(mut self, min: f32) -> Self {
        self.trailing_min = min;
        self
    }

    /// Install an owned advisory live-ratio callback.
    ///
    /// Preview and active-resize cancellation values may be constrained by
    /// current minima. Release adds no commit callback. Read
    /// [`Self::preferred_ratios()`] at the application's capture boundary rather
    /// than saving each notification as a settled preference.
    pub fn on_ratio_changed<F: FnMut(f32) + 'static>(mut self, f: F) -> Self {
        self.on_ratio_changed = Some(Box::new(f));
        self
    }

    /// Derives the split axis from committed auxiliary placement.
    fn orientation(&self) -> Axis {
        match self.placement.side {
            SplitPaneSide::Left | SplitPaneSide::Right => Axis::Horizontal,
            SplitPaneSide::Bottom => Axis::Vertical,
        }
    }

    /// Whether auxiliary occupies the physical extent before primary.
    fn auxiliary_first(&self) -> bool {
        self.placement.side == SplitPaneSide::Left
    }

    /// Selects the saved first-child preference for the current axis.
    fn settled_ratio(&self) -> f32 {
        match self.orientation() {
            Axis::Horizontal => self.horizontal_ratio,
            Axis::Vertical => self.vertical_ratio,
        }
    }

    /// Uses a qualified drag preview when present, otherwise the settled preference.
    fn split_ratio(&self) -> f32 {
        self.drag_state.as_ref().and_then(|drag| drag.proposal).unwrap_or_else(|| self.settled_ratio())
    }

    /// Total space along the split axis from cached layout bounds.
    fn axis_total(&self) -> f32 {
        match self.orientation() {
            Axis::Horizontal => self.layout_bounds.width,
            Axis::Vertical => self.layout_bounds.height,
        }
    }

    /// Reserves either the configured zero gutter or the default layout gap.
    fn gutter_thickness(&self) -> f32 {
        if self.compact_gutter { 0.0 } else { HANDLE_THICKNESS }
    }

    /// Available space for panels (total minus gutter thickness).
    fn available(&self) -> f32 {
        (self.axis_total() - self.gutter_thickness()).max(0.0)
    }

    /// Treats negative/nonfinite minima as zero without changing the stored request.
    fn normalized_min_size(min: f32) -> f32 {
        if min.is_finite() { min.max(0.0) } else { 0.0 }
    }

    /// Resolves the permitted primary extent, including proportional minimum reduction.
    fn leading_size_bounds_for_available(&self, available: f32) -> (f32, f32) {
        // Resolve only a finite positive pane allocation.
        if !available.is_finite() || available <= 0.0 {
            return (0.0, 0.0);
        }

        let leading_min = Self::normalized_min_size(self.leading_min);
        let trailing_min = Self::normalized_min_size(self.trailing_min);
        let combined_min = f64::from(leading_min) + f64::from(trailing_min);

        // Satisfy both normalized minima when possible; otherwise reduce them together.
        if combined_min <= f64::from(available) {
            return (leading_min, available - trailing_min);
        }

        if combined_min > 0.0 {
            let leading_share = f64::from(leading_min) / combined_min;
            let leading_size = (f64::from(available) * leading_share).round().clamp(0.0, f64::from(available)) as f32;
            return (leading_size, leading_size);
        }

        (0.0, available)
    }

    /// Converts current size bounds to ratios while retaining the existing degenerate fallback.
    fn ratio_bounds_for_available(&self, available: f32) -> (f32, f32) {
        if !available.is_finite() || available <= 0.0 {
            let ratio = self.split_ratio().max(0.0).min(1.0);
            return (ratio, ratio);
        }

        let (min_size, max_size) = self.leading_size_bounds_for_available(available);
        let min_ratio = (min_size / available).max(0.0).min(1.0);
        let max_ratio = (max_size / available).max(min_ratio).min(1.0);
        (min_ratio, max_ratio)
    }

    /// Resolves a ratio into a rounded, minimum-constrained first-child extent.
    fn leading_size_for_available(&self, available: f32, ratio: f32) -> f32 {
        if !available.is_finite() || available <= 0.0 {
            return 0.0;
        }

        let ratio = if ratio.is_finite() { ratio.max(0.0).min(1.0) } else { self.split_ratio().max(0.0).min(1.0) };
        let raw = (available * ratio).round();
        let (min_size, max_size) = self.leading_size_bounds_for_available(available);
        raw.max(min_size).min(max_size)
    }

    /// Extent before the physical seam, which can belong to either pane.
    fn extent_before_divider(&self) -> f32 {
        let available = self.available();
        let primary = self.leading_size_for_available(available, self.split_ratio());
        if self.auxiliary_first() { available - primary } else { primary }
    }

    /// Resize cursor for current orientation.
    fn resize_cursor(&self) -> CursorIcon {
        match self.orientation() {
            Axis::Horizontal => CursorIcon::ColResize,
            Axis::Vertical => CursorIcon::RowResize,
        }
    }

    /// Extract pointer position along split axis (widget-local).
    fn axis_pos(&self, pe: &PointerEvent) -> f32 {
        match self.orientation() {
            Axis::Horizontal => pe.local_pos.0,
            Axis::Vertical => pe.local_pos.1,
        }
    }

    /// Expands the gutter to the hit-band width and clips it to the split axis.
    fn handle_hit_bounds(&self) -> (f32, f32) {
        let leading = self.extent_before_divider();
        let gutter = self.gutter_thickness();
        let expansion = ((HANDLE_HIT_THICKNESS - gutter) / 2.0).max(0.0);
        let start = (leading - expansion).max(0.0);
        let end = (leading + gutter + expansion).min(self.axis_total());
        (start, end)
    }

    /// Check if a position along the split axis is within the handle hit zone.
    fn in_handle_hit_zone(&self, axis_pos: f32) -> bool {
        let (start, end) = self.handle_hit_bounds();
        axis_pos >= start && axis_pos <= end
    }

    /// Clamp ratio to respect min constraints.
    fn clamp_ratio(&self, ratio: f32) -> f32 {
        let available = self.available();
        let (min_ratio, max_ratio) = self.ratio_bounds_for_available(available);
        let ratio = if ratio.is_finite() { ratio } else { self.split_ratio() };
        ratio.max(min_ratio).min(max_ratio)
    }

    /// Stores a ratio only on the axis selected by committed placement.
    fn settle_ratio(&mut self, ratio: f32) {
        match self.orientation() {
            Axis::Horizontal => self.horizontal_ratio = ratio,
            Axis::Vertical => self.vertical_ratio = ratio,
        }
    }

    /// Resolve a live adjustment and fire the existing advisory callback.
    fn set_ratio(&mut self, ratio: f32) {
        let ratio = self.clamp_ratio(ratio);

        if self.drag_state.is_some() {
            let available = self.available();
            let baseline = self.clamp_ratio(self.settled_ratio());

            // Qualify a preview only against the settled ratio at this same allocation.
            if available.is_finite() && available > 0.0 && ratio.is_finite() && baseline.is_finite() {
                self.drag_state.as_mut().unwrap().proposal = (ratio != baseline).then_some(ratio);
            }
        } else {
            self.settle_ratio(ratio);
        }

        if let Some(cb) = &mut self.on_ratio_changed {
            cb(ratio);
        }
    }

    /// Discards an active preview and reports the currently resolved settled ratio.
    ///
    /// Returns false without a callback when no resize exists. Allocation clamps
    /// used for the cancellation notification do not overwrite saved preferences.
    fn cancel_resize(&mut self) -> bool {
        let Some(_) = self.drag_state.take() else {
            return false;
        };

        let ratio = self.clamp_ratio(self.settled_ratio());
        if let Some(cb) = &mut self.on_ratio_changed {
            cb(ratio);
        }

        true
    }

    /// Routes local divider presses, previews, release/reset and hover through normal capture.
    fn handle_pointer(&mut self, cx: &mut EventContext, pe: &PointerEvent) -> bool {
        let pos = self.axis_pos(pe);

        match pe.kind {
            PointerEventKind::Down if pe.button == Some(PointerButton::Primary) => {
                if self.in_handle_hit_zone(pos) {
                    let available = self.available();
                    self.drag_state = Some(DragState {
                        start_ratio: self.split_ratio(),
                        start_pos: pos,
                        available,
                        proposal: None,
                    });

                    cx.capture_pointer(PointerButton::Primary);
                    cx.request_cursor(self.resize_cursor());
                    cx.request_focus();
                    return true;
                }

                false
            }
            PointerEventKind::Move if self.drag_state.is_some() => {
                let drag = self.drag_state.as_ref().unwrap();
                if drag.available > 0.0 {
                    let delta = if self.auxiliary_first() { drag.start_pos - pos } else { pos - drag.start_pos };
                    let proposed = drag.start_ratio + delta / drag.available;
                    self.set_ratio(proposed);
                }

                cx.request_cursor(self.resize_cursor());
                cx.invalidate_layout();
                true
            }
            PointerEventKind::Up if self.drag_state.is_some() && pe.button == Some(PointerButton::Primary) => {
                if let Some(ratio) = self.drag_state.take().and_then(|drag| drag.proposal) {
                    self.settle_ratio(ratio);
                }

                cx.invalidate_layout();
                true
            }
            PointerEventKind::DoubleClick => {
                if self.in_handle_hit_zone(pos) {
                    self.set_ratio(self.initial_ratio);
                    cx.invalidate_layout();
                    return true;
                }
                false
            }
            PointerEventKind::Move => {
                // Hover detection
                let in_zone = self.in_handle_hit_zone(pos);
                if in_zone {
                    if !self.handle_hovered {
                        self.handle_hovered = true;
                    }
                    cx.request_cursor(self.resize_cursor());
                    true
                } else if !in_zone && self.handle_hovered {
                    self.handle_hovered = false;
                    cx.invalidate_paint();
                    false
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// Applies focused key-down adjustments or cancels an active resize on Escape.
    ///
    /// Axis arrows use the existing eight-unit step; Home/End select physical bounds.
    fn handle_key(&mut self, cx: &mut EventContext, ke: &KeyEvent) -> bool {
        if !ke.is_down || !self.focused {
            return false;
        }

        // Escape during drag: cancel
        if ke.key_code == KeyCode::Escape && self.cancel_resize() {
            cx.invalidate_layout();
            return true;
        }

        let available = self.available();
        if available <= 0.0 {
            return false;
        }

        let step = KB_STEP / available;
        let step_ratio = if self.auxiliary_first() { -step } else { step };
        let ratio = self.split_ratio();
        let next = match (self.orientation(), ke.key_code) {
            (Axis::Horizontal, KeyCode::Right) | (Axis::Vertical, KeyCode::Down) => ratio + step_ratio,
            (Axis::Horizontal, KeyCode::Left) | (Axis::Vertical, KeyCode::Up) => ratio - step_ratio,
            (_, KeyCode::Home | KeyCode::End) => {
                let (min, max) = self.ratio_bounds_for_available(available);
                if (ke.key_code == KeyCode::Home) != self.auxiliary_first() { min } else { max }
            }
            _ => return false,
        };

        self.set_ratio(next);
        cx.invalidate_layout();

        true
    }

    /// Exposes the committed axis to shared-surface preparation.
    pub(crate) fn shared_axis(&self) -> Axis {
        self.orientation()
    }

    /// Samples divider state for this allocation/scale and caches local paint plus viewport bounds.
    ///
    /// The visible footprint is clipped then rounded outward to the physical grid.
    /// Returns whether the complete prepared cache changed.
    pub(crate) fn prepare_shared_divider(
        &self,
        allocation: RectF,
        clip: RectF,
        scroll: (f32, f32),
        scale: f32,
        timeline: &crate::core::animation::Timeline,
        theme: &crate::core::theme::Theme,
    ) -> bool {
        let rect = allocation.translate(-scroll.0, -scroll.1);
        let paint = self.divider_paint(rect, scale, |handle| timeline.get(handle), theme, true);
        let geometry = paint.map(|p| p.rect);
        let footprint = paint
            .filter(|p| p.visible)
            .and_then(|p| p.rect.intersection(&rect))
            .and_then(|r| r.intersection(&clip))
            .map(|r| {
                let x = (r.x * scale).floor() / scale;
                let y = (r.y * scale).floor() / scale;
                RectF::new(x, y, (r.right() * scale).ceil() / scale - x, (r.bottom() * scale).ceil() / scale - y)
            });

        let paint = paint.map(|p| DividerPaint {
            rect: p.rect.translate(scroll.0, scroll.1),
            ..p
        });

        let next = Some(SharedDividerPaint {
            allocation,
            scale,
            paint,
            footprint,
            geometry,
        });

        if self.shared_divider.get() == next {
            false
        } else {
            self.shared_divider.set(next);
            true
        }
    }

    /// Returns the prepared visible footprint in viewport coordinates.
    pub(crate) fn shared_divider_footprint(&self) -> Option<RectF> {
        self.shared_divider.get().and_then(|p| p.footprint)
    }

    /// Returns prepared viewport line geometry, including a currently hidden line.
    pub(crate) fn shared_divider_geometry(&self) -> Option<RectF> {
        self.shared_divider.get().and_then(|p| p.geometry)
    }

    /// Combines supplied separator runs with the divider's visible prepared footprint.
    pub(crate) fn shared_boundary_runs(&self) -> crate::core::widget_tree::shared_surfaces::Rects {
        let mut runs = self.shared_separators.get();
        if let Some(r) = self.shared_divider_footprint() {
            runs.add(r)
        }
        runs
    }

    /// Stores neighbor separator runs without changing divider preparation.
    pub(crate) fn set_shared_separator_runs(&self, runs: crate::core::widget_tree::shared_surfaces::Rects) {
        self.shared_separators.set(runs)
    }

    /// Clears supplied runs and divider preparation; reports whether a divider cache existed.
    pub(crate) fn clear_shared_divider(&self) -> bool {
        self.shared_separators.set(Default::default());
        self.shared_divider.take().is_some()
    }

    /// Computes line geometry, samples focus and selects visibility/color without painting.
    fn divider_paint(
        &self,
        rect: RectF,
        scale: f32,
        sample: impl Fn(TransitionHandle) -> Option<f32>,
        theme: &crate::core::theme::Theme,
        shared: bool,
    ) -> Option<DividerPaint> {
        if self.placement.collapsed {
            return None;
        }

        let leading = self.extent_before_divider();

        let visual_offset = if self.compact_gutter {
            -HANDLE_VISUAL_THICKNESS * 0.5
        } else {
            ((self.gutter_thickness() - HANDLE_VISUAL_THICKNESS) / 2.0).floor()
        };
        let handle_rect = match self.orientation() {
            Axis::Horizontal => RectF::new(rect.x + leading + visual_offset, rect.y, HANDLE_VISUAL_THICKNESS, rect.height),
            Axis::Vertical => RectF::new(rect.x, rect.y + leading + visual_offset, rect.width, HANDLE_VISUAL_THICKNESS),
        };

        let handle_rect = if self.compact_gutter || shared {
            let x = snap_to_physical(handle_rect.x, scale);
            let y = snap_to_physical(handle_rect.y, scale);
            let right = snap_to_physical(handle_rect.right(), scale);
            let bottom = snap_to_physical(handle_rect.bottom(), scale);
            RectF::new(x, y, (right - x).max(0.0), (bottom - y).max(0.0))
        } else {
            handle_rect
        };

        // Consume focus animation
        {
            let _allow = crate::core::rect_authority::is_paint_phase_active().then(crate::core::rect_authority::AllowPaintMutationGuard::enter);

            if let Some(handle) = self.focus_anim.get() {
                if let Some(value) = sample(handle) {
                    self.focus_t.set(value);
                } else {
                    self.focus_anim.set(None);
                }
            }
        }

        let focus_val = self.focus_t.get();
        let active_or_discoverable = self.drag_state.is_some() || self.handle_hovered || focus_val > 0.001;
        let visible = self.interaction_policy.divider_visibility == SplitPaneDividerVisibility::Always || active_or_discoverable;

        // Pick color based on state — follows border color progression.
        let color = if self.drag_state.is_some() {
            theme.colors.accents.primary
        } else if self.handle_hovered {
            theme.colors.borders.strong
        } else {
            theme.colors.borders.default
        };

        Some(DividerPaint {
            rect: handle_rect,
            color,
            focus: focus_val,
            visible,
        })
    }

    /// Paints the prepared or owner-local divider with allocation/scale custody checks.
    fn paint_divider(&self, cx: &mut PaintContext, rect: RectF) {
        let paint = if let Some(prepared) = self.shared_divider.get() {
            assert_eq!(prepared.allocation, rect, "shared divider must use current prepared geometry");
            assert_eq!(prepared.scale, cx.scale_factor, "shared divider must use current prepared scale");
            prepared.paint
        } else {
            // Undeclared instances retain their ordinary owner-local sampling.
            self.divider_paint(rect, cx.scale_factor, |handle| cx.get_animation(handle), cx.theme, false)
        };

        // A missing or hidden sample produces no divider primitives.
        let Some(DividerPaint {
            rect: handle_rect,
            color,
            focus: focus_val,
            visible,
        }) = paint
        else {
            return;
        };

        if !visible {
            return;
        }

        // Build decoration stack
        let mut stack = DecorationStack::background(color, 0.0);
        if focus_val > 0.001 {
            let fr = &cx.theme.focus_ring;
            stack = stack.with_focus(FocusStyle::shadow_ring(fr.spread, fr.softness, cx.theme.colors.borders.focus.with_alpha(fr.alpha), 0.0));
        }

        let state = DecorationState {
            focused:    false,
            focus_t:    focus_val,
            hover_t:    0.0,
            draw_hover: false,
        };

        if self.compact_gutter {
            cx.scene.begin_clip(rect, None);
        }

        stack.paint(cx.scene, handle_rect, state, 2);

        if self.compact_gutter {
            cx.scene.end_clip();
        }
    }
}

impl WidgetDowncast for SplitPane {
    /// Provides immutable downcasting to this concrete split.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Provides mutable downcasting without changing split identity.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for SplitPane {
    /// Allocates primary/auxiliary from the current placement and ratio basis.
    ///
    /// Collapsed layout visits only primary. An unbounded main axis measures both
    /// children without ratio arithmetic and reports the normalized minima plus
    /// gutter as its preferred main extent. A finite allocation resolves the two
    /// pane extents without writing saved preferences.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        if self.placement.collapsed {
            // The primary takes the available allocation. An unbounded axis
            // still measures naturally, and the retained auxiliary is skipped.
            let primary = Constraints::new(
                if constraints.max_width.is_finite() { constraints.max_width } else { constraints.min_width },
                constraints.max_width,
                if constraints.max_height.is_finite() { constraints.max_height } else { constraints.min_height },
                constraints.max_height,
            );

            let size = primary.constrain(cx.layout_child(self.leading, primary));
            cx.set_child_rect(self.leading, RectF::new(0.0, 0.0, size.width, size.height));
            self.layout_bounds = size;

            return LayoutResult::fit(size);
        }

        let orientation = self.orientation();
        // INV-SPLITPANE-UNBOUNDED-MAIN: Measure before a finite ratio allocation.
        // An infinite main extent is forwarded to children without ratio arithmetic.
        let main_unbounded = match orientation {
            Axis::Horizontal => !constraints.max_width.is_finite(),
            Axis::Vertical => !constraints.max_height.is_finite(),
        };

        if main_unbounded {
            let cross_min = match orientation {
                Axis::Horizontal => constraints.min_height,
                Axis::Vertical => constraints.min_width,
            };
            let cross_max = match orientation {
                Axis::Horizontal => constraints.max_height,
                Axis::Vertical => constraints.max_width,
            };

            // Preserve incoming cross-axis bounds while measuring each pane's natural main extent.
            let child_c = match orientation {
                Axis::Horizontal => Constraints::new(0.0, f32::INFINITY, cross_min, cross_max),
                Axis::Vertical => Constraints::new(cross_min, cross_max, 0.0, f32::INFINITY),
            };

            let leading_result = cx.layout_child(self.leading, child_c);
            cx.set_child_rect(self.leading, RectF::new(0.0, 0.0, leading_result.width, leading_result.height));
            let trailing_result = cx.layout_child(self.trailing, child_c);
            cx.set_child_rect(self.trailing, RectF::new(0.0, 0.0, trailing_result.width, trailing_result.height));

            // Preferred main = minimum viable total split.
            let preferred_main = Self::normalized_min_size(self.leading_min) + self.gutter_thickness() + Self::normalized_min_size(self.trailing_min);

            // Cross extent: if the parent bounded cross, use that; otherwise
            // synthesize from children's reported cross sizes (mirrors the
            // bounded path's cross-axis logic below).
            let cross = if cross_max.is_finite() {
                cross_max
            } else {
                let lead_cross = match orientation {
                    Axis::Horizontal => leading_result.height,
                    Axis::Vertical => leading_result.width,
                };
                let trail_cross = match orientation {
                    Axis::Horizontal => trailing_result.height,
                    Axis::Vertical => trailing_result.width,
                };
                lead_cross.max(trail_cross).max(cross_min)
            };
            let size = match orientation {
                Axis::Horizontal => Size::new(preferred_main, cross),
                Axis::Vertical => Size::new(cross, preferred_main),
            };

            self.layout_bounds = size;

            return LayoutResult::fit(constraints.constrain(size));
        }

        // Bounded main axis: ratio split. The unbounded case has returned
        // above, so `max_{width,height}` on the main axis is guaranteed finite.
        let total = match orientation {
            Axis::Horizontal => constraints.max_width,
            Axis::Vertical => constraints.max_height,
        };

        debug_assert!(total.is_finite(), "INV-SPLITPANE-UNBOUNDED-MAIN: bounded path entered with non-finite total");

        let cross_max = match orientation {
            Axis::Horizontal => constraints.max_height,
            Axis::Vertical => constraints.max_width,
        };
        let cross_min = match orientation {
            Axis::Horizontal => constraints.min_height,
            Axis::Vertical => constraints.min_width,
        };

        let gutter = self.gutter_thickness();
        let available = (total - gutter).max(0.0);
        let leading_size = self.leading_size_for_available(available, self.split_ratio());
        let trailing_size = (available - leading_size).max(0.0);

        // Build child constraints
        let (leading_c, trailing_c) = match orientation {
            Axis::Horizontal => {
                (Constraints::new(leading_size, leading_size, cross_min, cross_max), Constraints::new(trailing_size, trailing_size, cross_min, cross_max))
            }
            Axis::Vertical => {
                (Constraints::new(cross_min, cross_max, leading_size, leading_size), Constraints::new(cross_min, cross_max, trailing_size, trailing_size))
            }
        };

        // Layout leading child
        let leading_result_size = cx.layout_child(self.leading, leading_c);
        let leading_x = if self.auxiliary_first() { trailing_size + gutter } else { 0.0 };
        cx.set_child_rect(self.leading, RectF::new(leading_x, 0.0, leading_result_size.width, leading_result_size.height));

        // Layout trailing child
        let trailing_result_size = cx.layout_child(self.trailing, trailing_c);
        let trailing_rect = match orientation {
            Axis::Horizontal if self.auxiliary_first() => RectF::new(0.0, 0.0, trailing_result_size.width, trailing_result_size.height),
            Axis::Horizontal => RectF::new(leading_size + gutter, 0.0, trailing_result_size.width, trailing_result_size.height),
            Axis::Vertical => RectF::new(0.0, leading_size + gutter, trailing_result_size.width, trailing_result_size.height),
        };
        cx.set_child_rect(self.trailing, trailing_rect);

        // Final size — use max of children's cross sizes when cross-axis is unbounded
        let cross = if cross_max.is_finite() {
            cross_max
        } else {
            let leading_cross = match orientation {
                Axis::Horizontal => leading_result_size.height,
                Axis::Vertical => leading_result_size.width,
            };
            let trailing_cross = match orientation {
                Axis::Horizontal => trailing_result_size.height,
                Axis::Vertical => trailing_result_size.width,
            };
            leading_cross.max(trailing_cross).max(cross_min)
        };
        let final_size = match orientation {
            Axis::Horizontal => Size::new(total, cross),
            Axis::Vertical => Size::new(cross, total),
        };
        let final_size = constraints.constrain(final_size);

        self.layout_bounds = final_size;

        LayoutResult::fit(final_size)
    }

    /// Paints the default-gutter divider; panel visuals remain child-owned.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if !self.compact_gutter {
            self.paint_divider(cx, rect);
        }
    }

    /// Paints the compact divider after child content, clipped to this allocation.
    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, _widget_id: TreeWidgetId) {
        if self.compact_gutter {
            self.paint_divider(cx, rect);
        }
    }

    /// Routes eligible divider pointer/key phases; collapsed placement handles neither.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if self.placement.collapsed {
            return false;
        }

        match event {
            Event::Pointer(pe) if phase == EventPhase::Capture || phase == EventPhase::Target => self.handle_pointer(cx, pe),
            Event::Key(ke) if phase == EventPhase::Target => self.handle_key(cx, ke),
            _ => false,
        }
    }

    /// Returns the container's stable identity, independent of the current side.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Allows hits on the expanded container and excludes the collapsed divider owner.
    fn hit_testable(&self) -> bool {
        !self.placement.collapsed
    }

    /// Identifies this container in widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "SplitPane"
    }

    /// Returns the cached local allocation as this container's clip bounds.
    fn clip_bounds(&self) -> Option<RectF> {
        Some(RectF::new(0.0, 0.0, self.layout_bounds.width, self.layout_bounds.height))
    }

    /// Declares no requirement for a bounded viewport during measurement.
    ///
    /// The unbounded path reports the split's minimum viable main extent.
    /// The parent can then allocate a finite extent for ordinary ratio layout,
    /// without measuring the split as claiming the entire offered main axis.
    fn needs_viewport_constraint(&self) -> bool {
        false
    }

    /// Excludes the container from ordinary focus traversal.
    ///
    /// A primary divider press requests focus explicitly through its event context.
    fn focusable(&self) -> bool {
        // false: prevents ancestor-walk focus when clicking panel content.
        // Focus obtained explicitly via cx.request_focus() on handle click.
        false
    }

    /// Records focus and starts the existing 0.08-second ease-out presentation.
    ///
    /// If animation admission fails, stores the focused endpoint directly.
    fn on_focus(&mut self, cx: &mut EventContext) {
        self.focused = true;

        let anim = Animation {
            from:     self.focus_t.get(),
            to:       1.0,
            duration: 0.08,
            easing:   Easing::EaseOut,
        };

        if let Some(handle) = cx.start_animation(anim) {
            self.focus_anim.set(Some(handle));
        } else {
            self.focus_t.set(1.0);
            self.focus_anim.set(None);
        }
    }

    /// Records blur and starts the existing 0.08-second ease-in presentation.
    ///
    /// If animation admission fails, stores the unfocused endpoint directly.
    fn on_blur(&mut self, cx: &mut EventContext) {
        self.focused = false;

        let anim = Animation {
            from:     self.focus_t.get(),
            to:       0.0,
            duration: 0.08,
            easing:   Easing::EaseIn,
        };

        if let Some(handle) = cx.start_animation(anim) {
            self.focus_anim.set(Some(handle));
        } else {
            self.focus_t.set(0.0);
            self.focus_anim.set(None);
        }
    }

    /// Retires local divider hover without changing ratio or resize preferences.
    fn on_hover_leave(&mut self, _cx: &mut EventContext) {
        self.clear_handle_hover();
    }

    /// Discards an active preview on capture cancellation and requests layout if needed.
    fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, _pointer: PointerId, _reason: CancellationReason) {
        if self.cancel_resize() {
            cx.invalidate_layout();
        }
    }

    /// Resets sampled focus presentation and its transition handle on mounting.
    fn on_mount(&mut self) {
        self.focus_t.set(0.0);
        self.focus_anim.set(None);
    }
}
