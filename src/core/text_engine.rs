//! Text measurement, shaping and painting in logical pixels.
//!
//! Layout uses [`TextEngine`] to measure text and place a [`GlyphRun`]. Glyph
//! positions, advances and run dimensions share the logical units of [`TextMetrics`],
//! even when the underlying shaper reports physical glyph offsets.
//!
//! A [`TextBinding`] identifies the admitted face and cluster spacing. Source
//! effects refer to UTF-8 byte ranges in the original text of a complete run.

use crate::core::{
    math::{Point, RectF},
    paint::{Color, PaintSink, TextBackgroundSpan, ZIndex},
    text_shaper::{SpacedShape, TextShaper},
};
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

pub(crate) mod source_ink;
pub use crate::core::text_shaper::{ClusterGap, SourceCluster, TextInputError};
pub use source_ink::{
    QualifiedTextClusterRange, SourceInkEffect, SourceInkGeometry, TextRangeEffectError as SourceInkError, TextRangeEffectError, TextSourceClusterInk,
    TextSourceRangeEffect,
};

/// An immutable font face admitted for text shaping, with its bytes and metadata.
///
/// Cloning shares the font buffer and copies the family name. Equality and
/// hashing use the font ID, a digest of the bytes, family name, weight and
/// italic flag. The binding holds no native handles or shaped text.
#[derive(Debug, Clone)]
pub struct FontFaceBinding {
    font_id:     u64,
    data:        Arc<Vec<u8>>,
    digest:      [u8; 32],
    family_name: String,
    weight:      crate::platform::font_manager::FontWeight,
    italic:      bool,
}

impl FontFaceBinding {
    pub(crate) fn new(font_id: u64, data: Arc<Vec<u8>>, family_name: String, weight: crate::platform::font_manager::FontWeight, italic: bool) -> Self {
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(data.as_slice()).into();
        Self {
            font_id,
            data,
            digest,
            family_name,
            weight,
            italic,
        }
    }

    /// Returns the identifier recorded for this face.
    pub fn font_id(&self) -> u64 {
        self.font_id
    }

    /// Borrows the shared buffer of font bytes backing this face.
    pub fn data(&self) -> &Arc<Vec<u8>> {
        &self.data
    }

    /// Borrows the family name of the admitted face.
    pub fn family_name(&self) -> &str {
        &self.family_name
    }

    /// Returns the weight recorded for the admitted face.
    pub fn weight(&self) -> crate::platform::font_manager::FontWeight {
        self.weight
    }

    /// Returns whether the face metadata marks it as italic.
    pub fn italic(&self) -> bool {
        self.italic
    }
}

impl PartialEq for FontFaceBinding {
    fn eq(&self, other: &Self) -> bool {
        self.font_id == other.font_id
            && self.digest == other.digest
            && self.family_name == other.family_name
            && self.weight == other.weight
            && self.italic == other.italic
    }
}
impl Eq for FontFaceBinding {}
impl std::hash::Hash for FontFaceBinding {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.font_id.hash(state);
        self.digest.hash(state);
        self.family_name.hash(state);
        self.weight.hash(state);
        self.italic.hash(state);
    }
}

/// Immutable font and spacing inputs for shaping a text run.
///
/// The text engine can also preserve an inherited paragraph direction and
/// carry foreground effects in the binding. Those effects apply only to paint.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TextBinding {
    face:       FontFaceBinding,
    gap:        ClusterGap,
    // HAL049 §15: inherited paragraph direction, opaque outside the text owner.
    rtl:        Option<bool>,
    // Immutable foreground values for the logical scene run. Shaping ignores them.
    source_ink: Option<Arc<source_ink::SourceInkPaint>>,
}

impl TextBinding {
    pub(crate) fn new(face: FontFaceBinding, gap: ClusterGap) -> Self {
        Self {
            face,
            gap,
            rtl: None,
            source_ink: None,
        }
    }
    pub(crate) fn with_direction(mut self, direction: crate::core::text_shaper::TextDirection) -> Self {
        self.rtl = Some(direction == crate::core::text_shaper::TextDirection::RightToLeft);
        self
    }
    pub(crate) fn direction_for(&self, text: &str) -> crate::core::text_shaper::TextDirection {
        use crate::core::text_shaper::TextDirection;
        match self.rtl {
            Some(true) => TextDirection::RightToLeft,
            Some(false) => TextDirection::LeftToRight,
            None => TextDirection::detect(text),
        }
    }

    /// Borrows the font face selected for this binding.
    pub fn face(&self) -> &FontFaceBinding {
        &self.face
    }

    /// Returns a copy of the gap between adjacent clusters in logical pixels.
    pub fn cluster_gap(&self) -> ClusterGap {
        self.gap
    }

