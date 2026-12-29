//! SPEC-HAL-052 Consumer: Text Layout Cache
//!
//! Caches shaped lines and cluster boundaries for the TextEdit widget.
//! Invalidates when document version or layout width changes.

// Local cache rules for editable geometry under SPEC-HAL-052 and SPEC-HAL-109.
//
// INV-TEXT-GEOM-CACHE-ONLY / INV-TEXT-NO-PAINT-MEASURE: Layout preparation owns
// geometry production. Paint and event handlers must use cached caret,
// selection and hit-test geometry. Paint shaping for rendering is separate
// from measuring or shaping text to derive geometry.
//
// INV-TEXT-BOUNDARY-LOOKUP: Use caret_x_for_byte() or boundaries() for
// cached caret and selection positions.
//
// INV-TEXT-LINE-Y-LOOKUP: Use line_y() for line starts. It sums cached heights.
//
// INV-TEXT-CACHE-FRESHNESS (K.INV1): Rebuild after mutation before reading
// geometry. A matching byte length establishes only length equality.

use crate::{
    core::{
        editing::ClusterBoundary,
        paint::Color,
        paragraph::{LayoutParams, Line, Paragraph, ParagraphLayoutEngine, Run, TextStyle},
        text_engine::{GlyphRun, TextBinding, TextEngine, TextInputError, TextMetrics, UiText},
    },
    platform::font_manager::FontFaceCatalog,
};

/// Cached shaped lines, cluster boundaries and metrics for editable text geometry.
///
/// The layout owner must rebuild after document changes before geometry is read.
/// [`Self::needs_rebuild`] compares the version and width bits. The length check
/// [`Self::is_fresh_for_doc_len`] compares byte lengths only. Shaped geometry
/// queries check a separate stale flag when debug assertions are enabled.
/// The caller is responsible for freshness in every build.
pub struct TextLayoutCache {
    // Final lines, cluster boundaries and the version and width they represent.
    lines:          Vec<Line>,
    boundaries:     Vec<ClusterBoundary>,
    cached_version: u64,
    cached_width:   f32,

    // Style inputs and cached measurements.
    font_size:       f32,
    ui_font:         Option<crate::platform::font_manager::DesktopFont>,
    color:           Color,
    content_height:  f32,
    content_width:   f32,
    line_height:     f32,
    cached_doc_len:  usize,
    caret_thickness: f32,

    // HAL049 §18: immutable typography identity, shared by geometry and Paint.
    cached_catalog:      Option<FontFaceCatalog>,
    cached_primary:      Option<TextBinding>,
    cached_metrics:      [u32; 4],
    typography_revision: u64,

    // Debug geometry queries check this flag. A successful rebuild clears it.
    #[cfg(debug_assertions)]
    is_stale: bool,
}

impl std::fmt::Debug for TextLayoutCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Catalog/face Debug includes complete admitted font bytes. Cache
        // diagnostics describe derived geometry and identity, never that backing.
        f.debug_struct("TextLayoutCache")
            .field("lines", &self.lines)
            .field("boundaries", &self.boundaries)
            .field("cached_version", &self.cached_version)
            .field("cached_width", &self.cached_width)
            .field("font_size", &self.font_size)
            .field("color", &self.color)
            .field("content_height", &self.content_height)
            .field("content_width", &self.content_width)
            .field("line_height", &self.line_height)
            .field("cached_doc_len", &self.cached_doc_len)
            .field("caret_thickness", &self.caret_thickness)
            .field("typography_revision", &self.typography_revision)
            .finish_non_exhaustive()
    }
}

impl TextLayoutCache {
    /// Create an empty cache with the supplied font size and color.
    ///
    /// The initial version and width keys are `u64::MAX` and `-1.0`.
    /// Byte length and typography revision start at zero. Line height starts
    /// at `font_size * 1.2`, caret thickness at `2.0`, and the debug flag
    /// starts stale.
    pub fn new(font_size: f32, color: Color) -> Self {
        Self {
            lines: Vec::new(),
            boundaries: Vec::new(),
            cached_version: u64::MAX,
            cached_width: -1.0,
            font_size,
            ui_font: None,
            color,
            content_height: 0.0,
            content_width: 0.0,
            line_height: font_size * 1.2,
            cached_doc_len: 0,
            caret_thickness: 2.0,
            cached_catalog: None,
            cached_primary: None,
            cached_metrics: [0; 4],
            typography_revision: 0,
            #[cfg(debug_assertions)]
            is_stale: true,
        }
    }

