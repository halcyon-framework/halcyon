//! Plain-text tooltip declarations, placement and externally advanced lifecycle.
//!
//! Widgets publish regions; the ordinary App/window owner advances its own
//! manager and supplies resolved paint input. Managers are independent instances,
//! not a process-wide singleton. SPEC-HAL-226/226A are Draft design provenance;
//! these APIs describe the installed behavior without adopting those drafts.

use crate::{
    core::math::{Point, RectF, Size},
    utils::id::TreeWidgetId,
};

/// Owned informational content with no callback, child widget or inferred model.
///
/// The current payload is plain text only: it carries no selection, command or
/// application behavior (the passive role named INV-226-A1).
#[derive(Debug, Clone, PartialEq)]
pub enum TooltipPayload {
    /// Owned plain text, shaped by the surface's current text engine and theme.
    Text(String),
}

// ============================================================================
// SPEC-HAL-226A: Tooltip trigger registration
// ============================================================================

/// Caller-supplied data for one rectangular tooltip region published during paint.
///
/// A widget may declare several distinct regions; sharing an owner does not merge
/// them. These raw fields do not validate geometry, prove visibility or grant
/// window/lifetime authority. Registration preserves declaration order.
#[derive(Debug, Clone)]
pub struct TooltipTrigger {
    /// Actual ordinary-tree identity of the widget publishing this region.
    pub widget_id: TreeWidgetId,

    /// Region stored in the supplied coordinate space without conversion/clamping.
    pub trigger_rect: RectF,

    /// Owned content for this region, independent of other regions on the widget.
    pub content: TooltipPayload,

    /// Preferred side passed to the existing placement calculation.
    pub placement: TooltipPlacement,
}

// ============================================================================
// SPEC-HAL-226A: Tooltip timing configuration
// ============================================================================

/// Copied timing inputs in milliseconds for an externally advanced manager.
///
/// [`Default`] supplies 500/0/100 ms for show/hide/reshow. Framework construction
/// instead copies the current theme fields; this value does not subscribe to
/// subsequent theme changes or create a timer.
#[derive(Debug, Clone, Copy)]
pub struct TooltipTiming {
    /// Show-wait threshold in milliseconds; the default is 500.
    pub show_delay_ms: u32,

    /// Leave-wait threshold in milliseconds; zero (the default) dismisses directly.
    /// A nonzero wait is already non-visible under [`TooltipManager::is_visible`].
    pub hide_delay_ms: u32,

    /// Window compared with the retained dismissal marker for a prefilled show
    /// wait, in milliseconds; default 100. Immediate dismissal can reset that
    /// marker to zero, so this does not guarantee quick reshow after every close.
    pub reshow_window_ms: u32,
}

/// Fixed standalone defaults; ordinary App construction may copy theme timing.
impl Default for TooltipTiming {
    fn default() -> Self {
        Self {
            show_delay_ms:    500,
            hide_delay_ms:    0,
            reshow_window_ms: 100,
        }
    }
}

// ============================================================================
// SPEC-HAL-226A: Tooltip placement
// ============================================================================

/// Preferred side of a tooltip relative to its trigger rectangle.
///
/// Explicit sides try the opposite side on the same axis before falling back to
/// the original preference. [`Self::Auto`] considers all four sides. The existing
/// helper clamps a fallback anchor, not an arbitrarily oversized rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TooltipPlacement {
    /// Try above, then below, retaining above as the fallback preference.
    Above,

    /// Try below, then above, retaining below as the fallback preference.
    Below,

    /// Try left, then right, retaining left as the fallback preference.
    Left,

    /// Try right, then left, retaining right as the fallback preference.
    Right,

    /// Try below, above, right and left; fall back to below if none wholly fits.
    Auto,
}

