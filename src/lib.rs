#![cfg_attr(test, allow(deprecated, non_snake_case, unused_imports))]

//! Retained-mode, GPU-accelerated UI library for Rust applications.
//!
//! [`prelude`] gathers selected common application and widget APIs.
//!
//! Start with the counter example on [`View`](crate::core::composition::View).
//! Use [`View::form`](crate::core::composition::View::form) for an editable draft
//! owned by the model. For explicit mounts, see [`core::composition`].
//!
//! Browse [`core::app`] for application and Screen integration, [`widgets`]
//! for retained controls and construction APIs, and [`renderer`] for GPU
//! resources and compiled rendering. Specialized APIs remain in their owning modules.

#[cfg(test)]
extern crate self as halcyon;

/// Framework-selected windowing dependency, exposed as `halcyon::winit`.
///
/// Import windowing types through this name to match the current target's dependency.
#[cfg(all(not(target_arch = "wasm32"), not(target_os = "macos")))]
pub extern crate winit;

/// Framework-selected windowing dependency, exposed as `halcyon::winit`.
///
/// Import windowing types through this name to match the current target's dependency.
#[cfg(any(target_arch = "wasm32", target_os = "macos"))]
pub extern crate winit_halcyon as winit;

/// Surface identities, surface stacks, and compositor contracts.
pub mod compositor;

/// Application contexts, widget ownership, input, layout, scenes, and themes.
pub mod core;

/// Consumer bridge from editor commits to tabular edit intents.
pub mod editing;

/// Reusable cell, column, hierarchy, temporal, and virtualization engines.
pub mod engines;

/// Application-facing model values, controllers, and local-command intake.
pub mod model;

/// Reference data adapters for application glue, examples, and tests.
pub mod oracles;

/// Target-selected window, font, clipboard, and native integration APIs.
pub mod platform;

/// Coordinate and series plotting surface APIs.
pub mod plot;

/// GPU resources, compiled rendering plans, and rendering APIs.
pub mod renderer;

/// Action definitions, handlers, and input-binding registration.
pub mod runtime;

/// Policy-free structural hierarchy and taxonomy APIs.
pub mod semantics;

/// 3D content, contexts, and viewport integration APIs.
pub mod three_d;

/// Coordinate, identity, and macro utilities.
pub mod utils;

/// Concrete retained widgets and their construction APIs.
pub mod widgets;

#[cfg(test)]
mod tests;

/// Selected common imports for application, Screen, and widget construction.
///
/// Includes application contexts, widget traits, layout, geometry, model APIs,
/// and selected ordinary controls. Import specialized APIs from their owning modules.
///
/// Use the exported [`View`](crate::core::composition::View) for declarative
/// screens. Import [`Memoized`](crate::core::composition::Memoized) from
/// `halcyon::core::composition` to share a calculation across outputs using a key you supply.
pub mod prelude {
    pub use crate::{
        core::{
            app::*, composition::View, event::*, layout::*, math::*, scene::*, scheduler::*, text_engine::*, text_linebreaker::*, theme::*, widget::*,
            widget_tree::*,
        },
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
