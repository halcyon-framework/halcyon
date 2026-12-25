// Retained records, views, qualified commands, customizable bars and presets.
// No persistence or recovery.
// Run with `cargo run --locked --example records_workspace`.

use halcyon as records_framework;
use records_framework::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{
            BarCatalog, BarCatalogEntry, BarCustomization, BarCustomizationError, BarCustomizationOccurrence, BarItemAdmission, BarItemId, BarPreferences,
            MountError, MountScope, MountedBarItems, MountedDocumentTabs, PopoverHandle, PopoverStatus, StatusBar, bar_customization, bar_items, build,
            document_tabs, flex, mount, open_popover, panel, reconcile_bar_items, replace_single_child, toolbar, toolbar_group, widget,
        },
        icon::IconId,
        layout::{Alignment, Axis, EdgeInsets, FlexParams},
        theme::{DensityMode, Theme},
        widget_tree::{WidgetHandle, WidgetTree},
    },
    model::{
        dropdown_menu::dropdown_menu_handle,
        form_binder::{FormBinder, ValueSlot},
        menu_item::MenuItem,
        menu_model::MenuModel,
        selection_resolver::{CommittedValue, OptionId},
        tab_bar::{TabBarSink, TabReorderRequest, TabReorderSink, tab_bar_sink, tab_reorder_sink},
    },
    prelude::{Button, Flex, Label, TextField},
    runtime::actions::{
        ActionClaim, ActionDefinition, ActionExposure, ActionFacts, ActionId, ActionKey, ActionOutcome, ActionProviderId, ActionRefusal, ActionRequest,
        ActionSubject, ActionTarget,
    },
    widgets::{
        TabBar, TabDisplay, TabEntries, TabEntry, TabId,
        button::{ButtonPresentation, ToolbarButtonTone},
        combo_box::ComboBox,
        dropdown_menu::DropdownMenu,
        segmented_control::{Segment, SegmentedControl},
        toolbar::{Toolbar, ToolbarGroup, ToolbarGroupBoundary, ToolbarOverflow},
    },
};
use std::{cell::RefCell as IntentCell, rc::Rc as IntentOwner};

#[path = "records_workspace/presets.rs"]
pub(crate) mod presets;
use presets::*;

const CLOSE: ActionKey<()> = ActionKey::unit(ActionId(7201));
const APPLY_DRAFT: ActionKey<()> = ActionKey::unit(ActionId(7202));
const ACTIONS: &[ActionDefinition] = &[
    CLOSE
        .definition("records.close", "Close record", "Close this exact record; unsaved drafts refuse", "Records")
        .with_icon(IconId::CLOSE),
    APPLY_DRAFT
        .definition("records.apply-draft", "Apply draft", "Apply the current record's draft", "Records")
        .with_icon(IconId::CHECK),
];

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InspectionDetail {
    Summary,
    Full,
}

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
    form:       FormBinder,
    draft:      ValueSlot<String>,
    command:    ValueSlot<Command>,
    commands:   ValueSlot<CommandCategory>,
    palette:    ValueSlot<PaletteCategory>,
    tool:       ValueSlot<ToolMode>,
    inspection: ValueSlot<InspectionDetail>,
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
            inspection: form.slot(),
            form,
        }
    }
}

struct BandControls {
    record_group:  WidgetHandle<ToolbarGroup>,
    options_group: WidgetHandle<ToolbarGroup>,
    apply:         WidgetHandle<Button>,
    close:         WidgetHandle<Button>,
    details:       WidgetHandle<Button>,
    inspection:    WidgetHandle<ComboBox>,
    split_apply:   WidgetHandle<Button>,
    related:       WidgetHandle<DropdownMenu>,
}

struct CommandBand {
    toolbar:  WidgetHandle<Toolbar>,
    controls: BandControls,
}

struct DetailsIntent {
    category: CommandCategory,
    anchor:   WidgetHandle<Button>,
}
type DetailsRequests = IntentOwner<IntentCell<Option<DetailsIntent>>>;

struct GroupDetails {
    handle:   PopoverHandle,
    form:     FormBinder,
    note:     ValueSlot<String>,
    category: CommandCategory,
}

// These are presentation identities local to their two respective catalogs.
pub(crate) const STATUS_READOUT: BarItemId = BarItemId(1);
pub(crate) const PALETTE: BarItemId = BarItemId(2);
pub(crate) const TOOL: BarItemId = BarItemId(3);
pub(crate) const INSPECTION: BarItemId = BarItemId(4);
pub(crate) const STATUS_APPLY: BarItemId = BarItemId(5);
pub(crate) const PIN_APPLY: BarItemId = BarItemId(6);
pub(crate) const PIN_CLOSE: BarItemId = BarItemId(7);

struct BarSettings {
    catalog:     BarCatalog,
    preferences: BarPreferences,
    end_item:    Option<BarItemId>,
}

impl BarSettings {
    fn new(entries: &[(BarItemId, &str, BarItemAdmission)], end_item: Option<BarItemId>) -> Self {
        let catalog = BarCatalog::new(
            entries
                .iter()
                .map(|(id, name, admission)| BarCatalogEntry {
                    id:        *id,
                    name:      (*name).into(),
                    admission: *admission,
                })
                .collect(),
        )
        .expect("authored unique bar identities");
        Self {
            catalog,
            preferences: BarPreferences::default(),
            end_item,
        }
    }

    fn groups(&self, preferences: &BarPreferences) -> (Vec<BarItemId>, Vec<BarItemId>) {
        self.catalog.resolve(preferences).into_iter().partition(|id| Some(*id) != self.end_item)
    }
}

enum WorkspaceBarItem {
    Readout(WidgetHandle<Label>),
    Selector(WidgetHandle<SegmentedControl>),
    Action { button: WidgetHandle<Button>, key: ActionKey<()> },
}

