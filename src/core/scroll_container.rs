// RFC-HAL-086 Stage 1: Unified Scroll Container Model
//
// Core scroll state container used by all scrollable widgets.
// Decouples scroll logic from widget implementation.

use crate::utils::math::Size;

/// Unified scroll container state.
///
/// All scrollable widgets own a `ScrollContainer` to manage:
/// - content_size: total size of scrollable content
/// - viewport_size: visible viewport dimensions
/// - scroll_offset: current scroll position (x, y)
///
/// RFC-HAL-086: No momentum, no input logic, no scrollbars in this struct.
/// This is pure state storage with basic scroll math.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollContainer {
    /// Total size of the scrollable content
    pub content_size: Size,
    /// Size of the visible viewport
    pub viewport_size: Size,
    /// Current scroll offset (x, y). Always in range [0, max_scroll]
    pub scroll_offset: (f32, f32),
}

impl Default for ScrollContainer {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollContainer {
    /// Create a new scroll container with zero sizes and offset.
    pub const fn new() -> Self {
        Self {
            content_size: Size::zero(),
            viewport_size: Size::zero(),
            scroll_offset: (0.0, 0.0),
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

    /// Set the scroll offset, clamping to valid range [0, max_scroll].
    pub fn set_scroll_offset(&mut self, offset: (f32, f32)) {
        let max = self.max_scroll();
        self.scroll_offset = (offset.0.clamp(0.0, max.0), offset.1.clamp(0.0, max.1));
    }

    /// Maximum scroll offset in each axis.
    /// Returns (max_x, max_y) where each is (content_size - viewport_size).max(0).
    pub fn max_scroll(&self) -> (f32, f32) {
        (
            (self.content_size.width - self.viewport_size.width).max(0.0),
            (self.content_size.height - self.viewport_size.height).max(0.0),
        )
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
        assert_eq!(sc.scroll_offset, (0.0, 0.0));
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
    fn test_set_scroll_offset_clamps() {
        let mut sc = ScrollContainer::new();
        sc.set_content_size(Size::new(500.0, 1000.0));
        sc.set_viewport_size(Size::new(200.0, 300.0));

        // Within bounds
        sc.set_scroll_offset((100.0, 200.0));
        assert_eq!(sc.scroll_offset, (100.0, 200.0));

        // Clamp to max
        sc.set_scroll_offset((1000.0, 2000.0));
        assert_eq!(sc.scroll_offset, (300.0, 700.0)); // Clamped to max

        // Clamp to min (0)
        sc.set_scroll_offset((-100.0, -200.0));
        assert_eq!(sc.scroll_offset, (0.0, 0.0));
    }
}
