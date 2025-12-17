// RFC-HAL-086 Stage 8: Scrollbar widgets
// RFC-HAL-086 Stage 5: Fix drag jitter (captured geometry at drag start, unclamped output)
// RFC-HAL-086 Stage 10: Correct thumb→scroll mapping (no teleporting)
//
// ScrollbarV and ScrollbarH are scrollbar state containers that:
// - Track visual state (Normal/Hovered/Pressed)
// - Track drag state (dragging, drag_start values)
// - Capture full track geometry at drag start for correct mapping
// - Provide color selection based on state
//
// Geometry is computed on-demand using the helper functions.
// These are not standalone Widget implementations - they are owned by ScrollArea.

use crate::core::math::RectF;
use crate::core::scene::Color;

// =============================================================================
// RFC-HAL-086 Stage 10: Correct thumb→scroll mapping helpers
// =============================================================================

/// Map a vertical scrollbar drag to content scroll offset.
///
/// RFC-HAL-086 Stage 10: This formula ensures:
/// - Thumb movement is strictly proportional to pointer delta
/// - No jump when first clicking the thumb
/// - Proper clamping via travel and max_scroll
///
/// # Arguments
/// - `pointer_y`: Current global pointer Y
/// - `drag_start_pointer`: Global Y at begin_drag()
/// - `drag_start_scroll`: Scroll offset at begin_drag()
/// - `track_top`: Top of the gutter (global coords)
/// - `track_bottom`: Bottom of the gutter (global coords)
/// - `thumb_len`: Height of the thumb in pixels
/// - `max_scroll`: Maximum scroll offset (content_height - viewport_height)
///
/// # Returns
/// Content scroll offset in [0, max_scroll]
pub fn thumb_drag_to_scroll_y(
    pointer_y: f32,
    drag_start_pointer: f32,
    drag_start_scroll: f32,
    track_top: f32,
    track_bottom: f32,
    thumb_len: f32,
    max_scroll: f32,
) -> f32 {
    let track_len = (track_bottom - track_top).max(0.0);
    let travel = (track_len - thumb_len).max(0.0);

    // Nothing to scroll or thumb can't move → pinned at 0
    if travel <= 0.0 || max_scroll <= 0.0 {
        return 0.0;
    }

    // Where was the thumb at drag start?
    let start_thumb_top = track_top + (drag_start_scroll / max_scroll) * travel;

    // Move thumb by the same delta as the pointer
    let delta_pixels = pointer_y - drag_start_pointer;
    let new_thumb_top_unclamped = start_thumb_top + delta_pixels;

    // Clamp thumb to valid range
    let min_thumb_top = track_top;
    let max_thumb_top = track_top + travel;
    let new_thumb_top = new_thumb_top_unclamped.clamp(min_thumb_top, max_thumb_top);

    // Convert back to scroll offset
    let thumb_frac = (new_thumb_top - track_top) / travel;
    thumb_frac * max_scroll
}

/// Map a horizontal scrollbar drag to content scroll offset.
///
/// RFC-HAL-086 Stage 10: See `thumb_drag_to_scroll_y()` for details.
pub fn thumb_drag_to_scroll_x(
    pointer_x: f32,
    drag_start_pointer: f32,
    drag_start_scroll: f32,
    track_left: f32,
    track_right: f32,
    thumb_len: f32,
    max_scroll: f32,
) -> f32 {
    let track_len = (track_right - track_left).max(0.0);
    let travel = (track_len - thumb_len).max(0.0);

    if travel <= 0.0 || max_scroll <= 0.0 {
        return 0.0;
    }

    let start_thumb_left = track_left + (drag_start_scroll / max_scroll) * travel;
    let delta_pixels = pointer_x - drag_start_pointer;
    let new_thumb_left_unclamped = start_thumb_left + delta_pixels;

    let min_thumb_left = track_left;
    let max_thumb_left = track_left + travel;
    let new_thumb_left = new_thumb_left_unclamped.clamp(min_thumb_left, max_thumb_left);

    let thumb_frac = (new_thumb_left - track_left) / travel;
    thumb_frac * max_scroll
}

