//! Scroll offsets and explicit shared coordinates for scroll hosts.
//!
//! [`ScrollContainer`] separates a target offset from its visual projection.
//! [`ScrollContainer::update_visual`] applies fixed per-call interpolation in
//! Update, not Paint; neither its time argument nor the stored compatibility
//! smoothing factor changes that calculation. Legacy pending drag samples are
//! separate storage and are not consumed by that update.
//!
//! Native `ScrollArea` direct-user input has its own settlement path under
//! SPEC-HAL-086 §16; this helper does not require every scroll source to retain
//! an interpolation tail. Canonical scroll state, input arbitration, layout
//! anchoring and scheduling remain with their existing host owners.
//!
//! [`HorizontalScrollLink`] and [`VerticalScrollLink`] share scalar values.
//! Hosts explicitly publish, read and, where attached for retention, restore
//! those values; the links provide no reactive subscription or frame request.

use std::{cell::Cell, rc::Rc};

use crate::core::math::Size;

/// Selects the fixed interpolation factor used by [`ScrollContainer::update_visual`].
///
/// This local mode does not acquire capture or arbitrate input. Normal and Drag
/// both interpolate; Drag also keeps [`ScrollContainer::needs_animation`] true.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollInputMode {
    /// Default mode: each visual update advances 0.25 of the remaining offset.
    #[default]
    Normal,

    /// Drag mode: each visual update advances 0.5 of the remaining offset.
    Drag,
}

/// Target and visual scroll offsets with caller-supplied content and viewport sizes.
///
/// Size setters store their inputs without revalidating offsets. Target setters
/// clamp against [`max_scroll`](Self::max_scroll), while explicit jump, resize
/// clamp and visual-update operations decide when the visual offset changes.
/// [`sync_visual_to_target`](Self::sync_visual_to_target) copies without clamping.
///
/// SPEC-HAL-086's target/visual distinction is local state, not an output receipt.
/// The owning host retains canonical scroll state, effective slack and anchoring
/// under SPEC-HAL-131A/352, as well as native input settlement and frame scheduling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollContainer {
    /// Stored content extent; direct writes do not validate or clamp offsets.
    pub content_size: Size,

    /// Stored viewport extent; direct writes do not validate or clamp offsets.
    pub viewport_size: Size,

    /// Target coordinate, revalidated only by the explicit clamping operations.
    scroll_offset_target: (f32, f32),

    /// Visual projection, separate from the target and any presentation receipt.
    scroll_offset_visual: (f32, f32),

    /// Stored compatibility setting, initially 0.25.
    ///
    /// [`update_visual`](Self::update_visual) does not read this field; changing it
    /// does not alter that method's fixed 0.25/0.5 interpolation factors.
    pub smoothing_factor: f32,

    /// Local interpolation mode; this field grants no input or capture authority.
    input_mode: ScrollInputMode,

    /// Legacy filtered X sample storage; visual updates do not consume it.
    drag_pending_x: Option<f32>,

    /// Legacy filtered Y sample storage; visual updates do not consume it.
    drag_pending_y: Option<f32>,

    /// Filter coefficient for pending samples, independent of visual interpolation.
    drag_input_alpha: f32,

    /// Legacy flag initialized and reset to false; current methods never set it true.
    has_drag_raw: bool,

    /// Additional demand bit read by needs_animation; setting it schedules nothing.
    force_animate: bool,
}

impl Default for ScrollContainer {
    /// Returns the same zero-sized, Normal-mode state as [`ScrollContainer::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// Fraction of remaining distance applied by each Normal-mode visual update.
const NORMAL_LERP: f32 = 0.25;

/// Fraction of remaining distance applied by each Drag-mode visual update.
const DRAG_LERP: f32 = 0.5;

impl ScrollContainer {
    /// Initial compatibility-field value, not the visual updater's configuration.
    const DEFAULT_SMOOTHING: f32 = 0.25;

    /// Initial coefficient for the legacy pending-sample filter.
    const DEFAULT_DRAG_INPUT_ALPHA: f32 = 0.35;

    /// Creates zero content, viewport, target and visual offsets in Normal mode.
    ///
    /// The stored smoothing setting is 0.25 and pending-sample alpha is 0.35;
    /// pending samples are absent and both legacy-raw and force-animation flags
    /// are false. Construction does not request layout, input or a frame.
    pub const fn new() -> Self {
        Self {
            content_size:         Size::zero(),
            viewport_size:        Size::zero(),
            scroll_offset_target: (0.0, 0.0),
            scroll_offset_visual: (0.0, 0.0),
            smoothing_factor:     Self::DEFAULT_SMOOTHING,
            input_mode:           ScrollInputMode::Normal,
            drag_pending_x:       None,
            drag_pending_y:       None,
            drag_input_alpha:     Self::DEFAULT_DRAG_INPUT_ALPHA,
            has_drag_raw:         false,
            force_animate:        false,
        }
    }

    /// Stores the content extent without validation or offset clamping.
    ///
    /// Use [`clamp_offsets_on_resize`](Self::clamp_offsets_on_resize) when both
    /// target and visual coordinates must immediately fit the resulting bounds.
    pub fn set_content_size(&mut self, size: Size) {
        self.content_size = size;
    }

