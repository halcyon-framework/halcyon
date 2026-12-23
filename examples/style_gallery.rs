//! Twenty-seven numbered, independently retained control recipes in one ordinary window.
//! Run: cargo run --locked --example style_gallery

#[path = "style_gallery/controls.rs"]
mod controls;

#[path = "style_gallery/geometry.rs"]
mod geometry;

#[path = "style_gallery/layout.rs"]
mod layout;

#[path = "style_gallery/model.rs"]
mod model;

#[path = "style_gallery/painting.rs"]
mod painting;

#[path = "style_gallery/recipes/mod.rs"]
mod recipes;

#[path = "style_gallery/screen.rs"]
mod screen;

#[cfg(test)]
#[path = "style_gallery/tests.rs"]
mod tests;

use halcyon::prelude::{App, AppConfig};
use screen::GalleryScreen;

fn main() {
    App::new(AppConfig::new("Halcyon Style Gallery").with_size(1360.0, 820.0)).run(GalleryScreen::new());
}