/// Scrollbar visual state machine
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollbarState {
    #[default]
    Normal,
    Hovered,
    Pressed,
}

/// Shared scrollbar configuration
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarConfig {
    /// Width of the scrollbar track (vertical) or height (horizontal)
    pub thickness: f32,
    /// Minimum thumb size (never smaller than this)
    pub min_thumb_size: f32,
    /// Corner radius for rounded thumb
    pub corner_radius: f32,
    /// Extra hit area expansion (makes scrollbar easier to click)
    /// The hit area extends this many pixels beyond the visual track
    pub hit_expansion: f32,
}

impl Default for ScrollbarConfig {
    fn default() -> Self {
        Self {
            thickness: 10.0, // Balanced scrollbar width
            min_thumb_size: 22.0,
            corner_radius: 5.0, // Half thickness for fully rounded ends
            hit_expansion: 6.0, // Extra hit area for easier clicking
        }
    }
}

/// Scrollbar colors based on state
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarColors {
    pub track: Color,
    pub thumb_normal: Color,
    pub thumb_hovered: Color,
    pub thumb_pressed: Color,
}

impl Default for ScrollbarColors {
    fn default() -> Self {
        Self {
            track: Color::from_hex(0x303030),
            thumb_normal: Color::from_hex(0x606060),
            thumb_hovered: Color::from_hex(0x808080),
            thumb_pressed: Color::from_hex(0xA0A0A0),
        }
    }
}

/// Computed scrollbar geometry
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarGeometry {
    /// Track rectangle (full scrollbar area)
    pub track: RectF,
    /// Thumb rectangle (draggable portion)
    pub thumb: RectF,
    /// Available track space for thumb movement (track_length - thumb_length)
    pub available_track: f32,
}

// =============================================================================
// RFC-HAL-110: Unified Scrollbar Layout (single source of truth)
// =============================================================================

/// Unified scrollbar layout - single source of truth for paint, hit-test, hover, drag.
///
/// RFC-HAL-110 INV-G2: Paint = Hit-Test Geometry.
/// This struct is computed once and used for ALL scrollbar operations.
/// No independent geometry calculations allowed anywhere else.
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarLayout {
    /// Track rectangle (full scrollbar area, already accounts for corner exclusion)
    pub track: RectF,
    /// Thumb rectangle (draggable portion)
    pub thumb: RectF,
    /// Hit rect for pointer detection (may be expanded for easier clicking)
    pub hit_rect: RectF,
}

/// Vertical scrollbar state
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarV {
    /// Current visual state
    pub state: ScrollbarState,
    /// Whether thumb is being dragged
    pub dragging: bool,
    /// Drag start position (Y coordinate, global)
    pub drag_start_y: f32,
    /// Scroll offset at drag start
    pub drag_start_scroll: f32,
    /// RFC-HAL-086 Stage 10: Track top (global coords) at drag start
    pub drag_track_top: f32,
    /// RFC-HAL-086 Stage 10: Track bottom (global coords) at drag start
    pub drag_track_bottom: f32,
    /// RFC-HAL-086 Stage 10: Thumb height at drag start
    pub drag_thumb_len: f32,
    /// RFC-HAL-086 Stage 5: Captured max_scroll at drag start (stable ratio)
    pub drag_max_scroll: f32,
    /// Configuration
    pub config: ScrollbarConfig,
    /// Colors
    pub colors: ScrollbarColors,
}

impl Default for ScrollbarV {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollbarV {
    pub fn new() -> Self {
        Self {
            state: ScrollbarState::Normal,
            dragging: false,
            drag_start_y: 0.0,
            drag_start_scroll: 0.0,
            drag_track_top: 0.0,
            drag_track_bottom: 0.0,
            drag_thumb_len: 0.0,
            drag_max_scroll: 0.0,
            config: ScrollbarConfig::default(),
            colors: ScrollbarColors::default(),
        }
    }

