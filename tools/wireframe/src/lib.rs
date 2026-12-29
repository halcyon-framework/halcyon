//! Typed Wireframe designs, commands and retained installation.
//!
//! Use [`Document`] to validate and edit authored data on its own. Use
//! [`LiveDocument`] at a Halcyon structural boundary to apply the same commands
//! to an existing WidgetTree. The tool's transport and screen are separate.

pub mod catalog;
pub mod document;
mod live;

pub use catalog::{CatalogEntry, WidgetKind, WidgetPatch, WidgetSpec, catalog};
pub use document::{
    Change, Command, DESIGN_VERSION, Design, DesignError, Document, History, Key, LIMITS, Location, Node, Outcome, Placement, PlacementPatch, Slot,
};
pub use live::{LiveDocument, LiveError};
