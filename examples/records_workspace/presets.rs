//! Application-owned arrangements and the retained Records Workspace replay.
use super::*;
use records_framework::{
    core::{
        composition::{reconcile_bar_items_with, remove_mounted_flex, split_pane, try_mount_flex_under},
        event::WindowId,
        widget_tree::WidgetAccessError,
    },
    model::dropdown_menu::SelectionSink,
    widgets::{
        panel::Panel,
        split_pane::{SplitPane, SplitPaneDividerVisibility, SplitPaneInteractionPolicy, SplitPanePlacement, SplitPaneRatios, SplitPaneSide},
    },
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PresetId(pub(crate) u32);
pub(crate) const DEFAULT_PRESET: PresetId = PresetId(8);
pub(crate) const COMPACT_PRESET: PresetId = PresetId(9);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PaneKey {
    Inspector,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BarKey {
    Status,
    Pinned,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PanePreference {
    pub placement: SplitPanePlacement,
    pub ratios: SplitPaneRatios,
}

impl PanePreference {
    pub(crate) fn new(placement: SplitPanePlacement, horizontal: f32, vertical: f32) -> Result<Self, PresetError> {
        let ratios = SplitPaneRatios::new(horizontal, vertical).ok_or(PresetError::InvalidRatios)?;
        Ok(Self { placement, ratios })
    }
}

// INV-HAL423-DECLARATIVE-VALUE. Required keys are explicit fields after
// construction. No mounted identity or record state belongs to this value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Arrangement {
    pub pane: PanePreference,
    pub status: BarPreferences,
    pub pinned: BarPreferences,
}

impl Arrangement {
    pub(crate) fn new(
        panes: impl IntoIterator<Item = (PaneKey, PanePreference)>,
        bars: impl IntoIterator<Item = (BarKey, BarPreferences)>,
    ) -> Result<Self, PresetError> {
        let mut pane = None;
        let mut status = None;
        let mut pinned = None;
        for (PaneKey::Inspector, preference) in panes {
            if pane.replace(preference).is_some() {
                return Err(PresetError::InvalidInventory);
            }
        }
        for (key, preference) in bars {
            let slot = match key {
                BarKey::Status => &mut status,
                BarKey::Pinned => &mut pinned,
            };
            if slot.replace(preference).is_some() {
                return Err(PresetError::InvalidInventory);
            }
        }
        Ok(Self {
            pane: pane.ok_or(PresetError::InvalidInventory)?,
            status: status.ok_or(PresetError::InvalidInventory)?,
            pinned: pinned.ok_or(PresetError::InvalidInventory)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WorkspacePreset {
    pub id: PresetId,
    pub name: String,
    pub arrangement: Arrangement,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum PresetError {
    #[error("A pane ratio must be finite and between 0 and 1")]
    InvalidRatios,
    #[error("The arrangement must contain exactly one inspector and both bars")]
    InvalidInventory,
    #[error("Enter a name for this arrangement")]
    EmptyName,
    #[error("That name is already saved. Choose another name")]
    NameConflict,
    #[error("The preset is no longer offered")]
    UnknownPreset,
    #[error("No more preset identities are available")]
    IdentityExhausted,
    #[error("The original working area is no longer available")]
    StaleTarget,
    #[error("Finish resizing the inspector before applying this preset")]
    ActiveResize,
    #[error("Finish editing the current draft before replacing its pane")]
    DraftUnavailable,
    #[error(transparent)]
    Bar(#[from] BarCustomizationError),
    #[error(transparent)]
    Access(#[from] WidgetAccessError),
}

pub(super) struct PresetBook {
    pub(super) saved: Vec<WorkspacePreset>,
    active: PresetId,
    next_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PresetIntent {
    Apply(PresetId),
    Capture,
    RestoreDefault,
    Place(SplitPaneSide),
    Collapse(bool),
}

impl PresetBook {
    pub(super) fn new() -> Self {
        let authored = |side, horizontal, status, pinned| {
            Arrangement::new(
                [(PaneKey::Inspector, PanePreference::new(SplitPanePlacement { side, collapsed: false }, horizontal, 0.65).expect("authored ratio"))],
                [(BarKey::Status, status), (BarKey::Pinned, pinned)],
            )
            .expect("authored inventory")
        };
        let default = WorkspacePreset {
            id: DEFAULT_PRESET,
            name: "Default".into(),
            arrangement: authored(SplitPaneSide::Right, 0.72, BarPreferences::default(), BarPreferences::default()),
        };
        let compact = WorkspacePreset {
            id: COMPACT_PRESET,
            name: "Compact".into(),
            arrangement: authored(
                SplitPaneSide::Left,
                0.70,
                BarPreferences::new(BTreeMap::from([(PALETTE, false)])),
                BarPreferences::new(BTreeMap::from([(PIN_CLOSE, true)])),
            ),
        };
        Self {
            saved: vec![default, compact],
            active: DEFAULT_PRESET,
            next_id: 10,
        }
    }

    pub(super) fn get(&self, id: PresetId) -> Result<&WorkspacePreset, PresetError> {
        self.saved.iter().find(|preset| preset.id == id).ok_or(PresetError::UnknownPreset)
    }

    pub(super) fn active(&self) -> &WorkspacePreset {
        self.get(self.active).expect("accepted preset identity")
    }

    pub(super) fn active_label(&self) -> String {
        format!("Workspace: {}", self.active().name)
    }

    // INV-HAL423-SAVED-INDEPENDENCE: capture only adds a new value.
    pub(super) fn capture(&mut self, name: &str, arrangement: Arrangement) -> Result<PresetId, PresetError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(PresetError::EmptyName);
        }
        if self.saved.iter().any(|preset| preset.name == name) {
            return Err(PresetError::NameConflict);
        }
        let id = PresetId(self.next_id);
        self.next_id = self.next_id.checked_add(1).ok_or(PresetError::IdentityExhausted)?;
        self.saved.push(WorkspacePreset {
            id,
            name: name.into(),
            arrangement,
        });
        Ok(id)
    }

    pub(super) fn menu(&self) -> (Vec<MenuItem>, BTreeMap<u32, PresetIntent>) {
        let mut items = Vec::new();
        let mut intents = BTreeMap::new();
        for preset in &self.saved {
            items.push(RecordsWorkspace::menu_item(preset.id.0, &preset.name));
            intents.insert(preset.id.0, PresetIntent::Apply(preset.id));
        }
        items.push(MenuItem::Separator);
        for (id, label, intent) in [
            (1, "Capture current…", PresetIntent::Capture),
            (2, "Restore Default", PresetIntent::RestoreDefault),
        ] {
            items.push(RecordsWorkspace::menu_item(id, label));
            intents.insert(id, intent);
        }
        items.push(MenuItem::Separator);
        for (id, label, intent) in [
            (3, "Inspector left", PresetIntent::Place(SplitPaneSide::Left)),
            (4, "Inspector right", PresetIntent::Place(SplitPaneSide::Right)),
            (5, "Inspector bottom", PresetIntent::Place(SplitPaneSide::Bottom)),
            (6, "Collapse inspector", PresetIntent::Collapse(true)),
            (7, "Expand inspector", PresetIntent::Collapse(false)),
        ] {
            items.push(RecordsWorkspace::menu_item(id, label));
            intents.insert(id, intent);
        }
        (items, intents)
    }
}

// Qualification belongs to the actual mount/provider, separately from presets.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct WorkspaceTarget {
    pub(super) root: WidgetHandle<Flex>,
    pub(super) slot: WidgetHandle<Flex>,
    pub(super) provider: ActionProviderId,
}

pub(super) struct WorkArea {
    pub(super) branch: WidgetHandle<Flex>,
    pub(super) content: WorkAreaContent,
}

pub(super) struct WorkAreaContent {
    pub(super) split: WidgetHandle<SplitPane>,
    pub(super) body: WidgetHandle<Flex>,
    pub(super) views: MountedDocumentTabs,
    pub(super) slot: WidgetHandle<Flex>,
    pub(super) editor: WidgetHandle<Flex>,
    pub(super) input: Option<WidgetHandle<TextField>>,
    pub(super) inspector: InspectorControls,
}

pub(super) struct InspectorControls {
    pub(super) root: WidgetHandle<Panel>,
    pub(super) record: WidgetHandle<Label>,
    pub(super) detail: WidgetHandle<Label>,
    pub(super) state: WidgetHandle<Label>,
}

pub(super) struct MountedSwitcher {
    pub(super) menu: WidgetHandle<DropdownMenu>,
    pub(super) label: WidgetHandle<Label>,
    form_slot: WidgetHandle<Flex>,
    sink: SelectionSink,
    pub(super) intents: BTreeMap<u32, PresetIntent>,
    pub(super) target: WorkspaceTarget,
    pub(super) form: Option<CaptureForm>,
}

impl MountedSwitcher {
    pub(super) fn new(
        menu: WidgetHandle<DropdownMenu>,
        label: WidgetHandle<Label>,
        form_slot: WidgetHandle<Flex>,
        sink: SelectionSink,
        intents: BTreeMap<u32, PresetIntent>,
        target: WorkspaceTarget,
    ) -> Self {
        Self {
            menu,
            label,
            form_slot,
            sink,
            intents,
            target,
            form: None,
        }
    }

    fn refresh(&mut self, tree: &mut WidgetTree, book: &PresetBook) {
        let (items, intents) = book.menu();
        tree.update_widget(&self.menu, |menu, effects| {
            menu.set_actions(items);
            effects.invalidate_layout();
        })
        .expect("qualified current preset menu");
        self.intents = intents;
    }
}

#[derive(Clone, Copy)]
enum CaptureCommand {
    Save,
    Cancel,
}

pub(super) struct CaptureForm {
    pub(super) root: WidgetHandle<Flex>,
    pub(super) input: WidgetHandle<TextField>,
    pub(super) capture: WidgetHandle<Button>,
    pub(super) cancel: WidgetHandle<Button>,
    pub(super) message: WidgetHandle<Label>,
    target: WorkspaceTarget,
    origin: WidgetHandle<DropdownMenu>,
    form: FormBinder,
    name: ValueSlot<String>,
    command: ValueSlot<CaptureCommand>,
    entered: String,
}

impl CaptureForm {
    fn mount(tree: &mut WidgetTree, switcher: &MountedSwitcher, spacing: f32) -> Result<Self, BarCustomizationError> {
        let form = FormBinder::new();
        let name: ValueSlot<String> = form.slot();
        let command = form.slot();
        let name_writer = name.writer();
        let save = command.writer();
        let cancel = command.writer();
        let mut input = TextField::new();
        input.set_on_change(move |text| name_writer.set(text.to_owned()));
        let (root, input, capture, cancel, message) =
            try_mount_flex_under(tree, &switcher.form_slot, Flex::column().with_spacing(spacing).with_align_items(Alignment::Stretch), |scope, root| {
                let ((), input, capture, cancel) = scope.mount(flex(
                    Flex::row().with_spacing(spacing).with_align_items(Alignment::Center).with_wrap(),
                    (
                        widget(Label::new("Preset name")),
                        widget(input).with_flex(FlexParams::new(1.0, 1.0, 160.0)).capture(),
                        widget(Button::with_text("Capture").on_click(move || save.set(CaptureCommand::Save))).capture(),
                        widget(Button::with_text("Cancel").on_click(move || cancel.set(CaptureCommand::Cancel))).capture(),
                    ),
                ))?;
                let message = scope.mount(widget(Label::new("")).capture())?;
                Ok::<_, BarCustomizationError>((root, input, capture, cancel, message))
            })?;
        Ok(Self {
            root,
            input,
            capture,
            cancel,
            message,
            target: switcher.target.clone(),
            origin: switcher.menu.clone(),
            form,
            name,
            command,
            entered: String::new(),
        })
    }

    fn drain(&mut self, cx: &ScreenContext<'_>) -> Option<CaptureCommand> {
        let mut decision = None;
        self.form.bind(cx, |values| {
            if let Some(name) = values.take(&self.name).expect("preset name owner") {
                self.entered = name;
            }
            decision = values.take(&self.command).expect("preset form action owner");
        });
        decision
    }
}

impl RecordsWorkspace {
    pub(super) fn inspector_texts(&self) -> (String, String, String) {
        let detail = match self.inspection_detail {
            InspectionDetail::Summary => "Summary",
            InspectionDetail::Full => "Full",
        };
        let record = self.active_record();
        (
            record.map_or_else(|| "No record".into(), |record| record.caption.clone()),
            format!("Detail: {detail}"),
            record.map_or_else(|| "No draft".into(), |record| if record.dirty() { "Unsaved draft".into() } else { "Committed".into() }),
        )
    }

    pub(super) fn work_area_content(
        &self,
        pane: PanePreference,
        theme: &Theme,
    ) -> impl FnOnce(&mut MountScope<'_>) -> Result<WorkAreaContent, MountError> + use<> {
        let views = document_tabs(self.views(), Vec::new()).expect("ordinary vertical view strip");
        let editor = self.editor();
        let (record, detail, state) = self.inspector_texts();
        let spacing = theme.spacing.s;
        let axis = if pane.placement.side == SplitPaneSide::Bottom { Axis::Vertical } else { Axis::Horizontal };
        move |scope| {
            let (split, ((body, (views, (slot, (editor, input)))), (inspector, ((), inspector_record, inspector_detail, inspector_state)))) = scope.mount(
                split_pane(
                    axis,
                    flex(
                        Flex::row().with_spacing(spacing).with_align_items(Alignment::Stretch),
                        (
                            // The ordinary vertical strip measures its actual
                            // caption widths and scrollbar clearance.
                            views,
                            flex(Flex::column().with_align_items(Alignment::Stretch), build(move |scope| scope.mount(editor)))
                                .with_flex(FlexParams::flexible(1.0))
                                .capture(),
                        ),
                    )
                    .capture(),
                    panel(flex(
                        Flex::column()
                            .with_spacing(spacing)
                            .with_padding(EdgeInsets::all(spacing))
                            .with_align_items(Alignment::Stretch),
                        (
                            widget(Label::new("Inspector")),
                            widget(Label::new(record)).capture(),
                            widget(Label::new(detail)).capture(),
                            widget(Label::new(state)).capture(),
                        ),
                    ))
                    .with_theme_border(),
                )
                .initial_ratio(0.72)
                .with_preferred_ratios(pane.ratios)
                .leading_min(216.0)
                .trailing_min(120.0)
                .with_interaction_policy(SplitPaneInteractionPolicy {
                    divider_visibility: SplitPaneDividerVisibility::Always,
                })
                .with_flex(FlexParams::flexible(1.0))
                .capture(),
            )?;
            Ok(WorkAreaContent {
                split,
                body,
                views,
                slot,
                editor,
                input,
                inspector: InspectorControls {
                    root: inspector,
                    record: inspector_record,
                    detail: inspector_detail,
                    state: inspector_state,
                },
            })
        }
    }

    // The same ordinary branch construction is used on startup and replay.
    // Its placement request is the last fallible step, on this candidate only.
    pub(super) fn stage_work_area(
        tree: &mut WidgetTree,
        parent: &WidgetHandle<Flex>,
        qualified_parent: &WidgetHandle<Flex>,
        pane: PanePreference,
        recipe: impl FnOnce(&mut MountScope<'_>) -> Result<WorkAreaContent, MountError>,
    ) -> Result<WorkArea, BarCustomizationError> {
        let area = try_mount_flex_under(tree, parent, Flex::column().with_align_items(Alignment::Stretch), |scope, branch| {
            Ok::<_, BarCustomizationError>(WorkArea {
                branch,
                content: recipe(scope)?,
            })
        })?;
        let admission = (|| {
            let node = tree.resolve_widget(&area.branch)?;
            if tree.parent(node) != Some(tree.resolve_widget(qualified_parent)?) {
                return Err(BarCustomizationError::InvalidTopology);
            }
            tree.set_flex(node, FlexParams::flexible(1.0));
            if tree.read_widget(&area.content.split, SplitPane::placement)? != pane.placement {
                tree.request_split_pane_placement(&area.content.split, pane.placement)
                    .map_err(|error| BarCustomizationError::Preparation(error.to_string()))?;
            }
            Ok(())
        })();
        if let Err(error) = admission {
            remove_mounted_flex(tree, &area.branch).expect("current failed split candidate");
            return Err(error);
        }
        Ok(area)
    }

    // INV-HAL423-QUALIFIED-APPLY: validate the original mounted target and
    // ordinary Screen provider, including the split's exact two child roles.
    fn qualify_workspace(&self, tree: &WidgetTree, provider: &ActionProviderId, target: &WorkspaceTarget) -> Result<&Mounted, PresetError> {
        let mounted = self.mounted.as_ref().ok_or(PresetError::StaleTarget)?;
        if self.root.as_ref() != Some(&target.root)
            || self.provider.as_ref() != Some(provider)
            || &target.provider != provider
            || mounted.split_slot != target.slot
            || &mounted.switcher.target != target
        {
            return Err(PresetError::StaleTarget);
        }
        let root = tree.resolve_widget(&target.root)?;
        let layout = tree.resolve_widget(&mounted.layout)?;
        let parent = tree.resolve_widget(&target.slot)?;
        let branch = tree.resolve_widget(&mounted.split_branch)?;
        let split = tree.resolve_widget(&mounted.split)?;
        let primary = tree.resolve_widget(&mounted.body)?;
        let auxiliary = tree.resolve_widget(&mounted.inspector.root)?;
        if tree.parent(layout) != Some(root)
            || tree.parent(parent) != Some(layout)
            || tree.children(parent) != [branch]
            || tree.children(branch) != [split]
            || tree.children(split) != [primary, auxiliary]
            || tree.read_widget(&mounted.split, |pane| (pane.leading, pane.trailing))? != (primary, auxiliary)
        {
            return Err(PresetError::StaleTarget);
        }
        tree.resolve_widget(&mounted.switcher.menu)?;
        tree.resolve_widget(&mounted.switcher.label)?;
        Ok(mounted)
    }

    fn live_pane(tree: &WidgetTree, split: &WidgetHandle<SplitPane>) -> Result<PanePreference, PresetError> {
        let (placement, ratios) = tree.read_widget(split, |pane| (pane.placement(), pane.preferred_ratios()))?;
        Ok(PanePreference {
            placement,
            ratios: ratios.ok_or(PresetError::InvalidRatios)?,
        })
    }

    // INV-HAL423-SETTLED-CAPTURE: a live resize is deliberately not consulted.
    pub(super) fn capture_arrangement(&self, tree: &WidgetTree, provider: &ActionProviderId, target: &WorkspaceTarget) -> Result<Arrangement, PresetError> {
        let mounted = self.qualify_workspace(tree, provider, target)?;
        Arrangement::new(
            [(PaneKey::Inspector, Self::live_pane(tree, &mounted.split)?)],
            [
                (BarKey::Status, self.status_settings.preferences.clone()),
                (BarKey::Pinned, self.pinned_settings.preferences.clone()),
            ],
        )
    }

    // INV-HAL423-ATOMIC-PUBLICATION. The parent is the actual branch mount
    // destination. The old working area and all bar orders qualify first.
    pub(super) fn apply_preset_at(
        &mut self,
        cx: &mut ScreenContext<'_>,
        target: &WorkspaceTarget,
        id: PresetId,
        candidate_parent: impl FnOnce(&WidgetTree) -> WidgetHandle<Flex>,
    ) -> Result<(), PresetError> {
        if cx.window().is_none_or(|window| window.window_id() != WindowId::PRIMARY) {
            return Err(PresetError::StaleTarget);
        }
        let provider = cx.action_provider().ok_or(PresetError::StaleTarget)?;
        let tree = cx.tree.as_deref_mut().ok_or(PresetError::StaleTarget)?;
        let desired = self.presets.get(id)?.arrangement.clone();
        let mounted = self.qualify_workspace(tree, &provider, target)?;
        let replace = Self::live_pane(tree, &mounted.split)? != desired.pane;
        if replace {
            if tree.read_widget(&mounted.split, SplitPane::is_resize_active)? {
                return Err(PresetError::ActiveResize);
            }
            let slot = tree.resolve_widget(&mounted.slot)?;
            let editor = tree.resolve_widget(&mounted.editor)?;
            if tree.parent(slot) != Some(tree.resolve_widget(&mounted.body)?) || tree.children(slot) != [editor] {
                return Err(PresetError::StaleTarget);
            }
            match (&mounted.input, self.active_record()) {
                (Some(input), Some(record)) => {
                    if tree.parent(tree.resolve_widget(input)?) != Some(editor)
                        || tree
                            .read_widget(input, TextField::capture_edit_handoff)?
                            .map_err(|_| PresetError::DraftUnavailable)?
                            .text()
                            != record.draft
                    {
                        return Err(PresetError::DraftUnavailable);
                    }
                }
                (None, None) => {}
                _ => return Err(PresetError::DraftUnavailable),
            }
        }
        let recipe = replace.then(|| self.work_area_content(desired.pane, &cx.app.theme));
        let content = BarContent {
            values: &self.values,
            palette: self.palette_category,
            tool: self.tool_mode,
            status: self.status_text(),
            inspection: self.inspection_text(),
            spacing: cx.app.theme.spacing.s,
        };
        let (status_start, status_end) = self.status_settings.groups(&desired.status);
        let (pins, pin_end) = self.pinned_settings.groups(&desired.pinned);
        let mounted = self.mounted.as_mut().expect("qualified working area");
        if !pin_end.is_empty() || mounted.pinned_bar.end.is_some() {
            return Err(PresetError::InvalidInventory);
        }
        let end = mounted.status_bar.end.as_mut().ok_or(PresetError::InvalidInventory)?;
        let (bars_changed, candidate) = reconcile_bar_items_with(
            tree,
            &mut [
                (&mut mounted.status_bar.start, status_start.as_slice()),
                (end, status_end.as_slice()),
                (&mut mounted.pinned_bar.start, pins.as_slice()),
            ],
            |_, _, _| true,
            |id, scope| content.mount(id, scope),
            |tree, _, item| item.enroll(tree, cx.app, &provider),
            |tree| {
                recipe
                    .map(|recipe| {
                        let parent = candidate_parent(tree);
                        Self::stage_work_area(tree, &parent, &target.slot, desired.pane, recipe)
                    })
                    .transpose()
            },
        )?;
        // All fallible preparation has finished. The existing scoped placement
        // settlement will qualify the new split before its first Layout/input.
        if let Some(candidate) = candidate {
            let old = std::mem::replace(&mut mounted.split_branch, candidate.branch);
            let WorkAreaContent {
                split,
                body,
                views,
                slot,
                editor,
                input,
                inspector,
            } = candidate.content;
            mounted.split = split;
            mounted.body = body;
            mounted.views = views;
            mounted.slot = slot;
            mounted.editor = editor;
            mounted.input = input;
            mounted.inspector = inspector;
            remove_mounted_flex(tree, &old).expect("prequalified superseded workspace branch");
        }
        self.status_settings.preferences = desired.status;
        self.pinned_settings.preferences = desired.pinned;
        self.presets.active = id;
        tree.set_label_text(&mounted.switcher.label, self.presets.active_label())
            .expect("qualified accepted preset readout");
        for (bar, preferences) in [
            (&mounted.status_bar, &self.status_settings.preferences),
            (&mounted.pinned_bar, &self.pinned_settings.preferences),
        ] {
            if let Some(body) = &bar.occurrence {
                body.sync_accepted(tree, preferences);
            }
        }
        self.actions_dirty |= bars_changed;
        Ok(())
    }

    pub(super) fn capture_named(
        &mut self,
        tree: &mut WidgetTree,
        provider: &ActionProviderId,
        target: &WorkspaceTarget,
        name: &str,
    ) -> Result<PresetId, PresetError> {
        let arrangement = self.capture_arrangement(tree, provider, target)?;
        let id = self.presets.capture(name, arrangement)?;
        self.mounted
            .as_mut()
            .expect("qualified current working area")
            .switcher
            .refresh(tree, &self.presets);
        Ok(id)
    }

    fn settle_capture(&mut self, cx: &mut ScreenContext<'_>, provider: &ActionProviderId) {
        let Some(mut form) = self.mounted.as_mut().and_then(|mounted| mounted.switcher.form.take()) else {
            return;
        };
        let decision = form.drain(cx);
        if let Some(decision) = decision {
            let result = (|| {
                let tree = cx.tree.as_deref_mut().ok_or(PresetError::StaleTarget)?;
                let mounted = self.qualify_workspace(tree, provider, &form.target)?;
                let node = tree.resolve_widget(&form.root)?;
                if form.origin != mounted.switcher.menu || tree.parent(node) != Some(tree.resolve_widget(&mounted.switcher.form_slot)?) {
                    return Err(PresetError::StaleTarget);
                }
                if matches!(decision, CaptureCommand::Save) {
                    self.capture_named(tree, provider, &form.target, &form.entered)?;
                }
                remove_mounted_flex(tree, &form.root).expect("qualified current name form");
                Ok(())
            })();
            match result {
                Ok(()) => return,
                Err(error) => {
                    if let Some(tree) = cx.tree.as_deref_mut() {
                        let _ = tree.set_label_text(&form.message, error.to_string());
                    }
                }
            }
        }
        self.mounted.as_mut().expect("mounted switcher").switcher.form = Some(form);
    }

    pub(super) fn settle_presets(&mut self, cx: &mut ScreenContext<'_>) {
        if cx.window().is_none_or(|window| window.window_id() != WindowId::PRIMARY) {
            return;
        }
        let Some(provider) = cx.action_provider() else { return };
        self.settle_capture(cx, &provider);
        let Some(switcher) = self.mounted.as_ref().map(|mounted| &mounted.switcher) else {
            return;
        };
        let Some(row) = switcher.sink.take() else { return };
        let Some(intent) = switcher.intents.get(&row).copied() else { return };
        let target = switcher.target.clone();
        let result = (|| match intent {
            PresetIntent::Apply(id) => self.apply_preset_at(cx, &target, id, |_| target.slot.clone()),
            PresetIntent::RestoreDefault => self.apply_preset_at(cx, &target, DEFAULT_PRESET, |_| target.slot.clone()),
            _ => {
                let tree = cx.tree.as_deref_mut().ok_or(PresetError::StaleTarget)?;
                let mounted = self.qualify_workspace(tree, &provider, &target)?;
                match intent {
                    PresetIntent::Capture => {
                        if mounted.switcher.form.is_none() {
                            let form = CaptureForm::mount(tree, &mounted.switcher, cx.app.theme.spacing.s)?;
                            self.mounted.as_mut().unwrap().switcher.form = Some(form);
                        }
                    }
                    PresetIntent::Place(_) | PresetIntent::Collapse(_) => {
                        let split = &mounted.split;
                        let mut placement = tree.read_widget(split, SplitPane::placement)?;
                        match intent {
                            PresetIntent::Place(side) => placement.side = side,
                            PresetIntent::Collapse(collapsed) => placement.collapsed = collapsed,
                            _ => unreachable!(),
                        }
                        tree.request_split_pane_placement(split, placement)
                            .map_err(|error| BarCustomizationError::Preparation(error.to_string()))?;
                    }
                    _ => unreachable!(),
                }
                Ok(())
            }
        })();
        if let Err(error) = result {
            self.notice = format!("Preset refused: {error}");
            self.readout_dirty = true;
            self.project(cx);
        }
    }
}
