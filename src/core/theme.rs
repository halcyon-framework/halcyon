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
// ColorSpec: RFC-HAL-096 Hierarchical Semantic Color Tokens
// ============================================================================

/// Surface colors — background layers per RFC-HAL-096 Section 2
#[derive(Debug, Clone, Copy)]
pub struct SurfaceColors {
    /// Window frame, title bar, toolbar backgrounds
    pub chrome: Color,
    /// Main canvas background (root)
    pub base0: Color,
    /// Text fields, lists, table cells, editable regions
    pub content: Color,
    /// Sidebars, panels, inspectors
    pub level1: Color,
    /// Hover states, selected rows, elevated surfaces
    pub level2: Color,
    /// Dropdowns, popovers, tooltips, modal overlays
    pub level3: Color,
}

/// Text colors — typography per RFC-HAL-096 Section 3.1
#[derive(Debug, Clone, Copy)]
pub struct TextColors {
    /// Body text, data, labels
    pub primary: Color,
    /// Hints, metadata, descriptions
    pub secondary: Color,
    /// Disabled text, placeholders
    pub muted: Color,
    /// Text on accent backgrounds
    pub inverse: Color,
}

/// Icon colors — per RFC-HAL-096 Section 3.2
#[derive(Debug, Clone, Copy)]
pub struct IconColors {
    /// Default icon color
    pub primary: Color,
    /// De-emphasized icons
    pub secondary: Color,
    /// Disabled icons
    pub muted: Color,
    /// Active/selected state icons
    pub accent: Color,
}

/// Border colors — per RFC-HAL-096 Section 3.3
#[derive(Debug, Clone, Copy)]
pub struct BorderColors {
    /// Panel dividers, inactive separators
    pub subtle: Color,
    /// Input fields, buttons, containers
    pub default: Color,
    /// High-contrast borders, active containers
    pub strong: Color,
    /// Keyboard focus indicator
    pub focus: Color,
}

/// Accent colors — per RFC-HAL-096 Section 3.4
#[derive(Debug, Clone, Copy)]
pub struct AccentColors {
    /// Primary actions, active selections
    pub primary: Color,
    /// Hover state on primary actions
    pub hover: Color,
    /// Subtle selection backgrounds
    pub muted: Color,
    /// Tinted surface for selected regions
    pub background: Color,
}

/// Semantic state colors — per RFC-HAL-096 Section 3.5
#[derive(Debug, Clone, Copy)]
pub struct SemanticColors {
    /// Confirmations, valid states
    pub success: Color,
    /// Thresholds, caution
    pub warning: Color,
    /// Failed states, invalid input
    pub error: Color,
    /// Neutral information
    pub info: Color,
}

/// Scrollbar colors — per RFC-HAL-096 Section 8
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarColors {
    /// Scrollbar background
    pub track: Color,
    /// Draggable thumb
    pub thumb: Color,
    /// Thumb on hover
    pub thumb_hover: Color,
}

/// RFC-HAL-096 compliant hierarchical color specification.
///
/// ## New Hierarchical Access (RFC-096)
///
/// Colors are organized by semantic role using plural-named groups:
/// - **surfaces**: Background layers (chrome, base0, content, level1-3)
/// - **typography**: Text colors (primary, secondary, muted, inverse)
/// - **icons**: Iconography (primary, secondary, muted, accent)
/// - **borders**: Outlines (subtle, default, strong, focus)
/// - **accents**: Interactive highlights (primary, hover, muted, background)
/// - **semantic**: States (success, warning, error, info)
/// - **scrollbars**: Scrollbar theming (track, thumb, thumb_hover)
///
/// ## Legacy Flat Fields (Migration Shims)
///
/// For backward compatibility, flat fields (`text`, `surface`, `border`, etc.)
/// are preserved. These map to the hierarchical structure:
/// - `text` → `typography.primary`
/// - `surface` → `surfaces.content`
/// - `border` → `borders.default`
///
/// Phase 3 will migrate widgets to hierarchical access and remove flat fields.
#[derive(Debug, Clone, Copy)]
pub struct ColorSpec {
    // ========================================================================
    // RFC-HAL-096 Hierarchical Color Groups (New API)
    //
    // Use plural names to avoid collision with legacy flat fields:
    // - surfaces (not surface)
    // - typography (not text)
    // - borders (not border)
    // - icons, accents, scrollbars
    // ========================================================================
    pub surfaces: SurfaceColors,
    pub typography: TextColors,
    pub icons: IconColors,
    pub borders: BorderColors,
    pub accents: AccentColors,
    pub semantic: SemanticColors,
    pub scrollbars: ScrollbarColors,