/// Compute the tooltip's top-left anchor in the supplied common coordinate space.
///
/// Candidates use `gap` on the chosen side and center the tooltip on the trigger's
/// other axis. Below/Above and Right/Left preferences try their preferred side
/// first, then its opposite; Auto tries below, above, right and left. The first
/// wholly fitting candidate wins.
///
/// If none fits, the original explicit preference (below for Auto) supplies the
/// anchor to clamp against `viewport`. An oversized tooltip can still extend
/// beyond the viewport. Inputs are used as supplied, without geometry validation,
/// finite-value normalization or pixel snapping.
pub fn compute_tooltip_anchor(trigger_rect: RectF, tooltip_size: Size, viewport: RectF, gap: f32, preferred: TooltipPlacement) -> Point {
    let order: &[TooltipPlacement] = match preferred {
        TooltipPlacement::Below => &[TooltipPlacement::Below, TooltipPlacement::Above],
        TooltipPlacement::Above => &[TooltipPlacement::Above, TooltipPlacement::Below],
        TooltipPlacement::Right => &[TooltipPlacement::Right, TooltipPlacement::Left],
        TooltipPlacement::Left => &[TooltipPlacement::Left, TooltipPlacement::Right],
        TooltipPlacement::Auto => &[
            TooltipPlacement::Below,
            TooltipPlacement::Above,
            TooltipPlacement::Right,
            TooltipPlacement::Left,
        ],
    };

    for placement in order {
        let (x, y) = tooltip_anchor_for_placement(*placement, trigger_rect, tooltip_size, gap);

        if tooltip_fits_viewport(x, y, tooltip_size, viewport) {
            return Point::new(x, y);
        }
    }

    let fallback = match preferred {
        TooltipPlacement::Auto => TooltipPlacement::Below,
        placement => placement,
    };
    let (x, y) = tooltip_anchor_for_placement(fallback, trigger_rect, tooltip_size, gap);

    // Clamp only the fallback anchor; oversized content can still exceed bounds.
    Point::new(
        x.clamp(viewport.x, (viewport.x + viewport.width - tooltip_size.width).max(viewport.x)),
        y.clamp(viewport.y, (viewport.y + viewport.height - tooltip_size.height).max(viewport.y)),
    )
}

fn tooltip_anchor_for_placement(placement: TooltipPlacement, trigger_rect: RectF, tooltip_size: Size, gap: f32) -> (f32, f32) {
    match placement {
        TooltipPlacement::Below => (trigger_rect.x + (trigger_rect.width - tooltip_size.width) * 0.5, trigger_rect.y + trigger_rect.height + gap),
        TooltipPlacement::Above => (trigger_rect.x + (trigger_rect.width - tooltip_size.width) * 0.5, trigger_rect.y - tooltip_size.height - gap),
        TooltipPlacement::Right => (trigger_rect.x + trigger_rect.width + gap, trigger_rect.y + (trigger_rect.height - tooltip_size.height) * 0.5),
        TooltipPlacement::Left => (trigger_rect.x - tooltip_size.width - gap, trigger_rect.y + (trigger_rect.height - tooltip_size.height) * 0.5),
        TooltipPlacement::Auto => unreachable!(),
    }
}

fn tooltip_fits_viewport(x: f32, y: f32, tooltip_size: Size, viewport: RectF) -> bool {
    x >= viewport.x && y >= viewport.y && x + tooltip_size.width <= viewport.x + viewport.width && y + tooltip_size.height <= viewport.y + viewport.height
}

