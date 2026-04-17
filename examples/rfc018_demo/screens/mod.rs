// SPEC-HAL-018 Stage 14: Example screens
//
// Screen implementations for the SPEC018_demo example.

pub mod debug_screen;
pub mod main_screen;
pub mod simple_modal;

pub use debug_screen::DebugScreen;
pub use main_screen::MainScreen;
pub use simple_modal::SimpleModal;
