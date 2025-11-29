//! RFC-HAL-051: Unified Font Loading & Asset Management
//!
//! Provides the single, universal font pipeline for Halcyon:
//! - Loading fonts from file, memory, embedded assets
//! - Registering fonts into the engine at runtime
//! - Creating LoadedFontFace objects with complete cross-platform metadata
//! - Ensuring byte-for-byte consistent input to rustybuzz (shaping) and backends (rasterization)

use crate::core::text_shaper::TextShaper;
use std::collections::HashMap;
use std::sync::Arc;

/// Font weight as specified in OpenType.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FontWeight {
    Thin,       // 100
    ExtraLight, // 200
    Light,      // 300
    #[default]
    Regular, // 400
    Medium,     // 500
    SemiBold,   // 600
    Bold,       // 700
    ExtraBold,  // 800
    Black,      // 900
}

impl FontWeight {
    /// Convert to numeric weight value (100-900).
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

    /// Create from numeric weight value.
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

/// Raw font resource (source-agnostic).
#[derive(Debug, Clone)]
pub struct FontAsset {
    /// Font family name (e.g., "Inter", "Noto Sans")
    pub family_name: String,
    /// Font weight
    pub weight: FontWeight,
    /// Whether the font is italic
    pub italic: bool,
    /// Raw font file data (TTF/OTF)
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
    /// macOS CoreText (CTFontRef)
    #[cfg(target_os = "macos")]
    CoreText {
        // CTFont created from our font data
        // font: core_text::font::CTFont,
    },
    /// Linux/Unix FreeType (FT_Face)
    #[cfg(all(unix, not(target_os = "macos")))]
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
            #[cfg(target_os = "macos")]
            PlatformFontHandle::CoreText { .. } => f.debug_struct("CoreText").finish(),
            #[cfg(all(unix, not(target_os = "macos")))]
            PlatformFontHandle::FreeType { .. } => f.debug_struct("FreeType").finish(),
            PlatformFontHandle::None => f.debug_struct("None").finish(),
        }
    }
}

/// Fully constructed font with shaper and platform state.
///
/// This is the ONLY object backend code ever interacts with.
/// Guarantees: same bytes for shaping (rustybuzz) and rasterization (backend).
#[derive(Debug)]
pub struct LoadedFontFace {
    /// Stable font identifier (hash of family, weight, italic, data)
    pub font_id: u64,
    /// Font family name
    pub family_name: String,
    /// PostScript name from the font
    pub postscript_name: String,
    /// Font weight
    pub weight: FontWeight,
    /// Whether the font is italic
    pub italic: bool,
    /// Raw font data (shared with shaper)
    pub data: Arc<Vec<u8>>,
    /// Font design units per em
    pub units_per_em: u16,
    /// Unified text shaper (rustybuzz)
    pub shaper: Arc<TextShaper>,
    /// Platform-specific handle for rasterization
    pub platform_handle: PlatformFontHandle,
}

impl LoadedFontFace {
    /// Check if this face supports a specific codepoint.
    ///
    /// Uses ttf-parser to query the CMAP table.
    pub fn supports(&self, codepoint: char) -> bool {
        if let Ok(face) = ttf_parser::Face::parse(&self.data, 0) {
            face.glyph_index(codepoint).is_some()
        } else {
            false
        }
    }

