//! SPEC-HAL-051: Unified Font Loading & Asset Management
//! SPEC-HAL-049: Font Collections, Fallback Rules & Font Resolution
//!
//! Provides the single, universal font pipeline for Halcyon:
//! - Loading fonts from file, memory, embedded assets
//! - Registering fonts into the engine at runtime
//! - Creating LoadedFontFace objects with complete cross-platform metadata
//! - Ensuring byte-for-byte consistent input to rustybuzz (shaping) and backends (rasterization)
//! - Deterministic font resolution and fallback (049)

use crate::core::{text_engine::FontFaceBinding, text_shaper::TextShaper};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Weak},
};

#[derive(Debug, Clone)]
pub(crate) struct CatalogFace {
    pub binding:  FontFaceBinding,
    pub shaper:   Arc<TextShaper>,
    pub resolved: ResolvedFontFace,
}

/// Immutable manager-created view. No platform handles or mutable registry cross threads.
#[derive(Debug, Clone, Default)]
pub struct FontFaceCatalog {
    faces:             Arc<HashMap<u64, CatalogFace>>,
    families:          Arc<HashMap<String, Vec<u64>>>,
    default_ui_medium: Option<u64>,
    ui_caption:        Option<u64>,
}

impl FontFaceCatalog {
    pub(crate) fn single(binding: FontFaceBinding, shaper: Arc<TextShaper>, postscript_name: String) -> Self {
        let id = binding.font_id();
        let family = binding.family_name().to_string();
        let resolved = ResolvedFontFace {
            font_id: id,
            family_name: family.clone(),
            postscript_name,
            weight: binding.weight(),
            italic: binding.italic(),
            coverage_map: CoverageMap::from_font_data(binding.data()),
        };
        Self {
            faces:             Arc::new(HashMap::from([(id, CatalogFace { binding, shaper, resolved })])),
            families:          Arc::new(HashMap::from([(family, vec![id])])),
            default_ui_medium: None,
            ui_caption:        None,
        }
    }

    pub(crate) fn resolve(
        &self,
        default_id: u64,
        style: &crate::core::paragraph::TextStyle,
    ) -> Result<crate::core::text_engine::ResolvedTextStyle, crate::core::text_engine::TextInputError> {
        use crate::core::text_engine::{ResolvedTextStyle, TextBinding, TextInputError};
        style.validate()?;
        let default_family = style.font_family.name().is_empty();
        let family = if default_family {
            FontFamily::named(self.get(default_id).ok_or(TextInputError::FontUnavailable)?.binding.family_name())
        } else {
            style.font_family.to_fm_family()
        };
        let medium = match &family {
            FontFamily::Named(primary) if default_family && style.weight == FontWeight::Medium && !style.italic => self
                .find(primary, FontWeight::Medium, false)
                .filter(|face| face.weight == FontWeight::Medium)
                .or_else(|| self.default_ui_medium.and_then(|id| self.get(id)).map(|face| face.resolved.clone())),
            _ => None,
        };
        let resolved = medium
            .or_else(|| crate::platform::font_resolver::FontResolver::with_catalog(self).resolve(&FontStack::single(family), style.weight, style.italic))
            .ok_or(TextInputError::FontUnavailable)?;
        let face = self.get(resolved.font_id).ok_or(TextInputError::FontUnavailable)?;
        Ok(ResolvedTextStyle {
            binding:   TextBinding::new(face.binding.clone(), style.cluster_gap),
            font_size: style.font_size,
        })
    }

    pub(crate) fn get(&self, font_id: u64) -> Option<&CatalogFace> {
        self.faces.get(&font_id)
    }

    pub(crate) fn faces(&self) -> impl Iterator<Item = &CatalogFace> {
        self.faces.values()
    }

    pub(crate) fn is_default_ui_medium(&self, id: u64) -> bool {
        self.default_ui_medium == Some(id)
    }

    pub(crate) fn is_ui_caption(&self, id: u64) -> bool {
        self.ui_caption == Some(id)
    }

    pub(crate) fn ui_caption_binding(&self, gap: crate::core::text_shaper::ClusterGap) -> Option<crate::core::text_engine::TextBinding> {
        let face = self.get(self.ui_caption?)?;
        Some(crate::core::text_engine::TextBinding::new(face.binding.clone(), gap))
    }

