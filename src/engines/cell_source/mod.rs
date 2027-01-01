//! Shared cell values, source queries and editor-construction contracts.
//!
//! [`CellSource`] supplies owned values, revisions and explicit permission and
//! validation queries. Each consumer owns address interpretation, query ordering,
//! refresh and application of editor outcomes; reading a source creates no observer.
//!
//! [`CellEditorFactory`] is the explicit construction boundary returning
//! [`Widget`] values and accepting typed composite-owner context where required.
//! Construction is separate from mounting, focus, Capture and business permission.
//! Typed date/time specifications use their own optional factory lane rather than
//! an additional [`PropertyValue`] variant.

use crate::{
    core::{paint::Color, scene::linear_to_srgb, widget::Widget},
    model::tabular::column::ColumnId,
    runtime::actions::Shortcut,
};

pub use crate::core::text_affixes::{TextAffixError, TextAffixes};

/// One qualified text preparation; passive labels never become document text.
#[derive(Clone)]
pub(crate) struct PreparedTextCell {
    pub editor:     TextCellEditorSpec,
    pub affixes:    TextAffixes,
    pub input_mode: crate::core::text_edit_policy::TextInputMode,
}

// Semantic display roles carried by values and prepared presentation.

/// Semantic display role carried by badges and prepared cell presentation.
///
/// The display consumer chooses the corresponding palette treatment. This enum
/// does not select an action or supply a `Default` implementation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    /// Neutral status without a success, warning, error or information role.
    Neutral,
    /// Successful status role.
    Success,
    /// Cautionary status role.
    Warning,
    /// Failure status role.
    Error,
    /// Informational status role.
    Info,
}

// Owned value vocabulary; editor choice remains with the factory/consumer.

/// Owned value vocabulary for cells.
///
/// A value does not construct an editor or grant permission by itself. Concrete
/// editor selection belongs to [`CellEditorFactory`] implementations and their
/// consumers. Row structure is supplied separately through
/// [`CellSource::row_archetype`]; PropertyEditor node kinds do not synthesize it.
#[derive(Debug, Clone)]
pub enum PropertyValue {
    /// Owned free-form text, cloned by [`Self::display_text`].
    String(String),
    /// Signed 64-bit integer, displayed with its decimal conversion.
    Integer(i64),
    /// 64-bit floating-point value, formatted with precision 2 and no finite/range check.
    Float(f64),
    /// Boolean value displayed as `Yes` or `No`; concrete consumers may use a resident editor.
    Bool(bool),
    /// Selected index and owned option labels; an invalid index displays an empty string.
    Choice {
        /// Zero-based index into the supplied option labels.
        selected: usize,
        /// Owned labels in caller-supplied order.
        options:  Vec<String>,
    },
    /// Linear RGB color displayed as uppercase sRGB hex; display conversion ignores alpha.
    Color(Color),
    /// Optional canonical shortcut; `None` is unbound and displays an empty string.
    KeyBinding(Option<Shortcut>),
    /// Owned label and semantic role; [`Self::is_editable`] returns `false` for this variant.
    Badge(String, Severity),
    /// Boxed value whose display delegates recursively and whose variant editability is `false`.
    ReadOnly(Box<PropertyValue>),
}

impl PropertyValue {
    /// Copies or formats the current display text.
    ///
    /// Strings and badge labels are cloned; integers use decimal conversion, floats
    /// use `{:.2}` formatting, and Bool uses `Yes`/`No`. Choice uses its checked
    /// index or an empty string. Color converts linear RGB to sRGB, rounds/clamps each
    /// channel into uppercase hex and omits alpha. Shortcuts use their display string
    /// or empty text; ReadOnly delegates to its inner value.
    pub fn display_text(&self) -> String {
        match self {
            PropertyValue::String(s) => s.clone(),
            PropertyValue::Integer(n) => n.to_string(),
            PropertyValue::Float(f) => format!("{:.2}", f),
            PropertyValue::Bool(b) => {
                if *b {
                    "Yes".to_string()
                } else {
                    "No".to_string()
                }
            }
            PropertyValue::Choice { selected, options } => options.get(*selected).cloned().unwrap_or_default(),
            PropertyValue::Color(c) => {
                // Color stores linear RGB internally; convert to sRGB for hex.
                let r = linear_to_srgb(c.r);
                let g = linear_to_srgb(c.g);
                let b = linear_to_srgb(c.b);
                format!(
                    "#{:02X}{:02X}{:02X}",
                    (r * 255.0).round().clamp(0.0, 255.0) as u8,
                    (g * 255.0).round().clamp(0.0, 255.0) as u8,
                    (b * 255.0).round().clamp(0.0, 255.0) as u8,
                )
            }
            PropertyValue::KeyBinding(opt) => match opt {
                Some(s) => s.to_display_string(),
                None => String::new(),
            },
            PropertyValue::ReadOnly(inner) => inner.display_text(),
            PropertyValue::Badge(label, _) => label.clone(),
        }
    }

