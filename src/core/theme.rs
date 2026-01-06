use crate::core::scene::Color;

// ============================================================================
// Canonical Theme System
// Single source of truth for ALL spacing, radii, typography, colors, density.
// ============================================================================

/// Density mode drives all geometry calculations
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DensityMode {
    Compact,
    #[default]
    Regular,
    Comfortable,
}

// ============================================================================
// GeometrySpec: Per-widget geometry values driven by density
// ============================================================================

/// TextField geometry values
#[derive(Debug, Clone, Copy)]
pub struct TextFieldGeometry {
    pub height: f32,
    pub padding_x: f32,
    pub padding_y: f32,
    pub radius: f32,
    pub icon_size: f32,
    pub min_hit_size: f32,
}

/// Button geometry values
#[derive(Debug, Clone, Copy)]
pub struct ButtonGeometry {
    pub height: f32,
    pub padding_x: f32,
    pub padding_y: f32,
    pub radius: f32,
}

/// Checkbox geometry values
#[derive(Debug, Clone, Copy)]
pub struct CheckboxGeometry {
    pub size: f32,
    pub radius: f32,
    pub border_thickness: f32,
    pub focus_ring_thickness: f32,
    pub focus_ring_padding: f32,
    pub checkmark_inset: f32,
    pub checkmark_thickness: f32,
    pub checkmark_leg_ratio: f32,
}

/// Icon geometry values
#[derive(Debug, Clone, Copy)]
pub struct IconGeometry {
    pub size_small: f32,
    pub size_regular: f32,
    pub size_large: f32,
}

/// Master geometry specification holding all widget geometries
#[derive(Debug, Clone, Copy)]
pub struct GeometrySpec {
    pub text_field: TextFieldGeometry,
    pub button: ButtonGeometry,
    pub checkbox: CheckboxGeometry,
    pub icon: IconGeometry,
}

impl GeometrySpec {
    /// Factory method: create geometry spec for a given density mode and typography.
    ///
    /// # Control Height Contract (RFC-HAL-092)
    ///
    /// Control heights are DERIVED from typography, not hardcoded:
    /// ```text
    /// control_height = ceil(line_height + 2 * padding_y)
    /// ```
    ///
    /// This guarantees the invariant:
    /// ```text
    /// control_height >= ascent + descent + 2 * padding_y
    /// ```
    ///
    /// Without this contract, vertical centering is mathematically impossible.
    pub fn for_density(d: DensityMode, typography: &TypographySpec) -> Self {
        // Control height = line_height + vertical padding
        // line_height already contains ascent + descent + line_gap
        let line_height = typography.line_height;

        match d {
            DensityMode::Compact => {
                let padding_y = 2.0;
                let control_height = (line_height + 2.0 * padding_y).ceil();
                Self {
                    text_field: TextFieldGeometry {
                        height: control_height,
                        padding_x: 4.0,
                        padding_y,
                        radius: 4.0,
                        icon_size: 14.0,
                        min_hit_size: control_height,
                    },
                    button: ButtonGeometry {
                        height: control_height,
                        padding_x: 8.0,
                        padding_y,
                        radius: 4.0,
                    },
                    checkbox: CheckboxGeometry {
                        size: 14.0,
                        radius: 3.0,
                        border_thickness: 1.0,
                        focus_ring_thickness: 2.0,
                        focus_ring_padding: 2.0,
                        checkmark_inset: 3.5,
                        checkmark_thickness: 2.0,
                        checkmark_leg_ratio: 0.5,
                    },
                    icon: IconGeometry {
                        size_small: 12.0,
                        size_regular: 14.0,
                        size_large: 18.0,
                    },
                }
            }
            DensityMode::Regular => {
                let padding_y = 4.0;
                let control_height = (line_height + 2.0 * padding_y).ceil();
                Self {
                    text_field: TextFieldGeometry {
                        height: control_height,
                        padding_x: 6.0,
                        padding_y,
                        radius: 6.0,
                        icon_size: 16.0,
                        min_hit_size: control_height,
                    },
                    button: ButtonGeometry {
                        height: control_height,
                        padding_x: 12.0,
                        padding_y,
                        radius: 6.0,
                    },
                    checkbox: CheckboxGeometry {
                        size: 16.0,
                        radius: 4.0,
                        border_thickness: 1.0,
                        focus_ring_thickness: 2.0,
                        focus_ring_padding: 2.0,
                        checkmark_inset: 4.0,
                        checkmark_thickness: 2.0,
                        checkmark_leg_ratio: 0.5,
                    },
                    icon: IconGeometry {
                        size_small: 14.0,
                        size_regular: 16.0,
                        size_large: 20.0,
                    },
                }
            }
            DensityMode::Comfortable => {
                let padding_y = 6.0;
                let control_height = (line_height + 2.0 * padding_y).ceil();
                Self {
                    text_field: TextFieldGeometry {
                        height: control_height,
                        padding_x: 8.0,
                        padding_y,
                        radius: 8.0,
                        icon_size: 18.0,
                        min_hit_size: control_height,
                    },
                    button: ButtonGeometry {
                        height: control_height,
                        padding_x: 16.0,
                        padding_y,
                        radius: 8.0,
                    },
                    checkbox: CheckboxGeometry {
                        size: 18.0,
                        radius: 5.0,
                        border_thickness: 1.0,
                        focus_ring_thickness: 2.0,
                        focus_ring_padding: 2.0,
                        checkmark_inset: 4.5,
                        checkmark_thickness: 3.0,
                        checkmark_leg_ratio: 0.5,
                    },
                    icon: IconGeometry {
                        size_small: 16.0,
                        size_regular: 18.0,
                        size_large: 24.0,
                    },
                }
            }
        }
    }
}

