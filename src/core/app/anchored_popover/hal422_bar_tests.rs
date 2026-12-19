use super::*;
use crate::{
    core::composition::{
        BarCatalog, BarCatalogEntry, BarCustomization, BarCustomizationError, BarCustomizationIntent, BarCustomizationOccurrence, BarCustomizationRequest, BarItemAdmission, BarItemId,
        BarPreferences, MountError, MountScope, MountedBarItems, StatusBar, bar_customization, bar_items, reconcile_bar_items,
    },
    model::form_binder::{FormBinder, ValueSlot},
    widgets::{checkbox::Checkbox, text_field::TextField, toolbar::Toolbar},
};

#[path = "../../../../examples/records_workspace.rs"]
#[allow(dead_code)]
mod actual_example;

fn flush(s: &mut Scenario) {
    let f = &mut s.f;
    f.app
        .flush_pending_actions_with_composite_editors(&mut f.tree, &mut f.router, f.domains.primary_state_mut(), &mut f.text);
    crate::core::widget_availability::apply_pending_widget_availability_in_root(
        &mut f.tree, &mut f.router, &mut f.fusion, f.domains.primary_state_mut(), &mut f.text, f.root, true,
    );
    let host = f.tree.concrete_mount(f.tree.node(f.root).unwrap().id).unwrap();
    let removed = f.tree.drain_pending_removals_for_host(&host, true);
    if !removed.is_empty() {
        for owner in &removed {
            s.frames.transition_layer.cancel_animation_owner(crate::core::animation::AnimationOwnerId::new(owner.0));
        }
        let domain = f.domains.primary_state_mut();
        f.router.on_widgets_destroyed(&removed, domain);
        // Same focus-chain recovery as the attached primary owner's ordinary
        // destroyed-widget settlement in run.rs.
        if let Some(owner) = domain.focus_manager.focused().filter(|owner| removed.contains(owner)) {
            let old_index = domain.focus_manager.focus_chain_index(owner);
            f.router.clear_focus(&mut f.tree, domain);
            domain.focus_manager.rebuild_focus_chain(&f.tree, f.root);
            if let Some(target) = old_index.and_then(|index| domain.focus_manager.focus_chain_at(index))
                .or_else(|| domain.focus_manager.focus_chain_at(0)) {
                f.router.request_focus_for_widget(&mut f.tree, target, domain);
            }
        }
    }
}

fn settle(s: &mut Scenario, time: &mut f64, width: f32, height: f32) -> RetainedSceneTestFrame {
    for _ in 0..10 {
        *time += 0.1;
        s.frames.advance_transition_time(*time);
        flush(s);
        let frame = s.frame_once(width, height);
        if !frame.needs_next_frame && !s.frames.transition_layer.timeline().has_active_animations() {
            return frame;
        }
    }
    panic!("HAL-422 ordinary publication did not settle");
}

fn visible<W: Widget>(s: &Scenario, handle: &WidgetHandle<W>) -> Option<RectF> {
    let node = s.f.tree.resolve_widget(handle).ok()?;
    let g = s.f.tree.own_presentation_geometry(node, s.scale)?;
    g.rect
        .translate(-g.cumulative_scroll.0, -g.cumulative_scroll.1)
        .intersection(&g.clip)?
        .intersection(&g.root_viewport)
        .filter(|rect| rect.width > 0.0 && rect.height > 0.0)
}

fn id<W: Widget>(s: &Scenario, handle: &WidgetHandle<W>) -> TreeWidgetId {
    s.f.tree.node(s.f.tree.resolve_widget(handle).unwrap()).unwrap().id
}

fn toggle(s: &mut Scenario, handle: &WidgetHandle<Checkbox>) {
    let before = s.f.tree.read_widget(handle, Checkbox::is_checked).unwrap();
    let geometry = s.f.tree.own_presentation_geometry(s.f.tree.resolve_widget(handle).unwrap(), s.scale).unwrap();
    let rect = geometry.rect.translate(-geometry.cumulative_scroll.0, -geometry.cumulative_scroll.1);
    // The standalone Checkbox's actual interactive content begins at its
    // theme-sized indicator; the allocation's whitespace is not content.
    let size = s.f.app.context.theme.geometry.checkbox.size;
    let indicator = RectF::new(rect.x, rect.y + (rect.height - size) * 0.5, size, size);
    let point = indicator.intersection(&geometry.clip).unwrap().intersection(&geometry.root_viewport).unwrap().center();
    assert_eq!(s.f.tree.hit_test_for_routing_in_root(point.x, point.y, Some(s.f.root)).map(|(hit, _)| hit.widget_id), Some(id(s, handle)));
    s.click(point);
    assert_eq!(s.f.tree.read_widget(handle, Checkbox::is_checked).unwrap(), !before, "real Checkbox toggled before owner settlement");
}

fn click<W: Widget>(s: &mut Scenario, handle: &WidgetHandle<W>) {
    let bounds = visible(s, handle).expect("actual mounted target visible");
    let point = bounds.center();
    assert_eq!(
        s.f.tree
            .hit_test_for_routing_in_root(point.x, point.y, Some(s.f.root))
            .map(|(hit, _)| hit.widget_id),
        Some(id(s, handle)),
        "published hit for {bounds:?}",
    );
    s.click(point);
}

fn text_input(s: &mut Scenario, text: &str) {
    s.raw(RawInputEvent::TextInput {
        window_id: WindowId::PRIMARY,
        time: Instant::now(),
        text: text.into(),
        modifiers: Modifiers::default(),
    });
}

fn wheel(s: &mut Scenario, point: Point, x: f32) {
    s.raw(RawInputEvent::PointerWheel {
        window_id: WindowId::PRIMARY,
        time: Instant::now(),
        device: PointerDevice::Mouse,
        delta: crate::core::event::WheelDelta::Pixels(x, 0.0),
        position: point,
    });
}