    /// Compute geometry for vertical scrollbar.
    ///
    /// # Arguments
    /// - `origin_x`, `origin_y`: Top-left corner of the viewport
    /// - `viewport_width`, `viewport_height`: Visible viewport dimensions
    /// - `content_height`: Total height of scrollable content
    /// - `scroll_y`: Current scroll offset
    /// - `max_scroll_y`: Maximum scroll offset
    pub fn geometry(
        &self,
        origin_x: f32,
        origin_y: f32,
        viewport_width: f32,
        viewport_height: f32,
        content_height: f32,
        scroll_y: f32,
        max_scroll_y: f32,
    ) -> ScrollbarGeometry {
        let thickness = self.config.thickness;

        // Track spans full viewport height, positioned at right edge
        let track = RectF::new(
            origin_x + viewport_width - thickness,
            origin_y,
            thickness,
            viewport_height,
        );

        // Thumb height proportional to viewport/content ratio
        let ratio = if content_height > 0.0 {
            (viewport_height / content_height).min(1.0)
        } else {
            1.0
        };
        let thumb_height = (viewport_height * ratio)
            .max(self.config.min_thumb_size)
            .min(viewport_height);

        // Thumb Y position based on scroll position
        let available_track = viewport_height - thumb_height;
        let scroll_ratio = if max_scroll_y > 0.0 {
            scroll_y / max_scroll_y
        } else {
            0.0
        };
        let thumb_y = origin_y + available_track * scroll_ratio;

        let thumb = RectF::new(track.x, thumb_y, thickness, thumb_height);

        ScrollbarGeometry {
            track,
            thumb,
            available_track,
        }
    }

    /// Compute expanded hit rect for easier clicking.
    /// The hit rect extends hit_expansion pixels to the LEFT of the visual track.
    pub fn hit_rect(&self, viewport_width: f32, viewport_height: f32) -> RectF {
        let expansion = self.config.hit_expansion;
        let thickness = self.config.thickness;
        // Hit area: starts earlier (to the left) and is wider
        RectF::new(
            viewport_width - thickness - expansion, // Start earlier
            0.0,
            thickness + expansion, // Total width includes expansion
            viewport_height,
        )
    }

    /// RFC-HAL-110: Unified layout computation.
    ///
    /// Single source of truth for paint, hit-test, hover, and drag initiation.
    /// `track_limit` already accounts for gutter reservation and corner exclusion.
    ///
    /// # Arguments
    /// - `widget_rect`: Full widget rectangle
    /// - `track_limit`: Track height limit (widget_rect.height minus h_scrollbar if both visible)
    /// - `content`: Total content height
    /// - `viewport`: Visible viewport height (used for max_scroll calculation)
    /// - `scroll`: Current scroll offset
    pub fn layout(
        &self,
        widget_rect: RectF,
        track_limit: f32,
        content: f32,
        viewport: f32,
        scroll: f32,
    ) -> ScrollbarLayout {
        let thickness = self.config.thickness;
        let max_scroll = (content - viewport).max(0.0);

        // Track positioned at right edge of widget, height limited by track_limit
        let track = RectF::new(
            widget_rect.x + widget_rect.width - thickness,
            widget_rect.y,
            thickness,
            track_limit,
        );

        // Thumb height proportional to track/content ratio (like the old geometry() method)
        let ratio = if content > 0.0 {
            (track_limit / content).min(1.0)
        } else {
            1.0
        };
        let thumb_height = (track_limit * ratio)
            .max(self.config.min_thumb_size)
            .min(track_limit);

        // Thumb Y position based on scroll position
        let available_track = track_limit - thumb_height;
        let scroll_ratio = if max_scroll > 0.0 {
            scroll / max_scroll
        } else {
            0.0
        };
        let thumb_y = widget_rect.y + available_track * scroll_ratio;

        let thumb = RectF::new(track.x, thumb_y, thickness, thumb_height);

        // Hit rect extends to the left for easier clicking
        let expansion = self.config.hit_expansion;
        let hit_rect = RectF::new(
            widget_rect.x + widget_rect.width - thickness - expansion,
            widget_rect.y,
            thickness + expansion,
            track_limit,
        );

        ScrollbarLayout {
            track,
            thumb,
            hit_rect,
        }
    }

