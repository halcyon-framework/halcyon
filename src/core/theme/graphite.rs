//! Shared desktop measurements and palette roles (SPEC-HAL-012).
//! These are encoded sRGB. Only the color constructor converts to linear light.

use super::{
    AccentColors, BorderColors, Color, ControlColors, DensityMode, GeometrySpec, IconColors, ListColors, ListGeometrySpec, PaddingSpec, ScrollbarColors,
    SpacingSpec, SurfaceColors, TextColors, TypographySpec,
};

pub(super) const BACKING: u32 = 0x111213;
pub(super) const CHROME: u32 = 0x1c1d1f;
pub(super) const PANE_HEADER: u32 = 0x1f2022;
pub(super) const BODY: u32 = 0x26282a;
pub(super) const BAND: u32 = 0x303234;
pub(super) const WELL: u32 = 0x17181a;
pub(super) const FIELD: u32 = 0x1b1c1e;
pub(super) const DROPDOWN: u32 = 0x34363a;
pub(super) const FACE: u32 = 0x3b3d40;
pub(super) const TOOLBAR: u32 = 0x222325;

pub(super) const SEAM: u32 = 0x3a3c3f;
pub(super) const PANEL_EDGE: u32 = 0x4b4e51;
pub(super) const FIELD_EDGE: u32 = 0x505357;
pub(super) const BUTTON_EDGE: u32 = 0x56595d;
pub(super) const ROW_LINE: u32 = 0x2c2e30;
pub(super) const BEVEL: u32 = 0x3d3f42;
pub(super) const QUIET_LIP: u32 = 0x1d1e20;
pub(super) const SEPARATOR: u32 = 0x45484b;

pub(super) const HOVER: u32 = 0x474a4d;
pub(super) const PRESSED: u32 = 0x2a2c2e;
pub(super) const DISABLED: u32 = 0x2d2f31;
pub(super) const HOVER_BEVEL: u32 = 0x6c7074;
pub(super) const RAISED_EDGE: u32 = BUTTON_EDGE;
pub(super) const INDICATOR: u32 = 0x7a7e82;
pub(super) const SELECTOR_HOVER: u32 = 0xc0c4c8;
pub(super) const CHECKED: u32 = 0xbcc1c5;
pub(super) const ACTIVE_FIELD: u32 = 0x161718;
pub(super) const PRESSED_FIELD: u32 = 0x141516;
pub(super) const DISABLED_FIELD: u32 = 0x242527;
pub(super) const DISABLED_FIELD_EDGE: u32 = 0x36383a;
pub(super) const WELL_LIP: u32 = SEPARATOR;
pub(super) const THUMB: u32 = 0xd5d8da;
pub(super) const THUMB_HOVER: u32 = 0xf0f2f3;
pub(super) const TRACK: u32 = 0x151617;
pub(super) const ACCENT: u32 = 0x9a9fa3;
pub(super) const FOCUS: u32 = 0x86c1dc;
pub(super) const PRIMARY: u32 = 0xe3e5e7;
pub(super) const SECONDARY: u32 = 0xa6aaae;
pub(super) const MUTED: u32 = 0x7b7f83;
pub(super) const DISABLED_INK: u32 = 0x5c5f62;
pub(super) const SECTION_INK: u32 = 0xc3c6c9;
pub(super) const ON_ACCENT: u32 = 0xffffff;
pub(super) const SELECTED: u32 = 0x3c4247;
pub(super) const TEXT_SELECTION: u32 = 0x3f6a80;
pub(super) const SEGMENT_ACTIVE: u32 = 0x5b6268;
pub(super) const TOGGLED: u32 = 0x4a5056;
pub(super) const TOGGLED_EDGE: u32 = 0x8a9096;
pub(super) const MENU: u32 = 0x2e3033;
pub(super) const MENU_EDGE: u32 = 0x62666a;
pub(super) const CRITICAL: u32 = 0xc8372f;
pub(super) const WARNING: u32 = 0xe0a526;
pub(super) const HEALTHY: u32 = 0x62b077;
pub(super) const ADVISORY: u32 = 0x7fb0c8;
pub(super) const ERROR_EDGE: u32 = 0xe0524a;
pub(super) const ERROR_FIELD: u32 = 0x2a1c1c;
pub(super) const WARNING_EDGE: u32 = 0xc9962a;
pub(super) const BUTTON_PADDING_X: f32 = 12.0;
pub(super) const FIELD_PADDING_X: f32 = 7.0;
pub(super) const STEPPER_WIDTH: f32 = 16.0;
pub(super) const TRACK_THICKNESS: f32 = 4.0;