    pub(crate) fn source_ink(&self) -> Option<&source_ink::SourceInkPaint> {
        self.source_ink.as_deref()
    }

    pub(crate) fn shape_binding(&self) -> std::borrow::Cow<'_, Self> {
        if self.source_ink.is_none() {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut binding = self.clone();
        binding.source_ink = None;
        std::borrow::Cow::Owned(binding)
    }
}

/// The binding and size returned by [`TextEngine::resolve_text_style`].
///
/// Constructing this value directly neither selects nor registers a font.
/// The fields carry the resolved values without validating them.
#[derive(Debug, Clone)]
pub struct ResolvedTextStyle {
    /// The selected face and cluster spacing. The face's family and weight
    /// can differ from those requested by the caller.
    pub binding: TextBinding,

    /// Font size in logical pixels.
    pub font_size: f32,
}

/// A theme-owned run request. Explicit application styles use the public
/// typography path instead (HAL-048 INV-048-DESKTOP-REQUEST).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct UiText {
    pub size: f32,
    pub font: Option<crate::platform::font_manager::DesktopFont>,
    gap:      ClusterGap,
}

impl UiText {
    pub(crate) fn new(size: f32, font: Option<crate::platform::font_manager::DesktopFont>) -> Self {
        Self {
            size,
            font,
            gap: ClusterGap::default(),
        }
    }

    pub(crate) fn with_gap(mut self, gap: ClusterGap) -> Self {
        self.gap = gap;
        self
    }

    pub(crate) fn binding(self, catalog: &crate::platform::font_manager::FontFaceCatalog) -> Option<TextBinding> {
        catalog.desktop_binding(self.font?, self.gap)
    }

    pub(crate) fn metrics(self, engine: &mut dyn TextEngine) -> TextMetrics {
        if self.font.is_some()
            && let Some(binding) = engine.font_face_catalog().and_then(|catalog| self.binding(&catalog))
            && let Ok(metrics) = engine.metrics_bound_text(self.size, &binding)
        {
            return metrics;
        }

        engine.font_metrics(self.size)
    }

    pub(crate) fn try_shape_desktop(self, engine: &mut dyn TextEngine, text: &str) -> Option<GlyphRun> {
        self.font?;
        let binding = self.binding(&engine.font_face_catalog()?)?;
        let run = engine.shape_bound_text(text, self.size, &binding).ok()?;
        run.glyphs.iter().all(|glyph| glyph.id != 0).then_some(run)
    }

    pub(crate) fn shape(self, engine: &mut dyn TextEngine, text: &str) -> GlyphRun {
        // A single display run has one binding. Retain the former full-run
        // coverage where the desktop face cannot cover it. Registered editors
        // use the paragraph owner's covering-face trials for each cluster.
        self.try_shape_desktop(engine, text).unwrap_or_else(|| engine.shape(text, self.size))
    }

    pub(crate) fn shape_styled(
        self,
        engine: &mut dyn TextEngine,
        text: &str,
        style: Option<&crate::core::paragraph::TextStyle>,
    ) -> Result<GlyphRun, TextInputError> {
        match style {
            Some(style) => engine.shape_styled(text, Some(style), self.size),
            None => Ok(self.shape(engine, text)),
        }
    }

    pub(crate) fn run_metrics(
        self,
        engine: &mut dyn TextEngine,
        run: &GlyphRun,
        style: Option<&crate::core::paragraph::TextStyle>,
    ) -> Result<TextMetrics, TextInputError> {
        if style.is_none() && self.font.is_some() && run.binding.is_some() {
            return Ok(run.metrics());
        }

        engine.metrics_styled(style, self.size)
    }

    pub(crate) fn measure(self, engine: &mut dyn TextEngine, text: &str) -> (f32, f32) {
        if self.font.is_none() {
            return engine.measure(text, self.size);
        }

        let run = self.shape(engine, text);
        (run.width, run.height)
    }

    /// Wrap newline-separated paragraphs with this same measure/paint request.
    /// Whitespace-delimited words use one space. Oversized tokens break at grapheme boundaries.
    pub(crate) fn wrap(self, engine: &mut dyn TextEngine, text: &str, width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        if text.is_empty() {
            return lines;
        }

        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
                if self.measure(engine, &candidate).0 <= width {
                    line = candidate;
                    continue;
                }

                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                for grapheme in word.graphemes(true) {
                    let candidate = format!("{line}{grapheme}");
                    if !line.is_empty() && self.measure(engine, &candidate).0 > width {
                        lines.push(std::mem::take(&mut line));
                    }
                    line.push_str(grapheme);
                }
            }
            lines.push(line);
        }
        lines
    }
}

