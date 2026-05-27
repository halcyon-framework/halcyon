// =============================================================================
// SPEC-HAL-260A: PropertyEditor (v2 rewrite)
// =============================================================================
//
// In-progress rewrite of `src/widgets/property_editor/` per SPEC-HAL-260A.
// During migration, both `property_editor` (old, SPEC-HAL-260) and
// `property_editor_v2` (new, SPEC-HAL-260A) coexist under `src/widgets/`.
// Final cutover happens in Step 4 Phase F:
//   F1  swap imports in `src/widgets/mod.rs`
//   F2  delete `src/widgets/property_editor/`
//   F3  mark SPEC-HAL-260 superseded (header in old SPEC)
//
// Module location and migration policy: SPEC-HAL-260A §4.2.
// Task sequence: `docs/PropertyEditor-Rewrite-Plan-Step-4.md`.
//
// Submodules land one at a time per the Step 4 plan. T2 adds `types`;
// T3 adds `policy`; T4 adds `core`; T5 adds `editor_registry`; B1+ adds
// `body`; O1+ adds `property_editor`; I1 adds `footer`.

pub(crate) mod body;
pub(crate) mod core;
pub(crate) mod editor_registry;
pub(crate) mod footer;
pub mod policy;
pub(crate) mod property_editor;
pub mod types;

// Re-export the universal cell-access types under PE v2 for ergonomic
// consumer imports. Sources of truth live in `src/engines/cell_source/`.
pub use crate::engines::cell_source::{
    Cell, CellSource, PermissionAction, PermissionQuery, PermissionResult, PropertyValue,
    RowArchetype,
};

pub use crate::engines::cell_mechanics::{EditSession, PeFocus};
pub use body::PropertyEditorBody;
pub use core::{ColumnIntent, DataLayerIntent, EditIntent, PEIntent, TreeIntent};
pub use footer::PropertyEditorFooter;
pub use policy::{
    EditDisposition, EditTrigger, EmptyAreaClickAction, HeaderClickAction, HoverAction,
    PointerDownAction, PropertyEditorPolicy, SectionCursorColumn, TabBoundary, TabRowEnd,
    WrapBehavior,
};
pub use property_editor::PropertyEditor;
pub use types::{
    AdvanceDirection, ColumnKind, EditExitReason, PropertyDataSource, PropertyNode,
    PropertyNodeKind,
};