    pub(crate) fn same_generation(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.faces, &other.faces) && Arc::ptr_eq(&self.families, &other.families)
    }

    /// A source-ink qualification can identify this catalog without keeping its faces alive.
    pub(crate) fn weak_faces(&self) -> Weak<HashMap<u64, CatalogFace>> {
        Arc::downgrade(&self.faces)
    }

    pub(crate) fn find(&self, family: &str, weight: FontWeight, italic: bool) -> Option<ResolvedFontFace> {
        let ids = self.families.get(family)?;
        ids.iter()
            .filter(|&&id| !self.is_default_ui_medium(id) && !self.is_ui_caption(id))
            .filter_map(|id| self.faces.get(id))
            .filter(|face| face.resolved.italic == italic)
            .min_by_key(|face| ((face.resolved.weight.to_value() as i32 - weight.to_value() as i32).abs(), face.resolved.font_id))
            .map(|face| face.resolved.clone())
    }
}

/// A standard font-weight request class.
///
/// The default is regular weight, represented numerically as 400. Selecting a
/// class does not establish that a matching face has been admitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FontWeight {
    /// Thin weight, 100.
    Thin,

    /// Extra-light weight, 200.
    ExtraLight,

    /// Light weight, 300.
    Light,

    /// Regular weight, 400; the default request class.
    #[default]
    Regular,

    /// Medium weight, 500.
    Medium,

    /// Semibold weight, 600.
    SemiBold,

    /// Bold weight, 700.
    Bold,

    /// Extra-bold weight, 800.
    ExtraBold,

    /// Black weight, 900.
    Black,
}

impl FontWeight {
    /// Return this class's numeric weight in the range 100 through 900.
    pub fn to_value(self) -> u16 {
        match self {
            FontWeight::Thin => 100,
            FontWeight::ExtraLight => 200,
            FontWeight::Light => 300,
            FontWeight::Regular => 400,
            FontWeight::Medium => 500,
            FontWeight::SemiBold => 600,
            FontWeight::Bold => 700,
            FontWeight::ExtraBold => 800,
            FontWeight::Black => 900,
        }
    }

    /// Quantize a numeric request to the nearest standard weight class.
    ///
    /// Midpoint ties choose the heavier class. Values below 100 map to thin;
    /// values above 900 map to black. This does not resolve an available face.
    pub fn from_value(value: u16) -> Self {
        match value {
            0..=149 => FontWeight::Thin,
            150..=249 => FontWeight::ExtraLight,
            250..=349 => FontWeight::Light,
            350..=449 => FontWeight::Regular,
            450..=549 => FontWeight::Medium,
            550..=649 => FontWeight::SemiBold,
            650..=749 => FontWeight::Bold,
            750..=849 => FontWeight::ExtraBold,
            _ => FontWeight::Black,
        }
    }
}

/// A logical font-family request for the font resolver.
///
/// These values name a family or a generic role. They do not load or admit a
/// font, or establish that a matching face is available.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FontFamily {
    /// An explicit family name, stored as the owned string supplied by the caller.
    Named(String),

    /// Request the generic serif family.
    Serif,

    /// Request the generic sans-serif family.
    SansSerif,

    /// Request the generic monospace family.
    Monospace,

    /// Request the system-UI family role.
    SystemUI,
}

impl FontFamily {
    /// Store the supplied name as an explicit named request.
    ///
    /// Empty and generic-looking names remain `Named` values; this constructor
    /// does not normalize names or convert them into generic variants.
    pub fn named(name: impl Into<String>) -> Self {
        FontFamily::Named(name.into())
    }
}

/// An ordered sequence of family requests for fallback resolution.
///
/// The default is empty. Constructors retain supplied order and duplicates;
/// resolution and face availability remain with the font resolver.
#[derive(Debug, Clone, Default)]
pub struct FontStack(
    /// Family requests in lookup order, with the primary request first.
    pub Vec<FontFamily>,
);

impl FontStack {
    /// Create an empty request stack.
    pub fn new() -> Self {
        Self(Vec::new())
    }

    /// Create a stack containing exactly the supplied family request.
    pub fn single(family: FontFamily) -> Self {
        Self(vec![family])
    }

    /// Move the supplied vector into a stack, preserving order and duplicates.
    ///
    /// An empty vector remains an empty stack.
    pub fn from_families(families: Vec<FontFamily>) -> Self {
        Self(families)
    }

    /// Append the supplied fallback request, including an existing duplicate.
    pub fn with_fallback(mut self, family: FontFamily) -> Self {
        self.0.push(family);
        self
    }