    /// Stores the viewport extent without validation or offset clamping.
    ///
    /// Use [`clamp_offsets_on_resize`](Self::clamp_offsets_on_resize) when both
    /// target and visual coordinates must immediately fit the resulting bounds.
    pub fn set_viewport_size(&mut self, size: Size) {
        self.viewport_size = size;
    }

    /// Immediately clamps both target and visual components to current bounds.
    ///
    /// Call after size changes when resize revalidation is required before paint.
    /// This does not interpolate, change input mode or clear pending samples.
    #[inline]
    pub fn clamp_offsets_on_resize(&mut self) {
        let max = self.max_scroll();

        self.scroll_offset_target.0 = self.scroll_offset_target.0.clamp(0.0, max.0);
        self.scroll_offset_target.1 = self.scroll_offset_target.1.clamp(0.0, max.1);
        self.scroll_offset_visual.0 = self.scroll_offset_visual.0.clamp(0.0, max.0);
        self.scroll_offset_visual.1 = self.scroll_offset_visual.1.clamp(0.0, max.1);
    }

    /// Returns each axis's `(content extent - viewport extent).max(0.0)`.
    ///
    /// This calculation reads the stored sizes without modifying either offset.
    pub fn max_scroll(&self) -> (f32, f32) {
        ((self.content_size.width - self.viewport_size.width).max(0.0), (self.content_size.height - self.viewport_size.height).max(0.0))
    }

    /// Returns the stored target coordinate without revalidating it.
    pub fn target_offset(&self) -> (f32, f32) {
        self.scroll_offset_target
    }

    /// Returns the stored visual coordinate, not confirmation of rendered output.
    pub fn visual_offset(&self) -> (f32, f32) {
        self.scroll_offset_visual
    }

    /// Clamps and stores both target components, leaving the visual offset intact.
    ///
    /// [`update_visual`](Self::update_visual) can subsequently advance the visual
    /// projection; this setter itself requests no update or frame.
    pub fn set_target_offset(&mut self, offset: (f32, f32)) {
        let max = self.max_scroll();
        self.scroll_offset_target = (offset.0.clamp(0.0, max.0), offset.1.clamp(0.0, max.1));
    }

    /// Clamps both components and immediately assigns them to target and visual.
    ///
    /// Input mode, pending samples and the force-animation bit remain unchanged.
    pub fn jump_to_offset(&mut self, offset: (f32, f32)) {
        let max = self.max_scroll();
        let clamped = (offset.0.clamp(0.0, max.0), offset.1.clamp(0.0, max.1));

        self.scroll_offset_target = clamped;
        self.scroll_offset_visual = clamped;
    }

    /// SPEC-HAL-366: Settle clamped X without interrupting independent Y convergence.
    pub(crate) fn jump_to_offset_x(&mut self, x: f32) {
        let max = self.max_scroll();
        let x = x.clamp(0.0, max.0);

        self.scroll_offset_target.0 = x;
        self.scroll_offset_visual.0 = x;
    }

    /// SPEC-HAL-352: Settle clamped Y anchoring without interrupting X convergence.
    ///
    /// The host decides the anchoring transaction; this helper only assigns the
    /// vertical target and visual components.
    pub(crate) fn jump_to_offset_y(&mut self, y: f32) {
        let max = self.max_scroll();
        let y = y.clamp(0.0, max.1);

        self.scroll_offset_target.1 = y;
        self.scroll_offset_visual.1 = y;
    }

    /// Revalidates only the target against current content and viewport bounds.
    ///
    /// Unlike [`clamp_offsets_on_resize`](Self::clamp_offsets_on_resize), this
    /// leaves the visual coordinate unchanged.
    pub fn clamp_target(&mut self) {
        let max = self.max_scroll();
        self.scroll_offset_target = (self.scroll_offset_target.0.clamp(0.0, max.0), self.scroll_offset_target.1.clamp(0.0, max.1));
    }

    fn settle_visual_axis(previous: f32, next: f32, target: f32) -> f32 {
        // INV-SCROLL-FINITE-CONVERGENCE: a rounded-away step must reach its finite target.
        let stalled = previous.is_finite() && target.is_finite() && previous != target && next == previous;
        if (next - target).abs() < 0.5 || stalled { target } else { next }
    }

