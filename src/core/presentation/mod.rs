//! Bounded presentation values and Update-owned coordination (SPEC-HAL-363/364).
//!
//! Configure the existing tree with [`PresentationConfiguration`], then enqueue finite
//! [`PresentationRequest`] values through
//! [`WidgetTree::request_presentation`](crate::core::widget_tree::WidgetTree::request_presentation).
//! [`PresentationReceipt`] reports a bounded retained outcome; constructing a value or
//! receiving a ticket does not prove source admission, rendering or display completion.
//!
//! The current implementation checks a restricted source/operation profile and returns
//! [`PresentationFailure`] or [`PendingPresentationCapability`] for unsupported work.
//! SPEC-HAL-363/364 remain a proposed paired contract; these source-level descriptions
//! neither adopt that proposal nor admit an additional execution profile.

mod coordination;
mod occurrence;
mod recipes;
mod request;

pub(crate) use coordination::*;
pub(crate) use occurrence::*;
pub use occurrence::{PendingPresentationCapability, PresentationFailure};
pub(crate) use recipes::*;
pub use request::*;

#[cfg(test)]
pub(crate) mod tests;