    /// Return whether the document version or exact layout-width bits differ
    /// from the stored keys.
    ///
    /// Typography, byte length and the debug stale flag are checked separately.
    pub fn needs_rebuild(&self, document_version: u64, layout_width: f32) -> bool {
        self.cached_version != document_version || self.cached_width.to_bits() != layout_width.to_bits()
    }

    fn typography(&self, engine: &mut dyn TextEngine) -> Result<(Option<FontFaceCatalog>, Option<TextBinding>, TextMetrics), TextInputError> {
        // Check the font size before querying typography.
        if !self.font_size.is_finite() || self.font_size <= 0.0 {
            return Err(TextInputError::InvalidFontSize);
        }

        // Resolve the primary binding and match it against the registered catalog.
        let catalog = engine.font_face_catalog();
        let desktop = catalog.as_ref().and_then(|catalog| self.ui_text().binding(catalog));
        let metrics = if let Some(binding) = &desktop {
            engine.metrics_bound_text(self.font_size, binding)?
        } else {
            engine.metrics("", self.font_size)
        };
        let primary = if let Some(catalog) = &catalog {
            let binding = match desktop {
                Some(binding) => binding,
                None => engine.resolve_text_style(&TextStyle::default().with_size(self.font_size))?.binding,
            };
            if catalog.get(binding.face().font_id()).is_none_or(|face| face.binding != *binding.face()) {
                return Err(TextInputError::FontUnavailable);
            }

            Some(binding)
        } else {
            None
        };

        // Registered layout requires finite metrics and a positive line height.
        if catalog.is_some()
            && (![metrics.ascent, metrics.descent, metrics.line_gap, metrics.line_height]
                .into_iter()
                .all(f32::is_finite)
                || metrics.line_height <= 0.0)
        {
            return Err(TextInputError::PositionOverflow);
        }

        Ok((catalog, primary, metrics))
    }

    fn metrics_key(metrics: TextMetrics) -> [u32; 4] {
        [
            metrics.ascent.to_bits(),
            metrics.descent.to_bits(),
            metrics.line_gap.to_bits(),
            metrics.line_height.to_bits(),
        ]
    }

    // INV-EDIT-CACHE-IDENTITY: Compare catalog generation, primary binding and
    // metric bits independently of the document and width keys.
    pub(crate) fn typography_changed(&self, engine: &mut dyn TextEngine) -> Result<bool, TextInputError> {
        let (catalog, primary, metrics) = self.typography(engine)?;
        let same_catalog = match (&catalog, &self.cached_catalog) {
            (Some(a), Some(b)) => a.same_generation(b),
            (None, None) => true,
            _ => false,
        };

        Ok(!same_catalog || primary != self.cached_primary || Self::metrics_key(metrics) != self.cached_metrics)
    }

    pub(crate) fn typography_revision(&self) -> u64 {
        self.typography_revision
    }

    /// Get the cached layout width.
    ///
    /// Used by TextArea to check if width has changed for tight-width rebuild logic.
    #[inline]
    pub fn cached_width(&self) -> f32 {
        self.cached_width
    }

    /// Return whether `doc_len` equals the cached document length in bytes.
    ///
    /// This compares length only. The caller still needs current layout for
    /// the document before querying geometry.
    #[inline]
    pub fn is_fresh_for_doc_len(&self, doc_len: usize) -> bool {
        self.cached_doc_len == doc_len
    }

    /// K.INV1: Get cached document length for debug assertions.
    #[inline]
    pub fn cached_doc_len(&self) -> usize {
        self.cached_doc_len
    }

    /// Mark cached geometry stale after document mutation.
    ///
    /// With debug assertions enabled, geometry queries check this flag and a
    /// successful rebuild clears it. This method is a no-op with debug
    /// assertions disabled. Rebuild keys are maintained separately.
    #[inline]
    pub fn mark_stale(&mut self) {
        #[cfg(debug_assertions)]
        {
            self.is_stale = true;
        }
    }

    // Check the stale flag and label the diagnostic with the query's context.
    #[cfg(debug_assertions)]
    #[inline]
    fn assert_fresh(&self, context: &str) {
        assert!(
            !self.is_stale,
            "[{}] TextLayoutCache STALE: mark_stale() was called but rebuild() was not. \
             Geometry read after mutation without layout rebuild is forbidden.",
            context
        );
    }