pub(crate) fn passive_hint_rect(trigger: RectF, size: Size, workspace: RectF, protected: &[RectF]) -> Option<RectF> {
    let finite = |rect: RectF| {
        [rect.x, rect.y, rect.width, rect.height, rect.right(), rect.bottom()]
            .into_iter()
            .all(f32::is_finite)
            && rect.width > 0.0
            && rect.height > 0.0
    };

    // Validate every supplied rectangle and the tooltip size before placement.
    if !finite(trigger)
        || !finite(workspace)
        || !protected.iter().all(|rect| finite(*rect))
        || !size.width.is_finite()
        || !size.height.is_finite()
        || size.width <= 0.0
        || size.height <= 0.0
    {
        return None;
    }

    let safe = workspace.expand(-12.0);

    // Require the whole tooltip to fit the workspace's existing inset.
    if size.width > safe.width || size.height > safe.height {
        return None;
    }

    let overlaps = |a: RectF, b: RectF| a.intersection(&b).is_some_and(|r| r.width > 0.0 && r.height > 0.0);

    // Preserve side priority and clamp only along the perpendicular axis.
    for side in [
        TooltipPlacement::Below,
        TooltipPlacement::Above,
        TooltipPlacement::Right,
        TooltipPlacement::Left,
    ] {
        let (mut x, mut y) = tooltip_anchor_for_placement(side, trigger, size, 8.0);
        match side {
            TooltipPlacement::Above | TooltipPlacement::Below => x = x.clamp(safe.x, (safe.right() - size.width).max(safe.x)),
            _ => y = y.clamp(safe.y, (safe.bottom() - size.height).max(safe.y)),
        }

        let rect = RectF::new(x, y, size.width, size.height);

        // Placement must also leave the trigger and protected regions clear.
        if tooltip_fits_viewport(x, y, size, safe) && !overlaps(rect, trigger) && !protected.iter().any(|area| overlaps(rect, *area)) {
            return Some(rect);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_above_never_falls_through_to_right() {
        let anchor =
            compute_tooltip_anchor(RectF::new(50.0, 16.0, 20.0, 12.0), Size::new(40.0, 16.0), RectF::new(0.0, 5.0, 200.0, 30.0), 3.0, TooltipPlacement::Above);

        assert_eq!(anchor, Point::new(40.0, 5.0));
    }

    #[test]
    fn explicit_right_never_falls_through_to_below() {
        let anchor =
            compute_tooltip_anchor(RectF::new(65.0, 40.0, 20.0, 20.0), Size::new(40.0, 20.0), RectF::new(50.0, 0.0, 70.0, 200.0), 4.0, TooltipPlacement::Right);

        assert_eq!(anchor, Point::new(80.0, 40.0));
    }

    #[test]
    fn auto_can_use_right_when_vertical_does_not_fit() {
        let anchor =
            compute_tooltip_anchor(RectF::new(50.0, 16.0, 20.0, 12.0), Size::new(40.0, 16.0), RectF::new(0.0, 5.0, 200.0, 30.0), 3.0, TooltipPlacement::Auto);

        assert_eq!(anchor, Point::new(73.0, 14.0));
    }
}

// ============================================================================
// SPEC-HAL-226A: Tooltip lifecycle manager
// ============================================================================

/// One active widget/region identity, independent of the current paint registry.
struct TooltipHoverTarget {
    /// Ordinary tree owner used together with the exact region for identity.
    widget_id: TreeWidgetId,

    /// Exact region whose equality preserves the current lifecycle.
    trigger_rect: RectF,

    /// Content replaced in place when the same owner/region remains hovered.
    content: TooltipPayload,

    /// Current preference, also replaceable without restarting the same target.
    placement: TooltipPlacement,
}

/// The manager's single lifecycle state; only Visible exposes content for paint.
enum TooltipState {
    /// No tooltip activity.
    Idle,

    /// Pointer entered trigger region, waiting for show delay.
    WaitingToShow { elapsed_ms: f32 },

    /// Tooltip is visible.
    Visible,

    /// Leave delay is running, but content is no longer considered visible.
    WaitingToHide { elapsed_ms: f32 },
}

/// Externally advanced tooltip lifecycle with at most one hover target per instance.
///
/// Primary App loops and each retained native window own separate instances. The
/// manager stores no native handle and creates no timer/task or reactive theme
/// subscription. The ordinary owner supplies time, published regions, interaction
/// suppression and the final anchor.
///
/// Existing lifecycle limitations are explicit: a nonzero hide wait is not Visible,
/// and immediate dismissal can reset the retained dismissal marker to zero. Only
/// delayed expiration records the supplied frame timestamp, so not every dismissal
/// establishes a quick-reshow interval.
pub struct TooltipManager {
    /// Current widget/region and its owned content/preference, even while waiting.
    hover_target: Option<TooltipHoverTarget>,

    /// Single lifecycle state with a caller-advanced elapsed accumulator.
    state: TooltipState,

    /// Timing copied at construction; not synchronized with later theme changes.
    timing: TooltipTiming,

    /// Retained reshow marker: delayed expiry writes time; immediate close may zero it.
    last_dismiss_ms: u64,

    /// Last anchor stored by the caller, retained independently of visibility.
    anchor: Point,

    /// Published paint declarations in their stored order, separate from the target.
    triggers: Vec<TooltipTrigger>,
}

impl TooltipManager {
    /// Create an Idle manager with copied timing, no target and an empty registry.
    /// The anchor and retained dismissal marker start at zero; no work is scheduled.
    pub fn new(timing: TooltipTiming) -> Self {
        Self {
            hover_target: None,
            state: TooltipState::Idle,
            timing,
            last_dismiss_ms: 0,
            anchor: Point::zero(),
            triggers: Vec::new(),
        }
    }

    /// Offer a hovered widget/region at the supplied frame timestamp in milliseconds.
    ///
    /// Matching both `widget_id` and `trigger_rect` preserves lifecycle while
    /// replacing content/preference. A changed owner or region replaces the target
    /// and starts the existing normal or reshow-prefilled show wait. Neither path
    /// paints or computes/stores an anchor; a new wait becomes Visible through `tick`.
    pub fn hover_enter(&mut self, widget_id: TreeWidgetId, trigger_rect: RectF, content: TooltipPayload, placement: TooltipPlacement, frame_time_ms: u64) {
        // Keep the lifecycle only when the same widget-owned trigger remains
        // active. Composite display widgets may register several item regions.
        if let Some(ref mut target) = self.hover_target {
            if target.widget_id == widget_id && target.trigger_rect == trigger_rect {
                target.content = content;
                target.placement = placement;
                return;
            }
        }

        self.hover_target = Some(TooltipHoverTarget {
            widget_id,
            trigger_rect,
            content,
            placement,
        });

        // The existing marker comparison prefills the wait; tick still makes it Visible.
        if frame_time_ms.saturating_sub(self.last_dismiss_ms) <= self.timing.reshow_window_ms as u64 {
            self.state = TooltipState::WaitingToShow {
                elapsed_ms: self.timing.show_delay_ms as f32,
            };
        } else {
            self.state = TooltipState::WaitingToShow { elapsed_ms: 0.0 };
        }
    }

    /// Apply the leave transition: zero hide delay dismisses, nonzero delay waits.
    /// WaitingToHide is already non-visible to `is_visible`/`content`; the interval
    /// is not a promise to retain the painted tooltip until expiration.
    pub fn hover_leave(&mut self) {
        if self.timing.hide_delay_ms == 0 {
            self.dismiss();
        } else {
            self.state = TooltipState::WaitingToHide { elapsed_ms: 0.0 };
        }
    }

    /// Immediately retire the target when the framework reports a pointer down.
    /// This control operation installs no input handler on the informational surface.
    pub fn pointer_down(&mut self) {
        self.dismiss();
    }

    /// Immediately retire the target when the framework reports Escape suppression.
    /// Calling this method does not install a global key policy or surface handler.
    pub fn escape_pressed(&mut self) {
        self.dismiss();
    }

    /// Immediately retire the target while another interaction owns attention.
    /// The caller retains interaction policy; anchor and published registry remain.
    pub fn suppress_interaction(&mut self) {
        self.dismiss();
    }

    /// Advance an existing wait by the supplied `dt` seconds, converted to milliseconds.
    ///
    /// Return true on waiting-to-visible or delayed-expiration transitions; false
    /// otherwise. This does not report changes already made by another method.
    /// Only delayed expiration stores `frame_time_ms` as the dismissal marker.
    /// Raw time inputs and comparisons are retained without validation/clamping.
    pub fn tick(&mut self, dt: f32, frame_time_ms: u64) -> bool {
        match &mut self.state {
            TooltipState::Idle => false,

            TooltipState::WaitingToShow { elapsed_ms } => {
                *elapsed_ms += dt * 1000.0;

                if *elapsed_ms >= self.timing.show_delay_ms as f32 {
                    self.state = TooltipState::Visible;
                    true
                } else {
                    false
                }
            }

            TooltipState::Visible => false,

            TooltipState::WaitingToHide { elapsed_ms } => {
                *elapsed_ms += dt * 1000.0;

                if *elapsed_ms >= self.timing.hide_delay_ms as f32 {
                    self.last_dismiss_ms = frame_time_ms;
                    self.hover_target = None;
                    self.state = TooltipState::Idle;
                    true
                } else {
                    false
                }
            }
        }
    }

    /// Return true only in the exact Visible state, independently of anchor geometry.
    pub fn is_visible(&self) -> bool {
        matches!(self.state, TooltipState::Visible)
    }

    /// Whether a waiting state needs advancement by the ordinary caller.
    /// This predicate requests no frame, polling loop or forced render itself.
    pub fn needs_tick(&self) -> bool {
        matches!(self.state, TooltipState::WaitingToShow { .. } | TooltipState::WaitingToHide { .. })
    }

    /// Borrow the stored target's content only while the state is Visible.
    pub fn content(&self) -> Option<&TooltipPayload> {
        if self.is_visible() { self.hover_target.as_ref().map(|t| &t.content) } else { None }
    }

    /// Copy the stored target rectangle, whether visible, waiting or otherwise hidden.
    pub fn trigger_rect(&self) -> Option<RectF> {
        self.hover_target.as_ref().map(|t| t.trigger_rect)
    }

    /// Clone the stored target for framework matching, without changing its lifecycle.
    pub(crate) fn hover_target_snapshot(&self) -> Option<TooltipTrigger> {
        self.hover_target.as_ref().map(|target| TooltipTrigger {
            widget_id:    target.widget_id,
            trigger_rect: target.trigger_rect,
            content:      target.content.clone(),
            placement:    target.placement,
        })
    }

    /// Return the stored target's preference regardless of visibility, or Auto if absent.
    pub fn placement(&self) -> TooltipPlacement {
        self.hover_target.as_ref().map(|t| t.placement).unwrap_or(TooltipPlacement::Auto)
    }

    /// Return the last caller-stored anchor regardless of visibility or target presence.
    pub fn anchor(&self) -> Point {
        self.anchor
    }

    /// Store the caller's resolved anchor without changing target, lifecycle or scheduling.
    pub fn set_anchor(&mut self, anchor: Point) {
        self.anchor = anchor;
    }

    /// Mutably borrow the stored paint registry, preserving caller-selected order.
    /// Registry access does not validate lifetime, update hover state or schedule paint.
    pub fn triggers_mut(&mut self) -> &mut Vec<TooltipTrigger> {
        &mut self.triggers
    }

    /// Clear only the published registry, normally at the start of paint publication.
    /// This does not by itself clear the current hover target or lifecycle state.
    pub fn clear_triggers(&mut self) {
        self.triggers.clear();
    }

    /// Borrow the first stored declaration whose rectangle contains the supplied point.
    /// Stored order decides the match; this is not an independent global hit authority.
    pub fn find_trigger_at(&self, x: f32, y: f32) -> Option<&TooltipTrigger> {
        self.triggers.iter().find(|t| t.trigger_rect.contains_point(x, y))
    }

    /// Apply existing enter/leave transitions from a point and the published registry.
    ///
    /// The first containing declaration is offered to `hover_enter` with
    /// `frame_time_ms`. If no declaration matches and a target exists, call
    /// `hover_leave`; without a target, no transition is performed. This does not
    /// paint, validate node lifetime or replace the framework's ordinary input owners.
    pub fn update_from_pointer(&mut self, pointer_x: f32, pointer_y: f32, frame_time_ms: u64) {
        if let Some(trigger) = self.triggers.iter().find(|t| t.trigger_rect.contains_point(pointer_x, pointer_y)) {
            self.hover_enter(trigger.widget_id, trigger.trigger_rect, trigger.content.clone(), trigger.placement, frame_time_ms);
        } else if self.hover_target.is_some() {
            self.hover_leave();
        }
    }

    fn dismiss(&mut self) {
        // Immediate retirement zeros these states' marker; a later tick does not
        // reconstruct the instantaneous dismissal time. Delayed expiry writes its own.
        if matches!(self.state, TooltipState::Visible | TooltipState::WaitingToShow { .. }) {
            self.last_dismiss_ms = 0;
        }

        self.hover_target = None;
        self.state = TooltipState::Idle;
    }
}
