//! Text shaping with a default face and an immutable catalog of admitted fonts.
//!
//! Use [`FontManagerTextEngine::with_face_catalog`] to select a default face
//! from an existing catalog, or [`FontManagerTextEngine::with_font_id`] for
//! a single registered face whose bytes and ID you already have.
//!
//! [`FontManagerTextEngine::new`] uses bundled Inter. To ask the system font
//! provider for a UI face first, use [`FontManagerTextEngine::new_with_system_ui`].
//! The engine keeps a snapshot of the admitted faces without borrowing a live
//! font manager.

use crate::{
    core::{
        math::Point,
        paint::{Color, PaintSink, TextBackgroundSpan, ZIndex},
        paragraph::{Paragraph, ParagraphLayoutEngine, Run, TextStyle},
        text_engine::{
            FontFaceBinding, GlyphRun, QualifiedTextClusterRange, ResolvedTextStyle, TextBinding, TextEngine, TextInputError, TextMetrics,
            TextRangeEffectError, TextSourceRangeEffect, bound_glyph_run, source_ink,
        },
        text_shaper::TextShaper,
    },
    platform::{
        font_manager::{DesktopFont, FontAsset, FontFaceCatalog, FontLoadError, FontManager, FontWeight},
        system_font_provider,
    },
    renderer::glyph_atlas::GlyphKey,
};
use std::{
    collections::{HashMap, VecDeque},
    hash::{Hash, Hasher},
    sync::Arc,
};

const SHAPE_CACHE_CAPACITY: usize = 4096;

// ============================================================================
// SPEC-HAL-103 Stage 2: FontIdentity - Generic font identification
// ============================================================================

/// Face metadata used with font bytes by [`compute_font_id`].
///
/// This value contains no font data. Creating it does not select, validate
/// or register a face.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontIdentity {
    /// Owned family name used to identify the face.
    pub family_name: String,

    /// PostScript name of the face, when available.
    pub postscript_name: Option<String>,

    /// Weight whose numeric value contributes to the font ID.
    pub weight: FontWeight,

    /// Whether the face is marked as italic.
    pub italic: bool,
}

impl FontIdentity {
    /// Converts the family name to an owned string and stores the supplied
    /// metadata without checking it against font bytes.
    pub fn new(family_name: impl Into<String>, postscript_name: Option<String>, weight: FontWeight, italic: bool) -> Self {
        Self {
            family_name: family_name.into(),
            postscript_name,
            weight,
            italic,
        }
    }

    /// Returns fixed metadata for the bundled regular, upright Inter face.
    /// The family is `Inter` and the PostScript name is `Inter-Regular`.
    /// This operation loads no font bytes.
    pub fn legacy_inter() -> Self {
        Self {
            family_name:     "Inter".to_string(),
            postscript_name: Some("Inter-Regular".to_string()),
            weight:          FontWeight::Regular,
            italic:          false,
        }
    }

    /// Reads face index zero and takes the first decodable family name and
    /// PostScript name independently. Missing names yield `fallback_family`
    /// and `None`, respectively.
    ///
    /// Maps the OS/2 weight with `FontWeight::from_value` and uses `Regular`
    /// if that table is absent. The face supplies the italic flag.
    ///
    /// If parsing fails, the result uses `fallback_family`, no PostScript
    /// name, regular weight and `italic = false`.
    pub fn from_font_data(data: &[u8], fallback_family: &str) -> Self {
        let (family_name, postscript_name, weight, italic) = if let Ok(face) = ttf_parser::Face::parse(data, 0) {
            let family = face
                .names()
                .into_iter()
                .filter(|n| n.name_id == ttf_parser::name_id::FAMILY)
                .find_map(|n| n.to_string())
                .unwrap_or_else(|| fallback_family.to_string());

            let ps_name = face
                .names()
                .into_iter()
                .filter(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
                .find_map(|n| n.to_string());

            let weight = face
                .tables()
                .os2
                .map(|os2| FontWeight::from_value(os2.weight().to_number()))
                .unwrap_or(FontWeight::Regular);
            let italic = face.is_italic();

            (family, ps_name, weight, italic)
        } else {
            (fallback_family.to_string(), None, FontWeight::Regular, false)
        };

        Self {
            family_name,
            postscript_name,
            weight,
            italic,
        }
    }
}

/// Computes the font ID used to match shaping with rasterization.
///
/// `DefaultHasher` receives the family name, PostScript name (empty if absent),
/// numeric weight, italic flag and SHA-256 digest of the complete font bytes,
/// in that order.
///
/// Matching metadata and bytes reproduce the font manager's ID under the
/// same implementation. IDs have no guarantee of global uniqueness or
/// stability across changes to the hash implementation.
pub fn compute_font_id(identity: &FontIdentity, data: &[u8]) -> u64 {
    use sha2::{Digest, Sha256};
    use std::collections::hash_map::DefaultHasher;

    let mut data_hasher = Sha256::new();
    data_hasher.update(data);
    let data_hash = data_hasher.finalize();

    // MUST match FontManager::compute_font_id exactly
    let mut hasher = DefaultHasher::new();
    identity.family_name.hash(&mut hasher);
    identity.postscript_name.as_deref().unwrap_or("").hash(&mut hasher);
    identity.weight.to_value().hash(&mut hasher);
    identity.italic.hash(&mut hasher);
    data_hash.as_slice().hash(&mut hasher);
    hasher.finish()
}

/// Cache key for shaped text results.
#[derive(Clone)]
struct ShapeKey {
    binding:        TextBinding,
    text:           String,
    font_size_bits: u32,
}

impl PartialEq for ShapeKey {
    fn eq(&self, other: &Self) -> bool {
        self.binding == other.binding && self.text == other.text && self.font_size_bits == other.font_size_bits
    }
}

impl Eq for ShapeKey {}

impl Hash for ShapeKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.binding.hash(state);
        self.text.hash(state);
        self.font_size_bits.hash(state);
    }
}

impl ShapeKey {
    fn new(text: &str, font_size: f32, binding: TextBinding) -> Self {
        Self {
            binding,
            text: text.to_string(),
            font_size_bits: font_size.to_bits(),
        }
    }
}

