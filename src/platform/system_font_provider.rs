//! RFC-HAL-103 Stage 1-4: System font provider with platform-specific discovery.
//!
//! This module provides:
//! - `load_default_system_ui_font()` - Returns native OS UI font
//!   - Windows: Segoe UI via DirectWrite (Stage 4)
//!   - macOS: SF system font via CoreText (Stage 5 - not yet implemented)
//!   - Linux: system-ui via fontconfig (Stage 6 - not yet implemented)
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
/// - Windows: Queries DirectWrite for Segoe UI Regular (RFC-HAL-103 Stage 4)
/// - macOS: Will query CoreText for SF system font (Stage 5 - not yet implemented)
/// - Linux: Will query fontconfig for system-ui (Stage 6 - not yet implemented)
pub fn load_default_system_ui_font() -> Option<SystemFontDescriptor> {
    // Hard proof startup log
    eprintln!(
        "[HALCYON STAGE4 DIAG] OS={} ARCH={}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    eprintln!("[HALCYON STAGE4 DIAG] load_default_system_ui_font() ENTRY");

    #[cfg(target_os = "windows")]
    {
        load_windows_system_ui_font()
    }

    #[cfg(not(target_os = "windows"))]
    {
        eprintln!("[HALCYON STAGE4 DIAG] Not Windows, returning None");
        // RFC-HAL-103 Stage 5-6: macOS and Linux not yet implemented
        None
    }
}

// ============================================================================
// RFC-HAL-103 Stage 4: Windows SystemUI via DirectWrite
// ============================================================================

/// Load Segoe UI Regular via DirectWrite system font collection.
///
/// Discovery flow:
/// 1. Get system font collection
/// 2. Find "Segoe UI" family
/// 3. Select Regular weight, non-italic face
/// 4. Extract font file bytes via IDWriteFontFileStream
///
/// Returns `None` on any failure (family not found, wrong weight, stream error).
#[cfg(target_os = "windows")]
fn load_windows_system_ui_font() -> Option<SystemFontDescriptor> {
    use dwrote::{FontCollection, FontStretch, FontStyle, FontWeight as DWriteFontWeight};

    eprintln!("[HALCYON STAGE4 DIAG] load_windows_system_ui_font() ENTRY");

    // 1. Get system font collection
    let collection = FontCollection::system();
    eprintln!("[HALCYON STAGE4 DIAG] FontCollection::system() OK");

    // 2. Find Segoe UI family (case-insensitive by DirectWrite)
    let family_result = collection.font_family_by_name("Segoe UI");
    let family = match family_result {
        Ok(Some(f)) => {
            eprintln!("[HALCYON STAGE4 DIAG] font_family_by_name(\"Segoe UI\") = FOUND");
            f
        }
        Ok(None) => {
            eprintln!("[HALCYON STAGE4 DIAG] font_family_by_name(\"Segoe UI\") = NOT FOUND (None)");
            return None;
        }
        Err(e) => {
            eprintln!(
                "[HALCYON STAGE4 DIAG] font_family_by_name(\"Segoe UI\") = ERROR {:?}",
                e
            );
            return None;
        }
    };

    // 3. Select Regular, non-italic face
    let font = match family.first_matching_font(
        DWriteFontWeight::Regular,
        FontStretch::Normal,
        FontStyle::Normal,
    ) {
        Ok(f) => {
            eprintln!("[HALCYON STAGE4 DIAG] first_matching_font() = OK");
            f
        }
        Err(e) => {
            eprintln!(
                "[HALCYON STAGE4 DIAG] first_matching_font() = ERROR {:?}",
                e
            );
            return None;
        }
    };

    // 4. Get FontFace and extract files
    let font_face = font.create_font_face();
    let files = match font_face.files() {
        Ok(f) => {
            eprintln!(
                "[HALCYON STAGE4 DIAG] font_face.files() = OK, count={}",
                f.len()
            );
            f
        }
        Err(e) => {
            eprintln!("[HALCYON STAGE4 DIAG] font_face.files() = ERROR {:?}", e);
            return None;
        }
    };

    // 5. Extract font file bytes
    // Accept multiple files – Windows 10/11 may expose Segoe UI as TTC or variable font
    // dwrote abstracts this correctly and returns valid bytes from any backing file
    let mut data: Option<Vec<u8>> = None;

    for (i, file) in files.into_iter().enumerate() {
        match file.font_file_bytes() {
            Ok(bytes) if !bytes.is_empty() => {
                eprintln!(
                    "[HALCYON STAGE4 DIAG] file[{}].font_file_bytes() = OK, len={}",
                    i,
                    bytes.len()
                );
                data = Some(bytes);
                break;
            }
            Ok(_) => {
                eprintln!(
                    "[HALCYON STAGE4 DIAG] file[{}].font_file_bytes() = EMPTY",
                    i
                );
            }
            Err(e) => {
                eprintln!(
                    "[HALCYON STAGE4 DIAG] file[{}].font_file_bytes() = ERROR {:?}",
                    i, e
                );
            }
        }
    }

    let data = match data {
        Some(d) => d,
        None => {
            eprintln!("[HALCYON STAGE4 DIAG] No valid font file bytes found");
            return None;
        }
    };

    let descriptor = SystemFontDescriptor {
        family_name: "Segoe UI".to_string(),
        weight: FontWeight::Regular,
        italic: false,
        data: Arc::new(data),
    };

    eprintln!(
        "[HALCYON STAGE4 DIAG] SUCCESS: family={} bytes={}",
        descriptor.family_name,
        descriptor.data.len()
    );

    Some(descriptor)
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

    /// On non-Windows platforms, load_default_system_ui_font returns None (not yet implemented)
    #[test]
    #[cfg(not(target_os = "windows"))]
    fn test_load_default_system_ui_font_returns_none_on_non_windows() {
        // RFC-HAL-103 Stage 5-6: macOS and Linux not yet implemented
        assert!(
            load_default_system_ui_font().is_none(),
            "Non-Windows platforms should return None until Stage 5-6"
        );
    }

    /// On Windows, load_default_system_ui_font returns Segoe UI
    #[test]
    #[cfg(target_os = "windows")]
    fn test_load_default_system_ui_font_returns_segoe_ui_on_windows() {
        // RFC-HAL-103 Stage 4: Windows should return Segoe UI
        let descriptor = load_default_system_ui_font();
        assert!(descriptor.is_some(), "Windows should find Segoe UI");

        let descriptor = descriptor.unwrap();
        assert_eq!(descriptor.family_name, "Segoe UI");
        assert_eq!(descriptor.weight, FontWeight::Regular);
        assert!(!descriptor.italic);
        assert!(!descriptor.data.is_empty(), "Font data should not be empty");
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
