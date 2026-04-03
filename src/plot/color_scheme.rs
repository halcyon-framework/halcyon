use crate::core::paint::Color;

/// Color scheme for Plot rendering.
/// Plot owns its own visual theme, independent of the widget theme.
#[derive(Debug, Clone)]
pub struct PlotColorScheme {
    pub background: Color,
    pub grid: Color,
    pub crosshair: Color,
    pub synced_crosshair: Color,
    pub label_text: Color,
    pub label_background: Color,
    pub info_title: Color,
    pub info_data: Color,
    /// Dim color for OHLCV labels ("O:", "H:", "L:", "C:", "V:").
    pub info_label: Color,
    pub crosshair_label_text: Color,
    pub crosshair_label_background: Color,
    pub selection_fill: Color,
    pub selection_border: Color,
    pub box_selection_border: Color,
    pub tool_color: Color,
    pub ghost_line: Color,
}

impl PlotColorScheme {
    pub fn dark() -> Self {
        Self {
            background: Color::BLACK,
            grid: Color::from_srgb(0.25, 0.25, 0.25, 0.08),
            crosshair: Color::from_srgb(0.8, 0.8, 0.8, 0.7),
            synced_crosshair: Color::from_srgb(0.5, 0.5, 0.5, 0.5),
            label_text: Color::from_srgb(0.8, 0.8, 0.8, 0.9),
            label_background: Color::from_srgb(0.1, 0.1, 0.1, 0.7),
            info_title: Color::from_srgb(0.9, 0.9, 0.9, 0.9),
            info_data: Color::from_srgb(0.85, 0.85, 0.85, 0.85),
            info_label: Color::from_srgb(0.5, 0.5, 0.5, 0.5),
            crosshair_label_text: Color::from_srgb(1.0, 1.0, 1.0, 0.95),
            crosshair_label_background: Color::from_srgb(0.15, 0.15, 0.2, 0.9),
            selection_fill: Color::from_srgb(0.4, 0.8, 1.0, 0.12),
            selection_border: Color::from_srgb(0.4, 0.85, 1.0, 0.5),
            box_selection_border: Color::from_srgb(0.2, 0.5, 1.0, 0.5),
            tool_color: Color::from_srgb(1.0, 1.0, 1.0, 0.9),
            ghost_line: Color::from_srgb(0.5, 0.5, 0.5, 0.3),
        }
    }

    pub fn light() -> Self {
        Self {
            background: Color::from_hex(0xF5F5F5),
            grid: Color::from_srgb(0.0, 0.0, 0.0, 0.06),
            crosshair: Color::from_srgb(0.3, 0.3, 0.3, 0.6),
            synced_crosshair: Color::from_srgb(0.4, 0.4, 0.4, 0.4),
            label_text: Color::from_srgb(0.2, 0.2, 0.2, 1.0),
            label_background: Color::from_srgb(0.95, 0.95, 0.95, 0.9),
            info_title: Color::from_srgb(0.2, 0.2, 0.2, 0.9),
            info_data: Color::from_srgb(0.15, 0.15, 0.15, 0.85),
            info_label: Color::from_srgb(0.4, 0.4, 0.4, 0.5),
            crosshair_label_text: Color::from_srgb(0.1, 0.1, 0.1, 0.95),
            crosshair_label_background: Color::from_srgb(0.92, 0.92, 0.95, 0.9),
            selection_fill: Color::from_srgb(0.1, 0.4, 0.8, 0.10),
            selection_border: Color::from_srgb(0.1, 0.4, 0.8, 0.4),
            box_selection_border: Color::from_srgb(0.2, 0.4, 0.8, 0.5),
            tool_color: Color::from_srgb(0.3, 0.3, 0.3, 0.9),
            ghost_line: Color::from_srgb(0.4, 0.4, 0.4, 0.3),
        }
    }
}

impl Default for PlotColorScheme {
    fn default() -> Self {
        Self::dark()
    }
}
