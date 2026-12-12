//! Retained document and view navigation (HAL-420). No persistence or recovery.
//! Run with `cargo run --locked --example records_workspace`.

use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{MountedDocumentTabs, build, document_tabs, flex, mount, replace_single_child, widget},
        icon::IconId,
        layout::{Axis, EdgeInsets, FlexParams},
        theme::{DensityMode, Theme},
        widget_tree::{WidgetHandle, WidgetTree},
    },
    model::{
        form_binder::{FormBinder, ValueSlot},
        tab_bar::{TabBarSink, tab_bar_sink},
    },
    prelude::{Button, Flex, Label, TextField},
    runtime::actions::{
        ActionClaim, ActionDefinition, ActionExposure, ActionFacts, ActionId, ActionKey, ActionOutcome, ActionProviderId, ActionRefusal, ActionRequest,
        ActionSubject, ActionTarget,
    },
    widgets::{
        TabBar, TabDisplay, TabEntries, TabEntry, TabId,
        segmented_control::{Segment, SegmentedControl},
    },
};

const CLOSE: ActionKey<()> = ActionKey::unit(ActionId(7201));
const ACTIONS: &[ActionDefinition] = &[CLOSE.definition("records.close", "Close record", "Close this exact record; unsaved drafts refuse", "Records")];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RecordId(u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ViewId(u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CommandCategory(usize);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PaletteCategory(usize);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ToolMode(usize);

const VIEWS: &[&str] = &["Details", "Notes", "History", "Links", "Activity", "Metadata", "References", "Preview"];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Record {
    id:        RecordId,
    caption:   String,
    committed: String,
    draft:     String,
    view:      ViewId,
}
impl Record {
    fn new(id: u32) -> Self {
        let value = format!("Record {id} value");
        Self {
            id:        RecordId(id),
            caption:   format!("Record {id}"),
            committed: value.clone(),
            draft:     value,
            view:      ViewId(0),
        }
    }
    fn dirty(&self) -> bool {
        self.committed != self.draft
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Add,
    Reopen,
    Theme,
}

struct Values {
    form:     FormBinder,
    draft:    ValueSlot<String>,
    command:  ValueSlot<Command>,
    commands: ValueSlot<CommandCategory>,
    palette:  ValueSlot<PaletteCategory>,
    tool:     ValueSlot<ToolMode>,
}
impl Values {
    fn new() -> Self {
        let form = FormBinder::new();
        Self {
            draft: form.slot(),
            command: form.slot(),
            commands: form.slot(),
            palette: form.slot(),
            tool: form.slot(),
            form,
        }
    }
}

struct Mounted {
    documents: MountedDocumentTabs,
    views:     MountedDocumentTabs,
    body:      WidgetHandle<Flex>,
    slot:      WidgetHandle<Flex>,
    editor:    WidgetHandle<Flex>,
    status:    WidgetHandle<Label>,
}

struct RecordsWorkspace {
    records:          Vec<Record>,
    closed:           Vec<Record>,
    active:           Option<RecordId>,
    next_id:          u32,
    command_category: CommandCategory,
    palette_category: PaletteCategory,
    tool_mode:        ToolMode,
    values:           Values,
    document_sink:    TabBarSink,
    view_sink:        TabBarSink,
    root:             Option<WidgetHandle<Flex>>,
    mounted:          Option<Mounted>,
    provider:         Option<ActionProviderId>,
    tabs_dirty:       bool,
    content_dirty:    bool,
    readout_dirty:    bool,
    dark:             bool,
    notice:           String,
}

impl RecordsWorkspace {
    fn new() -> Self {
        Self {
            records:          vec![Record::new(1), Record::new(2)],
            closed:           Vec::new(),
            active:           Some(RecordId(1)),
            next_id:          3,
            command_category: CommandCategory(0),
            palette_category: PaletteCategory(0),
            tool_mode:        ToolMode(0),
            values:           Values::new(),
            document_sink:    tab_bar_sink(),
            view_sink:        tab_bar_sink(),
            root:             None,
            mounted:          None,
            provider:         None,
            tabs_dirty:       true,
            content_dirty:    false,
            readout_dirty:    true,
            dark:             false,
            notice:           "Ready".into(),
        }
    }

    fn active_record(&self) -> Option<&Record> {
        self.records.iter().find(|record| Some(record.id) == self.active)
    }

    fn entries(&self) -> TabEntries {
        TabEntries::try_new(
            self.records
                .iter()
                .map(|record| {
                    let mut entry = TabEntry::new(TabId(record.id.0), &record.caption);
                    entry.icon = Some(IconId::FILE);
                    entry.display = TabDisplay::TextAndIcon;
                    entry.dirty = record.dirty();
                    entry.description = Some(if record.dirty() {
                        format!("Unsaved changes in {}", record.caption)
                    } else {
                        format!("{} has no unsaved changes", record.caption)
                    });
                    entry
                })
                .collect(),
        )
        .expect("unique record identities and explicit dirty meaning")
    }

    fn views(&self) -> TabBar {
        let mut bar = TabBar::new(self.view_sink.clone()).with_axis(Axis::Vertical);
        bar.set_entries(
            TabEntries::try_new(
                VIEWS
                    .iter()
                    .enumerate()
                    .map(|(index, label)| TabEntry::new(TabId(index as u32), *label))
                    .collect(),
            )
            .expect("authored view identities"),
        );
        bar.set_active_tab(self.active_record().map(|record| TabId(record.view.0)));
        bar
    }

    fn editor(&self) -> impl halcyon::core::composition::Mount<Output = (WidgetHandle<Flex>, ())> + use<> {
        let record = self.active_record();
        let heading = record.map_or_else(|| "No open record".into(), |record| format!("{} / {}", record.caption, VIEWS[record.view.0 as usize]));
        let committed = record.map_or_else(String::new, |record| format!("Committed: {}", record.committed));
        let mut input = TextField::new().with_text(record.map_or("", |record| record.draft.as_str()));
        let writer = self.values.draft.writer();
        input.set_on_change(move |text| writer.set(text.to_owned()));
        let has_record = record.is_some();
        flex(
            Flex::column().with_spacing(10.0),
            build(move |scope| {
                scope.mount(widget(Label::new(heading)))?;
                scope.mount(widget(Label::new(committed)))?;
                if has_record {
                    scope.mount(widget(Label::new("Draft value (unsaved changes refuse Close)")))?;
                    scope.mount(widget(input).with_flex(FlexParams::fixed(34.0)))?;
                }
                Ok(())
            }),
        )
        .capture()
    }

    fn initialize(&mut self, tree: &mut WidgetTree, app: &mut halcyon::core::app::AppContext, provider: ActionProviderId) {
        let mut bar = TabBar::new(self.document_sink.clone());
        bar.set_entries(self.entries());
        bar.set_active_tab(self.active.map(|id| TabId(id.0)));
        let close_buttons = self
            .records
            .iter()
            .map(|record| (TabId(record.id.0), Button::with_text("×").with_padding(5.0)))
            .collect();
        let documents = document_tabs(bar, close_buttons).expect("authored Close membership");
        let views = document_tabs(self.views(), Vec::new()).expect("ordinary vertical view strip");
        let add = self.values.command.writer();
        let reopen = self.values.command.writer();
        let theme = self.values.command.writer();
        let commands = self.values.commands.writer();
        let palette = self.values.palette.writer();
        let tool = self.values.tool.writer();
        let editor = self.editor();
        let root = tree.resolve_widget(self.root.as_ref().expect("mounted owner")).expect("live workspace owner");
        let mounted = mount(
            tree,
            root,
            flex(
                Flex::column().with_spacing(10.0),
                build(move |scope| {
                    scope.mount(flex(
                        Flex::row().with_spacing(8.0).with_wrap(),
                        (
                            widget(Button::with_text("Add").on_click(move || add.set(Command::Add))),
                            widget(Button::with_text("Reopen").on_click(move || reopen.set(Command::Reopen))),
                            widget(Button::with_text("Light / Dark").on_click(move || theme.set(Command::Theme))),
                        ),
                    ))?;
                    let documents = scope.mount(documents.with_flex(FlexParams::fixed(42.0)))?;
                    let (body, (views, (slot, editor))) = scope.mount(
                        flex(
                            Flex::row().with_spacing(16.0),
                            (
                                views.with_flex(FlexParams::fixed(142.0)),
                                flex(Flex::column(), build(move |scope| scope.mount(editor).map(|(editor, ())| editor)))
                                    .with_flex(FlexParams::flexible(1.0))
                                    .capture(),
                            ),
                        )
                        .with_flex(FlexParams::flexible(1.0))
                        .capture(),
                    )?;
                    scope.mount(flex(
                        Flex::row().with_spacing(10.0).with_wrap(),
                        (
                            widget(Label::new("Commands")),
                            widget(
                                SegmentedControl::new(vec![Segment::new("Edit"), Segment::new("Inspect")], 0)
                                    .on_change(move |index| commands.set(CommandCategory(index))),
                            ),
                            widget(Label::new("Palette")),
                            widget(
                                SegmentedControl::new(vec![Segment::new("Basic"), Segment::new("Extra")], 0)
                                    .on_change(move |index| palette.set(PaletteCategory(index))),
                            ),
                        ),
                    ))?;
                    scope.mount(flex(
                        Flex::row().with_spacing(10.0),
                        (
                            widget(Label::new("Tool")),
                            widget(
                                SegmentedControl::new(vec![Segment::new("Select"), Segment::new("Draw")], 0).on_change(move |index| tool.set(ToolMode(index))),
                            ),
                        ),
                    ))?;
                    let status = scope.mount(widget(Label::new("")).capture())?;
                    Ok(Mounted {
                        documents,
                        views,
                        body,
                        slot,
                        editor,
                        status,
                    })
                }),
            )
            .with_flex(FlexParams::flexible(1.0)),
        )
        .expect("ordinary retained records composition");
        for record in &self.records {
            let handle = mounted.documents.close_handle(TabId(record.id.0)).expect("declared Close");
            app.bind_action_button_handle(
                tree,
                &handle,
                ActionExposure::new(CLOSE.request(()), ActionTarget::explicit(provider.clone(), ActionSubject::new(record.id))),
            )
            .expect("new Close enrolled once before publication");
        }
        self.provider = Some(provider);
        self.mounted = Some(mounted);
        self.tabs_dirty = false;
    }

    /// Drain the real TextField producer before every domain transition.
    fn drain(&mut self, cx: &ScreenContext<'_>) -> Option<Command> {
        let mut batch = (None, None, None, None, None);
        self.values.form.bind(cx, |values| {
            batch.0 = values.take(&self.values.draft).expect("draft form owner");
            batch.1 = values.take(&self.values.command).expect("command form owner");
            batch.2 = values.take(&self.values.commands).expect("category form owner");
            batch.3 = values.take(&self.values.palette).expect("palette form owner");
            batch.4 = values.take(&self.values.tool).expect("tool form owner");
        });
        if let Some(draft) = batch.0 {
            if let Some(record) = self.records.iter_mut().find(|record| Some(record.id) == self.active) {
                if record.draft != draft {
                    record.draft = draft;
                    self.tabs_dirty = true;
                    self.readout_dirty = true;
                }
            }
        }
        if let Some(value) = batch.2 {
            self.command_category = value;
            self.readout_dirty = true;
        }
        if let Some(value) = batch.3 {
            self.palette_category = value;
            self.readout_dirty = true;
        }
        if let Some(value) = batch.4 {
            self.tool_mode = value;
            self.readout_dirty = true;
        }
        batch.1
    }

    fn select_record(&mut self, id: RecordId) {
        if self.active != Some(id) && self.records.iter().any(|record| record.id == id) {
            self.active = Some(id);
            self.tabs_dirty = true;
            self.content_dirty = true;
            self.readout_dirty = true;
        }
    }
    fn select_view(&mut self, id: ViewId) {
        if (id.0 as usize) < VIEWS.len() {
            if let Some(record) = self.records.iter_mut().find(|record| Some(record.id) == self.active) {
                if record.view != id {
                    record.view = id;
                    self.content_dirty = true;
                    self.readout_dirty = true;
                }
            }
        }
    }
    fn close(&mut self, id: RecordId) -> bool {
        let Some(index) = self.records.iter().position(|record| record.id == id) else {
            return false;
        };
        if self.records[index].dirty() {
            self.notice = format!("Close refused: {} has unsaved changes", self.records[index].caption);
            self.readout_dirty = true;
            return false;
        }
        self.closed.push(self.records.remove(index));
        if self.active == Some(id) {
            self.active = self.records.get(index).or_else(|| self.records.last()).map(|record| record.id);
            self.content_dirty = true;
        }
        self.notice = format!("Closed record {}", id.0);
        self.tabs_dirty = true;
        self.readout_dirty = true;
        true
    }

    fn project(&mut self, cx: &mut ScreenContext<'_>) {
        let entries = self.tabs_dirty.then(|| self.entries());
        let editor = self.content_dirty.then(|| self.editor());
        let Some(tree) = cx.tree.as_deref_mut() else {
            return;
        };
        let Some(mounted) = &mut self.mounted else {
            return;
        };
        if let Some(entries) = entries {
            let keys: Vec<_> = self.records.iter().map(|record| TabId(record.id.0)).collect();
            let added = keys
                .iter()
                .filter(|id| mounted.documents.close_handle(**id).is_none())
                .map(|id| (*id, Button::with_text("×").with_padding(5.0)))
                .collect();
            let handles = mounted.documents.project(tree, entries, &keys, added).expect("checked record projection");
            for (id, handle) in handles {
                cx.app
                    .bind_action_button_handle(
                        tree,
                        &handle,
                        ActionExposure::new(
                            CLOSE.request(()),
                            ActionTarget::explicit(self.provider.clone().expect("current provider"), ActionSubject::new(RecordId(id.0))),
                        ),
                    )
                    .expect("new role enrolled in same owner update");
            }
            mounted
                .documents
                .set_active_tab(tree, self.active.map(|id| TabId(id.0)))
                .expect("live selector");
            self.tabs_dirty = false;
        }
        if let Some(editor) = editor {
            mounted.editor = replace_single_child(tree, &mounted.body, &mounted.slot, &mounted.editor, editor)
                .expect("checked editor replacement")
                .0;
            mounted
                .views
                .set_active_tab(
                    tree,
                    self.records
                        .iter()
                        .find(|record| Some(record.id) == self.active)
                        .map(|record| TabId(record.view.0)),
                )
                .expect("view projection");
            self.content_dirty = false;
        }
        if self.readout_dirty {
            let active = self.records.iter().find(|record| Some(record.id) == self.active);
            let status = format!(
                "{} | record {:?} · view {:?} · command {} · palette {} · tool {}",
                self.notice,
                self.active.map(|id| id.0),
                active.map(|record| record.view.0),
                self.command_category.0,
                self.palette_category.0,
                self.tool_mode.0
            );
            tree.set_label_text(&mounted.status, status).expect("live status");
            tracing::info!(target: "records_workspace", active = ?self.active, records = ?self.records, command = ?self.command_category, palette = ?self.palette_category, tool = ?self.tool_mode, notice = %self.notice, "records workspace settled");
            self.readout_dirty = false;
        }
    }
}

impl Screen for RecordsWorkspace {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.root = Some(
            cx.mount(flex(Flex::column().with_padding(EdgeInsets::all(16.0)), ()).capture())
                .expect("workspace root")
                .0,
        );
    }
    fn startup_ready(&self) -> Result<bool, String> {
        Ok(self.mounted.is_some())
    }
    fn action_definitions(&self) -> &[ActionDefinition] {
        ACTIONS
    }
    fn evaluate_action(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
        if CLOSE.arguments(request).is_none() {
            return ActionClaim::Absent;
        }
        let Some(id) = subject.and_then(|subject| subject.value::<RecordId>()) else {
            return ActionClaim::Rejected(ActionRefusal::AmbiguousSubject);
        };
        if !self.records.iter().any(|record| record.id == *id) {
            return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        ActionClaim::present(ActionSubject::new(*id), ActionFacts::enabled())
    }
    fn execute_action(&mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        self.drain(cx);
        // Direct typed invocation may execute before the Screen reducer.
        // Preserve the displayed record's view before an active Close.
        if let Some(id) = self.view_sink.take() {
            self.select_view(ViewId(id.0));
        }
        if CLOSE.arguments(request).is_none() {
            return ActionOutcome::Rejected(ActionRefusal::Absent);
        }
        let Some(id) = subject.value::<RecordId>().copied() else {
            return ActionOutcome::Rejected(ActionRefusal::InvalidRequest);
        };
        let closed = self.close(id);
        self.project(cx);
        cx.invalidate_actions();
        if closed {
            ActionOutcome::Handled
        } else {
            ActionOutcome::Rejected(ActionRefusal::Disabled(Some(self.notice.clone())))
        }
    }
    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let command = self.drain(cx);
        if self.mounted.is_none() && self.root.is_some() {
            let provider = cx.action_provider().expect("ordinary Screen settlement provider");
            if let Some(tree) = cx.tree.as_deref_mut() {
                self.initialize(tree, cx.app, provider);
            }
        }
        // Both ordinary choices may arrive before this settlement. The view
        // belongs to the displayed record whose TextField was drained above.
        if let Some(id) = self.view_sink.take() {
            self.select_view(ViewId(id.0));
        }
        if let Some(id) = self.document_sink.take() {
            self.select_record(RecordId(id.0));
        }
        match command {
            Some(Command::Add) => {
                self.records.push(Record::new(self.next_id));
                self.next_id += 1;
                self.tabs_dirty = true;
                self.readout_dirty = true;
            }
            Some(Command::Reopen) => {
                if let Some(record) = self.closed.pop() {
                    self.records.push(record);
                    self.tabs_dirty = true;
                    self.readout_dirty = true;
                }
            }
            Some(Command::Theme) => {
                self.dark = !self.dark;
                cx.set_theme(if self.dark {
                    Theme::dark_with_density(DensityMode::Regular)
                } else {
                    Theme::light_with_density(DensityMode::Regular)
                });
            }
            None => {}
        }
        self.project(cx);
        if command.is_some() {
            cx.invalidate_actions();
        }
    }
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

fn main() {
    tracing_subscriber::fmt().with_max_level(tracing::Level::INFO).init();
    App::new(
        AppConfig::new("Halcyon — Records Workspace")
            .with_size(860.0, 560.0)
            .with_theme(Theme::light_with_density(DensityMode::Regular)),
    )
    .run(RecordsWorkspace::new());
}

#[cfg(test)]
#[path = "records_workspace/tests.rs"]
mod tests;
