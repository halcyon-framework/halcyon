// RFC-HAL-086 Stage 1: Unified Scroll Container Model
// RFC-HAL-086 Stage 3: Dual-offset state machine (target vs visual)
// RFC-HAL-086 Stage 4: Unified scroll input pipeline (wheel + drag)
// RFC-HAL-086 Stage 6: Frame-driven drag visual updates
// RFC-HAL-086 Stage 7: Frame-interpolated drag input (fix drag jitter)
// RFC-HAL-086 Stage 8: Filtered drag input for smooth scrollbar dragging
//
// Core scroll state container used by all scrollable widgets.
// Decouples scroll logic from widget implementation.
//
// Visual Update Pipeline (Stage 6 + 7 + 8):
// - Wheel input: updates target_offset via scroll_by() immediately
// - Drag input: push_drag_sample_*() applies low-pass filter, stores pending
// - Frame loop calls update_visual() every frame
// - Drag mode: consumes pending, updates target, visual instantly tracks
// - Normal mode: visual smoothly interpolates toward target
//
// Stage 7 key insight: PointerMove events are sparse (OS throttles under load).
// Stage 8 key insight: Raw PointerMove samples are discrete jumps. Low-pass
// filtering the drag input makes dragging feel as smooth as wheel scrolling.

use crate::utils::math::Size;

/// RFC-HAL-086 Stage 4: Scroll input mode determines smoothing behavior.
///
/// - `Normal`: Wheel/programmatic scroll uses exponential smoothing
/// - `Drag`: Scrollbar thumb drag bypasses smoothing for pixel-perfect tracking
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollInputMode {
    #[default]
    Normal,
    Drag,
}

/// Unified scroll container state.
///
/// All scrollable widgets own a `ScrollContainer` to manage:
/// - content_size: total size of scrollable content
/// - viewport_size: visible viewport dimensions
/// - scroll_offset_target: logical scroll position (precise, clamped)
/// - scroll_offset_visual: smoothed scroll position (for rendering)
///
/// RFC-HAL-086 Stage 3: Separates target (logic) from visual (rendering).
/// The target offset is the true scroll position after user input.
/// The visual offset smoothly interpolates toward target for animation.
///
/// RFC-HAL-086 Stage 4: Unified input pipeline. All scroll sources go through
/// target_offset -> smoothing/integration -> visual_offset. The input_mode
/// determines whether smoothing is applied (Normal) or bypassed (Drag).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollContainer {
    /// Total size of the scrollable content
    pub content_size: Size,
    /// Size of the visible viewport
    pub viewport_size: Size,
    /// Target scroll offset (logical, clamped). Always in range [0, max_scroll]
    scroll_offset_target: (f32, f32),
    /// Visual scroll offset (smoothed for rendering)
    scroll_offset_visual: (f32, f32),
    /// Smoothing factor for visual interpolation (0.0 = no smoothing, 1.0 = instant)
    pub smoothing_factor: f32,
    /// RFC-HAL-086 Stage 4: Current input mode (Normal = smooth, Drag = instant)
    input_mode: ScrollInputMode,
    /// RFC-HAL-086 Stage 7: Pending drag scroll position (X axis).
    /// Set by PointerMove during drag, consumed by update_visual().
    /// None = no pending update, Some(x) = scroll to this X position.
    drag_pending_x: Option<f32>,
    /// RFC-HAL-086 Stage 7: Pending drag scroll position (Y axis).
    drag_pending_y: Option<f32>,
    /// RFC-HAL-086 Stage 8: Low-pass filter alpha for drag input samples.
    /// 0.0 = frozen (no movement), 1.0 = no filtering (raw samples pass through).
    /// Default 0.35 provides mild smoothing similar to wheel scrolling feel.
    drag_input_alpha: f32,
}

impl Default for ScrollContainer {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollContainer {
    /// Default smoothing factor for scroll animation
    const DEFAULT_SMOOTHING: f32 = 0.25;