    /// Clamps the target and advances the visual offset by a fixed per-call factor.
    ///
    /// Normal mode uses 0.25 and Drag uses 0.5 of each remaining axis difference.
    /// After interpolation, an axis snaps to its target when the absolute
    /// difference is strictly below 0.5. A finite axis whose step rounds back to its
    /// different previous value settles to the clamped target under HAL-086 section 17.
    /// Neither `_dt` nor
    /// [`smoothing_factor`](Self::smoothing_factor) affects the calculation;
    /// pending drag samples and their alpha are not read here.
    ///
    /// Invoke at the owning Update boundary, not during Paint. SPEC-HAL-146's
    /// existing authority assertion is debug-only. Native direct-user scrolling
    /// is settled separately by its host under SPEC-HAL-086 §16; this method
    /// does not require those input paths to acquire a smoothing tail.
    pub fn update_visual(&mut self, _dt: f32) {
        // SPEC-HAL-146: Assert Update-phase authority before visual state mutation.
        crate::core::rect_authority::assert_update_mutation_authorized("ScrollContainer::update_visual: scroll_offset_visual");

        match self.input_mode {
            ScrollInputMode::Drag => {
                self.clamp_target();

                let (vx, vy) = self.scroll_offset_visual;
                let (tx, ty) = self.scroll_offset_target;

                self.scroll_offset_visual.0 = vx + (tx - vx) * DRAG_LERP;
                self.scroll_offset_visual.1 = vy + (ty - vy) * DRAG_LERP;

                self.scroll_offset_visual.0 = Self::settle_visual_axis(vx, self.scroll_offset_visual.0, tx);
                self.scroll_offset_visual.1 = Self::settle_visual_axis(vy, self.scroll_offset_visual.1, ty);
            }
            ScrollInputMode::Normal => {
                self.clamp_target();

                let (vx, vy) = self.scroll_offset_visual;
                let (tx, ty) = self.scroll_offset_target;

                self.scroll_offset_visual.0 = vx + (tx - vx) * NORMAL_LERP;
                self.scroll_offset_visual.1 = vy + (ty - vy) * NORMAL_LERP;

                self.scroll_offset_visual.0 = Self::settle_visual_axis(vx, self.scroll_offset_visual.0, tx);
                self.scroll_offset_visual.1 = Self::settle_visual_axis(vy, self.scroll_offset_visual.1, ty);
            }
        }
    }

    /// Copies target to visual immediately without clamping or changing input mode.
    ///
    /// A target left outside new bounds by raw size changes is copied as stored.
    pub fn sync_visual_to_target(&mut self) {
        self.scroll_offset_visual = self.scroll_offset_target;
    }

    /// Returns the local interpolation mode without qualifying input ownership.
    pub fn input_mode(&self) -> ScrollInputMode {
        self.input_mode
    }

    /// Reports local animation demand without scheduling a frame.
    ///
    /// The force bit or Drag mode returns true unconditionally. Otherwise, a
    /// target/visual axis difference strictly above 0.1 returns true. This is
    /// not an inertia model or a guarantee about application-wide idleness.
    pub fn needs_animation(&self) -> bool {
        if self.force_animate {
            return true;
        }

        match self.input_mode {
            ScrollInputMode::Drag => true,
            ScrollInputMode::Normal => {
                let (tx, ty) = self.scroll_offset_target;
                let (vx, vy) = self.scroll_offset_visual;
                (tx - vx).abs() > 0.1 || (ty - vy).abs() > 0.1
            }
        }
    }

    /// Stores an extra demand bit for [`needs_animation`](Self::needs_animation).
    ///
    /// SPEC-HAL-268's host owns proximity-scroll activation. This setter neither
    /// starts that interaction nor schedules a frame or changes offsets.
    pub fn set_force_animate(&mut self, force: bool) {
        self.force_animate = force;
    }

    /// Enters Drag mode and copies the stored target to visual without clamping.
    ///
    /// This acquires no capture and leaves pending samples and the force bit intact.
    /// Later [`update_visual`](Self::update_visual) calls use the 0.5 factor.
    pub fn begin_drag(&mut self) {
        self.input_mode = ScrollInputMode::Drag;
        self.scroll_offset_visual = self.scroll_offset_target;
    }

    /// Returns to Normal mode and clears pending samples and the legacy raw flag.
    ///
    /// Neither offset is settled or clamped; the force-animation bit is retained.
    pub fn end_drag(&mut self) {
        self.input_mode = ScrollInputMode::Normal;
        self.drag_pending_x = None;
        self.drag_pending_y = None;
        self.has_drag_raw = false;
    }

    /// Stores the legacy filtered X sample without changing either offset.
    fn set_pending_drag_x(&mut self, scroll_x: f32) {
        self.drag_pending_x = Some(scroll_x);
    }

    /// Stores the legacy filtered Y sample without changing either offset.
    fn set_pending_drag_y(&mut self, scroll_y: f32) {
        self.drag_pending_y = Some(scroll_y);
    }

    /// Filters an X sample into legacy pending storage, only while in Drag mode.
    ///
    /// Computes `base + (raw_scroll - base) * drag_input_alpha`, where `base`
    /// is the previous pending X or current target X when no sample is pending.
    /// This neither clamps nor changes target/visual offsets, and
    /// [`update_visual`](Self::update_visual) does not consume the stored sample.
    /// Normal mode leaves the pending value unchanged.
    pub fn push_drag_sample_x(&mut self, raw_scroll: f32) {
        if self.input_mode != ScrollInputMode::Drag {
            return;
        }

        let base = self.drag_pending_x.unwrap_or(self.scroll_offset_target.0);
        let filtered = base + (raw_scroll - base) * self.drag_input_alpha;
        self.set_pending_drag_x(filtered);
    }

    /// Filters a Y sample into legacy pending storage, only while in Drag mode.
    ///
    /// Uses the previous pending Y, or target Y if absent, in the same formula
    /// as [`push_drag_sample_x`](Self::push_drag_sample_x). This does not clamp
    /// or change either offset; visual updates do not consume the sample.
    /// Normal mode leaves the pending value unchanged.
    pub fn push_drag_sample_y(&mut self, raw_scroll: f32) {
        if self.input_mode != ScrollInputMode::Drag {
            return;
        }

        let base = self.drag_pending_y.unwrap_or(self.scroll_offset_target.1);
        let filtered = base + (raw_scroll - base) * self.drag_input_alpha;
        self.set_pending_drag_y(filtered);
    }

