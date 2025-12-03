use crate::core::scene::Color;

/// Color palette for theme
#[derive(Debug, Clone)]
pub struct Colors {
    pub background: Color,
    pub foreground: Color,
    pub primary: Color,
    pub secondary: Color,
    pub border: Color,
    pub hover: Color,
    pub active: Color,
    pub disabled: Color,
    pub danger: Color,
    pub success: Color,
    pub warning: Color,
    pub info: Color,
}

impl Colors {
    /// Dark theme colors
    pub fn dark() -> Self {
        Self {
            background: Color::from_hex(0x1e1e1e),
            foreground: Color::from_hex(0xffffff),
            primary: Color::from_hex(0x5bc0ff),
            secondary: Color::from_hex(0x808080),
            border: Color::from_hex(0x505050),
            hover: Color::from_hex(0x2a2a2a),
            active: Color::from_hex(0x3a3a3a),
            disabled: Color::from_hex(0x606060),
            danger: Color::from_hex(0xff4d4f),
            success: Color::from_hex(0x4caf50),
            warning: Color::from_hex(0xffa726),
            info: Color::from_hex(0x29b6f6),
        }
    }

    /// Light theme colors
    pub fn light() -> Self {
        Self {
            background: Color::from_hex(0xffffff),
            foreground: Color::from_hex(0x000000),
            primary: Color::from_hex(0x1976d2),
            secondary: Color::from_hex(0x757575),
            border: Color::from_hex(0xd0d0d0),
            hover: Color::from_hex(0xf5f5f5),
            active: Color::from_hex(0xe0e0e0),
            disabled: Color::from_hex(0xbdbdbd),
            danger: Color::from_hex(0xd32f2f),
            success: Color::from_hex(0x388e3c),
            warning: Color::from_hex(0xf57c00),
            info: Color::from_hex(0x0288d1),
        }
    }
}

/// Border radius values
#[derive(Debug, Clone, Copy)]
pub struct Radius {
    pub small: f32,
    pub medium: f32,
    pub large: f32,
}

impl Radius {
    pub fn default() -> Self {
        Self {
            small: 3.0,
            medium: 6.0,
            large: 12.0,
        }
    }
}

/// Text size values
#[derive(Debug, Clone, Copy)]
pub struct TextSizes {
    pub small: f32,
    pub normal: f32,
    pub large: f32,
    pub heading: f32,
}

impl TextSizes {
    pub fn default() -> Self {
        Self {
            small: 11.0,
            normal: 13.0,
            large: 16.0,
            heading: 20.0,
        }
    }
}

/// Padding/spacing values
#[derive(Debug, Clone, Copy)]
pub struct Spacing {
    pub tiny: f32,
    pub small: f32,
    pub medium: f32,
    pub large: f32,
}

impl Spacing {
    pub fn default() -> Self {
        Self {
            tiny: 2.0,
            small: 4.0,
            medium: 8.0,
            large: 16.0,
        }
    }
}

/// Button styling
#[derive(Debug, Clone)]
pub struct ButtonStyle {
    pub background: Color,
    pub foreground: Color,
    pub hover_background: Color,
    pub active_background: Color,
    pub disabled_background: Color,
    pub border_radius: f32,
    pub padding_horizontal: f32,
    pub padding_vertical: f32,
}

impl ButtonStyle {
    pub fn primary(colors: &Colors, radius: &Radius, spacing: &Spacing) -> Self {
        Self {
            background: colors.primary,
            foreground: Color::WHITE,
            hover_background: colors.hover,
            active_background: colors.active,
            disabled_background: colors.disabled,
            border_radius: radius.medium,
            padding_horizontal: spacing.medium,
            padding_vertical: spacing.small,
        }
    }
}

/// TextField styling
#[derive(Debug, Clone)]
pub struct TextFieldStyle {
    pub background: Color,
    pub foreground: Color,
    pub border: Color,
    pub focused_border: Color,
    pub border_radius: f32,
    pub padding_horizontal: f32,
    pub padding_vertical: f32,
}

impl TextFieldStyle {
    pub fn default(colors: &Colors, radius: &Radius, spacing: &Spacing) -> Self {
        Self {
            background: colors.background,
            foreground: colors.foreground,
            border: colors.border,
            focused_border: colors.primary,
            border_radius: radius.small,
            padding_horizontal: spacing.medium,
            padding_vertical: spacing.small,
        }
    }
}

/// Complete theme definition
#[derive(Debug, Clone)]
pub struct Theme {
    pub colors: Colors,
    pub radius: Radius,
    pub text: TextSizes,
    pub spacing: Spacing,
    pub button: ButtonStyle,
    pub text_field: TextFieldStyle,
    pub ui_scale: f32, // UI-wide scaling multiplier (1.0 = normal)
    /// RFC-HAL-020 Stage 3: Track whether this is a dark or light theme
    pub is_dark: bool,
}

impl Theme {
    /// Create dark theme
    pub fn dark() -> Self {
        let colors = Colors::dark();
        let radius = Radius::default();
        let text = TextSizes::default();
        let spacing = Spacing::default();

        Self {
            button: ButtonStyle::primary(&colors, &radius, &spacing),
            text_field: TextFieldStyle::default(&colors, &radius, &spacing),
            colors,
            radius,
            text,
            spacing,
            ui_scale: 1.0,
            is_dark: true,
        }
    }

    /// Get effective scale factor (DPI scale * UI scale)
    pub fn effective_scale(&self, dpi_scale: f32) -> f32 {
        dpi_scale * self.ui_scale
    }

    /// Create light theme
    pub fn light() -> Self {
        let colors = Colors::light();
        let radius = Radius::default();
        let text = TextSizes::default();
        let spacing = Spacing::default();

        Self {
            button: ButtonStyle::primary(&colors, &radius, &spacing),
            text_field: TextFieldStyle::default(&colors, &radius, &spacing),
            colors,
            radius,
            text,
            spacing,
            ui_scale: 1.0,
            is_dark: false,
        }
    }

    /// RFC-HAL-020 Stage 3: Toggle between dark and light themes.
    ///
    /// This method replaces the current theme in-place with its opposite variant.
    /// Used by the "Toggle Theme" built-in action.
    pub fn toggle(&mut self) {
        *self = if self.is_dark {
            Self::light()
        } else {
            Self::dark()
        };
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}