#[cfg(target_os = "macos")]
fn reach_horizontal<W: Widget>(s: &mut Scenario, time: &mut f64, strip: &WidgetHandle<Toolbar>, control: &WidgetHandle<W>, width: u32, height: u32) {
    let node = s.f.tree.resolve_widget(control).unwrap();
    let geometry = s.f.tree.own_presentation_geometry(node, s.scale).unwrap();
    let rect = geometry.rect.translate(-geometry.cumulative_scroll.0, -geometry.cumulative_scroll.1);
    if visible(s, control).is_none_or(|visible| visible.width + 0.5 < rect.width) {
        let viewport = visible(s, strip).unwrap();
        wheel(s, viewport.center(), viewport.center().x - rect.center().x);
        settle(s, time, width as f32, height as f32);
    }
    let point = visible(s, control).expect("reachable ordinary bar item").center();
    assert_eq!(
        s.f.tree
            .hit_test_for_routing_in_root(point.x, point.y, Some(s.f.root))
            .map(|(hit, _)| hit.widget_id),
        Some(id(s, control))
    );
}

#[cfg(target_os = "macos")]
fn header_rows(s: &Scenario, pinned_root: &WidgetHandle<Flex>) -> usize {
    let node = s.f.tree.resolve_widget(pinned_root).unwrap();
    let header = s.f.tree.parent(node).unwrap();
    let mut centers: Vec<f32> = Vec::new();
    for child in s.f.tree.children(header) {
        let geometry = s.f.tree.own_presentation_geometry(child, s.scale).unwrap();
        let center = geometry.rect.center().y - geometry.cumulative_scroll.1;
        if !centers.iter().any(|existing| (existing - center).abs() < 0.5) {
            centers.push(center);
        }
    }
    centers.len()
}

// Actual draft-owner fixture. Only the optional editor may be retired. The
// ordinary form owner drains text and explicit Save independently of settings.
const SAVE: BarItemId = BarItemId(1);
const FIELD: BarItemId = BarItemId(2);

enum FixtureItem {
    Save(WidgetHandle<Button>),
    Field(WidgetHandle<TextField>),
}

enum FixtureNavigation {
    OpenModal,
    CloseModal,
    Rebuild,
}

struct DraftBars {
    catalog: BarCatalog,
    preferences: BarPreferences,
    form: FormBinder,
    slot: ValueSlot<String>,
    draft: String,
    committed: String,
    save: Rc<Cell<bool>>,
    items: Option<MountedBarItems<FixtureItem>>,
    trigger: Option<BarCustomization>,
    foreign: Option<BarCustomization>,
    body: Option<BarCustomizationOccurrence>,
    foreign_body: Option<BarCustomizationOccurrence>,
    delayed: Option<BarCustomizationRequest>,
    owner_edit: Option<BarPreferences>,
    navigation_before_proposal: Option<FixtureNavigation>,
    draft_refusals: usize,
    stale_refusals: usize,
}

fn draft_item(id: BarItemId, scope: &mut MountScope<'_>, slot: &ValueSlot<String>, committed: &str, save: &Rc<Cell<bool>>) -> Result<FixtureItem, MountError> {
    if id == FIELD {
        let writer = slot.writer();
        let mut field = TextField::new().with_text(committed);
        field.set_on_change(move |text| writer.set(text.to_owned()));
        Ok(FixtureItem::Field(scope.mount(widget(field).with_flex(FlexParams::fixed(190.0)).capture())?))
    } else {
        let save = save.clone();
        Ok(FixtureItem::Save(scope.mount(widget(Button::with_text("Save editor").on_click(move || save.set(true))).capture())?))
    }
}

impl DraftBars {
    fn new() -> Self {
        let form = FormBinder::new();
        Self {
            catalog: BarCatalog::new(vec![
                BarCatalogEntry {
                    id: SAVE,
                    name: "Save editor".into(),
                    admission: BarItemAdmission::Required,
                },
                BarCatalogEntry {
                    id: FIELD,
                    name: "Editor".into(),
                    admission: BarItemAdmission::Optional { default_visible: true },
                },
            ])
            .unwrap(),
            preferences: BarPreferences::default(),
            slot: form.slot(),
            form,
            draft: "seed".into(),
            committed: "seed".into(),
            save: Rc::new(Cell::new(false)),
            items: None,
            trigger: None,
            foreign: None,
            body: None,
            foreign_body: None,
            delayed: None,
            owner_edit: None,
            navigation_before_proposal: None,
            draft_refusals: 0,
            stale_refusals: 0,
        }
    }

    fn field(&self) -> Option<WidgetHandle<TextField>> {
        match self.items.as_ref().unwrap().get(FIELD) {
            Some(FixtureItem::Field(handle)) => Some(handle.clone()),
            _ => None,
        }
    }

    fn save_handle(&self) -> WidgetHandle<Button> {
        let FixtureItem::Save(handle) = self.items.as_ref().unwrap().get(SAVE).unwrap() else {
            unreachable!()
        };
        handle.clone()
    }

    fn project_preferences(&mut self, tree: &mut WidgetTree, next: BarPreferences) -> Result<(), BarCustomizationError> {
        let desired = self.catalog.resolve(&next);
        let can_remove = self.draft == self.committed;
        reconcile_bar_items(
            tree, &mut [(self.items.as_mut().unwrap(), desired.as_slice())],
            |_, item, _| item != FIELD || can_remove,
            |id, scope| draft_item(id, scope, &self.slot, &self.committed, &self.save), |_, _, _| Ok(()),
        )?;
        self.preferences = next;
        Ok(())
    }
}

struct DraftScreen(Rc<RefCell<DraftBars>>);

struct NavigationModal;