pub(crate) fn bound_glyph_run(
    text: &str,
    style: &ResolvedTextStyle,
    shaper: &TextShaper,
    metrics: TextMetrics,
    scale: f32,
) -> Result<GlyphRun, TextInputError> {
    let shaped = shaper.shape_with_gap_direction(text, style.font_size, scale, style.binding.cluster_gap(), style.binding.direction_for(text))?;
    bound_glyph_run_from_shape(text, style, shaped, metrics, scale)
}

pub(crate) fn bound_glyph_run_from_shape(
    text: &str,
    style: &ResolvedTextStyle,
    shaped: SpacedShape,
    metrics: TextMetrics,
    scale: f32,
) -> Result<GlyphRun, TextInputError> {
    if ![metrics.ascent, metrics.descent, metrics.line_gap, metrics.line_height]
        .iter()
        .all(|value| value.is_finite())
    {
        return Err(TextInputError::PositionOverflow);
    }
    let mut pen = 0.0_f32;
    let glyphs = shaped
        .glyphs
        .iter()
        .map(|glyph| {
            let result = Glyph {
                id:      glyph.glyph_id,
                x:       (pen + glyph.x_offset_phys) / scale,
                y:       glyph.y_offset_phys / scale,
                advance: glyph.advance_phys / scale,
            };
            pen += glyph.advance_phys;
            result
        })
        .collect();
    Ok(GlyphRun {
        binding: Some(style.binding.clone()),
        clusters: shaped.clusters,
        glyphs,
        width: shaped.width,
        height: metrics.line_height,
        text: text.to_string(),
        font_size: style.font_size,
        ascent: metrics.ascent,
        descent: metrics.descent,
    })
}

/// Qualify ephemeral glyph/source attribution against the exact complete run.
/// This never changes shaping input or retains glyphs beyond the caller's phase.
pub(crate) fn glyph_source_ranges(run: &GlyphRun, shaper: Option<&TextShaper>, scale: f32) -> Option<Vec<std::ops::Range<usize>>> {
    verify_run_source_ranges(run, shaper?, scale)
}

/// Internal whole-run verifier shared by the existing and scoped range owners.
fn verify_run_source_ranges(run: &GlyphRun, shaper: &TextShaper, scale: f32) -> Option<Vec<std::ops::Range<usize>>> {
    let binding = run.binding.as_ref()?;
    if ![run.font_size, run.width, run.height, run.ascent, run.descent, scale]
        .iter()
        .all(|value| value.is_finite())
        || run.font_size <= 0.0
        || scale <= 0.0
    {
        return None;
    }
    let data = shaper.font_data();
    if !Arc::ptr_eq(&data, binding.face().data()) && data.as_slice() != binding.face().data().as_slice() {
        return None;
    }
    let face = ttf_parser::Face::parse(binding.face().data(), 0).ok()?;
    if shaper.units_per_em() != face.units_per_em() {
        return None;
    }
    let shaped = shaper
        .shape_with_gap_direction(&run.text, run.font_size, scale, binding.cluster_gap(), binding.direction_for(&run.text))
        .ok()?;
    if shaped.glyphs.len() != run.glyphs.len() || shaped.width != run.width || shaped.clusters != run.clusters {
        return None;
    }
    let mut sources = std::collections::BTreeMap::new();
    for cluster in &shaped.clusters {
        if cluster.source.start >= cluster.source.end
            || cluster.source.end > run.text.len()
            || !run.text.is_char_boundary(cluster.source.start)
            || !run.text.is_char_boundary(cluster.source.end)
            || !cluster.x_start.is_finite()
            || !cluster.x_end.is_finite()
        {
            return None;
        }
        if let Some(previous) = sources.insert(cluster.source.start, cluster.source.clone()) {
            if previous != cluster.source {
                return None;
            }
        }
    }
    let mut covered = 0;
    for range in sources.values() {
        if range.start != covered {
            return None;
        }
        covered = range.end;
    }
    if covered != run.text.len() {
        return None;
    }
    let mut pen = 0.0_f32;
    let mut ranges = Vec::with_capacity(shaped.glyphs.len());
    for (raw, glyph) in shaped.glyphs.iter().zip(&run.glyphs) {
        let x = (pen + raw.x_offset_phys) / scale;
        let y = raw.y_offset_phys / scale;
        let advance = raw.advance_phys / scale;
        if ![x, y, advance, glyph.x, glyph.y, glyph.advance].iter().all(|value| value.is_finite())
            || glyph.id != raw.glyph_id
            || glyph.x != x
            || glyph.y != y
            || glyph.advance != advance
        {
            return None;
        }
        pen += raw.advance_phys;
        ranges.push(sources.get(&(raw.cluster as usize))?.clone());
    }
    Some(ranges)
}

