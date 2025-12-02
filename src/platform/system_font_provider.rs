//! System font provider for default UI font.
//!
//! This module provides the authoritative source for the default UI font bytes
//! used throughout Halcyon. Currently returns the bundled Inter-Regular font;
//! future versions will support platform-native font discovery.
//!
//! Consumers:
//! - `FontManagerTextEngine` (UI thread shaping)
//! - `WgpuRenderer` (glyph rasterization via FontManager)

use crate::platform::font_manager::{FontLoadError, FontWeight};
use std::sync::Arc;

/// Bundled default font (Inter-Regular) until replaced by native font discovery.
static EMBEDDED_DEFAULT_FONT: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");

/// Descriptor for a system font, containing all metadata and raw font data.
#[derive(Clone)]
pub struct SystemFontDescriptor {
    /// Font family name (e.g., "Inter", "SF Pro")
    pub family_name: String,
    /// Font weight
    pub weight: FontWeight,
    /// Whether the font is italic
    pub italic: bool,
    /// Raw font file data (TTF/OTF)
    pub data: Arc<Vec<u8>>,
}

/// Load the default system font for UI rendering.
///
/// Returns a descriptor containing the font bytes and metadata.
/// Currently returns the bundled Inter-Regular font; future versions
/// will query the platform for the native UI font.
///
/// # Errors
///
/// Returns `FontLoadError` if the font data is invalid (should not happen
/// with the bundled font, but possible with future platform font loading).
pub fn load_default_system_font() -> Result<SystemFontDescriptor, FontLoadError> {
    Ok(SystemFontDescriptor {
        family_name: "Inter".to_string(),
        weight: FontWeight::Regular,
        italic: false,
        data: Arc::new(EMBEDDED_DEFAULT_FONT.to_vec()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_default_system_font() {
        let descriptor = load_default_system_font().expect("Should load default font");
        assert_eq!(descriptor.family_name, "Inter");
        assert_eq!(descriptor.weight, FontWeight::Regular);
        assert!(!descriptor.italic);
        assert!(!descriptor.data.is_empty(), "Font data should not be empty");
    }

    #[test]
    fn test_font_data_consistency() {
        let d1 = load_default_system_font().expect("Should load");
        let d2 = load_default_system_font().expect("Should load");
        assert_eq!(d1.data.len(), d2.data.len());
        assert_eq!(&*d1.data, &*d2.data, "Font data should be consistent");
    }
}
