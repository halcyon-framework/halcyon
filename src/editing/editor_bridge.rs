//! Consumer-side ComboBox commit adapter for tabular edit intents.
//!
//! Observes [`ComboBox::take_committed`] on the owned widget when it is a
//! ComboBox, converts its [`CommittedValue`] to [`EditPayload`], and returns
//! [`EditIntent::RequestCommitEdit`] with stored row/column IDs.
//!
//! Under SPEC-HAL-201 and derived SPEC-HAL-202, the resolver owns commit decisions,
//! the widget owns interaction, and the consumer owns conversion and intent routing.
//! Edit lifecycle and data mutation retain their existing owners. This adapter
//! adds no resolver, clock, universal editor conversion, or automatic data effects.

use crate::{
    model::selection_resolver::CommittedValue,
    widgets::{
        combo_box::ComboBox,
        tabular_view::{ColumnId, EditIntent, EditPayload, RowId},
    },
};

use crate::core::widget::Widget;

/// Owns one boxed widget and adapts an existing ComboBox commit to a tabular intent.
///
/// The box stays owned until [`Self::into_editor`] returns it or the bridge is
/// dropped. Only ComboBox commits are understood by [`Self::poll`]; other widget
/// types can be retained but produce no intent through this adapter.
///
/// The resolver's commit decision precedes this observation. The caller retains
/// consumer validation and intent dispatch; edit lifecycle and data mutation
/// remain with their existing owners.
/// The bridge itself is not a widget and performs no rendering or layout.
pub struct EditorBridge {
    /// Stored row identity attached to returned intents, without validation here.
    row_id: RowId,

    /// Stored column identity attached to returned intents, without validation here.
    column_id: ColumnId,

    /// Exact owned widget box, returned by into_editor or dropped with the bridge.
    editor: Box<dyn Widget>,
}

impl EditorBridge {
    /// Takes ownership of the supplied widget box and stores the supplied cell IDs.
    ///
    /// Neither ID is resolved or validated. This does not mount the widget,
    /// configure a resolver, create an edit session, or change application data.
    pub fn new(row_id: RowId, column_id: ColumnId, editor: Box<dyn Widget>) -> Self {
        Self { row_id, column_id, editor }
    }

    /// Consumes an available committed value from the owned ComboBox.
    ///
    /// A different widget type or an empty committed-value latch returns `None`.
    /// An existing option's raw ID is converted with the current `as f64` into
    /// [`EditPayload::Number`]; a custom value becomes [`EditPayload::String`].
    ///
    /// Returns [`EditIntent::RequestCommitEdit`] with the stored IDs and converted
    /// payload. It does not dispatch the intent, mutate data, schedule work, run
    /// a clock, or make a new commit decision.
    pub fn poll(&mut self) -> Option<EditIntent> {
        // WidgetDowncast → take_committed() → EditPayload → EditIntent
        let combo = self.editor.as_any_mut().downcast_mut::<ComboBox>()?;
        let committed = combo.take_committed()?;
        let payload = committed_value_to_payload(committed);

        Some(EditIntent::RequestCommitEdit {
            row_id: self.row_id,
            column_id: self.column_id,
            payload,
        })
    }

    /// Borrows the owned widget as-is.
    ///
    /// This is not a mounted typed handle and does not project tree effects.
    pub fn editor(&self) -> &dyn Widget {
        &*self.editor
    }

    /// Mutably borrows the owned widget as-is.
    ///
    /// This does not produce a mounted typed handle or automatically project
    /// mutations and their effects through a widget tree.
    pub fn editor_mut(&mut self) -> &mut dyn Widget {
        &mut *self.editor
    }

    /// Returns the stored row ID without lookup or validation.
    pub fn row_id(&self) -> RowId {
        self.row_id
    }

    /// Returns the stored column ID without lookup or validation.
    pub fn column_id(&self) -> ColumnId {
        self.column_id
    }

    /// Consumes the bridge and returns its owned widget box.
    ///
    /// Returning the box does not mount it, finish an edit transaction, or
    /// confirm domain success.
    pub fn into_editor(self) -> Box<dyn Widget> {
        self.editor
    }
}

/// Convert `CommittedValue` to `EditPayload`.
///
/// `ExistingOption` → `EditPayload::Number` (raw `OptionId` as f64).
/// `CustomValue` → `EditPayload::String`.
fn committed_value_to_payload(value: CommittedValue) -> EditPayload {
    match value {
        CommittedValue::ExistingOption(id) => EditPayload::Number(id.raw() as f64),
        CommittedValue::CustomValue(text) => EditPayload::String(text),
    }
}