/// Cached shaping result.
struct ShapeCacheEntry {
    run:        GlyphRun,
    metrics:    TextMetrics,
    glyph_keys: Vec<GlyphKey>,
}

/// A [`TextEngine`] that shapes ordinary text with a default face and resolves
/// explicit styles against an immutable [`FontFaceCatalog`].
///
/// The engine retains the default face's bytes and shaper. Each constructor
/// starts with an empty shape cache and a scale of `1.0`. Use
/// [`Self::shape_with_keys`] when the renderer also needs glyph keys.
pub struct FontManagerTextEngine {
    catalog:           crate::platform::font_manager::FontFaceCatalog,
    shaper:            Arc<TextShaper>,
    font_data:         Arc<Vec<u8>>,
    units_per_em:      u16,
    // The renderer must register the same default face under this ID.
    font_id:           u64,
    identity:          FontIdentity,
    shape_cache:       HashMap<ShapeKey, ShapeCacheEntry>,
    shape_cache_order: VecDeque<ShapeKey>,
    scale:             f32,
}

impl FontManagerTextEngine {
    /// Selects `default_id` from the supplied catalog and retains the full
    /// snapshot. The engine shares the selected face's bytes and shaper and
    /// records its metadata.
    ///
    /// Returns `FontUnavailable` if the catalog lacks that ID or the selected
    /// bytes cannot be parsed at face index zero.
    pub fn with_face_catalog(catalog: FontFaceCatalog, default_id: u64) -> Result<Self, TextInputError> {
        let face = catalog.get(default_id).ok_or(TextInputError::FontUnavailable)?;
        let data = face.binding.data().clone();
        let units_per_em = ttf_parser::Face::parse(&data, 0).map_err(|_| TextInputError::FontUnavailable)?.units_per_em();

        let shaper = face.shaper.clone();
        let identity = FontIdentity::new(face.binding.family_name(), Some(face.resolved.postscript_name.clone()), face.binding.weight(), face.binding.italic());

        Ok(Self {
            catalog,
            shaper,
            font_data: data,
            units_per_em,
            font_id: default_id,
            identity,
            shape_cache: HashMap::new(),
            shape_cache_order: VecDeque::new(),
            scale: 1.0,
        })
    }

    /// Clones the immutable catalog snapshot, sharing its admitted face data.
    /// The snapshot exposes no native handles and does not track later
    /// registrations in a font manager.
    pub fn face_catalog(&self) -> FontFaceCatalog {
        self.catalog.clone()
    }

    fn bootstrap_faces(identity: &FontIdentity, font_id: u64, data: Arc<Vec<u8>>) -> FontManager {
        let mut manager = FontManager::new();
        let registered = manager
            .register_font_asset(FontAsset {
                family_name: identity.family_name.clone(),
                weight: identity.weight,
                italic: identity.italic,
                data,
            })
            .expect("primary default face must be admitted");
        assert_eq!(registered, font_id, "primary default identity remains unchanged");
        manager
            .register_default_ui_medium(system_font_provider::load_embedded_inter_medium())
            .expect("embedded Inter Medium must be admitted");
        manager
            .register_ui_caption(system_font_provider::load_embedded_inter_medium_475())
            .expect("embedded Inter 475 must be admitted");
        for font in DesktopFont::ALL {
            manager
                .register_desktop_font(font, system_font_provider::load_desktop_font(font))
                .expect("embedded desktop face must be admitted");
        }

        manager
    }

    /// Uses the bundled regular Inter face as the default. The catalog also
    /// includes the UI medium and caption faces, the additional bundled Inter
    /// styles and the stock desktop faces. The default ID comes from [`compute_font_id`].
    ///
    /// Panics if the default shaper cannot be created, a required face cannot
    /// be admitted or registration changes the default ID.
    pub fn new() -> Self {
        let descriptor = system_font_provider::load_legacy_embedded_inter();
        let font_data = descriptor.data.clone();
        let shaper = Arc::new(TextShaper::from_data(font_data.clone()).expect("Failed to create shaper for legacy Inter font"));
        let units_per_em = ttf_parser::Face::parse(&font_data, 0).map(|f| f.units_per_em()).unwrap_or(1000);

        let identity = FontIdentity::new(descriptor.family_name, Self::extract_postscript_name(&font_data), descriptor.weight, descriptor.italic);
        let font_id = compute_font_id(&identity, &font_data);
        let mut manager = Self::bootstrap_faces(&identity, font_id, font_data.clone());

        // Only the bundled constructor adds these styles to the initial catalog.
        for descriptor in system_font_provider::load_legacy_embedded_inter_styles() {
            manager
                .load_font_memory(descriptor.data, Some(descriptor.family_name))
                .expect("embedded style face must be admitted");
        }

        Self {
            catalog: manager.face_catalog(),
            shaper,
            font_data,
            units_per_em,
            font_id,
            identity,
            shape_cache: HashMap::new(),
            shape_cache_order: VecDeque::new(),
            scale: 1.0,
        }
    }

    /// Asks the system font provider for a UI face and falls back to
    /// [`Self::new`] only when the provider returns `None`.
    ///
    /// A supplied face becomes the default. Its bytes and metadata determine
    /// the ID. This branch adds the bundled UI medium, caption and stock
    /// desktop faces without loading the additional Inter styles.
    ///
    /// Panics if the shaper for a supplied face cannot be created, a required
    /// face cannot be admitted or registration changes the default ID.
    pub fn new_with_system_ui() -> Self {
        if let Some(descriptor) = system_font_provider::load_default_system_ui_font() {
            let font_data = descriptor.data.clone();
            let shaper = Arc::new(TextShaper::from_data(font_data.clone()).expect("Failed to create shaper for SystemUI font"));
            let units_per_em = ttf_parser::Face::parse(&font_data, 0).ok().map(|f| f.units_per_em()).unwrap_or(1000);

            let identity = FontIdentity::new(descriptor.family_name, Self::extract_postscript_name(&font_data), descriptor.weight, descriptor.italic);
            let font_id = compute_font_id(&identity, &font_data);

            return Self {
                catalog: Self::bootstrap_faces(&identity, font_id, font_data.clone()).face_catalog(),
                shaper,
                font_data,
                units_per_em,
                font_id,
                identity,
                shape_cache: HashMap::new(),
                shape_cache_order: VecDeque::new(),
                scale: 1.0,
            };
        }

        Self::new()
    }

