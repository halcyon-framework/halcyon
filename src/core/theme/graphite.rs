//! Stock Dark material inputs (SPEC-HAL-012 INV-012-GRAPHITE-PALETTE).
//! These are encoded sRGB. Only the color constructor converts to linear light.

use super::{AccentColors, BorderColors, Color, ControlColors, IconColors, ListColors, ScrollbarColors, SurfaceColors, TextColors};

pub(super) const BACKING: u32 = 0x1a1b1d;
pub(super) const SEAM: u32 = 0x1e1f21;
pub(super) const WELL: u32 = 0x1d1e20;
pub(super) const WELL_EDGE: u32 = 0x151618;
pub(super) const WELL_LIP: u32 = 0x333436;
pub(super) const INDICATOR: u32 = 0x424347;
pub(super) const BODY: u32 = 0x27282a;
pub(super) const FACE: u32 = 0x2f3032;
pub(super) const HOVER: u32 = 0x424346;
pub(super) const PRESSED: u32 = 0x2b2c2e;
pub(super) const DISABLED: u32 = 0x262729;
pub(super) const BEVEL: u32 = 0x444548;
pub(super) const PANEL_EDGE: u32 = 0x424345;
pub(super) const HOVER_BEVEL: u32 = 0x5a5b5f;
pub(super) const RAISED_EDGE: u32 = 0x18191b;
pub(super) const QUIET_LIP: u32 = 0x2c2d2f;
pub(super) const THUMB: u32 = 0x9a9b9f;
pub(super) const THUMB_HOVER: u32 = 0xb4b5b9;
pub(super) const TRACK: u32 = 0x1c1d1f;
pub(super) const ACCENT: u32 = 0x39668d;
pub(super) const FOCUS: u32 = 0x4e7db4;
pub(super) const PRIMARY: u32 = 0xe0e1e4;
pub(super) const SECONDARY: u32 = 0x96989c;
pub(super) const MUTED: u32 = 0x797a7c;
pub(super) const ON_ACCENT: u32 = 0xf4f4f4;
pub(super) const SELECTED: u32 = 0x243442;
pub(super) const INACTIVE: u32 = 0x25313b;

pub(super) fn surfaces() -> SurfaceColors {
    SurfaceColors {
        chrome:  Color::from_hex(FACE),
        base0:   Color::from_hex(BACKING),
        content: Color::from_hex(WELL),
        level1:  Color::from_hex(BODY),
        level2:  Color::from_hex(HOVER),
        level3:  Color::from_hex(FACE),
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
        subtle:    Color::from_hex(SEAM),
        default:   Color::from_hex(BACKING),
        strong:    Color::from_hex(PANEL_EDGE),
        focus:     Color::from_hex(FOCUS),
        highlight: Color::from_hex(BEVEL),
        shadow:    Color::from_hex(BACKING),
    }
}

pub(super) fn accents() -> AccentColors {
    AccentColors {
        primary:    Color::from_hex(ACCENT),
        hover:      Color::from_hex(FOCUS),
        muted:      Color::from_hex(ACCENT),
        background: Color::from_hex(SELECTED),
    }
}

pub(super) fn controls() -> ControlColors {
    ControlColors {
        background:         Color::from_hex(FACE),
        background_hover:   Color::from_hex(HOVER),
        background_pressed: Color::from_hex(PRESSED),
        border:             Color::from_hex(BACKING),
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
        header_background:     Color::from_hex(FACE),
        subheader_background:  Color::from_hex(BODY),
        band_hover_overlay:    Color::from_hex(HOVER),
        band_focused_overlay:  Color::from_hex(FOCUS).with_alpha(0.20),
        row_focused_overlay:   Color::from_hex(FOCUS).with_alpha(0.12),
        row_background:        Color::from_hex(WELL),
        row_background_alt:    Color::from_hex(SEAM),
        row_hover:             Color::from_hex(FACE),
        row_selected:          Color::from_hex(SELECTED),
        row_selected_inactive: Color::from_hex(INACTIVE),
        text:                  Color::from_hex(PRIMARY),
        text_selected:         Color::from_hex(ON_ACCENT),
        selection_indicator:   Color::from_hex(ACCENT),
        pinned_tint:           Color::from_hex(BEVEL).with_alpha(0.16),
    }
}