    /// Begin drag operation
    ///
    /// RFC-HAL-086 Stage 10: Captures full track geometry at drag start
    /// for correct thumb→scroll mapping throughout the drag session.
    ///
    /// # Arguments
    /// - `y`: Global pointer Y at mouse down
    /// - `current_scroll`: Scroll offset at mouse down
    /// - `track_top`: Top of track in global coords
    /// - `track_bottom`: Bottom of track in global coords
    /// - `thumb_len`: Thumb height in pixels
    /// - `max_scroll`: Maximum scroll offset
    pub fn begin_drag(
        &mut self,
        y: f32,
        current_scroll: f32,
        track_top: f32,
        track_bottom: f32,
        thumb_len: f32,
        max_scroll: f32,
    ) {
        self.dragging = true;
        self.drag_start_y = y;
        self.drag_start_scroll = current_scroll;
        self.drag_track_top = track_top;
        self.drag_track_bottom = track_bottom;
        self.drag_thumb_len = thumb_len;
        self.drag_max_scroll = max_scroll;
        self.state = ScrollbarState::Pressed;

        eprintln!(
            "[SCROLLBAR V] begin_drag: y={:.1} scroll={:.1} track=[{:.1},{:.1}] thumb={:.1} max={:.1}",
            y, current_scroll, track_top, track_bottom, thumb_len, max_scroll
        );
    }

    /// Update drag and return new scroll offset
    ///
    /// RFC-HAL-086 Stage 10: Uses correct thumb→scroll mapping formula.
    /// Thumb movement is strictly proportional to pointer delta.
    /// Returns clamped value in [0, max_scroll].
    ///
    /// # Arguments
    /// - `current_y`: Current pointer Y position (global coordinates)
    ///
    /// # Returns
    /// New scroll offset based on drag delta, clamped to [0, max_scroll]
    pub fn update_drag(&self, current_y: f32) -> f32 {
        if !self.dragging {
            return self.drag_start_scroll;
        }

        let scroll = thumb_drag_to_scroll_y(
            current_y,
            self.drag_start_y,
            self.drag_start_scroll,
            self.drag_track_top,
            self.drag_track_bottom,
            self.drag_thumb_len,
            self.drag_max_scroll,
        );

        eprintln!(
            "[SCROLLBAR V] update_drag: y={:.1} -> scroll={:.1}",
            current_y, scroll
        );

        scroll
    }

    /// End drag operation
    pub fn end_drag(&mut self) {
        self.dragging = false;
        self.state = ScrollbarState::Normal;
    }

    /// Get thumb color based on current state
    pub fn thumb_color(&self) -> Color {
        match self.state {
            ScrollbarState::Normal => self.colors.thumb_normal,
            ScrollbarState::Hovered => self.colors.thumb_hovered,
            ScrollbarState::Pressed => self.colors.thumb_pressed,
        }
    }

    /// Check if scrollbar should be visible (content overflows viewport)
    pub fn is_visible(&self, content_height: f32, viewport_height: f32) -> bool {
        content_height > viewport_height
    }
}

/// Horizontal scrollbar state
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarH {
    /// Current visual state
    pub state: ScrollbarState,
    /// Whether thumb is being dragged
    pub dragging: bool,
    /// Drag start position (X coordinate, global)
    pub drag_start_x: f32,
    /// Scroll offset at drag start
    pub drag_start_scroll: f32,
    /// RFC-HAL-086 Stage 10: Track left (global coords) at drag start
    pub drag_track_left: f32,
    /// RFC-HAL-086 Stage 10: Track right (global coords) at drag start
    pub drag_track_right: f32,
    /// RFC-HAL-086 Stage 10: Thumb width at drag start
    pub drag_thumb_len: f32,
    /// RFC-HAL-086 Stage 5: Captured max_scroll at drag start (stable ratio)
    pub drag_max_scroll: f32,
    /// Configuration
    pub config: ScrollbarConfig,
    /// Colors
    pub colors: ScrollbarColors,
}

impl Default for ScrollbarH {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollbarH {
    pub fn new() -> Self {
        Self {
            state: ScrollbarState::Normal,
            dragging: false,
            drag_start_x: 0.0,
            drag_start_scroll: 0.0,
            drag_track_left: 0.0,
            drag_track_right: 0.0,
            drag_thumb_len: 0.0,
            drag_max_scroll: 0.0,
            config: ScrollbarConfig::default(),
            colors: ScrollbarColors::default(),
        }
    }

