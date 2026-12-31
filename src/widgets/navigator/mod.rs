//! Retained item browsing with an explicit data source, painter and interaction policy (HAL310).
//!
//! [`Navigator`] owns the container state; its [`body::NavigatorBody`] shares that
//! state/source and is composed under the existing ScrollArea. [`NavigatorDataSource`]
//! provides row identity/order and optional hierarchical mapping; [`ItemPainter`] owns
//! item visuals. Geometry and policies are explicit values, not reactive bindings.

pub mod body;
pub mod data_source;
pub mod item_painter;
mod navigation;
pub mod navigator;
mod source;

#[cfg(test)]
mod tests;

pub use data_source::{NavigatorDataSource, NavigatorDataSourceHandle};
pub use item_painter::ItemPainter;
pub use navigation::{NavigatorLocationProjection, NavigatorNavigation, NavigatorNavigationSink, navigator_navigation_sink};
pub use navigator::{GridAlignment, Navigator, NavigatorConfig, NavigatorEvent, NavigatorPolicy, NavigatorViewMode};