    /// Returns `false` for both Badge and ReadOnly, and `true` for other variants.
    ///
    /// This is only the value-side eligibility fact. `Cell::editable`, consumer
    /// permission and concrete editor-lane eligibility remain separate checks.
    pub fn is_editable(&self) -> bool {
        !matches!(self, PropertyValue::ReadOnly(_) | PropertyValue::Badge(_, _))
    }
}

// A value and its raw per-cell editability flag.

/// Owned value and raw editability flag returned for a row/column address.
///
/// An absent cell is represented by `CellSource::cell` returning `None`, not by
/// this value. The flag does not replace variant eligibility or permission queries.
#[derive(Debug, Clone)]
pub struct Cell {
    /// Owned semantic value for this address.
    pub value:    PropertyValue,
    /// Caller-computed editability flag, stored without normalization or a permission check.
    pub editable: bool,
}

impl Cell {
    /// Stores the supplied value and editability flag exactly.
    pub fn new(value: PropertyValue, editable: bool) -> Self {
        Self { value, editable }
    }

    /// Stores the supplied value with `editable = false`.
    ///
    /// Does not wrap it in `PropertyValue::ReadOnly` or perform a permission query.
    pub fn read_only(value: PropertyValue) -> Self {
        Self { value, editable: false }
    }
}

// Source-supplied structural row classification.

/// Source-supplied distinction between cell-bearing rows and structural bands.
///
/// Consumers interpret this fact for their own focus, input and presentation.
/// A richer widget-specific node kind does not override this value automatically.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RowArchetype {
    /// Cell-bearing row; the source can supply cells at its populated column addresses.
    Data,
    /// Structural grouping band for whole-row interpretation without cell-addressed content.
    Band,
}

// Explicit permission query data; consumers interpret addresses and outcomes.

/// Address and action label passed to [`CellSource::permission_check`].
///
/// The consumer defines row/column interpretation. Current PropertyEditor queries
/// use registered value-column ordinals and retain `0`/`usize::MAX` sentinels;
/// this data does not resolve or validate an address.
pub struct PermissionQuery {
    /// Consumer-supplied row identity or sentinel; interpreting it belongs to the source/consumer contract.
    pub row_id:       u64,
    /// Optional consumer-defined column index; `None` denotes a non-cell-specific query.
    /// It is not a `ColumnId` or a universal display-order index.
    pub column_index: Option<usize>,
    /// Operation category being queried, without executing that operation.
    pub action:       PermissionAction,
}

/// Permission-query labels, not automatically executed checks or actions.
///
/// This enum is non-exhaustive; downstream matching must retain a fallback arm.
#[non_exhaustive]
#[derive(Copy, Clone, Debug)]
pub enum PermissionAction {
    /// Classifies a focus request.
    Focus,
    /// Classifies a row-selection request.
    Select,
    /// Classifies an edit-cycle request.
    Edit,
    /// Classifies an activation request, such as a Bool toggle or structural expansion.
    Activate,
    /// Classifies range extension during a drag.
    DragExtend,
    /// Classifies a tree-structural request.
    Tree,
}

/// Source verdict for an explicit permission query; the consumer interprets the result.
#[derive(Copy, Clone, Debug)]
pub enum PermissionResult {
    /// Permits the queried request without proving that it changed state or completed domain work.
    Permit,
    /// Denies the queried request; this value itself performs no cancellation or mutation.
    Deny,
}

// Semantic source access, separate from widget topology and scheduling.

/// Semantic cell access addressed by row identity and column identity.
///
/// The source owns values, revision reporting and explicit permission/validation
/// answers. A consumer supplies its structural model and chooses when to query,
/// refresh, commit or react to an answer. These methods install no automatic
/// observer or scheduling policy.
pub trait CellSource {
    /// Returns an owned cell for the supplied `row_id` and `column_id`, or `None`
    /// when no cell exists there. Address meaning and sparse/band behavior belong to
    /// the source and consuming widget.
    fn cell(&self, row_id: u64, column_id: ColumnId) -> Option<Cell>;

