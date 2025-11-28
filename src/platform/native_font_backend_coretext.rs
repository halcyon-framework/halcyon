//! RFC-HAL-047: macOS CoreText implementation of `NativeFontBackend`.
//!
//! Phase 1: Simple glyph mapping + correct metrics + correct rasterization.
//! Uses core-text crate for safe CoreText bindings.

use crate::core::text_engine::TextMetrics;
use crate::platform::native_font_backend::{GlyphBitmap, NativeFontBackend, ShapedGlyph};
use crate::renderer::glyph_atlas::{GlyphKey, GlyphMetrics};

use core_foundation::base::TCFType;
use core_graphics::context::CGContext;
use core_graphics::font::CGGlyph;
use core_graphics::geometry::{CGPoint, CGSize};
use core_text::font::{CTFont, CTFontRef, kCTFontSystemFontType, new_from_name};
use core_text::font_descriptor::kCTFontOrientationHorizontal;
use foreign_types::ForeignTypeRef;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

// FFI declarations for CoreText functions not properly exposed by core-text crate
unsafe extern "C" {
    fn CTFontDrawGlyphs(
        font: CTFontRef,
        glyphs: *const CGGlyph,
        positions: *const CGPoint,
        count: usize,
        context: *mut std::ffi::c_void,
    );

    fn CTFontCreateUIFontForLanguage(
        ui_type: u32,
        size: f64,
        language: *const std::ffi::c_void,
    ) -> CTFontRef;
}

/// macOS CoreText implementation of `NativeFontBackend`.
#[derive(Debug)]
pub struct CoreTextBackend {
    font_id: u64,
}

impl CoreTextBackend {
    pub fn new() -> Self {
        Self {
            font_id: Self::hash_font_name("system-ui"),
        }
    }

    fn hash_font_name(name: &str) -> u64 {
        let mut h = DefaultHasher::new();
        name.hash(&mut h);
        h.finish()
    }

    fn create_font(&self, font_size: f32) -> CTFont {
        // Use macOS system UI font via proper CoreText API (with fallback)
        unsafe {
            let font_ref = CTFontCreateUIFontForLanguage(
                kCTFontSystemFontType,
                font_size as f64,
                std::ptr::null(),
            );
            if font_ref.is_null() {
                // Fallback to Helvetica Neue if system font unavailable
                new_from_name("Helvetica Neue", font_size as f64).unwrap_or_else(|_| {
                    new_from_name("Helvetica", font_size as f64).expect("No fallback font")
                })
            } else {
                CTFont::wrap_under_create_rule(font_ref)
            }
        }
    }
}

impl Default for CoreTextBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeFontBackend for CoreTextBackend {
    fn shape_text(
        &mut self,
        text: &str,
        font_size: f32,
        scale: f32,
    ) -> (Vec<ShapedGlyph>, TextMetrics) {
        let font = self.create_font(font_size);

        // Get font metrics in logical units (CoreText already scaled by font size)
        let ascent = font.ascent() as f32;
        let descent = font.descent() as f32;
        let leading = font.leading() as f32;
        let line_height = ascent + descent + leading;

        // Logical metrics (preserve fractional values)
        let metrics = TextMetrics {
            ascent,
            descent,
            line_gap: leading,
            line_height,
        };

        if text.is_empty() {
            return (Vec::new(), metrics);
        }

        let mut shaped = Vec::with_capacity(text.len());
        let mut pen_x = 0.0_f32;

        // Convert text to UTF-16 for CoreText
        let utf16: Vec<u16> = text.encode_utf16().collect();
        let mut glyphs: Vec<CGGlyph> = vec![0; utf16.len()];

        // Get glyph indices for characters (unsafe in core-text 21.0.0)
        unsafe {
            font.get_glyphs_for_characters(
                utf16.as_ptr(),
                glyphs.as_mut_ptr(),
                utf16.len() as isize,
            );
        }

        // Get advances for glyphs (unsafe in core-text 21.0.0)
        let mut advances = vec![CGSize::new(0.0, 0.0); glyphs.len()];
        unsafe {
            font.get_advances_for_glyphs(
                kCTFontOrientationHorizontal,
                glyphs.as_ptr(),
                advances.as_mut_ptr(),
                glyphs.len() as isize,
            );
        }

        // Build shaped glyphs
        for (i, &glyph_id) in glyphs.iter().enumerate() {
            let advance = advances[i].width as f32;

            let key = GlyphKey::new(self.font_id, font_size, glyph_id as u32, scale);

            shaped.push(ShapedGlyph {
                key,
                x_phys: pen_x * scale,
                y_phys: 0.0, // Baseline
                advance_phys: advance * scale,
            });

            pen_x += advance;
        }

        (shaped, metrics)
    }