    /// Clamps and stores the legacy pending-sample filter coefficient in 0..=1.
    ///
    /// Zero retains the filter base and one accepts the raw sample. This setting
    /// does not configure [`update_visual`](Self::update_visual) or apply pending
    /// values to either offset.
    #[allow(dead_code)]
    pub fn set_drag_input_alpha(&mut self, alpha: f32) {
        self.drag_input_alpha = alpha.clamp(0.0, 1.0);
    }

    /// Returns the stored coefficient used only by the pending-sample filter.
    #[allow(dead_code)]
    pub fn drag_input_alpha(&self) -> f32 {
        self.drag_input_alpha
    }

    /// Clamps an absolute Y target while in Drag mode; Normal mode does nothing.
    ///
    /// The visual coordinate is unchanged until an explicit visual update or
    /// settlement. This does not filter a sample, set the legacy raw flag or
    /// schedule a frame.
    pub fn push_drag_raw_y(&mut self, raw: f32) {
        if self.input_mode != ScrollInputMode::Drag {
            return;
        }

        self.set_target_offset_y(raw);
    }

    /// Clamps an absolute X target while in Drag mode; Normal mode does nothing.
    ///
    /// Like [`push_drag_raw_y`](Self::push_drag_raw_y), this changes only its
    /// target component, leaving visual, pending samples and scheduling intact.
    pub fn push_drag_raw_x(&mut self, raw: f32) {
        if self.input_mode != ScrollInputMode::Drag {
            return;
        }

        self.set_target_offset_x(raw);
    }

    /// Adds deltas to the current target, then clamps both target components.
    ///
    /// The visual offset is unchanged. Input arbitration, native settlement and
    /// any later [`update_visual`](Self::update_visual) call belong to the host.
    pub fn scroll_by(&mut self, dx: f32, dy: f32) {
        let (x, y) = self.scroll_offset_target;
        self.set_target_offset((x + dx, y + dy));
    }

    /// Clamps and stores only target X, preserving target Y and both visual axes.
    pub fn set_target_offset_x(&mut self, x: f32) {
        let max = self.max_scroll();
        self.scroll_offset_target.0 = x.clamp(0.0, max.0);
    }

    /// Clamps and stores only target Y, preserving target X and both visual axes.
    pub fn set_target_offset_y(&mut self, y: f32) {
        let max = self.max_scroll();
        self.scroll_offset_target.1 = y.clamp(0.0, max.1);
    }

    /// Compatibility target setter; prefer [`set_target_offset`](Self::set_target_offset).
    ///
    /// Delegates to the clamped target setter and does not change visual state.
    #[deprecated(since = "0.1.3", note = "Use set_target_offset instead")]
    pub fn set_scroll_offset(&mut self, offset: (f32, f32)) {
        self.set_target_offset(offset);
    }

    /// Compatibility getter returning the target, not the visual projection.
    ///
    /// Prefer [`target_offset`](Self::target_offset) or
    /// [`visual_offset`](Self::visual_offset) to make that distinction explicit.
    #[deprecated(since = "0.1.3", note = "Use target_offset() or visual_offset() instead")]
    pub fn scroll_offset(&self) -> (f32, f32) {
        self.scroll_offset_target
    }
}

/// Shared horizontal coordinate for explicit host publication and reader alignment.
///
/// Clones share the same strong `Rc<Cell<f32>>`; `new` and `Default` create
/// independent zero-valued cells. Reading or writing the cell does not subscribe,
/// invalidate layout/paint or request a frame.
///
/// INV-HSCROLL-LINK-1/2 require a single ScrollArea publisher and reader-only
/// alignment consumers. This is a host ownership contract, not an access
/// restriction enforced by the public [`set`](Self::set) method.
/// INV-HSCROLL-LINK-3 leaves publication of the presented coordinate to that host;
/// the link itself neither computes nor verifies a presented result.
///
/// Ordinary horizontal attachments are live-only. SPEC-HAL-366's explicitly
/// retained attachments can restore X across sequential ScrollArea lifetimes;
/// attachment and restoration are host operations, not automatic link behavior.
///
/// # Value sharing
///
/// This isolated example models the host publishing its X coordinate. In a live
/// attachment, the owning ScrollArea is the sole writer. The clone reads the
/// shared scalar with [`Self::get`] even after the host link is dropped.
///
/// ```
/// use halcyon::core::scroll_container::HorizontalScrollLink;
///
/// let host = HorizontalScrollLink::new();
/// let reader = host.clone();
/// let independent = HorizontalScrollLink::default();
/// assert_eq!(reader.get(), 0.0);
///
/// host.set(24.0);
/// assert_eq!(reader.get(), 24.0);
/// host.set(48.0);
/// drop(host);
///
/// assert_eq!(reader.get(), 48.0);
/// assert_eq!(independent.get(), 0.0);
/// ```
#[derive(Debug, Clone, Default)]
pub struct HorizontalScrollLink {
    /// Shared scalar lifetime; cloning a link keeps this cell alive.
    offset: Rc<Cell<f32>>,
}

impl HorizontalScrollLink {
    /// Creates a fresh zero-valued cell, independent of other newly created links.
    ///
    /// Cloning the returned link shares that cell instead of copying its value.
    pub fn new() -> Self {
        Self {
            offset: Rc::new(Cell::new(0.0)),
        }
    }