// ============================================================================
// TypographySpec: Font sizes, line heights, baseline offsets
// ============================================================================

/// Typography specification
#[derive(Debug, Clone, Copy)]
pub struct TypographySpec {
    pub font_size: f32,
    pub line_height: f32,
    pub baseline_offset: f32,
    pub placeholder_opacity: f32,
    pub caret_thickness: f32,
}

impl Default for TypographySpec {
    fn default() -> Self {
        Self {
            font_size: 14.0,
            line_height: 20.0,
            // INV-TYPO-CTRL-1: baseline_offset must be 0 for geometric centering.
            // Non-zero values break the "glyph box centered in control" invariant.
            baseline_offset: 0.0,
            placeholder_opacity: 0.45,
            caret_thickness: 2.0,
        }
    }
}

// ============================================================================
// ColorSpec: Semantic color tokens organized by role
// ============================================================================

/// Semantic color specification.
///
/// Colors are grouped by semantic role for consistent theming:
/// - **Text**: content colors (text, muted, placeholder)
/// - **Surface**: background colors (background, surface, hover states)
/// - **Border**: outline colors (border, focused border)
/// - **Accent**: primary interactive color
/// - **Focus**: focus indicator colors
/// - **Selection**: selection highlight colors
/// - **Disabled**: disabled state colors
/// - **Widget-specific**: button, scrollbar, list tokens
#[derive(Debug, Clone, Copy)]
pub struct ColorSpec {
    // ========================================================================
    // Text — content colors
    // ========================================================================
    pub text: Color,
    pub text_muted: Color,
    pub placeholder: Color,

    // ========================================================================
    // Surface — background colors
    // ========================================================================
    pub background: Color,
    pub surface: Color,
    pub surface_hover: Color,
    pub surface_active: Color,

    // ========================================================================
    // Border — outline colors
    // ========================================================================
    pub border: Color,
    pub border_focused: Color,

    // ========================================================================
    // Accent — primary interactive color
    // ========================================================================
    pub primary: Color,

    // ========================================================================
    // Focus — focus indicator colors
    // ========================================================================
    pub focus_ring: Color,