    // ========================================================================
    // TEMP: RFC-096 Migration Shims — remove in Phase 2B
    //
    // Legacy flat fields for backward compatibility.
    // After Phase 2A, widgets use hierarchical tokens (e.g., `cx.theme.colors.typography.primary`).
    // These shims are now UNUSED and will be deleted in Phase 2B.
    // ========================================================================

    // Text shims
    pub text: Color,
    pub text_muted: Color,
    pub placeholder: Color,

    // Surface shims
    pub background: Color,
    pub surface: Color,
    pub surface_hover: Color,
    pub surface_active: Color,

    // Border shims
    pub border: Color,
    pub border_focused: Color,

    // Accent shims
    pub primary: Color,
    pub focus_ring: Color,
    pub selection: Color,
    pub caret: Color,

    // Disabled state shims
    pub disabled_text: Color,
    pub disabled_background: Color,

    // Button shims (widget-specific — to be removed)
    pub button_background: Color,
    pub button_hover: Color,
    pub button_active: Color,

    // Scrollbar shims
    pub scrollbar_track: Color,
    pub scrollbar_thumb: Color,
    pub scrollbar_thumb_hover: Color,
    pub scrollbar_thumb_active: Color,

    // List shims (widget-specific — to be removed)
    pub list_background: Color,
    pub list_background_alt: Color,
    pub list_selection: Color,
    pub list_focus_outline: Color,
}

impl ColorSpec {
    /// Dark theme color spec — Halcyon Dark (RFC-HAL-096 Section 9)
    pub fn dark() -> Self {
        // Build hierarchical structures with RFC-096 exact values
        let surfaces = SurfaceColors {
            chrome: Color::from_hex(0x0D0E10),  // Title bar, window frame
            base0: Color::from_hex(0x141618),   // Main canvas background
            content: Color::from_hex(0x1A1C1E), // Text fields, lists, table cells
            level1: Color::from_hex(0x1C1E22),  // Sidebars, panels
            level2: Color::from_hex(0x24272C),  // Hover states, selected rows
            level3: Color::from_hex(0x2C3038),  // Dropdowns, popovers, tooltips
        };
        let typography = TextColors {
            primary: Color::from_hex(0xE8EAED),   // Body text, data, labels
            secondary: Color::from_hex(0x9DA3AE), // Hints, metadata, descriptions
            muted: Color::from_hex(0x5C6370),     // Disabled text, placeholders
            inverse: Color::from_hex(0x141618),   // Text on accent backgrounds
        };
        let icons = IconColors {
            primary: Color::from_hex(0xE8EAED),
            secondary: Color::from_hex(0x9DA3AE),
            muted: Color::from_hex(0x5C6370),
            accent: Color::from_hex(0x5A9BF0),
        };
        let borders = BorderColors {
            subtle: Color::from_hex(0x2A2D33),
            default: Color::from_hex(0x3A3F47),
            strong: Color::from_hex(0x4A5058),
            focus: Color::from_hex(0x5A9BF0),
        };
        let accents = AccentColors {
            primary: Color::from_hex(0x4A90D9),
            hover: Color::from_hex(0x5A9FE8),
            muted: Color::from_hex(0x2D4A6B),
            background: Color::from_hex(0x1E2A3A),
        };
        let semantic = SemanticColors {
            success: Color::from_hex(0x5A9E6F),
            warning: Color::from_hex(0xC9A035),
            error: Color::from_hex(0xD45A5A),
            info: Color::from_hex(0x5A8EC9),
        };
        let scrollbars = ScrollbarColors {
            track: Color::from_hex(0x141618),
            thumb: Color::from_hex(0x3A3F47),
            thumb_hover: Color::from_hex(0x4A5058),
        };

        Self {
            // RFC-HAL-096 Hierarchical Groups
            surfaces,
            typography,
            icons,
            borders,
            accents,
            semantic,
            scrollbars,

            // TEMP: RFC-096 Migration Shims — remove in Phase 3
            // Legacy flat fields derived from hierarchical structure

            // Text shims
            text: typography.primary,
            text_muted: typography.muted,
            placeholder: typography.muted,

            // Surface shims
            background: surfaces.base0,
            surface: surfaces.content,
            surface_hover: surfaces.level2,
            surface_active: surfaces.level3,

            // Border shims
            border: borders.default,
            border_focused: borders.focus,

            // Accent shims
            primary: accents.primary,
            focus_ring: borders.focus,
            selection: accents.muted,
            caret: accents.primary,

            // Disabled state shims
            disabled_text: typography.muted,
            disabled_background: surfaces.level1,

            // Button shims (maps to accent semantic roles)
            button_background: accents.primary,
            button_hover: accents.hover,
            button_active: accents.hover,

            // Scrollbar shims
            scrollbar_track: scrollbars.track,
            scrollbar_thumb: scrollbars.thumb,
            scrollbar_thumb_hover: scrollbars.thumb_hover,
            scrollbar_thumb_active: scrollbars.thumb_hover, // RFC-096 has no thumb_active

            // List shims (maps to surface/accent semantic roles)
            list_background: surfaces.content,
            list_background_alt: surfaces.level1,
            list_selection: accents.muted,
            list_focus_outline: borders.focus,
        }
    }