    /// Borrow the family requests in their stored lookup order.
    pub fn iter(&self) -> impl Iterator<Item = &FontFamily> {
        self.0.iter()
    }

    /// Return whether the stored request sequence is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A family and style request for font resolution.
///
/// The request can describe a face that is unavailable on the current system.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FontDescriptor {
    /// Family to look up.
    pub family: FontFamily,

    /// Requested weight within the family.
    pub weight: FontWeight,

    /// Whether to request an italic face.
    pub italic: bool,
}

impl FontDescriptor {
    /// Store the supplied values unchanged, without validating them, looking up
    /// a face, selecting a fallback or registering a font.
    pub fn new(family: FontFamily, weight: FontWeight, italic: bool) -> Self {
        Self { family, weight, italic }
    }
}

/// Where a font came from. Recording its source performs no font discovery,
/// loading or registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontSource {
    /// A font installed on the system.
    System,

    /// A font supplied by the application or user.
    Custom,
}

/// Unicode characters recorded as supported for font fallback.
///
/// [`Self::from_font_data`] scans a font face. Callers can also record
/// characters directly with [`Self::mark_supported`], so the set can contain
/// entries that have never been checked against a font.
#[derive(Debug, Clone, Default)]
pub struct CoverageMap {
    supported: Arc<HashSet<char>>,
    populated: bool,
}

impl CoverageMap {
    /// Create an empty, unpopulated map, just like `CoverageMap::default()`.
    pub fn new() -> Self {
        Self {
            supported: Arc::new(HashSet::new()),
            populated: false,
        }
    }

    /// Return whether the stored set contains `ch`, without consulting a font.
    pub fn covers(&self, ch: char) -> bool {
        self.supported.contains(&ch)
    }

    /// Record `ch` without checking a font. Even a duplicate sets the populated flag.
    ///
    /// Copy-on-write preserves the contents of any existing clones.
    pub fn mark_supported(&mut self, ch: char) {
        Arc::make_mut(&mut self.supported).insert(ch);
        self.populated = true;
    }

    /// Count the distinct characters in the stored set.
    pub fn coverage_count(&self) -> usize {
        self.supported.len()
    }

    /// Return the flag set by a successful face parse or a call to [`Self::mark_supported`].
    ///
    /// A populated map can be empty or contain only a subset of a font's characters.
    pub fn is_populated(&self) -> bool {
        self.populated
    }

    /// Build exact Unicode `cmap` coverage for face index `0` in `data` (HAL049 §15).
    ///
    /// Scan all Unicode subtables and keep each distinct Rust `char` for which
    /// the face's glyph lookup returns a nonzero glyph ID.
    ///
    /// A parse failure returns an empty, unpopulated map. A successful parse
    /// sets the populated flag even if the face lacks a `cmap` table or no
    /// character qualifies.
    pub fn from_font_data(data: &[u8]) -> Self {
        let mut map = Self::new();

        let Ok(face) = ttf_parser::Face::parse(data, 0) else {
            return map;
        };

        let mut supported = HashSet::new();

        if let Some(cmap) = face.tables().cmap {
            for subtable in cmap.subtables {
                if !subtable.is_unicode() {
                    continue;
                }

                // A listed code point still needs a scalar value and a nonzero glyph.
                subtable.codepoints(|codepoint| {
                    if let Some(ch) = char::from_u32(codepoint)
                        && face.glyph_index(ch).is_some_and(|glyph| glyph.0 != 0)
                    {
                        supported.insert(ch);
                    }
                });
            }
        }

        map.supported = Arc::new(supported);
        map.populated = true;

        map
    }
}

/// An ordered group of [`FontAsset`] values under a family name.
///
/// Grouping assets leaves loading and registration to [`FontManager`].
#[derive(Debug, Clone)]
pub struct FontCollection {
    /// Family name used to label the collection.
    pub family: String,

    /// Assets in insertion order, including duplicates.
    pub faces: Vec<FontAsset>,
}

impl FontCollection {
    /// Convert `family` to an owned string and start with no faces.
    pub fn new(family: impl Into<String>) -> Self {
        Self {
            family: family.into(),
            faces:  Vec::new(),
        }
    }

    /// Append `face` without checking its family name or removing duplicates.
    pub fn add_face(&mut self, face: FontAsset) {
        self.faces.push(face);
    }
}

