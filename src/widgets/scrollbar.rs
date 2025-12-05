// RFC-HAL-086 Stage 8: Scrollbar widgets
// RFC-HAL-086 Stage 5: Fix drag jitter (captured geometry at drag start, unclamped output)
//
// ScrollbarV and ScrollbarH are scrollbar state containers that:
// - Track visual state (Normal/Hovered/Pressed)
// - Track drag state (dragging, drag_start values)
// - Capture available_track and max_scroll at drag start for stable ratio
// - Provide color selection based on state
//
// Geometry is computed on-demand using the helper functions.
// These are not standalone Widget implementations - they are owned by ScrollArea.

use crate::core::scene::Color;
use crate::utils::math::RectF;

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

/// Vertical scrollbar state
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarV {
    /// Current visual state
    pub state: ScrollbarState,
    /// Whether thumb is being dragged
    pub dragging: bool,
    /// Drag start position (Y coordinate)
    pub drag_start_y: f32,
    /// Scroll offset at drag start
    pub drag_start_scroll: f32,
    /// RFC-HAL-086 Stage 5: Captured available_track at drag start (stable ratio)
    pub drag_available_track: f32,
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
            drag_available_track: 0.0,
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

    /// Begin drag operation
    ///
    /// RFC-HAL-086 Stage 5: Captures available_track and max_scroll at drag start
    /// to ensure stable ratio throughout the drag session.
    pub fn begin_drag(
        &mut self,
        y: f32,
        current_scroll: f32,
        available_track: f32,
        max_scroll: f32,
    ) {
        self.dragging = true;
        self.drag_start_y = y;
        self.drag_start_scroll = current_scroll;
        self.drag_available_track = available_track;
        self.drag_max_scroll = max_scroll;
        self.state = ScrollbarState::Pressed;

        eprintln!(
            "[SCROLLBAR V] begin_drag: y={:.1} scroll={:.1} available_track={:.1} max_scroll={:.1}",
            y, current_scroll, available_track, max_scroll
        );
    }

    /// Update drag and return new scroll offset (UNCLAMPED)
    ///
    /// RFC-HAL-086 Stage 5: Returns unclamped value - clamping happens only
    /// in ScrollContainer.set_target_offset_*() to prevent double-clamp jitter.
    ///
    /// Uses the captured available_track and max_scroll from begin_drag() to ensure
    /// stable ratio throughout the drag session.
    ///
    /// # Arguments
    /// - `current_y`: Current pointer Y position (global coordinates)
    ///
    /// # Returns
    /// New scroll offset based on drag delta (unclamped, may be negative or > max)
    pub fn update_drag(&self, current_y: f32) -> f32 {
        if !self.dragging || self.drag_available_track <= 0.0 {
            return self.drag_start_scroll;
        }

        let drag_delta = current_y - self.drag_start_y;
        let scroll_delta = (drag_delta / self.drag_available_track) * self.drag_max_scroll;
        let raw_scroll = self.drag_start_scroll + scroll_delta;

        eprintln!(
            "[SCROLLBAR V] update_drag: y={:.1} delta={:.1} scroll_delta={:.1} raw={:.1}",
            current_y, drag_delta, scroll_delta, raw_scroll
        );

        // Return UNCLAMPED - ScrollContainer does the clamping
        raw_scroll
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
    /// Drag start position (X coordinate)
    pub drag_start_x: f32,
    /// Scroll offset at drag start
    pub drag_start_scroll: f32,
    /// RFC-HAL-086 Stage 5: Captured available_track at drag start (stable ratio)
    pub drag_available_track: f32,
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
            drag_available_track: 0.0,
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

    /// Begin drag operation
    ///
    /// RFC-HAL-086 Stage 5: Captures available_track and max_scroll at drag start
    /// to ensure stable ratio throughout the drag session.
    pub fn begin_drag(
        &mut self,
        x: f32,
        current_scroll: f32,
        available_track: f32,
        max_scroll: f32,
    ) {
        self.dragging = true;
        self.drag_start_x = x;
        self.drag_start_scroll = current_scroll;
        self.drag_available_track = available_track;
        self.drag_max_scroll = max_scroll;
        self.state = ScrollbarState::Pressed;

        eprintln!(
            "[SCROLLBAR H] begin_drag: x={:.1} scroll={:.1} available_track={:.1} max_scroll={:.1}",
            x, current_scroll, available_track, max_scroll
        );
    }

    /// Update drag and return new scroll offset (UNCLAMPED)
    ///
    /// RFC-HAL-086 Stage 5: Returns unclamped value - clamping happens only
    /// in ScrollContainer.set_target_offset_*() to prevent double-clamp jitter.
    pub fn update_drag(&self, current_x: f32) -> f32 {
        if !self.dragging || self.drag_available_track <= 0.0 {
            return self.drag_start_scroll;
        }

        let drag_delta = current_x - self.drag_start_x;
        let scroll_delta = (drag_delta / self.drag_available_track) * self.drag_max_scroll;
        let raw_scroll = self.drag_start_scroll + scroll_delta;

        eprintln!(
            "[SCROLLBAR H] update_drag: x={:.1} delta={:.1} scroll_delta={:.1} raw={:.1}",
            current_x, drag_delta, scroll_delta, raw_scroll
        );

        // Return UNCLAMPED - ScrollContainer does the clamping
        raw_scroll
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