    /// Copies the current scalar without validation, subscription or side effects.
    ///
    /// Alignment readers use this value under the host's single-publisher contract.
    #[inline]
    pub fn get(&self) -> f32 {
        self.offset.get()
    }

    /// Stores the supplied scalar without clamping, notification or writer checks.
    ///
    /// Only the owning host should publish under INV-HSCROLL-LINK-1. The public
    /// setter does not itself enforce that ownership or request any frame.
    #[inline]
    pub fn set(&self, offset: f32) {
        self.offset.set(offset);
    }
}

/// Shared retained Y coordinate for sequential ScrollArea lifetimes.
///
/// Under SPEC-HAL-131A L.6, the host publishes its presented coordinate and a
/// replacement ScrollArea restores it once after its first tight layout
/// establishes current bounds. This link performs neither attachment nor restore
/// itself and does not continuously align live widgets.
///
/// Clones share a strong `Rc<Cell<f32>>`; `new` and `Default` create independent
/// zero-valued cells. Publication and retained reads are private host operations,
/// with no reactive notification, automatic persistence or frame request.
#[derive(Debug, Clone, Default)]
pub struct VerticalScrollLink {
    /// Shared scalar lifetime; cloning a link keeps this cell alive.
    offset: Rc<Cell<f32>>,
}

impl VerticalScrollLink {
    /// Creates a fresh retained-coordinate cell at zero, like `Default`.
    ///
    /// Cloning the returned link shares its cell across sequential host lifetimes.
    pub fn new() -> Self {
        Self {
            offset: Rc::new(Cell::new(0.0)),
        }
    }

    /// Copies the retained scalar; the host supplies restore bounds and timing.
    #[inline]
    pub(crate) fn retained_offset(&self) -> f32 {
        self.offset.get()
    }

    /// Publishes a scalar with only a zero lower bound and no notification.
    ///
    /// The host owns the single-publisher contract and any upper-bound validation.
    #[inline]
    pub(crate) fn publish(&self, offset: f32) {
        self.offset.set(offset.max(0.0));
    }
}

// ============================================================================
// Test Harness (SPEC-HAL-109 Stage D)
// ============================================================================

#[cfg(any(test, feature = "test-harness"))]
impl ScrollContainer {
    /// Set visual offset directly for testing Stage D paint invariants.
    /// Allows testing visual vs target separation without animation.
    pub fn set_visual_offset_for_test(&mut self, offset: (f32, f32)) {
        self.scroll_offset_visual = offset;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::rect_authority::UpdateAuthorityGuard;

    #[test]
    fn test_new() {
        let sc = ScrollContainer::new();
        assert_eq!(sc.content_size, Size::zero());
        assert_eq!(sc.viewport_size, Size::zero());
        assert_eq!(sc.target_offset(), (0.0, 0.0));
        assert_eq!(sc.visual_offset(), (0.0, 0.0));
    }

    #[test]
    fn test_max_scroll() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        let max = sc.max_scroll();
        assert_eq!(max.0, 300.0); // 500 - 200
        assert_eq!(max.1, 700.0); // 1000 - 300
    }

    #[test]
    fn test_max_scroll_no_overflow() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(100.0, 100.0));
        sc.set_viewport_size(Size::new(200.0, 200.0));