/// Raw font bytes with family and style information supplied by the caller.
///
/// Constructing an asset leaves the bytes unparsed and the metadata unchecked.
/// Cloning it copies the family name and shares the byte buffer through `Arc`.
#[derive(Debug, Clone)]
pub struct FontAsset {
    /// Family name under which the font manager will index the face on registration.
    pub family_name: String,

    /// Declared weight of the face.
    pub weight: FontWeight,

    /// Whether the caller describes the face as italic.
    pub italic: bool,

    /// Shared contents of the font file, independent of how the bytes were obtained.
    pub data: Arc<Vec<u8>>,
}

/// Platform-specific font handle for rasterization.
///
/// Each platform backend uses its native API to rasterize glyphs.
/// The handle wraps the platform-specific font object created from
/// the same bytes used by rustybuzz for shaping.
pub enum PlatformFontHandle {
    /// Windows DirectWrite (IDWriteFontFace equivalent via dwrote)
    #[cfg(windows)]
    DirectWrite { font_face: dwrote::FontFace },
    /// Apple CoreText (CTFontRef)
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    CoreText {
        // CTFont created from our font data
        // font: core_text::font::CTFont,
    },
    /// Linux/Unix FreeType (FT_Face)
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios"))))]
    FreeType {
        // FT_Face created from our font data
        // face: freetype::Face,
    },
    /// Placeholder for platforms without native handle yet
    None,
}

impl std::fmt::Debug for PlatformFontHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            #[cfg(windows)]
            PlatformFontHandle::DirectWrite { .. } => f.debug_struct("DirectWrite").finish(),
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            PlatformFontHandle::CoreText { .. } => f.debug_struct("CoreText").finish(),
            #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios"))))]
            PlatformFontHandle::FreeType { .. } => f.debug_struct("FreeType").finish(),
            PlatformFontHandle::None => f.debug_struct("None").finish(),
        }
    }
}

/// A font face with its metadata, shared bytes, shaper and platform state.
///
/// [`FontManager::register_font_asset`] parses face index `0` and passes clones
/// of the same byte buffer's `Arc` to the shaper and platform handle constructors.
/// Assembling these fields directly neither checks their consistency nor
/// registers the face.
#[derive(Debug)]
pub struct LoadedFontFace {
    /// Registration derives this ID from the family and PostScript names, numeric
    /// weight, italic flag and SHA-256 digest of the complete font data.
    pub font_id: u64,

    /// Family name supplied by the asset and used for family lookup.
    pub family_name: String,

    /// First PostScript name the parser can convert to a string, or the asset's
    /// family name if none can be read.
    pub postscript_name: String,

    /// Weight declared by the asset.
    pub weight: FontWeight,

    /// Italic flag declared by the asset.
    pub italic: bool,

    /// Shared font bytes used for shaping and direct glyph queries.
    pub data: Arc<Vec<u8>>,

    /// Number of design units per em read from the face.
    pub units_per_em: u16,

    /// Shared text shaper created from the font bytes and units per em.
    pub shaper: Arc<TextShaper>,

    /// Platform-specific rasterization state. The current macOS and Linux
    /// variants hold no native font object.
    pub platform_handle: PlatformFontHandle,

    /// Unicode coverage computed from the font bytes at registration for fallback lookups.
    pub coverage_map: CoverageMap,
}

/// Face metadata for matching and fallback decisions.
///
/// Callers can construct these fields directly. They carry no proof of font
/// registration and retain no font bytes, shaper or platform rasterizer handle.
#[derive(Debug, Clone)]
pub struct ResolvedFontFace {
    /// Identifier recorded for this face.
    pub font_id: u64,

    /// Family name shared by related faces.
    pub family_name: String,

    /// PostScript name of this face.
    pub postscript_name: String,

    /// Weight of this face within its family.
    pub weight: FontWeight,

    /// Whether this face is italic.
    pub italic: bool,

    /// Character coverage recorded for fallback lookups.
    pub coverage_map: CoverageMap,
}

impl ResolvedFontFace {
    /// Copy the ID, weight and italic flag from a [`LoadedFontFace`] and
    /// clone both names and the coverage map.
    ///
    /// The two maps share their character set until either map is mutated.
    pub fn from_loaded(face: &LoadedFontFace) -> Self {
        Self {
            font_id:         face.font_id,
            family_name:     face.family_name.clone(),
            postscript_name: face.postscript_name.clone(),
            weight:          face.weight,
            italic:          face.italic,
            coverage_map:    face.coverage_map.clone(),
        }
    }

