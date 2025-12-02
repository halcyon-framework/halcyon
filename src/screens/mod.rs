// RFC-HAL-018 Stage 11: Screen implementations
// RFC-HAL-018 Stage 13: Additional screens for navigation demo
//
// This module contains concrete Screen implementations for the app.

pub mod debug_screen;
pub mod main_screen;
pub mod simple_modal;

pub use debug_screen::DebugScreen;
pub use main_screen::MainScreen;
pub use simple_modal::SimpleModal;
