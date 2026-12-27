//! Host-owned scrollbar geometry, visual flags and captured drag snapshots.
//!
//! [`ScrollbarV`] and [`ScrollbarH`] compute a shared [`ScrollbarLayout`] for
//! painting, hover, hit testing and drag initiation. They are not standalone
//! widgets or event routers. Hosts own actual pointer capture, axis exclusivity,
//! visibility/reveal policy, coordinate conversion and accepted scroll mutation.
//! Consumers include ScrollArea and TextArea as well as other embedded controls.
//!
//! Implemented SPEC-HAL-110 owns geometry parity (INV-G2), corner exclusion
//! (INV-C1) and the binding container/viewport distinction in section 18. Supply a
//! local-origin container rectangle and an already corner-excluded track limit;
//! viewport extent is used only for the maximum scroll calculation.
//!
//! SPEC-HAL-086 retains its explicit partial-implementation limits; these models
//! do not establish its planned physics or other host behavior. SPEC-HAL-096D is
//! Draft, not adopted authority. Cached configuration and hit expansion below
//! describe the installed implementation; theme synchronization belongs to hosts.

use crate::core::{math::RectF, paint::Color, theme::ColorSpec};

/// Maps a vertical pointer displacement to a candidate content scroll offset.
///
/// Uses the captured starting scroll fraction to locate the starting thumb,
/// adds the pointer delta, clamps that thumb position to its travel, then maps
/// the fraction back to scroll. This reads values only; the host admits and
/// applies the resulting offset.
///
/// # Arguments
///
/// - `pointer_y`: current global logical Y coordinate.
/// - `drag_start_pointer`: global logical Y captured at drag start.
/// - `drag_start_scroll`: content offset captured at drag start.
/// - `track_top`, `track_bottom`: captured global logical track endpoints.
/// - `thumb_len`: captured logical thumb height in that coordinate basis.
/// - `max_scroll`: captured maximum content offset.
///
/// # Returns
///
/// Zero if available thumb travel or `max_scroll` is nonpositive. For ordinary
/// finite valid inputs, returns the clamped mapping in `[0, max_scroll]`.
/// There is no general validation or recovery contract for invalid/NaN geometry.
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

    // Nonpositive travel or scroll range uses the existing zero-result path.
    if travel <= 0.0 || max_scroll <= 0.0 {
        return 0.0;
    }

    // Recover the thumb position from the captured starting scroll fraction.
    let start_thumb_top = track_top + (drag_start_scroll / max_scroll) * travel;

    // Apply pointer displacement in the same captured coordinate basis.
    let delta_pixels = pointer_y - drag_start_pointer;
    let new_thumb_top_unclamped = start_thumb_top + delta_pixels;

    // Bound the thumb before converting its travel fraction back to scroll.
    let min_thumb_top = track_top;
    let max_thumb_top = track_top + travel;
    let new_thumb_top = new_thumb_top_unclamped.clamp(min_thumb_top, max_thumb_top);

    // The host, not this calculation, applies the candidate content offset.
    let thumb_frac = (new_thumb_top - track_top) / travel;
    thumb_frac * max_scroll
}

/// Maps a horizontal pointer displacement to a candidate content scroll offset.
///
/// The X-axis counterpart of [`thumb_drag_to_scroll_y`]. `pointer_x`,
/// `drag_start_pointer`, `track_left` and `track_right` share global logical X
/// coordinates; `thumb_len` is the captured logical width. Starting scroll and
/// `max_scroll` are captured content offsets, not current host mutations.
///
/// Nonpositive thumb travel or `max_scroll` returns zero. Ordinary finite valid
/// geometry uses the same clamped thumb-fraction mapping; invalid/NaN geometry is
/// not validated here. The function neither captures input nor applies scrolling.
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

    // Preserve the same nonpositive-travel/range result as the vertical helper.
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

/// Host-selected thumb color state, not an automatic interaction state machine.
///
/// Public model fields can be assigned independently. Routing, hover eligibility
/// and actual capture remain with the host. The default is [`Self::Normal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollbarState {
    /// Default resting state, selecting the normal thumb color.
    #[default]
    Normal,

    /// Host-projected hover state, selecting the hover thumb color.
    Hovered,

    /// Drag/press visual state, currently selecting the same color as Hovered.
    Pressed,
}

