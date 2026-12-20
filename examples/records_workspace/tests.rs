use super::{records_framework, *};
use records_framework::core::app::{AppContext, ModalStack, ScreenStack};

#[test]
fn document_reorder_requires_current_identity_order_and_preserves_record_state() {
    let mut screen = RecordsWorkspace::new();
    let original = screen.records.clone();
    let active = screen.active;
    for (dragged, before, order) in [
        (TabId(99), None, vec![TabId(1), TabId(2)]),
        (TabId(1), Some(TabId(99)), vec![TabId(1), TabId(2)]),
        (TabId(1), Some(TabId(1)), vec![TabId(1), TabId(2)]),
        (TabId(1), Some(TabId(2)), vec![TabId(1), TabId(2)]),
        (TabId(2), None, vec![TabId(1), TabId(2)]),
        (TabId(2), Some(TabId(1)), vec![TabId(2), TabId(1)]),
        (TabId(2), Some(TabId(1)), vec![TabId(1), TabId(1)]),
    ] {
        screen.reorder_records(TabReorderRequest { dragged, before, order });
        assert_eq!(screen.records, original);
        assert_eq!(screen.active, active);
        assert!(!screen.content_dirty);
    }
    screen.reorder_records(TabReorderRequest {
        dragged: TabId(2),
        before:  Some(TabId(1)),
        order:   vec![TabId(1), TabId(2)],
    });
    assert_eq!(screen.records, vec![original[1].clone(), original[0].clone()]);
    assert_eq!(screen.active, active);
    assert!(!screen.content_dirty);
    screen.reorder_records(TabReorderRequest {
        dragged: TabId(1),
        before:  None,
        order:   vec![TabId(1), TabId(2)],
    });
    assert_eq!(screen.records, vec![original[1].clone(), original[0].clone()], "stale preimage cannot publish a replacement order");
}

#[test]
fn drafts_and_views_survive_real_form_drains_and_refused_close() {
    let mut screen = RecordsWorkspace::new();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    screen.values.draft.writer().set("Retained unsaved λ".into());
    screen.view_sink.set(Some(TabId(1)));
    screen.flush_pending_actions(&mut cx);
    let original = screen.records[0].clone();
    assert_eq!((&original.draft, original.view), (&"Retained unsaved λ".to_owned(), ViewId(1)));
    let description = screen.entries().entries()[0].description.clone();
    screen.document_sink.set(Some(TabId(2)));
    screen.flush_pending_actions(&mut cx);
    screen.view_sink.set(Some(TabId(3)));
    screen.values.draft.writer().set("Independent second draft".into());
    screen.flush_pending_actions(&mut cx);
    screen.document_sink.set(Some(TabId(1)));
    screen.flush_pending_actions(&mut cx);
    assert_eq!(screen.records[0], original);
    assert_eq!((&screen.records[1].draft, screen.records[1].view), (&"Independent second draft".to_owned(), ViewId(3)));
    let before = screen.records.clone();
    let active = screen.active;
    assert!(matches!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(1))), ActionOutcome::Rejected(_)));
    assert_eq!(screen.records, before);
    assert_eq!(screen.active, active);
    assert_eq!(screen.entries().entries()[0].description, description);
}

#[test]
fn explicit_close_subject_never_selects_nonactive_and_active_fallback_is_app_owned() {
    let mut screen = RecordsWorkspace::new();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    assert_eq!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(2))), ActionOutcome::Handled);
    assert_eq!(screen.active, Some(RecordId(1)));
    screen.values.command.writer().set(Command::Reopen);
    screen.flush_pending_actions(&mut cx);
    assert_eq!(screen.active, Some(RecordId(1)));
    assert_eq!(screen.records[1].id, RecordId(2));
    let original = screen.records[0].clone();
    let replacement = screen.records[1].clone();
    screen.view_sink.set(Some(TabId(1)));
    assert_eq!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(1))), ActionOutcome::Handled);
    assert_eq!(screen.active, Some(RecordId(2)));
    let closed = screen.closed.last().unwrap();
    assert_eq!((closed.id, closed.view), (original.id, ViewId(1)), "pending view stays with the directly closed record");
    assert_eq!((&closed.draft, &closed.committed), (&original.draft, &original.committed));
    assert_eq!(screen.records[0], replacement);
    screen.flush_pending_actions(&mut cx);
    assert_eq!(screen.records[0], replacement, "later reducer cannot transfer a closed record's pending view");
    screen.values.command.writer().set(Command::Add);
    screen.flush_pending_actions(&mut cx);
    screen.select_record(RecordId(3));
    assert!(screen.close(RecordId(3)));
    assert_eq!(screen.active, Some(RecordId(2)));
    assert!(screen.close(RecordId(2)));
    assert_eq!(screen.active, None);
}

