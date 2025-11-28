//! RFC-HAL-047: Windows DirectWrite implementation of `NativeFontBackend`.
//!
//! Phase 1: Simple glyph mapping + correct metrics + correct rasterization.
//! Uses dwrote crate (0.11.5) for safe DirectWrite bindings.
//! No raw COM code, no hinting, no kerning, no ligatures.

use crate::core::text_engine::TextMetrics;
use crate::platform::native_font_backend::{GlyphBitmap, NativeFontBackend, ShapedGlyph};
use crate::renderer::glyph_atlas::{GlyphKey, GlyphMetrics};

use dwrote::{
    DWRITE_MEASURING_MODE_NATURAL, Font, FontCollection, FontFace, FontMetrics, FontStretch,
    FontStyle, FontWeight, GdiInterop, GlyphOffset, RenderingParams,
};

/// Windows DirectWrite implementation of `NativeFontBackend`.
pub struct DirectWriteBackend {
    font_face: Option<FontFace>,
    gdi_interop: GdiInterop,
    rendering_params: RenderingParams,
    font_id: u64,
}

impl std::fmt::Debug for DirectWriteBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DirectWriteBackend")
            .field("font_id", &self.font_id)
            .field("has_font", &self.font_face.is_some())
            .finish()
    }
}

// Helper functions to extract fields from FontMetrics enum (dwrote 0.11.5)
fn get_design_units_per_em(m: &FontMetrics) -> u16 {
    match m {
        FontMetrics::Metrics0(m) => m.designUnitsPerEm,
        FontMetrics::Metrics1(m) => m.designUnitsPerEm,
    }
}

fn get_ascent(m: &FontMetrics) -> u16 {
    match m {
        FontMetrics::Metrics0(m) => m.ascent,
        FontMetrics::Metrics1(m) => m.ascent,
    }
}

fn get_descent(m: &FontMetrics) -> u16 {
    match m {
        FontMetrics::Metrics0(m) => m.descent,
        FontMetrics::Metrics1(m) => m.descent,
    }
}

fn get_line_gap(m: &FontMetrics) -> i16 {
    match m {
        FontMetrics::Metrics0(m) => m.lineGap,
        FontMetrics::Metrics1(m) => m.lineGap,
    }
}

impl DirectWriteBackend {
    pub fn new() -> Self {
        let font_collection = FontCollection::system();
        let gdi_interop = GdiInterop::create();
        let rendering_params = RenderingParams::create_for_primary_monitor();

        // Try Inter first, fall back to Segoe UI
        let (font, font_id) = Self::load_font(&font_collection, "Inter")
            .or_else(|| Self::load_font(&font_collection, "Segoe UI"))
            .unwrap_or((None, 0));

        let font_face = font.map(|f| f.create_font_face());

        Self {
            font_face,
            gdi_interop,
            rendering_params,
            font_id,
        }
    }

    fn load_font(collection: &FontCollection, name: &str) -> Option<(Option<Font>, u64)> {
        let family = collection.font_family_by_name(name).ok()??;
        let font = family
            .first_matching_font(FontWeight::Regular, FontStretch::Normal, FontStyle::Normal)
            .ok()?;
        Some((Some(font), Self::hash_font_name(name)))
    }