    /// Compute geometry for horizontal scrollbar.
    pub fn geometry(
        &self,
        origin_x: f32,
        origin_y: f32,
        viewport_width: f32,
        viewport_height: f32,
        content_width: f32,
        scroll_x: f32,
        max_scroll_x: f32,
    ) -> ScrollbarGeometry {
        let thickness = self.config.thickness;

        // Track spans full viewport width, positioned at bottom edge
        let track = RectF::new(
            origin_x,
            origin_y + viewport_height - thickness,
            viewport_width,
            thickness,
        );

        // Thumb width proportional to viewport/content ratio
        let ratio = if content_width > 0.0 {
            (viewport_width / content_width).min(1.0)
        } else {
            1.0
        };
        let thumb_width = (viewport_width * ratio)
            .max(self.config.min_thumb_size)
            .min(viewport_width);

        // Thumb X position based on scroll position
        let available_track = viewport_width - thumb_width;
        let scroll_ratio = if max_scroll_x > 0.0 {
            scroll_x / max_scroll_x
        } else {
            0.0
        };
        let thumb_x = origin_x + available_track * scroll_ratio;

        let thumb = RectF::new(thumb_x, track.y, thumb_width, thickness);

        ScrollbarGeometry {
            track,
            thumb,
            available_track,
        }
    }

    /// Compute expanded hit rect for easier clicking.
    /// The hit rect extends hit_expansion pixels ABOVE the visual track.
    pub fn hit_rect(&self, viewport_width: f32, viewport_height: f32) -> RectF {
        let expansion = self.config.hit_expansion;
        let thickness = self.config.thickness;
        // Hit area: starts earlier (above) and is taller
        RectF::new(
            0.0,
            viewport_height - thickness - expansion, // Start earlier
            viewport_width,
            thickness + expansion, // Total height includes expansion
        )
    }

    /// RFC-HAL-110: Unified layout computation.
    ///
    /// Single source of truth for paint, hit-test, hover, and drag initiation.
    /// `track_limit` already accounts for gutter reservation and corner exclusion.
    ///
    /// # Arguments
    /// - `widget_rect`: Full widget rectangle
    /// - `track_limit`: Track width limit (widget_rect.width minus v_scrollbar if both visible)
    /// - `content`: Total content width
    /// - `viewport`: Visible viewport width (used for max_scroll calculation)
    /// - `scroll`: Current scroll offset
    pub fn layout(
        &self,
        widget_rect: RectF,
        track_limit: f32,
        content: f32,
        viewport: f32,
        scroll: f32,
    ) -> ScrollbarLayout {
        let thickness = self.config.thickness;
        let max_scroll = (content - viewport).max(0.0);

        // Track positioned at bottom edge of widget, width limited by track_limit
        let track = RectF::new(
            widget_rect.x,
            widget_rect.y + widget_rect.height - thickness,
            track_limit,
            thickness,
        );

        // Thumb width proportional to track/content ratio (like the old geometry() method)
        let ratio = if content > 0.0 {
            (track_limit / content).min(1.0)
        } else {
            1.0
        };
        let thumb_width = (track_limit * ratio)
            .max(self.config.min_thumb_size)
            .min(track_limit);

        // Thumb X position based on scroll position
        let available_track = track_limit - thumb_width;
        let scroll_ratio = if max_scroll > 0.0 {
            scroll / max_scroll
        } else {
            0.0
        };
        let thumb_x = widget_rect.x + available_track * scroll_ratio;

        let thumb = RectF::new(thumb_x, track.y, thumb_width, thickness);

        // Hit rect extends upward for easier clicking
        let expansion = self.config.hit_expansion;
        let hit_rect = RectF::new(
            widget_rect.x,
            widget_rect.y + widget_rect.height - thickness - expansion,
            track_limit,
            thickness + expansion,
        );

        ScrollbarLayout {
            track,
            thumb,
            hit_rect,
        }
    }

