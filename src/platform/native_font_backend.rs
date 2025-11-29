//! RFC-HAL-047 + RFC-HAL-065: Native text backend trait and shared types.
//!
//! Platform-agnostic interface used by the renderer and platform-specific
//! implementations (DirectWrite, CoreText, FreeType).
//!
//! Per RFC-HAL-065, backends perform RASTERIZATION ONLY.
//! All text shaping is handled by TextShaper (rustybuzz).

use crate::core::text_engine::TextMetrics;
use crate::renderer::glyph_atlas::{GlyphKey, GlyphMetrics};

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

/// Platform-agnostic interface for font metrics and glyph rasterization.
///
/// Per RFC-HAL-065, backends no longer perform text shaping.
/// All shaping is done by TextShaper (rustybuzz) before calling rasterize_glyph.
///
/// - `font_size` is in logical pixels.
/// - `scale` converts logical → physical (OS scale factor).
pub trait NativeFontBackend {
    /// Return font metrics for the given size.
    fn font_metrics(&mut self, font_size: f32, scale: f32) -> TextMetrics;

    /// Rasterize a single glyph into an R8 bitmap.
    ///
    /// The glyph_id in the GlyphKey comes from TextShaper output.
    /// Implementations must use the same font that was used for shaping.
    fn rasterize_glyph(&mut self, key: &GlyphKey, scale: f32) -> Option<GlyphBitmap>;
}