/// An opaque lease on the font data needed to reproduce historical text.
///
/// A lease from [`TextEngine::presentation_text_generation`] keeps the font ID
/// and immutable bytes. It retains no shaped runs, glyph atlas storage or
/// compiled text quads.
#[derive(Debug, Clone)]
pub struct TextGenerationLease {
    font_id: u64,
    data:    Arc<Vec<u8>>,
}

impl TextGenerationLease {
    pub(crate) fn new(font_id: u64, data: Arc<Vec<u8>>) -> Self {
        Self { font_id, data }
    }

    pub(crate) fn same_generation(&self, other: &Self) -> bool {
        self.font_id == other.font_id && Arc::ptr_eq(&self.data, &other.data)
    }

    pub(crate) fn retained_bytes(&self) -> usize {
        self.data.capacity() + std::mem::size_of::<Vec<u8>>() + 2 * std::mem::size_of::<usize>()
    }
}

/// A positioned glyph in a [`GlyphRun`], with coordinates in logical pixels.
///
/// When shaping bound text, the engine advances the pen in physical pixels
/// and divides glyph positions and advances by the shaping scale.
#[derive(Debug, Clone)]
pub struct Glyph {
    /// Glyph identifier within the font face used for shaping.
    pub id: u32,

    /// Horizontal position in logical pixels relative to the run's origin,
    /// including the glyph's offset from the pen.
    pub x: f32,

    /// Vertical offset from the run's text origin in logical pixels.
    pub y: f32,

    /// Horizontal pen advance for this glyph in logical pixels.
    pub advance: f32,
}

/// The original text and the result of shaping it at a given font size.
///
/// The scene graph retains neither the glyph vector nor the cluster mapping.
/// Run dimensions describe layout and can differ from tight ink bounds.
/// Changing a field does not recompute or validate the others.
#[derive(Debug, Clone)]
pub struct GlyphRun {
    /// Optional immutable face and spacing inputs for the renderer to shape
    /// this text again.
    pub binding: Option<TextBinding>,

    /// Temporary mapping from visual clusters to UTF-8 byte ranges in `text`
    /// for operations such as selection.
    pub clusters: Vec<SourceCluster>,

    /// Positioned glyphs in visual order, in logical pixels.
    pub glyphs: Vec<Glyph>,

    /// Layout width in logical pixels, including cluster spacing for bound text.
    pub width: f32,

    /// Layout height in logical pixels. Bound runs use the line height
    /// from [`TextMetrics`].
    pub height: f32,

    /// Owned UTF-8 source string in its original order.
    pub text: String,

    /// Font size used for shaping, in logical pixels.
    pub font_size: f32,

    /// Ascent in logical pixels, measured positively upward from the baseline.
    pub ascent: f32,

    /// Descent in logical pixels, measured positively downward from the baseline.
    pub descent: f32,
}

impl GlyphRun {
    pub(crate) fn metrics(&self) -> TextMetrics {
        TextMetrics {
            ascent:      self.ascent,
            descent:     self.descent,
            line_gap:    self.height - self.ascent - self.descent,
            line_height: self.height,
        }
    }
}

// =============================================================================
// TEXT PLACEMENT INVARIANTS (Engine-Grade)
// =============================================================================
//
// INVARIANT 1: Single Semantic Meaning
//   `draw(run, x, y)` always interprets `y` as TOP OF TEXT BOX.
//   The renderer owns physical baseline snapping.
//   Convert a control baseline to a text-box top by subtracting the run's ascent once.
//
// INVARIANT 2: Forbidden Naming
//   Variables named `baseline_y` are FORBIDDEN at widget call sites.
//   Use: `text_top_y`, `line_top_y`, or the helper function below.
//   Pass that top to draw(). Keep physical positioning in the renderer.
//
// INVARIANT 3: Centralized Helper
//   Use compute_control_text_baseline_y() for controls and text_top_y_centered() for layout boxes.
//   No widget should compute this manually.
//
// INVARIANT 4: Debug Detection
//   During review, check conversions near draw() for missing or repeated offsets.
//   A run's ascent may be subtracted once when converting a baseline to a box top.
//
// =============================================================================