#[test]
fn pending_text_precedes_close_and_category_identities_are_independent() {
    let mut screen = RecordsWorkspace::new();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    screen.values.draft.writer().set("Pending at Close boundary".into());
    assert!(matches!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(1))), ActionOutcome::Rejected(_)));
    let records = screen.records.clone();
    screen.values.commands.writer().set(CommandCategory(1));
    screen.flush_pending_actions(&mut cx);
    assert_eq!((screen.command_category, screen.palette_category, screen.tool_mode), (CommandCategory(1), PaletteCategory(0), ToolMode(0)));
    screen.values.palette.writer().set(PaletteCategory(1));
    screen.flush_pending_actions(&mut cx);
    assert_eq!((screen.command_category, screen.palette_category, screen.tool_mode), (CommandCategory(1), PaletteCategory(1), ToolMode(0)));
    screen.values.tool.writer().set(ToolMode(1));
    screen.flush_pending_actions(&mut cx);
    assert_eq!(screen.records, records);
    assert_eq!(screen.active, Some(RecordId(1)));
}

#[test]
fn apply_freezes_current_record_and_preserves_explicit_close_and_pending_view_ownership() {
    use records_framework::runtime::actions::ActionAvailability;
    let mut screen = RecordsWorkspace::new();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    assert!(matches!(screen.evaluate_action(&APPLY_DRAFT.request(()), None), ActionClaim::Present { subject, facts }
        if subject.value::<RecordId>() == Some(&RecordId(1)) && matches!(facts.availability, ActionAvailability::Disabled(_))));
    screen.values.draft.writer().set("first remains unsaved".into());
    screen.view_sink.set(Some(TabId(1)));
    screen.document_sink.set(Some(TabId(2)));
    screen.flush_pending_actions(&mut cx);
    let first = screen.records[0].clone();
    screen.values.draft.writer().set("second applied".into());
    screen.view_sink.set(Some(TabId(3)));
    assert_eq!(screen.execute_action(&mut cx, &APPLY_DRAFT.request(()), &ActionSubject::new(RecordId(2))), ActionOutcome::Handled);
    assert_eq!(screen.records[0], first);
    assert_eq!((&screen.records[1].committed, screen.records[1].view), (&"second applied".to_owned(), ViewId(3)));
    assert_eq!(screen.evaluate_action(&APPLY_DRAFT.request(()), Some(&ActionSubject::new(RecordId(1)))), ActionClaim::Rejected(ActionRefusal::BlockedContext));
    assert_eq!(
        screen.evaluate_action(&APPLY_DRAFT.request(()), Some(&ActionSubject::new(RecordId(99)))),
        ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime)
    );
    assert_eq!(screen.evaluate_action(&APPLY_DRAFT.request(()), Some(&ActionSubject::new(99_u64))), ActionClaim::Rejected(ActionRefusal::InvalidRequest));
    screen.select_record(RecordId(1));
    let before = screen.records.clone();
    assert_eq!(
        screen.execute_action(&mut cx, &APPLY_DRAFT.request(()), &ActionSubject::new(RecordId(2))),
        ActionOutcome::Rejected(ActionRefusal::BlockedContext)
    );
    assert_eq!(screen.records, before, "stale Apply cannot substitute the active record");
    assert_eq!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(2))), ActionOutcome::Handled);
    assert_eq!(screen.records, vec![first]);
    assert!(
        matches!(screen.evaluate_action(&CLOSE.request(()), None), ActionClaim::Present { facts, .. } if facts.availability == ActionAvailability::Enabled)
    );
    assert!(matches!(
        screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(1))),
        ActionOutcome::Rejected(ActionRefusal::Disabled(_))
    ));
    assert_eq!(screen.execute_action(&mut cx, &APPLY_DRAFT.request(()), &ActionSubject::new(RecordId(1))), ActionOutcome::Handled);
    assert_eq!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(1))), ActionOutcome::Handled);
    assert_eq!(screen.evaluate_action(&APPLY_DRAFT.request(()), None), ActionClaim::Rejected(ActionRefusal::BlockedContext));
    assert_eq!(screen.evaluate_action(&CLOSE.request(()), None), ActionClaim::Rejected(ActionRefusal::BlockedContext));
}