// The palettes change ink, never the geometry or paint primitives of a role.
pub(super) fn light(role: u32) -> Color {
    Color::from_hex(match role {
        BACKING | CHROME => 0xc9c9c9,
        PANE_HEADER => 0xd0d0d0,
        BODY => 0xe1e1e1,
        BAND => 0xd2d2d2,
        WELL => 0xf4f4f4,
        FIELD | ACTIVE_FIELD => 0xfcfcfc,
        DROPDOWN => 0xefefef,
        FACE => 0xededed,
        TOOLBAR => 0xe1e1e1,
        SEAM => 0xb2b2b2,
        PANEL_EDGE => 0xa2a2a2,
        FIELD_EDGE => 0x999999,
        BUTTON_EDGE => 0x929292,
        ROW_LINE => 0xd7d7d7,
        BEVEL => 0xe9e9e9,
        QUIET_LIP => 0xb2b2b2,
        SEPARATOR => 0xb2b2b2,
        HOVER => 0xf7f7f7,
        PRESSED => 0xd8d8d8,
        DISABLED | DISABLED_FIELD => 0xeaeaea,
        HOVER_BEVEL => 0x777777,
        INDICATOR => 0x777777,
        SELECTOR_HOVER => 0x424242,
        CHECKED => 0x3d4245,
        PRESSED_FIELD => 0xf4f4f4,
        DISABLED_FIELD_EDGE => 0xb2b2b2,
        THUMB => 0x303538,
        THUMB_HOVER => 0x484e52,
        TRACK => 0xc5c5c5,
        ACCENT => 0x383b3d,
        FOCUS => 0x126b8f,
        PRIMARY => 0x1d1d1d,
        SECONDARY => 0x424242,
        MUTED => 0x555555,
        DISABLED_INK => 0x969696,
        SECTION_INK => 0x424242,
        SELECTED => 0xc5cdd1,
        TEXT_SELECTION => 0xc5dfe9,
        SEGMENT_ACTIVE => 0x484e52,
        TOGGLED => 0xc5cdd1,
        TOGGLED_EDGE => 0x777777,
        MENU => 0xf5f5f5,
        MENU_EDGE => 0x929292,
        CRITICAL | ERROR_EDGE => 0xbf3029,
        WARNING => 0xe8b43e,
        HEALTHY => 0x28733d,
        ADVISORY => 0x276b88,
        ERROR_FIELD => 0xf4d9d5,
        WARNING_EDGE => 0x7a5100,
        0x212224 => 0xf1f1f1,
        0x2b2d2f => 0xd2d2d2,
        0xf08078 => 0xa9231d,
        0xeab648 => 0x7a5100,
        _ => role,
    })
}

struct DesktopDensity {
    control: f32,
    row:     f32,
    font:    f32,
    line:    f32,
    gap:     f32,
    padding: f32,
}

fn density_metrics(density: DensityMode) -> Option<DesktopDensity> {
    let (control, row, font, line, gap, padding) = match density {
        DensityMode::Compact => (22.0, 20.0, 12.0, 16.0, 4.0, 8.0),
        DensityMode::Regular => (26.0, 24.0, 13.0, 18.0, 6.0, 12.0),
        DensityMode::Comfortable => (30.0, 28.0, 14.0, 20.0, 8.0, 16.0),
        DensityMode::Intermediate30 => return None,
    };
    Some(DesktopDensity {
        control,
        row,
        font,
        line,
        gap,
        padding,
    })
}