/// Centers a run's layout height in a rectangle and returns its absolute top Y.
///
/// # Deprecation Notice
/// For bounded controls use [`compute_control_text_baseline_y`]. The layout
/// height in [`GlyphRun::height`] can differ from both ascent plus descent
/// and the visible ink bounds.
///
/// # When to Use This Function
/// Legacy non-control content such as variable-height cells can intentionally
/// center a run's layout box. [`text_top_y_centered`] gives the same result
/// when passed the rectangle's Y, height and the run's height.
///
/// # When NOT to Use This Function
/// Use the metric-based baseline for buttons, fields, tags and other controls
/// that require consistent placement.
///
/// # Usage
///
/// ```
/// use halcyon::core::{math::RectF, text_engine::text_top_y_centered};
///
/// let cell = RectF::new(0.0, 10.0, 80.0, 24.0);
/// assert_eq!(text_top_y_centered(cell.y, cell.height, 16.0), 14.0);
/// ```
///
/// # FORBIDDEN
/// Pass the top Y directly to [`TextEngine::draw`]. Do not add ascent or descent.
#[inline]
#[deprecated(
    since = "0.1.3",
    note = "For controls, use compute_control_text_baseline_y() instead. \
            This function is retained for list cells and content-dependent centering."
)]
pub fn text_top_y_in_rect(rect: &RectF, run: &GlyphRun) -> f32 {
    rect.y + (rect.height - run.height) / 2.0
}

/// Compute text top Y for vertical centering given explicit coordinates.
///
/// Use this when you have Y and height values but not a full RectF.
#[inline]
pub fn text_top_y_centered(container_y: f32, container_height: f32, text_height: f32) -> f32 {
    container_y + (container_height - text_height) / 2.0
}

/// Centers a line box and adds a correction, returning an offset from the top.
///
/// # Deprecation Notice
/// For control captions, use [`compute_control_text_baseline_y`] with the
/// actual ascent and descent. A line box can include extra spacing. Centering
/// it can put glyphs against or beyond the control edge.
///
/// # When to Still Use This Function
/// Existing code can retain this calculation for line spacing or multiline
/// flow. For a line box without a correction, use [`text_top_y_centered`]
/// with a zero origin to obtain the relative offset.
///
/// # When NOT to Use This Function
/// Do not use line height to place text in buttons, fields or other controls.
/// SPEC-HAL-092 Section 8A supersedes Section 8 for control placement.
///
/// # Usage
/// ```
/// use halcyon::core::text_engine::text_top_y_centered;
///
/// assert_eq!(text_top_y_centered(0.0, 26.0, 18.0), 4.0);
/// ```
#[inline]
#[deprecated(
    since = "0.1.4",
    note = "For control text placement, use compute_control_text_baseline_y() instead. \
            line_height centering causes glyph-to-edge clipping. \
            This function is retained for layout spacing calculations only."
)]
pub fn compute_control_text_top_y(control_height: f32, line_height: f32, baseline_correction: f32) -> f32 {
    (control_height - line_height) / 2.0 + baseline_correction
}

/// Returns the baseline relative to the top of a control's content box.
///
/// # INV-TYPO-CTRL-1 (SPEC-HAL-092 Section 8A)
/// Center the metric box using ascent and descent. Reserve line height for spacing.
///
/// # INV-TYPO-CTRL-2
/// The caller must provide room for the shifted metrics. This helper does not clamp.
///
/// # Contract
/// Use [`TypographySpec::baseline_offset`](crate::core::theme::TypographySpec::baseline_offset) once.
///
/// # Inputs (logical space)
/// - `control_height` is the available content height.
/// - `ascent` and `descent` are positive distances above and below the baseline.
/// - `baseline_offset` moves the baseline down for positive values and up for negative values.
///
/// # Output
/// Add the content top and subtract the run's ascent once for [`TextEngine::draw`].
///
/// # Usage
///
/// ```
/// use halcyon::core::text_engine::compute_control_text_baseline_y;
///
/// assert_eq!(compute_control_text_baseline_y(24.0, 11.0, 3.0, 0.0), 16.0);
/// assert_eq!(compute_control_text_baseline_y(24.0, 11.0, 3.0, -1.0), 15.0);
/// ```
///
/// ```no_run
/// use halcyon::core::paint::{Color, ZIndex};
/// use halcyon::prelude::{GlyphRun, PaintContext, RectF, compute_control_text_baseline_y};
///
/// fn draw_caption(cx: &mut PaintContext<'_>, rect: RectF, run: &GlyphRun, color: Color, z: ZIndex) {
///     let offset = cx.theme.typography.baseline_offset;
///     let text_top_y = rect.y + compute_control_text_baseline_y(rect.height, run.ascent, run.descent, offset) - run.ascent;
///
///     cx.text_engine.draw(run, rect.x, text_top_y, color, z, cx.scene);
/// }
/// ```
///
/// # CANONICAL HELPER (SPEC-HAL-092 Section 8A)
/// Use this helper for control baselines. Leave physical pixel snapping to the renderer.
#[inline]
pub fn compute_control_text_baseline_y(control_height: f32, ascent: f32, descent: f32, baseline_offset: f32) -> f32 {
    // Center actual glyph box (ascent + descent), not line_height
    let glyph_height = ascent + descent;
    let top = (control_height - glyph_height) * 0.5;
    // Baseline = top of glyph box + ascent
    top + ascent + baseline_offset
}

