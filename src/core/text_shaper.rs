//! SPEC-HAL-065: Unified Text Shaping via rustybuzz
//!
//! Platform-agnostic text shaping engine that provides:
//! - Complete Unicode-correct shaping
//! - RTL/LTR direction handling
//! - Ligatures and contextual forms
//! - Cluster mapping
//! - Complex scripts (Arabic, Hebrew, Indic, Thai, etc.)
//! - Emoji sequences (ZWJ)
//!
//! This module is the ONLY shaping engine in Halcyon. Native backends
//! (DirectWrite, CoreText, FreeType) perform rasterization only.

use rustybuzz::{Direction, Face, GlyphBuffer, UnicodeBuffer};
use std::sync::Arc;

/// Text direction for shaping.
///
/// Per SPEC-HAL-065, we only support horizontal text (no TTB).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

impl TextDirection {
    /// Detect direction from the first strong directional character in text.
    ///
    /// Arabic/Hebrew → RTL, Latin/Cyrillic/Greek → LTR
    pub fn detect(text: &str) -> Self {
        for ch in text.chars() {
            match unicode_bidi_class(ch) {
                BidiClass::L => return TextDirection::LeftToRight,
                BidiClass::R | BidiClass::AL => return TextDirection::RightToLeft,
                _ => continue,
            }
        }
        TextDirection::LeftToRight
    }
}

/// Simplified Bidi class for direction detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BidiClass {
    L,     // Left-to-Right (Latin, Cyrillic, Greek, etc.)
    R,     // Right-to-Left (Hebrew)
    AL,    // Arabic Letter
    Other, // Everything else (numbers, punctuation, etc.)
}

/// Get the Unicode Bidi class of a character.
fn unicode_bidi_class(ch: char) -> BidiClass {
    // Simplified classification based on Unicode script blocks
    let cp = ch as u32;
    match cp {
        // Arabic block (0600-06FF) and Arabic Extended blocks
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => {
            BidiClass::AL
        }
        // Hebrew block (0590-05FF) and Hebrew presentation forms
        0x0590..=0x05FF | 0xFB1D..=0xFB4F => BidiClass::R,
        // Basic Latin, Latin Extended, Greek, Cyrillic (and more LTR scripts)
        0x0041..=0x005A | 0x0061..=0x007A | // Basic Latin letters
        0x00C0..=0x024F | // Latin Extended-A/B
        0x0370..=0x03FF | // Greek
        0x0400..=0x04FF | // Cyrillic
        0x0500..=0x052F | // Cyrillic Supplement
        0x1E00..=0x1EFF | // Latin Extended Additional
        0x2C60..=0x2C7F | // Latin Extended-C
        0xA720..=0xA7FF => BidiClass::L, // Latin Extended-D
        _ => BidiClass::Other,
    }
}

/// A shaped cluster output from the shaper.
///
/// Represents a single glyph with its position in physical pixel coordinates.
/// Multiple codepoints may map to a single cluster (ligatures) or a single
/// codepoint may produce multiple glyphs (decomposition).
///
/// All values are in physical pixels as f32 to preserve subpixel precision.
/// Integer truncation caused horizontal quantization artifacts (staircase pattern).
#[derive(Debug, Clone, Copy)]
pub struct ShapedCluster {
    /// Glyph ID from the font (for rasterization)
    pub glyph_id: u32,
    /// X offset from pen position in physical pixels (raw from HarfBuzz)
    pub x_offset_phys: f32,
    /// Y offset from baseline in physical pixels (raw from HarfBuzz)
    pub y_offset_phys: f32,
    /// Horizontal advance to next glyph in physical pixels (raw from HarfBuzz)
    pub advance_phys: f32,
    /// Original cluster index (byte offset in source text)
    pub cluster: u32,
    /// X offset in physical pixels (f32 to preserve subpixel precision)
    pub x_offset_px: f32,
    /// Y offset in physical pixels (f32 to preserve subpixel precision)
    pub y_offset_px: f32,
    /// Advance in physical pixels (f32 to preserve subpixel precision)
    pub advance_px: f32,
}

/// Unified text shaper using rustybuzz.
///
/// Constructed from font data (the same bytes used by rasterizers).
/// Thread-safe via `Send + Sync` (Face is lifetime-bound to owned data).
pub struct TextShaper {
    /// The rustybuzz Face for shaping.
    /// Lifetime is 'static because we own the font data via Arc.
    face: Face<'static>,
    /// Font units per em (for converting design units to pixels)
    units_per_em: u16,
    /// Owned font data (keeps Face valid)
    _font_data: Arc<Vec<u8>>,
}

impl std::fmt::Debug for TextShaper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextShaper")
            .field("units_per_em", &self.units_per_em)
            .finish()
    }
}

impl TextShaper {
    /// Create a new TextShaper from font data.
    ///
    /// # Arguments
    /// - `font_data`: Raw font file bytes (TTF/OTF)
    /// - `units_per_em`: Font's design units per em (from font metrics)
    ///
    /// # Returns
    /// `Some(TextShaper)` if the font data is valid, `None` otherwise.
    pub fn new(font_data: Arc<Vec<u8>>, units_per_em: u16) -> Option<Self> {
        // SAFETY: We keep _font_data alive for the lifetime of TextShaper,
        // so the Face reference remains valid.
        let data_ref: &'static [u8] = unsafe { std::mem::transmute(font_data.as_slice()) };

        let face = Face::from_slice(data_ref, 0)?;

        Some(Self {
            face,
            units_per_em,
            _font_data: font_data,
        })
    }

