//! Immutable Markdown preparation and a retained native read-only document leaf.
//!
//! HAL390 separates exact supplied source, decoded logical reading and parsed code
//! literals. [`MarkdownDocument`] prepares these values synchronously with explicit
//! limits and cooperative cancellation; callers own preparation and legal UI publication.
//! No parsing, external-resource loading or content execution occurs in view callbacks.
//!
//! [`MarkdownView`] uses the existing bound-font Paragraph path and one logical
//! read-only selection. Supply explicit [`MarkdownStyle`] family names and place the
//! view in a finite-width, two-axis ScrollArea; that existing owner handles scrolling.
//! Selection defaults to Disabled. Same-document [`MarkdownReadHandoff`] staging is
//! inert until the existing concrete-mount-qualified pre-Layout publication cut.
mod document;
mod view;

pub use document::{MarkdownDocument, MarkdownLimitKind, MarkdownLimits, MarkdownPrepareError};
pub use view::{
    MarkdownLayoutError, MarkdownReadHandoff, MarkdownReadHandoffError, MarkdownReadHandoffStatus, MarkdownSelectionRetention, MarkdownStyle,
    MarkdownStyleError, MarkdownView,
};

#[cfg(test)]
mod tests;