/// Minimum content row that contains the font under the existing optical baseline.
pub(crate) fn compute_control_line_height(configured: f32, metrics: &TextMetrics, baseline_offset: f32) -> f32 {
    configured
        .max(metrics.line_height)
        .max(metrics.ascent + metrics.descent + 2.0 * baseline_offset.abs())
}

/// Vertical font metrics in logical pixels at the requested font size.
///
/// Layout uses these distances to place text relative to the baseline.
/// The renderer handles physical scaling. Changing a component does not
/// recalculate or validate the stored line height.
#[derive(Debug, Clone, Copy)]
pub struct TextMetrics {
    /// Distance above the baseline, positive upward.
    pub ascent: f32,

    /// Distance below the baseline, positive downward.
    pub descent: f32,

    /// Additional spacing between lines in logical pixels.
    pub line_gap: f32,

    /// Total line height in logical pixels, given by `ascent + descent + line_gap`.
    pub line_height: f32,
}

/// Connects layout and paint to an engine's text and font data.
///
/// Use [`Self::measure`] for dimensions, [`Self::shape`] for positioned glyphs
/// and [`Self::draw`] to emit the run at the origin chosen by layout. Engines
/// can also support explicit font bindings, paragraph styles and effects on
/// source ranges. Check the result of each optional operation.
pub trait TextEngine {
    /// Returns the active shaping scale to use for `LayoutParams::scale` when
    /// reproducing catalog paragraph runs with this engine.
    ///
    /// Engines that report a scale return `InvalidScale` unless it is finite
    /// and positive. The default returns `UnsupportedTypography`.
    fn current_shaping_scale(&self) -> Result<f32, TextInputError> {
        Err(TextInputError::UnsupportedTypography)
    }

    /// Returns an immutable snapshot of the faces admitted by the font owner
    /// under HAL049 §15. The catalog exposes no native handles.
    ///
    /// The default returns `None`. Ordinary text operations remain available
    /// without a catalog.
    fn font_face_catalog(&self) -> Option<crate::platform::font_manager::FontFaceCatalog> {
        None
    }

    /// Shapes the supplied text at the requested logical size using the face
    /// and cluster spacing in the [`TextBinding`].
    ///
    /// The default returns `UnsupportedTypography`.
    fn shape_bound_text(&mut self, _text: &str, _font_size: f32, _binding: &TextBinding) -> Result<GlyphRun, TextInputError> {
        Err(TextInputError::UnsupportedTypography)
    }

    /// Reconstructs a glyph run at the engine's current shaping scale for
    /// `ParagraphLayoutEngine::shape_laid_out_run`. Supply the original
    /// `Paragraph` and the `Run` produced by laying it out.
    ///
    /// The default returns `UnsupportedTypography`.
    fn shape_laid_out_paragraph_run(
        &mut self,
        _paragraph: &crate::core::paragraph::Paragraph,
        _run: &crate::core::paragraph::Run,
    ) -> Result<GlyphRun, TextInputError> {
        Err(TextInputError::UnsupportedTypography)
    }

    /// Returns logical font metrics for the face in the [`TextBinding`] at the
    /// requested size. The default returns `UnsupportedTypography`.
    fn metrics_bound_text(&mut self, _font_size: f32, _binding: &TextBinding) -> Result<TextMetrics, TextInputError> {
        Err(TextInputError::UnsupportedTypography)
    }

    /// Resolves a paragraph style into the actual font binding and logical
    /// size in [`ResolvedTextStyle`]. The default returns `UnsupportedTypography`.
    fn resolve_text_style(&self, _style: &crate::core::paragraph::TextStyle) -> Result<ResolvedTextStyle, TextInputError> {
        Err(TextInputError::UnsupportedTypography)
    }

    /// Shapes text with an optional paragraph style.
    ///
    /// With `None`, the default calls [`Self::shape`] at `default_size` and returns
    /// `Ok(run)`. It rejects `Some(style)` with `UnsupportedTypography`.
    fn shape_styled(&mut self, text: &str, style: Option<&crate::core::paragraph::TextStyle>, default_size: f32) -> Result<GlyphRun, TextInputError> {
        match style {
            None => Ok(self.shape(text, default_size)),
            Some(_) => Err(TextInputError::UnsupportedTypography),
        }
    }