        let max = sc.max_scroll();
        assert_eq!(max.0, 0.0); // Content smaller than viewport
        assert_eq!(max.1, 0.0);
    }

    #[test]
    fn test_set_target_offset_clamps() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        // Within bounds
        sc.set_target_offset((100.0, 200.0));
        assert_eq!(sc.target_offset(), (100.0, 200.0));

        // Clamp to max
        sc.set_target_offset((1000.0, 2000.0));
        assert_eq!(sc.target_offset(), (300.0, 700.0)); // Clamped to max

        // Clamp to min (0)
        sc.set_target_offset((-100.0, -200.0));
        assert_eq!(sc.target_offset(), (0.0, 0.0));
    }

    #[test]
    fn test_jump_to_offset() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        sc.jump_to_offset((100.0, 200.0));
        assert_eq!(sc.target_offset(), (100.0, 200.0));
        assert_eq!(sc.visual_offset(), (100.0, 200.0)); // Both set
    }

    #[test]
    fn test_update_visual_smoothing() {
        let _guard = UpdateAuthorityGuard::enter();
        // SPEC-HAL-086 Stage 12: Normal mode uses NORMAL_LERP = 0.25
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        // Set target but not visual
        sc.set_target_offset((100.0, 200.0));
        assert_eq!(sc.target_offset(), (100.0, 200.0));
        assert_eq!(sc.visual_offset(), (0.0, 0.0)); // Still at origin

        // Update visual (NORMAL_LERP = 0.25 toward target)
        sc.update_visual(1.0);
        // 0 + (100 - 0) * 0.25 = 25
        assert_eq!(sc.visual_offset(), (25.0, 50.0));

        // Update again
        sc.update_visual(1.0);
        // 25 + (100 - 25) * 0.25 = 25 + 18.75 = 43.75
        assert_eq!(sc.visual_offset(), (43.75, 87.5));
    }

    #[test]
    fn test_finite_large_offsets_converge_independently_and_preserve_demand() {
        let _guard = UpdateAuthorityGuard::enter();
        let low = 65_999_304.0;
        let high = 65_999_368.0;
        for mode in [ScrollInputMode::Normal, ScrollInputMode::Drag] {
            let factor = if mode == ScrollInputMode::Normal { NORMAL_LERP } else { DRAG_LERP };
            for (start, request, target) in [((low, high), (66_000_000.0, low), (high, low)), ((high, low), (low, 66_000_000.0), (low, high))] {
                let mut sc = ScrollContainer::new();
                sc.set_content_size(Size::new(66_000_000.0, 66_000_000.0));
                sc.set_viewport_size(Size::new(632.0, 632.0));
                sc.jump_to_offset(start);
                if mode == ScrollInputMode::Drag {
                    sc.begin_drag();
                }
                sc.set_target_offset(request);
                assert_eq!(sc.target_offset(), target);

                sc.update_visual(1.0 / 60.0);
                assert_eq!(sc.visual_offset(), (start.0 + (target.0 - start.0) * factor, start.1 + (target.1 - start.1) * factor));
                assert_ne!(sc.visual_offset(), target, "ordinary interpolation must remain gradual");
                for _ in 0..120 {
                    sc.update_visual(1.0 / 60.0);
                }
                assert_eq!(sc.visual_offset(), target);
                assert_eq!(sc.input_mode(), mode);
                assert_eq!(sc.needs_animation(), mode == ScrollInputMode::Drag);

                sc.set_force_animate(true);
                assert!(sc.needs_animation());
                sc.set_force_animate(false);
                assert_eq!(sc.needs_animation(), mode == ScrollInputMode::Drag);
                if mode == ScrollInputMode::Drag {
                    sc.end_drag();
                    assert!(!sc.needs_animation());
                }
            }

            let mut sc = ScrollContainer::new();
            sc.set_content_size(Size::new(66_000_000.0, 66_000_000.0));
            sc.set_viewport_size(Size::new(632.0, 632.0));
            sc.jump_to_offset((low, 0.0));
            if mode == ScrollInputMode::Drag {
                sc.begin_drag();
            }
            sc.set_target_offset((low + 4.0, 1_000.0));
            sc.update_visual(1.0 / 60.0);
            assert_eq!(sc.visual_offset(), (low + 4.0, 1_000.0 * factor), "settling X must not jump Y");
        }
    }

    #[test]
    fn test_clamp_target() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        // Set target to max
        sc.set_target_offset((300.0, 700.0));

        // Shrink content, making max_scroll smaller
        sc.set_content_size(Size::new(300.0, 500.0));
        // max is now (100, 200)

        // Clamp should reduce target to new max
        sc.clamp_target();
        assert_eq!(sc.target_offset(), (100.0, 200.0));
    }

    #[test]
    fn test_sync_visual_to_target() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        sc.set_target_offset((100.0, 200.0));
        assert_eq!(sc.visual_offset(), (0.0, 0.0)); // Visual still at origin

        sc.sync_visual_to_target();
        assert_eq!(sc.visual_offset(), (100.0, 200.0)); // Now synced
    }

    // =========================================================================
    // SPEC-HAL-086 Stage 4: Input Mode Tests
    // =========================================================================

    #[test]
    fn test_default_mode_is_normal() {
        let sc = ScrollContainer::new();
        assert_eq!(sc.input_mode(), ScrollInputMode::Normal);
    }

    #[test]
    fn test_begin_end_drag() {
        let mut sc = ScrollContainer::new();
        assert_eq!(sc.input_mode(), ScrollInputMode::Normal);

        sc.begin_drag();
        assert_eq!(sc.input_mode(), ScrollInputMode::Drag);

        sc.end_drag();
        assert_eq!(sc.input_mode(), ScrollInputMode::Normal);
    }

    #[test]
    fn test_drag_mode_smoothed_visual() {
        let _guard = UpdateAuthorityGuard::enter();
        // SPEC-HAL-086 Stage 12: Drag mode uses DRAG_LERP (0.5) smoothing
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        // Normal mode: uses NORMAL_LERP (0.25)
        sc.set_target_offset((100.0, 200.0));
        assert_eq!(sc.visual_offset(), (0.0, 0.0));
        sc.update_visual(1.0);
        // NORMAL_LERP = 0.25: 0 + (100 - 0) * 0.25 = 25
        assert_eq!(sc.visual_offset(), (25.0, 50.0));

        // Switch to drag mode: begin_drag syncs visual to target
        sc.begin_drag();
        // Visual synced to target (100, 200) on begin_drag
        assert_eq!(sc.visual_offset(), (100.0, 200.0));

        // Set new target and update: uses DRAG_LERP (0.5)
        sc.set_target_offset((200.0, 400.0));
        sc.update_visual(1.0);
        // DRAG_LERP = 0.5: 100 + (200 - 100) * 0.5 = 150
        assert_eq!(sc.visual_offset(), (150.0, 300.0));

        // End drag, back to NORMAL_LERP smoothing
        sc.end_drag();
        sc.set_target_offset((100.0, 200.0));
        sc.update_visual(1.0);
        // NORMAL_LERP = 0.25: 150 + (100 - 150) * 0.25 = 137.5
        assert_eq!(sc.visual_offset(), (137.5, 275.0));
    }

    #[test]
    fn test_scroll_by() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        sc.set_target_offset((100.0, 200.0));

        // Scroll by delta
        sc.scroll_by(50.0, 100.0);
        assert_eq!(sc.target_offset(), (150.0, 300.0));

        // Scroll with negative delta
        sc.scroll_by(-25.0, -50.0);
        assert_eq!(sc.target_offset(), (125.0, 250.0));

        // Scroll beyond max (should clamp)
        sc.scroll_by(1000.0, 1000.0);
        assert_eq!(sc.target_offset(), (300.0, 700.0)); // Clamped to max
    }

    #[test]
    fn test_set_target_offset_x() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        sc.set_target_offset((100.0, 200.0));
        sc.set_target_offset_x(50.0);
        assert_eq!(sc.target_offset(), (50.0, 200.0)); // Only X changed

        // Clamp to max
        sc.set_target_offset_x(1000.0);
        assert_eq!(sc.target_offset(), (300.0, 200.0));

        // Clamp to min
        sc.set_target_offset_x(-100.0);
        assert_eq!(sc.target_offset(), (0.0, 200.0));
    }

    #[test]
    fn test_set_target_offset_y() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        sc.set_target_offset((100.0, 200.0));
        sc.set_target_offset_y(350.0);
        assert_eq!(sc.target_offset(), (100.0, 350.0)); // Only Y changed

        // Clamp to max
        sc.set_target_offset_y(2000.0);
        assert_eq!(sc.target_offset(), (100.0, 700.0));

        // Clamp to min
        sc.set_target_offset_y(-100.0);
        assert_eq!(sc.target_offset(), (100.0, 0.0));
    }

    #[test]
    fn test_wheel_drag_wheel_transition() {
        let _guard = UpdateAuthorityGuard::enter();
        // SPEC-HAL-086 Stage 12: Both wheel and drag use smoothing (different factors)
        // Simulates: wheel scroll -> thumb drag -> wheel scroll
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        // 1. Wheel scroll (Normal mode, NORMAL_LERP = 0.25)
        assert_eq!(sc.input_mode(), ScrollInputMode::Normal);
        sc.scroll_by(0.0, 100.0);
        assert_eq!(sc.target_offset(), (0.0, 100.0));
        assert_eq!(sc.visual_offset(), (0.0, 0.0)); // Visual hasn't caught up
        sc.update_visual(1.0);
        // NORMAL_LERP = 0.25: 0 + 100 * 0.25 = 25
        assert_eq!(sc.visual_offset(), (0.0, 25.0));

        // 2. Start thumb drag - begin_drag syncs visual to target
        sc.begin_drag();
        assert_eq!(sc.input_mode(), ScrollInputMode::Drag);
        assert_eq!(sc.visual_offset(), (0.0, 100.0)); // Synced on begin_drag

        // Drag uses DRAG_LERP = 0.5
        sc.set_target_offset_y(300.0);
        sc.update_visual(1.0);
        // DRAG_LERP = 0.5: 100 + (300 - 100) * 0.5 = 200
        assert_eq!(sc.visual_offset(), (0.0, 200.0));

        // Drag some more
        sc.set_target_offset_y(400.0);
        sc.update_visual(1.0);
        // DRAG_LERP = 0.5: 200 + (400 - 200) * 0.5 = 300
        assert_eq!(sc.visual_offset(), (0.0, 300.0));

        // 3. End drag
        sc.end_drag();
        assert_eq!(sc.input_mode(), ScrollInputMode::Normal);
        // Position preserved: target = 400, visual = 300
        assert_eq!(sc.target_offset(), (0.0, 400.0));
        assert_eq!(sc.visual_offset(), (0.0, 300.0));

        // 4. Wheel scroll again (back to NORMAL_LERP = 0.25)
        sc.scroll_by(0.0, -100.0); // Scroll up: target = 400 - 100 = 300
        assert_eq!(sc.target_offset(), (0.0, 300.0));
        sc.update_visual(1.0);
        // NORMAL_LERP = 0.25: 300 + (300 - 300) * 0.25 = 300 (already at target)
        assert_eq!(sc.visual_offset(), (0.0, 300.0));
    }

    // =========================================================================
    // SPEC-HAL-086 Stage 7+8: Pending Drag Input Tests (DEPRECATED)
    // Stage 9 replaced pending-based mechanism with velocity integration.
    // These tests verify the deprecated API still works for backward compat.
    // =========================================================================

    #[test]
    fn test_pending_drag_api_exists() {
        let _guard = UpdateAuthorityGuard::enter();
        // Stage 9 deprecated the pending API but it still exists.
        // It just doesn't get consumed by update_visual anymore.
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        sc.begin_drag();
        sc.set_pending_drag_y(200.0);
        sc.set_pending_drag_x(100.0);

        // Pending values are set but Stage 9 uses velocity integration instead
        // So update_visual integrates velocity (which is 0) rather than consuming pending
        sc.update_visual(1.0);

        // With Stage 9 velocity model, target stays at 0 since no velocity was set
        assert_eq!(sc.target_offset(), (0.0, 0.0));
    }

    #[test]
    fn test_pending_drag_cleared_on_end_drag() {
        let _guard = UpdateAuthorityGuard::enter();
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        sc.begin_drag();
        sc.set_pending_drag_y(200.0);

        // End drag clears pending (and velocity)
        sc.end_drag();

        // Now switch back to drag mode and call update_visual
        sc.begin_drag();
        sc.update_visual(1.0);

        // Target should still be at origin (velocity was cleared)
        assert_eq!(sc.target_offset(), (0.0, 0.0));
    }

    #[test]
    fn test_pending_drag_not_consumed_in_normal_mode() {
        let _guard = UpdateAuthorityGuard::enter();
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        // Set pending while in Normal mode (shouldn't happen, but test robustness)
        sc.set_pending_drag_y(200.0);

        sc.update_visual(1.0);

        // Target unchanged (Normal mode uses smoothing toward target)
        assert_eq!(sc.target_offset(), (0.0, 0.0));
    }

    #[test]
    fn test_push_drag_sample_api_exists() {
        let _guard = UpdateAuthorityGuard::enter();
        // Stage 8 push_drag_sample_* API still exists for backward compat
        // but update_visual uses velocity integration (Stage 9) instead
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));
        sc.set_drag_input_alpha(0.5);

        sc.begin_drag();
        sc.push_drag_sample_y(200.0);

        sc.update_visual(1.0);
        // With Stage 9, pending is not consumed; velocity is 0
        assert_eq!(sc.target_offset(), (0.0, 0.0));
    }

    #[test]
    fn test_push_drag_sample_ignored_in_normal_mode() {
        let _guard = UpdateAuthorityGuard::enter();
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        // Stay in Normal mode (don't call begin_drag)
        sc.push_drag_sample_y(200.0);

        sc.update_visual(1.0);
        assert_eq!(sc.target_offset(), (0.0, 0.0)); // Ignored, no change
    }

    // =========================================================================
    // SPEC-HAL-086 Stage 12: Drag smoothing tests
    // - push_drag_raw_* sets target directly
    // - update_visual() interpolates visual toward target with DRAG_LERP
    // =========================================================================

    #[test]
    fn test_push_drag_raw_sets_target_only() {
        let _guard = UpdateAuthorityGuard::enter();
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        sc.begin_drag();
        assert_eq!(sc.target_offset(), (0.0, 0.0));
        assert_eq!(sc.visual_offset(), (0.0, 0.0));

        sc.push_drag_raw_y(100.0);

        // Target jumps to requested value
        assert_eq!(sc.target_offset(), (0.0, 100.0));
        // Visual still old until update_visual runs
        assert_eq!(sc.visual_offset(), (0.0, 0.0));

        sc.update_visual(1.0);
        // DRAG_LERP = 0.5 → halfway toward 100
        assert_eq!(sc.visual_offset(), (0.0, 50.0));
    }

    #[test]
    fn test_drag_smoothing_multiple_frames() {
        let _guard = UpdateAuthorityGuard::enter();
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        sc.begin_drag();
        sc.push_drag_raw_y(100.0);

        // frame 1: visual 0 -> 50
        sc.update_visual(1.0);
        assert_eq!(sc.visual_offset(), (0.0, 50.0));

        // frame 2: visual 50 -> 75
        sc.update_visual(1.0);
        assert_eq!(sc.visual_offset(), (0.0, 75.0));

        // frame 3: visual 75 -> 87.5
        sc.update_visual(1.0);
        assert_eq!(sc.visual_offset(), (0.0, 87.5));
    }

    #[test]
    fn test_drag_clamping_still_applies() {
        let _guard = UpdateAuthorityGuard::enter();
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));
        // max_scroll_y = 700

        sc.begin_drag();
        sc.push_drag_raw_y(1000.0); // beyond max

        sc.update_visual(1.0);
        // target is clamped to 700 internally
        let (tx, ty) = sc.target_offset();
        assert_eq!(tx, 0.0);
        assert_eq!(ty, 700.0);

        // visual moved halfway toward 700 from 0
        let (vx, vy) = sc.visual_offset();
        assert_eq!(vx, 0.0);
        assert_eq!(vy, 350.0);
    }

    #[test]
    fn test_end_drag_preserves_position() {
        let _guard = UpdateAuthorityGuard::enter();
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        sc.begin_drag();
        sc.push_drag_raw_y(100.0);
        sc.update_visual(1.0); // 0 -> 50

        sc.end_drag();

        // Position should be preserved when switching back to Normal
        assert_eq!(sc.target_offset(), (0.0, 100.0));
        assert_eq!(sc.visual_offset(), (0.0, 50.0));
    }

    #[test]
    fn test_push_drag_raw_ignored_in_normal_mode() {
        let _guard = UpdateAuthorityGuard::enter();
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        // Stay in Normal mode (don't call begin_drag)
        sc.push_drag_raw_y(100.0);
        sc.push_drag_raw_y(200.0);

        sc.update_visual(1.0);
        // Ignored, no change
        assert_eq!(sc.target_offset(), (0.0, 0.0));
    }
}