impl WorkspaceBarItem {
    fn enroll(
        &self,
        tree: &mut WidgetTree,
        app: &mut records_framework::core::app::AppContext,
        provider: &ActionProviderId,
    ) -> Result<(), BarCustomizationError> {
        if let Self::Action { button, key } = self {
            app.bind_action_button_handle(tree, button, RecordsWorkspace::current_exposure(provider, *key))
                .map_err(|error| BarCustomizationError::Preparation(error.to_string()))?;
        }
        Ok(())
    }
}

struct BarContent<'a> {
    values:     &'a Values,
    palette:    PaletteCategory,
    tool:       ToolMode,
    status:     String,
    inspection: String,
    spacing:    f32,
}

impl BarContent<'_> {
    fn mount(&self, id: BarItemId, scope: &mut MountScope<'_>) -> Result<WorkspaceBarItem, MountError> {
        let item = match id {
            STATUS_READOUT => WorkspaceBarItem::Readout(scope.mount(widget(Label::new(&self.status)).capture())?),
            INSPECTION => WorkspaceBarItem::Readout(scope.mount(widget(Label::new(&self.inspection)).capture())?),
            PALETTE | TOOL => {
                let (name, control) = if id == PALETTE {
                    let writer = self.values.palette.writer();
                    (
                        "Palette",
                        SegmentedControl::new(vec![Segment::new("Basic"), Segment::new("Extra")], self.palette.0)
                            .on_change(move |index| writer.set(PaletteCategory(index))),
                    )
                } else {
                    let writer = self.values.tool.writer();
                    (
                        "Tool",
                        SegmentedControl::new(vec![Segment::new("Select"), Segment::new("Draw")], self.tool.0)
                            .on_change(move |index| writer.set(ToolMode(index))),
                    )
                };
                let ((), selector) = scope.mount(flex(
                    Flex::row().with_spacing(self.spacing).with_align_items(Alignment::Center),
                    (widget(Label::new(name)), widget(control).capture()),
                ))?;
                WorkspaceBarItem::Selector(selector)
            }
            PIN_APPLY | STATUS_APPLY | PIN_CLOSE => {
                let (caption, key, presentation) = match id {
                    PIN_APPLY => ("Apply draft", APPLY_DRAFT, ButtonPresentation::Icon),
                    STATUS_APPLY => ("Apply draft", APPLY_DRAFT, ButtonPresentation::Text),
                    _ => ("Close current", CLOSE, ButtonPresentation::Text),
                };
                let button = scope.mount(widget(Button::with_text(caption).try_with_presentation(presentation).expect("named ordinary action")).capture())?;
                WorkspaceBarItem::Action { button, key }
            }
            _ => unreachable!("only the authored catalog is mounted"),
        };
        Ok(item)
    }
}

struct WorkspaceBar {
    root:          WidgetHandle<Flex>,
    strip:         WidgetHandle<Toolbar>,
    start:         MountedBarItems<WorkspaceBarItem>,
    end:           Option<MountedBarItems<WorkspaceBarItem>>,
    customization: BarCustomization,
    occurrence:    Option<BarCustomizationOccurrence>,
}

impl WorkspaceBar {
    fn item(&self, id: BarItemId) -> Option<&WorkspaceBarItem> {
        self.start.get(id).or_else(|| self.end.as_ref().and_then(|end| end.get(id)))
    }

    #[cfg(test)]
    fn action(&self, id: BarItemId) -> Option<&WidgetHandle<Button>> {
        match self.item(id) {
            Some(WorkspaceBarItem::Action { button, .. }) => Some(button),
            _ => None,
        }
    }

    fn enroll(&self, tree: &mut WidgetTree, app: &mut records_framework::core::app::AppContext, provider: &ActionProviderId) {
        for id in self.start.ids().chain(self.end.iter().flat_map(|group| group.ids())) {
            self.item(id)
                .expect("mounted bar item")
                .enroll(tree, app, provider)
                .expect("new bar action enrolled once");
        }
    }

    fn open_requested(&mut self, tree: &mut WidgetTree, settings: &BarSettings) {
        while self.customization.take_open_request() {
            if self.occurrence.is_none() {
                match self.customization.open(tree, &settings.catalog, &settings.preferences, 252.0, 224.0) {
                    Ok(body) => self.occurrence = Some(body),
                    Err(error) => tracing::info!(target: "records_workspace", %error, "Bar customization refused"),
                }
            }
        }
    }

    fn needs_settlement(&self) -> bool {
        self.occurrence
            .as_ref()
            .is_some_and(|body| body.has_request() || matches!(body.handle().status(), PopoverStatus::Closed(_)))
    }

    fn project_preferences(
        &mut self,
        tree: &mut WidgetTree,
        app: &mut records_framework::core::app::AppContext,
        provider: &ActionProviderId,
        settings: &mut BarSettings,
        content: &BarContent<'_>,
        proposed: BarPreferences,
    ) -> Result<(), BarCustomizationError> {
        let (start, end) = settings.groups(&proposed);
        let mut groups = vec![(&mut self.start, start.as_slice())];
        if let Some(group) = &mut self.end {
            groups.push((group, end.as_slice()));
        }
        // These bars contain only passive readouts, immediate value selectors
        // and enrolled actions. The real record editor owns its separate draft.
        reconcile_bar_items(tree, &mut groups, |_, _, _| true, |id, scope| content.mount(id, scope), |tree, _, item| item.enroll(tree, app, provider))?;
        settings.preferences = proposed;
        Ok(())
    }

    fn settle(
        &mut self,
        tree: &mut WidgetTree,
        app: &mut records_framework::core::app::AppContext,
        provider: &ActionProviderId,
        settings: &mut BarSettings,
        content: &BarContent<'_>,
    ) {
        let Some(mut body) = self.occurrence.take() else { return };
        while let Some(request) = body.take_request() {
            let result = self
                .customization
                .propose(tree, app, &settings.catalog, &settings.preferences, request)
                .and_then(|proposed| {
                    let Some(proposed) = proposed else { return Ok(()) };
                    self.project_preferences(tree, app, provider, settings, content, proposed)
                });
            if let Err(error) = result {
                tracing::info!(target: "records_workspace", %error, "Bar preference refused");
            }
            body.sync_accepted(tree, &settings.preferences);
        }
        if !matches!(body.handle().status(), PopoverStatus::Closed(_)) {
            self.occurrence = Some(body);
        }
    }
}

