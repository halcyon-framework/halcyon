//! RFC-HAL-103 Stage 1: System font provider with legacy Inter separation.
//!
//! This module provides:
//! - `load_default_system_ui_font()` - Returns native OS UI font (currently stub, returns None)
//! - `load_legacy_embedded_inter()` - Returns bundled Inter-Regular as explicit legacy fallback
//!
//! RULE: No function named "system" may ever return Inter implicitly.
//!
//! Consumers:
//! - `FontManagerTextEngine` (UI thread shaping)
//! - `WgpuRenderer` (glyph rasterization via FontManager)

use crate::platform::font_manager::FontWeight;
use std::sync::Arc;

/// Bundled legacy font (Inter-Regular) for fallback when OS font discovery fails.
static EMBEDDED_INTER_FONT: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");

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

/// Load the native OS system UI font.
///
/// Returns `Some(descriptor)` if the platform provides a system UI font,
/// `None` if discovery fails or is not yet implemented.
///
/// # Platform behavior
/// - macOS: Will query CoreText for SF system font (not yet implemented)
/// - Windows: Will query DirectWrite for Segoe UI (not yet implemented)
/// - Linux: Will query fontconfig for system-ui (not yet implemented)
///
/// Currently returns `None` on all platforms (RFC-HAL-103 Stage 1 stub).
pub fn load_default_system_ui_font() -> Option<SystemFontDescriptor> {
    // RFC-HAL-103 Stage 1: Stub - no OS font discovery yet
    // Stage 5 (macOS), Stage 4 (Windows), Stage 6 (Linux) will implement this
    None
}

/// Load the legacy embedded Inter font as fallback.
///
/// This is the ONLY way to access the bundled Inter font.
/// Use this when `load_default_system_ui_font()` returns `None`.
///
/// This function exists to:
/// 1. Provide a guaranteed fallback font when OS discovery fails
/// 2. Maintain backwards compatibility during RFC-HAL-103 migration
/// 3. Support tests and tooling that need a known font
pub fn load_legacy_embedded_inter() -> SystemFontDescriptor {
    SystemFontDescriptor {
        family_name: "Inter".to_string(),
        weight: FontWeight::Regular,
        italic: false,
        data: Arc::new(EMBEDDED_INTER_FONT.to_vec()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_default_system_ui_font_returns_none() {
        // RFC-HAL-103 Stage 1: Must return None until OS discovery is implemented
        assert!(
            load_default_system_ui_font().is_none(),
            "Stage 1 stub must return None"
        );
    }

    #[test]
    fn test_load_legacy_embedded_inter() {
        let descriptor = load_legacy_embedded_inter();
        assert_eq!(descriptor.family_name, "Inter");
        assert_eq!(descriptor.weight, FontWeight::Regular);
        assert!(!descriptor.italic);
        assert!(!descriptor.data.is_empty(), "Font data should not be empty");
    }

    #[test]
    fn test_legacy_inter_data_consistency() {
        let d1 = load_legacy_embedded_inter();
        let d2 = load_legacy_embedded_inter();
        assert_eq!(d1.data.len(), d2.data.len());
        assert_eq!(&*d1.data, &*d2.data, "Font data should be consistent");
    }
}
