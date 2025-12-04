// RFC-HAL-086 Stage 1: Unified Scroll Container Model
// RFC-HAL-086 Stage 3: Dual-offset state machine (target vs visual)
//
// Core scroll state container used by all scrollable widgets.
// Decouples scroll logic from widget implementation.

use crate::utils::math::Size;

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
}

impl Default for ScrollContainer {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollContainer {
    /// Default smoothing factor for scroll animation
    const DEFAULT_SMOOTHING: f32 = 0.25;

    /// Create a new scroll container with zero sizes and offset.
    pub const fn new() -> Self {
        Self {
            content_size: Size::zero(),
            viewport_size: Size::zero(),
            scroll_offset_target: (0.0, 0.0),
            scroll_offset_visual: (0.0, 0.0),
            smoothing_factor: Self::DEFAULT_SMOOTHING,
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
    /// The `_dt` parameter is reserved for future frame-time-aware smoothing.
    /// Currently uses fixed smoothing factor for identical behavior to previous code.
    pub fn update_visual(&mut self, _dt: f32) {
        let k = self.smoothing_factor;
        self.scroll_offset_visual.0 +=
            (self.scroll_offset_target.0 - self.scroll_offset_visual.0) * k;
        self.scroll_offset_visual.1 +=
            (self.scroll_offset_target.1 - self.scroll_offset_visual.1) * k;
    }

    /// Sync visual offset to target immediately (no animation).
    /// Use after initial layout or when visual must match target exactly.
    pub fn sync_visual_to_target(&mut self) {
        self.scroll_offset_visual = self.scroll_offset_target;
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
}