    /// Preserve every admitted bootstrap face when constructing the renderer's
    /// existing manager. Copying only the primary face silently loses styles.
    pub(crate) fn bootstrap_font_manager(&self) -> Result<FontManager, FontLoadError> {
        let mut manager = FontManager::new();
        for face in self.catalog.faces() {
            let id = if self.catalog.is_default_ui_medium(face.binding.font_id()) {
                manager.register_default_ui_medium(face.binding.data().clone())?
            } else if self.catalog.is_ui_caption(face.binding.font_id()) {
                manager.register_ui_caption(face.binding.data().clone())?
            } else if let Some(font) = self.catalog.desktop_font(face.binding.font_id()) {
                manager.register_desktop_font(font, face.binding.data().clone())?
            } else {
                manager.register_font_asset(FontAsset {
                    family_name: face.binding.family_name().to_string(),
                    weight:      face.binding.weight(),
                    italic:      face.binding.italic(),
                    data:        face.binding.data().clone(),
                })?
            };
            assert_eq!(id, face.binding.font_id(), "bootstrap face identity remains unchanged");
        }
        Ok(manager)
    }

    /// Returns the first decodable PostScript name from face index zero,
    /// or `None` if parsing fails or no such name can be decoded.
    pub fn extract_postscript_name(data: &[u8]) -> Option<String> {
        ttf_parser::Face::parse(data, 0).ok().and_then(|face| {
            face.names()
                .into_iter()
                .filter(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
                .find_map(|n| n.to_string())
        })
    }

    /// Builds a single-face catalog from shared bytes and a caller-supplied ID.
    /// Pass the same bytes and ID registered for rasterization. This constructor
    /// neither recomputes the ID nor checks it against a font manager.
    ///
    /// Returns `None` if the shaper cannot use the bytes. Otherwise it reads
    /// the metadata with [`FontIdentity::from_font_data`], using `Unknown`
    /// as the fallback family.
    pub fn with_font_id(font_data: Arc<Vec<u8>>, font_id: u64) -> Option<Self> {
        let shaper = Arc::new(TextShaper::from_data(font_data.clone())?);
        let units_per_em = ttf_parser::Face::parse(&font_data, 0).map(|f| f.units_per_em()).unwrap_or(1000);
        let identity = FontIdentity::from_font_data(&font_data, "Unknown");

        Some(Self {
            catalog: FontFaceCatalog::single(
                FontFaceBinding::new(font_id, font_data.clone(), identity.family_name.clone(), identity.weight, identity.italic),
                shaper.clone(),
                identity.postscript_name.clone().unwrap_or_default(),
            ),
            shaper,
            font_data,
            units_per_em,
            font_id,
            identity,
            shape_cache: HashMap::new(),
            shape_cache_order: VecDeque::new(),
            scale: 1.0,
        })
    }

    /// Calls [`compute_font_id`] with family `Inter`, the PostScript name
    /// extracted from `data`, regular weight and `italic = false`.
    #[deprecated(since = "0.1.3", note = "Use compute_font_id() with FontIdentity instead")]
    pub fn compute_font_id_for_inter(data: &[u8]) -> u64 {
        let identity = FontIdentity::new("Inter", Self::extract_postscript_name(data), FontWeight::Regular, false);
        compute_font_id(&identity, data)
    }

    /// Copies the bundled Inter bytes into a new shared buffer on each call.
    pub fn legacy_inter_data() -> Arc<Vec<u8>> {
        system_font_provider::load_legacy_embedded_inter().data
    }

    /// Forwards to [`Self::legacy_inter_data`] for the bundled Inter bytes.
    #[deprecated(since = "0.1.3", note = "Use legacy_inter_data() instead")]
    pub fn embedded_inter_data() -> Arc<Vec<u8>> {
        Self::legacy_inter_data()
    }

    /// Returns the default face ID used by [`Self::shape_with_keys`].
    pub fn font_id(&self) -> u64 {
        self.font_id
    }

    /// Borrows the metadata recorded for the default face.
    pub fn identity(&self) -> &FontIdentity {
        &self.identity
    }

    /// Borrows the shared byte buffer backing the default face.
    pub fn font_data(&self) -> &Arc<Vec<u8>> {
        &self.font_data
    }

    /// Stores the shaping scale without validation or clamping. A change in the
    /// `f32` bit pattern clears the shape cache and its eviction order. Identical
    /// bits leave both intact.
    ///
    /// [`TextEngine::current_shaping_scale`] separately checks that the stored
    /// scale is finite and positive.
    pub fn set_scale(&mut self, scale: f32) {
        if self.scale.to_bits() != scale.to_bits() {
            self.shape_cache.clear();
            self.shape_cache_order.clear();
            self.scale = scale;
        }
    }

    /// Returns the stored shaping scale unchanged, even if it is invalid.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Internal shaping function.
    fn shape_internal(&mut self, text: &str, font_size: f32) -> (GlyphRun, TextMetrics, Vec<GlyphKey>) {
        let style = ResolvedTextStyle {
            binding: TextBinding::new(self.catalog.get(self.font_id).expect("bootstrap catalog face").binding.clone(), Default::default()),
            font_size,
        };
        self.shape_bound(text, &style).expect("default text input must be finite")
    }

    fn metrics_bound(&self, style: &ResolvedTextStyle) -> Result<TextMetrics, TextInputError> {
        let face = self.catalog.get(style.binding.face().font_id()).ok_or(TextInputError::FontUnavailable)?;
        if face.binding != *style.binding.face() {
            return Err(TextInputError::FontUnavailable);
        }
        let parsed = ttf_parser::Face::parse(face.binding.data(), 0).map_err(|_| TextInputError::FontUnavailable)?;
        let unit = style.font_size / parsed.units_per_em() as f32;
        let ascent = parsed.ascender() as f32 * unit;
        let descent = -(parsed.descender() as f32) * unit;
        let line_gap = parsed.line_gap() as f32 * unit;
        Ok(TextMetrics {
            ascent,
            descent,
            line_gap,
            line_height: ascent + descent + line_gap,
        })
    }

    fn shape_bound(&mut self, text: &str, style: &ResolvedTextStyle) -> Result<(GlyphRun, TextMetrics, Vec<GlyphKey>), TextInputError> {
        let key = ShapeKey::new(text, style.font_size, style.binding.clone());
        if let Some(entry) = self.shape_cache.get(&key) {
            return Ok((entry.run.clone(), entry.metrics, entry.glyph_keys.clone()));
        }
        let metrics = self.metrics_bound(style)?;
        let face = self.catalog.get(style.binding.face().font_id()).ok_or(TextInputError::FontUnavailable)?;
        let run = bound_glyph_run(text, style, &face.shaper, metrics, self.scale)?;
        let keys = run
            .glyphs
            .iter()
            .map(|glyph| GlyphKey::new(face.binding.font_id(), style.font_size, glyph.id, self.scale))
            .collect::<Vec<_>>();
        self.insert_cache_entry(
            key,
            ShapeCacheEntry {
                run: run.clone(),
                metrics,
                glyph_keys: keys.clone(),
            },
        );
        Ok((run, metrics, keys))
    }

    fn insert_cache_entry(&mut self, key: ShapeKey, entry: ShapeCacheEntry) {
        while self.shape_cache.len() >= SHAPE_CACHE_CAPACITY {
            let Some(oldest) = self.shape_cache_order.pop_front() else {
                self.shape_cache.clear();
                break;
            };
            self.shape_cache.remove(&oldest);
        }
        self.shape_cache_order.push_back(key.clone());
        self.shape_cache.insert(key, entry);
    }

    /// Get font metrics for a given size.
    fn get_metrics(&self, font_size: f32) -> TextMetrics {
        let scale = font_size / self.units_per_em as f32;

        // Get metrics from ttf-parser
        if let Ok(parsed) = ttf_parser::Face::parse(&self.font_data, 0) {
            let ascent = parsed.ascender() as f32 * scale;
            let descent = (-parsed.descender() as f32) * scale;
            let line_gap = parsed.line_gap() as f32 * scale;
            let line_height = ascent + descent + line_gap;

            return TextMetrics {
                ascent,
                descent,
                line_gap,
                line_height,
            };
        }

        // Fallback synthetic metrics
        let ascent = font_size * 0.8;
        let descent = font_size * 0.2;
        let line_gap = font_size * 0.1;
        TextMetrics {
            ascent,
            descent,
            line_gap,
            line_height: ascent + descent + line_gap,
        }
    }

    /// Shapes `text` with the default face at the requested logical font size
    /// and current scale. Returns a logical [`GlyphRun`] and one rasterization
    /// key per glyph in matching visual order.
    ///
    /// Each key uses the face ID, requested font size, glyph ID and scale.
    /// This method uses the shape cache and panics if the default face is
    /// unavailable or shaping rejects the input.
    pub fn shape_with_keys(&mut self, text: &str, font_size: f32) -> (GlyphRun, Vec<GlyphKey>) {
        let (run, _, keys) = self.shape_internal(text, font_size);
        (run, keys)
    }
}

impl Default for FontManagerTextEngine {
    /// Calls [`FontManagerTextEngine::new`] to build the engine with bundled Inter.
    fn default() -> Self {
        Self::new()
    }
}

impl TextEngine for FontManagerTextEngine {
    fn current_shaping_scale(&self) -> Result<f32, TextInputError> {
        let scale = self.scale;
        if !scale.is_finite() || scale <= 0.0 {
            return Err(TextInputError::InvalidScale);
        }
        Ok(scale)
    }