    /// Returns the source's structural row classification.
    ///
    /// The default is `RowArchetype::Data` for every row. Sources with bands must
    /// provide their own classification; widget-specific node metadata is not
    /// automatically projected through this default.
    fn row_archetype(&self, _row_id: u64) -> RowArchetype {
        RowArchetype::Data
    }

    /// Attempts the supplied write, returning `true` for source acceptance and
    /// `false` for rejection.
    ///
    /// The consumer owns permission/validation ordering and feedback. In particular,
    /// this interface does not guarantee that `validate` ran before this call or
    /// provide rollback for source effects.
    fn commit_cell(&mut self, row_id: u64, column_id: ColumnId, new_value: PropertyValue) -> bool;

    /// Checks a candidate value, returning `Ok(())` or an error message.
    ///
    /// The default accepts every candidate. Calling this method does not commit;
    /// the consumer decides when to validate relative to its write path.
    fn validate(&self, _row_id: u64, _column_id: ColumnId, _candidate: &PropertyValue) -> Result<(), String> {
        Ok(())
    }

    /// Reports the source's monotonically increasing change revision.
    ///
    /// The source is responsible for advancing this marker when its data changes.
    /// Consumers choose when to compare it and re-read cells; reading the marker
    /// does not notify observers, invalidate a tree or refresh content automatically.
    fn revision(&self) -> u64;

    /// Answers an explicit permission query; the default returns `PermissionResult::Permit`.
    ///
    /// The query's address and sentinels come from the consumer. This hook does not
    /// automatically surround every source call or apply the requested operation.
    fn permission_check(&self, _query: PermissionQuery) -> PermissionResult {
        PermissionResult::Permit
    }
}

// Editor/host exit reports and requested traversal direction.

/// Editor or host exit report carried with an optional value to the consumer.
///
/// The reason does not write data, mount/unmount a widget or advance navigation
/// itself. Handling commit/advance and forced retirement belongs to each consumer;
/// support for one reason does not imply a universal edit lifecycle.
#[derive(Copy, Clone, Debug)]
pub enum EditExitReason {
    /// Reports a request to commit the callback's supplied value.
    Commit,
    /// Reports cancellation rather than a value-commit request.
    Cancel,
    /// Reports a commit request plus requested cell traversal; execution is consumer-specific.
    CommitAndAdvance {
        /// Requested adjacent-cell direction, interpreted by the consumer.
        direction: AdvanceDirection,
    },
    /// Reports that the host forcibly retired the edit; this enum does not choose the trigger.
    ForcedCancel,
}

/// Requested cell-traversal direction; the consumer defines order and boundary behavior.
#[derive(Copy, Clone, Debug)]
pub enum AdvanceDirection {
    /// Request forward traversal.
    Next,
    /// Request backward traversal.
    Previous,
}

/// Raw resident Choice properties supplied for construction or owner synchronization.
///
/// This value stores strings and ordered option pairs without mounting an editor,
/// normalizing options or creating a composite-editor identity.
#[derive(Debug, Clone)]
pub struct ComboBoxCellEditorSpec {
    /// Current value supplied as initial text or passed through owner synchronization.
    pub current_value: String,
    /// Owned `(display label, value)` pairs in caller-supplied order.
    pub options:       Vec<(String, String)>,
}

/// Prepared date/time display facts, separate from the typed selection value.
#[derive(Debug, Clone, PartialEq)]
pub struct DateTimeCellPresentation {
    /// Prepared caption supplied to the editor's presentation path.
    pub caption:  String,
    /// Semantic display role interpreted by the editor's presentation.
    pub severity: Severity,
    /// Prepared subdued-display flag; does not change the typed selection.
    pub subdued:  bool,
}

/// Raw typed date/time properties for the optional editor lane.
///
/// The selection is separate from `PropertyValue`. Constructing this spec performs
/// no validation, mounting or commit.
#[derive(Debug, Clone, PartialEq)]
pub struct DateTimeCellEditorSpec {
    /// Typed selection supplied for construction or synchronization.
    pub current_value: crate::model::date_time::DateTimeSelection,
    /// Optional prepared display facts, separate from the selection.
    pub presentation:  Option<DateTimeCellPresentation>,
}