    /// Query only the stored [`CoverageMap`] for `ch`.
    pub fn covers(&self, ch: char) -> bool {
        self.coverage_map.covers(ch)
    }
}

impl LoadedFontFace {
    /// Return whether `ttf-parser` finds a glyph for `codepoint` in face index `0`.
    ///
    /// Each call parses the stored bytes and returns `false` if parsing fails.
    /// The lookup bypasses the coverage map and the shaper.
    pub fn supports(&self, codepoint: char) -> bool {
        if let Ok(face) = ttf_parser::Face::parse(&self.data, 0) {
            face.glyph_index(codepoint).is_some()
        } else {
            false
        }
    }

    /// Parse face index `0` from the stored bytes on each call and return the
    /// glyph ID for `codepoint` as a `u16`.
    ///
    /// Returns `None` if parsing fails or the parser finds no glyph. The query
    /// uses no cache, platform lookup or fallback font.
    pub fn glyph_index(&self, codepoint: char) -> Option<u16> {
        if let Ok(face) = ttf_parser::Face::parse(&self.data, 0) {
            face.glyph_index(codepoint).map(|g| g.0)
        } else {
            None
        }
    }
}

/// Main font registry.
///
/// All font resolution pulls from here. Backends never load fonts
/// by name from the OS; they only use LoadedFontFace objects.
#[derive(Debug, Default, Clone)]
pub struct FontManager {
    /// Loaded fonts by font_id
    loaded:            HashMap<u64, Arc<LoadedFontFace>>,
    /// Family name -> list of font_ids (for weight/style matching)
    families:          HashMap<String, Vec<u64>>,
    // Admitted for the default-family Medium request, outside generic matching.
    default_ui_medium: Option<u64>,
    ui_caption:        Option<u64>,
}

impl FontManager {
    pub fn face_catalog(&self) -> FontFaceCatalog {
        FontFaceCatalog {
            faces:             Arc::new(
                self.loaded
                    .iter()
                    .map(|(&id, face)| {
                        let parsed = ttf_parser::Face::parse(&face.data, 0).expect("admitted face remains immutable");
                        let weight = FontWeight::from_value(parsed.weight().to_number());
                        let italic = parsed.is_italic();
                        let mut resolved = ResolvedFontFace::from_loaded(face);
                        resolved.weight = weight;
                        resolved.italic = italic;
                        (
                            id,
                            CatalogFace {
                                binding: FontFaceBinding::new(id, face.data.clone(), face.family_name.clone(), weight, italic),
                                shaper: face.shaper.clone(),
                                resolved,
                            },
                        )
                    })
                    .collect(),
            ),
            families:          Arc::new(self.families.clone()),
            default_ui_medium: self.default_ui_medium,
            ui_caption:        self.ui_caption,
        }
    }
    /// Create a new empty FontManager.
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn register_default_ui_medium(&mut self, data: Arc<Vec<u8>>) -> Result<u64, FontLoadError> {
        let face = ttf_parser::Face::parse(&data, 0).map_err(|_| FontLoadError::InvalidFont)?;
        if face.weight().to_number() != 500 || face.is_italic() || face.is_variable() {
            return Err(FontLoadError::InvalidFont);
        }
        let id = self.load_font_memory(data, Some("Inter".to_owned()))?;
        self.default_ui_medium = Some(id);
        Ok(id)
    }

    pub(crate) fn is_default_ui_medium(&self, id: u64) -> bool {
        self.default_ui_medium == Some(id)
    }

    pub(crate) fn register_ui_caption(&mut self, data: Arc<Vec<u8>>) -> Result<u64, FontLoadError> {
        let face = ttf_parser::Face::parse(&data, 0).map_err(|_| FontLoadError::InvalidFont)?;
        if face.weight().to_number() != 475 || face.is_italic() || face.is_variable() {
            return Err(FontLoadError::InvalidFont);
        }
        let id = self.load_font_memory(data, Some("Inter".to_owned()))?;
        self.ui_caption = Some(id);
        Ok(id)
    }

    pub(crate) fn is_ui_caption(&self, id: u64) -> bool {
        self.ui_caption == Some(id)
    }

