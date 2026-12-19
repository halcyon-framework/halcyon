// SPEC-HAL-267: SplitPane Container and Resize Invariants

use std::cell::Cell;

#[derive(Debug, Clone, Copy, PartialEq)]
struct DividerPaint {
    rect:    RectF,
    color:   crate::core::paint::Color,
    focus:   f32,
    visible: bool,
}
#[derive(Debug, Clone, Copy, PartialEq)]
struct SharedDividerPaint {
    allocation: RectF,
    scale:      f32,
    paint:      Option<DividerPaint>,
    footprint:  Option<RectF>,
    geometry:   Option<RectF>,
}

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

/// Layout gap between panels.
const HANDLE_THICKNESS: f32 = 3.0;

/// Visual thickness of the painted handle bar, centered within the gutter.
const HANDLE_VISUAL_THICKNESS: f32 = 1.0;

/// Interactive hit band for drag initiation, centered on the layout handle.
/// Wider than the visible separator so users do not need pixel-perfect aim.
const HANDLE_HIT_THICKNESS: f32 = 9.0;

/// Keyboard step size in logical pixels.
const KB_STEP: f32 = 8.0;

/// When the SplitPane paints its divider.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SplitPaneDividerVisibility {
    #[default]
    OnInteraction,
    Always,
}

/// Construction-time presentation policy for one SplitPane.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SplitPaneInteractionPolicy {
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
    horizontal: f32,
    vertical:   f32,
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

/// Physical side of the second installed pane, relative to the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitPaneSide {
    Left,
    Bottom,
    Right,
}

/// Placement of a retained SplitPane's second child.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitPanePlacement {
    pub side:      SplitPaneSide,
    pub collapsed: bool,
}

/// A mounted placement request that could not be admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitPanePlacementError {
    Access(WidgetAccessError),
    InvalidChildren,
}

impl std::fmt::Display for SplitPanePlacementError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Access(error) => error.fmt(f),
            Self::InvalidChildren => f.write_str("SplitPane requires two distinct installed direct children"),
        }
    }
}

impl std::error::Error for SplitPanePlacementError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Access(error) => Some(error),
            Self::InvalidChildren => None,
        }
    }
}

/// A two-panel resizable container with a draggable handle.
///
/// Horizontal = side-by-side panels, Vertical = stacked panels.
/// The handle is an internal interactive affordance — not a child widget.
pub struct SplitPane {
    id:                   WidgetInternalId,
    /// First installed child, the primary area.
    pub leading:          NodeId,
    /// Second installed child, the auxiliary pane.
    pub trailing:         NodeId,
    placement:            SplitPanePlacement,
    interaction_policy:   SplitPaneInteractionPolicy,
    compact_gutter:       bool,
    /// Settled expanded preferences on X and Y for the first installed child.
    horizontal_ratio:     f32,
    vertical_ratio:       f32,
    /// Ratio to restore on double-click reset
    initial_ratio:        f32,
    /// Min size for leading panel (logical px along split axis)
    leading_min:          f32,
    /// Min size for trailing panel (logical px along split axis)
    trailing_min:         f32,
    /// Drag state: Some during active drag, None otherwise
    drag_state:           Option<DragState>,
    /// Whether the handle currently has keyboard focus
    focused:              bool,
    /// Whether the pointer is currently hovering the handle hit zone
    handle_hovered:       bool,
    /// Cached layout bounds (set during layout, read during paint/event)
    layout_bounds:        Size,
    /// Advisory live-ratio callback, configured with [`Self::on_ratio_changed()`].
    ///
    /// Values may describe a preview or cancellation of an active resize,
    /// resolved against current minima. This is not a commit notification or
    /// preference cache; observe [`Self::preferred_ratios()`] for settled values.
    pub on_ratio_changed: Option<Box<dyn FnMut(f32)>>,
    focus_t:              Cell<f32>,
    focus_anim:           Cell<Option<TransitionHandle>>,
    shared_divider:       Cell<Option<SharedDividerPaint>>,
    shared_separators:    Cell<crate::core::widget_tree::shared_surfaces::Rects>,
}