// Explicit Widget construction and owner-qualified resident synchronization.

/// Provider-owned display and feedback for an explicitly offered direct text cell.
/// The typed cell value remains independent; HAL391 §26 grants no implicit commit.
#[derive(Debug, Clone, PartialEq)]
pub struct TextCellEditorSpec {
    /// Exact provider spelling, including incomplete or invalid drafts.
    pub text: String,

    /// Alignment within the ordinary TextField text viewport.
    pub alignment: crate::core::paragraph::TextAlign,

    /// Optional UTF-8 byte limit. An over-capacity projection is unavailable, not truncated.
    pub max_len_bytes: Option<usize>,

    /// Ordinary selection policy upon genuine Capture entry.
    pub select_all_on_capture: bool,

    /// Presentation only; an invalid draft can remain ready and editable.
    pub validation: crate::core::theme::ControlValidationState,

    /// Independent pending cue, without manufactured focus.
    pub pending: bool,

    /// One initial visible-mount focus request, consumed by the table lifetime owner.
    pub initial_focus: bool,
}

/// Ordered owned requests from one qualified direct text-cell session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextCellEdit {
    /// Publish this exact raw buffer without interpreting it as a typed value.
    Change(String),

    /// Explicitly validate and stage this exact buffer.
    Submit(String),

    /// Explicit Escape cancellation of this subject's raw draft only.
    Cancel,
}

/// Local invalidation returned by an optional resident text factory synchronization.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextCellEditorSync {
    /// Actual text or effective text-layout inputs changed.
    pub layout: bool,

    /// Actual text, feedback or other visible input changed.
    pub paint: bool,
}

/// Explicit editor-construction contract returning [`Widget`] values.
///
/// `cell_key` is `(row_id, ColumnId)` supplied by the consumer, not a global
/// mount identity. Callbacks report requested values or exit outcomes; the host
/// retains write/validation/permission interpretation, mounting, focus and Capture.
///
/// The two typed date/time methods are optional and default to `None`. Required
/// methods provide Bool, resident Choice and general on-demand construction or
/// synchronization. Concrete widget recognition and supported-variant/panic
/// behavior belong to each implementation.
pub trait CellEditorFactory {
    /// Optionally constructs one direct TextField for a provider-owned raw draft.
    /// The callback submits owned requests; construction grants no mount or write rights.
    fn create_text_editor(&self, _spec: &TextCellEditorSpec, _cell_key: (u64, ColumnId), _on_edit: Box<dyn Fn(TextCellEdit)>) -> Option<Box<dyn Widget>> {
        None
    }

    /// Optionally synchronizes the qualified direct text mount without emitting edits.
    /// Equal text must preserve selection, composition, history and motion state.
    fn sync_text_editor(&self, _widget: &mut dyn Widget, _spec: &TextCellEditorSpec) -> Option<TextCellEditorSync> {
        None
    }

    /// Constructs the same direct text editor with passive labels (HAL391 §28).
    /// Existing factories retain no-affix behavior and decline unsupported labels
    /// before construction. A declined presentation cannot become a ready editor.
    fn create_text_editor_with_affixes(
        &self,
        spec: &TextCellEditorSpec,
        affixes: &TextAffixes,
        cell_key: (u64, ColumnId),
        on_edit: Box<dyn Fn(TextCellEdit)>,
    ) -> Option<Box<dyn Widget>> {
        if affixes.validate().is_err() || !affixes.is_empty() {
            return None;
        }

        self.create_text_editor(spec, cell_key, on_edit)
    }

    /// Silently synchronizes a qualified direct editor and its complete label pair.
    /// The default declines labels before mutation and delegates the no-affix lane.
    fn sync_text_editor_with_affixes(&self, widget: &mut dyn Widget, spec: &TextCellEditorSpec, affixes: &TextAffixes) -> Option<TextCellEditorSync> {
        if affixes.validate().is_err() || !affixes.is_empty() {
            return None;
        }

        self.sync_text_editor(widget, spec)
    }

    /// Constructs the declared direct text role with its full affixes and syntax mode.
    /// The default preserves existing Text behavior and declines a requested numeric
    /// constraint before construction; it never returns an unconstrained substitute.
    fn create_text_editor_with_input_mode(
        &self,
        spec: &TextCellEditorSpec,
        affixes: &TextAffixes,
        input_mode: crate::core::text_edit_policy::TextInputMode,
        cell_key: (u64, ColumnId),
        on_edit: Box<dyn Fn(TextCellEdit)>,
    ) -> Option<Box<dyn Widget>> {
        if input_mode != crate::core::text_edit_policy::TextInputMode::Text {
            return None;
        }

        self.create_text_editor_with_affixes(spec, affixes, cell_key, on_edit)
    }

