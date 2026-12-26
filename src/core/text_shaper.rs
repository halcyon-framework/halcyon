//! Shape a UTF-8 string with one font face and one horizontal direction using rustybuzz.
//!
//! [`TextShaper::shape`] returns glyph offsets and advances in physical pixels.
//! [`TextShaper::shape_with_gap`] also checks the inputs, spaces adjacent
//! source clusters and reports their logical positions and total width.
//!
//! The caller selects the font and arranges for the same face to be used
//! when rasterizing the glyphs.

use rustybuzz::{Direction, Face, GlyphBuffer, UnicodeBuffer};
use std::sync::Arc;

/// Extra space in logical pixels between consecutive clusters in glyph order.
///
/// The default is zero. Glyphs within a cluster stay together and the final
/// cluster receives no trailing gap.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ClusterGap(f32);

impl ClusterGap {
    /// Store a finite, nonnegative gap. Both signs of zero become positive zero.
    ///
    /// Returns [`TextInputError::InvalidClusterGap`] for negative or nonfinite values.
    pub fn new(value: f32) -> Result<Self, TextInputError> {
        if !value.is_finite() || value < 0.0 {
            return Err(TextInputError::InvalidClusterGap);
        }

        // Equal zeros must have the same bit pattern for hashing.
        Ok(Self(if value == 0.0 { 0.0 } else { value }))
    }

    /// Return the gap in logical pixels.
    pub fn value(self) -> f32 {
        self.0
    }
}

impl Eq for ClusterGap {}

impl std::hash::Hash for ClusterGap {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.0.to_bits(), state);
    }
}

/// Input, font availability and operation errors shared by checked text APIs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextInputError {
    /// The cluster gap is negative or nonfinite.
    InvalidClusterGap,

    /// The font size is nonfinite, zero or negative.
    InvalidFontSize,

    /// The device scale is nonfinite, zero or negative.
    InvalidScale,

    /// A position cannot be represented in physical or logical pixels, or a
    /// size or scale conversion falls outside the accepted range.
    PositionOverflow,

    /// A required font binding is missing or its face data cannot be read.
    FontUnavailable,

    /// The text engine does not support the requested typography operation.
    UnsupportedTypography,
}

impl std::fmt::Display for TextInputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid or unavailable text input: {self:?}")
    }
}

impl std::error::Error for TextInputError {}

/// The source range and logical bounds of consecutive glyphs with the same
/// cluster offset.
///
/// Groups follow the shaper's glyph order. Their source offsets can therefore
/// occur out of byte order, as in right-to-left text.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceCluster {
    /// UTF-8 byte range in the string passed to the shaping call. It ends at
    /// the next greater cluster offset or the end of that string.
    pub source: std::ops::Range<usize>,

    /// Pen position in logical pixels before the group's first glyph.
    pub x_start: f32,

    /// Pen position in logical pixels after the group's advances and before
    /// any gap to the next group.
    pub x_end: f32,

    /// Horizontal direction used for the entire shaping call.
    pub direction: TextDirection,
}

/// Glyphs, source ranges and width returned by [`TextShaper::shape_with_gap`].
///
/// With valid inputs, empty text produces two empty vectors and zero width.
#[derive(Debug)]
pub struct SpacedShape {
    /// Glyphs in shaping order with physical offsets and advances, including
    /// each gap in the preceding group's last advance.
    pub glyphs: Vec<ShapedCluster>,

    /// Source groups in glyph order with horizontal bounds in logical pixels.
    pub clusters: Vec<SourceCluster>,

    /// Total advance in logical pixels, including gaps only between groups.
    pub width: f32,
}

/// Horizontal direction applied to all text in a single shaping call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextDirection {
    /// Shape from left to right. This is the default.
    #[default]
    LeftToRight,

    /// Shape from right to left.
    RightToLeft,
}

