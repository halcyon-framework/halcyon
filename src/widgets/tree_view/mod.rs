//! Retained hierarchical data views with a shared topology and ordered selection.
//!
//! Compose a configured [`TreeView`] through
//! [`crate::core::composition::tree_view`]. The ordinary closed recipe mounts the
//! original facade, ScrollArea, [`TreeViewBody`] and [`TreeViewFooter`], sharing
//! the existing horizontal link/freeze and wiring the body once.
//!
//! The facade configures the shared substrate, owns header/resize orchestration
//! and exposes selection and HAL371 live-leaf activation. Row geometry, body
//! interaction, framework focus/Capture and deferred application actions retain
//! their existing owners. Stable node IDs and physical source indices are
//! distinct API inputs.
//! Persistent node checks are independent of selection and CMS data, using real
//! Checkbox children only in the current hierarchy window.

mod body;
mod footer;
mod node_checks;
mod tree_view;

pub use body::TreeViewBody;
#[cfg(test)]
pub(crate) use body::{
    TreeTopologyIntent, TreeViewDisclosureHitZoneProbeEntry, TreeViewIndentationGeometryProbeEntry, TreeViewRealizedCellProbeEntry,
    TreeViewRealizedRowProbeEntry, TreeViewVisibleProjectionProbeEntry,
};
pub use footer::TreeViewFooter;
pub use tree_view::TreeView;
#[cfg(test)]
pub(crate) use tree_view::{TreeViewColumnProbeEntry, TreeViewStructuralProbeEntry};