    /// Begin drag operation
    ///
    /// RFC-HAL-086 Stage 10: Captures full track geometry at drag start
    /// for correct thumb→scroll mapping throughout the drag session.
    pub fn begin_drag(
        &mut self,
        x: f32,
        current_scroll: f32,
        track_left: f32,
        track_right: f32,
        thumb_len: f32,
        max_scroll: f32,
    ) {
        self.dragging = true;
        self.drag_start_x = x;
        self.drag_start_scroll = current_scroll;
        self.drag_track_left = track_left;
        self.drag_track_right = track_right;
        self.drag_thumb_len = thumb_len;
        self.drag_max_scroll = max_scroll;
        self.state = ScrollbarState::Pressed;

        eprintln!(
            "[SCROLLBAR H] begin_drag: x={:.1} scroll={:.1} track=[{:.1},{:.1}] thumb={:.1} max={:.1}",
            x, current_scroll, track_left, track_right, thumb_len, max_scroll
        );
    }

    /// Update drag and return new scroll offset
    ///
    /// RFC-HAL-086 Stage 10: Uses correct thumb→scroll mapping formula.
    /// Thumb movement is strictly proportional to pointer delta.
    /// Returns clamped value in [0, max_scroll].
    pub fn update_drag(&self, current_x: f32) -> f32 {
        if !self.dragging {
            return self.drag_start_scroll;
        }

        let scroll = thumb_drag_to_scroll_x(
            current_x,
            self.drag_start_x,
            self.drag_start_scroll,
            self.drag_track_left,
            self.drag_track_right,
            self.drag_thumb_len,
            self.drag_max_scroll,
        );

        eprintln!(
            "[SCROLLBAR H] update_drag: x={:.1} -> scroll={:.1}",
            current_x, scroll
        );

        scroll
    }

    /// End drag operation
    pub fn end_drag(&mut self) {
        self.dragging = false;
        self.state = ScrollbarState::Normal;
    }

    /// Get thumb color based on current state
    pub fn thumb_color(&self) -> Color {
        match self.state {
            ScrollbarState::Normal => self.colors.thumb_normal,
            ScrollbarState::Hovered => self.colors.thumb_hovered,
            ScrollbarState::Pressed => self.colors.thumb_pressed,
        }
    }

    /// Check if scrollbar should be visible (content overflows viewport)
    pub fn is_visible(&self, content_width: f32, viewport_width: f32) -> bool {
        content_width > viewport_width
    }
}

// =============================================================================
// RFC-HAL-110 Tests: Unified Scrollbar Layout
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC-HAL-110 INV-G2: layout() produces identical geometry for paint/hit-test.
    /// Calling layout() multiple times with same params returns identical results.
    #[test]
    fn layout_v_is_deterministic() {
        let scrollbar = ScrollbarV::new();
        let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);
        let track_limit = 100.0;
        let content = 300.0;
        let viewport = 100.0;
        let scroll = 50.0;

        let layout1 = scrollbar.layout(widget_rect, track_limit, content, viewport, scroll);
        let layout2 = scrollbar.layout(widget_rect, track_limit, content, viewport, scroll);

        assert_eq!(layout1.track.x, layout2.track.x);
        assert_eq!(layout1.track.y, layout2.track.y);
        assert_eq!(layout1.track.width, layout2.track.width);
        assert_eq!(layout1.track.height, layout2.track.height);
        assert_eq!(layout1.thumb.x, layout2.thumb.x);
        assert_eq!(layout1.thumb.y, layout2.thumb.y);
        assert_eq!(layout1.thumb.width, layout2.thumb.width);
        assert_eq!(layout1.thumb.height, layout2.thumb.height);
        assert_eq!(layout1.hit_rect.x, layout2.hit_rect.x);
        assert_eq!(layout1.hit_rect.y, layout2.hit_rect.y);
    }