    // Freshness is a caller precondition when debug assertions are disabled.
    #[cfg(not(debug_assertions))]
    #[inline]
    fn assert_fresh(&self, _context: &str) {}

    /// Rebuild the cached geometry and keys for the supplied text and width.
    ///
    /// Use a positive logical width. Positive infinity leaves the width
    /// unbounded. With a catalog, the rebuild requires a matching binding and
    /// qualified metrics. With no catalog it uses the engine's shaper when
    /// available, or prepares one empty line when the engine has no shaper.
    ///
    /// The layout owner rebuilds before geometry is read.
    ///
    /// # Panics
    ///
    /// Panics if preparing the replacement cache fails. This includes NaN or
    /// nonpositive widths, nonfinite or nonpositive font sizes, and registered
    /// typography or layout errors.
    pub fn rebuild(&mut self, text: &str, document_version: u64, layout_width: f32, text_engine: &mut dyn TextEngine) {
        self.try_rebuild(text, document_version, layout_width, text_engine)
            .expect("UI-TYPOGRAPHY-INPUT: editable registered layout failed");
    }

    // HAL049 §18 / HAL383: Prepare derived values before replacing the cache.
    // The registered path propagates its binding and layout errors.
    pub(crate) fn try_rebuild(&mut self, text: &str, document_version: u64, layout_width: f32, text_engine: &mut dyn TextEngine) -> Result<(), TextInputError> {
        // Accept positive infinity for unbounded width. Reject NaN and nonpositive widths.
        if layout_width.is_nan() || layout_width <= 0.0 {
            return Err(TextInputError::PositionOverflow);
        }

        // Qualify typography and compute its next revision before layout.
        let (catalog, primary, metrics) = self.typography(text_engine)?;
        let same_catalog = match (&catalog, &self.cached_catalog) {
            (Some(a), Some(b)) => a.same_generation(b),
            (None, None) => true,
            _ => false,
        };
        let typography_revision = if same_catalog && primary == self.cached_primary && Self::metrics_key(metrics) == self.cached_metrics {
            self.typography_revision
        } else {
            self.typography_revision.checked_add(1).ok_or(TextInputError::PositionOverflow)?
        };

        // Prepare the paragraph and parameters for the selected layout path.
        let paragraph = Paragraph::from_plain_text(text.to_string(), self.font_size, self.color);
        let params = LayoutParams {
            max_width:         if layout_width.is_finite() { layout_width } else { f32::INFINITY },
            scale:             1.0,
            canonical_metrics: metrics,
        };

        let lines = if let Some(catalog) = &catalog {
            let id = primary.as_ref().ok_or(TextInputError::FontUnavailable)?.face().font_id();
            if self.ui_font.is_some() && catalog.desktop_font(id).is_some() {
                ParagraphLayoutEngine::try_layout_with_primary(&paragraph, catalog, id, &params)?
            } else {
                ParagraphLayoutEngine::try_layout_with_catalog(&paragraph, catalog, id, &params)?
            }
        } else if let Some(shaper) = text_engine.shaper() {
            ParagraphLayoutEngine::layout(&paragraph, shaper, &params)
        } else {
            // Fallback for engines without shaper
            vec![Line::empty(metrics)]
        };

        // Derive cluster boundaries and extents from the final lines.
        // The width includes the trailing caret allowance (S1.INV5 and S1.INV6).
        let boundaries = ClusterBoundary::build_from_lines(&lines, text);
        let content_height: f32 = lines.iter().map(|line| line.height).sum();
        let content_width = lines.iter().map(|line| line.width).fold(0.0_f32, f32::max) + self.caret_thickness;

        // Validate registered geometry before replacing any cached values.
        if catalog.is_some() && (!content_height.is_finite() || !content_width.is_finite() || boundaries.iter().any(|boundary| !boundary.x_logical.is_finite()))
        {
            return Err(TextInputError::PositionOverflow);
        }

        // INV-EDIT-FACE-COHERENCE / INV-EDIT-CLUSTER-COHERENCE: one atomic
        // publication of the exact final runs and their original boundary map.
        self.lines = lines;
        self.boundaries = boundaries;
        self.content_height = content_height;
        self.content_width = content_width;
        self.line_height = metrics.line_height;
        self.cached_catalog = catalog;
        self.cached_primary = primary;
        self.cached_metrics = Self::metrics_key(metrics);
        self.typography_revision = typography_revision;

        // DEBUG: Trace line layout (gated via HAL_DEBUG_LAYOUT_CACHE)
        {
            static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *ENABLED.get_or_init(|| std::env::var_os("HAL_DEBUG_LAYOUT_CACHE").is_some()) {
                eprintln!(
                    "[LAYOUT_CACHE] layout_width={:.1}, lines={}, content_height={:.1}, max_line_width={:.1}",
                    layout_width,
                    self.lines.len(),
                    self.content_height,
                    self.lines.iter().map(|l| l.width).fold(0.0_f32, |a, b| a.max(b))
                );
            }
        }

        // Record the keys for the newly published layout.
        self.cached_version = document_version;
        self.cached_width = layout_width;
        self.cached_doc_len = text.len();

        // Clear the debug stale flag after publishing geometry and keys.
        #[cfg(debug_assertions)]
        {
            self.is_stale = false;
        }

        Ok(())
    }