#[test]
fn hal423_presets_validate_and_capture() {
    use records_framework::widgets::split_pane::{SplitPanePlacement, SplitPaneSide};
    use std::collections::BTreeMap;
    let mut screen = RecordsWorkspace::new();
    let authored = screen.presets.active().clone();
    let compact = screen.presets.get(COMPACT_PRESET).unwrap().clone();
    assert_ne!(authored.arrangement, compact.arrangement);
    let placement = SplitPanePlacement { side: SplitPaneSide::Bottom, collapsed: true };
    for (x, y) in [(f32::NAN, 0.6), (0.5, f32::INFINITY), (-0.1, 0.5), (0.5, 1.1)] {
        assert!(matches!(PanePreference::new(placement, x, y), Err(PresetError::InvalidRatios)));
    }
    let pane = PanePreference::new(placement, 0.0, 1.0).unwrap();
    let status = BarPreferences::new(BTreeMap::from([(PALETTE, false), (STATUS_READOUT, false), (BarItemId(999), true)]));
    let pinned = BarPreferences::new(BTreeMap::from([(PIN_CLOSE, true)]));
    let bars = [(BarKey::Status, status.clone()), (BarKey::Pinned, pinned.clone())];
    assert!(matches!(Arrangement::new([], bars.clone()), Err(PresetError::InvalidInventory)));
    assert!(Arrangement::new([(PaneKey::Inspector, pane); 2], bars.clone()).is_err());
    assert!(Arrangement::new([(PaneKey::Inspector, pane)], [bars[0].clone()]).is_err());
    assert!(Arrangement::new([(PaneKey::Inspector, pane)], [bars[0].clone(), bars[0].clone(), bars[1].clone()]).is_err());
    let arrangement = Arrangement::new([(PaneKey::Inspector, pane)], bars).unwrap();
    assert!(matches!(screen.presets.capture("  ", arrangement.clone()), Err(PresetError::EmptyName)));
    assert!(matches!(screen.presets.capture(" Default ", arrangement.clone()), Err(PresetError::NameConflict)));
    let id = screen.presets.capture(" Review ", arrangement.clone()).unwrap();
    assert_eq!(screen.presets.get(id).unwrap().name, "Review");
    assert_eq!(screen.presets.get(id).unwrap().arrangement, arrangement);
    assert!(matches!(screen.presets.capture("Review", compact.arrangement.clone()), Err(PresetError::NameConflict)));
    let other = screen.presets.capture("Another", compact.arrangement.clone()).unwrap();
    assert_ne!(id, other);
    assert!(matches!(screen.presets.get(PresetId(u32::MAX)), Err(PresetError::UnknownPreset)));
    let resolved = screen.status_settings.catalog.resolve(&arrangement.status);
    assert_eq!(resolved, vec![STATUS_READOUT, TOOL, INSPECTION, STATUS_APPLY]);
    assert_eq!(screen.pinned_settings.catalog.resolve(&arrangement.pinned), vec![PIN_APPLY, PIN_CLOSE]);
    screen.status_settings.preferences = compact.arrangement.status.clone();
    screen.pinned_settings.preferences = compact.arrangement.pinned.clone();
    assert_eq!(screen.status_settings.catalog.resolve(&arrangement.status), resolved);
    assert_eq!(screen.presets.get(id).unwrap().arrangement.status.overrides().get(&BarItemId(999)), Some(&true));
    let mut entries = screen.status_settings.catalog.entries().to_vec();
    entries.push(BarCatalogEntry { id: BarItemId(1000), name: "New optional".into(), admission: BarItemAdmission::Optional { default_visible: true } });
    assert!(BarCatalog::new(entries).unwrap().resolve(&arrangement.status).contains(&BarItemId(1000)));
    assert_eq!(screen.presets.active(), &authored);
    assert_eq!(screen.presets.get(COMPACT_PRESET).unwrap(), &compact);
    assert_eq!(Arrangement::new([(PaneKey::Inspector, arrangement.pane)], [(BarKey::Pinned, pinned), (BarKey::Status, status)]).unwrap(), arrangement);
}

