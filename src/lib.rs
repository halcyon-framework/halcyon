#![cfg_attr(test, allow(deprecated, non_snake_case, unused_imports))]

#[cfg(test)]
extern crate self as halcyon;

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "macos")))]
pub extern crate winit;
#[cfg(any(target_arch = "wasm32", target_os = "macos"))]
pub extern crate winit_halcyon as winit;

pub mod compositor;
pub mod core;
pub mod editing;
pub mod engines;
pub mod model;
pub mod oracles;
pub mod platform;
pub mod plot;
pub mod renderer;
pub mod runtime;
pub mod semantics;
pub mod three_d;
pub mod utils;
pub mod widgets;

#[cfg(test)]
mod tests;

pub mod prelude {
    pub use crate::{
        core::{app::*, event::*, layout::*, math::*, scene::*, scheduler::*, text_engine::*, text_linebreaker::*, theme::*, widget::*, widget_tree::*},
        model::local_commands::*,
        platform::{font_manager_text_engine::*, window::*},
        renderer::wgpu_renderer::*,
        utils::id::*,
    };
    // SPEC-HAL-238: DatePicker
    pub use crate::{model::date_value::*, widgets::date_picker::*};
    // SPEC-HAL-011 v2.0: Tier-1 Widgets
    pub use crate::widgets::{
        auxiliary_text::*, button::*, container::*, divider::*, fixed_spacer::*, flex::*, flex_spacer::*, flow_grid::*, groupbox::*, label::*,
        notification_log::*, panel::*, scroll_area::*, section_header::*, text_block::*, text_edit::*, text_field::*, toolbar::*,
    };
}
