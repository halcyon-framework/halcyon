use glyphon::fontdb::{Database, Source};
use std::fs;

pub fn load_inter_font(db: &mut Database) -> glyphon::fontdb::ID {
    let data = fs::read("assets/fonts/Inter-Regular.ttf")
        .expect("Inter-Regular.ttf missing in assets/fonts/");
    db.load_font_source(Source::Binary(std::sync::Arc::new(data)));
    db.faces().last().unwrap().id
}
