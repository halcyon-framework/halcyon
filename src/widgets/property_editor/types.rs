//! PropertyEditor topology metadata and its data-source extension.
//!
//! [`PropertyNode`] carries identity, label, parent linkage and kind;
//! values, editing and permissions remain with [`CellSource`].
//! [`PropertyDataSource::nodes`] supplies the full caller-owned topology.
//! A node's kind does not automatically override `CellSource::row_archetype`.

use crate::engines::cell_source::CellSource;

// Topology metadata, separate from the source's cell archetype.

/// PropertyEditor row kind used for its topology-aware focus and presentation.
///
/// This metadata does not synthesize `CellSource::row_archetype`: the source must
/// provide any required band archetype itself, since the trait default is Data.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PropertyNodeKind {
    /// A property row whose registered value columns can display cells.
    Data,
    /// A grouping band displayed with the section surface and whole-row focus.
    Section,
    /// A nested grouping band displayed with the subsection surface.
    ///
    /// Its parent must be a `Section`; callers must provide that relationship.
    SubSection,
}

/// Owned topology metadata for one property row, separate from its cell values.
///
/// Supply unique IDs in preorder, with each parent preceding its descendants and
/// a Section parent for every SubSection. Existing debug checks enforce parts of
/// this contract; constructing this value performs no validation.
pub struct PropertyNode {
    /// Stable row identity copied into HTS topology and used for source cell access.
    pub node_id:   u64,
    /// Display label for the row's tree or band caption.
    pub label:     String,
    /// Parent row identity, or `None` for a root; the parent must precede the child.
    pub parent_id: Option<u64>,
    /// PropertyEditor row kind; does not automatically change the source's cell archetype.
    pub kind:      PropertyNodeKind,
}

// The property source supplies topology in addition to shared cell access.

/// Cell access extended with the complete PropertyEditor topology.
///
/// Values, validation, commits, revisions and permissions use the inherited
/// [`CellSource`] contract. The editor retains the supplied shared source;
/// it does not install an automatic revision observer.
pub trait PropertyDataSource: CellSource {
    /// Returns the full node list in preorder with stable unique identities and valid
    /// parent/kind relationships.
    ///
    /// The editor reads it during explicit topology rebuilds, including
    /// `PropertyEditor::set_data_source`; cell values are fetched separately through
    /// `CellSource::cell`.
    fn nodes(&self) -> Vec<PropertyNode>;
}

// Registered column roles used by navigation and cell presentation.

/// Registered column role for PropertyEditor addressing, focus and presentation.
///
/// This enum is non-exhaustive; downstream matches must retain a fallback arm.
#[non_exhaustive]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ColumnKind {
    /// Value-bearing column addressed through cell access and per-cell editability.
    Data,
    /// Structural column, such as the tree label, without a value editor.
    NonData,
}