    /// RFC-HAL-086 Stage 8: Default alpha for drag input low-pass filter.
    /// 0.35 provides mild smoothing that makes drag feel similar to wheel.
    const DEFAULT_DRAG_INPUT_ALPHA: f32 = 0.35;

    /// Create a new scroll container with zero sizes and offset.
    pub const fn new() -> Self {
        Self {
            content_size: Size::zero(),
            viewport_size: Size::zero(),
            scroll_offset_target: (0.0, 0.0),
            scroll_offset_visual: (0.0, 0.0),
            smoothing_factor: Self::DEFAULT_SMOOTHING,
            input_mode: ScrollInputMode::Normal,
            drag_pending_x: None,
            drag_pending_y: None,
            drag_input_alpha: Self::DEFAULT_DRAG_INPUT_ALPHA,
        }
    }

    /// Set the content size (total scrollable area).
    pub fn set_content_size(&mut self, size: Size) {
        self.content_size = size;
    }

    /// Set the viewport size (visible area).
    pub fn set_viewport_size(&mut self, size: Size) {
        self.viewport_size = size;
    }

    /// Maximum scroll offset in each axis.
    /// Returns (max_x, max_y) where each is (content_size - viewport_size).max(0).
    pub fn max_scroll(&self) -> (f32, f32) {
        (
            (self.content_size.width - self.viewport_size.width).max(0.0),
            (self.content_size.height - self.viewport_size.height).max(0.0),
        )
    }

    // =========================================================================
    // RFC-HAL-086 Stage 3: Dual-offset API
    // =========================================================================

    /// Get the target scroll offset (logical position).
    pub fn target_offset(&self) -> (f32, f32) {
        self.scroll_offset_target
    }

    /// Get the visual scroll offset (smoothed for rendering).
    pub fn visual_offset(&self) -> (f32, f32) {
        self.scroll_offset_visual
    }

    /// Set the target scroll offset, clamping to valid range [0, max_scroll].
    /// Does NOT modify visual offset - call `update_visual()` to animate.
    pub fn set_target_offset(&mut self, offset: (f32, f32)) {
        let max = self.max_scroll();
        self.scroll_offset_target = (offset.0.clamp(0.0, max.0), offset.1.clamp(0.0, max.1));
    }

    /// Jump to offset immediately, setting both target AND visual.
    /// Use this for programmatic scrolls that should not animate.
    pub fn jump_to_offset(&mut self, offset: (f32, f32)) {
        let max = self.max_scroll();
        let clamped = (offset.0.clamp(0.0, max.0), offset.1.clamp(0.0, max.1));
        self.scroll_offset_target = clamped;
        self.scroll_offset_visual = clamped;
    }

    /// Clamp target offset to current max_scroll bounds.
    /// Call after content/viewport size changes to ensure target stays valid.
    pub fn clamp_target(&mut self) {
        let max = self.max_scroll();
        self.scroll_offset_target = (
            self.scroll_offset_target.0.clamp(0.0, max.0),
            self.scroll_offset_target.1.clamp(0.0, max.1),
        );
    }

    /// Update visual offset toward target using exponential smoothing.
    ///
    /// RFC-HAL-086 Stage 3: Call this each frame (typically in paint).
    /// RFC-HAL-086 Stage 4: Mode-aware smoothing.
    /// RFC-HAL-086 Stage 6: Frame-driven visual updates (render loop calls this, not events).
    /// RFC-HAL-086 Stage 7: Consumes pending drag input and updates target in Drag mode.
    /// - Normal mode: exponential smoothing toward target
    /// - Drag mode: consume pending → update target → visual instantly tracks
    ///
    /// The `_dt` parameter is reserved for future frame-time-aware smoothing.
    /// Currently uses fixed smoothing factor for identical behavior to previous code.
    pub fn update_visual(&mut self, _dt: f32) {
        match self.input_mode {
            ScrollInputMode::Drag => {
                // RFC-HAL-086 Stage 7: Consume pending drag scroll values
                // This decouples drag input (PointerMove) from frame rate
                if let Some(x) = self.drag_pending_x.take() {
                    self.set_target_offset_x(x);
                }
                if let Some(y) = self.drag_pending_y.take() {
                    self.set_target_offset_y(y);
                }
                // Drag mode: instant tracking, no smoothing
                self.scroll_offset_visual = self.scroll_offset_target;
            }
            ScrollInputMode::Normal => {
                // Normal mode: exponential smoothing
                let k = self.smoothing_factor;
                self.scroll_offset_visual.0 +=
                    (self.scroll_offset_target.0 - self.scroll_offset_visual.0) * k;
                self.scroll_offset_visual.1 +=
                    (self.scroll_offset_target.1 - self.scroll_offset_visual.1) * k;
            }
        }
    }