    fn font_metrics(&mut self, font_size: f32, _scale: f32) -> TextMetrics {
        let font = self.create_font(font_size);

        // Raw CoreText metrics (logical units, fractional allowed)
        let ascent = font.ascent() as f32;
        let descent = font.descent() as f32;
        let leading = font.leading() as f32;
        let line_height = ascent + descent + leading;

        TextMetrics {
            ascent,
            descent,
            line_gap: leading,
            line_height,
        }
    }

    fn rasterize_glyph(&mut self, key: &GlyphKey, scale: f32) -> Option<GlyphBitmap> {
        let font_size = key.font_size_scaled as f32 / 100.0;
        let physical_size = font_size * scale;
        let font = self.create_font(physical_size);

        let glyph_id = key.glyph_id as CGGlyph;
        let glyphs: [CGGlyph; 1] = [glyph_id];

        // Get font metrics (constant per size, not per glyph)
        let ascent = font.ascent() as f32;
        let descent = font.descent() as f32;
        let leading = font.leading() as f32;
        let line_height = ascent + descent + leading;

        // Baseline-box dimensions: ascent above baseline, descent below
        let ascent_px = ascent.ceil().max(0.0);
        let descent_px = descent.ceil().max(0.0);

        // Get glyph bounding rect (only used for width/bearing_x now)
        let rect = font.get_bounding_rects_for_glyphs(kCTFontOrientationHorizontal, &glyphs);

        // Get advance (unsafe in core-text 21.0.0)
        let mut advances = [CGSize::new(0.0, 0.0)];
        unsafe {
            font.get_advances_for_glyphs(
                kCTFontOrientationHorizontal,
                glyphs.as_ptr(),
                advances.as_mut_ptr(),
                1,
            );
        }

        let advance = advances[0].width as f32;

        // Empty glyph check
        if rect.size.width <= 0.0 || rect.size.height <= 0.0 || glyph_id == 0 {
            let metrics = GlyphMetrics {
                advance,
                bearing_x: 0.0,
                bearing_y: ascent_px,
                width: 1,
                height: (ascent_px + descent_px) as u32 + 2,
                ascender: ascent,
                descender: descent,
                line_height,
            };
            return Some(GlyphBitmap {
                key: *key,
                metrics,
                pixels: vec![0],
            });
        }

        // bearing_x from bounding box (horizontal alignment is fine)
        let bearing_x = rect.origin.x as f32;

        // bearing_y = distance from baseline to top of bitmap = ascent_px
        // This is CONSTANT per font size, not per glyph
        let bearing_y = ascent_px;

        // Bitmap dimensions: baseline-box + padding
        let width = (rect.size.width.ceil() as u32).max(1) + 2;
        let height = (ascent_px + descent_px) as u32 + 2;

        // Create CGContext for rasterization
        let color_space = core_graphics::color_space::CGColorSpace::create_device_gray();
        let mut context = CGContext::create_bitmap_context(
            None,
            width as usize,
            height as usize,
            8,
            width as usize,
            &color_space,
            core_graphics::base::kCGImageAlphaNone,
        );

        // Set up context for drawing
        context.set_allows_antialiasing(true);
        context.set_should_antialias(true);
        context.set_gray_fill_color(1.0, 1.0);

        // Position glyph by baseline, not bounding box
        let draw_x = -bearing_x + 1.0;
        // Baseline inside bitmap: bottom padding (1) + descent_px
        // In CG coords (Y up), this leaves room for descenders below
        let baseline_y = 1.0 + descent_px;

        // Draw glyph using FFI (core-text 21.0.0 draw_glyphs has CGContext version mismatch)
        let position = CGPoint::new(draw_x as f64, baseline_y as f64);
        let ct_font_ref: CTFontRef = font.as_concrete_TypeRef();
        unsafe {
            CTFontDrawGlyphs(
                ct_font_ref,
                glyphs.as_ptr(),
                &position,
                1,
                context.as_ptr() as *mut std::ffi::c_void,
            );
        }

        // Extract pixel data
        let data = context.data();
        let pixels: Vec<u8> = unsafe {
            std::slice::from_raw_parts(data.as_ptr(), (width * height) as usize).to_vec()
        };

        let metrics = GlyphMetrics {
            advance,
            bearing_x,
            bearing_y,
            width,
            height,
            ascender: ascent,
            descender: descent,
            line_height,
        };

        Some(GlyphBitmap {
            key: *key,
            metrics,
            pixels,
        })
    }
}
