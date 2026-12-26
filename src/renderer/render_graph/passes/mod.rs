//! Main and continuation pass encoders for the render graph (SPEC-HAL-084).
//!
//! [`MainPassExecutor`] clears its bound output and encodes the unbanded main
//! prefix. [`OverlayPassExecutor`] loads the existing output and encodes the
//! band-aware continuation, including modal and popover content, when any
//! commands belong to that scope (SPEC-HAL-359).
//!
//! Both implement [`PassExecutor`](super::pass::PassExecutor) and record
//! commands into the supplied encoder.

pub mod main_pass;
pub mod overlay_pass;
pub(crate) mod pipeline_dispatch;

pub use main_pass::MainPassExecutor;
pub use overlay_pass::OverlayPassExecutor;