    /// Sync visual offset to target immediately (no animation).
    /// Use after initial layout or when visual must match target exactly.
    pub fn sync_visual_to_target(&mut self) {
        self.scroll_offset_visual = self.scroll_offset_target;
    }

    // =========================================================================
    // RFC-HAL-086 Stage 4: Input Mode API
    // =========================================================================

    /// Get the current input mode.
    pub fn input_mode(&self) -> ScrollInputMode {
        self.input_mode
    }

    /// Begin drag mode: disables smoothing for pixel-perfect thumb tracking.
    ///
    /// Call this when scrollbar thumb drag starts.
    /// The visual offset will instantly track target offset until `end_drag()`.
    pub fn begin_drag(&mut self) {
        self.input_mode = ScrollInputMode::Drag;
    }

    /// End drag mode: re-enables smoothing for wheel/programmatic scrolls.
    ///
    /// Call this when scrollbar thumb drag ends.
    pub fn end_drag(&mut self) {
        self.input_mode = ScrollInputMode::Normal;
        // RFC-HAL-086 Stage 7: Clear any pending drag values
        self.drag_pending_x = None;
        self.drag_pending_y = None;
    }

    // =========================================================================
    // RFC-HAL-086 Stage 7+8: Pending Drag Input API
    // =========================================================================

    /// Set pending drag scroll position for X axis (internal helper).
    ///
    /// RFC-HAL-086 Stage 7: Internal helper, consumed by `update_visual()`.
    /// RFC-HAL-086 Stage 8: Widgets should use `push_drag_sample_x()` instead.
    fn set_pending_drag_x(&mut self, scroll_x: f32) {
        self.drag_pending_x = Some(scroll_x);
    }

    /// Set pending drag scroll position for Y axis (internal helper).
    ///
    /// RFC-HAL-086 Stage 7: Internal helper, consumed by `update_visual()`.
    /// RFC-HAL-086 Stage 8: Widgets should use `push_drag_sample_y()` instead.
    fn set_pending_drag_y(&mut self, scroll_y: f32) {
        self.drag_pending_y = Some(scroll_y);
    }

    /// Push a raw drag scroll sample for X axis with low-pass filtering.
    ///
    /// RFC-HAL-086 Stage 8: Primary API for scrollbar drag input.
    /// Applies low-pass filter: `filtered = base + (raw - base) * drag_input_alpha`
    /// where base is the previous pending value (or current target if none).
    ///
    /// Only active in Drag mode. Does nothing in Normal mode.
    /// The filtered value is stored as pending and consumed by `update_visual()`.
    /// No clamping here - clamping happens in `set_target_offset_x()`.
    pub fn push_drag_sample_x(&mut self, raw_scroll: f32) {
        if self.input_mode != ScrollInputMode::Drag {
            return;
        }
        let base = self.drag_pending_x.unwrap_or(self.scroll_offset_target.0);
        let filtered = base + (raw_scroll - base) * self.drag_input_alpha;
        self.set_pending_drag_x(filtered);
    }

    /// Push a raw drag scroll sample for Y axis with low-pass filtering.
    ///
    /// RFC-HAL-086 Stage 8: Primary API for scrollbar drag input.
    /// See `push_drag_sample_x()` for details.
    pub fn push_drag_sample_y(&mut self, raw_scroll: f32) {
        if self.input_mode != ScrollInputMode::Drag {
            return;
        }
        let base = self.drag_pending_y.unwrap_or(self.scroll_offset_target.1);
        let filtered = base + (raw_scroll - base) * self.drag_input_alpha;
        self.set_pending_drag_y(filtered);
    }