impl Screen for NavigationModal {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        cx.mount(widget(Label::new("Owner navigation"))).unwrap();
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

impl Screen for DraftScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let mut state = self.0.borrow_mut();
        let ids = state.catalog.resolve(&state.preferences);
        let (bar, foreign) = cx
            .mount(flex(
                Flex::column().with_spacing(12.0).with_align_items(Alignment::Stretch),
                (
                    StatusBar::new(
                        bar_items(Flex::row().with_spacing(6.0).with_align_items(Alignment::Center), ids, |id, scope| {
                            draft_item(id, scope, &state.slot, &state.committed, &state.save)
                        })
                        .unwrap(),
                        flex(Flex::row(), ()),
                    )
                    .with_customization(bar_customization("Customize editor")),
                    bar_customization("Customize another bar"),
                ),
            ))
            .unwrap();
        // The second trigger uses the same catalog solely to exercise rejection
        // of a real request delivered to the wrong bar.
        state.items = Some(bar.start);
        state.trigger = Some(bar.customization.0);
        state.foreign = Some(foreign);
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        let mut state = self.0.borrow_mut();
        if state.trigger.as_ref().unwrap().take_open_request() && state.body.is_none() {
            state.body = Some(
                state
                    .trigger
                    .as_ref()
                    .unwrap()
                    .open(tree, &state.catalog, &state.preferences, 240.0, 180.0)
                    .unwrap(),
            );
        }
        if state.foreign.as_ref().is_some_and(BarCustomization::take_open_request) && state.foreign_body.is_none() {
            state.foreign_body = Some(
                state
                    .foreign
                    .as_ref()
                    .unwrap()
                    .open(tree, &state.catalog, &state.preferences, 240.0, 180.0)
                    .unwrap(),
            );
        }
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let mut state = self.0.borrow_mut();
        let mut next = None;
        {
            let DraftBars { form, slot, .. } = &mut *state;
            form.bind(cx, |values| next = values.take(slot).unwrap());
        }
        if let Some(next) = next {
            state.draft = next;
        }
        if state.save.replace(false) {
            state.committed = state.draft.clone();
        }
        if cx.tree.is_none() { return; }
        let mut requests = Vec::new();
        let trigger = state.trigger.as_ref().map(|trigger| trigger.trigger().clone());
        if let Some(request) = state.delayed.take() {
            requests.push(request);
        }
        if let Some(body) = &mut state.body {
            if body.has_request() {
                let tree = cx.tree.as_deref_mut().unwrap();
                let check = body.checkbox(FIELD).unwrap();
                assert!(!body.handle().admits_control(tree, check), "HAL421 admission retains its original update boundary");
                assert!(!body.handle().close(tree), "the membership-only structural reducer cannot close a Popover");
                assert!(matches!(
                    open_popover(tree, trigger.as_ref().unwrap(), widget(Label::new("Refused second body"))),
                    Err(PopoverOpenError::WrongOwnerScope)
                ), "the membership-only structural reducer cannot open a Popover");
            }
            while let Some(request) = body.take_request() {
                requests.push(request);
            }
        }
        if let Some(body) = &mut state.foreign_body {
            while let Some(request) = body.take_request() {
                requests.push(request);
            }
        }
        match state.navigation_before_proposal.take() {
            Some(FixtureNavigation::OpenModal) => cx.nav_open_modal(Box::new(NavigationModal)),
            Some(FixtureNavigation::CloseModal) => cx.nav_close_modal(),
            Some(FixtureNavigation::Rebuild) => cx.request_screen_rebuild(),
            None => {}
        }
        for request in requests {
            let tree = cx.tree.as_deref_mut().unwrap();
            let proposal = state.trigger.as_ref().unwrap().propose(tree, cx.app, &state.catalog, &state.preferences, request);
            match proposal {
                Err(BarCustomizationError::StaleRequest) => state.stale_refusals += 1,
                Ok(None) => {}
                Ok(Some(next)) => {
                    match state.project_preferences(tree, next) {
                        Ok(()) => {}
                        Err(BarCustomizationError::LiveDraft(FIELD)) => state.draft_refusals += 1,
                        other => panic!("unexpected fixture preference result {other:?}"),
                    }
                }
                Err(error) => panic!("unexpected fixture request refusal {error}"),
            }
            if let Some(body) = &state.body {
                body.sync_accepted(tree, &state.preferences);
            }
            if let Some(body) = &state.foreign_body {
                body.sync_accepted(tree, &state.preferences);
            }
        }
        if let Some(next) = state.owner_edit.take() {
            state.project_preferences(cx.tree.as_deref_mut().unwrap(), next).expect("accepted clean editor preference");
        }
        if state
            .body
            .as_ref()
            .is_some_and(|body| matches!(body.handle().status(), PopoverStatus::Closed(_)))
        {
            state.body = None;
        }
        if state
            .foreign_body
            .as_ref()
            .is_some_and(|body| matches!(body.handle().status(), PopoverStatus::Closed(_)))
        {
            state.foreign_body = None;
        }
    }
}

fn settle_navigation(s: &mut Scenario) {
    let f = &mut s.f;
    f.app.process_nav_queue_with_actions(&mut f.tree, &mut f.router, f.domains.primary_state_mut(), &mut f.text);
}