struct DragState {
    /// Split ratio at drag start, used only for pointer delta conversion.
    start_ratio: f32,
    /// Pointer position along split axis at drag start
    start_pos:   f32,
    /// Available space at drag start (for delta→ratio conversion)
    available:   f32,
    /// The latest qualified adjustment, independent of subsequent layout clamps.
    proposal:    Option<f32>,
}

impl SplitPane {
    pub fn horizontal(leading: NodeId, trailing: NodeId) -> Self {
        Self::new(leading, trailing, SplitPaneSide::Right)
    }

    pub fn vertical(leading: NodeId, trailing: NodeId) -> Self {
        Self::new(leading, trailing, SplitPaneSide::Bottom)
    }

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

    pub(crate) fn settle_placement(&mut self, placement: SplitPanePlacement) {
        self.cancel_resize();
        self.clear_handle_hover();
        self.placement = placement;
    }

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

    pub(crate) fn uses_compact_gutter(&self) -> bool {
        self.compact_gutter
    }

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

    pub fn leading_min(mut self, min: f32) -> Self {
        self.leading_min = min;
        self
    }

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

    fn orientation(&self) -> Axis {
        match self.placement.side {
            SplitPaneSide::Left | SplitPaneSide::Right => Axis::Horizontal,
            SplitPaneSide::Bottom => Axis::Vertical,
        }
    }

    fn auxiliary_first(&self) -> bool {
        self.placement.side == SplitPaneSide::Left
    }

    fn settled_ratio(&self) -> f32 {
        match self.orientation() {
            Axis::Horizontal => self.horizontal_ratio,
            Axis::Vertical => self.vertical_ratio,
        }
    }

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

    fn gutter_thickness(&self) -> f32 {
        if self.compact_gutter { 0.0 } else { HANDLE_THICKNESS }
    }

    /// Available space for panels (total minus gutter thickness).
    fn available(&self) -> f32 {
        (self.axis_total() - self.gutter_thickness()).max(0.0)
    }

    fn normalized_min_size(min: f32) -> f32 {
        if min.is_finite() { min.max(0.0) } else { 0.0 }
    }

    fn leading_size_bounds_for_available(&self, available: f32) -> (f32, f32) {
        if !available.is_finite() || available <= 0.0 {
            return (0.0, 0.0);
        }

        let leading_min = Self::normalized_min_size(self.leading_min);
        let trailing_min = Self::normalized_min_size(self.trailing_min);
        let combined_min = f64::from(leading_min) + f64::from(trailing_min);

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

    pub(crate) fn shared_axis(&self) -> Axis {
        self.orientation()
    }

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
    pub(crate) fn shared_divider_footprint(&self) -> Option<RectF> {
        self.shared_divider.get().and_then(|p| p.footprint)
    }
    pub(crate) fn shared_divider_geometry(&self) -> Option<RectF> {
        self.shared_divider.get().and_then(|p| p.geometry)
    }
    pub(crate) fn shared_boundary_runs(&self) -> crate::core::widget_tree::shared_surfaces::Rects {
        let mut runs = self.shared_separators.get();
        if let Some(r) = self.shared_divider_footprint() {
            runs.add(r)
        }
        runs
    }
    pub(crate) fn set_shared_separator_runs(&self, runs: crate::core::widget_tree::shared_surfaces::Rects) {
        self.shared_separators.set(runs)
    }
    pub(crate) fn clear_shared_divider(&self) -> bool {
        self.shared_separators.set(Default::default());
        self.shared_divider.take().is_some()
    }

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

    fn paint_divider(&self, cx: &mut PaintContext, rect: RectF) {
        let paint = if let Some(prepared) = self.shared_divider.get() {
            assert_eq!(prepared.allocation, rect, "shared divider must use current prepared geometry");
            assert_eq!(prepared.scale, cx.scale_factor, "shared divider must use current prepared scale");
            prepared.paint
        } else {
            // Undeclared instances retain their ordinary owner-local sampling.
            self.divider_paint(rect, cx.scale_factor, |handle| cx.get_animation(handle), cx.theme, false)
        };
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
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for SplitPane {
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
        // INV-SPLITPANE-UNBOUNDED-MAIN: SplitPane cannot perform a ratio split
        // when the main axis is unbounded (inf × ratio has no allocation
        // semantics). The prior fall-through to `constraints.min_*` produced
        // total=0, which forced leading_size to clamp to leading_min and
        // trailing_size to (0 - leading_min) < 0. Those values were then
        // passed verbatim into cx.layout_child(), silently corrupting
        // descendant state every measurement pass.
        //
        // Correct behavior under unbounded main axis: propagate the unbounded
        // main-axis constraint to children unchanged (cross axis stays as
        // received), and report preferred main = leading_min + HANDLE_GUTTER
        // + trailing_min. The parent will re-layout with bounded constraints
        // in the next pass and the ratio split runs correctly there.
        //
        // Matches Flex's INV-FLEX-MEASURE-UNBOUNDED pattern: children always
        // receive a real constraint, never arithmetic-derived garbage.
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

            // Propagate unbounded main axis to both children. Cross stays as
            // received from the parent. No ratio-derived values touch the
            // child constraints; pure pass-through.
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

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if !self.compact_gutter {
            self.paint_divider(cx, rect);
        }
    }

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, _widget_id: TreeWidgetId) {
        if self.compact_gutter {
            self.paint_divider(cx, rect);
        }
    }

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

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        !self.placement.collapsed
    }