impl TextDirection {
    /// Use the first character recognized by a limited range-based heuristic.
    ///
    /// Selected Latin, Greek and Cyrillic ranges give left-to-right direction.
    /// Entire Hebrew and Arabic ranges in the classifier give right-to-left
    /// direction. Other characters are skipped, with left-to-right as the
    /// fallback. This does not implement the Unicode bidirectional algorithm.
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

/// One output glyph and the byte offset of its source cluster.
///
/// Several glyphs can share a cluster offset, and a single glyph can represent
/// multiple characters. The shaper scales offsets and advances from design
/// units to physical pixels by `(font_size * device_scale) / units_per_em`.
#[derive(Debug, Clone, Copy)]
pub struct ShapedCluster {
    /// Glyph identifier in the font used for shaping.
    pub glyph_id: u32,

    /// Horizontal offset from the current pen position in physical pixels.
    pub x_offset_phys: f32,

    /// Vertical offset from the baseline in physical pixels.
    pub y_offset_phys: f32,

    /// Horizontal pen advance in physical pixels, including any gap added
    /// after this glyph.
    pub advance_phys: f32,

    /// UTF-8 byte offset of the cluster in the input string.
    pub cluster: u32,

    /// Floating-point copy of `x_offset_phys` with no pixel rounding.
    pub x_offset_px: f32,

    /// Floating-point copy of `y_offset_phys` with no pixel rounding.
    pub y_offset_px: f32,

    /// Floating-point copy of `advance_phys`, updated with it when spacing is applied.
    pub advance_px: f32,
}

/// A rustybuzz shaper for face index `0` of a shared font buffer.
///
/// The shaper retains the font bytes for the lifetime of the face. Each call
/// uses that face alone, without font fallback.
pub struct TextShaper {
    // The face borrows the allocation retained by _font_data.
    face:         Face<'static>,
    units_per_em: u16,
    _font_data:   Arc<Vec<u8>>,
}

impl std::fmt::Debug for TextShaper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextShaper").field("units_per_em", &self.units_per_em).finish()
    }
}

impl TextShaper {
    /// Open face index `0`, returning `None` if rustybuzz cannot construct it.
    ///
    /// The supplied `units_per_em` is stored without checking it against the
    /// font. Use [`Self::from_data`] to read the value from the face.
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

    /// Read units per em from face index `0` with `ttf-parser` and pass them to
    /// [`Self::new`]. Returns `None` if either step fails.
    pub fn from_data(font_data: Arc<Vec<u8>>) -> Option<Self> {
        let face_info = ttf_parser::Face::parse(&font_data, 0).ok()?;
        let units_per_em = face_info.units_per_em();
        Self::new(font_data, units_per_em)
    }

    /// Return the stored number of design units per em used to scale glyph positions.
    pub fn units_per_em(&self) -> u16 {
        self.units_per_em
    }

    pub(crate) fn font_data(&self) -> Arc<Vec<u8>> {
        self._font_data.clone()
    }