    /// Light theme color spec — Halcyon Light (RFC-HAL-096 Section 10)
    pub fn light() -> Self {
        // Build hierarchical structures with RFC-096 exact values
        let surfaces = SurfaceColors {
            chrome: Color::from_hex(0xE8EAED),  // Title bar, window frame
            base0: Color::from_hex(0xFFFFFF),   // Main canvas background
            content: Color::from_hex(0xF5F6F7), // Text fields, lists, table cells
            level1: Color::from_hex(0xF5F6F7),  // Sidebars, panels
            level2: Color::from_hex(0xEBEDEF),  // Hover states, selected rows
            level3: Color::from_hex(0xE0E2E5),  // Dropdowns, popovers, tooltips
        };
        let typography = TextColors {
            primary: Color::from_hex(0x1C1E22),   // Body text, data, labels
            secondary: Color::from_hex(0x5C6370), // Hints, metadata, descriptions
            muted: Color::from_hex(0x9DA3AE),     // Disabled text, placeholders
            inverse: Color::from_hex(0xFFFFFF),   // Text on accent backgrounds
        };
        let icons = IconColors {
            primary: Color::from_hex(0x1C1E22),
            secondary: Color::from_hex(0x5C6370),
            muted: Color::from_hex(0x9DA3AE),
            accent: Color::from_hex(0x4A90D9),
        };
        let borders = BorderColors {
            subtle: Color::from_hex(0xE0E2E5),
            default: Color::from_hex(0xC8CCD2),
            strong: Color::from_hex(0xA8AEB8),
            focus: Color::from_hex(0x4A90D9),
        };
        let accents = AccentColors {
            primary: Color::from_hex(0x3A7BC8),
            hover: Color::from_hex(0x2A6AB8),
            muted: Color::from_hex(0xD8E6F5),
            background: Color::from_hex(0xEBF2FA),
        };
        let semantic = SemanticColors {
            success: Color::from_hex(0x4A8E5F),
            warning: Color::from_hex(0xB89025),
            error: Color::from_hex(0xC44A4A),
            info: Color::from_hex(0x4A7EB9),
        };
        let scrollbars = ScrollbarColors {
            track: Color::from_hex(0xF5F6F7),
            thumb: Color::from_hex(0xC8CCD2),
            thumb_hover: Color::from_hex(0xA8AEB8),
        };

        Self {
            // RFC-HAL-096 Hierarchical Groups
            surfaces,
            typography,
            icons,
            borders,
            accents,
            semantic,
            scrollbars,

            // TEMP: RFC-096 Migration Shims — remove in Phase 3
            // Legacy flat fields derived from hierarchical structure

            // Text shims
            text: typography.primary,
            text_muted: typography.muted,
            placeholder: typography.muted,

            // Surface shims
            background: surfaces.base0,
            surface: surfaces.content,
            surface_hover: surfaces.level2,
            surface_active: surfaces.level3,

            // Border shims
            border: borders.default,
            border_focused: borders.focus,

            // Accent shims
            primary: accents.primary,
            focus_ring: borders.focus,
            selection: accents.muted,
            caret: accents.primary,

            // Disabled state shims
            disabled_text: typography.muted,
            disabled_background: surfaces.level1,

            // Button shims (maps to accent semantic roles)
            button_background: accents.primary,
            button_hover: accents.hover,
            button_active: accents.hover,

            // Scrollbar shims
            scrollbar_track: scrollbars.track,
            scrollbar_thumb: scrollbars.thumb,
            scrollbar_thumb_hover: scrollbars.thumb_hover,
            scrollbar_thumb_active: scrollbars.thumb_hover, // RFC-096 has no thumb_active

            // List shims (maps to surface/accent semantic roles)
            list_background: surfaces.content,
            list_background_alt: surfaces.level1,
            list_selection: accents.muted,
            list_focus_outline: borders.focus,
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