/// Cached geometry and thumb-paint parameters supplied to scrollbar models.
///
/// Defaults are observable values: thickness 10, minimum thumb preference 22,
/// corner radius 5 and hit expansion 6, all in logical units. They are not inert
/// placeholders. Hosts may synchronize theme values; neither this value nor an
/// axis model performs that synchronization or validates public field writes.
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarConfig {
    /// Logical track width for vertical layout or height for horizontal layout.
    /// Defaults to 10.
    pub thickness: f32,

    /// Logical lower thumb-size preference, subsequently capped by track length.
    /// Defaults to 22; a shorter track can produce a smaller thumb.
    pub min_thumb_size: f32,

    /// Logical thumb corner radius for host painting, defaulting to 5.
    /// Axis layout calculations do not apply this paint parameter.
    pub corner_radius: f32,

    /// Logical hit-only expansion to the left for V or upward for H, defaulting to 6.
    /// It does not extend the track length or enter thumb/scroll calculations.
    pub hit_expansion: f32,
}

impl Default for ScrollbarConfig {
    /// Returns thickness 10, minimum thumb preference 22, radius 5 and hit expansion 6.
    ///
    /// These values are immediately available to callers; no theme sync is implied.
    fn default() -> Self {
        Self {
            thickness:      10.0,
            min_thumb_size: 22.0,
            corner_radius:  5.0,
            hit_expansion:  6.0,
        }
    }
}

/// Shared track, thumb and hit geometry returned by the axis layout calculations.
///
/// Hosts use this bundle consistently for paint, hover, hit testing and drag
/// initiation under SPEC-HAL-110 INV-G2. The hit rectangle can be wider/taller
/// orthogonally than the visual track. Corner exclusion comes from the caller's
/// `track_limit`; it is not inferred from other scrollbar state.
///
/// Rectangles start in container-local coordinates. Public field mutation is not
/// validated or propagated to a tree, and this value does not cache or recompute
/// itself when host geometry changes.
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarLayout {
    /// Visual track rectangle using the caller's already corner-excluded length.
    pub track: RectF,

    /// Visual thumb rectangle in the same coordinate basis as the track.
    pub thumb: RectF,

    /// Track-length pointer region with the configured orthogonal hit expansion.
    pub hit_rect: RectF,
}

impl ScrollbarLayout {
    /// Translates all three rectangles together without changing their extents.
    pub(super) fn translated(self, x: f32, y: f32) -> Self {
        Self {
            track:    self.track.translate(x, y),
            thumb:    self.thumb.translate(x, y),
            hit_rect: self.hit_rect.translate(x, y),
        }
    }
}

/// Shared host-policy hold interval in seconds; axis models schedule no timer.
pub(super) const OVERLAY_SCROLLBAR_HIDE_DELAY_SECS: f32 = 1.5;

/// Host-owned vertical scrollbar geometry and drag snapshot.
///
/// This is not a Widget or input/capture owner. Public flags and snapshot fields
/// are independent raw state; hosts enforce routing, axis exclusivity, visibility
/// and accepted scroll mutation. [`Self::layout`] reads cached configuration, and
/// [`Self::update_drag`] uses the stored snapshot rather than recomputing layout.
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarV {
    /// Host-selected visual color state; independent public writes are permitted.
    pub state: ScrollbarState,

    /// Model drag flag, not proof of actual pointer capture or axis exclusivity.
    pub dragging: bool,

    /// Global logical pointer Y stored by begin_drag, initially zero.
    pub drag_start_y: f32,

    /// Stored starting content offset, initially zero; returned unchanged if inactive.
    pub drag_start_scroll: f32,

    /// Captured global logical track top, initially zero.
    pub drag_track_top: f32,

    /// Captured global logical track bottom, initially zero.
    pub drag_track_bottom: f32,

    /// Captured logical thumb height, initially zero.
    pub drag_thumb_len: f32,

    /// Captured maximum content scroll, initially zero; not refreshed during update_drag.
    pub drag_max_scroll: f32,

    /// Cached geometry/paint parameters, initially ScrollbarConfig::default().
    pub config: ScrollbarConfig,
}

