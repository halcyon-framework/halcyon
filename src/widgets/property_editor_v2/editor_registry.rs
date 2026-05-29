// =============================================================================
// SPEC-HAL-260A §6.3: PropertyEditor v2 edit-widget entry point
// =============================================================================
//
// `create_edit_widget` is PE v2's call into the shared cell-editor factory.
// The per-variant construction and the §6.3 mapping table now live in the
// default factory (`src/widgets/cell_editor_factory.rs`,
// `DefaultCellEditorFactory`); this function delegates to it. The factory was
// lifted out of PE so a second cell-bearing consumer can share the same
// `PropertyValue` → editor mapping.

use crate::core::widget::Widget;
use crate::engines::cell_source::{CellEditorFactory, EditExitReason, PropertyValue};
use crate::widgets::cell_editor_factory::DefaultCellEditorFactory;
use crate::widgets::tabular_view::column::ColumnId;

/// SPEC-HAL-260A §6.3: mount-on-demand entry point. Delegates to
/// `DefaultCellEditorFactory::create_editor` — see that type for per-variant
/// behavior, including the panics for the non-editor-mounted variants
/// (Bool / ReadOnly / Badge).
pub(crate) fn create_edit_widget(
    value: &PropertyValue,
    cell_key: (u64, ColumnId),
    on_exit: Box<dyn Fn(EditExitReason, Option<PropertyValue>)>,
) -> Box<dyn Widget> {
    DefaultCellEditorFactory::new().create_editor(value, cell_key, on_exit)
}