pub(super) fn desktop_control_height(density: DensityMode) -> Option<f32> {
    density_metrics(density).map(|metrics| metrics.control)
}

pub(super) fn control_height_matches(density: DensityMode, height: f32, padding: f32) -> bool {
    density_metrics(density).is_some_and(|metrics| height == metrics.control && padding == (metrics.control - metrics.line) * 0.5)
}

pub(super) fn desktop_typography(density: DensityMode) -> TypographySpec {
    let mut typography = TypographySpec::default();
    if let Some(metrics) = density_metrics(density) {
        typography.font_size = metrics.font;
        typography.input_font_size = metrics.font;
        typography.line_height = metrics.line;
        typography.caret_thickness = 1.0;
    }
    typography.placeholder_opacity = 1.0;
    typography.selection_alpha = 1.0;
    typography
}

pub(super) fn geometry(density: DensityMode, typography: &TypographySpec) -> GeometrySpec {
    let mut geometry = GeometrySpec::for_density(density, typography);
    let Some(metrics) = density_metrics(density) else { return geometry };
    let padding_y = (metrics.control - metrics.line) * 0.5;
    let height = (typography.line_height + padding_y * 2.0).ceil();
    geometry.button.height = height;
    geometry.button.padding_x = BUTTON_PADDING_X;
    geometry.button.padding_y = padding_y;
    geometry.button.radius = 2.0;
    geometry.text_field.height = height;
    geometry.text_field.min_hit_size = height;
    geometry.text_field.padding_x = FIELD_PADDING_X;
    geometry.text_field.padding_y = padding_y;
    geometry.text_field.radius = 2.0;
    geometry.combo_box.radius = 2.0;
    geometry.checkbox.size = 14.0;
    geometry.checkbox.radius = 1.0;
    geometry.checkbox.checkmark_inset = 3.0;
    geometry.checkbox.checkmark_thickness = 2.0;
    geometry.checkbox.label_gap = metrics.gap;
    geometry.switch.track_width = 30.0;
    geometry.switch.track_height = 16.0;
    geometry.switch.thumb_diameter = 10.0;
    geometry.switch.thumb_inset = 2.0;
    geometry.switch.label_gap = metrics.gap;
    // Keep the admitted slider hit diameter and endpoint travel. Track paint
    // consumes its own four-pixel thickness and the owner retains the centers.
    geometry.slider.track_thickness = TRACK_THICKNESS;
    geometry.progress_bar.track_thickness = 6.0;
    geometry.progress_bar.radius = 2.0;
    geometry.busy_indicator.track_thickness = 6.0;
    geometry.busy_indicator.radius = 2.0;
    geometry.spin_box.height = height;
    geometry.spin_box.button_width = STEPPER_WIDTH;
    geometry.spin_box.radius = 2.0;
    geometry.spin_box.label_gap = metrics.gap;
    geometry.color_picker.swatch_height = height;
    geometry.color_picker.radius = 2.0;
    geometry.color_picker.swatch_radius = 2.0;
    geometry.segmented_control.height = height;
    geometry.segmented_control.radius = 2.0;
    geometry.segmented_control.padding_x = 10.0;
    geometry.time_picker.field_height = height;
    geometry.time_picker.column_height = height;
    geometry.time_picker.field_padding_x = 7.0;
    geometry.time_picker.radius = 2.0;
    geometry.tag_input.chip_height = 18.0;
    geometry.tag_input.chip_padding_x = 6.0;
    geometry.tag_input.chip_radius = 1.0;
    geometry.tag_input.radius = 2.0;
    geometry.root_inset = metrics.padding;
    geometry
}

pub(super) fn spacing(density: DensityMode) -> SpacingSpec {
    let mut spacing = SpacingSpec::for_density(density);
    if let Some(metrics) = density_metrics(density) {
        spacing.s = metrics.gap;
    }
    spacing
}

