//! The same Control Room through Halcyon's ordinary browser App.

#[allow(dead_code)]
#[path = "control_room/main.rs"]
mod control_room;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn browser_start() {
    std::panic::set_hook(Box::new(|info| control_room::report_browser_error(&info.to_string())));
    control_room::run_web();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("Build web_control_room for wasm32-unknown-unknown; see examples/control_room/README.md.");
}