struct Mounted {
    documents:    MountedDocumentTabs,
    split_slot:   WidgetHandle<Flex>,
    split_branch: WidgetHandle<Flex>,
    split:        WidgetHandle<records_framework::widgets::split_pane::SplitPane>,
    views:        MountedDocumentTabs,
    body:         WidgetHandle<Flex>,
    slot:         WidgetHandle<Flex>,
    editor:       WidgetHandle<Flex>,
    input:        Option<WidgetHandle<TextField>>,
    inspector:    InspectorControls,
    switcher:     MountedSwitcher,
    layout:       WidgetHandle<Flex>,
    header:       WidgetHandle<Flex>,
    deck:         WidgetHandle<Flex>,
    category:     WidgetHandle<TabBar>,
    band_slot:    WidgetHandle<Flex>,
    band:         CommandBand,
    pinned_bar:   WorkspaceBar,
    status_bar:   WorkspaceBar,
    application:  WidgetHandle<DropdownMenu>,
}

struct RecordsWorkspace {
    records:           Vec<Record>,
    closed:            Vec<Record>,
    active:            Option<RecordId>,
    next_id:           u32,
    command_category:  CommandCategory,
    palette_category:  PaletteCategory,
    tool_mode:         ToolMode,
    values:            Values,
    document_sink:     TabBarSink,
    reorder_sink:      TabReorderSink,
    view_sink:         TabBarSink,
    category_sink:     TabBarSink,
    inspection_detail: InspectionDetail,
    group_notes:       [String; 2],
    details_intent:    DetailsRequests,
    group_details:     Option<GroupDetails>,
    status_settings:   BarSettings,
    pinned_settings:   BarSettings,
    presets:           PresetBook,
    root:              Option<WidgetHandle<Flex>>,
    mounted:           Option<Mounted>,
    provider:          Option<ActionProviderId>,
    tabs_dirty:        bool,
    content_dirty:     bool,
    readout_dirty:     bool,
    actions_dirty:     bool,
    dark:              bool,
    notice:            String,
}