    // Shape the final run using its source, face and direction with the cached catalog.
    pub(crate) fn shape_run(&self, text: &str, run: &Run, engine: &mut dyn TextEngine) -> Result<GlyphRun, TextInputError> {
        ParagraphLayoutEngine::shape_uniform_run(text, run, self.cached_catalog.as_ref(), engine)
    }

    // The registered whole-string motion path needs one matching binding and shape.
    pub(crate) fn matches_single_run(&self, run: &GlyphRun) -> bool {
        // The path with no catalog has no registered binding to compare.
        if self.cached_catalog.is_none() {
            return true;
        }

        // A registered run must carry the binding being compared.
        let Some(binding) = run.binding.as_ref() else {
            return false;
        };

        // Match the run's face binding against the cached catalog entry.
        if self
            .cached_catalog
            .as_ref()
            .unwrap()
            .get(binding.face().font_id())
            .is_none_or(|face| face.binding != *binding.face())
        {
            return false;
        }

        // Check the line count, byte length, font size and width before inspecting runs.
        if self.lines.len() != 1 || self.cached_doc_len != run.text.len() || self.font_size != run.font_size || (self.lines[0].width - run.width).abs() > 0.001
        {
            return false;
        }

        // Check the face and cluster gap before comparing glyphs.
        let runs = &self.lines[0].runs;
        if runs
            .iter()
            .any(|r| r.font_id != binding.face().font_id() || r.style.cluster_gap != binding.cluster_gap())
        {
            return false;
        }

        runs.iter().map(|r| r.glyphs.len()).sum::<usize>() == run.glyphs.len()
            && runs
                .iter()
                .flat_map(|r| &r.glyphs)
                .zip(&run.glyphs)
                .all(|(a, b)| a.glyph_id == b.id && (a.advance - b.advance).abs() <= 0.001)
    }

    /// Borrow the cached shaped lines.
    pub fn lines(&self) -> &[Line] {
        self.assert_fresh("lines");
        &self.lines
    }

    /// Borrow the cached cluster boundaries for caret, selection and hit-test geometry.
    pub fn boundaries(&self) -> &[ClusterBoundary] {
        self.assert_fresh("boundaries");
        &self.boundaries
    }

    /// Return the cached sum of the laid-out line heights.
    pub fn content_height(&self) -> f32 {
        self.assert_fresh("content_height");
        self.content_height
    }

    /// Return the cached horizontal extent, computed as the maximum line
    /// width starting at zero plus the caret thickness used for that rebuild.
    pub fn content_width(&self) -> f32 {
        self.assert_fresh("content_width");
        self.content_width
    }

    /// Return the cached line-height metric.
    pub fn line_height(&self) -> f32 {
        self.assert_fresh("line_height");
        self.line_height
    }

    /// Get font size.
    pub fn font_size(&self) -> f32 {
        self.font_size
    }

    /// Get text color.
    pub fn color(&self) -> Color {
        self.color
    }

    /// Store the font size when its bits differ and set the cached version key
    /// to `u64::MAX`. Font-size validation occurs during rebuild.
    pub fn set_font_size(&mut self, size: f32) {
        if self.font_size.to_bits() != size.to_bits() {
            self.font_size = size;
            self.cached_version = u64::MAX;
        }
    }

    pub(crate) fn set_ui_text(&mut self, request: UiText) {
        self.set_font_size(request.size);
        self.ui_font = request.font;
    }

    pub(crate) fn ui_text(&self) -> UiText {
        UiText::new(self.font_size, self.ui_font)
    }