    // ========================================================================
    // Selection — selection highlight colors
    // ========================================================================
    pub selection: Color,
    pub caret: Color,

    // ========================================================================
    // Disabled — disabled state colors
    // ========================================================================
    pub disabled_text: Color,
    pub disabled_background: Color,

    // ========================================================================
    // Widget-specific: Button
    // ========================================================================
    pub button_background: Color,
    pub button_hover: Color,
    pub button_active: Color,

    // ========================================================================
    // Widget-specific: Scrollbar
    // ========================================================================
    pub scrollbar_track: Color,
    pub scrollbar_thumb: Color,
    pub scrollbar_thumb_hover: Color,
    pub scrollbar_thumb_active: Color,

    // ========================================================================
    // Widget-specific: List
    // ========================================================================
    pub list_background: Color,
    pub list_background_alt: Color,
    pub list_selection: Color,
    pub list_focus_outline: Color,
}

impl ColorSpec {
    /// Dark theme color spec
    pub fn dark() -> Self {
        Self {
            // Text
            text: Color::from_hex(0xffffff),
            text_muted: Color::rgba(1.0, 1.0, 1.0, 0.6),
            placeholder: Color::rgba(1.0, 1.0, 1.0, 0.45),

            // Surfaces
            background: Color::from_hex(0x1e1e1e),
            surface: Color::from_hex(0x2a2a2a),
            surface_hover: Color::from_hex(0x3a3a3a),
            surface_active: Color::from_hex(0x4a4a4a),

            // Borders
            border: Color::from_hex(0x505050),
            border_focused: Color::from_hex(0x5bc0ff),

            // Accent
            primary: Color::from_hex(0x5bc0ff),

            // Focus
            focus_ring: Color::from_hex(0x5bc0ff),

            // Selection
            selection: Color::rgba(0.357, 0.753, 1.0, 0.3),
            caret: Color::from_hex(0x5bc0ff),

            // Disabled (placeholder values)
            disabled_text: Color::rgba(1.0, 1.0, 1.0, 0.38),
            disabled_background: Color::from_hex(0x3a3a3a),

            // Buttons
            button_background: Color::from_hex(0x1a5276),
            button_hover: Color::from_hex(0x2980b9),
            button_active: Color::from_hex(0x3498db),

            // Scrollbar (placeholder values from former ScrollbarColors)
            scrollbar_track: Color::from_hex(0x303030),
            scrollbar_thumb: Color::from_hex(0x606060),
            scrollbar_thumb_hover: Color::from_hex(0x808080),
            scrollbar_thumb_active: Color::from_hex(0xA0A0A0),

            // List (placeholder values from former ListVisualStyle)
            list_background: Color::new(0.12, 0.12, 0.12, 1.0),
            list_background_alt: Color::new(0.16, 0.16, 0.16, 1.0),
            list_selection: Color::new(0.10, 0.45, 0.85, 1.0),
            list_focus_outline: Color::new(1.0, 0.55, 0.0, 1.0),
        }
    }

