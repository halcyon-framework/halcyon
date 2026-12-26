//! CPU font metrics and glyph rasterization for native backends.
//!
//! `TextShaper` selects and positions glyphs. [`NativeFontBackend`] provides
//! metrics for layout and rasterizes each requested glyph from the same face.
//!
//! During Compile, the renderer requests and checks each [`GlyphBitmap`],
//! manages atlas admission and GPU uploads, and determines whether the
//! surface's text is complete.

use crate::{
    core::text_engine::TextMetrics,
    renderer::glyph_atlas::{GlyphKey, GlyphMetrics},
};

/// Coverage format requested by a [`GlyphKey`] and returned in a [`GlyphBitmap`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlyphFormat {
    /// Single-channel grayscale coverage (R8), the current default.
    /// Each pixel occupies one byte.
    #[default]
    Grayscale,

    /// Per-channel LCD coverage packed into four bytes per pixel: red, green,
    /// blue and an unused fourth byte. The atlas consumes the RGB channels.
    /// The rasterizer and text pipeline must support the requested format.
    SubpixelRgb,
}

/// An owned CPU bitmap for one raster request.
///
/// The backend supplies matching fields. Constructing this value performs
/// no validation. Cloning it copies the pixel buffer.
#[derive(Debug, Clone)]
pub struct GlyphBitmap {
    /// The original request key, including face, glyph, size, scale, format
    /// and horizontal subpixel bin.
    pub key: GlyphKey,

    /// Bitmap width and height in pixels, bearings and horizontal advance.
    pub metrics: GlyphMetrics,

    /// Tightly packed coverage bytes: one byte per bitmap pixel for
    /// [`GlyphFormat::Grayscale`] and four for [`GlyphFormat::SubpixelRgb`].
    pub pixels: Vec<u8>,

    /// Coverage format of `pixels`. It must match `key.format`.
    pub format: GlyphFormat,
}

/// Provides layout metrics and rasterizes already shaped glyphs on the CPU.
///
/// Implementations must use the same font bytes and face identity as the
/// shaper so that each glyph ID refers to the same glyph in both operations.
pub trait NativeFontBackend {
    /// Tries to create a backend for a face from the font manager's admitted
    /// immutable bytes and matching font ID during bootstrap.
    ///
    /// This constructor is available to `Sized` implementations. The default
    /// returns `None` without creating a resource.
    fn from_font_data(_data: std::sync::Arc<Vec<u8>>, _font_id: u64) -> Option<Self>
    where
        Self: Sized,
    {
        None
    }

    /// Returns layout metrics in logical pixels. `font_size` is also in logical
    /// pixels, and `scale` maps logical pixels to physical pixels.
    fn font_metrics(&mut self, font_size: f32, scale: f32) -> TextMetrics;

    /// Rasterizes the shaped glyph at the supplied scale and returns an owned
    /// bitmap for renderer validation, or `None` if rasterization is unavailable.
    /// A valid bitmap must match the requested key and format.
    ///
    /// For a nonzero glyph ID with no ink, return `Some` with both bitmap
    /// dimensions zero and an empty pixel buffer (HAL360). A positive-sized
    /// bitmap filled with zeros does not establish a no-ink result. The
    /// renderer handles glyph ID zero separately as a missing glyph.
    ///
    /// Returning `Some` alone does not establish atlas admission, complete
    /// text realization, submission or presentation.
    fn rasterize_glyph(&mut self, key: &GlyphKey, scale: f32) -> Option<GlyphBitmap>;
}