// The internal native-primary fixture and the public example-test target both
// observe this same real Screen; there is no replacement application model.
type OwnerProbe = Box<dyn FnOnce(&mut RecordsWorkspace, &mut ScreenContext<'_>)>;
#[derive(Clone)]
pub(crate) struct ObservedWorkspace(IntentOwner<IntentCell<RecordsWorkspace>>, IntentOwner<IntentCell<Option<OwnerProbe>>>);

#[allow(dead_code)]
pub(crate) struct PresetControls {
    pub target:    WorkspaceTarget,
    pub menu:      WidgetHandle<DropdownMenu>,
    pub label:     WidgetHandle<Label>,
    pub branch:    WidgetHandle<Flex>,
    pub slot:      WidgetHandle<Flex>,
    pub split:     WidgetHandle<records_framework::widgets::split_pane::SplitPane>,
    pub body:      WidgetHandle<Flex>,
    pub inspector: WidgetHandle<Flex>,
    pub input:     Option<WidgetHandle<TextField>>,
    pub category:  WidgetHandle<TabBar>,
    pub details:   WidgetHandle<Button>,
}

#[allow(dead_code)]
pub(crate) struct NameControls {
    pub root: WidgetHandle<Flex>,
    pub input: WidgetHandle<TextField>,
    pub capture: WidgetHandle<Button>,
    pub cancel: WidgetHandle<Button>,
    pub message: WidgetHandle<Label>,
}

#[allow(dead_code)]
pub(crate) struct BarControls {
    pub root: WidgetHandle<Flex>,
    pub strip: WidgetHandle<Toolbar>,
    pub trigger: WidgetHandle<Button>,
    pub ids: Vec<BarItemId>,
}

#[allow(dead_code)]
impl ObservedWorkspace {
    pub(crate) fn new() -> Self {
        Self(IntentOwner::new(IntentCell::new(RecordsWorkspace::new())), IntentOwner::new(IntentCell::new(None)))
    }

    fn with_bar<R>(&self, pinned: bool, read: impl FnOnce(&WorkspaceBar) -> R) -> R {
        let state = self.0.borrow();
        let mounted = state.mounted.as_ref().expect("actual workspace mounted");
        read(if pinned { &mounted.pinned_bar } else { &mounted.status_bar })
    }

    pub(crate) fn bar(&self, pinned: bool) -> BarControls {
        self.with_bar(pinned, |bar| BarControls {
            root: bar.root.clone(), strip: bar.strip.clone(), trigger: bar.customization.trigger().clone(),
            ids: bar.start.ids().chain(bar.end.iter().flat_map(|group| group.ids())).collect(),
        })
    }

    pub(crate) fn selector(&self, id: BarItemId) -> Option<WidgetHandle<SegmentedControl>> {
        self.with_bar(false, |bar| match bar.item(id) {
            Some(WorkspaceBarItem::Selector(handle)) => Some(handle.clone()), _ => None,
        })
    }

    pub(crate) fn readout(&self, id: BarItemId) -> Option<WidgetHandle<Label>> {
        self.with_bar(false, |bar| match bar.item(id) {
            Some(WorkspaceBarItem::Readout(handle)) => Some(handle.clone()), _ => None,
        })
    }

    pub(crate) fn action(&self, pinned: bool, id: BarItemId) -> Option<WidgetHandle<Button>> {
        self.with_bar(pinned, |bar| bar.action(id).cloned())
    }

    pub(crate) fn popup(
        &self, pinned: bool, id: BarItemId,
    ) -> (PopoverHandle, Option<WidgetHandle<records_framework::widgets::checkbox::Checkbox>>, WidgetHandle<Button>) {
        self.with_bar(pinned, |bar| {
            let body = bar.occurrence.as_ref().expect("actual customization opened");
            (body.handle().clone(), body.checkbox(id).cloned(), body.restore_button().clone())
        })
    }

    pub(crate) fn preferences(&self, pinned: bool) -> BarPreferences {
        let state = self.0.borrow();
        if pinned { state.pinned_settings.preferences.clone() } else { state.status_settings.preferences.clone() }
    }

    pub(crate) fn modes(&self) -> (usize, usize) {
        let state = self.0.borrow();
        (state.palette_category.0, state.tool_mode.0)
    }

    pub(crate) fn records(&self) -> (Option<u32>, Vec<(u32, String, String, u32)>) {
        let state = self.0.borrow();
        (state.active.map(|id| id.0), state.records.iter().map(|record| (record.id.0, record.draft.clone(), record.committed.clone(), record.view.0)).collect())
    }

    pub(crate) fn editor(&self) -> WidgetHandle<Flex> {
        self.0.borrow().mounted.as_ref().unwrap().editor.clone()
    }

    pub(crate) fn preset_controls(&self) -> PresetControls {
        let state = self.0.borrow();
        let mounted = state.mounted.as_ref().unwrap();
        PresetControls { target: mounted.switcher.target.clone(), menu: mounted.switcher.menu.clone(), label: mounted.switcher.label.clone(),
            branch: mounted.split_branch.clone(), slot: mounted.split_slot.clone(), split: mounted.split.clone(), body: mounted.body.clone(), inspector: mounted.inspector.root.clone(),
            input: mounted.input.clone(), category: mounted.category.clone(), details: mounted.band.controls.details.clone() }
    }

    pub(crate) fn name_controls(&self) -> Option<NameControls> {
        let state = self.0.borrow();
        state.mounted.as_ref().unwrap().switcher.form.as_ref().map(|form| NameControls {
            root: form.root.clone(), input: form.input.clone(), capture: form.capture.clone(), cancel: form.cancel.clone(), message: form.message.clone(),
        })
    }

    pub(crate) fn document_close(&self, id: u32) -> WidgetHandle<Button> {
        self.0.borrow().mounted.as_ref().unwrap().documents.close_handle(TabId(id)).unwrap()
    }

    pub(crate) fn saved_presets(&self) -> Vec<WorkspacePreset> { self.0.borrow().presets.saved.clone() }
    pub(crate) fn active_preset(&self) -> PresetId { self.0.borrow().presets.active().id }
    pub(crate) fn notes(&self) -> [String; 2] { self.0.borrow().group_notes.clone() }
    pub(crate) fn group_details(&self) -> Option<PopoverHandle> { self.0.borrow().group_details.as_ref().map(|body| body.handle.clone()) }

    pub(crate) fn preset_menu_position(&self, intent: PresetIntent) -> usize {
        let state = self.0.borrow();
        let (items, _) = state.presets.menu();
        let switcher = &state.mounted.as_ref().unwrap().switcher;
        items.iter().filter_map(|item| match item { MenuItem::ActionRow { id, .. } => switcher.intents.get(id), _ => None })
            .position(|candidate| *candidate == intent).expect("actual offered preset row")
    }

    pub(crate) fn target_with_slot(&self, slot: WidgetHandle<Flex>) -> WorkspaceTarget {
        WorkspaceTarget { slot, ..self.preset_controls().target }
    }

    // Test-only observation through the existing actual Screen reducer.
    pub(crate) fn capture_on_update(&self, name: &str) -> IntentOwner<IntentCell<Option<Result<PresetId, PresetError>>>> {
        let result = IntentOwner::new(IntentCell::new(None));
        let output = result.clone();
        let name = name.to_owned();
        let target = self.preset_controls().target;
        assert!(self.1.borrow_mut().replace(Box::new(move |state, cx| {
            let provider = cx.action_provider().expect("actual preset owner update");
            *output.borrow_mut() = Some(state.capture_named(cx.tree.as_deref_mut().unwrap(), &provider, &target, &name));
        })).is_none());
        result
    }

    pub(crate) fn apply_on_update(&self, target: WorkspaceTarget, id: PresetId,
        parent: impl FnOnce(&WidgetTree) -> WidgetHandle<Flex> + 'static) -> IntentOwner<IntentCell<Option<Result<(), PresetError>>>> {
        let result = IntentOwner::new(IntentCell::new(None));
        let output = result.clone();
        assert!(self.1.borrow_mut().replace(Box::new(move |state, cx| {
            *output.borrow_mut() = Some(state.apply_preset_at(cx, &target, id, parent));
        })).is_none());
        result
    }
}

impl Screen for ObservedWorkspace {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.0.borrow_mut().mount(cx);
    }
    fn startup_ready(&self) -> Result<bool, String> {
        self.0.borrow().startup_ready()
    }
    fn action_definitions(&self) -> &[ActionDefinition] {
        ACTIONS
    }
    fn evaluate_action(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
        self.0.borrow().evaluate_action(request, subject)
    }
    fn execute_action(&mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        self.0.borrow_mut().execute_action(cx, request, subject)
    }
    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let mut state = self.0.borrow_mut();
        state.flush_pending_actions(cx);
        if let Some(probe) = self.1.borrow_mut().take() {
            probe(&mut state, cx);
            state.publish_actions(cx);
        }
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        self.0.borrow_mut().update(tree);
    }
    fn take_rebuild_flag(&mut self) -> bool {
        self.0.borrow_mut().take_rebuild_flag()
    }
}