    /// Synchronizes the same qualified mount with its complete text-role declaration.
    /// Text delegates to the existing affix-aware operation. Unsupported numeric modes
    /// are declined before mutation. A constraint-only update preserves editing state.
    fn sync_text_editor_with_input_mode(
        &self,
        widget: &mut dyn Widget,
        spec: &TextCellEditorSpec,
        affixes: &TextAffixes,
        input_mode: crate::core::text_edit_policy::TextInputMode,
    ) -> Option<TextCellEditorSync> {
        if input_mode != crate::core::text_edit_policy::TextInputMode::Text {
            return None;
        }

        self.sync_text_editor_with_affixes(widget, spec, affixes)
    }

    /// Optionally constructs a typed date/time editor and wires its typed commit callback.
    ///
    /// The default returns `None` without constructing a widget. A returned widget
    /// is not mounted or focused by this method's contract; the consumer owns the
    /// existing unavailable outcome when the optional lane is declined.
    fn create_date_time_editor(
        &self,
        _spec: &DateTimeCellEditorSpec,
        _cell_key: (u64, ColumnId),
        _on_commit: Box<dyn Fn(crate::model::date_time::DateTimeSelection)>,
    ) -> Option<Box<dyn Widget>> {
        None
    }

    /// Optionally synchronizes a typed date/time editor from the supplied spec.
    ///
    /// The default returns `None`. An implementation can report `Some(Ok(changed))`
    /// or a typed selection error; `None` declines the synchronization lane.
    /// The result does not imply draft retention, silent updates or automatic
    /// invocation by a particular consumer.
    fn sync_date_time_editor(
        &self,
        _widget: &mut dyn Widget,
        _spec: &DateTimeCellEditorSpec,
    ) -> Option<Result<bool, crate::model::date_time::DateTimeSelectionError>> {
        None
    }

    /// Constructs a resident Bool editor from checked/disabled facts and a toggle sink.
    ///
    /// The callback reports the proposed Bool value; construction performs no source
    /// write, permission check or mounting by itself.
    fn create_bool_editor(&self, checked: bool, disabled: bool, cell_key: (u64, ColumnId), on_toggle: Box<dyn Fn(bool)>) -> Box<dyn Widget>;

    /// Synchronizes checked/disabled facts on an existing Bool editor.
    ///
    /// Concrete widget recognition and update behavior belong to the implementation;
    /// the signature supplies no change report or mounting operation.
    fn sync_bool_editor(&self, widget: &mut dyn Widget, checked: bool, disabled: bool);

    /// Constructs a resident Choice editor from raw value/option properties and a value-commit sink.
    ///
    /// Options use `(display label, value)` order. Returning a widget does not mount it
    /// or create the composite-owner identity needed by later synchronization.
    fn create_combo_box_editor(&self, spec: &ComboBoxCellEditorSpec, cell_key: (u64, ColumnId), on_commit: Box<dyn Fn(String)>) -> Box<dyn Widget>;

    /// Requests resident Choice synchronization using a composite owner and opaque target.
    ///
    /// The caller supplies the existing `CompositeEditorOwnerContext` and
    /// `CompositeEditorId`; the implementation returns its `CompositeEditReply`.
    /// The spec itself does not validate or manufacture that owner/target relationship.
    fn sync_combo_box_editor(
        &self,
        owner: &mut crate::core::composite_text_edit::CompositeEditorOwnerContext<'_>,
        target: &crate::core::composite_text_edit::CompositeEditorId,
        spec: ComboBoxCellEditorSpec,
    ) -> crate::core::composite_text_edit::CompositeEditReply;

    /// Constructs an on-demand editor for the supplied value and exit sink.
    ///
    /// Callbacks carry `EditExitReason` plus an optional value; the host interprets
    /// them. The returned widget is unmounted. Supported variants and refusal/panic
    /// behavior are implementation-specific, distinct from value-side editability.
    fn create_editor(&self, value: &PropertyValue, cell_key: (u64, ColumnId), on_exit: Box<dyn Fn(EditExitReason, Option<PropertyValue>)>) -> Box<dyn Widget>;
}
