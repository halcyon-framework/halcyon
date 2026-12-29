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
    let mut last_publication = None;
    for _ in 0..10 {
        *time += 0.1;
        s.frames.advance_transition_time(*time);
        flush(s);
        let frame = s.frame_once(width, height);
        if !frame.needs_next_frame && !s.frames.transition_layer.timeline().has_active_animations() {
            // Idle frame_once returns the cached root composition, which omits
            // window popups appended to the actual published scene.
            return if frame.scene_built { frame } else { last_publication.unwrap_or(frame) };
        }
        if frame.scene_built {
            last_publication = Some(frame);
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

#[cfg(target_os = "macos")]
pub(crate) fn records_trigger_render_witness(theme: Theme, width: u32) -> BarGpuWitness {
    use crate::{
        core::{
            paint::LAYER_CONTENT,
            scene::SceneNode,
            theme::{ControlChromeCategory, RadiusSpec},
        },
        model::{
            dropdown_menu::{DropdownMenuHandle, dropdown_menu_handle},
            menu_item::MenuItem,
        },
        widgets::{combo_box::ComboBox, dropdown_menu::DropdownMenu},
    };
    type Handles = (WidgetHandle<DropdownMenu>, WidgetHandle<Button>, WidgetHandle<ComboBox>);
    struct Comparison {
        handles:    Rc<RefCell<Option<Handles>>>,
        controller: DropdownMenuHandle,
        width:      f32,
    }
    impl Screen for Comparison {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            let mut menu = DropdownMenu::new(self.controller.clone(), "Menu actions");
            menu.set_actions(vec![MenuItem::ActionRow {
                id:       1,
                label:    "First command".into(),
                icon:     None,
                shortcut: None,
                disabled: false,
                submenu:  None,
            }]);
            let mut choice = ComboBox::simple(vec!["Choice".into()]);
            choice.set_text_input_enabled(false);
            let params = FlexParams::fixed((self.width - 40.0) / 3.0);
            let handles = cx
                .mount(flex(
                    Flex::row()
                        .with_spacing(8.0)
                        .with_padding(EdgeInsets::all(12.0))
                        .with_align_items(Alignment::Start),
                    (
                        widget(menu).with_flex(params).capture(),
                        widget(Button::with_text("Action")).with_flex(params).capture(),
                        widget(choice).with_flex(params).capture(),
                    ),
                ))
                .unwrap();
            self.handles.replace(Some(handles));
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    let mut s = Scenario::new();
    s.f.app.context.window_views.bind_native_primary();
    s.f.app.context.theme = theme;
    let handles = Rc::new(RefCell::new(None));
    let (controller, _) = dropdown_menu_handle();
    s.f.app.push_screen(Box::new(Comparison {
        handles:    handles.clone(),
        controller: controller.clone(),
        width:      width as f32,
    }));
    s.f.app.rebuild_active_view(&mut s.f.tree);
    let (menu, button, choice) = handles.borrow().clone().unwrap();
    let mut frames = Vec::new();
    let mut time = 0.0;
    capture_frame(&mut s, &mut time, &mut frames, "rest", width, 200);
    let rect = visible(&s, &menu).unwrap();
    s.raw(RawInputEvent::PointerMoved {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        device:    PointerDevice::Mouse,
        position:  rect.center(),
        delta:     (0.0, 0.0),
    });
    capture_frame(&mut s, &mut time, &mut frames, "hover", width, 200);
    s.key(KeyCode::Tab);
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), Some(id(&s, &menu)));
    capture_frame(&mut s, &mut time, &mut frames, "focus", width, 200);
    let theme = &s.f.app.context.theme;
    let radius = theme
        .chrome_radius(ControlChromeCategory::RaisedClickable, theme.radii.s, false)
        .min(rect.width.max(0.0) * 0.5)
        .min(rect.height.max(0.0) * 0.5);
    let fragment = s.frames.local_fragment(id(&s, &menu)).unwrap();
    let surface = fragment
        .iter()
        .find_map(|node| match node {
            SceneNode::RoundedRect(node) if node.z_index == LAYER_CONTENT => Some(node),
            _ => None,
        })
        .expect("actual trigger face");
    let border = fragment.iter().find_map(|node| match node {
        SceneNode::BorderRect(node) if node.z_index == LAYER_CONTENT + 1 => Some(node.radius),
        _ => None,
    });
    let focus = fragment
        .iter()
        .find_map(|node| match node {
            SceneNode::BorderRect(node) if node.z_index == LAYER_CONTENT + 4 => Some(node),
            _ => None,
        })
        .expect("actual focused trigger has its own cue");
    assert_eq!(surface.radius, radius, "actual retained trigger surface uses the admitted contour");
    assert_eq!(border, Some(radius), "actual retained trigger border uses the same contour");
    if theme.desktop_button() && theme.ordinary_control_focus() && theme.radii.s == RadiusSpec::default().s {
        assert_eq!(focus.rect, surface.rect.expand(-1.0));
        assert_eq!(focus.radius, (radius - 1.0).max(0.0));
        assert_eq!(focus.border_width, 2.0);
    } else {
        assert_eq!(focus.radius, radius, "authored and Light cues retain their contour");
    }
    if theme.geometry.button.radius == 0.0 && theme.radii.s > 0.0 {
        assert!(
            surface.radius > 0.0 && border.unwrap() > 0.0 && focus.radius > 0.0,
            "zero legacy Button geometry does not erase the actual rounded surface/border/focus"
        );
    }
    println!(
        "RECORDS trigger width={width}, requested surface radius={}, legacy button radius={}, palette={}, admitted={radius}",
        theme.radii.s, theme.geometry.button.radius, theme.radii.r0
    );
    click(&mut s, &menu);
    capture_frame(&mut s, &mut time, &mut frames, "open", width, 200);
    assert!(controller.borrow().is_open());
    assert_eq!(visible(&s, &menu).unwrap(), rect, "opening does not move its trigger");
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, width as f32, 200.0);
    assert!(!controller.borrow().is_open());
    s.f.tree.request_widget_enabled_handle(&menu, false).unwrap();
    s.f.tree.request_widget_enabled_handle(&button, false).unwrap();
    s.f.tree.request_widget_enabled_handle(&choice, false).unwrap();
    capture_frame(&mut s, &mut time, &mut frames, "disabled", width, 200);
    s.click(rect.center());
    settle(&mut s, &mut time, width as f32, 200.0);
    assert!(!controller.borrow().is_open());
    BarGpuWitness { _tree: s.f.tree, frames }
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

use actual_example::{
    presets::{COMPACT_PRESET, DEFAULT_PRESET, PanePreference, PresetError, PresetId, PresetIntent},
    tests::{ObservedWorkspace, PresetControls},
};
use crate::widgets::{TabBar, TabId, split_pane::{SplitPane, SplitPaneSide}};

fn open_preset_menu(s: &mut Scenario, workspace: &ObservedWorkspace, time: &mut f64, w: f32, h: f32) -> RetainedSceneTestFrame {
    let menu = workspace.preset_controls().menu;
    click(s, &menu);
    let frame = settle(s, time, w, h);
    assert!(s.f.tree.read_widget(&menu, crate::widgets::dropdown_menu::DropdownMenu::window_menu_open).unwrap());
    frame
}

fn choose_open_preset(s: &mut Scenario, workspace: &ObservedWorkspace, intent: PresetIntent, time: &mut f64, w: f32, h: f32) {
    for _ in 0..=workspace.preset_menu_position(intent) { s.key(KeyCode::Down); }
    s.key(KeyCode::Enter);
    settle(s, time, w, h);
    assert!(!s.f.tree.read_widget(&workspace.preset_controls().menu, crate::widgets::dropdown_menu::DropdownMenu::window_menu_open).unwrap());
}

fn choose_preset(s: &mut Scenario, workspace: &ObservedWorkspace, intent: PresetIntent, time: &mut f64, w: f32, h: f32) {
    open_preset_menu(s, workspace, time, w, h);
    choose_open_preset(s, workspace, intent, time, w, h);
}

fn current_pane(s: &Scenario, workspace: &ObservedWorkspace) -> PanePreference {
    s.f.tree.read_widget(&workspace.preset_controls().split, |pane| PanePreference {
        placement: pane.placement(), ratios: pane.preferred_ratios().unwrap(),
    }).unwrap()
}

fn assert_arrangement(s: &Scenario, workspace: &ObservedWorkspace, id: PresetId) {
    let saved = workspace.saved_presets().into_iter().find(|preset| preset.id == id).unwrap();
    assert_eq!(current_pane(s, workspace), saved.arrangement.pane);
    assert_eq!(workspace.preferences(false), saved.arrangement.status);
    assert_eq!(workspace.preferences(true), saved.arrangement.pinned);
    assert_eq!(workspace.active_preset(), id);
    assert_eq!(s.f.tree.read_widget(&workspace.preset_controls().label, |label| label.text.to_string()).unwrap(), format!("Workspace: {}", saved.name));
    let controls = workspace.preset_controls();
    let body = visible(s, &controls.body).unwrap();
    if saved.arrangement.pane.placement.collapsed {
        assert!(!s.f.tree.participates_in_frame(s.f.tree.resolve_widget(&controls.inspector).unwrap()));
    } else {
        let inspector = visible(s, &controls.inspector).unwrap();
        match saved.arrangement.pane.placement.side {
            SplitPaneSide::Left => assert!(inspector.right() <= body.x),
            SplitPaneSide::Right => assert!(body.right() <= inspector.x),
            SplitPaneSide::Bottom => assert!(body.bottom() <= inspector.y),
        }
    }
}

fn choose_tab(s: &mut Scenario, handle: &WidgetHandle<TabBar>, tab: TabId) {
    let node = s.f.tree.resolve_widget(handle).unwrap();
    let geometry = s.f.tree.own_presentation_geometry(node, s.scale).unwrap();
    let local = s.f.tree.read_widget(handle, |bar| bar.primary_rect(tab)).unwrap().unwrap();
    let rect = local.translate(geometry.rect.x - geometry.cumulative_scroll.0, geometry.rect.y - geometry.cumulative_scroll.1);
    let point = rect.intersection(&geometry.clip).unwrap().intersection(&geometry.root_viewport).unwrap().center();
    assert_eq!(s.f.tree.hit_test_for_routing_in_root(point.x, point.y, Some(s.f.root)).unwrap().0.widget_id, id(s, handle));
    s.click(point);
}

fn select_view(s: &mut Scenario, workspace: &ObservedWorkspace, index: u32) {
    let body = s.f.tree.resolve_widget(&workspace.preset_controls().body).unwrap();
    let handle = s.f.tree.iter_nodes().find_map(|(node, _)| {
        if s.f.tree.is_descendant_or_same(node, body) { s.f.tree.widget_handle::<TabBar>(node).ok() } else { None }
    }).unwrap();
    choose_tab(s, &handle, TabId(index));
}

fn select_record(s: &mut Scenario, workspace: &ObservedWorkspace, record: u32) {
    let close = s.f.tree.resolve_widget(&workspace.document_close(record)).unwrap();
    let tab = s.f.tree.widget_handle::<TabBar>(s.f.tree.parent(close).unwrap()).unwrap();
    choose_tab(s, &tab, TabId(record));
}

fn edit_group_note(s: &mut Scenario, workspace: &ObservedWorkspace, text: &str, time: &mut f64, w: f32, h: f32) {
    click(s, &workspace.preset_controls().details);
    settle(s, time, w, h);
    let occurrence = workspace.group_details().expect("actual open group details");
    assert_eq!(occurrence.status(), PopoverStatus::Open);
    let column = s.f.tree.iter_nodes().find_map(|(node, widget)| {
        widget.widget.as_any().downcast_ref::<Label>().filter(|label| label.text.ends_with("— Group note"))?;
        s.f.tree.parent(node)
    }).unwrap();
    let note = s.f.tree.children(column).into_iter().find_map(|node| s.f.tree.widget_handle::<TextField>(node).ok()).unwrap();
    click(s, &note);
    if s.f.domains.primary_state().keyboard_mode == KeyboardAuthorityMode::Navigation { s.key(KeyCode::Enter); }
    text_input(s, text);
    settle(s, time, w, h);
    assert_eq!(s.f.tree.read_widget(&note, |field| field.text().to_owned()).unwrap(), text);
    s.key(KeyCode::Escape);
    settle(s, time, w, h);
    if occurrence.status() == PopoverStatus::Open {
        s.key(KeyCode::Escape);
        settle(s, time, w, h);
    }
    assert!(matches!(occurrence.status(), PopoverStatus::Closed(_)));
}

fn begin_split_drag(s: &mut Scenario, controls: &PresetControls, side: SplitPaneSide, delta: f32) -> Point {
    let body = visible(s, &controls.body).unwrap();
    let inspector = visible(s, &controls.inspector).unwrap();
    let point = match side {
        SplitPaneSide::Left => Point::new((inspector.right() + body.x) * 0.5, body.center().y),
        SplitPaneSide::Right => Point::new((body.right() + inspector.x) * 0.5, body.center().y),
        SplitPaneSide::Bottom => Point::new(body.center().x, (body.bottom() + inspector.y) * 0.5),
    };
    assert_eq!(s.f.tree.hit_test_for_routing_in_root(point.x, point.y, Some(s.f.root)).unwrap().0.widget_id, id(s, &controls.split));
    s.pointer(point, true);
    assert!(s.f.tree.read_widget(&controls.split, SplitPane::is_resize_active).unwrap());
    let (dx, dy) = if side == SplitPaneSide::Bottom { (0.0, delta) } else { (delta, 0.0) };
    let moved = Point::new(point.x + dx, point.y + dy);
    s.raw(RawInputEvent::PointerMoved { window_id: WindowId::PRIMARY, time: Instant::now(), device: PointerDevice::Mouse, position: moved, delta: (dx, dy) });
    moved
}

#[test]
fn hal423_records_workspace_presets_settle_atomically() {
    use actual_example::{PALETTE, PIN_APPLY, PIN_CLOSE, STATUS_APPLY, STATUS_READOUT, TOOL};
    let mut s = Scenario::new();
    s.f.app.context.window_views.bind_native_primary();
    let workspace = ObservedWorkspace::new();
    s.f.app.push_screen(Box::new(workspace.clone()));
    s.f.app.rebuild_active_view(&mut s.f.tree);
    let (w, h) = (1100.0, 850.0);
    let mut time = 0.0;
    settle(&mut s, &mut time, w, h);
    assert_arrangement(&s, &workspace, DEFAULT_PRESET);
    let initial = workspace.preset_controls();
    let status = workspace.bar(false);
    let pins = workspace.bar(true);
    let tool = workspace.selector(TOOL).unwrap();
    let apply = workspace.action(true, PIN_APPLY).unwrap();
    let status_apply = workspace.action(false, STATUS_APPLY).unwrap();
    let status_label = workspace.readout(STATUS_READOUT).unwrap();
    for selector in [workspace.selector(PALETTE).unwrap(), tool.clone()] {
        let rect = visible(&s, &selector).unwrap();
        s.click(Point::new(rect.right() - 8.0, rect.center().y));
        settle(&mut s, &mut time, w, h);
    }
    assert_eq!(workspace.modes(), (1, 1));
    select_view(&mut s, &workspace, 1);
    settle(&mut s, &mut time, w, h);
    click(&mut s, &workspace.preset_controls().input.unwrap());
    text_input(&mut s, " preserved draft λ");
    settle(&mut s, &mut time, w, h);
    click(&mut s, &workspace.document_close(1));
    settle(&mut s, &mut time, w, h);
    assert!(s.f.tree.read_widget(&status_label, |label| label.text.contains("Close refused: Record 1")).unwrap());
    select_record(&mut s, &workspace, 2);
    settle(&mut s, &mut time, w, h);
    select_view(&mut s, &workspace, 2);
    settle(&mut s, &mut time, w, h);
    click(&mut s, &workspace.preset_controls().input.unwrap());
    text_input(&mut s, " applied second");
    settle(&mut s, &mut time, w, h);
    click(&mut s, &apply);
    settle(&mut s, &mut time, w, h);
    assert_eq!(workspace.records().1[1].1, workspace.records().1[1].2);
    select_record(&mut s, &workspace, 1);
    settle(&mut s, &mut time, w, h);
    let records = workspace.records();
    assert_eq!(records.0, Some(1));
    assert_eq!(records.1.len(), 2);
    assert_eq!((records.1[0].3, records.1[1].3), (1, 2));
    assert!(records.1[0].1.contains("preserved draft λ"));
    assert_ne!(records.1[0].1, records.1[0].2);
    edit_group_note(&mut s, &workspace, "Edit note", &mut time, w, h);
    choose_tab(&mut s, &workspace.preset_controls().category, TabId(1));
    settle(&mut s, &mut time, w, h);
    edit_group_note(&mut s, &workspace, "Inspect note", &mut time, w, h);
    let notes = workspace.notes();
    assert_eq!(notes, ["Edit note", "Inspect note"]);

    click(&mut s, &status.trigger);
    settle(&mut s, &mut time, w, h);
    toggle(&mut s, &workspace.popup(false, PALETTE).1.unwrap());
    settle(&mut s, &mut time, w, h);
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, w, h);
    click(&mut s, &pins.trigger);
    settle(&mut s, &mut time, w, h);
    toggle(&mut s, &workspace.popup(true, PIN_CLOSE).1.unwrap());
    settle(&mut s, &mut time, w, h);
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, w, h);
    choose_preset(&mut s, &workspace, PresetIntent::Place(SplitPaneSide::Left), &mut time, w, h);
    let left = workspace.preset_controls();
    assert_eq!(left.split, initial.split);
    assert_eq!(left.inspector, initial.inspector);
    let before = current_pane(&s, &workspace);
    let before_extent = visible(&s, &left.body).unwrap().width;
    let moved = begin_split_drag(&mut s, &left, SplitPaneSide::Left, 65.0);
    settle(&mut s, &mut time, w, h);
    assert!((visible(&s, &left.body).unwrap().width - before_extent).abs() > 20.0);
    assert_eq!(current_pane(&s, &workspace), before);
    let preview = workspace.capture_on_update("Settled during preview");
    flush(&mut s);
    let preview_id = preview.borrow_mut().take().unwrap().unwrap();
    assert_eq!(workspace.saved_presets().iter().find(|preset| preset.id == preview_id).unwrap().arrangement.pane, before);
    assert!(s.f.tree.read_widget(&left.split, SplitPane::is_resize_active).unwrap());
    let active_refusal = workspace.apply_on_update(left.target.clone(), DEFAULT_PRESET, |_| panic!("active resize must refuse before preparation"));
    flush(&mut s);
    assert!(matches!(active_refusal.borrow_mut().take().unwrap(), Err(PresetError::ActiveResize)));
    assert_eq!(workspace.active_preset(), DEFAULT_PRESET);
    s.pointer(moved, false);
    settle(&mut s, &mut time, w, h);
    let left_pane = current_pane(&s, &workspace);
    assert_ne!(left_pane.ratios.horizontal(), before.ratios.horizontal());
    assert_eq!(left_pane.ratios.vertical(), before.ratios.vertical());

    choose_preset(&mut s, &workspace, PresetIntent::Capture, &mut time, w, h);
    let form = workspace.name_controls().unwrap();
    click(&mut s, &form.input);
    text_input(&mut s, "Default");
    click(&mut s, &form.capture);
    settle(&mut s, &mut time, w, h);
    assert_eq!(s.f.tree.read_widget(&form.input, |input| input.text().to_owned()).unwrap(), "Default");
    assert!(s.f.tree.read_widget(&form.message, |label| label.text.contains("already saved")).unwrap());
    click(&mut s, &form.input);
    s.key(KeyCode::End);
    text_input(&mut s, " left");
    click(&mut s, &form.capture);
    settle(&mut s, &mut time, w, h);
    assert!(workspace.name_controls().is_none());
    let first = workspace.saved_presets().last().unwrap().clone();
    assert_eq!(first.name, "Default left");
    assert_eq!(first.arrangement.pane, left_pane);
    assert_eq!(workspace.active_preset(), DEFAULT_PRESET);
    let retired_parent = form.root;
    assert!(s.f.tree.resolve_widget(&retired_parent).is_err());

    choose_preset(&mut s, &workspace, PresetIntent::Place(SplitPaneSide::Bottom), &mut time, w, h);
    let moved = begin_split_drag(&mut s, &workspace.preset_controls(), SplitPaneSide::Bottom, -48.0);
    s.pointer(moved, false);
    settle(&mut s, &mut time, w, h);
    choose_preset(&mut s, &workspace, PresetIntent::Collapse(true), &mut time, w, h);
    assert!(!s.f.tree.participates_in_frame(s.f.tree.resolve_widget(&initial.inspector).unwrap()));
    click(&mut s, &status.trigger);
    settle(&mut s, &mut time, w, h);
    click(&mut s, &workspace.popup(false, PALETTE).2);
    settle(&mut s, &mut time, w, h);
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, w, h);
    click(&mut s, &pins.trigger);
    settle(&mut s, &mut time, w, h);
    toggle(&mut s, &workspace.popup(true, PIN_CLOSE).1.unwrap());
    settle(&mut s, &mut time, w, h);
    s.key(KeyCode::Escape);
    settle(&mut s, &mut time, w, h);
    choose_preset(&mut s, &workspace, PresetIntent::Capture, &mut time, w, h);
    let form = workspace.name_controls().unwrap();
    click(&mut s, &form.input);
    text_input(&mut s, "Bottom focus");
    click(&mut s, &form.capture);
    settle(&mut s, &mut time, w, h);
    assert!(workspace.name_controls().is_none());
    let second = workspace.saved_presets().last().unwrap().clone();
    assert_eq!(second.name, "Bottom focus");
    assert_ne!(first.arrangement, second.arrangement);
    assert_eq!(workspace.active_preset(), DEFAULT_PRESET);
    let old = workspace.preset_controls();
    let palette = workspace.selector(PALETTE).unwrap();
    let saved = workspace.saved_presets();
    let old_status = workspace.bar(false).ids;
    let old_pins = workspace.bar(true).ids;
    let old_nodes: std::collections::HashSet<_> = s.f.tree.iter_nodes().map(|(_, node)| node.id).collect();
    let wrong = workspace.apply_on_update(workspace.target_with_slot(retired_parent.clone()), first.id, |_| panic!("stale target reached preparation"));
    flush(&mut s);
    assert!(matches!(wrong.borrow_mut().take().unwrap(), Err(PresetError::StaleTarget)));

    // At the real companion cut the bar addition is already mounted and
    // enrolled. Its exact concrete lifetime must retire on the parent refusal.
    let candidates = Rc::new(RefCell::new(Vec::new()));
    let observed = candidates.clone();
    let prior = old_nodes.clone();
    let old_branch = old.branch.clone();
    let refusal = workspace.apply_on_update(old.target.clone(), first.id, move |tree| {
        assert!(tree.resolve_widget(&old_branch).is_ok());
        for (node, widget) in tree.iter_nodes().filter(|(_, widget)| !prior.contains(&widget.id)) {
            if let Ok(button) = tree.widget_handle::<Button>(node) {
                observed.borrow_mut().push((button, tree.concrete_mount(widget.id).unwrap()));
            }
        }
        assert_eq!(observed.borrow().len(), 1, "actual new pinned Close candidate at companion admission");
        retired_parent
    });
    flush(&mut s);
    assert!(matches!(refusal.borrow_mut().take().unwrap(), Err(PresetError::Bar(BarCustomizationError::Access(_)))));
    assert!(candidates.borrow().iter().all(|(button, mount)| s.f.tree.resolve_widget(button).is_err() && !mount.is_live()));
    assert_eq!(s.f.tree.iter_nodes().map(|(_, node)| node.id).collect::<std::collections::HashSet<_>>(), old_nodes);
    assert_eq!(workspace.preset_controls().split, old.split);
    assert_eq!(workspace.preset_controls().input, old.input);
    assert_eq!(workspace.bar(false).ids, old_status);
    assert_eq!(workspace.bar(true).ids, old_pins);
    assert_eq!(workspace.selector(PALETTE), Some(palette.clone()));
    assert_eq!(workspace.action(true, PIN_APPLY), Some(apply.clone()));
    assert_eq!(workspace.preferences(false), second.arrangement.status);
    assert_eq!(workspace.preferences(true), second.arrangement.pinned);
    assert_eq!(workspace.saved_presets(), saved);
    assert_eq!(workspace.active_preset(), DEFAULT_PRESET);
    assert_eq!(workspace.records(), records);
    assert_eq!(current_pane(&s, &workspace), second.arrangement.pane);
    assert_eq!(s.f.tree.read_widget(&old.label, |label| label.text.to_string()).unwrap(), "Workspace: Default");
    println!("HAL423 real late branch refusal retired {} prepared action candidate(s)", candidates.borrow().len());

    choose_preset(&mut s, &workspace, PresetIntent::Apply(first.id), &mut time, w, h);
    assert_arrangement(&s, &workspace, first.id);
    assert!(s.f.tree.resolve_widget(&old.branch).is_err());
    assert!(s.f.tree.resolve_widget(&old.input.unwrap()).is_err());
    assert!(s.f.tree.resolve_widget(&palette).is_err());
    assert_eq!(workspace.selector(TOOL), Some(tool.clone()));
    assert_eq!(workspace.action(false, STATUS_APPLY), Some(status_apply.clone()));
    assert_eq!(workspace.readout(STATUS_READOUT), Some(status_label.clone()));
    assert_eq!(workspace.action(true, PIN_APPLY), Some(apply.clone()));
    let retried = workspace.preset_controls();
    let close = workspace.action(true, PIN_CLOSE).unwrap();
    assert_ne!(close, candidates.borrow()[0].0);
    assert!(s.f.tree.read_widget(&status_label, |label| label.text.contains("Applied draft to Record 2")).unwrap());
    click(&mut s, &close);
    settle(&mut s, &mut time, w, h);
    assert_eq!(workspace.records(), records, "the fresh pinned Close keeps the qualified dirty-record refusal");
    assert!(s.f.tree.read_widget(&status_label, |label| label.text.contains("Close refused: Record 1")).unwrap());
    choose_preset(&mut s, &workspace, PresetIntent::Apply(first.id), &mut time, w, h);
    assert_eq!(workspace.preset_controls().branch, retried.branch);
    assert_eq!(workspace.action(true, PIN_CLOSE), Some(close));
    for intent in [PresetIntent::Apply(second.id), PresetIntent::RestoreDefault] {
        choose_preset(&mut s, &workspace, intent, &mut time, w, h);
        let id = if intent == PresetIntent::RestoreDefault { DEFAULT_PRESET } else { second.id };
        assert_arrangement(&s, &workspace, id);
        assert_eq!(workspace.records(), records);
        assert_eq!(workspace.notes(), notes);
        assert_eq!(workspace.modes(), (1, 1));
        assert_eq!(s.f.tree.read_widget(&workspace.preset_controls().input.unwrap(), |field| field.text().to_owned()).unwrap(), records.1[0].1);
        assert_eq!(workspace.bar(false).trigger, status.trigger);
        assert_eq!(workspace.bar(true).trigger, pins.trigger);
        assert_eq!(workspace.preset_controls().menu, initial.menu);
    }
    let preference = current_pane(&s, &workspace);
    let controls = workspace.preset_controls();
    let fraction = |s: &Scenario| {
        let body = visible(s, &controls.body).unwrap().width;
        let inspector = visible(s, &controls.inspector).unwrap().width;
        body / (body + inspector)
    };
    let wide_fraction = fraction(&s);
    settle(&mut s, &mut time, 380.0, h);
    assert_arrangement(&s, &workspace, DEFAULT_PRESET);
    assert!((fraction(&s) - wide_fraction).abs() > 0.02, "actual narrow allocation clamps the retained preference");
    reach_horizontal(&mut s, &mut time, &status.strip, &status_apply, 380, 850);
    assert!(visible(&s, &status.trigger).is_some() && visible(&s, &pins.trigger).is_some());
    assert!(visible(&s, &workspace.preset_controls().menu).is_some());
    select_view(&mut s, &workspace, 6);
    settle(&mut s, &mut time, 380.0, h);
    assert_eq!(workspace.records().1[0].3, 6);
    assert_eq!(workspace.records().1[0].1, records.1[0].1);
    select_view(&mut s, &workspace, records.1[0].3);
    settle(&mut s, &mut time, 380.0, h);
    settle(&mut s, &mut time, w, h);
    assert_eq!(current_pane(&s, &workspace), preference);
    assert!((fraction(&s) - wide_fraction).abs() < 0.005);
    assert_eq!(workspace.saved_presets(), saved);
    assert_eq!(workspace.records(), records);
    println!("HAL423 real named arrangements, settled preview and retained drafts: {:?}, {:?}", first.arrangement.pane, second.arrangement.pane);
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
    s.f.app.context.window_views.bind_native_primary();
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
    let status_surface = visible(&s, &status.root).unwrap();
    assert_eq!(status_surface.x, 0.0, "attached status surface reaches the client edge");
    assert_eq!(status_surface.right(), wide as f32);
    let pane = workspace.preset_controls().inspector;
    assert!(s.f.tree.read_widget(&pane, |pane| !pane.focusable()).unwrap(), "the docked surface creates no new input role");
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
    // At 380 the configured pins now fit. Allocate their measured content
    // width to the whole header: its internal padding then requires real
    // local overflow, without depending on the former workspace padding.
    let pinned_width = (s.f.tree.get_content_size(s.f.tree.resolve_widget(&pins.strip).unwrap()).unwrap().width
        + s.f.tree.get_rect(s.f.tree.resolve_widget(&pins.trigger).unwrap()).unwrap().width
        + s.f.app.context.theme.spacing.s)
        .floor() as u32;
    assert!(pinned_width < narrow);
    capture_frame(&mut s, &mut time, &mut frames, "narrow-pinned-scroll", pinned_width, height);
    reach_horizontal(&mut s, &mut time, &pins.strip, &close, pinned_width, height);
    let pinned_scroll = s.f.tree.cumulative_scroll_offset(s.f.tree.resolve_widget(&close).unwrap()).0;
    assert!(pinned_scroll > 0.0, "narrow pinned viewport exposes Close by ordinary horizontal scrolling");
    assert_eq!(s.f.tree.cumulative_scroll_offset(s.f.tree.resolve_widget(&pins.trigger).unwrap()).0, 0.0);
    settle(&mut s, &mut time, w as f32, height as f32);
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

    // Continue the same actual ordinary renderer consumer through the named
    // switcher and form, then render the new pane geometry in both allocations.
    let menu = open_preset_menu(&mut s, &workspace, &mut time, narrow as f32, height as f32);
    assert!(menu.scene_built && menu.scene_root.len() > 1, "actual window menu contribution in the published frame");
    frames.push(("presets-menu".into(), narrow, height, menu));
    choose_open_preset(&mut s, &workspace, PresetIntent::Capture, &mut time, narrow as f32, height as f32);
    let form = workspace.name_controls().unwrap();
    click(&mut s, &form.input);
    text_input(&mut s, "Default");
    click(&mut s, &form.capture);
    capture_frame(&mut s, &mut time, &mut frames, "presets-name-refused", narrow, height);
    assert!(s.f.tree.read_widget(&form.message, |label| label.text.contains("already saved")).unwrap());
    click(&mut s, &form.cancel);
    settle(&mut s, &mut time, narrow as f32, height as f32);
    choose_preset(&mut s, &workspace, PresetIntent::Apply(COMPACT_PRESET), &mut time, narrow as f32, height as f32);
    assert_arrangement(&s, &workspace, COMPACT_PRESET);
    reach_horizontal(&mut s, &mut time, &status.strip, &status_apply, narrow, height);
    capture_frame(&mut s, &mut time, &mut frames, "presets-compact", narrow, height);
    capture_frame(&mut s, &mut time, &mut frames, "presets-compact", wide, height);
    assert_arrangement(&s, &workspace, COMPACT_PRESET);
    let menu = open_preset_menu(&mut s, &workspace, &mut time, wide as f32, height as f32);
    assert!(menu.scene_built && menu.scene_root.len() > 1, "actual window menu contribution in the published frame");
    frames.push(("presets-menu".into(), wide, height, menu));
    choose_open_preset(&mut s, &workspace, PresetIntent::Place(SplitPaneSide::Bottom), &mut time, wide as f32, height as f32);
    choose_preset(&mut s, &workspace, PresetIntent::Collapse(true), &mut time, wide as f32, height as f32);
    choose_preset(&mut s, &workspace, PresetIntent::Collapse(false), &mut time, wide as f32, height as f32);
    capture_frame(&mut s, &mut time, &mut frames, "presets-inspector-bottom", wide, height);
    assert_eq!(current_pane(&s, &workspace).placement.side, SplitPaneSide::Bottom);
    assert_eq!(workspace.active_preset(), COMPACT_PRESET);
    choose_preset(&mut s, &workspace, PresetIntent::RestoreDefault, &mut time, wide as f32, height as f32);
    capture_frame(&mut s, &mut time, &mut frames, "presets-restored", wide, height);
    assert_arrangement(&s, &workspace, DEFAULT_PRESET);
    assert_eq!(workspace.records(), expected);
    let controls = workspace.preset_controls();
    let category = s.f.tree.resolve_widget(&controls.category).unwrap();
    let geometry = s.f.tree.own_presentation_geometry(category, s.scale).unwrap();
    let inspect =
        s.f.tree
            .read_widget(&controls.category, |tabs| tabs.primary_rect(crate::widgets::tab_bar::TabId(1)))
            .unwrap()
            .unwrap()
            .translate(geometry.rect.x - geometry.cumulative_scroll.0, geometry.rect.y - geometry.cumulative_scroll.1)
            .intersection(&geometry.clip)
            .unwrap()
            .intersection(&geometry.root_viewport)
            .unwrap();
    let point = inspect.center();
    assert_eq!(
        s.f.tree
            .hit_test_for_routing_in_root(point.x, point.y, Some(s.f.root))
            .map(|(hit, _)| hit.widget_id),
        Some(id(&s, &controls.category))
    );
    s.click(point);
    capture_frame(&mut s, &mut time, &mut frames, "inspect-category", wide, height);
    capture_frame(&mut s, &mut time, &mut frames, "inspect-category", narrow, height);
    assert_eq!(s.f.tree.read_widget(&controls.category, |tabs| tabs.roving_target()).unwrap(), Some(crate::widgets::tab_bar::TabId(1)));
    assert_eq!(workspace.preset_controls().branch, controls.branch);
    assert_eq!(workspace.action(true, PIN_APPLY), Some(apply));
    assert_eq!(workspace.records(), expected);
    BarGpuWitness { _tree: s.f.tree, frames }
}
