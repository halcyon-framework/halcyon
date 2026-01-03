use crate::core::math::RectF;
use crate::core::scene::{Color, SceneBuilder};
use crate::core::text_shaper::TextShaper;

/// A single shaped glyph with position information
#[derive(Debug, Clone)]
pub struct Glyph {
    /// Glyph ID from the font
    pub id: u32,
    /// X position relative to text origin
    pub x: f32,
    /// Y position relative to text origin
    pub y: f32,
    /// Horizontal advance to next glyph
    pub advance: f32,
}

/// A shaped run of glyphs ready for rendering
#[derive(Debug, Clone)]
pub struct GlyphRun {
    /// Shaped glyphs in logical order
    pub glyphs: Vec<Glyph>,
    /// Total width of the text run
    pub width: f32,
    /// Total height of the text run
    pub height: f32,
    /// Original text (needed for rendering)
    pub text: String,
    /// Font size used for shaping
    pub font_size: f32,
    /// Ascent from baseline (positive, upward)
    pub ascent: f32,
    /// Descent from baseline (positive, downward)
    pub descent: f32,
}

// =============================================================================
// TEXT PLACEMENT INVARIANTS (Engine-Grade)
// =============================================================================
//
// INVARIANT 1: Single Semantic Meaning
//   `draw(run, x, y)` always interprets `y` as TOP OF TEXT BOX.
//   The renderer is solely responsible for baseline placement.
//   Callers MUST NEVER add ascent/descent manually.
//
// INVARIANT 2: Forbidden Naming
//   Variables named `baseline_y` are FORBIDDEN at widget call sites.
//   Use: `text_top_y`, `line_top_y`, or the helper function below.
//   Baseline is an internal renderer concern only.
//
// INVARIANT 3: Centralized Helper
//   Use `text_top_y_in_rect()` for vertical centering.
//   No widget should compute this manually.
//
// INVARIANT 4: Debug Detection
//   In debug builds, misuse will be caught by code review and grep audits.
//   Pattern to detect: `run.ascent` used near `draw()` calls.
//
// =============================================================================

/// Compute text top Y for vertical centering within a rectangle.
///
/// # Invariant
/// This is the CANONICAL helper for computing text Y coordinates.
/// The returned value is the **top-left origin** Y for `TextEngine::draw()`.
///
/// # Usage
/// ```ignore
/// let text_y = text_top_y_in_rect(&rect, &run);
/// cx.text_engine.draw(&run, x, text_y, color, scene);
/// ```
///
/// # FORBIDDEN
/// - Adding `run.ascent` to the result
/// - Adding `run.descent` to the result
/// - Manual baseline calculations at call sites
#[inline]
pub fn text_top_y_in_rect(rect: &RectF, run: &GlyphRun) -> f32 {
    rect.y + (rect.height - run.height) / 2.0
}

/// Compute text top Y for vertical centering given explicit coordinates.
///
/// Use this when you have Y and height values but not a full RectF.
#[inline]
pub fn text_top_y_centered(container_y: f32, container_height: f32, text_height: f32) -> f32 {
    container_y + (container_height - text_height) / 2.0
}

/// Font metrics for accurate layout calculations.
///
/// # INVARIANT: All values are in PHYSICAL PIXELS
///
/// - `ascent`, `descent`, `line_gap`, `line_height` are physical px
/// - NO logical/DIP units past font backend
/// - Backends compute: `font_size * scale` then return raw metrics
/// - Layout math assumes physical px only
/// - macOS CoreText visual output = reference standard
#[derive(Debug, Clone, Copy)]
pub struct TextMetrics {
    /// Distance from baseline to top of tallest glyph (physical px, positive)
    pub ascent: f32,
    /// Distance from baseline to bottom of lowest descender (physical px, positive)
    pub descent: f32,
    /// Additional spacing between lines (physical px)
    pub line_gap: f32,
    /// Total line height: ascent + descent + line_gap (physical px)
    pub line_height: f32,
}

/// Core text rendering abstraction
/// Backends can implement this for different text engines (glyphon, cosmic-text, etc.)
pub trait TextEngine {
    /// Measure text dimensions without full shaping
    /// Returns (width, height) in logical pixels
    fn measure(&mut self, text: &str, font_size: f32) -> (f32, f32);

    /// Get font metrics for accurate layout calculations
    /// Returns ascent, descent, and line_height in logical pixels
    fn metrics(&mut self, text: &str, font_size: f32) -> TextMetrics;

    /// Get font-global metrics independent of text content.
    /// Returns consistent ascent/descent/line_height for any font size.
    /// Use this for layout calculations where metrics must not vary with text content.
    fn font_metrics(&mut self, font_size: f32) -> TextMetrics {
        // Default implementation delegates to metrics with empty string
        self.metrics("", font_size)
    }

    /// Shape text into positioned glyphs
    /// Performs full layout, BiDi, shaping, etc.
    fn shape(&mut self, text: &str, font_size: f32) -> GlyphRun;

    /// Draw a shaped glyph run into the scene graph
    /// x, y specify the top-left origin position (not baseline).
    /// Baseline-origin semantics will be introduced in the typography overhaul.
    fn draw(&mut self, run: &GlyphRun, x: f32, y: f32, color: Color, builder: &mut SceneBuilder);

    /// Optional access to the underlying TextShaper implementation.
    ///
    /// Default is None. Engines that own a shaper (like FontManagerTextEngine)
    /// override this to expose their shaper for paragraph layout.
    fn shaper(&self) -> Option<&TextShaper> {
        None
    }
}
