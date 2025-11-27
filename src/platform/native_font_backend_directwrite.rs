//! RFC-HAL-047: Windows DirectWrite implementation of `NativeFontBackend`.
//!
//! This is the skeleton. COM binding and actual shaping/rasterization will be
//! added in the next steps of RFC-HAL-047.

use crate::core::text_engine::TextMetrics;
use crate::platform::native_font_backend::{GlyphBitmap, NativeFontBackend, ShapedGlyph};
use crate::renderer::glyph_atlas::GlyphKey;
use std::marker::PhantomData;

/// Windows DirectWrite implementation of `NativeFontBackend`.
///
/// This is the skeleton. COM binding and actual shaping/rasterization will be
/// added in the next steps of RFC-HAL-047.
#[derive(Debug)]
pub struct DirectWriteBackend {
    // Placeholder for future DirectWrite COM objects (factory, font collection, etc.)
    _marker: PhantomData<()>,
}

impl DirectWriteBackend {
    /// Create a new DirectWrite backend instance.
    ///
    /// Real initialization (DWrite factory, font collection, etc.) will be wired later.
    pub fn new() -> Self {
        Self {
            _marker: PhantomData,
        }
    }
}

impl Default for DirectWriteBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeFontBackend for DirectWriteBackend {
    fn shape_text(
        &mut self,
        _text: &str,
        _font_size: f32,
        _scale: f32,
    ) -> (Vec<ShapedGlyph>, TextMetrics) {
        unimplemented!("DirectWriteBackend::shape_text is not implemented yet (RFC-HAL-047)");
    }

    fn font_metrics(&mut self, _font_size: f32, _scale: f32) -> TextMetrics {
        unimplemented!("DirectWriteBackend::font_metrics is not implemented yet (RFC-HAL-047)");
    }

    fn rasterize_glyph(&mut self, _key: &GlyphKey, _scale: f32) -> Option<GlyphBitmap> {
        unimplemented!("DirectWriteBackend::rasterize_glyph is not implemented yet (RFC-HAL-047)");
    }
}