    /// Set the drag input alpha (low-pass filter strength).
    ///
    /// RFC-HAL-086 Stage 8: Controls how aggressively drag samples are filtered.
    /// - 0.0 = frozen (no movement)
    /// - 1.0 = no filtering (raw samples pass through, Stage 7 behavior)
    /// - 0.3-0.4 = mild smoothing (feels similar to wheel scrolling)
    #[allow(dead_code)]
    pub fn set_drag_input_alpha(&mut self, alpha: f32) {
        self.drag_input_alpha = alpha.clamp(0.0, 1.0);
    }

    /// Get the current drag input alpha.
    #[allow(dead_code)]
    pub fn drag_input_alpha(&self) -> f32 {
        self.drag_input_alpha
    }

    /// Scroll by a delta amount, clamping to valid range.
    ///
    /// Use for wheel input and programmatic incremental scrolls.
    /// This modifies the target offset; call `update_visual()` to animate.
    pub fn scroll_by(&mut self, dx: f32, dy: f32) {
        let (x, y) = self.scroll_offset_target;
        self.set_target_offset((x + dx, y + dy));
    }

    /// Set only the X component of target offset, clamping to valid range.
    ///
    /// Use for horizontal scrollbar drag.
    pub fn set_target_offset_x(&mut self, x: f32) {
        let max = self.max_scroll();
        self.scroll_offset_target.0 = x.clamp(0.0, max.0);
    }

    /// Set only the Y component of target offset, clamping to valid range.
    ///
    /// Use for vertical scrollbar drag.
    pub fn set_target_offset_y(&mut self, y: f32) {
        let max = self.max_scroll();
        self.scroll_offset_target.1 = y.clamp(0.0, max.1);
    }

    // =========================================================================
    // Backwards compatibility (deprecated, will be removed)
    // =========================================================================

    /// DEPRECATED: Use `set_target_offset` instead.
    /// Set the scroll offset, clamping to valid range [0, max_scroll].
    #[deprecated(since = "0.1.3", note = "Use set_target_offset instead")]
    pub fn set_scroll_offset(&mut self, offset: (f32, f32)) {
        self.set_target_offset(offset);
    }

