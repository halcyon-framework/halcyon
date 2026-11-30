//! TODO reference application. Import this module to mount the same TodoScreen
//! under an existing App; the native entry creates the standalone App.
mod app;
mod model;
mod screens;
mod views;

pub use app::{run, todo_theme};
pub use screens::TodoScreen;

fn main() {
    run();
}