    fn debug_type_name(&self) -> &'static str {
        "SplitPane"
    }

    fn clip_bounds(&self) -> Option<RectF> {
        Some(RectF::new(0.0, 0.0, self.layout_bounds.width, self.layout_bounds.height))
    }

    /// SPEC-PM-005 §7 / SPEC-HAL-267: returns `false`.
    ///
    /// SplitPane partitions whatever main-axis space its parent supplies
    /// and has no intrinsic main-axis size. Per SPEC-HAL-267, SplitPane's
    /// unbounded-main path returns `leading_min + HANDLE_THICKNESS +
    /// trailing_min` as its preferred main extent — a proper MIN-viable
    /// measurement.
    ///
    /// Returning `true` here would trigger the SPEC-PM-005 §7 exception
    /// in `Flex::layout_no_wrap` (flex.rs:213-235), which forces a
    /// bounded pass-1 measurement. SplitPane's bounded path returns
    /// `Size(total, cross)`, claiming the entire parent allocation as
    /// its preferred main. When SplitPane is a flex child of a Flex with
    /// any non-flex siblings, the sum `splitpane_base + non_flex_bases`
    /// exceeds `main_max_space`, driving Flex into the overflow path
    /// (flex.rs:307-319) which shrinks every child including SplitPane
    /// at default `shrink = 1.0`. Pass-2 re-layout then calls
    /// `SplitPane::layout` a second time with the shrunk tight
    /// constraint, propagating two different `cross_max` values down
    /// through any nested layout (e.g. another SplitPane) and producing
    /// alternating viewport heights at the leaves.
    ///
    /// Returning `false` makes Flex measure SplitPane unbounded.
    /// SplitPane reports MIN-viable. `total_base + non_flex_bases <
    /// main_max_space`. Flex's grow path allocates the correct leftover.
    /// Pass-2 re-layout calls SplitPane once with the correct tight
    /// allocation. Single coherent layout per parent invocation.
    fn needs_viewport_constraint(&self) -> bool {
        false
    }

    fn focusable(&self) -> bool {
        // false: prevents ancestor-walk focus when clicking panel content.
        // Focus obtained explicitly via cx.request_focus() on handle click.
        false
    }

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

    fn on_hover_leave(&mut self, _cx: &mut EventContext) {
        self.clear_handle_hover();
    }

    fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, _pointer: PointerId, _reason: CancellationReason) {
        if self.cancel_resize() {
            cx.invalidate_layout();
        }
    }

    fn on_mount(&mut self) {
        self.focus_t.set(0.0);
        self.focus_anim.set(None);
    }
}
