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
        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(font_size, font_size));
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

        // Approximate height based on line count and font size
        let height = buffer.lines.len() as f32 * font_size * 1.2;

        (width, height)
    }

    fn metrics(&mut self, _text: &str, font_size: f32) -> TextMetrics {
        // Glyphon Metrics uses font_size for both line_height and font_size
        // Standard text metrics: ascent + descent = line_height
        // For most fonts: ascent ≈ 0.8 * line_height, descent ≈ 0.2 * line_height
        let line_height = font_size * 1.2; // Standard line height
        let ascent = font_size; // From baseline to top
        let descent = line_height - ascent; // From baseline to bottom

        TextMetrics {
            ascent,
            descent,
            line_height,
        }
    }

    fn shape(&mut self, text: &str, font_size: f32) -> GlyphRun {
        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(font_size, font_size));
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
            total_height += font_size * 1.2;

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
