//! Hierarchical property inspection and editing under SPEC-HAL-260A.
//!
//! [`PropertyEditor`] owns the header, keyboard navigation and column resize;
//! [`PropertyEditorBody`] retains row content and editor children, and
//! [`PropertyEditorFooter`] displays separators and the selection count.
//!
//! Ordinary closed composition installs the configured editor with its body in
//! a ScrollArea and an optional positive-height footer. Direct construction and
//! part factories remain available; creating a part does not mount or wire it.
//! Add the Name and value columns explicitly and supply a [`PropertyDataSource`].
//!
//! Values and permissions remain with [`CellSource`]; HTS and CMS retain their
//! topology, geometry and cell-mechanics roles. Direct configuration changes
//! require the caller's lawful scheduling and invalidation.

pub(crate) mod body;
pub(crate) mod core;
pub(crate) mod footer;
pub mod policy;
pub(crate) mod property_editor;
pub mod types;

// Reexport the shared cell-access vocabulary; its engine module remains the owner.
pub use crate::engines::cell_source::{
    AdvanceDirection, Cell, CellSource, EditExitReason, PermissionAction, PermissionQuery, PermissionResult, PropertyValue, RowArchetype,
};

pub use crate::engines::cell_mechanics::{EditSession, PeFocus};
pub use body::PropertyEditorBody;
pub use core::{ColumnIntent, DataLayerIntent, EditIntent, PEIntent, TreeIntent};
pub use footer::PropertyEditorFooter;
pub use policy::{
    EditDisposition, EditTrigger, EmptyAreaClickAction, HeaderClickAction, HoverAction, PointerDownAction, PropertyEditorPolicy, SectionCursorColumn,
    TabBoundary, TabRowEnd, WrapBehavior,
};
pub use property_editor::PropertyEditor;
pub use types::{ColumnKind, PropertyDataSource, PropertyNode, PropertyNodeKind};