pub(super) fn padding(density: DensityMode) -> PaddingSpec {
    let mut padding = PaddingSpec::default();
    if let Some(metrics) = density_metrics(density) {
        padding.m = metrics.padding;
    }
    padding
}

pub(super) fn list_geometry(density: DensityMode) -> ListGeometrySpec {
    let mut list = ListGeometrySpec::for_density(density);
    if let Some(metrics) = density_metrics(density) {
        list.row_height_min = metrics.row;
        list.row_height = metrics.row;
        list.padding_x = 8.0;
    }
    list
}

pub(super) fn surfaces() -> SurfaceColors {
    SurfaceColors {
        chrome:  Color::from_hex(CHROME),
        base0:   Color::from_hex(BACKING),
        content: Color::from_hex(WELL),
        level1:  Color::from_hex(BODY),
        level2:  Color::from_hex(BAND),
        level3:  Color::from_hex(PANE_HEADER),
        card:    Color::from_hex(BODY),
    }
}

pub(super) fn typography() -> TextColors {
    TextColors {
        primary:   Color::from_hex(PRIMARY),
        secondary: Color::from_hex(SECONDARY),
        muted:     Color::from_hex(MUTED),
        inverse:   Color::from_hex(ON_ACCENT),
    }
}

pub(super) fn icons() -> IconColors {
    IconColors {
        primary:   Color::from_hex(SECONDARY),
        secondary: Color::from_hex(SECONDARY),
        muted:     Color::from_hex(MUTED),
        accent:    Color::from_hex(ACCENT),
        folder:    Color::from_hex(SECONDARY),
        file:      Color::from_hex(SECONDARY),
    }
}

pub(super) fn borders() -> BorderColors {
    BorderColors {
        subtle:    Color::from_hex(ROW_LINE),
        default:   Color::from_hex(SEAM),
        strong:    Color::from_hex(PANEL_EDGE),
        focus:     Color::from_hex(FOCUS),
        highlight: Color::from_hex(BEVEL),
        shadow:    Color::from_hex(QUIET_LIP),
    }
}

pub(super) fn accents() -> AccentColors {
    AccentColors {
        primary:    Color::from_hex(ACCENT),
        hover:      Color::from_hex(0xb9bec2),
        muted:      Color::from_hex(TEXT_SELECTION),
        background: Color::from_hex(SELECTED),
    }
}

pub(super) fn controls() -> ControlColors {
    ControlColors {
        background:         Color::from_hex(FACE),
        background_hover:   Color::from_hex(HOVER),
        background_pressed: Color::from_hex(PRESSED),
        border:             Color::from_hex(BUTTON_EDGE),
        border_hover:       Color::from_hex(HOVER_BEVEL),
        text:               Color::from_hex(PRIMARY),
    }
}

pub(super) fn scrollbars() -> ScrollbarColors {
    ScrollbarColors {
        track:       Color::from_hex(WELL),
        thumb:       Color::from_hex(PANEL_EDGE),
        thumb_hover: Color::from_hex(HOVER_BEVEL),
    }
}

pub(super) fn list() -> ListColors {
    ListColors {
        header_background:     Color::from_hex(BAND),
        subheader_background:  Color::from_hex(0x2b2d2f),
        band_hover_overlay:    Color::from_hex(HOVER),
        band_focused_overlay:  Color::from_hex(FOCUS).with_alpha(0.20),
        row_focused_overlay:   Color::from_hex(FOCUS).with_alpha(0.12),
        row_background:        Color::from_hex(0x212224),
        row_background_alt:    Color::from_hex(0x242527),
        row_hover:             Color::from_hex(FACE),
        row_selected:          Color::from_hex(SELECTED),
        row_selected_inactive: Color::from_hex(SELECTED),
        text:                  Color::from_hex(PRIMARY),
        text_selected:         Color::from_hex(ON_ACCENT),
        selection_indicator:   Color::from_hex(THUMB),
        pinned_tint:           Color::from_hex(BEVEL).with_alpha(0.16),
    }
}
