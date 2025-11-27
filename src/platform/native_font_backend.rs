//! RFC-HAL-047: Native text backend trait and shared types.
//!
//! Platform-agnostic interface used by the renderer and platform-specific
//! implementations (DirectWrite, CoreText, FreeType).

use crate::core::text_engine::TextMetrics;
use crate::renderer::glyph_atlas::{GlyphKey, GlyphMetrics};

/// Shaped glyph positioned in physical pixel coordinates.
///
/// Coordinates are pre-multiplied by `scale` (logical → physical) and
/// expressed relative to the text run origin on the baseline.
#[derive(Debug, Clone)]
pub struct ShapedGlyph {
    /// Glyph identity and cache key for the atlas.
    pub key: GlyphKey,

    /// Glyph origin in PHYSICAL pixels, relative to the baseline origin.
    pub x_phys: f32,
    pub y_phys: f32,

    /// Advance to the next glyph in PHYSICAL pixels.
    pub advance_phys: f32,
}

/// Rasterized glyph bitmap produced by a native backend.
///
/// Pixels are a tightly packed R8 alpha buffer (width * height bytes),
/// ready to be uploaded into the glyph atlas.
#[derive(Debug, Clone)]
pub struct GlyphBitmap {
    pub key: GlyphKey,
    pub metrics: GlyphMetrics,
    pub pixels: Vec<u8>,
}

/// Platform-agnostic interface for shaping and rasterization.
///
/// - `font_size` is in logical pixels.
/// - `scale` converts logical → physical (OS scale factor).
/// - All positions returned from `shape_text` are in physical pixels.
pub trait NativeFontBackend {
    /// Shape a UTF-8 string into positioned glyphs plus logical metrics.
    fn shape_text(
        &mut self,
        text: &str,
        font_size: f32,
        scale: f32,
    ) -> (Vec<ShapedGlyph>, TextMetrics);

    /// Return font metrics for the given size.
    ///
    /// Must NOT shape any text internally.
    fn font_metrics(&mut self, font_size: f32, scale: f32) -> TextMetrics;

    /// Rasterize a single glyph into an R8 bitmap.
    ///
    /// Implementations must honor the same scaling scheme used to create
    /// the `GlyphKey` during shaping.
    fn rasterize_glyph(&mut self, key: &GlyphKey, scale: f32) -> Option<GlyphBitmap>;
}