impl Default for ScrollbarV {
    /// Delegates to [`Self::new`]: Normal, not dragging, zero snapshot and default config.
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollbarV {
    /// Creates Normal visual state, an inactive zeroed drag snapshot and default config.
    ///
    /// This performs no theme synchronization, visibility decision or input capture.
    pub fn new() -> Self {
        Self {
            state:             ScrollbarState::Normal,
            dragging:          false,
            drag_start_y:      0.0,
            drag_start_scroll: 0.0,
            drag_track_top:    0.0,
            drag_track_bottom: 0.0,
            drag_thumb_len:    0.0,
            drag_max_scroll:   0.0,
            config:            ScrollbarConfig::default(),
        }
    }

    /// Computes vertical track, thumb and expanded hit geometry from the container.
    ///
    /// `widget_rect` is the full container in local coordinates with origin `(0, 0)`,
    /// debug-asserted here. The host supplies `track_limit` after opposite-gutter
    /// corner exclusion and performs any global translation afterward. `viewport`
    /// is used only for `(content - viewport).max(0.0)`, never track positioning.
    /// `content` is full content height, `viewport` the visible content height and
    /// `scroll` the current vertical content offset, all in logical units.
    ///
    /// Thumb length uses `track_limit / content` when content is positive, then the
    /// configured minimum preference capped by track length. Scroll placement uses
    /// the current clamped scroll fraction for ordinary finite valid inputs. The
    /// hit rectangle expands left only, retaining the supplied track height.
    ///
    /// This reads cached config and returns values only; it performs no theme sync,
    /// visibility/capture admission or general invalid-geometry validation.
    #[must_use = "ScrollbarLayout must be used for render and hit-testing"]
    pub fn layout(&self, widget_rect: RectF, track_limit: f32, content: f32, viewport: f32, scroll: f32) -> ScrollbarLayout {
        // Check the existing container-local origin requirement in debug builds.
        debug_assert!(
            widget_rect.x == 0.0 && widget_rect.y == 0.0,
            "ScrollbarV::layout() requires local-space widget_rect (origin 0,0), got ({}, {})",
            widget_rect.x,
            widget_rect.y
        );

        let thickness = self.config.thickness;
        let max_scroll = (content - viewport).max(0.0);

        // The container's right edge anchors the already corner-excluded track.
        let track = RectF::new(widget_rect.x + widget_rect.width - thickness, widget_rect.y, thickness, track_limit);

        // Natural thumb length uses track/content, then the minimum preference and cap.
        let ratio = if content > 0.0 { (track_limit / content).min(1.0) } else { 1.0 };
        let thumb_height = (track_limit * ratio).max(self.config.min_thumb_size).min(track_limit);

        // Map the current clamped scroll fraction onto available thumb travel.
        let available_track = track_limit - thumb_height;
        let scroll_ratio = if max_scroll > 0.0 { (scroll / max_scroll).clamp(0.0, 1.0) } else { 0.0 };
        let thumb_y = widget_rect.y + available_track * scroll_ratio;

        let thumb = RectF::new(track.x, thumb_y, thickness, thumb_height);

        // Expand left orthogonally; retain track_limit along the scroll axis.
        let expansion = self.config.hit_expansion;
        // SPEC-HAL-096D INV-SCROLLBAR-HIT-2 (draft) describes expansion of the hit rect alone.
        let hit_rect = RectF::new(widget_rect.x + widget_rect.width - thickness - expansion, widget_rect.y, thickness + expansion, track_limit);

        ScrollbarLayout { track, thumb, hit_rect }
    }

    /// Stores the complete supplied start snapshot and sets dragging/Pressed.
    ///
    /// `y`, `track_top` and `track_bottom` use global logical Y coordinates;
    /// `thumb_len` is the logical height. Starting content offset and maximum
    /// scroll are copied verbatim along with those coordinates.
    ///
    /// There is no hit/availability/exclusivity guard or clamping. This neither
    /// captures the real pointer nor applies scroll; the host owns those effects.
    pub fn begin_drag(&mut self, y: f32, current_scroll: f32, track_top: f32, track_bottom: f32, thumb_len: f32, max_scroll: f32) {
        self.dragging = true;
        self.drag_start_y = y;
        self.drag_start_scroll = current_scroll;
        self.drag_track_top = track_top;
        self.drag_track_bottom = track_bottom;
        self.drag_thumb_len = thumb_len;
        self.drag_max_scroll = max_scroll;
        self.state = ScrollbarState::Pressed;
    }

    /// Returns a candidate offset from the stored snapshot and current global Y.
    ///
    /// While dragging, delegates to [`thumb_drag_to_scroll_y`]. Otherwise returns
    /// `drag_start_scroll` unchanged, without clamping. No fields, host scroll
    /// state or current layout are updated by this calculation.
    pub fn update_drag(&self, current_y: f32) -> f32 {
        if !self.dragging {
            return self.drag_start_scroll;
        }

        thumb_drag_to_scroll_y(
            current_y,
            self.drag_start_y,
            self.drag_start_scroll,
            self.drag_track_top,
            self.drag_track_bottom,
            self.drag_thumb_len,
            self.drag_max_scroll,
        )
    }

    /// Clears dragging and selects Normal, retaining every captured drag value.
    ///
    /// This does not release actual pointer capture, change scroll or request a frame.
    pub fn end_drag(&mut self) {
        self.dragging = false;
        self.state = ScrollbarState::Normal;
    }

    /// Selects from the caller's palette without changing state or cached config.
    ///
    /// Normal uses the normal thumb color; both Hovered and Pressed use hover color.
    pub fn thumb_color(&self, colors: &ColorSpec) -> Color {
        match self.state {
            ScrollbarState::Normal => colors.scrollbars.thumb,
            ScrollbarState::Hovered => colors.scrollbars.thumb_hover,
            ScrollbarState::Pressed => colors.scrollbars.thumb_hover, // SPEC-096 has no active
        }
    }

    /// Tests only `content_height > viewport_height`.
    ///
    /// This is not the host's complete enable/reveal/opacity or input-availability policy.
    pub fn is_visible(&self, content_height: f32, viewport_height: f32) -> bool {
        content_height > viewport_height
    }
}

/// Host-owned horizontal scrollbar geometry and drag snapshot.
///
/// The X-axis counterpart of [`ScrollbarV`], with the same independent public
/// fields and host-owned routing/capture/visibility/scroll boundaries. It does
/// not coordinate exclusivity with another axis or synchronize theme values.
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarH {
    /// Host-selected visual color state, independent of other public flags.
    pub state: ScrollbarState,

    /// Model drag flag, not proof of actual pointer capture or axis exclusivity.
    pub dragging: bool,

    /// Global logical pointer X stored by begin_drag, initially zero.
    pub drag_start_x: f32,

    /// Stored starting content offset, initially zero; returned unchanged if inactive.
    pub drag_start_scroll: f32,

    /// Captured global logical track left, initially zero.
    pub drag_track_left: f32,

    /// Captured global logical track right, initially zero.
    pub drag_track_right: f32,

    /// Captured logical thumb width, initially zero.
    pub drag_thumb_len: f32,

    /// Captured maximum content scroll, initially zero; not refreshed during update_drag.
    pub drag_max_scroll: f32,

    /// Cached geometry/paint parameters, initially ScrollbarConfig::default().
    pub config: ScrollbarConfig,
}

impl Default for ScrollbarH {
    /// Delegates to [`Self::new`]: Normal, not dragging, zero snapshot and default config.
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollbarH {
    /// Creates Normal visual state, an inactive zeroed drag snapshot and default config.
    ///
    /// This performs no theme synchronization, visibility decision or input capture.
    pub fn new() -> Self {
        Self {
            state:             ScrollbarState::Normal,
            dragging:          false,
            drag_start_x:      0.0,
            drag_start_scroll: 0.0,
            drag_track_left:   0.0,
            drag_track_right:  0.0,
            drag_thumb_len:    0.0,
            drag_max_scroll:   0.0,
            config:            ScrollbarConfig::default(),
        }
    }

    /// Computes horizontal track, thumb and expanded hit geometry from the container.
    ///
    /// `widget_rect` is the full local-origin container, debug-asserted here.
    /// The host supplies `track_limit` after opposite-gutter corner exclusion and
    /// converts coordinates when needed. `viewport` affects only maximum scroll.
    /// `content` and `viewport` are full and visible content widths; `scroll` is
    /// the current horizontal content offset, all in logical units.
    ///
    /// Thumb width uses `track_limit / content` for positive content, followed by
    /// the configured minimum preference capped by track length. Ordinary finite
    /// valid inputs use the current clamped scroll fraction. Hit expansion is
    /// upward only; the hit rectangle retains the supplied track width.
    ///
    /// This reads cached config without theme synchronization, host admission or
    /// general invalid-geometry validation and performs no scroll mutation.
    #[must_use = "ScrollbarLayout must be used for render and hit-testing"]
    pub fn layout(&self, widget_rect: RectF, track_limit: f32, content: f32, viewport: f32, scroll: f32) -> ScrollbarLayout {
        // Check the existing container-local origin requirement in debug builds.
        debug_assert!(
            widget_rect.x == 0.0 && widget_rect.y == 0.0,
            "ScrollbarH::layout() requires local-space widget_rect (origin 0,0), got ({}, {})",
            widget_rect.x,
            widget_rect.y
        );

        let thickness = self.config.thickness;
        let max_scroll = (content - viewport).max(0.0);

        // The container's bottom edge anchors the already corner-excluded track.
        let track = RectF::new(widget_rect.x, widget_rect.y + widget_rect.height - thickness, track_limit, thickness);

        // Natural thumb length uses track/content, then the minimum preference and cap.
        let ratio = if content > 0.0 { (track_limit / content).min(1.0) } else { 1.0 };
        let thumb_width = (track_limit * ratio).max(self.config.min_thumb_size).min(track_limit);

        // Map the current clamped scroll fraction onto available thumb travel.
        let available_track = track_limit - thumb_width;
        let scroll_ratio = if max_scroll > 0.0 { (scroll / max_scroll).clamp(0.0, 1.0) } else { 0.0 };
        let thumb_x = widget_rect.x + available_track * scroll_ratio;

        let thumb = RectF::new(thumb_x, track.y, thumb_width, thickness);

        // Expand upward orthogonally; retain track_limit along the scroll axis.
        let expansion = self.config.hit_expansion;
        // SPEC-HAL-096D INV-SCROLLBAR-HIT-2 (draft) describes expansion of the hit rect alone.
        let hit_rect = RectF::new(widget_rect.x, widget_rect.y + widget_rect.height - thickness - expansion, track_limit, thickness + expansion);

        ScrollbarLayout { track, thumb, hit_rect }
    }

    /// Stores the complete supplied start snapshot and sets dragging/Pressed.
    ///
    /// `x`, `track_left` and `track_right` are global logical X coordinates and
    /// `thumb_len` is the logical width. Every argument is copied verbatim, with
    /// no hit/availability/exclusivity guard, validation or clamp. Real capture
    /// and accepted scroll mutation remain host-owned.
    pub fn begin_drag(&mut self, x: f32, current_scroll: f32, track_left: f32, track_right: f32, thumb_len: f32, max_scroll: f32) {
        self.dragging = true;
        self.drag_start_x = x;
        self.drag_start_scroll = current_scroll;
        self.drag_track_left = track_left;
        self.drag_track_right = track_right;
        self.drag_thumb_len = thumb_len;
        self.drag_max_scroll = max_scroll;
        self.state = ScrollbarState::Pressed;
    }

    /// Returns a candidate offset from the stored snapshot and current global X.
    ///
    /// While dragging, delegates to [`thumb_drag_to_scroll_x`]. Otherwise returns
    /// `drag_start_scroll` unchanged, without clamping. It mutates neither fields
    /// nor host scroll state and does not recompute the current layout.
    pub fn update_drag(&self, current_x: f32) -> f32 {
        if !self.dragging {
            return self.drag_start_scroll;
        }

        thumb_drag_to_scroll_x(
            current_x,
            self.drag_start_x,
            self.drag_start_scroll,
            self.drag_track_left,
            self.drag_track_right,
            self.drag_thumb_len,
            self.drag_max_scroll,
        )
    }

    /// Clears dragging and selects Normal, retaining every captured drag value.
    ///
    /// This does not release actual pointer capture, change scroll or request a frame.
    pub fn end_drag(&mut self) {
        self.dragging = false;
        self.state = ScrollbarState::Normal;
    }

    /// Selects normal color for Normal and hover color for both Hovered and Pressed.
    ///
    /// Reads the supplied palette only; it changes no state or cached configuration.
    pub fn thumb_color(&self, colors: &ColorSpec) -> Color {
        match self.state {
            ScrollbarState::Normal => colors.scrollbars.thumb,
            ScrollbarState::Hovered => colors.scrollbars.thumb_hover,
            ScrollbarState::Pressed => colors.scrollbars.thumb_hover, // SPEC-096 has no active
        }
    }

    /// Tests only `content_width > viewport_width`.
    ///
    /// This does not implement host enablement, reveal/opacity or input availability.
    pub fn is_visible(&self, content_width: f32, viewport_width: f32) -> bool {
        content_width > viewport_width
    }
}

// Geometry regression coverage is in tests/rfc_hal_110_scrollbar_layout.rs.
// Test shorthand does not introduce or rename the governing SPEC's invariants.