    /// Register a font asset and return the stable font_id.
    ///
    /// Creates the TextShaper and platform handle from the same font data.
    pub fn register_font_asset(&mut self, asset: FontAsset) -> Result<u64, FontLoadError> {
        // Parse font metadata using ttf-parser
        let face = ttf_parser::Face::parse(&asset.data, 0).map_err(|_| FontLoadError::InvalidFont)?;

        let postscript_name = face
            .names()
            .into_iter()
            .filter(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
            .find_map(|n| n.to_string())
            .unwrap_or_else(|| asset.family_name.clone());

        let units_per_em = face.units_per_em();

        // Create TextShaper from the same font data
        let shaper = TextShaper::new(asset.data.clone(), units_per_em).ok_or(FontLoadError::ShaperCreationFailed)?;

        // Generate stable font_id
        let font_id = Self::compute_font_id(&asset.family_name, &postscript_name, asset.weight, asset.italic, &asset.data);

        // Create platform handle (platform-specific)
        let platform_handle = Self::create_platform_handle(asset.data.clone())?;

        // Build coverage map for fallback resolution (SPEC-049)
        let coverage_map = CoverageMap::from_font_data(&asset.data);

        let loaded_face = LoadedFontFace {
            font_id,
            family_name: asset.family_name.clone(),
            postscript_name,
            weight: asset.weight,
            italic: asset.italic,
            data: asset.data,
            units_per_em,
            shaper: Arc::new(shaper),
            platform_handle,
            coverage_map,
        };

        // Store in registry
        let face_arc = Arc::new(loaded_face);
        self.loaded.insert(font_id, face_arc);

        // Update family index
        self.families.entry(asset.family_name).or_default().push(font_id);

        Ok(font_id)
    }

    /// Load a font from file path.
    pub fn load_font_file(&mut self, path: &str) -> Result<u64, FontLoadError> {
        let data = std::fs::read(path).map_err(|e| FontLoadError::IoError(e.to_string()))?;
        let data = Arc::new(data);

        // Extract family name from font
        let face = ttf_parser::Face::parse(&data, 0).map_err(|_| FontLoadError::InvalidFont)?;

        let family_name = face
            .names()
            .into_iter()
            .find(|n| n.name_id == ttf_parser::name_id::FAMILY)
            .and_then(|n| n.to_string())
            .unwrap_or_else(|| "Unknown".to_string());

        // Detect weight from OS/2 table
        let weight = face
            .tables()
            .os2
            .map(|os2| FontWeight::from_value(os2.weight().to_number()))
            .unwrap_or(FontWeight::Regular);

        // Detect italic from head table's macStyle field
        // Bit 1 of macStyle indicates italic
        let italic = face.is_italic();

        let asset = FontAsset {
            family_name,
            weight,
            italic,
            data,
        };

        self.register_font_asset(asset)
    }

    /// Load a font from memory.
    pub fn load_font_memory(&mut self, data: Arc<Vec<u8>>, family_name: Option<String>) -> Result<u64, FontLoadError> {
        let face = ttf_parser::Face::parse(&data, 0).map_err(|_| FontLoadError::InvalidFont)?;

        let family_name = family_name.unwrap_or_else(|| {
            face.names()
                .into_iter()
                .find(|n| n.name_id == ttf_parser::name_id::FAMILY)
                .and_then(|n| n.to_string())
                .unwrap_or_else(|| "Unknown".to_string())
        });

        let weight = face
            .tables()
            .os2
            .map(|os2| FontWeight::from_value(os2.weight().to_number()))
            .unwrap_or(FontWeight::Regular);

        // Detect italic from head table's macStyle field
        let italic = face.is_italic();

        let asset = FontAsset {
            family_name,
            weight,
            italic,
            data,
        };

        self.register_font_asset(asset)
    }

    /// Get a loaded font face by font_id.
    pub fn get(&self, font_id: u64) -> Option<Arc<LoadedFontFace>> {
        self.loaded.get(&font_id).cloned()
    }

    /// Find a font face by family name, weight, and italic.
    ///
    /// Returns the best match from registered fonts.
    pub fn find(&self, family_name: &str, weight: FontWeight, italic: bool) -> Option<Arc<LoadedFontFace>> {
        let font_ids = self.families.get(family_name)?;

        font_ids
            .iter()
            .filter(|&&id| !self.is_default_ui_medium(id) && !self.is_ui_caption(id))
            .filter_map(|id| self.loaded.get(id))
            .filter(|face| face.italic == italic)
            .min_by_key(|face| ((face.weight.to_value() as i32 - weight.to_value() as i32).abs(), face.font_id))
            .cloned()
    }

    /// Get all loaded font faces.
    pub fn all_faces(&self) -> impl Iterator<Item = &Arc<LoadedFontFace>> {
        self.loaded.values()
    }

    /// Enumerate all faces (SPEC-049 requirement for fallback logic).
    ///
    /// Alias for `all_faces()`.
    pub fn faces(&self) -> impl Iterator<Item = &Arc<LoadedFontFace>> {
        self.loaded.values()
    }

    /// Look up a face by id (SPEC-049 requirement for renderer/backends).
    ///
    /// Alias for `get()`.
    pub fn get_face(&self, font_id: u64) -> Option<Arc<LoadedFontFace>> {
        self.get(font_id)
    }

    /// Register a font from raw bytes (SPEC-049 required API).
    ///
    /// Convenience method that wraps `load_font_memory`.
    pub fn load_font_bytes(&mut self, data: Arc<Vec<u8>>, family_name: String, weight: FontWeight, italic: bool) -> u64 {
        let asset = FontAsset {
            family_name,
            weight,
            italic,
            data,
        };
        self.register_font_asset(asset).expect("Failed to load font from bytes")
    }

    /// Get all registered family names.
    pub fn family_names(&self) -> impl Iterator<Item = &String> {
        self.families.keys()
    }

    /// Compute a stable font_id from font properties (SPEC-049 §10).
    ///
    /// Uses SHA-256 of the full font data for deterministic, cross-platform identity.
    fn compute_font_id(family_name: &str, postscript_name: &str, weight: FontWeight, italic: bool, data: &[u8]) -> u64 {
        use std::hash::{Hash, Hasher};

        // Compute SHA-256 of full font data
        let mut data_hasher = Sha256::new();
        data_hasher.update(data);
        let data_hash = data_hasher.finalize();

        // Combine all identity components into final hash
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        family_name.hash(&mut hasher);
        postscript_name.hash(&mut hasher);
        weight.to_value().hash(&mut hasher);
        italic.hash(&mut hasher);
        data_hash.as_slice().hash(&mut hasher);
        hasher.finish()
    }

    /// Create platform-specific font handle.
    #[cfg(windows)]
    fn create_platform_handle(data: Arc<Vec<u8>>) -> Result<PlatformFontHandle, FontLoadError> {
        // Create DirectWrite font face from memory
        use dwrote::FontFile;

        let font_file = FontFile::new_from_buffer(data).ok_or(FontLoadError::PlatformHandleFailed)?;

        let font_face = font_file
            .create_face(0, dwrote::DWRITE_FONT_SIMULATIONS_NONE)
            .map_err(|_| FontLoadError::PlatformHandleFailed)?;

        Ok(PlatformFontHandle::DirectWrite { font_face })
    }

    #[cfg(any(target_os = "macos", target_os = "ios"))]
    fn create_platform_handle(_data: Arc<Vec<u8>>) -> Result<PlatformFontHandle, FontLoadError> {
        // TODO: Create CoreText font from memory using CGDataProvider
        Ok(PlatformFontHandle::None)
    }

    #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios"))))]
    fn create_platform_handle(_data: Arc<Vec<u8>>) -> Result<PlatformFontHandle, FontLoadError> {
        // TODO: Create FreeType face from memory using FT_New_Memory_Face
        Ok(PlatformFontHandle::None)
    }

    #[cfg(not(any(windows, target_os = "macos", unix)))]
    fn create_platform_handle(_data: Arc<Vec<u8>>) -> Result<PlatformFontHandle, FontLoadError> {
        Ok(PlatformFontHandle::None)
    }
}

/// Errors that can occur during font loading.
#[derive(Debug, Clone)]
pub enum FontLoadError {
    /// Font data is invalid or corrupted
    InvalidFont,
    /// Failed to create TextShaper from font data
    ShaperCreationFailed,
    /// Failed to create platform-specific font handle
    PlatformHandleFailed,
    /// I/O error while reading font file
    IoError(String),
}

impl std::fmt::Display for FontLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FontLoadError::InvalidFont => write!(f, "Invalid or corrupted font data"),
            FontLoadError::ShaperCreationFailed => write!(f, "Failed to create text shaper"),
            FontLoadError::PlatformHandleFailed => {
                write!(f, "Failed to create platform font handle")
            }
            FontLoadError::IoError(e) => write!(f, "I/O error: {}", e),
        }
    }
}