    /// DEPRECATED: Direct field access. Use `target_offset()` or `visual_offset()`.
    /// Returns the target offset for backwards compatibility.
    #[deprecated(
        since = "0.1.3",
        note = "Use target_offset() or visual_offset() instead"
    )]
    pub fn scroll_offset(&self) -> (f32, f32) {
        self.scroll_offset_target
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));
        sc.smoothing_factor = 0.5; // 50% per frame for easy math

        // Set target but not visual
        sc.set_target_offset((100.0, 200.0));
        assert_eq!(sc.target_offset(), (100.0, 200.0));
        assert_eq!(sc.visual_offset(), (0.0, 0.0)); // Still at origin

        // Update visual (should move 50% toward target)
        sc.update_visual(1.0);
        assert_eq!(sc.visual_offset(), (50.0, 100.0));

        // Update again (another 50%)
        sc.update_visual(1.0);
        assert_eq!(sc.visual_offset(), (75.0, 150.0));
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
    // RFC-HAL-086 Stage 4: Input Mode Tests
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
    fn test_drag_mode_instant_visual() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));
        sc.smoothing_factor = 0.5; // 50% smoothing

        // Normal mode: set target, visual doesn't follow immediately
        sc.set_target_offset((100.0, 200.0));
        assert_eq!(sc.visual_offset(), (0.0, 0.0));
        sc.update_visual(1.0);
        assert_eq!(sc.visual_offset(), (50.0, 100.0)); // Only 50% moved

        // Switch to drag mode: visual should sync instantly
        sc.begin_drag();
        sc.set_target_offset((200.0, 400.0));
        sc.update_visual(1.0);
        assert_eq!(sc.visual_offset(), (200.0, 400.0)); // Instant sync

        // End drag, back to smoothing
        sc.end_drag();
        sc.set_target_offset((100.0, 200.0));
        sc.update_visual(1.0);
        // Visual should move toward target with smoothing again
        // From (200, 400) toward (100, 200) at 50%: (150, 300)
        assert_eq!(sc.visual_offset(), (150.0, 300.0));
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
        // Simulates: wheel scroll -> thumb drag -> wheel scroll
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));
        sc.smoothing_factor = 0.5;

        // 1. Wheel scroll (Normal mode)
        assert_eq!(sc.input_mode(), ScrollInputMode::Normal);
        sc.scroll_by(0.0, 100.0);
        assert_eq!(sc.target_offset(), (0.0, 100.0));
        assert_eq!(sc.visual_offset(), (0.0, 0.0)); // Visual hasn't caught up
        sc.update_visual(1.0);
        assert_eq!(sc.visual_offset(), (0.0, 50.0)); // 50% toward target

        // 2. Start thumb drag
        sc.begin_drag();
        assert_eq!(sc.input_mode(), ScrollInputMode::Drag);
        sc.set_target_offset_y(300.0);
        sc.update_visual(1.0);
        assert_eq!(sc.visual_offset(), (0.0, 300.0)); // Instant tracking

        // Drag some more
        sc.set_target_offset_y(400.0);
        sc.update_visual(1.0);
        assert_eq!(sc.visual_offset(), (0.0, 400.0)); // Still instant

        // 3. End drag
        sc.end_drag();
        assert_eq!(sc.input_mode(), ScrollInputMode::Normal);

        // 4. Wheel scroll again (back to smoothing)
        sc.scroll_by(0.0, -100.0); // Scroll up
        assert_eq!(sc.target_offset(), (0.0, 300.0));
        sc.update_visual(1.0);
        // From visual (400) toward target (300) at 50%: 350
        assert_eq!(sc.visual_offset(), (0.0, 350.0));
    }

    // =========================================================================
    // RFC-HAL-086 Stage 7: Pending Drag Input Tests
    // =========================================================================

    #[test]
    fn test_pending_drag_consumed_in_update_visual() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        // Start drag mode
        sc.begin_drag();

        // Set pending scroll values (simulating PointerMove)
        sc.set_pending_drag_y(200.0);
        sc.set_pending_drag_x(100.0);

        // Target should NOT change yet (pending not consumed)
        assert_eq!(sc.target_offset(), (0.0, 0.0));

        // Update visual consumes pending and updates target
        sc.update_visual(1.0);
        assert_eq!(sc.target_offset(), (100.0, 200.0));
        assert_eq!(sc.visual_offset(), (100.0, 200.0)); // Instant in Drag mode
    }

    #[test]
    fn test_pending_drag_cleared_on_end_drag() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        sc.begin_drag();
        sc.set_pending_drag_y(200.0);

        // End drag clears pending
        sc.end_drag();

        // Now switch back to drag mode and call update_visual
        sc.begin_drag();
        sc.update_visual(1.0);

        // Target should still be at origin (pending was cleared)
        assert_eq!(sc.target_offset(), (0.0, 0.0));
    }

    #[test]
    fn test_pending_drag_not_consumed_in_normal_mode() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        // Set pending while in Normal mode (shouldn't happen, but test robustness)
        sc.set_pending_drag_y(200.0);

        sc.update_visual(1.0);

        // Target unchanged (Normal mode doesn't consume pending)
        assert_eq!(sc.target_offset(), (0.0, 0.0));
    }

    #[test]
    fn test_multiple_pending_updates_last_wins() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        sc.begin_drag();

        // Multiple PointerMove events before frame update
        sc.set_pending_drag_y(100.0);
        sc.set_pending_drag_y(200.0);
        sc.set_pending_drag_y(300.0); // Last one wins

        sc.update_visual(1.0);
        assert_eq!(sc.target_offset(), (0.0, 300.0));
    }

    #[test]
    fn test_pending_drag_clamped_by_update_visual() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));
        // max_scroll = (300, 700)

        sc.begin_drag();

        // Set pending beyond max (unclamped at this point)
        sc.set_pending_drag_y(1000.0);

        sc.update_visual(1.0);

        // Target should be clamped to max
        assert_eq!(sc.target_offset(), (0.0, 700.0));
    }

    // =========================================================================
    // RFC-HAL-086 Stage 8: Filtered Drag Input Tests
    // =========================================================================

    #[test]
    fn test_push_drag_sample_applies_low_pass_filter() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));
        sc.set_drag_input_alpha(0.5); // 50% filter for easy math

        sc.begin_drag();

        // Push a large raw sample - should be filtered
        // base = target.y = 0, raw = 200, alpha = 0.5
        // filtered = 0 + (200 - 0) * 0.5 = 100
        sc.push_drag_sample_y(200.0);

        sc.update_visual(1.0);
        assert_eq!(sc.target_offset(), (0.0, 100.0)); // Filtered, not raw 200
    }

    #[test]
    fn test_push_drag_sample_alpha_1_is_raw() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));
        sc.set_drag_input_alpha(1.0); // No filtering (Stage 7 behavior)

        sc.begin_drag();

        sc.push_drag_sample_y(200.0);

        sc.update_visual(1.0);
        assert_eq!(sc.target_offset(), (0.0, 200.0)); // Raw value, no filtering
    }

    #[test]
    fn test_push_drag_sample_alpha_0_frozen() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));
        sc.set_drag_input_alpha(0.0); // Frozen (no movement)

        sc.begin_drag();

        sc.push_drag_sample_y(200.0);

        sc.update_visual(1.0);
        assert_eq!(sc.target_offset(), (0.0, 0.0)); // Frozen at base (0)
    }

    #[test]
    fn test_push_drag_sample_cumulative_filtering() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));
        sc.set_drag_input_alpha(0.5);

        sc.begin_drag();

        // First sample: base=0, raw=100, filtered = 0 + (100-0)*0.5 = 50
        sc.push_drag_sample_y(100.0);
        // Second sample: base=50 (pending), raw=100, filtered = 50 + (100-50)*0.5 = 75
        sc.push_drag_sample_y(100.0);
        // Third sample: base=75 (pending), raw=100, filtered = 75 + (100-75)*0.5 = 87.5
        sc.push_drag_sample_y(100.0);

        sc.update_visual(1.0);
        assert_eq!(sc.target_offset(), (0.0, 87.5));
    }

    #[test]
    fn test_push_drag_sample_ignored_in_normal_mode() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        // Stay in Normal mode (don't call begin_drag)
        sc.push_drag_sample_y(200.0);

        sc.update_visual(1.0);
        assert_eq!(sc.target_offset(), (0.0, 0.0)); // Ignored, no change
    }

    #[test]
    fn test_push_drag_sample_x_and_y() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));
        sc.set_drag_input_alpha(0.5);

        sc.begin_drag();

        // Push samples for both axes
        sc.push_drag_sample_x(100.0); // filtered = 0 + (100-0)*0.5 = 50
        sc.push_drag_sample_y(200.0); // filtered = 0 + (200-0)*0.5 = 100

        sc.update_visual(1.0);
        assert_eq!(sc.target_offset(), (50.0, 100.0));
    }

    #[test]
    fn test_push_drag_sample_uses_pending_as_base() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));
        sc.set_drag_input_alpha(1.0); // No filtering for this part

        sc.begin_drag();

        // First sample sets pending directly (alpha=1.0)
        sc.push_drag_sample_y(100.0);

        // Now change alpha to 0.5
        sc.set_drag_input_alpha(0.5);

        // Second sample uses pending (100) as base, not target (0)
        // filtered = 100 + (200-100)*0.5 = 150
        sc.push_drag_sample_y(200.0);

        sc.update_visual(1.0);
        assert_eq!(sc.target_offset(), (0.0, 150.0));
    }
}