    pub(crate) fn shape_primary(&self, engine: &mut dyn TextEngine, text: &str) -> GlyphRun {
        self.ui_text().shape(engine, text)
    }

    /// Resolve motion's verifier against the same immutable bytes used by this run.
    pub(crate) fn shaper_for_run<'a>(&'a self, engine: &'a dyn TextEngine, run: &GlyphRun) -> Option<&'a crate::core::text_shaper::TextShaper> {
        let face = run.binding.as_ref().map(TextBinding::face);
        if let Some(face) = face
            && let Some(entry) = self.cached_catalog.as_ref().and_then(|catalog| catalog.get(face.font_id()))
            && entry.binding == *face
        {
            return Some(&entry.shaper);
        }

        engine.shaper()
    }

    /// Store the color for future layout. Cached run styles come from the last rebuild.
    pub fn set_color(&mut self, color: Color) {
        self.color = color;
    }

    /// Store the caller's caret thickness when its bits differ and set the
    /// cached version key to `u64::MAX`. Rebuilding uses the stored thickness
    /// to calculate content width.
    pub fn set_caret_thickness(&mut self, thickness: f32) {
        if self.caret_thickness.to_bits() != thickness.to_bits() {
            self.caret_thickness = thickness;
            self.cached_version = u64::MAX;
        }
    }

    /// Return the stored caret thickness used for content width on the next rebuild.
    pub fn caret_thickness(&self) -> f32 {
        self.caret_thickness
    }

    /// Set the cached version key to `u64::MAX` and mark geometry stale when
    /// debug assertions are enabled. The cache retains its derived data.
    pub fn invalidate(&mut self) {
        self.cached_version = u64::MAX;
        #[cfg(debug_assertions)]
        {
            self.is_stale = true;
        }
    }

    /// Sum the stored heights of lines before `line_index`.
    ///
    /// An index at or beyond the number of stored lines returns the sum of all
    /// stored line heights.
    pub fn line_y(&self, line_index: usize) -> f32 {
        self.assert_fresh("line_y");
        self.lines.iter().take(line_index).map(|l| l.height).sum()
    }

    /// Return the number of cached lines, with a minimum of one.
    pub fn line_count(&self) -> usize {
        self.assert_fresh("line_count");
        self.lines.len().max(1)
    }

    /// Return the first cached logical x coordinate with `byte_start` equal to `byte_pos`.
    ///
    /// Returns `0.0` if no boundary matches.
    pub fn caret_x_for_byte(&self, byte_pos: usize) -> f32 {
        self.assert_fresh("caret_x_for_byte");
        for b in &self.boundaries {
            if b.byte_start == byte_pos {
                return b.x_logical;
            }
        }

        0.0
    }
}

impl Default for TextLayoutCache {
    fn default() -> Self {
        // TODO: Default color should be resolved from theme at point of use
        Self::new(16.0, Color::WHITE)
    }
}

// ============================================================================
// Test Harness Primitives (SPEC-HAL-109 Stage A)
// ============================================================================

#[cfg(any(test, feature = "test-harness"))]
impl TextLayoutCache {
    /// Inject pre-built cluster boundaries for testing.
    /// Bypasses layout() entirely - no text shaping, no engine access.
    pub fn set_boundaries_for_test(&mut self, boundaries: Vec<ClusterBoundary>) {
        self.boundaries = boundaries;
    }

    /// K.INV1: Set cached document length for testing.
    /// Must be called after set_boundaries_for_test to satisfy K.INV1 guards.
    pub fn set_cached_doc_len_for_test(&mut self, doc_len: usize) {
        self.cached_doc_len = doc_len;
    }

    /// Set uniform line heights for testing.
    /// Creates `line_count` lines with the given height.
    pub fn set_lines_for_test(&mut self, line_count: usize, line_height: f32) {
        use crate::core::paragraph::Line;
        self.lines = (0..line_count)
            .map(|_| Line {
                runs:     Vec::new(),
                width:    100.0,
                ascent:   line_height * 0.8,
                descent:  line_height * 0.2,
                height:   line_height,
                baseline: line_height * 0.8,
            })
            .collect();
        self.line_height = line_height;
        self.content_height = line_count as f32 * line_height;
    }

    /// SPEC-HAL-141: Clear staleness flag for testing.
    /// Must be called after injecting test data to allow getter access.
    pub fn clear_stale_for_test(&mut self) {
        #[cfg(debug_assertions)]
        {
            self.is_stale = false;
        }
    }
}