impl RecordsWorkspace {
    fn new() -> Self {
        Self {
            records:           vec![Record::new(1), Record::new(2)],
            closed:            Vec::new(),
            active:            Some(RecordId(1)),
            next_id:           3,
            command_category:  CommandCategory(0),
            palette_category:  PaletteCategory(0),
            tool_mode:         ToolMode(0),
            values:            Values::new(),
            document_sink:     tab_bar_sink(),
            reorder_sink:      tab_reorder_sink(),
            view_sink:         tab_bar_sink(),
            category_sink:     tab_bar_sink(),
            inspection_detail: InspectionDetail::Summary,
            group_notes:       [String::new(), String::new()],
            details_intent:    IntentOwner::new(IntentCell::new(None)),
            group_details:     None,
            status_settings:   BarSettings::new(
                &[
                    (STATUS_READOUT, "Status", BarItemAdmission::Required),
                    (PALETTE, "Palette", BarItemAdmission::Optional { default_visible: true }),
                    (TOOL, "Tool", BarItemAdmission::Required),
                    (INSPECTION, "Inspection", BarItemAdmission::Optional { default_visible: true }),
                    (STATUS_APPLY, "Apply draft", BarItemAdmission::Required),
                ],
                Some(STATUS_APPLY),
            ),
            pinned_settings:   BarSettings::new(
                &[
                    (PIN_APPLY, "Apply draft", BarItemAdmission::Optional { default_visible: true }),
                    (PIN_CLOSE, "Close current", BarItemAdmission::Optional { default_visible: false }),
                ],
                None,
            ),
            presets:           PresetBook::new(),
            root:              None,
            mounted:           None,
            provider:          None,
            tabs_dirty:        true,
            content_dirty:     false,
            readout_dirty:     true,
            actions_dirty:     true,
            dark:              false,
            notice:            "Ready".into(),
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

    fn editor(&self) -> impl records_framework::core::composition::Mount<Output = (WidgetHandle<Flex>, Option<WidgetHandle<TextField>>)> + use<> {
        let record = self.active_record();
        let heading = record.map_or_else(|| "No open record".into(), |record| format!("{} / {}", record.caption, VIEWS[record.view.0 as usize]));
        let committed = record.map_or_else(String::new, |record| format!("Committed: {}", record.committed));
        let mut input = TextField::new().with_text(record.map_or("", |record| record.draft.as_str()));
        let writer = self.values.draft.writer();
        input.set_on_change(move |text| writer.set(text.to_owned()));
        let has_record = record.is_some();
        flex(
            Flex::column().with_spacing(10.0).with_align_items(Alignment::Stretch),
            build(move |scope| {
                scope.mount(widget(Label::new(heading)))?;
                scope.mount(widget(Label::new(committed)))?;
                if has_record {
                    scope.mount(widget(Label::new("Draft value (unsaved changes refuse Close)")))?;
                    return scope.mount(widget(input).with_flex(FlexParams::fixed(34.0)).capture()).map(Some);
                }
                Ok(None)
            }),
        )
        .capture()
    }

    fn current_exposure(provider: &ActionProviderId, key: ActionKey<()>) -> ActionExposure {
        ActionExposure::new(key.request(()), ActionTarget::current_subject(provider.clone()))
    }

    fn menu_item(id: u32, label: &str) -> MenuItem {
        MenuItem::ActionRow {
            id,
            label: label.into(),
            icon: None,
            shortcut: None,
            disabled: false,
            submenu: None,
        }
    }

    // One application allocation for both authored Toolbar axes.
    fn band_extent(theme: &Theme) -> f32 {
        2.0 * theme.geometry.button.height + 2.0 * theme.spacing.xs + theme.spacing.s + theme.scrollbar_geom.thickness + theme.scrollbar_geom.hit_expansion
    }

    fn command_band(
        &self,
        category: CommandCategory,
        theme: &Theme,
    ) -> impl records_framework::core::composition::Mount<Output = (WidgetHandle<Toolbar>, BandControls)> + use<> {
        let axis = if category.0 == 0 { Axis::Horizontal } else { Axis::Vertical };
        let spacing = theme.spacing.s;
        let caption_gap = theme.spacing.xs;
        let caption_params = if axis == Axis::Vertical {
            FlexParams::fixed(2.0 * theme.geometry.button.height)
        } else {
            FlexParams::default()
        };
        let inspection = self.values.inspection.writer();
        let mut combo = ComboBox::simple(vec!["Summary".into(), "Full".into()]);
        combo.set_text_input_enabled(false);
        let (option, caption) = match self.inspection_detail {
            InspectionDetail::Summary => (0, "Summary"),
            InspectionDetail::Full => (1, "Full"),
        };
        combo
            .set_display_selection(Some(OptionId::from_raw(option)), caption.into())
            .expect("authored inspection option");
        combo.set_on_committed(move |value| {
            if let CommittedValue::ExistingOption(id) = value {
                inspection.set(if *id == OptionId::from_raw(1) { InspectionDetail::Full } else { InspectionDetail::Summary });
            }
        });
        let (related, _) = dropdown_menu_handle();
        toolbar(
            Toolbar::new()
                .with_axis(axis)
                .with_cross_alignment(if axis == Axis::Vertical { Alignment::Start } else { Alignment::Center })
                .with_overflow(ToolbarOverflow::Scroll)
                .with_padding(EdgeInsets::all(caption_gap))
                .with_group_spacing(spacing),
            build(move |scope| {
                let group_layout = || {
                    if axis == Axis::Horizontal {
                        Flex::column().with_spacing(caption_gap).with_align_items(Alignment::Start)
                    } else {
                        Flex::row().with_spacing(spacing).with_align_items(Alignment::Center)
                    }
                };
                let (record_group, (((), (apply, close, details)),)) = scope.mount(
                    toolbar_group(
                        ToolbarGroup::with_axis(Axis::Horizontal),
                        (flex(
                            group_layout(),
                            (
                                widget(Label::new("Record")).with_flex(caption_params),
                                flex(
                                    Flex::row().with_spacing(spacing).with_align_items(Alignment::Center),
                                    (
                                        widget(Button::with_text("Apply draft")).capture(),
                                        widget(
                                            Button::with_text("Close current")
                                                .with_toolbar_chrome(ToolbarButtonTone::Neutral)
                                                .with_focus_cue_modality(records_framework::core::appearance::FocusCueModality::KeyboardOnly)
                                                .try_with_presentation(ButtonPresentation::Text)
                                                .expect("standalone Close"),
                                        )
                                        .capture(),
                                        widget(
                                            Button::with_text("Group details")
                                                .with_toolbar_chrome(ToolbarButtonTone::Neutral)
                                                .with_focus_cue_modality(records_framework::core::appearance::FocusCueModality::KeyboardOnly),
                                        )
                                        .capture(),
                                    ),
                                ),
                            ),
                        ),),
                    )
                    .capture(),
                )?;
                let (options_group, (((), ((), inspection, (split_apply, related))),)) = scope.mount(
                    toolbar_group(
                        ToolbarGroup::with_axis(Axis::Horizontal).with_boundary(ToolbarGroupBoundary::Divider),
                        (flex(
                            group_layout(),
                            (
                                widget(Label::new("Options")).with_flex(caption_params),
                                flex(
                                    Flex::row().with_spacing(spacing).with_align_items(Alignment::Center),
                                    (
                                        widget(Label::new("Inspection detail")),
                                        widget(combo).capture(),
                                        flex(
                                            Flex::row().with_spacing(caption_gap).with_align_items(Alignment::Center),
                                            (
                                                widget(
                                                    Button::with_text("Apply draft")
                                                        .with_toolbar_chrome(ToolbarButtonTone::Neutral)
                                                        .with_focus_cue_modality(records_framework::core::appearance::FocusCueModality::KeyboardOnly)
                                                        .try_with_presentation(ButtonPresentation::Text)
                                                        .expect("standalone split default"),
                                                )
                                                .capture(),
                                                widget(DropdownMenu::new(related, "Related actions")).capture(),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),),
                    )
                    .capture(),
                )?;
                Ok(BandControls {
                    record_group,
                    options_group,
                    apply,
                    close,
                    details,
                    inspection,
                    split_apply,
                    related,
                })
            }),
        )
        .with_flex(FlexParams::flexible(1.0))
        .capture()
    }

    fn enroll_band(
        tree: &mut WidgetTree,
        app: &mut records_framework::core::app::AppContext,
        provider: &ActionProviderId,
        band: &BandControls,
        category: CommandCategory,
        details: &DetailsRequests,
    ) {
        for handle in [&band.apply, &band.split_apply] {
            app.bind_action_button_handle(tree, handle, Self::current_exposure(provider, APPLY_DRAFT))
                .expect("new Apply mount enrolled once");
        }
        app.bind_action_button_handle(tree, &band.close, Self::current_exposure(provider, CLOSE))
            .expect("new current Close enrolled once");
        app.set_action_dropdown_bindings_handle(
            tree,
            &band.related,
            vec![Self::menu_item(1, "Close current")],
            vec![(1, Self::current_exposure(provider, CLOSE))],
        )
        .expect("new independent Related menu enrolled once");
        let requests = details.clone();
        let anchor = band.details.clone();
        tree.update_widget(&band.details, |button, _| {
            button.on_click = Some(Box::new(move || {
                *requests.borrow_mut() = Some(DetailsIntent {
                    category,
                    anchor: anchor.clone(),
                })
            }));
        })
        .expect("opening intent captures this exact ordinary anchor once");
    }

    fn document_close() -> Button {
        Button::with_text("Close record")
            .try_with_presentation(ButtonPresentation::Icon)
            .expect("named standalone Close")
            .with_inline_chrome()
    }

    fn initialize(&mut self, tree: &mut WidgetTree, app: &mut records_framework::core::app::AppContext, provider: ActionProviderId) {
        let mut bar = TabBar::new(self.document_sink.clone()).with_reorder_sink(self.reorder_sink.clone());
        bar.set_entries(self.entries());
        bar.set_active_tab(self.active.map(|id| TabId(id.0)));
        let close_buttons = self.records.iter().map(|record| (TabId(record.id.0), Self::document_close())).collect();
        let documents = document_tabs(bar, close_buttons).expect("authored Close membership");
        let add = self.values.command.writer();
        let reopen = self.values.command.writer();
        let theme = self.values.command.writer();
        let mut category = TabBar::new(self.category_sink.clone());
        category.set_entries(TabEntries::try_new(vec![TabEntry::new(TabId(0), "Edit"), TabEntry::new(TabId(1), "Inspect")]).expect("command categories"));
        category.set_active_tab(Some(TabId(self.command_category.0 as u32)));
        let band = self.command_band(self.command_category, &app.theme);
        let band_extent = Self::band_extent(&app.theme);
        let spacing = app.theme.spacing.s;
        let padding = app.theme.spacing.xs;
        let (pinned_items, _) = self.pinned_settings.groups(&self.pinned_settings.preferences);
        let (status_start, status_end) = self.status_settings.groups(&self.status_settings.preferences);
        let bar_content = BarContent {
            values: &self.values,
            palette: self.palette_category,
            tool: self.tool_mode,
            status: self.status_text(),
            inspection: self.inspection_text(),
            spacing,
        };
        let (application, _) = dropdown_menu_handle();
        let (preset_menu, preset_sink) = dropdown_menu_handle();
        let (preset_rows, preset_intents) = self.presets.menu();
        let mut preset_menu = DropdownMenu::new(preset_menu, "Presets");
        preset_menu.set_actions(preset_rows);
        let preset_name = self.presets.active_label();
        let pane = self.presets.active().arrangement.pane;
        let work_recipe = self.work_area_content(pane, &app.theme);
        let owner_root = self.root.as_ref().expect("mounted owner").clone();
        let root = tree.resolve_widget(self.root.as_ref().expect("mounted owner")).expect("live workspace owner");
        let (layout, mounted) = mount(
            tree,
            root,
            flex(
                Flex::column().with_spacing(spacing).with_align_items(Alignment::Stretch),
                build(move |scope| {
                    let (
                        header,
                        (application, (), (), (pinned_root, ((pinned_strip, ((), pinned_items)), pinned_customization)), (), (preset_label, preset_menu)),
                    ) = scope.mount(
                        flex(
                            Flex::row()
                                .with_spacing(spacing)
                                .with_padding(EdgeInsets::all(spacing))
                                .with_align_items(Alignment::Center)
                                .with_wrap(),
                            (
                                widget(DropdownMenu::new(application, "Application"))
                                    .with_flex(FlexParams::fixed(120.0))
                                    .capture(),
                                widget(Button::with_text("Add").on_click(move || add.set(Command::Add))),
                                widget(Button::with_text("Reopen").on_click(move || reopen.set(Command::Reopen))),
                                flex(
                                    Flex::row().with_spacing(spacing).with_align_items(Alignment::Center),
                                    (
                                        toolbar(
                                            Toolbar::new()
                                                .with_axis(Axis::Horizontal)
                                                .with_padding(EdgeInsets::all(padding))
                                                .with_group_spacing(spacing),
                                            (
                                                widget(Label::new("Pinned")),
                                                bar_items(Flex::row().with_spacing(spacing).with_align_items(Alignment::Center), pinned_items, |id, scope| {
                                                    bar_content.mount(id, scope)
                                                })
                                                .expect("authored pins"),
                                            ),
                                        )
                                        .capture(),
                                        bar_customization("Customize pinned commands"),
                                    ),
                                )
                                .capture(),
                                widget(Button::with_text("Light / Dark").on_click(move || theme.set(Command::Theme))),
                                flex(
                                    Flex::row().with_spacing(spacing).with_align_items(Alignment::Center),
                                    (widget(Label::new(preset_name)).capture(), widget(preset_menu).with_flex(FlexParams::fixed(96.0)).capture()),
                                ),
                            ),
                        )
                        .capture(),
                    )?;
                    let (form_slot, ()) = scope.mount(flex(Flex::column().with_align_items(Alignment::Stretch), ()).capture())?;
                    let (deck, (category, (band_slot, (band_toolbar, band_controls)))) = scope.mount(
                        flex(
                            Flex::column().with_spacing(0.0).with_align_items(Alignment::Stretch),
                            build(move |scope| {
                                let category = scope.mount(widget(category).capture())?;
                                let band = scope.mount(
                                    flex(Flex::column().with_align_items(Alignment::Stretch), build(move |scope| scope.mount(band)))
                                        .with_flex(FlexParams::fixed(band_extent))
                                        .capture(),
                                )?;
                                Ok((category, band))
                            }),
                        )
                        .capture(),
                    )?;
                    let documents = scope.mount(documents)?;
                    let (split_slot, ()) = scope.mount(
                        flex(Flex::column().with_align_items(Alignment::Stretch), ())
                            .with_flex(FlexParams::flexible(1.0))
                            .capture(),
                    )?;
                    let status = scope.mount(
                        StatusBar::new(
                            bar_items(Flex::row().with_spacing(spacing).with_align_items(Alignment::Center), status_start, |id, scope| {
                                bar_content.mount(id, scope)
                            })
                            .expect("authored status entries"),
                            bar_items(Flex::row().with_spacing(spacing).with_align_items(Alignment::Center), status_end, |id, scope| {
                                bar_content.mount(id, scope)
                            })
                            .expect("authored status end"),
                        )
                        .with_spacing(spacing)
                        .with_padding(EdgeInsets::all(padding))
                        .with_customization(bar_customization("Customize status")),
                    )?;
                    Ok((
                        documents,
                        split_slot,
                        form_slot,
                        preset_label,
                        preset_menu,
                        category,
                        band_slot,
                        CommandBand {
                            toolbar:  band_toolbar,
                            controls: band_controls,
                        },
                        WorkspaceBar {
                            root:          pinned_root,
                            strip:         pinned_strip,
                            start:         pinned_items,
                            end:           None,
                            customization: pinned_customization,
                            occurrence:    None,
                        },
                        WorkspaceBar {
                            root:          status.root,
                            strip:         status.strip,
                            start:         status.start,
                            end:           Some(status.end),
                            customization: status.customization.0,
                            occurrence:    None,
                        },
                        application,
                        header,
                        deck,
                    ))
                }),
            )
            .with_flex(FlexParams::flexible(1.0))
            .capture(),
        )
        .expect("ordinary retained records composition");
        let (documents, split_slot, form_slot, preset_label, preset_menu, category, band_slot, band, pinned_bar, status_bar, application, header, deck) =
            mounted;
        let work_area = Self::stage_work_area(tree, &split_slot, &split_slot, pane, work_recipe).expect("authored initial working area");
        let WorkArea {
            branch: split_branch,
            content:
                WorkAreaContent {
                    split,
                    views,
                    body,
                    slot,
                    editor,
                    input,
                    inspector,
                },
        } = work_area;
        let switcher = MountedSwitcher::new(
            preset_menu,
            preset_label,
            form_slot,
            preset_sink,
            preset_intents,
            WorkspaceTarget {
                root:     owner_root,
                slot:     split_slot.clone(),
                provider: provider.clone(),
            },
        );
        let mounted = Mounted {
            header,
            deck,
            documents,
            split_slot,
            split_branch,
            split,
            views,
            body,
            slot,
            editor,
            input,
            inspector,
            switcher,
            layout,
            category,
            band_slot,
            band,
            pinned_bar,
            status_bar,
            application,
        };
        for record in &self.records {
            let handle = mounted.documents.close_handle(TabId(record.id.0)).expect("declared Close");
            app.bind_action_button_handle(
                tree,
                &handle,
                ActionExposure::new(CLOSE.request(()), ActionTarget::explicit(provider.clone(), ActionSubject::new(record.id))),
            )
            .expect("new Close enrolled once before publication");
        }
        Self::enroll_band(tree, app, &provider, &mounted.band.controls, self.command_category, &self.details_intent);
        mounted.pinned_bar.enroll(tree, app, &provider);
        mounted.status_bar.enroll(tree, app, &provider);
        app.set_action_dropdown_bindings_handle(
            tree,
            &mounted.application,
            vec![Self::menu_item(1, "Apply draft"), Self::menu_item(2, "Close current")],
            vec![
                (1, Self::current_exposure(&provider, APPLY_DRAFT)),
                (2, Self::current_exposure(&provider, CLOSE)),
            ],
        )
        .expect("ordinary Application subset enrolled once");
        let mut menu = MenuModel::new();
        menu.add_title("Record", vec![Self::menu_item(1, "Apply draft"), Self::menu_item(2, "Close current")]);
        menu.bind_action(1, Self::current_exposure(&provider, APPLY_DRAFT))
            .expect("main Apply enrollment");
        menu.bind_action(2, Self::current_exposure(&provider, CLOSE)).expect("main Close enrollment");
        app.set_menu_model(menu);
        self.provider = Some(provider);
        self.mounted = Some(mounted);
        self.tabs_dirty = false;
    }

    /// A body can already be dismissed while its last producer value still
    /// awaits settlement. Its captured category survives that tree retirement.
    fn drain_group_note(&mut self, cx: &ScreenContext<'_>) {
        if let Some(body) = &mut self.group_details {
            let mut note = None;
            body.form.bind(cx, |values| note = values.take(&body.note).expect("captured note form owner"));
            if let Some(note) = note {
                if self.group_notes[body.category.0] != note {
                    self.group_notes[body.category.0] = note;
                    self.readout_dirty = true;
                }
            }
            if matches!(body.handle.status(), PopoverStatus::Closed(_)) {
                self.group_details = None;
            }
        }
    }

    /// Direct typed actions drain only values belonging to their record
    /// boundary. Other pending commands stay with the ordinary owner reducer.
    fn drain_record_values(&mut self, cx: &ScreenContext<'_>) {
        self.drain_group_note(cx);
        let mut draft = None;
        self.values.form.bind(cx, |values| {
            draft = values.take(&self.values.draft).expect("draft form owner");
        });
        if let Some(draft) = draft {
            if let Some(record) = self.records.iter_mut().find(|record| Some(record.id) == self.active) {
                if record.draft != draft {
                    let was_dirty = record.dirty();
                    record.draft = draft;
                    self.actions_dirty |= was_dirty != record.dirty();
                    self.tabs_dirty = true;
                    self.readout_dirty = true;
                }
            }
        }
    }

    fn drain(&mut self, cx: &ScreenContext<'_>) -> (Option<Command>, Option<CommandCategory>) {
        self.drain_record_values(cx);
        let mut batch = (None, None, None, None, None);
        self.values.form.bind(cx, |values| {
            batch.0 = values.take(&self.values.command).expect("command form owner");
            batch.1 = values.take(&self.values.commands).expect("category form owner");
            batch.2 = values.take(&self.values.palette).expect("palette form owner");
            batch.3 = values.take(&self.values.tool).expect("tool form owner");
            batch.4 = values.take(&self.values.inspection).expect("inspection form owner");
        });
        if let Some(value) = batch.2 {
            self.palette_category = value;
            self.readout_dirty = true;
        }
        if let Some(value) = batch.3 {
            self.tool_mode = value;
            self.readout_dirty = true;
        }
        if let Some(value) = batch.4 {
            if self.inspection_detail != value {
                self.inspection_detail = value;
                self.readout_dirty = true;
            }
        }
        (batch.0, self.category_sink.take().map(|id| CommandCategory(id.0 as usize)).or(batch.1))
    }

    fn select_category(&mut self, category: CommandCategory, cx: &mut ScreenContext<'_>) {
        if category.0 > 1 || self.command_category == category {
            return;
        }
        let recipe = self.command_band(category, &cx.app.theme);
        if let Some(mounted) = &mut self.mounted {
            let Some(tree) = cx.tree.as_deref_mut() else {
                return;
            };
            match replace_single_child(tree, &mounted.deck, &mounted.band_slot, &mounted.band.toolbar, recipe) {
                Ok((toolbar, controls)) => {
                    Self::enroll_band(tree, cx.app, self.provider.as_ref().expect("current provider"), &controls, category, &self.details_intent);
                    mounted.band = CommandBand { toolbar, controls };
                    tree.update_widget(&mounted.category, |bar, effects| {
                        bar.set_active_tab(Some(TabId(category.0 as u32)));
                        effects.invalidate_paint();
                    })
                    .expect("application owns the admitted category selection");
                }
                Err(error) => {
                    self.notice = format!("Category change refused: {error}");
                    self.readout_dirty = true;
                    tree.update_widget(&mounted.category, |bar, effects| {
                        bar.set_active_tab(Some(TabId(self.command_category.0 as u32)));
                        effects.invalidate_paint();
                    })
                    .expect("retained category projection");
                    return;
                }
            }
        }
        self.details_intent.borrow_mut().take(); // It cannot target the replacement anchor.
        self.command_category = category;
        self.readout_dirty = true;
    }

    fn publish_actions(&mut self, cx: &mut ScreenContext<'_>) {
        if std::mem::take(&mut self.actions_dirty) {
            cx.invalidate_actions();
        }
    }

    fn select_record(&mut self, id: RecordId) {
        if self.active != Some(id) && self.records.iter().any(|record| record.id == id) {
            self.active = Some(id);
            self.tabs_dirty = true;
            self.content_dirty = true;
            self.readout_dirty = true;
            self.actions_dirty = true;
        }
    }

    fn reorder_records(&mut self, request: TabReorderRequest) {
        if !self.records.iter().map(|record| TabId(record.id.0)).eq(request.order.iter().copied()) || request.before == Some(request.dragged) {
            return;
        }
        let Some(from) = self.records.iter().position(|record| TabId(record.id.0) == request.dragged) else {
            return;
        };
        let to = match request.before {
            Some(id) => match self.records.iter().position(|record| TabId(record.id.0) == id) {
                Some(index) => index,
                None => return,
            },
            None => self.records.len(),
        };
        if to == from || to == from + 1 {
            return;
        }
        let record = self.records.remove(from);
        self.records.insert(if to > from { to - 1 } else { to }, record);
        self.tabs_dirty = true;
        self.readout_dirty = true;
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
        self.actions_dirty = true;
        true
    }

    fn status_text(&self) -> String {
        format!(
            "{} · Record: {} · View: {} · Commands: {} · Palette: {} · Tool: {}",
            self.notice,
            self.active.map_or_else(|| "none".into(), |id| id.0.to_string()),
            self.active_record().map_or_else(|| "none".into(), |record| record.view.0.to_string()),
            self.command_category.0,
            self.palette_category.0,
            self.tool_mode.0,
        )
    }

    fn inspection_text(&self) -> String {
        let inspection = match (self.active_record(), self.inspection_detail) {
            (None, _) => "No active record".into(),
            (Some(record), InspectionDetail::Summary) => record.caption.clone(),
            (Some(record), InspectionDetail::Full) => {
                format!("{} · {} · {}", record.caption, VIEWS[record.view.0 as usize], if record.dirty() { "dirty" } else { "clean" })
            }
        };
        format!("Inspection: {inspection}")
    }

    fn settle_bars(&mut self, cx: &mut ScreenContext<'_>) {
        if self
            .mounted
            .as_ref()
            .is_none_or(|mounted| !mounted.status_bar.needs_settlement() && !mounted.pinned_bar.needs_settlement())
        {
            return;
        }
        let Some(tree) = cx.tree.as_deref_mut() else { return };
        let content = BarContent {
            values:     &self.values,
            palette:    self.palette_category,
            tool:       self.tool_mode,
            status:     self.status_text(),
            inspection: self.inspection_text(),
            spacing:    cx.app.theme.spacing.s,
        };
        let mounted = self.mounted.as_mut().expect("mounted customization bars");
        let provider = self.provider.as_ref().expect("current action provider");
        mounted.status_bar.settle(tree, cx.app, provider, &mut self.status_settings, &content);
        mounted.pinned_bar.settle(tree, cx.app, provider, &mut self.pinned_settings, &content);
    }

    fn project(&mut self, cx: &mut ScreenContext<'_>) {
        let entries = self.tabs_dirty.then(|| self.entries());
        let editor = self.content_dirty.then(|| self.editor());
        let readouts = self.readout_dirty.then(|| (self.status_text(), self.inspection_text()));
        let inspector = self.readout_dirty.then(|| self.inspector_texts());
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
                .map(|id| (*id, Self::document_close()))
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
            (mounted.editor, mounted.input) =
                replace_single_child(tree, &mounted.body, &mounted.slot, &mounted.editor, editor).expect("checked editor replacement");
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
        if let Some((status, inspection)) = readouts {
            let (record, detail, state) = inspector.expect("current inspector projection");
            tree.set_label_text(&mounted.inspector.record, record).expect("retained inspector record");
            tree.set_label_text(&mounted.inspector.detail, detail).expect("retained inspector detail");
            tree.set_label_text(&mounted.inspector.state, state).expect("retained inspector state");
            if let Some(WorkspaceBarItem::Readout(handle)) = mounted.status_bar.item(INSPECTION) {
                tree.set_label_text(handle, inspection).expect("retained inspection readout");
            }
            if let Some(WorkspaceBarItem::Readout(handle)) = mounted.status_bar.item(STATUS_READOUT) {
                tree.set_label_text(handle, status).expect("retained required status readout");
            }
            tracing::info!(target: "records_workspace", active = ?self.active, records = ?self.records, command = ?self.command_category, palette = ?self.palette_category, tool = ?self.tool_mode, inspection = ?self.inspection_detail, notes = ?self.group_notes, notice = %self.notice, "records workspace settled");
            self.readout_dirty = false;
        }
    }
}

impl Screen for RecordsWorkspace {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.root = Some(
            cx.mount(flex(Flex::column().with_align_items(Alignment::Stretch), ()).capture())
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
        let apply = request.id() == APPLY_DRAFT.id();
        if !apply && request.id() != CLOSE.id() {
            return ActionClaim::Absent;
        }
        if (apply && APPLY_DRAFT.arguments(request).is_none()) || (!apply && CLOSE.arguments(request).is_none()) {
            return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
        }
        let id = match subject {
            Some(subject) => match subject.value::<RecordId>() {
                Some(id) => *id,
                None => return ActionClaim::Rejected(ActionRefusal::InvalidRequest),
            },
            None => match self.active {
                Some(id) => id,
                None => return ActionClaim::Rejected(ActionRefusal::BlockedContext),
            },
        };
        let Some(record) = self.records.iter().find(|record| record.id == id) else {
            return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
        };
        if apply && self.active != Some(id) {
            return ActionClaim::Rejected(ActionRefusal::BlockedContext);
        }
        ActionClaim::present(
            ActionSubject::new(id),
            if apply && !record.dirty() {
                ActionFacts::disabled(Some("No unsaved changes".into()))
            } else {
                ActionFacts::enabled()
            },
        )
    }
    fn execute_action(&mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        self.drain_record_values(cx);
        // Direct typed invocation may execute before the Screen reducer.
        // Preserve the displayed record's view before an active Close.
        if let Some(id) = self.view_sink.take() {
            self.select_view(ViewId(id.0));
        }
        let rejection = match self.evaluate_action(request, Some(subject)) {
            ActionClaim::Absent => Some(ActionRefusal::Absent),
            ActionClaim::Rejected(reason) => Some(reason),
            ActionClaim::Present { facts, .. } => match facts.availability {
                records_framework::runtime::actions::ActionAvailability::Enabled => None,
                records_framework::runtime::actions::ActionAvailability::Disabled(reason) => Some(ActionRefusal::Disabled(reason)),
                records_framework::runtime::actions::ActionAvailability::Hidden => Some(ActionRefusal::Hidden),
            },
        };
        if let Some(reason) = rejection {
            self.project(cx);
            self.publish_actions(cx);
            return ActionOutcome::Rejected(reason);
        }
        let id = *subject.value::<RecordId>().expect("qualified concrete subject");
        let handled = if request.id() == APPLY_DRAFT.id() {
            let record = self.records.iter_mut().find(|record| record.id == id).expect("revalidated active record");
            record.committed.clone_from(&record.draft);
            self.notice = format!("Applied draft to {}", record.caption);
            self.tabs_dirty = true;
            self.content_dirty = true;
            self.readout_dirty = true;
            self.actions_dirty = true;
            true
        } else {
            self.close(id)
        };
        self.project(cx);
        self.publish_actions(cx);
        if handled {
            ActionOutcome::Handled
        } else {
            ActionOutcome::Rejected(ActionRefusal::Disabled(Some(self.notice.clone())))
        }
    }
    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let (command, category) = self.drain(cx);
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
        if let Some(request) = self.reorder_sink.take() {
            self.reorder_records(request);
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
                self.actions_dirty = true;
            }
            Some(Command::Reopen) => {
                if let Some(record) = self.closed.pop() {
                    self.records.push(record);
                    self.tabs_dirty = true;
                    self.readout_dirty = true;
                    self.actions_dirty = true;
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
        if let Some(category) = category {
            self.select_category(category, cx);
        }
        self.settle_bars(cx);
        self.project(cx);
        self.settle_presets(cx);
        self.publish_actions(cx);
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        if let Some(mounted) = &mut self.mounted {
            mounted.status_bar.open_requested(tree, &self.status_settings);
            mounted.pinned_bar.open_requested(tree, &self.pinned_settings);
        }
        // A closed body is retained until flush drains its final value.
        let Some(intent) = self.details_intent.borrow_mut().take() else {
            return;
        };
        if self.group_details.is_some() || intent.category != self.command_category {
            return;
        }
        let Some(mounted) = &self.mounted else {
            return;
        };
        if !tree
            .resolve_widget(&intent.anchor)
            .is_ok_and(|node| tree.resolve_widget(&mounted.band.controls.details) == Ok(node))
        {
            return;
        }
        let form = FormBinder::new();
        let note: ValueSlot<String> = form.slot();
        let writer = note.writer();
        let mut input = TextField::new().with_text(&self.group_notes[intent.category.0]);
        input.set_on_change(move |text| writer.set(text.to_owned()));
        let category = if intent.category.0 == 0 { "Edit" } else { "Inspect" };
        let body = flex(
            Flex::row().with_align_items(Alignment::Start),
            (panel(flex(
                Flex::column().with_spacing(8.0).with_align_items(Alignment::Stretch),
                (
                    widget(Label::new(format!("{category} — Group note"))),
                    widget(input).with_flex(FlexParams::fixed(34.0)),
                    widget(Label::new("Saved in this category")),
                ),
            ))
            .with_theme_border()
            .with_flex(FlexParams {
                grow:   0.0,
                shrink: 1.0,
                basis:  320.0,
            }),),
        );
        match open_popover(tree, &intent.anchor, body) {
            Ok((handle, _)) => {
                self.group_details = Some(GroupDetails {
                    handle,
                    form,
                    note,
                    category: intent.category,
                });
                tracing::info!(target: "records_workspace", category, "Group details opened");
            }
            Err(error) => {
                self.notice = format!("Group details refused: {error}");
                self.readout_dirty = true;
            }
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
            .with_size(1100.0, 850.0)
            .with_theme(Theme::light_with_density(DensityMode::Regular)),
    )
    .run(RecordsWorkspace::new());
}

#[cfg(test)]
#[path = "records_workspace/tests.rs"]
pub(crate) mod tests;