#[test]
fn hal422_actual_editor_draft_refusal_retirement_restore_and_stale_request() {
    let mut s = Scenario::new();
    s.f.app.context.window_views.bind_native_primary();
    let state = Rc::new(RefCell::new(DraftBars::new()));
    s.f.app.push_screen(Box::new(DraftScreen(state.clone())));
    s.f.app.rebuild_active_view(&mut s.f.tree);
    let (w, h) = (720.0, 420.0);
    let mut time = 0.0;
    settle(&mut s, &mut time, w, h);
    let field = state.borrow().field().unwrap();
    let save = state.borrow().save_handle();
    let trigger = state.borrow().trigger.as_ref().unwrap().trigger().clone();
    let field_id = id(&s, &field);
    click(&mut s, &field);
    text_input(&mut s, " actual draft");
    settle(&mut s, &mut time, w, h);
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), Some(field_id));
    let draft = state.borrow().draft.clone();
    assert_ne!(draft, "seed");
    assert!(draft.contains("actual draft"));
    click(&mut s, &trigger);
    let previous_focus = s.f.domains.primary_state().focus_manager.focused();
    settle(&mut s, &mut time, w, h);
    let (first, check) = {
        let state = state.borrow();
        let body = state.body.as_ref().unwrap();
        assert!(body.checkbox(SAVE).is_none(), "required entry has no editable control");
        (body.handle().clone(), body.checkbox(FIELD).unwrap().clone())
    };
    toggle(&mut s, &check);
    assert!(state.borrow().body.as_ref().unwrap().has_request());
    settle(&mut s, &mut time, w, h);
    assert_eq!(state.borrow().draft_refusals, 1);
    assert_eq!(state.borrow().preferences, BarPreferences::default());
    assert_eq!(state.borrow().field(), Some(field.clone()));
    assert_eq!(state.borrow().save_handle(), save);
    assert_eq!(s.f.tree.read_widget(&field, |field| field.text().to_owned()).unwrap(), draft);
    assert!(s.f.tree.read_widget(&check, Checkbox::is_checked).unwrap());
    assert_eq!(first.status(), PopoverStatus::Open);
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, w, h);
    assert_eq!(first.status(), PopoverStatus::Closed(PopoverCloseReason::Escape));
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), previous_focus);
    click(&mut s, &save);
    settle(&mut s, &mut time, w, h);
    assert_eq!(state.borrow().committed, draft);

    click(&mut s, &field);
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), Some(field_id));
    click(&mut s, &trigger);
    settle(&mut s, &mut time, w, h);
    let (check, restore) = {
        let state = state.borrow();
        let body = state.body.as_ref().unwrap();
        (body.checkbox(FIELD).unwrap().clone(), body.restore_button().clone())
    };
    toggle(&mut s, &check);
    settle(&mut s, &mut time, w, h);
    assert!(state.borrow().field().is_none());
    assert!(s.f.tree.resolve_widget(&field).is_err());
    assert_eq!(state.borrow().save_handle(), save);
    assert!(!s.f.tree.read_widget(&check, Checkbox::is_checked).unwrap());
    click(&mut s, &restore);
    settle(&mut s, &mut time, w, h);
    let restored = state.borrow().field().unwrap();
    assert_ne!(restored, field);
    assert_eq!(s.f.tree.read_widget(&restored, |field| field.text().to_owned()).unwrap(), draft);
    assert_eq!(state.borrow().preferences, BarPreferences::default());
    assert_eq!(state.borrow().save_handle(), save);
    assert!(s.f.tree.read_widget(&check, Checkbox::is_checked).unwrap());
    // Capture the real original activation, then dismiss before its deferred
    // owner can consume it. A successor with the same item cannot admit it.
    toggle(&mut s, &check);
    let delayed = state
        .borrow_mut()
        .body
        .as_mut()
        .unwrap()
        .take_request()
        .expect("actual original Checkbox activation");
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, w, h);
    assert_ne!(s.f.domains.primary_state().focus_manager.focused(), Some(field_id));
    click(&mut s, &trigger);
    settle(&mut s, &mut time, w, h);
    let successor = state.borrow().body.as_ref().unwrap().handle().clone();
    state.borrow_mut().delayed = Some(delayed);
    settle(&mut s, &mut time, w, h);
    assert_eq!(state.borrow().stale_refusals, 1);
    assert_eq!(successor.status(), PopoverStatus::Open);
    assert_eq!(state.borrow().field(), Some(restored.clone()));
    assert_eq!(state.borrow().preferences, BarPreferences::default());
    assert_eq!(state.borrow().save_handle(), save);
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, w, h);
    let foreign = state.borrow().foreign.as_ref().unwrap().trigger().clone();
    click(&mut s, &foreign);
    settle(&mut s, &mut time, w, h);
    let (foreign_body, foreign_check) = {
        let state = state.borrow();
        let body = state.foreign_body.as_ref().unwrap();
        (body.handle().clone(), body.checkbox(FIELD).unwrap().clone())
    };
    toggle(&mut s, &foreign_check);
    settle(&mut s, &mut time, w, h);
    assert_eq!(foreign_body.status(), PopoverStatus::Open);
    assert_eq!(state.borrow().stale_refusals, 2);
    assert!(s.f.tree.read_widget(&foreign_check, Checkbox::is_checked).unwrap());
    assert_eq!(state.borrow().field(), Some(restored.clone()));
    assert_eq!(state.borrow().preferences, BarPreferences::default());
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, w, h);
    // The application can also publish a saved local preference while a
    // clean live editor has focus. Exercise exact ordinary focused retirement.
    click(&mut s, &restored);
    let restored_id = id(&s, &restored);
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), Some(restored_id));
    {
        let mut state = state.borrow_mut();
        state.owner_edit = state.catalog.propose(&state.preferences, BarCustomizationIntent::SetVisible { item: FIELD, visible: false }).unwrap();
    }
    settle(&mut s, &mut time, w, h);
    assert!(s.f.tree.resolve_widget(&restored).is_err());
    assert_ne!(s.f.domains.primary_state().focus_manager.focused(), Some(restored_id));
    assert_eq!(state.borrow().save_handle(), save);
    assert_eq!(state.borrow().draft, draft);

    click(&mut s, &trigger);
    settle(&mut s, &mut time, w, h);
    let (body, check, restore) = {
        let state = state.borrow();
        let body = state.body.as_ref().unwrap();
        (body.handle().clone(), body.checkbox(FIELD).unwrap().clone(), body.restore_button().clone())
    };
    click(&mut s, &restore);
    settle(&mut s, &mut time, w, h);
    let live_field = state.borrow().field().unwrap();
    let accepted = state.borrow().preferences.clone();
    let refusals = state.borrow().stale_refusals;
    toggle(&mut s, &check);
    assert!(state.borrow().body.as_ref().unwrap().has_request());
    state.borrow_mut().navigation_before_proposal = Some(FixtureNavigation::OpenModal);
    flush(&mut s);
    assert_eq!(state.borrow().stale_refusals, refusals + 1);
    assert_eq!(state.borrow().preferences, accepted);
    assert_eq!(state.borrow().field(), Some(live_field.clone()));
    assert_eq!(state.borrow().save_handle(), save);
    assert!(s.f.tree.resolve_widget(&live_field).is_ok());
    assert!(s.f.tree.read_widget(&check, Checkbox::is_checked).unwrap());
    assert_eq!(body.status(), PopoverStatus::Open);
    assert_eq!(s.f.app.context.window_views.commands.len(), 1);
    settle_navigation(&mut s);
    settle(&mut s, &mut time, w, h);
    assert_eq!(s.f.app.modals.len(), 1);
    assert!(matches!(body.status(), PopoverStatus::Closed(_)));
    assert!(s.f.tree.resolve_widget(&check).is_err());
    assert_eq!(state.borrow().preferences, accepted);
    assert_eq!(state.borrow().field(), Some(live_field));
    assert_eq!(state.borrow().save_handle(), save);
}