impl std::error::Error for FontLoadError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_font_weight_conversion() {
        assert_eq!(FontWeight::Regular.to_value(), 400);
        assert_eq!(FontWeight::Bold.to_value(), 700);
        assert_eq!(FontWeight::from_value(400), FontWeight::Regular);
        assert_eq!(FontWeight::from_value(700), FontWeight::Bold);
        assert_eq!(FontWeight::from_value(450), FontWeight::Medium);
    }

    #[test]
    fn test_font_id_determinism() {
        // Same inputs should always produce same font_id
        let data = b"fake font data for testing";
        let id1 = FontManager::compute_font_id("Inter", "Inter-Regular", FontWeight::Regular, false, data);
        let id2 = FontManager::compute_font_id("Inter", "Inter-Regular", FontWeight::Regular, false, data);
        assert_eq!(id1, id2, "font_id must be deterministic");

        // Different data should produce different font_id
        let data2 = b"different font data";
        let id3 = FontManager::compute_font_id("Inter", "Inter-Regular", FontWeight::Regular, false, data2);
        assert_ne!(id1, id3, "Different data should produce different font_id");

        // Different weight should produce different font_id
        let id4 = FontManager::compute_font_id("Inter", "Inter-Bold", FontWeight::Bold, false, data);
        assert_ne!(id1, id4, "Different weight should produce different font_id");

        // Different italic should produce different font_id
        let id5 = FontManager::compute_font_id("Inter", "Inter-Italic", FontWeight::Regular, true, data);
        assert_ne!(id1, id5, "Different italic should produce different font_id");
    }

    #[test]
    fn test_coverage_map_basic() {
        let mut map = CoverageMap::new();
        assert!(!map.is_populated());
        assert_eq!(map.coverage_count(), 0);
        assert!(!map.covers('A'));

        map.mark_supported('A');
        map.mark_supported('B');
        map.mark_supported('C');

        assert!(map.is_populated());
        assert_eq!(map.coverage_count(), 3);
        assert!(map.covers('A'));
        assert!(map.covers('B'));
        assert!(map.covers('C'));
        assert!(!map.covers('D'));
    }

    #[test]
    fn test_font_family_enum() {
        let inter = FontFamily::named("Inter");
        assert_eq!(inter, FontFamily::Named("Inter".to_string()));

        let sans = FontFamily::SansSerif;
        assert!(matches!(sans, FontFamily::SansSerif));

        let serif = FontFamily::Serif;
        assert!(matches!(serif, FontFamily::Serif));

        let mono = FontFamily::Monospace;
        assert!(matches!(mono, FontFamily::Monospace));

        let system = FontFamily::SystemUI;
        assert!(matches!(system, FontFamily::SystemUI));
    }

    #[test]
    fn test_font_stack_operations() {
        let empty = FontStack::new();
        assert!(empty.is_empty());

        let single = FontStack::single(FontFamily::named("Inter"));
        assert!(!single.is_empty());
        assert_eq!(single.iter().count(), 1);

        let multi = FontStack::from_families(vec![FontFamily::named("Inter"), FontFamily::SansSerif, FontFamily::SystemUI]);
        assert_eq!(multi.iter().count(), 3);

        let chained = FontStack::single(FontFamily::named("Roboto"))
            .with_fallback(FontFamily::SansSerif)
            .with_fallback(FontFamily::SystemUI);
        assert_eq!(chained.iter().count(), 3);
    }

    #[test]
    fn test_font_descriptor() {
        let desc = FontDescriptor::new(FontFamily::named("Inter"), FontWeight::Bold, true);
        assert_eq!(desc.family, FontFamily::Named("Inter".to_string()));
        assert_eq!(desc.weight, FontWeight::Bold);
        assert!(desc.italic);
    }

    #[test]
    fn test_font_collection() {
        let mut collection = FontCollection::new("Inter");
        assert_eq!(collection.family, "Inter");
        assert!(collection.faces.is_empty());

        collection.add_face(FontAsset {
            family_name: "Inter".to_string(),
            weight:      FontWeight::Regular,
            italic:      false,
            data:        Arc::new(vec![]),
        });

        assert_eq!(collection.faces.len(), 1);
    }

    #[test]
    fn test_font_manager_new() {
        let manager = FontManager::new();
        assert_eq!(manager.faces().count(), 0);
        assert_eq!(manager.family_names().count(), 0);
    }
}