#[test]
fn hal422_records_workspace_owner_projects_real_preferences_and_qualified_action() {
    use records_framework::core::{app::AppRoot, composition::BarCustomizationIntent};
    let screen = ObservedWorkspace::new();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut app = AppRoot::new(AppContext::new(Theme::light()), root);
    app.push_screen(Box::new(screen.clone()));
    app.rebuild_active_view(&mut tree);
    app.flush_pending_actions_all(&mut tree);
    let palette = screen.selector(PALETTE).unwrap();
    let tool = screen.selector(TOOL).unwrap();
    let apply = screen.action(true, PIN_APPLY).unwrap();
    let editor = screen.editor();
    let provider;
    {
        let mut state = screen.0.borrow_mut();
        let RecordsWorkspace { values, palette_category, tool_mode, mounted, status_settings, pinned_settings, provider: owner, .. } = &mut *state;
        provider = owner.clone().expect("actual mounted action provider");
        let content = BarContent { values, palette: *palette_category, tool: *tool_mode, status: "Ready".into(), inspection: "Inspection: Record 1".into(), spacing: app.context.theme.spacing.s };
        let mounted = mounted.as_mut().unwrap();
        let proposed = status_settings.catalog.propose(&status_settings.preferences, BarCustomizationIntent::SetVisible { item: PALETTE, visible: false }).unwrap().unwrap();
        mounted.status_bar.project_preferences(&mut tree, &mut app.context, &provider, status_settings, &content, proposed).unwrap();
        let proposed = pinned_settings.catalog.propose(&pinned_settings.preferences, BarCustomizationIntent::SetVisible { item: PIN_CLOSE, visible: true }).unwrap().unwrap();
        mounted.pinned_bar.project_preferences(&mut tree, &mut app.context, &provider, pinned_settings, &content, proposed).unwrap();
        values.draft.writer().set("owner test unsaved".into());
    }
    app.flush_pending_actions_all(&mut tree);
    assert!(tree.resolve_widget(&palette).is_err());
    assert_eq!(screen.selector(TOOL), Some(tool));
    assert_eq!(screen.action(true, PIN_APPLY), Some(apply.clone()));
    assert_eq!(screen.editor(), editor);
    assert_eq!(screen.bar(true).ids, vec![PIN_APPLY, PIN_CLOSE]);
    assert!(matches!(screen.0.borrow().evaluate_action(&APPLY_DRAFT.request(()), None),
        ActionClaim::Present { facts, .. } if facts.availability == records_framework::runtime::actions::ActionAvailability::Enabled));
    assert_eq!(app.invoke_action(&mut tree, RecordsWorkspace::current_exposure(&provider, APPLY_DRAFT)), ActionOutcome::Handled);
    assert_eq!(screen.records().1[0].2, "owner test unsaved");
    // The owner projection rejects another invocation immediately. The
    // mounted native-primary witness settles the pending widget availability
    // before inspecting the real disabled Button.
    let committed = screen.records();
    assert!(matches!(app.invoke_action(&mut tree, RecordsWorkspace::current_exposure(&provider, APPLY_DRAFT)),
        ActionOutcome::Rejected(ActionRefusal::Disabled(_))));
    assert_eq!(screen.records(), committed);
    assert_eq!(screen.preferences(true).overrides().get(&PIN_CLOSE), Some(&true));
}
