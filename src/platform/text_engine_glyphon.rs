use crate::core::scene::{Color, SceneBuilder};
use crate::core::text_engine::{Glyph, GlyphRun, TextEngine, TextMetrics};
use crate::utils::math::Point;
use glyphon::{Attrs, Buffer, FontSystem, Metrics, Shaping, SwashCache};

/// Glyphon-based text engine implementation
pub struct GlyphonTextEngine {
    font_system: FontSystem,
    swash_cache: SwashCache,
}

impl GlyphonTextEngine {
    pub fn new() -> Self {
        Self {
            font_system: FontSystem::new(),
            swash_cache: SwashCache::new(),
        }
    }
}

impl Default for GlyphonTextEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TextEngine for GlyphonTextEngine {
    fn measure(&mut self, text: &str, font_size: f32) -> (f32, f32) {
        // RFC-HAL-006: Use actual font metrics for line height
        let line_height = font_size * 1.2; // glyphon default line height ratio
        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(font_size, line_height));
        buffer.set_text(
            &mut self.font_system,
            text,
            &Attrs::new(),
            Shaping::Advanced,
        );
        buffer.shape_until_scroll(&mut self.font_system, false);

        // Calculate width from layout runs
        let width = buffer
            .layout_runs()
            .map(|run| run.line_w)
            .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap_or(0.0);

        // RFC-HAL-006: Height from actual line count and configured line height
        let height = buffer.lines.len() as f32 * line_height;

        (width, height)
    }

    fn metrics(&mut self, _text: &str, font_size: f32) -> TextMetrics {
        // RFC-HAL-006: Deterministic metrics from font size
        // glyphon uses font_size for ascent, line_height for total height
        // Standard ratio: line_height = font_size * 1.2
        let line_height = font_size * 1.2;
        // Ascent is distance from baseline to top (approximately font_size * 0.8)
        let ascent = font_size * 0.8;
        // Descent is distance from baseline to bottom
        let descent = line_height - ascent;

        TextMetrics {
            ascent,
            descent,
            line_height,
        }
    }

    fn shape(&mut self, text: &str, font_size: f32) -> GlyphRun {
        // RFC-HAL-006: Use consistent line height
        let line_height = font_size * 1.2;
        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(font_size, line_height));
        buffer.set_text(
            &mut self.font_system,
            text,
            &Attrs::new(),
            Shaping::Advanced,
        );
        buffer.shape_until_scroll(&mut self.font_system, false);

        let mut glyphs = Vec::new();
        let mut max_width = 0.0f32;
        let mut total_height = 0.0f32;

        for run in buffer.layout_runs() {
            max_width = max_width.max(run.line_w);
            // RFC-HAL-006: Use configured line height, not magic number
            total_height += line_height;

            for glyph in run.glyphs.iter() {
                glyphs.push(Glyph {
                    id: glyph.glyph_id as u32,
                    x: glyph.x,
                    y: glyph.y,
                    advance: glyph.w,
                });
            }
        }

        GlyphRun {
            glyphs,
            width: max_width,
            height: total_height,
            text: text.to_string(),
            font_size,
        }
    }

    fn draw(&mut self, run: &GlyphRun, x: f32, y: f32, color: Color, builder: &mut SceneBuilder) {
        // For now, we'll use a simple text rendering approach
        // The actual glyph-level rendering will be implemented when we extend the renderer

        // Push a text node to the scene builder
        builder.push_text(Point::new(x, y), run.text.clone(), run.font_size, color, 0);
    }
}
