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

/// Font metrics for accurate layout calculations
#[derive(Debug, Clone, Copy)]
pub struct TextMetrics {
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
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