    /// Returns logical font metrics for an optional paragraph style.
    ///
    /// With `None`, the default calls [`Self::font_metrics`] at `default_size`
    /// and returns `Ok(metrics)`. It rejects `Some(style)` with `UnsupportedTypography`.
    fn metrics_styled(&mut self, style: Option<&crate::core::paragraph::TextStyle>, default_size: f32) -> Result<TextMetrics, TextInputError> {
        match style {
            None => Ok(self.font_metrics(default_size)),
            Some(_) => Err(TextInputError::UnsupportedTypography),
        }
    }

    /// Offers a lease on the immutable font data needed to reproduce historical
    /// text. The lease retains neither shaped glyphs nor glyph atlas storage.
    ///
    /// The default returns `None`, so this engine admits no historical text.
    fn presentation_text_generation(&self) -> Option<TextGenerationLease> {
        None
    }

    /// Returns the `(width, height)` of `text` at `font_size` in logical pixels.
    ///
    /// The engine may shape the text to measure it. These dimensions need
    /// not be tight bounds around the visible ink.
    fn measure(&mut self, text: &str, font_size: f32) -> (f32, f32);

    /// Returns ascent, descent, line gap and line height in logical pixels for
    /// the supplied text and font size.
    fn metrics(&mut self, text: &str, font_size: f32) -> TextMetrics;

    /// Returns logical font metrics for layouts that must remain independent
    /// of text content. The default calls [`Self::metrics`] with an empty string.
    fn font_metrics(&mut self, font_size: f32) -> TextMetrics {
        self.metrics("", font_size)
    }

    /// Shapes `text` at `font_size` into a [`GlyphRun`] with logical positions
    /// and advances. Use [`Self::shape_bound_text`] to request a specific binding.
    fn shape(&mut self, text: &str, font_size: f32) -> GlyphRun;

    /// Emits a shaped run to `sink` in the supplied color. The logical point
    /// `(x, y)` locates the top-left of the text box. For baseline placement,
    /// subtract the run's ascent from the desired baseline to obtain `y`.
    ///
    /// The producer chooses `z_index`. The engine forwards it unchanged.
    fn draw(&mut self, run: &GlyphRun, x: f32, y: f32, color: Color, z_index: ZIndex, sink: &mut dyn PaintSink);

    /// Checks a nonempty UTF-8 byte range against the complete current bound
    /// run. The range must cover whole graphemes and shaped source clusters.
    ///
    /// Each returned cluster carries its original byte range and its unscaled
    /// ink bounds, if any. The default returns `UnsupportedEngine`.
    fn qualify_source_range(&mut self, _run: &GlyphRun, _utf8: std::ops::Range<usize>) -> Result<QualifiedTextClusterRange, TextRangeEffectError> {
        Err(TextRangeEffectError::UnsupportedEngine)
    }

    /// Paints a complete bound run with effects on disjoint source ranges.
    /// Positions and advances stay as shaped. A rejected request emits no text node.
    ///
    /// With no effects, the default calls [`Self::draw`] at the top-left `origin`
    /// and returns `Ok(())`. It rejects nonempty effects with `UnsupportedEngine`.
    fn draw_with_source_range_effects(
        &mut self,
        run: &GlyphRun,
        origin: Point,
        color: Color,
        z_index: ZIndex,
        effects: &[TextSourceRangeEffect],
        sink: &mut dyn PaintSink,
    ) -> Result<(), TextRangeEffectError> {
        if effects.is_empty() {
            self.draw(run, origin.x, origin.y, color, z_index, sink);
            return Ok(());
        }
        Err(TextRangeEffectError::UnsupportedEngine)
    }