    fn font_face_catalog(&self) -> Option<FontFaceCatalog> {
        Some(self.catalog.clone())
    }

    fn shape_laid_out_paragraph_run(&mut self, paragraph: &Paragraph, run: &Run) -> Result<GlyphRun, TextInputError> {
        let scale = self.scale;
        ParagraphLayoutEngine::reconstruct_bound_run(paragraph, run, self, scale)
    }

    fn qualify_source_range(&mut self, run: &GlyphRun, utf8: std::ops::Range<usize>) -> Result<QualifiedTextClusterRange, TextRangeEffectError> {
        let scale = self.scale;
        source_ink::qualify_source_range(self, run, utf8, scale)
    }

    fn draw_with_source_range_effects(
        &mut self,
        run: &GlyphRun,
        origin: Point,
        color: Color,
        z_index: ZIndex,
        effects: &[TextSourceRangeEffect],
        sink: &mut dyn PaintSink,
    ) -> Result<(), TextRangeEffectError> {
        let scale = self.scale;
        source_ink::draw_source_range_effects(self, run, origin, color, z_index, effects, sink, scale)
    }

    fn source_ink_geometry<'run>(
        &mut self,
        run: &'run GlyphRun,
        range: std::ops::Range<usize>,
    ) -> Result<crate::core::text_engine::SourceInkGeometry<'run>, crate::core::text_engine::SourceInkError> {
        let scale = self.scale;
        crate::core::text_engine::SourceInkGeometry::qualify(self, run, range, scale)
    }

    fn shape_bound_text(&mut self, text: &str, font_size: f32, binding: &TextBinding) -> Result<GlyphRun, TextInputError> {
        self.shape_bound(
            text,
            &ResolvedTextStyle {
                binding: binding.shape_binding().into_owned(),
                font_size,
            },
        )
        .map(|v| v.0)
    }

    fn metrics_bound_text(&mut self, font_size: f32, binding: &TextBinding) -> Result<TextMetrics, TextInputError> {
        self.metrics_bound(&ResolvedTextStyle {
            binding: binding.clone(),
            font_size,
        })
    }
    fn resolve_text_style(&self, style: &TextStyle) -> Result<ResolvedTextStyle, TextInputError> {
        self.catalog.resolve(self.font_id, style)
    }

    fn shape_styled(&mut self, text: &str, style: Option<&TextStyle>, default_size: f32) -> Result<GlyphRun, TextInputError> {
        match style {
            None => Ok(self.shape_internal(text, default_size).0),
            Some(style) => {
                let resolved = self.resolve_text_style(style)?;
                Ok(self.shape_bound(text, &resolved)?.0)
            }
        }
    }

    fn metrics_styled(&mut self, style: Option<&TextStyle>, default_size: f32) -> Result<TextMetrics, TextInputError> {
        match style {
            None => Ok(self.get_metrics(default_size)),
            Some(style) => self.metrics_bound(&self.resolve_text_style(style)?),
        }
    }
    fn presentation_text_generation(&self) -> Option<crate::core::text_engine::TextGenerationLease> {
        Some(crate::core::text_engine::TextGenerationLease::new(self.font_id, self.font_data.clone()))
    }

    fn measure(&mut self, text: &str, font_size: f32) -> (f32, f32) {
        // HAL_PROFILE_RESIZE: Count text measure calls
        crate::core::app::profiler_inc_text_measure_call();
        let (run, _, _) = self.shape_internal(text, font_size);
        (run.width, run.height)
    }

    fn metrics(&mut self, _text: &str, font_size: f32) -> TextMetrics {
        self.get_metrics(font_size)
    }

    fn shape(&mut self, text: &str, font_size: f32) -> GlyphRun {
        let (run, _, _) = self.shape_internal(text, font_size);
        run
    }

    fn draw(&mut self, run: &GlyphRun, x: f32, y: f32, color: Color, z_index: crate::core::paint::ZIndex, sink: &mut dyn PaintSink) {
        sink.push_text_with_backgrounds(run, x, y, color, Vec::new(), z_index, None);
    }

    fn draw_with_backgrounds(
        &mut self,
        run: &GlyphRun,
        x: f32,
        y: f32,
        color: Color,
        backgrounds: Vec<TextBackgroundSpan>,
        z_index: crate::core::paint::ZIndex,
        sink: &mut dyn PaintSink,
    ) {
        // SPEC-EXIT-A1: Push text with background spans for selection/caret
        sink.push_text_with_backgrounds(run, x, y, color, backgrounds, z_index, None);
    }

    fn shaper(&self) -> Option<&TextShaper> {
        Some(&self.shaper)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::scene::{SceneBuilder, SceneNode},
        platform::font_manager::FontManager,
    };

    #[test]
    fn desktop_type_bootstraps_real_faces_and_tabular_digits() {
        let mut ids = Vec::new();
        for mut engine in [FontManagerTextEngine::new(), FontManagerTextEngine::new_with_system_ui()] {
            let manager = engine.bootstrap_font_manager().unwrap();
            let renderer_catalog = manager.face_catalog();
            let engine_catalog = engine.font_face_catalog().unwrap();
            assert_eq!(engine.resolve_text_style(&TextStyle::default()).unwrap().binding.face().font_id(), engine.font_id());

            let mut catalog_ids = Vec::new();
            for (role, weight) in DesktopFont::ALL.into_iter().zip([400, 500, 600, 700, 400]) {
                let binding = engine_catalog.desktop_binding(role, Default::default()).unwrap();
                let face = binding.face();
                assert_eq!(renderer_catalog.desktop_binding(role, Default::default()).unwrap().face(), face);
                assert_eq!(face.family_name(), role.family());
                assert_ne!(face.font_id(), engine.font_id());
                let parsed = ttf_parser::Face::parse(face.data(), 0).unwrap();
                assert_eq!(parsed.weight().to_number(), weight);
                assert_eq!(face.weight().to_value(), weight);
                assert!(!parsed.is_variable() && !parsed.is_italic());
                assert_eq!(parsed.is_monospaced(), role == DesktopFont::Mono);

                let digit_advance = parsed.glyph_hor_advance(parsed.glyph_index('0').unwrap()).unwrap();
                let digit_width = engine.shape_bound_text("0", 13.0, &binding).unwrap().width;
                for digit in '0'..='9' {
                    assert_eq!(parsed.glyph_hor_advance(parsed.glyph_index(digit).unwrap()), Some(digit_advance));
                    let run = engine.shape_bound_text(digit.encode_utf8(&mut [0; 4]), 13.0, &binding).unwrap();
                    assert_eq!(run.binding.as_ref().unwrap().face(), face);
                    assert_eq!(run.width, digit_width);
                    assert!(run.glyphs.iter().all(|glyph| glyph.id != 0));
                }
                assert!(digit_advance > 0 && digit_width > 0.0);
                assert!(!catalog_ids.contains(&face.font_id()));
                catalog_ids.push(face.font_id());
            }
            ids.push(catalog_ids);
        }
        assert_eq!(ids[0], ids[1]);
    }

    #[test]
    fn desktop_type_keeps_explicit_application_family_and_generic_resolution() {
        use crate::platform::{
            font_manager::{FontFamily, FontStack},
            font_resolver::FontResolver,
        };

        let bootstrap = FontManagerTextEngine::new();
        let mut manager = bootstrap.bootstrap_font_manager().unwrap();
        let catalog = manager.face_catalog();
        let desktop = catalog.desktop_binding(DesktopFont::Regular, Default::default()).unwrap();
        for family in [FontFamily::SansSerif, FontFamily::Monospace] {
            let generic = FontResolver::with_catalog(&catalog)
                .resolve(&FontStack::single(family), FontWeight::Regular, false)
                .unwrap();
            assert!(catalog.desktop_font(generic.font_id).is_none());
        }

        let family_name = "IBM Plex Sans".to_owned();
        let explicit = TextStyle {
            font_family: crate::core::paragraph::FontFamily::new(family_name.clone()),
            ..TextStyle::default()
        };
        assert_eq!(catalog.resolve(bootstrap.font_id(), &explicit).unwrap().binding.face(), desktop.face());
        let app_id = manager
            .register_font_asset(FontAsset {
                family_name,
                weight: FontWeight::Regular,
                italic: false,
                data: bootstrap.font_data().clone(),
            })
            .unwrap();
        let mut admitted = FontManagerTextEngine::with_face_catalog(manager.face_catalog(), bootstrap.font_id()).unwrap();
        let requested = admitted.shape_styled("Authored family", Some(&explicit), 13.0).unwrap();
        assert_eq!(requested.binding.unwrap().face().font_id(), app_id);
        assert_ne!(app_id, desktop.face().font_id());

        let stock = crate::core::theme::Theme::dark().ui_body(13.0).shape(&mut admitted, "Stock");
        assert_eq!(stock.binding.unwrap().face(), desktop.face());
        let mut single = FontManagerTextEngine::with_font_id(bootstrap.font_data().clone(), bootstrap.font_id()).unwrap();
        let default = crate::core::text_engine::UiText::new(13.0, None).shape(&mut single, "Fallback");
        let missing_desktop = crate::core::theme::Theme::dark().ui_body(13.0).shape(&mut single, "Fallback");
        assert_eq!(missing_desktop.width, default.width);
        assert_eq!(missing_desktop.binding, default.binding);
    }

    #[cfg(any(target_arch = "wasm32", target_os = "macos"))]
    #[test]
    fn wasm_font_bootstrap_resolves_real_weight_and_slant() {
        #[cfg(target_os = "macos")]
        use crate::platform::native_font_backend_coretext::CoreTextBackend as BootstrapRasterizer;
        #[cfg(target_arch = "wasm32")]
        use crate::platform::native_font_backend_glyphon::GlyphonBackend as BootstrapRasterizer;
        use crate::platform::{backend_text_engine::BackendTextEngine, native_font_backend::NativeFontBackend};

        // WASM has no OS font discovery. Native execution qualifies that same
        // ordinary embedded fallback, without substituting fonts or a renderer.
        #[cfg(target_arch = "wasm32")]
        let mut bootstrap = FontManagerTextEngine::new_with_system_ui();
        #[cfg(not(target_arch = "wasm32"))]
        let mut bootstrap = FontManagerTextEngine::new();
        let legacy = system_font_provider::load_legacy_embedded_inter();
        assert_eq!(bootstrap.font_data().as_slice(), legacy.data.as_slice());
        assert_eq!(bootstrap.font_id(), compute_font_id(bootstrap.identity(), &legacy.data));

        // This is the exact manager handoff used by WgpuRenderer bootstrap.
        let manager = bootstrap.bootstrap_font_manager().unwrap();
        let catalog = manager.face_catalog();
        assert_eq!(catalog.faces().count(), 6 + DesktopFont::ALL.len());
        let caption_binding = catalog.ui_caption_binding(Default::default()).unwrap();
        let caption_face = caption_binding.face();
        let parsed = ttf_parser::Face::parse(caption_face.data(), 0).unwrap();
        assert_eq!(parsed.weight().to_number(), 475);
        assert!(!parsed.is_variable() && !parsed.is_italic());
        let backend = BootstrapRasterizer::from_font_data(bootstrap.font_data().clone(), bootstrap.font_id()).unwrap();
        let mut engine = BackendTextEngine::new(backend);
        engine.set_shaper(Arc::new(TextShaper::from_data(legacy.data.clone()).unwrap()), bootstrap.font_id());
        engine.admit_face_catalog(catalog).unwrap();

        let caption = "AV Получить доступ";
        let mut original = FontManagerTextEngine::with_font_id(legacy.data, bootstrap.font_id()).unwrap();
        let original_regular = original.shape(caption, 24.0);
        let current_regular = bootstrap.shape(caption, 24.0);
        assert_eq!(original_regular.width, current_regular.width);
        assert_eq!(original_regular.height, current_regular.height);
        let mut ids = std::collections::HashSet::new();
        let mut bitmaps = Vec::new();
        for (weight, italic) in [
            (FontWeight::Regular, false),
            (FontWeight::Medium, false),
            (FontWeight::Bold, false),
            (FontWeight::Regular, true),
            (FontWeight::Bold, true),
        ] {
            let style = TextStyle {
                font_size: 24.0,
                weight,
                italic,
                ..TextStyle::default()
            };
            let resolved = engine.resolve_text_style(&style).unwrap();
            let face = resolved.binding.face();
            assert_eq!(face.weight(), weight);
            assert_eq!(face.italic(), italic);
            let parsed = ttf_parser::Face::parse(face.data(), 0).unwrap();
            assert_eq!(parsed.weight().to_number(), weight.to_value());
            assert_eq!(parsed.is_italic(), italic);
            if weight == FontWeight::Medium {
                assert!(!parsed.is_variable());
                assert_eq!(face.family_name(), "Inter");
            }
            assert!(ids.insert(face.font_id()), "real faces have distinct identities");
            if weight == FontWeight::Regular && !italic {
                assert_eq!(face.font_id(), bootstrap.font_id());
                assert_eq!(face.data().as_slice(), bootstrap.font_data().as_slice());
            }
            let run = engine.shape_styled(caption, Some(&style), 13.0).unwrap();
            assert_eq!(run.binding.as_ref().unwrap().face(), face);
            let (_, keys) = engine.shape_bound_with_keys(caption, 24.0, &resolved.binding).unwrap();
            assert!(!keys.is_empty() && keys.iter().all(|key| key.glyph_id != 0));
            let bitmap = engine.rasterize_bound_glyph(&keys[0], 1.0).unwrap();
            assert!(bitmap.metrics.width > 0 && bitmap.metrics.height > 0);
            assert!(bitmap.pixels.iter().any(|value| *value > 0));
            bitmaps.push((bitmap.metrics.width, bitmap.metrics.height, bitmap.pixels));
        }
        for variant in &bitmaps[1..] {
            assert_ne!(variant, &bitmaps[0], "requested style must produce actual different ink");
        }
        assert!(ids.insert(caption_face.font_id()));
        let (_, keys) = engine.shape_bound_with_keys(caption, 24.0, &caption_binding).unwrap();
        let bitmap = engine.rasterize_bound_glyph(&keys[0], 1.0).unwrap();
        let coverage = |pixels: &[u8]| pixels.iter().map(|&alpha| u32::from(alpha)).sum::<u32>();
        let ink = coverage(&bitmap.pixels);
        assert!(coverage(&bitmaps[0].2) < ink && ink < coverage(&bitmaps[1].2));
    }

    #[test]
    fn ui_typography_catalog_preserves_default_and_reports_actual_weight() {
        let mut default = FontManagerTextEngine::new_with_system_ui();
        let legacy = default.shape("AV Привет", 24.0);
        let style = TextStyle::default().with_size(24.0);
        let explicit = default.shape_styled("AV Привет", Some(&style), 13.0).unwrap();
        assert_eq!(legacy.width, explicit.width);
        assert_eq!(explicit.binding.as_ref().unwrap().face().font_id(), default.font_id());
        assert_eq!(explicit.binding.as_ref().unwrap().face().data().as_slice(), default.font_data().as_slice());
        let zero = default.shape_styled("AV Привет", Some(&style.with_cluster_gap(0.0).unwrap()), 13.0).unwrap();
        assert_eq!(zero.width, legacy.width);
        let medium = TextStyle::default().with_size(24.0).with_weight(FontWeight::Medium);
        let resolved = default.resolve_text_style(&medium).unwrap();
        let face = resolved.binding.face();
        assert_eq!(face.weight(), FontWeight::Medium);
        assert!(!face.italic());
        assert_eq!(face.family_name(), "Inter");
        assert_eq!(face.data().as_slice(), system_font_provider::load_embedded_inter_medium().as_slice());
        assert_ne!(face.font_id(), default.font_id());
        let requested_family = medium.with_family(default.identity().family_name.clone());
        let explicit = default.resolve_text_style(&requested_family).unwrap();
        assert_eq!(explicit.binding.face().font_id(), default.font_id());
        assert_eq!(explicit.binding.face().weight(), FontWeight::Regular);
        #[cfg(target_os = "macos")]
        {
            let mut manager = FontManager::new();
            let regular = manager
                .load_font_memory(Arc::new(std::fs::read("/System/Library/Fonts/Supplemental/Arial.ttf").unwrap()), None)
                .unwrap();
            let bold = manager
                .load_font_memory(Arc::new(std::fs::read("/System/Library/Fonts/Supplemental/Arial Bold.ttf").unwrap()), None)
                .unwrap();
            assert_ne!(regular, bold);
            let mut engine = FontManagerTextEngine::with_face_catalog(manager.face_catalog(), regular).unwrap();
            let family = manager.get(regular).unwrap().family_name.clone();
            let request = TextStyle::default().with_family(family).with_size(24.0).with_weight(FontWeight::Medium);
            let resolved = engine.resolve_text_style(&request).unwrap();
            assert_eq!(resolved.binding.face().font_id(), regular);
            assert_eq!(resolved.binding.face().weight(), FontWeight::Regular);
            let heavy = engine.resolve_text_style(&request.clone().with_weight(FontWeight::Bold)).unwrap();
            assert_eq!(heavy.binding.face().font_id(), bold);
            assert_eq!(heavy.binding.face().weight(), FontWeight::Bold);
            let a = engine.shape_styled("AV Привет", Some(&request), 13.0).unwrap();
            let b = engine.shape_styled("AV Привет", Some(&request.with_weight(FontWeight::Bold)), 13.0).unwrap();
            assert_ne!(a.binding, b.binding);
            assert_ne!(a.width, b.width);
        }
    }

    fn assert_single_text_z(scene: SceneBuilder, expected: crate::core::paint::ZIndex) {
        let graph = scene.build();
        assert_eq!(graph.root.len(), 1);
        let SceneNode::Text(text) = &graph.root[0] else {
            panic!("expected a text node");
        };
        assert_eq!(text.z_index, expected);
    }

    #[test]
    fn explicit_text_z_draw_entry_points_forward() {
        let mut engine = FontManagerTextEngine::new();
        let run = engine.shape("z", 12.0);

        let mut plain = SceneBuilder::new();
        engine.draw(&run, 0.0, 0.0, Color::WHITE, 37, &mut plain);
        assert_single_text_z(plain, 37);

        let mut with_backgrounds = SceneBuilder::new();
        engine.draw_with_backgrounds(&run, 0.0, 0.0, Color::WHITE, Vec::new(), 41, &mut with_backgrounds);
        assert_single_text_z(with_backgrounds, 41);
    }

    // ========================================================================
    // SPEC-HAL-103 Stage 2: FontIdentity and compute_font_id tests
    // ========================================================================

    /// SPEC-HAL-103 Stage 2 TEST: Same identity + same data → same ID (determinism)
    #[test]
    fn test_compute_font_id_determinism() {
        let data = FontManagerTextEngine::legacy_inter_data();
        let identity = FontIdentity::legacy_inter();

        let id1 = compute_font_id(&identity, &data);
        let id2 = compute_font_id(&identity, &data);

        assert_eq!(id1, id2, "compute_font_id must be deterministic");
    }

    /// SPEC-HAL-103 Stage 2 TEST: Same bytes + different family name → different ID
    #[test]
    fn test_compute_font_id_identity_sensitivity() {
        let data = FontManagerTextEngine::legacy_inter_data();

        let identity_inter = FontIdentity::new("Inter", Some("Inter-Regular".to_string()), FontWeight::Regular, false);

        let identity_other = FontIdentity::new(
            "OtherFont", // Different family name
            Some("Inter-Regular".to_string()),
            FontWeight::Regular,
            false,
        );

        let id_inter = compute_font_id(&identity_inter, &data);
        let id_other = compute_font_id(&identity_other, &data);

        assert_ne!(id_inter, id_other, "Different family name must produce different font_id");
    }

    /// SPEC-HAL-103 Stage 2 TEST: Backward compatibility - Inter ID must match previous
    #[test]
    #[allow(deprecated)]
    fn test_compute_font_id_backward_compatibility() {
        let data = FontManagerTextEngine::legacy_inter_data();

        // Old API (deprecated)
        let old_id = FontManagerTextEngine::compute_font_id_for_inter(&data);

        // New API with explicit identity
        let identity = FontIdentity::new("Inter", FontManagerTextEngine::extract_postscript_name(&data), FontWeight::Regular, false);
        let new_id = compute_font_id(&identity, &data);

        assert_eq!(old_id, new_id, "New compute_font_id must produce same ID as deprecated compute_font_id_for_inter");
    }

    /// SPEC-HAL-103 Stage 2 TEST: FontIdentity::legacy_inter() produces correct identity
    #[test]
    fn test_font_identity_legacy_inter() {
        let identity = FontIdentity::legacy_inter();
        assert_eq!(identity.family_name, "Inter");
        assert_eq!(identity.postscript_name, Some("Inter-Regular".to_string()));
        assert_eq!(identity.weight, FontWeight::Regular);
        assert!(!identity.italic);
    }

    /// SPEC-HAL-103 Stage 2 TEST: FontIdentity::from_font_data extracts correct values
    #[test]
    fn test_font_identity_from_font_data() {
        let data = FontManagerTextEngine::legacy_inter_data();
        let identity = FontIdentity::from_font_data(&data, "Fallback");

        // InterVariable.ttf FAMILY name (name ID 1) is "Inter Variable"
        assert_eq!(identity.family_name, "Inter Variable");
        assert!(identity.postscript_name.is_some());
        assert_eq!(identity.weight, FontWeight::Regular);
        assert!(!identity.italic);
    }

    // ========================================================================
    // Original tests (updated for Stage 2)
    // ========================================================================

    /// SPEC-049/051 INVARIANT TEST: FontManagerTextEngine and FontManager
    /// must produce identical font_ids for the same font data.
    #[test]
    fn test_font_id_consistency_with_font_manager() {
        // Get font_id from FontManagerTextEngine
        let text_engine = FontManagerTextEngine::new();
        let text_engine_font_id = text_engine.font_id();

        // Get font_id from FontManager by registering the same font
        let mut font_manager = FontManager::new();
        let font_data = FontManagerTextEngine::legacy_inter_data();
        let font_manager_font_id = font_manager.load_font_bytes(font_data, "Inter".to_string(), FontWeight::Regular, false);

        // CRITICAL: These MUST be equal for SPEC-049/051 compliance
        assert_eq!(
            text_engine_font_id, font_manager_font_id,
            "FontManagerTextEngine font_id ({}) must match FontManager font_id ({}) for same font data",
            text_engine_font_id, font_manager_font_id
        );
    }

    /// Test that FontManagerTextEngine correctly shapes text and produces valid glyph keys.
    #[test]
    fn test_shape_produces_valid_glyph_keys() {
        let mut engine = FontManagerTextEngine::new();
        let (run, keys) = engine.shape_with_keys("Hello", 16.0);

        // Should have glyphs
        assert!(!run.glyphs.is_empty(), "Should produce glyphs for 'Hello'");
        assert_eq!(run.glyphs.len(), keys.len(), "Glyph count should match key count");

        // All keys should have the engine's font_id
        for key in &keys {
            assert_eq!(key.font_id, engine.font_id(), "GlyphKey font_id must match engine's font_id");
        }
    }

    /// Test that legacy_inter_data returns consistent data.
    #[test]
    fn test_legacy_inter_data_consistency() {
        let data1 = FontManagerTextEngine::legacy_inter_data();
        let data2 = FontManagerTextEngine::legacy_inter_data();

        assert_eq!(data1.len(), data2.len(), "Legacy Inter data should be consistent");
        assert_eq!(&*data1, &*data2, "Legacy Inter data bytes should match");
    }

    /// Test that FontManagerTextEngine's font_id matches what WgpuRenderer would use.
    /// This ensures UI thread shaping and platform thread rasterization use the same font.
    #[test]
    #[allow(deprecated)]
    fn test_font_id_matches_renderer_computation() {
        // Simulate what WgpuRenderer does (still uses deprecated API for now)
        let font_data = FontManagerTextEngine::legacy_inter_data();
        let renderer_font_id = FontManagerTextEngine::compute_font_id_for_inter(&font_data);

        // Create text engine
        let engine = FontManagerTextEngine::new();

        assert_eq!(engine.font_id(), renderer_font_id, "FontManagerTextEngine font_id must match renderer's font_id computation");
    }

    /// SPEC-HAL-103 Stage 2 TEST: Engine stores and exposes identity
    #[test]
    fn test_engine_stores_identity() {
        let engine = FontManagerTextEngine::new();
        let identity = engine.identity();

        assert_eq!(identity.family_name, "Inter");
        assert_eq!(identity.weight, FontWeight::Regular);
        assert!(!identity.italic);
    }

    // ========================================================================
    // SPEC-HAL-103 Stage 3-4: SystemUI bootstrap tests
    // ========================================================================

    /// SPEC-HAL-103 Stage 3 TEST: new_with_system_ui falls back to Inter on Linux
    #[test]
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios"))))]
    fn test_new_with_system_ui_falls_back_to_inter() {
        let engine = FontManagerTextEngine::new_with_system_ui();
        let id = engine.identity();
        assert_eq!(id.family_name, "Inter");
    }

    /// SPEC-HAL-103 Stage 4 TEST: new_with_system_ui returns Segoe UI on Windows
    #[test]
    #[cfg(target_os = "windows")]
    fn test_new_with_system_ui_returns_segoe_ui_on_windows() {
        let engine = FontManagerTextEngine::new_with_system_ui();
        let id = engine.identity();
        assert_eq!(id.family_name, "Segoe UI");
    }

    /// SPEC-HAL-103 Stage 5 TEST: new_with_system_ui returns system font on macOS
    #[test]
    #[cfg(target_os = "macos")]
    fn test_new_with_system_ui_returns_system_font_on_macos() {
        let engine = FontManagerTextEngine::new_with_system_ui();
        let id = engine.identity();
        // macOS system font is typically ".AppleSystemUIFont" or ".SF NS"
        assert!(!id.family_name.is_empty());
        assert_ne!(id.family_name, "Inter", "Should not fall back to Inter on macOS");
    }
}