#[cfg(target_os = "macos")]
pub(crate) struct BarGpuWitness {
    _tree: WidgetTree,
    pub(crate) frames: Vec<(String, u32, u32, RetainedSceneTestFrame)>,
}

#[test]
fn hal422_reducer_membership_refuses_navigation_and_settles_connected_bar() {
    let mut s = Scenario::new();
    s.f.app.context.window_views.bind_native_primary();
    let state = Rc::new(RefCell::new(DraftBars::new()));
    s.f.app.push_screen(Box::new(DraftScreen(state.clone())));
    s.f.app.rebuild_active_view(&mut s.f.tree);
    let (w, h) = (720.0, 420.0);
    let mut time = 0.0;
    settle(&mut s, &mut time, w, h);
    let field = state.borrow().field().unwrap();
    let trigger = state.borrow().trigger.as_ref().unwrap().trigger().clone();
    click(&mut s, &trigger);
    settle(&mut s, &mut time, w, h);
    let (handle, check, restore) = {
        let state = state.borrow();
        let body = state.body.as_ref().unwrap();
        (body.handle().clone(), body.checkbox(FIELD).unwrap().clone(), body.restore_button().clone())
    };
    // CloseModal for a base with no active modal is unrelated to membership.
    // This real local command must not revoke the current request.
    state.borrow_mut().navigation_before_proposal = Some(FixtureNavigation::CloseModal);
    toggle(&mut s, &check);
    settle(&mut s, &mut time, w, h);
    assert!(s.f.tree.resolve_widget(&field).is_err());
    assert_eq!(state.borrow().preferences.overrides().get(&FIELD), Some(&false));
    assert_eq!(handle.status(), PopoverStatus::Open);
    assert_eq!(s.f.app.context.window_views.commands.len(), 1);
    assert!(!s.f.app.context.window_views.has_pending_primary_base_change(
        &s.f.app.screens.stack.last().unwrap().action_lifetime,
        &s.f.app.context.nav_queue,
    ));
    settle_navigation(&mut s);
    assert!(s.f.app.modals.is_empty());
    click(&mut s, &restore);
    settle(&mut s, &mut time, w, h);
    let restored = state.borrow().field().unwrap();
    assert_eq!(state.borrow().preferences, BarPreferences::default());
    assert_ne!(restored, field);

    // Refuse the actual primary modal command both when queued during the
    // reducer and when already pending at the next reducer's entry.
    for navigation in [Some(FixtureNavigation::OpenModal), None] {
        let refusals = state.borrow().stale_refusals;
        state.borrow_mut().navigation_before_proposal = navigation;
        toggle(&mut s, &check);
        flush(&mut s);
        assert_eq!(s.f.app.context.window_views.commands.len(), 1);
        assert!(s.f.app.context.window_views.has_pending_primary_base_change(
            &s.f.app.screens.stack.last().unwrap().action_lifetime,
            &s.f.app.context.nav_queue,
        ));
        assert_eq!(state.borrow().stale_refusals, refusals + 1);
        assert_eq!(state.borrow().preferences, BarPreferences::default());
        assert_eq!(state.borrow().field(), Some(restored.clone()));
        assert!(s.f.tree.read_widget(&check, Checkbox::is_checked).unwrap());
        assert_eq!(handle.status(), PopoverStatus::Open);
    }
    settle_navigation(&mut s);
    settle(&mut s, &mut time, w, h);
    assert_eq!(s.f.app.modals.len(), 1);
    assert!(matches!(handle.status(), PopoverStatus::Closed(_)));
    assert!(s.f.tree.resolve_widget(&check).is_err());
    assert_eq!(state.borrow().preferences, BarPreferences::default());
    assert_eq!(state.borrow().field(), Some(restored));

    // Leave one genuine command from this retiring base queued. The ordinary
    // replacement and navigation owner must preserve the successor's admission
    // while refusing the retired source.
    s.f.app.context.queue_nav(NavCommand::CloseModal);
    settle_navigation(&mut s);
    settle(&mut s, &mut time, w, h);
    assert!(s.f.app.modals.is_empty());

    // The same base's real rebuild request also revokes membership before
    // the ordinary navigation and mount owners retire the current controls.
    click(&mut s, &trigger);
    settle(&mut s, &mut time, w, h);
    let (rebuild_body, rebuild_check) = {
        let state = state.borrow();
        let body = state.body.as_ref().unwrap();
        (body.handle().clone(), body.checkbox(FIELD).unwrap().clone())
    };
    let live_field = state.borrow().field().unwrap();
    for navigation in [Some(FixtureNavigation::Rebuild), None] {
        let refusals = state.borrow().stale_refusals;
        state.borrow_mut().navigation_before_proposal = navigation;
        toggle(&mut s, &rebuild_check);
        flush(&mut s);
        assert_eq!(s.f.app.context.window_views.commands.len(), 1);
        assert!(s.f.app.context.window_views.has_pending_primary_base_change(
            &s.f.app.screens.stack.last().unwrap().action_lifetime,
            &s.f.app.context.nav_queue,
        ));
        assert_eq!(state.borrow().stale_refusals, refusals + 1);
        assert_eq!(state.borrow().preferences, BarPreferences::default());
        assert_eq!(state.borrow().field(), Some(live_field.clone()));
        assert!(s.f.tree.read_widget(&rebuild_check, Checkbox::is_checked).unwrap());
        assert_eq!(rebuild_body.status(), PopoverStatus::Open);
    }
    settle_navigation(&mut s);
    settle(&mut s, &mut time, w, h);
    assert!(matches!(rebuild_body.status(), PopoverStatus::Closed(_)));
    assert!(s.f.tree.resolve_widget(&live_field).is_err());
    assert_ne!(state.borrow().field(), Some(live_field));
    assert_eq!(state.borrow().preferences, BarPreferences::default());

    state.borrow_mut().navigation_before_proposal = Some(FixtureNavigation::OpenModal);
    flush(&mut s);
    assert_eq!(s.f.app.context.window_views.commands.len(), 1);
    use actual_example::{PALETTE, PIN_APPLY, PIN_CLOSE, TOOL, tests::ObservedWorkspace};
    let workspace = ObservedWorkspace::new();
    drop(s.f.app.replace_screen(Box::new(workspace.clone())));
    s.f.app.rebuild_active_view(&mut s.f.tree);
    settle(&mut s, &mut time, 1100.0, 850.0);
    assert_eq!(s.f.app.context.window_views.commands.len(), 1);
    assert!(!s.f.app.context.window_views.has_pending_primary_base_change(
        &s.f.app.screens.stack.last().unwrap().action_lifetime,
        &s.f.app.context.nav_queue,
    ));
    let status = workspace.bar(false);
    let pins = workspace.bar(true);
    let tool = workspace.selector(TOOL).unwrap();
    let palette = workspace.selector(PALETTE).unwrap();
    let apply = workspace.action(true, PIN_APPLY).unwrap();
    let records = workspace.records();
    click(&mut s, &status.trigger);
    settle(&mut s, &mut time, 1100.0, 850.0);
    let (status_body, check, _) = workspace.popup(false, PALETTE);
    toggle(&mut s, &check.unwrap());
    settle(&mut s, &mut time, 1100.0, 850.0);
    assert_eq!(workspace.preferences(false).overrides().get(&PALETTE), Some(&false));
    assert!(s.f.tree.resolve_widget(&palette).is_err());
    assert_eq!(workspace.selector(TOOL), Some(tool));
    assert_eq!(status_body.status(), PopoverStatus::Open);
    assert_eq!(s.f.app.context.window_views.commands.len(), 1);
    settle_navigation(&mut s);
    assert!(s.f.app.modals.is_empty());
    assert_eq!(status_body.status(), PopoverStatus::Open);
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, 1100.0, 850.0);
    click(&mut s, &pins.trigger);
    settle(&mut s, &mut time, 1100.0, 850.0);
    let (pins_body, check, _) = workspace.popup(true, PIN_CLOSE);
    let check = check.unwrap();
    toggle(&mut s, &check);
    settle(&mut s, &mut time, 1100.0, 850.0);
    assert_eq!(workspace.bar(true).ids, vec![PIN_APPLY, PIN_CLOSE]);
    assert_eq!(workspace.action(true, PIN_APPLY), Some(apply));
    assert_eq!(workspace.records(), records);
    assert_eq!(workspace.preferences(false).overrides().get(&PALETTE), Some(&false));
    assert_eq!(pins_body.status(), PopoverStatus::Open);

    // The existing unbound primary queue also owns base-retiring navigation.
    // A real request to unpin Close cannot publish ahead of this replacement.
    let accepted_pins = workspace.preferences(true);
    let close = workspace.action(true, PIN_CLOSE).unwrap();
    toggle(&mut s, &check);
    s.f.app.context.queue_nav(NavCommand::ReplaceScreen(Box::new(NavigationModal)));
    flush(&mut s);
    assert_eq!(workspace.preferences(true), accepted_pins);
    assert_eq!(workspace.action(true, PIN_CLOSE), Some(close.clone()));
    assert!(s.f.tree.resolve_widget(&close).is_ok());
    assert!(s.f.tree.read_widget(&check, Checkbox::is_checked).unwrap());
    settle_navigation(&mut s);
    settle(&mut s, &mut time, 1100.0, 850.0);
    assert!(matches!(pins_body.status(), PopoverStatus::Closed(_)));
    assert!(s.f.tree.resolve_widget(&close).is_err());
    assert_eq!(workspace.preferences(true), accepted_pins);
}