    /// Checks a UTF-8 byte range of whole source clusters in a current,
    /// already shaped non-editable run. The geometry borrows that run and
    /// gives ink bounds relative to the top-left origin used by [`Self::draw`].
    ///
    /// The default returns `UnsupportedEngine`.
    fn source_ink_geometry<'run>(&mut self, _run: &'run GlyphRun, _range: std::ops::Range<usize>) -> Result<SourceInkGeometry<'run>, SourceInkError> {
        Err(SourceInkError::UnsupportedEngine)
    }

    /// Draws a complete run with disjoint foreground effects. If any step
    /// fails, the engine returns the error without emitting a text node.
    ///
    /// With no effects, the default calls [`Self::draw`] and returns `Ok(())`
    /// without first checking the origin or looking up a catalog.
    ///
    /// For nonempty effects, the default first rejects a nonfinite origin
    /// with `InvalidGeometry`, then requires a catalog or returns `UnsupportedEngine`.
    /// It checks each effect against the run and catalog before calling
    /// [`Self::draw_with_source_range_effects`], which can still refuse the draw.
    fn draw_with_source_ink(
        &mut self,
        run: &GlyphRun,
        origin: Point,
        color: Color,
        z_index: ZIndex,
        effects: &[SourceInkEffect<'_>],
        sink: &mut dyn PaintSink,
    ) -> Result<(), SourceInkError> {
        // Ordinary drawing needs no effect geometry or catalog.
        if effects.is_empty() {
            self.draw(run, origin.x, origin.y, color, z_index, sink);
            return Ok(());
        }

        // Local ink bounds need a finite translation to the paint origin.
        if !origin.x.is_finite() || !origin.y.is_finite() {
            return Err(SourceInkError::InvalidGeometry);
        }

        // Resolve every effect against one catalog snapshot before emitting text.
        let catalog = self.font_face_catalog().ok_or(SourceInkError::UnsupportedEngine)?;
        let effects = effects.iter().map(|effect| effect.for_run(run, &catalog)).collect::<Result<Vec<_>, _>>()?;
        self.draw_with_source_range_effects(run, origin, color, z_index, &effects, sink)
    }

    /// Paints background spans before the run's glyphs in the text pass
    /// (SPEC-EXIT-A1). Span offsets are relative to the same logical top-left
    /// origin `(x, y)` as the glyphs. The producer supplies one shared `z_index`
    /// for the ordered run.
    fn draw_with_backgrounds(
        &mut self,
        run: &GlyphRun,
        x: f32,
        y: f32,
        color: Color,
        backgrounds: Vec<TextBackgroundSpan>,
        z_index: ZIndex,
        sink: &mut dyn PaintSink,
    );

    /// Borrows the engine's text shaper for paragraph layout when the engine
    /// exposes one. The default returns `None`.
    fn shaper(&self) -> Option<&TextShaper> {
        None
    }
}

// =============================================================================
// TEXT DEBUG OVERLAY (Visual Truth Probe)
// =============================================================================
//
// Enable via: HALCYON_TEXT_DEBUG=1
//
// Draws diagnostic lines for every text placement:
// - Control rect bounds (cyan border)
// - Computed baseline (green line)
// - Glyph box top/bottom derived from ascent/descent (magenta lines)
// =============================================================================

/// Check if text debug overlay is enabled via environment variable.
#[inline]
pub fn text_debug_enabled() -> bool {
    use std::sync::OnceLock;
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("HALCYON_TEXT_DEBUG").map(|v| v == "1").unwrap_or(false))
}

/// Draw text placement debug overlay.
///
/// Call this after drawing text to visualize the placement geometry.
///
/// # Arguments
/// * `scene` - Scene builder to draw into
/// * `control_rect` - The control's content rect (bounding box)
/// * `text_top_y` - The Y coordinate passed to draw() (top of text box)
/// * `baseline_y` - The computed baseline Y
/// * `metrics` - Font metrics used for placement (ascent, descent)
/// * `layer` - Z-layer for overlay (should be above text)
pub fn draw_text_debug_overlay(sink: &mut dyn PaintSink, control_rect: RectF, text_top_y: f32, baseline_y: f32, metrics: &TextMetrics, layer: u32) {
    if !text_debug_enabled() {
        return;
    }

    let cyan = Color::from_srgb(0.0, 1.0, 1.0, 0.8);
    let green = Color::from_srgb(0.0, 1.0, 0.0, 0.8);
    let magenta = Color::from_srgb(1.0, 0.0, 1.0, 0.6);

    // Control rect bounds (cyan border) - draw as 4 edge rects
    let bw = 1.0; // border width
    // Top edge
    sink.push_rect(RectF::new(control_rect.x, control_rect.y, control_rect.width, bw), cyan, layer, None);
    // Bottom edge
    sink.push_rect(RectF::new(control_rect.x, control_rect.y + control_rect.height - bw, control_rect.width, bw), cyan, layer, None);
    // Left edge
    sink.push_rect(RectF::new(control_rect.x, control_rect.y, bw, control_rect.height), cyan, layer, None);
    // Right edge
    sink.push_rect(RectF::new(control_rect.x + control_rect.width - bw, control_rect.y, bw, control_rect.height), cyan, layer, None);

    // Baseline (green line)
    sink.push_rect(RectF::new(control_rect.x, baseline_y, control_rect.width, 1.0), green, layer + 1, None);

    // Glyph box top (magenta line) - derived from text_top_y
    sink.push_rect(RectF::new(control_rect.x, text_top_y, control_rect.width, 1.0), magenta, layer, None);

    // Glyph box bottom (magenta line) - baseline + descent
    let glyph_bottom_y = baseline_y + metrics.descent;
    sink.push_rect(RectF::new(control_rect.x, glyph_bottom_y, control_rect.width, 1.0), magenta, layer, None);
}
