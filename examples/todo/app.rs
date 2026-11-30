use super::screens::TodoScreen;
use halcyon::core::app::{App, AppConfig};
use halcyon::core::appearance::ButtonMaterialPolicy;
use halcyon::core::theme::{DensityMode, Theme};

pub fn run() {
    let mut config = AppConfig::new("TODO").with_size(1080.0, 660.0);
    config.theme = todo_theme(false);
    App::new(config).run(TodoScreen::new());
}

pub fn todo_theme(dark: bool) -> Theme {
    let mut theme = if dark {
        Theme::dark_with_density(DensityMode::Regular)
    } else {
        Theme::light_with_density(DensityMode::Regular)
    };
    theme.button_material_policy = ButtonMaterialPolicy::SdfV3;
    theme.geometry.switch.track_width = 34.0;
    theme.geometry.switch.track_height = 18.0;
    theme.geometry.color_picker.swatch_width = 28.0;
    theme.geometry.color_picker.swatch_height = 18.0;
    let color = halcyon::core::paint::Color::from_hex;
    let palette = if dark {
        [0x527BA6, 0x618CB7, 0x7B9CBC, 0x2B3F53, 0x87ACD0]
    } else {
        [0x4A6F98, 0x3B6089, 0x7295B8, 0xDFE8F3, 0x4A6F98]
    };
    theme.colors.accents.primary = color(palette[0]);
    theme.colors.accents.hover = color(palette[1]);
    theme.colors.accents.muted = color(palette[2]);
    theme.colors.accents.background = color(palette[3]);
    theme.colors.borders.focus = color(palette[4]);
    theme
}
