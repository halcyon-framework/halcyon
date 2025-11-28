//! RFC-HAL-047: Linux/Unix FreeType implementation of `NativeFontBackend`.

use crate::core::text_engine::TextMetrics;
use crate::platform::native_font_backend::{GlyphBitmap, NativeFontBackend, ShapedGlyph};
use crate::renderer::glyph_atlas::{GlyphKey, GlyphMetrics};

use freetype::bitmap::PixelMode;
use freetype::face::LoadFlag;
use freetype::{Face, Library};

/// Linux/Unix FreeType implementation of `NativeFontBackend`.
pub struct FreeTypeBackend {
    _lib: Library,
    face: Face,
    font_id: u64,
}

impl std::fmt::Debug for FreeTypeBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FreeTypeBackend")
            .field("font_id", &self.font_id)
            .finish()
    }
}

impl FreeTypeBackend {
    pub fn new() -> Self {
        let lib = Library::init().expect("FreeType: failed to init Library");

        // TODO: replace with RFC-HAL-051 font resolution
        let path = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
        let face = lib
            .new_face(path, 0)
            .unwrap_or_else(|e| panic!("FreeType: failed to load {}: {:?}", path, e));

        let font_id = Self::hash_font_name("DejaVuSans");

        Self {
            _lib: lib,
            face,
            font_id,
        }
    }

    fn hash_font_name(name: &str) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut h = DefaultHasher::new();
        name.hash(&mut h);
        h.finish()
    }
}

impl Default for FreeTypeBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeFontBackend for FreeTypeBackend {
    fn font_metrics(&mut self, font_size: f32, scale: f32) -> TextMetrics {
        let physical_size = font_size * scale;
        let char_height_26_6 = (physical_size * 64.0).round() as isize;

        self.face
            .set_char_size(0, char_height_26_6, 72, 72)
            .expect("FreeType: set_char_size failed");

        let m = self
            .face
            .size_metrics()
            .expect("FreeType: missing size metrics");

        let ascent_phys = m.ascender as f32 / 64.0;
        let descent_phys = -m.descender as f32 / 64.0; // descender is negative
        let line_height_phys = m.height as f32 / 64.0;
        let line_gap_phys = (line_height_phys - ascent_phys - descent_phys).max(0.0);

        TextMetrics {
            ascent: ascent_phys / scale,
            descent: descent_phys / scale,
            line_gap: line_gap_phys / scale,
            line_height: line_height_phys / scale,
        }
    }

    fn shape_text(
        &mut self,
        text: &str,
        font_size: f32,
        scale: f32,
    ) -> (Vec<ShapedGlyph>, TextMetrics) {
        let physical_size = font_size * scale;
        let char_height_26_6 = (physical_size * 64.0).round() as isize;

        self.face
            .set_char_size(0, char_height_26_6, 72, 72)
            .expect("FreeType: set_char_size failed");

        // Compute metrics inline (avoid redundant set_char_size via font_metrics())
        let m = self
            .face
            .size_metrics()
            .expect("FreeType: missing size metrics");

        let ascent_phys = m.ascender as f32 / 64.0;
        let descent_phys = -m.descender as f32 / 64.0;
        let line_height_phys = m.height as f32 / 64.0;
        let line_gap_phys = (line_height_phys - ascent_phys - descent_phys).max(0.0);

        let metrics = TextMetrics {
            ascent: ascent_phys / scale,
            descent: descent_phys / scale,
            line_gap: line_gap_phys / scale,
            line_height: line_height_phys / scale,
        };

        let mut shaped = Vec::with_capacity(text.len());
        let mut x_phys = 0.0_f32;

        for ch in text.chars() {
            let char_code = ch as usize;
            let glyph_index = self.face.get_char_index(char_code);

            self.face
                .load_glyph(glyph_index as u32, LoadFlag::DEFAULT)
                .ok();

            let gm = self.face.glyph().metrics();
            let advance_phys = gm.horiAdvance as f32 / 64.0;

            let key = GlyphKey::new(self.font_id, font_size, glyph_index as u32, scale);

            shaped.push(ShapedGlyph {
                key,
                x_phys,
                y_phys: 0.0,
                advance_phys,
            });

            x_phys += advance_phys;
        }

        (shaped, metrics)
    }

    fn rasterize_glyph(&mut self, key: &GlyphKey, scale: f32) -> Option<GlyphBitmap> {
        let glyph_index = key.glyph_id;
        let font_size = key.font_size_scaled as f32 / 100.0;
        let physical_size = font_size * scale;

        let char_height_26_6 = (physical_size * 64.0).round() as isize;
        self.face.set_char_size(0, char_height_26_6, 72, 72).ok()?;

        self.face.load_glyph(glyph_index, LoadFlag::RENDER).ok()?;

        let glyph = self.face.glyph();
        let bm = glyph.bitmap();

        let pixel_mode = bm.pixel_mode().ok()?;
        if pixel_mode != PixelMode::Gray {
            return None;
        }

        let width = bm.width() as u32;
        let height = bm.rows() as u32;

        if width == 0 || height == 0 {
            // space, etc. minimal bitmap
            let gm = glyph.metrics();
            let advance = gm.horiAdvance as f32 / 64.0;

            return Some(GlyphBitmap {
                key: *key,
                pixels: vec![0],
                metrics: GlyphMetrics {
                    advance,
                    bearing_x: 0.0,
                    bearing_y: 0.0,
                    width: 1,
                    height: 1,
                    ascender: 0.0,
                    descender: 0.0,
                    line_height: 0.0,
                },
            });
        }

        let pitch = bm.pitch();
        let buffer = bm.buffer();
        let stride = pitch.unsigned_abs() as usize;

        let mut pixels = vec![0u8; (width * height) as usize];

        // Handle positive pitch (top-down rows) and negative pitch (bottom-up rows)
        if pitch >= 0 {
            for y in 0..height as usize {
                let src_offset = y * stride;
                let dst_offset = y * width as usize;
                let src_slice = &buffer[src_offset..src_offset + width as usize];
                pixels[dst_offset..dst_offset + width as usize].copy_from_slice(src_slice);
            }
        } else {
            // Negative pitch: rows are stored bottom-to-top
            for y in 0..height as usize {
                let src_row = (height as usize - 1) - y;
                let src_offset = src_row * stride;
                let dst_offset = y * width as usize;
                let src_slice = &buffer[src_offset..src_offset + width as usize];
                pixels[dst_offset..dst_offset + width as usize].copy_from_slice(src_slice);
            }
        }

        let gm = glyph.metrics();
        let size = self
            .face
            .size_metrics()
            .expect("FreeType: missing size metrics");

        let advance = gm.horiAdvance as f32 / 64.0;
        let bearing_x = gm.horiBearingX as f32 / 64.0;
        let bearing_y = gm.horiBearingY as f32 / 64.0;

        let ascender = size.ascender as f32 / 64.0;
        let descender = -size.descender as f32 / 64.0;
        let line_height = size.height as f32 / 64.0;

        let metrics = GlyphMetrics {
            advance,
            bearing_x,
            bearing_y,
            width,
            height,
            ascender,
            descender,
            line_height,
        };

        Some(GlyphBitmap {
            key: *key,
            pixels,
            metrics,
        })
    }
}