    /// Light theme color spec
    pub fn light() -> Self {
        Self {
            // Text
            text: Color::from_hex(0x000000),
            text_muted: Color::rgba(0.0, 0.0, 0.0, 0.6),
            placeholder: Color::rgba(0.0, 0.0, 0.0, 0.45),

            // Surfaces
            background: Color::from_hex(0xffffff),
            surface: Color::from_hex(0xf5f5f5),
            surface_hover: Color::from_hex(0xe8e8e8),
            surface_active: Color::from_hex(0xd0d0d0),

            // Borders
            border: Color::from_hex(0xd0d0d0),
            border_focused: Color::from_hex(0x1976d2),

            // Accent
            primary: Color::from_hex(0x1976d2),

            // Focus
            focus_ring: Color::from_hex(0x1976d2),

            // Selection
            selection: Color::rgba(0.098, 0.463, 0.824, 0.3),
            caret: Color::from_hex(0x1976d2),

            // Disabled (placeholder values)
            disabled_text: Color::rgba(0.0, 0.0, 0.0, 0.38),
            disabled_background: Color::from_hex(0xe0e0e0),

            // Buttons
            button_background: Color::from_hex(0x1a5276),
            button_hover: Color::from_hex(0x2980b9),
            button_active: Color::from_hex(0x3498db),

            // Scrollbar (light theme placeholder values)
            scrollbar_track: Color::from_hex(0xe0e0e0),
            scrollbar_thumb: Color::from_hex(0xa0a0a0),
            scrollbar_thumb_hover: Color::from_hex(0x808080),
            scrollbar_thumb_active: Color::from_hex(0x606060),

            // List (light theme placeholder values)
            list_background: Color::new(0.95, 0.95, 0.95, 1.0),
            list_background_alt: Color::new(0.90, 0.90, 0.90, 1.0),
            list_selection: Color::new(0.10, 0.45, 0.85, 1.0),
            list_focus_outline: Color::new(0.0, 0.45, 0.85, 1.0),
        }
    }
}

// ============================================================================
// InteractionSpec: Timing values for caret blink, clicks, hover, etc.
// ============================================================================

/// Interaction timing specification
#[derive(Debug, Clone, Copy)]
pub struct InteractionSpec {
    pub caret_blink_ms: u16,
    pub click_interval_ms: u16,
    pub hover_delay_ms: u16,
    pub press_slop_px: f32,
}

impl Default for InteractionSpec {
    fn default() -> Self {
        Self {
            caret_blink_ms: 530,
            click_interval_ms: 280,
            hover_delay_ms: 40,
            press_slop_px: 3.0,
        }
    }
}

// ============================================================================
// Theme: The single authoritative theme struct
// ============================================================================

/// Canonical theme with density-driven geometry
///
/// This is the single source of truth for ALL spacing, radii, typography,
/// colors, and interaction timing. Widgets MUST NOT hardcode these values.
///
/// Immutable during layout/paint. Stored globally in App, exposed through
/// LayoutContext and PaintContext.
#[derive(Debug, Clone)]
pub struct Theme {
    pub density: DensityMode,
    pub geometry: GeometrySpec,
    pub typography: TypographySpec,
    pub colors: ColorSpec,
    pub interaction: InteractionSpec,
    /// Track whether this is a dark theme (for toggle logic)
    is_dark: bool,
}

impl Theme {
    /// Create a dark theme with the given density
    pub fn dark() -> Self {
        Self::dark_with_density(DensityMode::Regular)
    }

    /// Create a dark theme with specific density
    pub fn dark_with_density(density: DensityMode) -> Self {
        let typography = TypographySpec::default();
        Self {
            density,
            geometry: GeometrySpec::for_density(density, &typography),
            typography,
            colors: ColorSpec::dark(),
            interaction: InteractionSpec::default(),
            is_dark: true,
        }
    }

    /// Create a light theme with the given density
    pub fn light() -> Self {
        Self::light_with_density(DensityMode::Regular)
    }

    /// Create a light theme with specific density
    pub fn light_with_density(density: DensityMode) -> Self {
        let typography = TypographySpec::default();
        Self {
            density,
            geometry: GeometrySpec::for_density(density, &typography),
            typography,
            colors: ColorSpec::light(),
            interaction: InteractionSpec::default(),
            is_dark: false,
        }
    }

    /// Check if this is a dark theme
    pub fn is_dark(&self) -> bool {
        self.is_dark
    }

    /// Toggle between dark and light themes, preserving density
    pub fn toggle(&mut self) {
        let density = self.density;
        *self = if self.is_dark {
            Self::light_with_density(density)
        } else {
            Self::dark_with_density(density)
        };
    }

    /// Change density and recompute geometry
    pub fn set_density(&mut self, density: DensityMode) {
        self.density = density;
        self.geometry = GeometrySpec::for_density(density, &self.typography);
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}