    #[test]
    fn layout_h_is_deterministic() {
        let scrollbar = ScrollbarH::new();
        let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);
        let track_limit = 200.0;
        let content = 400.0;
        let viewport = 200.0;
        let scroll = 50.0;

        let layout1 = scrollbar.layout(widget_rect, track_limit, content, viewport, scroll);
        let layout2 = scrollbar.layout(widget_rect, track_limit, content, viewport, scroll);

        assert_eq!(layout1.track.x, layout2.track.x);
        assert_eq!(layout1.track.y, layout2.track.y);
        assert_eq!(layout1.track.width, layout2.track.width);
        assert_eq!(layout1.track.height, layout2.track.height);
        assert_eq!(layout1.thumb.x, layout2.thumb.x);
        assert_eq!(layout1.thumb.y, layout2.thumb.y);
    }

    /// Track limit reduces track height/width (corner exclusion).
    #[test]
    fn layout_v_respects_track_limit() {
        let scrollbar = ScrollbarV::new();
        let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);

        // Without corner exclusion
        let layout_full = scrollbar.layout(widget_rect, 100.0, 300.0, 100.0, 0.0);
        // With corner exclusion (track_limit = 90, simulating h_scrollbar taking 10px)
        let layout_reduced = scrollbar.layout(widget_rect, 90.0, 300.0, 100.0, 0.0);

        assert_eq!(layout_full.track.height, 100.0);
        assert_eq!(layout_reduced.track.height, 90.0);
        // Hit rect should also respect track limit
        assert_eq!(layout_full.hit_rect.height, 100.0);
        assert_eq!(layout_reduced.hit_rect.height, 90.0);
    }

    #[test]
    fn layout_h_respects_track_limit() {
        let scrollbar = ScrollbarH::new();
        let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);

        // Without corner exclusion
        let layout_full = scrollbar.layout(widget_rect, 200.0, 400.0, 200.0, 0.0);
        // With corner exclusion (track_limit = 190, simulating v_scrollbar taking 10px)
        let layout_reduced = scrollbar.layout(widget_rect, 190.0, 400.0, 200.0, 0.0);

        assert_eq!(layout_full.track.width, 200.0);
        assert_eq!(layout_reduced.track.width, 190.0);
        // Hit rect should also respect track limit
        assert_eq!(layout_full.hit_rect.width, 200.0);
        assert_eq!(layout_reduced.hit_rect.width, 190.0);
    }

    /// Thumb is contained within track bounds.
    #[test]
    fn layout_v_thumb_within_track() {
        let scrollbar = ScrollbarV::new();
        let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);

        // Test at various scroll positions
        for scroll in [0.0, 50.0, 100.0, 200.0] {
            let layout = scrollbar.layout(widget_rect, 100.0, 300.0, 100.0, scroll);
            assert!(
                layout.thumb.y >= layout.track.y,
                "Thumb top should be >= track top at scroll={scroll}"
            );
            assert!(
                layout.thumb.y + layout.thumb.height <= layout.track.y + layout.track.height,
                "Thumb bottom should be <= track bottom at scroll={scroll}"
            );
        }
    }

    #[test]
    fn layout_h_thumb_within_track() {
        let scrollbar = ScrollbarH::new();
        let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);

        for scroll in [0.0, 50.0, 100.0, 200.0] {
            let layout = scrollbar.layout(widget_rect, 200.0, 400.0, 200.0, scroll);
            assert!(
                layout.thumb.x >= layout.track.x,
                "Thumb left should be >= track left at scroll={scroll}"
            );
            assert!(
                layout.thumb.x + layout.thumb.width <= layout.track.x + layout.track.width,
                "Thumb right should be <= track right at scroll={scroll}"
            );
        }
    }
}