    /// Shape `text` in the supplied direction and return glyphs in rustybuzz order.
    ///
    /// Empty text returns an empty vector immediately. Otherwise the shaper
    /// processes the whole string once with no extra features. It converts
    /// `font_size` from logical to physical pixels using `device_scale` and
    /// scales the glyph offsets and advances by the resulting size per design unit.
    ///
    /// This raw operation does not validate the size, scale or stored units
    /// per em. Use [`Self::shape_with_gap`] for checked size and scale inputs.
    pub fn shape(&self, text: &str, font_size: f32, device_scale: f32, direction: TextDirection) -> Vec<ShapedCluster> {
        if text.is_empty() {
            return Vec::new();
        }

        let mut buffer = UnicodeBuffer::new();
        buffer.set_direction(match direction {
            TextDirection::LeftToRight => Direction::LeftToRight,
            TextDirection::RightToLeft => Direction::RightToLeft,
        });
        buffer.push_str(text);

        let glyph_buffer: GlyphBuffer = rustybuzz::shape(&self.face, &[], buffer);

        // Convert only the positions. Glyph IDs and source byte offsets pass through unchanged.
        let scale = (font_size * device_scale) / self.units_per_em as f32;
        let glyph_infos = glyph_buffer.glyph_infos();
        let glyph_positions = glyph_buffer.glyph_positions();
        let mut clusters = Vec::with_capacity(glyph_infos.len());

        for (info, pos) in glyph_infos.iter().zip(glyph_positions.iter()) {
            let x_offset_phys = pos.x_offset as f32 * scale;
            let y_offset_phys = pos.y_offset as f32 * scale;
            let advance_phys = pos.x_advance as f32 * scale;

            // Both field sets preserve subpixel precision.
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

    /// Choose a direction with [`TextDirection::detect`] and call [`Self::shape`]
    /// with the same unchecked size and scale.
    pub fn shape_auto(&self, text: &str, font_size: f32, device_scale: f32) -> Vec<ShapedCluster> {
        let direction = TextDirection::detect(text);
        self.shape(text, font_size, device_scale, direction)
    }

    /// Detect one direction with [`TextDirection::detect`], shape the string
    /// once and add `gap` between consecutive source groups in glyph order.
    ///
    /// Adjacent glyphs with the same cluster offset form one group. Only the
    /// last glyph of each nonfinal group receives the gap in its physical
    /// advance. The logical bounds of that group exclude the following gap.
    /// The logical width includes all intervening gaps.
    ///
    /// # Errors
    ///
    /// The call checks `font_size` and `device_scale` even for empty text.
    /// Each must be finite and positive. Invalid values produce
    /// [`TextInputError::InvalidFontSize`] or [`TextInputError::InvalidScale`],
    /// respectively.
    ///
    /// Returns [`TextInputError::PositionOverflow`] if the scaled size or gap
    /// is nonfinite, if `font_size * 100.0` or `device_scale * 1000.0` exceeds
    /// `u32::MAX as f32`, or if a checked glyph or pen position is nonfinite.
    pub fn shape_with_gap(&self, text: &str, font_size: f32, device_scale: f32, gap: ClusterGap) -> Result<SpacedShape, TextInputError> {
        self.shape_with_gap_direction(text, font_size, device_scale, gap, TextDirection::detect(text))
    }

    // Paragraph layout can keep the original span direction across face runs.
    pub(crate) fn shape_with_gap_direction(
        &self,
        text: &str,
        font_size: f32,
        device_scale: f32,
        gap: ClusterGap,
        direction: TextDirection,
    ) -> Result<SpacedShape, TextInputError> {
        // Check size and scale before shaping, including for an empty string.
        // Keep size and scale failures distinct from overflow in their conversions.
        if !font_size.is_finite() || font_size <= 0.0 {
            return Err(TextInputError::InvalidFontSize);
        }

        if !device_scale.is_finite() || device_scale <= 0.0 {
            return Err(TextInputError::InvalidScale);
        }

        if !(font_size * device_scale).is_finite()
            || !(gap.value() * device_scale).is_finite()
            || font_size * 100.0 > u32::MAX as f32
            || device_scale * 1000.0 > u32::MAX as f32
        {
            return Err(TextInputError::PositionOverflow);
        }

        // Keep glyphs in visual order. Sorted byte offsets give each group's
        // source end even when the next visual group starts earlier in the text.
        let mut glyphs = self.shape(text, font_size, device_scale, direction);
        let starts: std::collections::BTreeSet<usize> = glyphs.iter().map(|glyph| glyph.cluster as usize).collect();

        let mut clusters = Vec::new();
        let mut pen = 0.0_f32;
        let mut first = 0;

        while first < glyphs.len() {
            let source_start = glyphs[first].cluster as usize;
            let mut end = first + 1;

            while end < glyphs.len() && glyphs[end].cluster == glyphs[first].cluster {
                end += 1;
            }

            let source_end = starts.range((source_start + 1)..).next().copied().unwrap_or(text.len());
            let x_start = pen / device_scale;

            // Accumulate the original physical advances before adding any gap.
            for glyph in &glyphs[first..end] {
                if ![glyph.advance_phys, glyph.x_offset_phys, glyph.y_offset_phys, pen + glyph.x_offset_phys]
                    .iter()
                    .all(|v| v.is_finite())
                {
                    return Err(TextInputError::PositionOverflow);
                }

                pen += glyph.advance_phys;
            }

            clusters.push(SourceCluster {
                source: source_start..source_end,
                x_start,
                x_end: pen / device_scale,
                direction,
            });

            // The gap moves the next group without extending this group's bounds.
            if end < glyphs.len() {
                let physical_gap = gap.value() * device_scale;
                glyphs[end - 1].advance_phys += physical_gap;
                glyphs[end - 1].advance_px += physical_gap;
                pen += physical_gap;
            }

            // A finite physical pen can still overflow in logical pixels.
            if !pen.is_finite() || !(pen / device_scale).is_finite() {
                return Err(TextInputError::PositionOverflow);
            }

            first = end;
        }

        Ok(SpacedShape {
            glyphs,
            clusters,
            width: pen / device_scale,
        })
    }

    /// Sum the physical advances returned by [`Self::shape_auto`] without
    /// adding cluster gaps. The result is in physical pixels.
    pub fn measure_width(&self, text: &str, font_size: f32, device_scale: f32) -> f32 {
        let clusters = self.shape_auto(text, font_size, device_scale);
        clusters.iter().map(|c| c.advance_phys).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_typography_cluster_gap_preserves_shaping() {
        let shaper = TextShaper::from_data(Arc::new(include_bytes!("../../assets/fonts/Inter/InterVariable.ttf").to_vec())).unwrap();
        for text in ["", "A", "AV", "office", "e\u{301}x", "Привет мир", "a  b", "שלום"] {
            for scale in [1.0, 1.25, 2.0] {
                let plain = shaper.shape_auto(text, 24.0, scale);
                let zero = shaper.shape_with_gap(text, 24.0, scale, ClusterGap::default()).unwrap();
                let spaced = shaper.shape_with_gap(text, 24.0, scale, ClusterGap::new(2.5).unwrap()).unwrap();
                assert_eq!(plain.len(), zero.glyphs.len());
                for ((a, b), c) in plain.iter().zip(&zero.glyphs).zip(&spaced.glyphs) {
                    assert_eq!((a.glyph_id, a.cluster), (b.glyph_id, b.cluster));
                    assert_eq!((a.glyph_id, a.cluster), (c.glyph_id, c.cluster));
                    assert_eq!((a.x_offset_phys, a.y_offset_phys), (c.x_offset_phys, c.y_offset_phys));
                    assert_eq!(a.advance_phys, b.advance_phys);
                }
                let gaps = spaced.clusters.len().saturating_sub(1) as f32;
                assert!((spaced.width - zero.width - gaps * 2.5).abs() < 0.002);
                if let Some(last) = spaced.clusters.last() {
                    assert!((last.x_end - spaced.width).abs() < 0.002);
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            let ligature_shaper = TextShaper::from_data(Arc::new(std::fs::read("/System/Library/Fonts/Supplemental/STIXGeneral.otf").unwrap())).unwrap();
            let plain = ligature_shaper.shape_with_gap("ffi", 24.0, 1.0, ClusterGap::default()).unwrap();
            let ligature = ligature_shaper.shape_with_gap("ffi", 24.0, 1.0, ClusterGap::new(5.0).unwrap()).unwrap();
            assert!(ligature.clusters.len() < 3, "the whole string must retain the font's ligature");
            assert_eq!(plain.clusters.len(), ligature.clusters.len());
            assert!((ligature.width - plain.width - ligature.clusters.len().saturating_sub(1) as f32 * 5.0).abs() < 0.002);
        }
        assert!(ClusterGap::new(-1.0).is_err());
        assert!(ClusterGap::new(f32::NAN).is_err());
        assert!(ClusterGap::new(f32::INFINITY).is_err());
        assert_eq!(shaper.shape_with_gap("abc", 24.0, 2.0, ClusterGap::new(f32::MAX).unwrap()).unwrap_err(), TextInputError::PositionOverflow);
    }

    #[test]
    fn test_direction_detection() {
        // Latin text
        assert_eq!(TextDirection::detect("Hello"), TextDirection::LeftToRight);

        // Arabic text
        assert_eq!(TextDirection::detect("مرحبا"), TextDirection::RightToLeft);

        // Hebrew text
        assert_eq!(TextDirection::detect("שלום"), TextDirection::RightToLeft);

        // Mixed (first strong character wins)
        assert_eq!(TextDirection::detect("Hello مرحبا"), TextDirection::LeftToRight);
        assert_eq!(TextDirection::detect("مرحبا Hello"), TextDirection::RightToLeft);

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
