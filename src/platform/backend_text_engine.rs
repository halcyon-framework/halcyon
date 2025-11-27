//! RFC-HAL-047: BackendTextEngine<B> adapter.
//!
//! Wraps any `NativeFontBackend` to implement the existing `TextEngine` trait.
//! Widgets and layout code continue using `TextEngine` unchanged.

use crate::core::scene::{Color, SceneBuilder};
use crate::core::text_engine::{Glyph, GlyphRun, TextEngine, TextMetrics};
use crate::platform::native_font_backend::NativeFontBackend;
use crate::utils::math::Point;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// Cache key for shaped text results.
#[derive(Clone)]
struct ShapeKey {
    text: String,
    font_size_bits: u32,
}

impl PartialEq for ShapeKey {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text && self.font_size_bits == other.font_size_bits
    }
}

impl Eq for ShapeKey {}

impl Hash for ShapeKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.text.hash(state);
        self.font_size_bits.hash(state);
    }
}

impl ShapeKey {
    fn new(text: &str, font_size: f32) -> Self {
        Self {
            text: text.to_string(),
            font_size_bits: font_size.to_bits(),
        }
    }
}

/// Cached shaping result.
struct ShapeCacheEntry {
    run: GlyphRun,
    metrics: TextMetrics,
}

/// Adapter that implements `TextEngine` by delegating to a `NativeFontBackend`.
///
/// This allows widgets and layout code to continue using the `TextEngine` trait
/// while the underlying shaping/rasterization is handled by native backends.
pub struct BackendTextEngine<B: NativeFontBackend> {
    backend: B,
    shape_cache: HashMap<ShapeKey, ShapeCacheEntry>,
    /// Current scale factor (logical → physical).
    /// Default 1.0, updated by renderer when known.
    scale: f32,
}

impl<B: NativeFontBackend> BackendTextEngine<B> {
    /// Create a new BackendTextEngine wrapping the given backend.
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            shape_cache: HashMap::new(),
            scale: 1.0,
        }
    }

    /// Set the scale factor for shaping.
    ///
    /// Called by the renderer when scale factor changes.
    pub fn set_scale(&mut self, scale: f32) {
        if (self.scale - scale).abs() > 0.001 {
            // Scale changed - invalidate cache
            self.shape_cache.clear();
            self.scale = scale;
        }
    }

    /// Get the current scale factor.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Get mutable access to the underlying backend.
    ///
    /// Needed for renderer to call `rasterize_glyph`.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Get immutable access to the underlying backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Internal shaping - all shaping goes through here.
    fn shape_internal(&mut self, text: &str, font_size: f32) -> (GlyphRun, TextMetrics) {
        let key = ShapeKey::new(text, font_size);

        // Check cache
        if let Some(entry) = self.shape_cache.get(&key) {
            return (entry.run.clone(), entry.metrics);
        }

        // Shape via backend
        let (shaped_glyphs, metrics) = self.backend.shape_text(text, font_size, self.scale);

        // Convert ShapedGlyph to Glyph (logical coordinates)
        let glyphs: Vec<Glyph> = shaped_glyphs
            .iter()
            .map(|sg| Glyph {
                id: sg.key.glyph_id,
                x: sg.x_phys / self.scale,
                y: sg.y_phys / self.scale,
                advance: sg.advance_phys / self.scale,
            })
            .collect();

        // Compute dimensions
        let width = shaped_glyphs.iter().map(|g| g.advance_phys).sum::<f32>() / self.scale;
        let height = metrics.line_height;

        let run = GlyphRun {
            glyphs,
            width,
            height,
            text: text.to_string(),
            font_size,
        };

        // Cache
        let entry = ShapeCacheEntry {
            run: run.clone(),
            metrics,
        };
        self.shape_cache.insert(key, entry);

        (run, metrics)
    }
}

impl<B: NativeFontBackend> TextEngine for BackendTextEngine<B> {
    fn measure(&mut self, text: &str, font_size: f32) -> (f32, f32) {
        let (run, _) = self.shape_internal(text, font_size);
        (run.width, run.height)
    }

    fn metrics(&mut self, _text: &str, font_size: f32) -> TextMetrics {
        self.backend.font_metrics(font_size, self.scale)
    }

    fn shape(&mut self, text: &str, font_size: f32) -> GlyphRun {
        let (run, _) = self.shape_internal(text, font_size);
        run
    }

    fn draw(&mut self, run: &GlyphRun, x: f32, y: f32, color: Color, builder: &mut SceneBuilder) {
        // Push text node to scene builder (same as current implementation)
        builder.push_text(Point::new(x, y), run.text.clone(), run.font_size, color, 0);
    }
}