    fn hash_font_name(name: &str) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut h = DefaultHasher::new();
        name.hash(&mut h);
        h.finish()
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
        text: &str,
        font_size: f32,
        scale: f32,
    ) -> (Vec<ShapedGlyph>, TextMetrics) {
        let Some(face) = self.font_face.as_ref() else {
            return (
                Vec::new(),
                TextMetrics {
                    ascent: 0.0,
                    descent: 0.0,
                    line_gap: 0.0,
                    line_height: 0.0,
                },
            );
        };

        let fm = face.metrics();
        let design_units_per_em = get_design_units_per_em(&fm) as f32;
        let physical_size = font_size * scale;
        let unit_scale = physical_size / design_units_per_em;

        // Metrics from FontFace::metrics() directly
        let ascent_phys = get_ascent(&fm) as f32 * unit_scale;
        let descent_phys = get_descent(&fm) as f32 * unit_scale;
        let line_gap_phys = get_line_gap(&fm) as f32 * unit_scale;
        let line_height_phys = ascent_phys + descent_phys + line_gap_phys;

        // Logical metrics = divide by scale
        let metrics = TextMetrics {
            ascent: ascent_phys / scale,
            descent: descent_phys / scale,
            line_gap: line_gap_phys / scale,
            line_height: line_height_phys / scale,
        };

        let mut shaped = Vec::with_capacity(text.len());
        let mut x_phys = 0.0_f32;

        // Simple glyph mapping: codepoint -> glyph index -> advance
        for ch in text.chars() {
            let codepoint = ch as u32;

            // FontFace::glyph_indices(&[u32]) -> Result<Vec<u16>, i32>
            let glyph_index = face
                .glyph_indices(&[codepoint])
                .ok()
                .and_then(|v| v.first().copied())
                .unwrap_or(0);

            // FontFace::design_glyph_metrics(&[u16], false) -> Result<Vec<DWRITE_GLYPH_METRICS>, i32>
            let advance_phys = face
                .design_glyph_metrics(&[glyph_index], false)
                .ok()
                .and_then(|v| v.first().map(|gm| gm.advanceWidth as f32 * unit_scale))
                .unwrap_or(0.0);

            let key = GlyphKey::new(self.font_id, font_size, glyph_index as u32, scale);

            shaped.push(ShapedGlyph {
                key,
                x_phys,
                y_phys: 0.0, // Baseline
                advance_phys,
            });

            x_phys += advance_phys;
        }

        (shaped, metrics)
    }

    fn font_metrics(&mut self, font_size: f32, scale: f32) -> TextMetrics {
        let Some(face) = self.font_face.as_ref() else {
            return TextMetrics {
                ascent: 0.0,
                descent: 0.0,
                line_gap: 0.0,
                line_height: 0.0,
            };
        };

        let fm = face.metrics();
        let design_units_per_em = get_design_units_per_em(&fm) as f32;
        let physical_size = font_size * scale;
        let unit_scale = physical_size / design_units_per_em;

        // Metrics from FontFace::metrics() directly
        let ascent_phys = get_ascent(&fm) as f32 * unit_scale;
        let descent_phys = get_descent(&fm) as f32 * unit_scale;
        let line_gap_phys = get_line_gap(&fm) as f32 * unit_scale;
        let line_height_phys = ascent_phys + descent_phys + line_gap_phys;

        // Logical metrics = divide by scale
        TextMetrics {
            ascent: ascent_phys / scale,
            descent: descent_phys / scale,
            line_gap: line_gap_phys / scale,
            line_height: line_height_phys / scale,
        }
    }

    fn rasterize_glyph(&mut self, key: &GlyphKey, scale: f32) -> Option<GlyphBitmap> {
        let face = self.font_face.as_ref()?;
        let glyph_index = key.glyph_id as u16;
        let font_size = key.font_size_scaled as f32 / 100.0;
        let physical_size = font_size * scale;

        let fm = face.metrics();
        let design_units_per_em = get_design_units_per_em(&fm) as f32;
        let unit_scale = physical_size / design_units_per_em;

        // Get glyph metrics via design_glyph_metrics
        let glyph_metrics = face.design_glyph_metrics(&[glyph_index], false).ok()?;
        let gm = glyph_metrics.first()?;

        // Black-box size calculation:
        // - Width: advanceWidth - leftSideBearing - rightSideBearing
        // - Height: use font ascent + descent (glyph vertical metrics are unreliable)
        let bb_width =
            (gm.advanceWidth as i32 - gm.leftSideBearing - gm.rightSideBearing) as f32 * unit_scale;
        let bb_height = (get_ascent(&fm) + get_descent(&fm)) as f32 * unit_scale;

        // Empty glyph (space, etc.)
        if glyph_index == 0 || bb_width <= 0.0 || bb_height <= 0.0 {
            let advance = gm.advanceWidth as f32 * unit_scale;
            return Some(GlyphBitmap {
                key: *key,
                pixels: vec![0],
                metrics: GlyphMetrics {
                    advance,
                    bearing_x: 0.0,
                    bearing_y: 0.0,
                    width: 1,
                    height: 1,
                    ascender: get_ascent(&fm) as f32 * unit_scale,
                    descender: get_descent(&fm) as f32 * unit_scale,
                    line_height: (get_ascent(&fm) as f32
                        + get_descent(&fm) as f32
                        + get_line_gap(&fm) as f32)
                        * unit_scale,
                },
            });
        }

        // Bitmap size with 1px padding
        let width = bb_width.ceil() as u32 + 2;
        let height = bb_height.ceil() as u32 + 2;

        // Bearings for the renderer (positioning when drawing the glyph to screen)
        let bearing_x = gm.leftSideBearing as f32 * unit_scale;
        let ascent_phys = get_ascent(&fm) as f32 * unit_scale;

        // Rasterize via GdiInterop + BitmapRenderTarget
        let rt = self.gdi_interop.create_bitmap_render_target(width, height);
        rt.set_pixels_per_dip(1.0);

        // Position glyph within bitmap:
        // - draw_x: offset by left bearing (glyph origin to black box start) + 1px padding
        // - draw_y: baseline position = ascent from top + 1px padding
        let draw_x = -bearing_x + 1.0;
        let draw_y = ascent_phys + 1.0;

        let advances = [gm.advanceWidth as f32 * unit_scale];
        let offsets = [GlyphOffset {
            advanceOffset: 0.0,
            ascenderOffset: 0.0,
        }];

        rt.draw_glyph_run(
            draw_x,
            draw_y,
            DWRITE_MEASURING_MODE_NATURAL,
            face,
            physical_size,
            &[glyph_index],
            &advances,
            &offsets,
            &self.rendering_params,
            &(1.0, 1.0, 1.0),
        );

        // get_opaque_values_as_mask() returns RGBA (4 bytes per pixel):
        // - Bytes 0-2: 0xff (white)
        // - Byte 3: coverage value (from original R channel)
        let rgba = rt.get_opaque_values_as_mask();

        // Extract alpha channel (byte 3) which contains coverage
        let pixels: Vec<u8> = rgba
            .chunks(4)
            .map(|c| c.get(3).copied().unwrap_or(0))
            .collect();

        let metrics = GlyphMetrics {
            advance: gm.advanceWidth as f32 * unit_scale,
            bearing_x,
            bearing_y: ascent_phys, // Distance from baseline to top of glyph bitmap
            width,
            height,
            ascender: ascent_phys,
            descender: get_descent(&fm) as f32 * unit_scale,
            line_height: (get_ascent(&fm) as f32
                + get_descent(&fm) as f32
                + get_line_gap(&fm) as f32)
                * unit_scale,
        };

        Some(GlyphBitmap {
            key: *key,
            metrics,
            pixels,
        })
    }
}