    /// Get glyph ID for a codepoint, if supported.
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
#[derive(Debug, Default)]
pub struct FontManager {
    /// Loaded fonts by font_id
    loaded: HashMap<u64, Arc<LoadedFontFace>>,
    /// Family name -> list of font_ids (for weight/style matching)
    families: HashMap<String, Vec<u64>>,
}

impl FontManager {
    /// Create a new empty FontManager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a font asset and return the stable font_id.
    ///
    /// Creates the TextShaper and platform handle from the same font data.
    pub fn register_font_asset(&mut self, asset: FontAsset) -> Result<u64, FontLoadError> {
        // Parse font metadata using ttf-parser
        let face =
            ttf_parser::Face::parse(&asset.data, 0).map_err(|_| FontLoadError::InvalidFont)?;

        let postscript_name = face
            .names()
            .into_iter()
            .find(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
            .and_then(|n| n.to_string())
            .unwrap_or_else(|| asset.family_name.clone());

        let units_per_em = face.units_per_em();

        // Create TextShaper from the same font data
        let shaper = TextShaper::new(asset.data.clone(), units_per_em)
            .ok_or(FontLoadError::ShaperCreationFailed)?;

        // Generate stable font_id
        let font_id = Self::compute_font_id(
            &asset.family_name,
            &postscript_name,
            asset.weight,
            asset.italic,
            &asset.data,
        );

        // Create platform handle (platform-specific)
        let platform_handle = Self::create_platform_handle(asset.data.clone())?;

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
        };

        // Store in registry
        let face_arc = Arc::new(loaded_face);
        self.loaded.insert(font_id, face_arc);

        // Update family index
        self.families
            .entry(asset.family_name)
            .or_default()
            .push(font_id);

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
    pub fn load_font_memory(
        &mut self,
        data: Arc<Vec<u8>>,
        family_name: Option<String>,
    ) -> Result<u64, FontLoadError> {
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
    pub fn find(
        &self,
        family_name: &str,
        weight: FontWeight,
        italic: bool,
    ) -> Option<Arc<LoadedFontFace>> {
        let font_ids = self.families.get(family_name)?;

        // Find exact match first
        for &font_id in font_ids {
            if let Some(face) = self.loaded.get(&font_id) {
                if face.weight == weight && face.italic == italic {
                    return Some(face.clone());
                }
            }
        }

        // Find closest weight match
        let mut best_match: Option<(Arc<LoadedFontFace>, i32)> = None;
        for &font_id in font_ids {
            if let Some(face) = self.loaded.get(&font_id) {
                if face.italic == italic {
                    let weight_diff =
                        (face.weight.to_value() as i32 - weight.to_value() as i32).abs();
                    if best_match.is_none() || weight_diff < best_match.as_ref().unwrap().1 {
                        best_match = Some((face.clone(), weight_diff));
                    }
                }
            }
        }

        best_match.map(|(face, _)| face)
    }

    /// Get all loaded font faces.
    pub fn all_faces(&self) -> impl Iterator<Item = &Arc<LoadedFontFace>> {
        self.loaded.values()
    }

    /// Get all registered family names.
    pub fn families(&self) -> impl Iterator<Item = &String> {
        self.families.keys()
    }

    /// Compute a stable font_id from font properties.
    fn compute_font_id(
        family_name: &str,
        postscript_name: &str,
        weight: FontWeight,
        italic: bool,
        data: &[u8],
    ) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        family_name.hash(&mut hasher);
        postscript_name.hash(&mut hasher);
        weight.to_value().hash(&mut hasher);
        italic.hash(&mut hasher);
        // Hash first 1KB of data for stability without being too slow
        data[..data.len().min(1024)].hash(&mut hasher);
        hasher.finish()
    }

    /// Create platform-specific font handle.
    #[cfg(windows)]
    fn create_platform_handle(data: Arc<Vec<u8>>) -> Result<PlatformFontHandle, FontLoadError> {
        // Create DirectWrite font face from memory
        use dwrote::FontFile;

        let font_file =
            FontFile::new_from_buffer(data).ok_or(FontLoadError::PlatformHandleFailed)?;

        let font_face = font_file
            .create_face(0, dwrote::DWRITE_FONT_SIMULATIONS_NONE)
            .map_err(|_| FontLoadError::PlatformHandleFailed)?;

        Ok(PlatformFontHandle::DirectWrite { font_face })
    }

    #[cfg(target_os = "macos")]
    fn create_platform_handle(_data: Arc<Vec<u8>>) -> Result<PlatformFontHandle, FontLoadError> {
        // TODO: Create CoreText font from memory using CGDataProvider
        Ok(PlatformFontHandle::None)
    }

    #[cfg(all(unix, not(target_os = "macos")))]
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
}