    /// Create a TextShaper from font data, inferring units_per_em from the font.
    ///
    /// Uses ttf-parser to read units_per_em from the font's head table.
    pub fn from_data(font_data: Arc<Vec<u8>>) -> Option<Self> {
        let face_info = ttf_parser::Face::parse(&font_data, 0).ok()?;
        let units_per_em = face_info.units_per_em();
        Self::new(font_data, units_per_em)
    }

    /// Get the font's units per em.
    pub fn units_per_em(&self) -> u16 {
        self.units_per_em
    }

    pub(crate) fn font_data(&self) -> Arc<Vec<u8>> {
        self._font_data.clone()
    }

    /// Shape text into positioned glyph clusters.
    ///
    /// # Arguments
    /// - `text`: UTF-8 text to shape
    /// - `font_size`: Desired font size in logical pixels
    /// - `device_scale`: Device scale factor (e.g., 2.0 for Retina)
    /// - `direction`: Text direction (LTR or RTL)
    ///
    /// # Returns
    /// Vector of `ShapedCluster` with positions in physical pixels.
    ///
    /// # Coordinate System
    /// Positions are relative to the text run origin on the baseline:
    /// - `x_offset_phys`: horizontal offset from current pen position
    /// - `y_offset_phys`: vertical offset from baseline (positive = up)
    /// - `advance_phys`: horizontal distance to move pen after this glyph
    pub fn shape(
        &self,
        text: &str,
        font_size: f32,
        device_scale: f32,
        direction: TextDirection,
    ) -> Vec<ShapedCluster> {
        if text.is_empty() {
            return Vec::new();
        }

        // Build Unicode buffer with direction
        let mut buffer = UnicodeBuffer::new();
        buffer.set_direction(match direction {
            TextDirection::LeftToRight => Direction::LeftToRight,
            TextDirection::RightToLeft => Direction::RightToLeft,
        });
        buffer.push_str(text);

        // Run shaping
        let glyph_buffer: GlyphBuffer = rustybuzz::shape(&self.face, &[], buffer);

        // Conversion factor: design units → physical pixels
        // scale = (font_size * device_scale) / units_per_em
        let scale = (font_size * device_scale) / self.units_per_em as f32;

        // Convert glyph info to ShapedClusters
        let glyph_infos = glyph_buffer.glyph_infos();
        let glyph_positions = glyph_buffer.glyph_positions();

        let mut clusters = Vec::with_capacity(glyph_infos.len());

        for (info, pos) in glyph_infos.iter().zip(glyph_positions.iter()) {
            // Float values from HarfBuzz - keep as f32 to preserve subpixel precision
            let x_offset_phys = pos.x_offset as f32 * scale;
            let y_offset_phys = pos.y_offset as f32 * scale;
            let advance_phys = pos.x_advance as f32 * scale;

            // Keep as f32 - no integer truncation to avoid horizontal quantization
            let x_offset_px = x_offset_phys;
            let y_offset_px = y_offset_phys;
            let advance_px = advance_phys;

            clusters.push(ShapedCluster {
                glyph_id: info.glyph_id,
                x_offset_phys,
                y_offset_phys,
                advance_phys,
                cluster: info.cluster,
                x_offset_px,
                y_offset_px,
                advance_px,
            });
        }

        clusters
    }

    /// Shape text with automatic direction detection.
    ///
    /// Convenience method that detects direction from the text content.
    pub fn shape_auto(&self, text: &str, font_size: f32, device_scale: f32) -> Vec<ShapedCluster> {
        let direction = TextDirection::detect(text);
        self.shape(text, font_size, device_scale, direction)
    }

    /// Calculate the total advance width of shaped text in physical pixels.
    pub fn measure_width(&self, text: &str, font_size: f32, device_scale: f32) -> f32 {
        let clusters = self.shape_auto(text, font_size, device_scale);
        clusters.iter().map(|c| c.advance_phys).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_direction_detection() {
        // Latin text
        assert_eq!(TextDirection::detect("Hello"), TextDirection::LeftToRight);

        // Arabic text
        assert_eq!(TextDirection::detect("مرحبا"), TextDirection::RightToLeft);

        // Hebrew text
        assert_eq!(TextDirection::detect("שלום"), TextDirection::RightToLeft);

        // Mixed (first strong character wins)
        assert_eq!(
            TextDirection::detect("Hello مرحبا"),
            TextDirection::LeftToRight
        );
        assert_eq!(
            TextDirection::detect("مرحبا Hello"),
            TextDirection::RightToLeft
        );

        // Numbers only (no strong character, defaults to LTR)
        assert_eq!(TextDirection::detect("12345"), TextDirection::LeftToRight);

        // Empty string
        assert_eq!(TextDirection::detect(""), TextDirection::LeftToRight);
    }

    #[test]
    fn test_bidi_class() {
        // Latin letters
        assert_eq!(unicode_bidi_class('A'), BidiClass::L);
        assert_eq!(unicode_bidi_class('z'), BidiClass::L);

        // Arabic letters
        assert_eq!(unicode_bidi_class('ا'), BidiClass::AL);
        assert_eq!(unicode_bidi_class('م'), BidiClass::AL);

        // Hebrew letters
        assert_eq!(unicode_bidi_class('א'), BidiClass::R);
        assert_eq!(unicode_bidi_class('ש'), BidiClass::R);

        // Numbers and punctuation
        assert_eq!(unicode_bidi_class('1'), BidiClass::Other);
        assert_eq!(unicode_bidi_class('.'), BidiClass::Other);
        assert_eq!(unicode_bidi_class(' '), BidiClass::Other);
    }
}