#[cfg(target_os = "macos")]
fn capture_frame(s: &mut Scenario, time: &mut f64, frames: &mut Vec<(String, u32, u32, RetainedSceneTestFrame)>, name: &str, width: u32, height: u32) {
    let scene = settle(s, time, width as f32, height as f32);
    frames.push((name.to_owned(), width, height, scene));
}

#[cfg(target_os = "macos")]
pub(crate) fn hal422_render_witness(theme: Theme, full_workflow: bool) -> BarGpuWitness {
    use actual_example::{INSPECTION, PALETTE, PIN_APPLY, PIN_CLOSE, STATUS_APPLY, STATUS_READOUT, TOOL, tests::ObservedWorkspace};
    let mut s = Scenario::new();
    s.f.app.context.theme = theme;
    let workspace = ObservedWorkspace::new();
    s.f.app.push_screen(Box::new(workspace.clone()));
    s.f.app.rebuild_active_view(&mut s.f.tree);
    let mut time = 0.0;
    let (wide, narrow, height) = (1100, 380, 850);
    let mut w = wide;
    let mut frames = Vec::new();
    capture_frame(&mut s, &mut time, &mut frames, "roomy-default", w, height);
    let status = workspace.bar(false);
    let pins = workspace.bar(true);
    assert_eq!(header_rows(&s, &pins.root), 1, "roomy header retains its compact single row");
    let label = workspace.readout(STATUS_READOUT).unwrap();
    let palette = workspace.selector(PALETTE).unwrap();
    let tool = workspace.selector(TOOL).unwrap();
    let inspection = workspace.readout(INSPECTION).unwrap();
    let apply = workspace.action(true, PIN_APPLY).unwrap();
    let status_apply = workspace.action(false, STATUS_APPLY).unwrap();
    let editor = workspace.editor();
    assert!(s.f.tree.read_widget(&label, |label| !label.focusable() && !label.hit_testable()).unwrap());
    assert!(s.f.tree.read_widget(&apply, |button| !button.is_enabled()).unwrap());
    for handle in [&status.trigger, &pins.trigger, &apply, &status_apply] {
        assert!(visible(&s, handle).is_some());
    }
    let original_records = workspace.records();
    if full_workflow {
        for selector in [&palette, &tool] {
            let rect = visible(&s, selector).expect("roomy actual selector");
            let point = Point::new(rect.right() - 8.0, rect.center().y);
            assert_eq!(s.f.tree.hit_test_for_routing_in_root(point.x, point.y, Some(s.f.root)).unwrap().0.widget_id, id(&s, selector));
            s.click(point);
            settle(&mut s, &mut time, w as f32, height as f32);
        }
        assert_eq!(workspace.modes(), (1, 1));
        assert!(s.f.tree.read_widget(&label, |label| label.text.contains("Palette: 1 · Tool: 1")).unwrap());
        let editor_node = s.f.tree.resolve_widget(&editor).unwrap();
        let input =
            s.f.tree
                .children(editor_node)
                .into_iter()
                .find_map(|node| s.f.tree.widget_handle::<TextField>(node).ok())
                .unwrap();
        click(&mut s, &input);
        text_input(&mut s, " HAL422");
        settle(&mut s, &mut time, w as f32, height as f32);
        let records = workspace.records();
        assert_eq!(records.0, original_records.0);
        assert!(records.1[0].1.contains("HAL422"));
        assert_ne!(records.1[0].1, records.1[0].2);
        assert_eq!(records.1[1], original_records.1[1]);
        assert!(s.f.tree.read_widget(&apply, Button::is_enabled).unwrap());
    }
    let before_customization = workspace.records();
    click(&mut s, &status.trigger);
    settle(&mut s, &mut time, w as f32, height as f32);
    let (status_body, check, _) = workspace.popup(false, PALETTE);
    let check = check.unwrap();
    assert!(s.f.tree.read_widget(&check, Checkbox::is_checked).unwrap());
    toggle(&mut s, &check);
    capture_frame(&mut s, &mut time, &mut frames, "roomy-status-customization", w, height);
    assert_eq!(status_body.status(), PopoverStatus::Open);
    assert!(!s.f.tree.read_widget(&check, Checkbox::is_checked).unwrap());
    assert!(workspace.selector(PALETTE).is_none());
    assert!(s.f.tree.resolve_widget(&palette).is_err());
    assert_eq!(workspace.selector(TOOL), Some(tool.clone()));
    assert_eq!(workspace.readout(STATUS_READOUT), Some(label.clone()));
    assert_eq!(workspace.readout(INSPECTION), Some(inspection.clone()));
    assert_eq!(workspace.action(false, STATUS_APPLY), Some(status_apply.clone()));
    assert_eq!(workspace.action(true, PIN_APPLY), Some(apply.clone()));
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, w as f32, height as f32);
    assert_eq!(status_body.status(), PopoverStatus::Closed(PopoverCloseReason::Escape));
    click(&mut s, &pins.trigger);
    settle(&mut s, &mut time, w as f32, height as f32);
    let (pin_body, check, _) = workspace.popup(true, PIN_CLOSE);
    let check = check.unwrap();
    assert!(!s.f.tree.read_widget(&check, Checkbox::is_checked).unwrap());
    toggle(&mut s, &check);
    capture_frame(&mut s, &mut time, &mut frames, "roomy-pinned-customization", w, height);
    assert_eq!(pin_body.status(), PopoverStatus::Open);
    assert!(s.f.tree.read_widget(&check, Checkbox::is_checked).unwrap());
    assert_eq!(workspace.bar(true).ids, vec![PIN_APPLY, PIN_CLOSE]);
    assert_eq!(header_rows(&s, &pins.root), 1, "pinning preserves compact roomy header allocation");
    let close = workspace.action(true, PIN_CLOSE).unwrap();
    let pinned_preferences = workspace.preferences(true);
    assert_eq!(workspace.preferences(false).overrides().get(&PALETTE), Some(&false));
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, w as f32, height as f32);
    click(&mut s, &status.trigger);
    settle(&mut s, &mut time, w as f32, height as f32);
    let (_, _, restore) = workspace.popup(false, PALETTE);
    click(&mut s, &restore);
    settle(&mut s, &mut time, w as f32, height as f32);
    let restored_palette = workspace.selector(PALETTE).unwrap();
    assert_ne!(restored_palette, palette);
    assert_eq!(
        s.f.tree
            .read_widget(&restored_palette, crate::widgets::segmented_control::SegmentedControl::selected)
            .unwrap(),
        workspace.modes().0
    );
    assert_eq!(workspace.preferences(false), BarPreferences::default());
    assert_eq!(workspace.preferences(true), pinned_preferences);
    assert_eq!(workspace.action(true, PIN_CLOSE), Some(close.clone()));
    assert_eq!(workspace.action(true, PIN_APPLY), Some(apply.clone()));
    assert_eq!(workspace.selector(TOOL), Some(tool.clone()));
    assert_eq!(workspace.records(), before_customization);
    assert_eq!(workspace.editor(), editor);
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, w as f32, height as f32);
    if full_workflow {
        click(&mut s, &apply);
        settle(&mut s, &mut time, w as f32, height as f32);
        let after = workspace.records();
        assert_eq!(after.0, before_customization.0);
        assert_eq!(after.1[0].1, before_customization.1[0].1);
        assert_eq!(after.1[0].1, after.1[0].2);
        assert_eq!(after.1[1], before_customization.1[1]);
        assert_eq!(after.1[0].3, before_customization.1[0].3);
    }

    w = narrow;
    let saved_records = workspace.records();
    capture_frame(&mut s, &mut time, &mut frames, "narrow-start", w, height);
    assert!(header_rows(&s, &pins.root) > 1, "narrow header retains ordinary wrapping");
    assert_eq!(workspace.bar(false).ids, status.ids);
    assert_eq!(workspace.bar(true).ids, vec![PIN_APPLY, PIN_CLOSE]);
    assert_eq!(workspace.preferences(true), pinned_preferences);
    assert!(!s.f.tree.read_widget(&apply, Button::is_enabled).unwrap());
    assert_eq!(workspace.action(false, STATUS_APPLY), Some(status_apply.clone()));
    assert_eq!(workspace.bar(false).trigger, status.trigger);
    assert_eq!(workspace.bar(true).trigger, pins.trigger);
    assert!(visible(&s, &status.trigger).is_some());
    assert!(visible(&s, &pins.trigger).is_some());
    assert!(visible(&s, &label).is_some());
    reach_horizontal(&mut s, &mut time, &pins.strip, &close, w, height);
    let pinned_scroll = s.f.tree.cumulative_scroll_offset(s.f.tree.resolve_widget(&close).unwrap()).0;
    assert!(pinned_scroll > 0.0, "narrow pinned viewport exposes Close by ordinary horizontal scrolling");
    assert_eq!(s.f.tree.cumulative_scroll_offset(s.f.tree.resolve_widget(&pins.trigger).unwrap()).0, 0.0);
    reach_horizontal(&mut s, &mut time, &status.strip, &tool, w, height);
    if full_workflow {
        let current_editor = workspace.editor();
        let editor_node = s.f.tree.resolve_widget(&current_editor).unwrap();
        let input =
            s.f.tree
                .children(editor_node)
                .into_iter()
                .find_map(|node| s.f.tree.widget_handle::<TextField>(node).ok())
                .unwrap();
        click(&mut s, &input);
        text_input(&mut s, " narrow");
        settle(&mut s, &mut time, w as f32, height as f32);
        let records = workspace.records();
        assert!(records.1[0].1.contains(" narrow"));
        assert_ne!(records.1[0].1, records.1[0].2);
        assert!(s.f.tree.read_widget(&status_apply, Button::is_enabled).unwrap());
    }
    let viewport = visible(&s, &status.strip).unwrap();
    let before = s.f.tree.cumulative_scroll_offset(s.f.tree.resolve_widget(&status_apply).unwrap()).0;
    wheel(&mut s, viewport.center(), -2000.0);
    capture_frame(&mut s, &mut time, &mut frames, "narrow-end", w, height);
    let after = s.f.tree.cumulative_scroll_offset(s.f.tree.resolve_widget(&status_apply).unwrap()).0;
    assert!(after >= before && after > 0.0);
    assert!(visible(&s, &status_apply).is_some(), "required end-group action reachable");
    assert!(visible(&s, &status.trigger).is_some(), "customization trigger is outside the scrolling content");
    assert_eq!(s.f.tree.cumulative_scroll_offset(s.f.tree.resolve_widget(&status.trigger).unwrap()).0, 0.0);
    let mut expected = saved_records.clone();
    if full_workflow {
        let dirty = workspace.records();
        click(&mut s, &status_apply);
        settle(&mut s, &mut time, w as f32, height as f32);
        expected.1[0].1.clone_from(&dirty.1[0].1);
        expected.1[0].2.clone_from(&dirty.1[0].1);
        assert_eq!(workspace.records(), expected);
    }
    click(&mut s, &status.trigger);
    capture_frame(&mut s, &mut time, &mut frames, "narrow-status-popup", w, height);
    let (handle, _, _) = workspace.popup(false, PALETTE);
    assert_eq!(handle.status(), PopoverStatus::Open);
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, w as f32, height as f32);
    click(&mut s, &pins.trigger);
    capture_frame(&mut s, &mut time, &mut frames, "narrow-pinned-popup", w, height);
    let (handle, check, _) = workspace.popup(true, PIN_APPLY);
    assert_eq!(handle.status(), PopoverStatus::Open);
    assert!(s.f.tree.read_widget(&check.unwrap(), Checkbox::is_checked).unwrap(), "disabled Apply remains offered and pinned");
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, w as f32, height as f32);
    assert_eq!(workspace.records(), expected);
    assert_eq!(workspace.preferences(true), pinned_preferences);
    println!("HAL422 actual workspace {wide}/{narrow}: pinned scroll {pinned_scroll}, status scroll {before} -> {after}, retained Tool/Apply and independent preferences");
    BarGpuWitness { _tree: s.f.tree, frames }
}
