//! Typed application intents. Callbacks enqueue; the Screen settles them after routing.

use std::rc::Rc;

use super::model::{FieldKey, Filter, Group, InspectorProperty, Page, PointId, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NumericOrigin {
    PointRow,
    Inspector,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct NumericKey {
    pub point:    PointId,
    pub property: InspectorProperty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DialogKind {
    Setpoint,
    Trip,
    Stop,
}

#[derive(Clone, Debug)]
pub(super) enum Command {
    Page(Page),
    ChooseSheet,
    ToggleColumn(halcyon::widgets::tabular_view::column::ColumnId),
    Palette,
    Theme(super::theme_menu::ThemeChoice),
    #[cfg(target_arch = "wasm32")]
    BrowserPalette {
        dark: bool,
    },
    Density(halcyon::core::theme::DensityMode),
    Text(FieldKey, String),
    Value(FieldKey, Value),
    Step(FieldKey, f64),
    Toggle(FieldKey),
    EquipmentGroup(bool),
    EquipmentInclusion(u64, bool),
    Template(Group),
    Apply(Group),
    Revert(Group),
    SelectPoint(Option<PointId>),
    InspectorValue(PointId, InspectorProperty, Value),
    NumericInput(NumericKey, NumericOrigin, String),
    NumericSubmit(NumericKey, NumericOrigin, String),
    NumericCancel(NumericKey, NumericOrigin),
    PointFilter(Filter),
    PointSearch(String),
    AddPoint(bool),
    RemovePoint,
    ApplyPoints,
    RevertPoints,
    SelectAsset(usize),
    AssetSearch(String),
    Acknowledge,
    AcknowledgeAll,
    Shelve,
    Inhibit,
    Pause,
    Window(f64),
    ShowTrends,
    DateWindow(halcyon::model::date_time::DateTimeSelection),
    Dwell(halcyon::model::time_value::TimeValue),
    PressureRange(f32, f32),
    TestGateway,
    UndoDraft,
    Sequence,
    Dialog(DialogKind),
    CloseDialog,
    Confirm(DialogKind),
    Notice(&'static str),
}

pub(super) type Actions = Rc<dyn Fn(Command)>;

pub(super) fn inbox() -> halcyon::model::local_commands::LocalCommands<Command> {
    halcyon::model::local_commands::LocalCommands::with_payload_cost(Default::default(), |command| {
        Some(match command {
            Command::Text(_, text) | Command::PointSearch(text) | Command::AssetSearch(text) | Command::Value(_, Value::Text(text)) => text.len(),
            Command::NumericInput(_, _, text) | Command::NumericSubmit(_, _, text) => text.len(),
            _ => 0,
        })
    })
}

pub(super) fn click(actions: &Actions, command: Command) -> impl FnMut() + 'static {
    let actions = actions.clone();
    move || actions(command.clone())
}
