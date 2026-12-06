use super::*;
use crate::{
    core::{
        app::{Screen, ScreenHost},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        theme::Theme,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
    },
    model::{dropdown_menu::dropdown_menu_handle, menu_item::MenuItem, menu_model::MenuModel},
    utils::id::WidgetInternalId,
};
use std::rc::Rc;

const KEY: ActionKey<bool> = ActionKey::parameterized(
    ActionId(9150),
    ActionSchema {
        name:    "test.set-dark",
        version: 1,
    },
);
const DEFINITIONS: [ActionDefinition; 1] = [KEY.definition("test.set-dark", "Set dark", "Set application theme", "View")];

#[derive(Default)]
struct State {
    evaluations: Cell<usize>,
    mode:        Cell<u8>,
    subject:     Cell<u64>,
    default:     Cell<Option<bool>>,
}

impl State {
    fn claim(&self, request: &ActionRequest) -> ActionClaim {
        self.evaluations.set(self.evaluations.get() + 1);
        if KEY.arguments(request).is_none() {
            return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
        }
        let facts = match self.mode.get() {
            0 => return ActionClaim::Absent,
            1 => ActionFacts::enabled(),
            2 => ActionFacts::disabled(None),
            3 => {
                return ActionClaim::present(
                    ActionSubject::new(self.subject.get()),
                    ActionFacts {
                        availability: ActionAvailability::Hidden,
                        ..ActionFacts::enabled()
                    },
                );
            }
            _ => return ActionClaim::Rejected(ActionRefusal::AmbiguousSubject),
        };
        ActionClaim::present(ActionSubject::new(self.subject.get()), facts)
    }
}

struct Provider {
    id:    WidgetInternalId,
    state: Rc<State>,
}

impl WidgetDowncast for Provider {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Provider {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let size = constraints.constrain(Size::new(80.0, 30.0));
        LayoutResult::new(size, size)
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
    fn action_definitions(&self) -> &[ActionDefinition] {
        &DEFINITIONS
    }
    fn default_action_request(&self, _: ActionId) -> Option<ActionRequest> {
        self.state.default.get().map(|value| KEY.request(value))
    }
    fn evaluate_action(&self, request: &ActionRequest, _: Option<&ActionSubject>) -> ActionClaim {
        self.state.claim(request)
    }
}

struct OwnerScreen {
    host:  ScreenHost,
    state: Rc<State>,
}

impl Screen for OwnerScreen {
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        cx.mount_child(Box::new(crate::widgets::label::Label::new("Owner")));
        &mut self.host
    }
    fn action_definitions(&self) -> &[ActionDefinition] {
        &DEFINITIONS
    }
    fn default_action_request(&self, _: ActionId) -> Option<ActionRequest> {
        self.state.default.get().map(|value| KEY.request(value))
    }
    fn evaluate_action(&self, request: &ActionRequest, _: Option<&ActionSubject>) -> ActionClaim {
        self.state.claim(request)
    }
}

fn mounted() -> (AppRoot, WidgetTree, Rc<State>) {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    let mut app = AppRoot::new(AppContext::new(Theme::light()), root);
    let state = Rc::new(State::default());
    state.mode.set(1);
    state.default.set(Some(false));
    app.push_screen(Box::new(OwnerScreen {
        host:  ScreenHost::new(),
        state: state.clone(),
    }));
    app.rebuild_active_view(&mut tree);
    (app, tree, state)
}

fn item(id: u32) -> MenuItem {
    MenuItem::ActionRow {
        id,
        label: "Command".into(),
        icon: None,
        shortcut: None,
        disabled: false,
        submenu: None,
    }
}

#[test]
fn action_publication_shares_qualified_facts_and_scopes_owner_invalidation() {
    let (mut app, mut tree, state) = mounted();
    let root = app.base_screen_node.unwrap();
    let owner = ActionProviderId(ActionOwner::Screen(app.screens.stack.last().unwrap().action_lifetime.clone()));
    let subject = ActionSubject::new(0u64);
    let contextual = ActionExposure::new(KEY.request(false), ActionTarget::contextual());
    let explicit = ActionExposure::new(KEY.request(false), ActionTarget::explicit(owner.clone(), subject));
    let button = tree.add_child(root, Box::new(Button::with_text("Command")), None, 0);
    app.context.bind_action_button(&mut tree, button, contextual.clone()).unwrap();
    let mut menu = MenuModel::new();
    menu.add_title("Commands", vec![item(1)]);
    menu.bind_action(1, explicit.clone()).unwrap();
    app.context.set_menu_model(menu);
    let handle = dropdown_menu_handle().0;
    let dropdown = tree.add_child(root, Box::new(DropdownMenu::new(handle.clone(), "Commands")), None, 0);
    app.context
        .set_action_dropdown_bindings(&mut tree, dropdown, vec![item(2)], vec![(2, explicit)])
        .unwrap();
    let other = Rc::new(State::default());
    other.mode.set(1);
    other.default.set(Some(false));
    let node = tree.add_child(
        root,
        Box::new(Provider {
            id:    WidgetInternalId::new(),
            state: other.clone(),
        }),
        None,
        0,
    );
    let other_button = tree.add_child(root, Box::new(Button::with_text("Other")), None, 0);
    let other_provider = tree.action_provider(node).unwrap();
    app.context
        .bind_action_button(&mut tree, other_button, ActionExposure::new(KEY.request(false), ActionTarget::current_subject(other_provider)))
        .unwrap();
    app.flush_pending_actions_all(&mut tree);
    assert_eq!(state.evaluations.get(), 1, "current and explicit equivalent subjects share their owner publication");
    assert_eq!(other.evaluations.get(), 1);
    app.capture_palette_actions(&tree);
    assert_eq!(state.evaluations.get(), 1, "chooser discovery reuses the same qualified facts");
    state.mode.set(2);
    app.context.invalidate_action_provider(&owner);
    app.publish_action_exposures(&mut tree);
    assert_eq!(state.evaluations.get(), 2);
    assert_eq!(other.evaluations.get(), 1, "unrelated explicit off-focus owner is not queried");
    assert!(!app.context.menu_model.as_ref().unwrap().item_state(1).unwrap().enabled);
    let epoch = app.context.semantic_actions.publication;
    app.publish_action_exposures(&mut tree);
    assert_eq!(app.context.semantic_actions.publication, epoch, "idle produces no publication");
    other.subject.set(3);
    tree.invalidate_action_provider(node);
    app.publish_action_exposures(&mut tree);
    assert_eq!(other.evaluations.get(), 2);
    assert_eq!(state.evaluations.get(), 2);
    handle.borrow_mut().show_actions(RectF::new(0.0, 0.0, 80.0, 30.0), vec![item(2)], &[2]);
    app.publish_action_exposures(&mut tree);
    let old = app.context.semantic_actions.dropdowns[0].rows[0].1.presentation.as_ref().unwrap().activation;
    handle.borrow_mut().dismiss();
    handle.borrow_mut().show_actions(RectF::new(0.0, 0.0, 80.0, 30.0), vec![item(2)], &[2]);
    app.publish_action_exposures(&mut tree);
    assert_ne!(old, app.context.semantic_actions.dropdowns[0].rows[0].1.presentation.as_ref().unwrap().activation);
}

fn app_operation() -> AppAction<bool> {
    AppAction {
        key:        KEY,
        definition: DEFINITIONS[0],
        default:    |_| Some(true),
        evaluate:   |app, desired, _| {
            let mut facts = if app.theme.is_dark() == *desired { ActionFacts::disabled(None) } else { ActionFacts::enabled() };
            facts.mark = if app.theme.is_dark() { ActionMark::On } else { ActionMark::Off };
            ActionClaim::present(ActionSubject::unit(), facts)
        },
        execute:    |app, desired, _| {
            app.set_theme(if *desired { Theme::dark() } else { Theme::light() });
            app.invalidate_app_actions();
            ActionOutcome::Handled
        },
    }
}

fn register_app(app: &mut AppRoot) {
    app.context.registry.register_app_action(app_operation()).unwrap();
}

#[test]
fn typed_button_binding_checks_live_mount_and_phase() {
    use crate::core::rect_authority::PaintAuthorityGuard;

    let (mut app, mut tree, state) = mounted();
    register_app(&mut app);
    state.mode.set(0);
    let root = app.base_screen_node.unwrap();
    let button = tree.add_child(root, Box::new(Button::with_text("Theme")), None, 0);
    let (foreign_app, mut foreign_tree, _) = mounted();
    let foreign_button = foreign_tree.add_child(foreign_app.base_screen_node.unwrap(), Box::new(Button::with_text("Other")), None, 0);
    assert_eq!(foreign_button, button);
    let foreign = foreign_tree.widget_handle(foreign_button).unwrap();
    let exposure = ActionExposure::new(KEY.request(true), ActionTarget::current_subject(app.context.app_action_provider()));

    {
        let _paint = PaintAuthorityGuard::enter();
        assert_eq!(
            app.context.bind_action_button_handle(&mut tree, &foreign, exposure.clone()),
            Err(ActionBindingError::Access(WidgetAccessError::WrongPhase))
        );
    }
    assert_eq!(app.context.bind_action_button_handle(&mut tree, &foreign, exposure.clone()), Err(ActionBindingError::Access(WidgetAccessError::WrongTree)));
    assert!(app.context.semantic_actions.buttons.is_empty());

    let handle = tree.widget_handle(button).unwrap();
    app.context.bind_action_button_handle(&mut tree, &handle, exposure.clone()).unwrap();
    app.publish_action_exposures(&mut tree);
    let owner = tree.widget_id_for_node(button).unwrap();
    let original_mount = tree.concrete_mount(owner).unwrap();
    let [binding] = app.context.semantic_actions.buttons.as_slice() else {
        panic!("expected one managed Button")
    };
    assert_eq!(binding.mount, original_mount);
    assert_eq!(binding.exposure, exposure);
    assert!(binding.live.presentation.is_some());

    let ordinary = tree.add_child(root, Box::new(Button::with_text("Callback").on_click(|| {})), None, 0);
    let ordinary = tree.widget_handle(ordinary).unwrap();
    assert_eq!(app.context.bind_action_button_handle(&mut tree, &ordinary, exposure.clone()), Err(ActionBindingError::Refused(ActionRefusal::InvalidRequest)));
    assert!(tree.read_widget(&ordinary, |button| button.on_click.is_some()).unwrap());

    tree.replace_widget_only(button, Box::new(Button::with_text("Replacement")));
    let replacement_mount = tree.concrete_mount(owner).unwrap();
    assert_ne!(replacement_mount, original_mount);
    assert_eq!(app.context.bind_action_button_handle(&mut tree, &handle, exposure.clone()), Err(ActionBindingError::Access(WidgetAccessError::RetiredMount)));
    let [binding] = app.context.semantic_actions.buttons.as_slice() else {
        panic!("expected only the original binding")
    };
    assert_eq!(binding.mount, original_mount);

    let replacement = tree.widget_handle(button).unwrap();
    app.context.bind_action_button_handle(&mut tree, &replacement, exposure).unwrap();
    app.publish_action_exposures(&mut tree);
    let [binding] = app.context.semantic_actions.buttons.as_slice() else {
        panic!("expected one replacement binding")
    };
    assert_eq!(binding.mount, replacement_mount);
    assert!(binding.live.presentation.is_some());
}

#[test]
fn typed_dropdown_binding_preserves_managed_rows_and_checks_mount() {
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            event::{FusedInputEvent, KeyCode, Modifiers, PhysicalKeyCode},
            event_router::EventRouter,
            icon::IconRegistry,
            rect_authority::PaintAuthorityGuard,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::binding_registry::BindingRegistry,
    };

    let (mut app, mut tree, state) = mounted();
    register_app(&mut app);
    state.mode.set(0);
    let root = app.active_input_root_node();
    let (menu, _) = dropdown_menu_handle();
    let node = tree.add_child(app.base_screen_node.unwrap(), Box::new(DropdownMenu::new(menu.clone(), "Theme")), None, 1);
    let handle = tree.widget_handle(node).unwrap();
    let (foreign_app, mut foreign_tree, _) = mounted();
    let (foreign_menu, _) = dropdown_menu_handle();
    let foreign_node = foreign_tree.add_child(foreign_app.base_screen_node.unwrap(), Box::new(DropdownMenu::new(foreign_menu, "Other")), None, 1);
    assert_eq!(foreign_node, node);
    let foreign = foreign_tree.widget_handle(foreign_node).unwrap();
    let exposure = ActionExposure::new(KEY.request(true), ActionTarget::current_subject(app.context.app_action_provider()));

    {
        let _paint = PaintAuthorityGuard::enter();
        let wrong_phase = Err(ActionBindingError::Access(WidgetAccessError::WrongPhase));
        assert_eq!(app.context.enroll_action_dropdown_handle(&tree, &foreign), wrong_phase);
        assert_eq!(
            app.context
                .set_action_dropdown_bindings_handle(&mut tree, &foreign, vec![item(2)], vec![(3, exposure.clone())]),
            wrong_phase
        );
    }
    let wrong_tree = Err(ActionBindingError::Access(WidgetAccessError::WrongTree));
    assert_eq!(app.context.enroll_action_dropdown_handle(&tree, &foreign), wrong_tree);
    assert_eq!(
        app.context
            .set_action_dropdown_bindings_handle(&mut tree, &foreign, vec![item(2)], vec![(2, exposure.clone())]),
        wrong_tree
    );
    assert!(app.context.semantic_actions.dropdowns.is_empty());

    app.context.enroll_action_dropdown_handle(&tree, &handle).unwrap();
    let owner = tree.widget_id_for_node(node).unwrap();
    let original_mount = tree.concrete_mount(owner).unwrap();
    let [enrollment] = app.context.semantic_actions.dropdowns.as_slice() else {
        panic!("expected one enrolled menu")
    };
    assert_eq!(enrollment.mount, original_mount);
    assert!(enrollment.bindings.is_empty());
    app.context
        .set_action_dropdown_bindings_handle(&mut tree, &handle, vec![item(1)], vec![(1, exposure.clone())])
        .unwrap();

    let mut scene = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let theme = Theme::light();
    let icons = IconRegistry::new(&[]);
    let mut open_menu = |tree: &mut WidgetTree| {
        scene.frame(tree, root, Constraints::tight(Size::new(280.0, 180.0)), &theme, &mut text, &icons);
        let mut router = EventRouter::new();
        let mut domain = InteractionDomainState::with_ui_interaction_policy(UiInteractionPolicy::NavigationAndCapture);
        router.request_focus_for_widget(tree, owner, &mut domain);
        router.route_input_event(
            tree,
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         web_time::Instant::now(),
                key_code:     KeyCode::Enter,
                physical_key: PhysicalKeyCode::Enter,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            },
            Some(root),
            &mut text,
            None,
            &mut domain,
            &mut BindingRegistry::new(),
        );
        assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Capture);
    };
    open_menu(&mut tree);
    app.publish_action_exposures(&mut tree);
    let projection = {
        let menu = menu.borrow();
        assert!(menu.is_open());
        assert!(matches!(menu.surface().items(), [MenuItem::ActionRow { id: 1, disabled: false, .. }]));
        (menu.surface().session(), menu.surface().projection_revision())
    };
    let [(row, live)] = app.context.semantic_actions.dropdowns[0].rows.as_slice() else {
        panic!("expected one projected row")
    };
    assert_eq!(*row, 1);
    assert!(live.presentation.is_some());

    assert_eq!(
        app.context
            .set_action_dropdown_bindings_handle(&mut tree, &handle, vec![item(2)], vec![(3, exposure.clone())]),
        Err(ActionBindingError::Refused(ActionRefusal::InvalidRequest))
    );
    assert_eq!(
        app.context
            .set_action_dropdown_bindings_handle(&mut tree, &foreign, vec![item(2)], vec![(2, exposure.clone())]),
        wrong_tree
    );
    assert!(!app.context.semantic_actions.dirty);
    assert_eq!(app.context.semantic_actions.dropdowns[0].bindings, [(1, exposure.clone())]);
    {
        let menu = menu.borrow();
        assert!(menu.is_open());
        assert_eq!((menu.surface().session(), menu.surface().projection_revision()), projection);
        assert!(matches!(menu.surface().items(), [MenuItem::ActionRow { id: 1, disabled: false, .. }]));
    }

    let (replacement_menu, _) = dropdown_menu_handle();
    let mut replacement = DropdownMenu::new(replacement_menu.clone(), "Replacement");
    replacement.set_actions(vec![item(4)]);
    tree.replace_widget_only(node, Box::new(replacement));
    assert_ne!(tree.concrete_mount(owner).unwrap(), original_mount);
    let retired = Err(ActionBindingError::Access(WidgetAccessError::RetiredMount));
    assert_eq!(app.context.enroll_action_dropdown_handle(&tree, &handle), retired);
    assert_eq!(
        app.context
            .set_action_dropdown_bindings_handle(&mut tree, &handle, vec![item(2)], vec![(2, exposure)]),
        retired
    );
    let [enrollment] = app.context.semantic_actions.dropdowns.as_slice() else {
        panic!("expected only the original menu enrollment")
    };
    assert_eq!(enrollment.mount, original_mount);
    open_menu(&mut tree);
    let menu = replacement_menu.borrow();
    assert!(menu.is_open());
    assert!(matches!(menu.surface().items(), [MenuItem::ActionRow { id: 4, disabled: false, .. }]));
}

#[test]
fn action_provider_defaults_are_resolved_with_each_claim_and_typed_app_execution() {
    let (mut app, mut tree, state) = mounted();
    register_app(&mut app);
    let revision = app.context.registry.definition_revision();
    register_app(&mut app);
    assert_eq!(app.context.registry.definition_revision(), revision, "compatible app discovery is idempotent");
    let mut invalid = app_operation();
    invalid.key = ActionKey::parameterized(
        ActionId(9152),
        ActionSchema {
            name:    "test.set-dark",
            version: 1,
        },
    );
    assert_eq!(app.context.registry.register_app_action(invalid), Err(ActionRefusal::InvalidRequest));
    assert_eq!(app.context.registry.definition_revision(), revision);
    state.mode.set(0);
    let selected = app.resolve_default_action(&tree, KEY.id(), false, &app.action_scope()).unwrap();
    assert_eq!(KEY.arguments(&selected.action.request), Some(&true), "Absent selects the app's own default");
    assert_eq!(selected.facts.mark, ActionMark::Off);
    assert_eq!(app.execute_qualified_action(&mut tree, selected.action, None), ActionOutcome::Handled);
    assert!(app.context.theme.is_dark());
    let app_target = ActionTarget::current_subject(app.context.app_action_provider());
    assert_eq!(
        app.invoke_action(&mut tree, ActionExposure::new(KEY.request(true), app_target.clone())),
        ActionOutcome::Rejected(ActionRefusal::Disabled(None))
    );
    assert_eq!(app.invoke_action(&mut tree, ActionExposure::new(KEY.request(false), app_target)), ActionOutcome::Handled);
    assert!(!app.context.theme.is_dark(), "explicit bool is not replaced by the app default");
    for (mode, expected) in [
        (2, ActionRefusal::Disabled(None)),
        (3, ActionRefusal::Hidden),
        (4, ActionRefusal::AmbiguousSubject),
    ] {
        state.mode.set(mode);
        let candidate = app.resolve_default_action(&tree, KEY.id(), false, &app.action_scope());
        assert_eq!(candidate.and_then(Candidate::admit).unwrap_err(), expected);
        assert!(!app.context.theme.is_dark(), "higher refusal cannot execute the app operation");
    }
    state.mode.set(0);
    state.default.set(None);
    assert_eq!(app.resolve_default_action(&tree, KEY.id(), false, &app.action_scope()).err(), Some(ActionRefusal::InvalidRequest));
}

#[test]
fn action_menu_runtime_rebind_and_installed_gate_survive_final_settlement() {
    let (mut app, mut tree, state) = mounted();
    register_app(&mut app);
    state.mode.set(0);
    let exposure = |value| ActionExposure::new(KEY.request(value), ActionTarget::current_subject(app.context.app_action_provider()));
    let on = exposure(true);
    let off = exposure(false);
    let mut menu = MenuModel::new();
    menu.add_title("Commands", vec![item(1)]);
    menu.bind_action(1, ActionExposure::new(KEY.request(true), ActionTarget::contextual())).unwrap();
    app.context.set_menu_model(menu);
    app.flush_pending_actions_all(&mut tree);
    let before_equivalent = app.context.menu_model.as_ref().unwrap().activation_for(1).unwrap();
    app.context.queue_menu_action(before_equivalent);
    app.context.menu_model_mut().unwrap().bind_action(1, on.clone()).unwrap();
    app.flush_pending_actions_all(&mut tree);
    let model = app.context.menu_model.as_ref().unwrap();
    assert!(model.managed_projection(1).is_some(), "equivalent target-policy rebind restores the actual installed projection");
    assert!(!model.admits_activation(before_equivalent));
    assert!(!app.context.theme.is_dark(), "the prior installed activation stays retired");
    let after_equivalent = model.activation_for(1).unwrap();
    assert_ne!(before_equivalent, after_equivalent);
    app.context.queue_menu_action(after_equivalent);
    app.flush_pending_actions_all(&mut tree);
    assert!(app.context.theme.is_dark(), "fresh equivalent binding executes without a focus change");
    app.context.set_theme(Theme::light());
    app.context.invalidate_app_actions();
    app.flush_pending_actions_all(&mut tree);
    let old = app.context.menu_model.as_ref().unwrap().activation_for(1).unwrap();
    app.context.queue_menu_action(old);
    app.context.menu_model_mut().unwrap().bind_action(1, off).unwrap();
    app.flush_pending_actions_all(&mut tree);
    assert!(!app.context.theme.is_dark());
    assert!(app.context.menu_model.as_ref().unwrap().managed_projection(1).is_some(), "runtime rebind publishes without focus change");
    app.context.menu_model_mut().unwrap().bind_action(1, on).unwrap();
    app.flush_pending_actions_all(&mut tree);
    let fresh = app.context.menu_model.as_ref().unwrap().activation_for(1).unwrap();
    app.context.queue_menu_action(fresh);
    app.context.menu_model_mut().unwrap().set_enabled(1, false);
    app.context.menu_model_mut().unwrap().set_enabled(1, true);
    app.flush_pending_actions_all(&mut tree);
    assert!(!app.context.theme.is_dark(), "a restored gate does not revive its installed activation");
    let fresh = app.context.menu_model.as_ref().unwrap().activation_for(1).unwrap();
    app.context.queue_menu_action(fresh);
    app.flush_pending_actions_all(&mut tree);
    assert!(app.context.theme.is_dark(), "a fresh lawful activation executes");

    app.context.set_theme(Theme::light());
    app.context.invalidate_app_actions();
    let gate = ActionId(9151);
    app.context.registry.add(Action {
        id:          gate,
        name:        "close local gate",
        description: "close local gate",
        category:    "Test",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     |app| app.menu_model_mut().unwrap().set_enabled(1, false),
    });
    let registry = &app.context.registry;
    let mut menu = MenuModel::new();
    menu.add_title("Commands", vec![item(1), item(2)]);
    menu.bind_action(1, ActionExposure::new(KEY.request(true), ActionTarget::current_subject(app.context.app_action_provider())))
        .unwrap();
    menu.bind(2, gate, registry);
    app.context.set_menu_model(menu);
    app.flush_pending_actions_all(&mut tree);
    let model = app.context.menu_model.as_ref().unwrap();
    let first = model.activation_for(2).unwrap();
    let second = model.activation_for(1).unwrap();
    app.context.queue_menu_action(first);
    app.context.queue_menu_action(second);
    app.flush_pending_actions_all(&mut tree);
    assert!(!app.context.theme.is_dark(), "the earlier handoff's local gate change refuses the queued installed item");
}

#[test]
fn action_widget_delivery_retires_restored_gates_and_dropdown_sessions() {
    let (mut app, mut tree, state) = mounted();
    register_app(&mut app);
    state.mode.set(0);
    let root = app.base_screen_node.unwrap();
    let exposure = ActionExposure::new(KEY.request(true), ActionTarget::current_subject(app.context.app_action_provider()));
    let button = tree.add_child(root, Box::new(Button::with_text("Theme")), None, 0);
    app.context.bind_action_button(&mut tree, button, exposure.clone()).unwrap();
    let (handle, _) = dropdown_menu_handle();
    let dropdown = tree.add_child(root, Box::new(DropdownMenu::new(handle.clone(), "Theme")), None, 0);
    app.context
        .set_action_dropdown_bindings(&mut tree, dropdown, vec![item(1)], vec![(1, exposure)])
        .unwrap();
    app.flush_pending_actions_all(&mut tree);
    let token = app.context.semantic_actions.buttons[0].live.presentation.as_ref().unwrap().activation;
    let owner = tree.widget_id_for_node(button).unwrap();
    tree.push_action_activation(owner, token, None);
    let widget = tree.node_mut(button).unwrap().widget.as_any_mut().downcast_mut::<Button>().unwrap();
    widget.apply_availability_policy(false);
    widget.apply_availability_policy(true);
    app.flush_pending_actions_all(&mut tree);
    assert!(!app.context.theme.is_dark(), "local availability restoration cannot revive queued Button delivery");
    tree.push_action_activation(owner, token, None);
    app.flush_pending_actions_all(&mut tree);
    assert!(app.context.theme.is_dark());
    app.context.set_theme(Theme::light());
    app.context.invalidate_app_actions();
    handle.borrow_mut().show_actions(RectF::new(0.0, 0.0, 80.0, 30.0), vec![item(1)], &[1]);
    app.publish_action_exposures(&mut tree);
    let session = handle.borrow().surface().session();
    handle.borrow_mut().surface_mut().select_id(1);
    let old = handle.borrow_mut().surface_mut().take_action_activation().unwrap();
    let owner = tree.widget_id_for_node(dropdown).unwrap();
    tree.push_action_activation(owner, old, Some(session));
    handle.borrow_mut().show_actions(RectF::new(0.0, 0.0, 80.0, 30.0), vec![item(1)], &[1]);
    app.flush_pending_actions_all(&mut tree);
    assert!(!app.context.theme.is_dark(), "a new menu session cannot accept its predecessor's row delivery");
    let session = handle.borrow().surface().session();
    handle.borrow_mut().surface_mut().select_id(1);
    let fresh = handle.borrow_mut().surface_mut().take_action_activation().unwrap();
    tree.push_action_activation(owner, fresh, Some(session));
    app.flush_pending_actions_all(&mut tree);
    assert!(app.context.theme.is_dark(), "a distinct fresh row selection executes once");
}

#[test]
fn action_confirmation_retires_with_its_actual_dialog_on_the_same_screen() {
    use crate::{core::event_router::EventRouter, platform::font_manager_text_engine::FontManagerTextEngine};
    let (mut app, mut tree, _) = mounted();
    let action = app.resolve_default_action(&tree, KEY.id(), false, &app.action_scope()).unwrap().action;
    let token = ActionContinuation(999);
    app.context.semantic_actions.confirmations.insert(token, Confirmation { action, dialog: None });
    app.open_modal(Box::new(OwnerScreen {
        host:  ScreenHost::new(),
        state: Rc::new(State::default()),
    }));
    app.rebuild_active_view(&mut tree);
    let mut router = EventRouter::new();
    let mut domain = InteractionDomainState::new();
    let mut text = FontManagerTextEngine::new_with_system_ui();
    app.process_nav_queue_with_actions(&mut tree, &mut router, &mut domain, &mut text);
    assert!(app.context.semantic_actions.confirmations[&token].dialog.is_some());
    assert!(app.close_modal());
    app.process_nav_queue_with_actions(&mut tree, &mut router, &mut domain, &mut text);
    assert!(app.context.semantic_actions.confirmations.is_empty(), "dialog destruction retires its confirmation without replacing the screen");
}

#[test]
fn screen_action_registration_diagnoses_refusals() {
    use std::{
        fmt,
        sync::{Arc, Mutex},
    };
    use tracing::{
        Event, Subscriber,
        field::{Field, Visit},
    };
    use tracing_subscriber::{Layer, layer::Context, prelude::*};

    #[derive(Default)]
    struct Fields {
        id:       Option<u64>,
        name:     Option<String>,
        provider: Option<String>,
        reason:   Option<String>,
        message:  Option<String>,
    }
    impl Visit for Fields {
        fn record_u64(&mut self, field: &Field, value: u64) {
            if field.name() == "id" {
                self.id = Some(value);
            }
        }
        fn record_str(&mut self, field: &Field, value: &str) {
            match field.name() {
                "name" => self.name = Some(value.into()),
                "provider" => self.provider = Some(value.into()),
                "message" => self.message = Some(value.into()),
                _ => {}
            }
        }
        fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
            match field.name() {
                "reason" => self.reason = Some(format!("{value:?}")),
                "message" => self.message = Some(format!("{value:?}")),
                _ => {}
            }
        }
    }
    struct Capture(Arc<Mutex<Vec<(tracing::Level, Fields)>>>);
    impl<S: Subscriber> Layer<S> for Capture {
        fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
            if event.metadata().target() != module_path!().trim_end_matches("::tests") {
                return;
            }
            let mut fields = Fields::default();
            event.record(&mut fields);
            if fields.message.as_deref() == Some("action definition rejected at Screen registration") {
                self.0.lock().unwrap().push((*event.metadata().level(), fields));
            }
        }
    }

    struct Declarations(&'static [ActionDefinition]);
    impl Screen for Declarations {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            cx.mount_child(Box::new(crate::widgets::label::Label::new("Declarations")));
        }
        fn action_definitions(&self) -> &[ActionDefinition] {
            self.0
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    const RESERVED_KEY: ActionKey<bool> = ActionKey::parameterized(
        ActionId::FOCUS_NEXT,
        ActionSchema {
            name:    "test.reserved-screen",
            version: 1,
        },
    );
    const RESERVED: ActionDefinition = RESERVED_KEY.definition("test.reserved-screen", "Reserved", "Reserved ID attempt", "Test");
    const CONFLICT: ActionDefinition = KEY.definition("test.incompatible-screen", "Conflict", "Incompatible definition attempt", "Test");
    const AFTER_KEY: ActionKey<bool> = ActionKey::parameterized(
        ActionId(9153),
        ActionSchema {
            name:    "test.after-refusal",
            version: 1,
        },
    );
    const AFTER: ActionDefinition = AFTER_KEY.definition("test.after-refusal", "After refusal", "Valid subsequent definition", "Test");
    const BASE: [ActionDefinition; 2] = [RESERVED, DEFINITIONS[0]];
    const MODAL: [ActionDefinition; 3] = [DEFINITIONS[0], CONFLICT, AFTER];

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    let mut app = AppRoot::new(AppContext::new(Theme::light()), root);
    let revision = app.context.registry.definition_revision();
    let reserved_before = app
        .context
        .registry
        .definition(RESERVED_KEY.id())
        .copied()
        .expect("existing engine action metadata");
    assert!(reserved_before != RESERVED);
    let events = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::registry().with(Capture(Arc::clone(&events)));
    tracing::subscriber::with_default(subscriber, || {
        app.push_screen(Box::new(Declarations(&BASE)));
        app.open_modal(Box::new(Declarations(&MODAL)));
        app.rebuild_active_view(&mut tree);
    });

    let events = events.lock().unwrap();
    let observed: Vec<_> = events
        .iter()
        .map(|(level, fields)| (*level, fields.id, fields.name.as_deref(), fields.provider.as_deref(), fields.reason.as_deref()))
        .collect();
    assert_eq!(
        observed,
        [
            (tracing::Level::WARN, Some(RESERVED_KEY.id().0), Some(RESERVED.name), Some("base"), Some("InvalidRequest")),
            (tracing::Level::WARN, Some(KEY.id().0), Some(CONFLICT.name), Some("modal"), Some("InvalidRequest")),
        ]
    );
    assert!(app.context.registry.definition(KEY.id()) == Some(&DEFINITIONS[0]), "incompatible modal declaration must not replace the base definition");
    assert!(app.context.registry.definition(AFTER_KEY.id()) == Some(&AFTER), "registration continues after refusal");
    assert!(app.context.registry.definition(RESERVED_KEY.id()) == Some(&reserved_before), "reserved engine metadata stays unchanged");
    assert_eq!(app.context.registry.definition_revision(), revision + 2, "only the two new accepted declarations advance the registry");
}

#[test]
fn screen_action_reveal_activates_mounted_modal() {
    const LOWER_KEY: ActionKey<()> = ActionKey::unit(ActionId(9154));
    const LOWER_DEFINITIONS: [ActionDefinition; 1] = [LOWER_KEY.definition("test.lower-modal", "Lower command", "Run the lower modal's command", "Test")];

    struct LowerModal(Rc<Cell<usize>>);
    impl Screen for LowerModal {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            cx.mount_child(Box::new(crate::widgets::label::Label::new("Lower modal")));
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
        fn action_definitions(&self) -> &[ActionDefinition] {
            &LOWER_DEFINITIONS
        }
        fn evaluate_action(&self, request: &ActionRequest, _: Option<&ActionSubject>) -> ActionClaim {
            if LOWER_KEY.arguments(request).is_some() {
                ActionClaim::present(ActionSubject::unit(), ActionFacts::enabled())
            } else {
                ActionClaim::Absent
            }
        }
        fn execute_action(&mut self, _: &mut ScreenContext<'_>, request: &ActionRequest, _: &ActionSubject) -> ActionOutcome {
            if LOWER_KEY.arguments(request).is_none() {
                return ActionOutcome::Rejected(ActionRefusal::InvalidRequest);
            }
            self.0.set(self.0.get() + 1);
            ActionOutcome::Handled
        }
    }

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    let mut app = AppRoot::new(AppContext::new(Theme::light()), root);
    let executions = Rc::new(Cell::new(0));
    app.open_modal(Box::new(LowerModal(executions.clone())));
    app.open_modal(Box::new(OwnerScreen {
        host:  ScreenHost::new(),
        state: Rc::new(State::default()),
    }));
    app.rebuild_active_view(&mut tree);

    let [lower, upper] = app.modals.stack.as_slice() else {
        panic!("expected two retained modals")
    };
    let lower_root = lower.mounted_node.expect("covered lower modal is mounted");
    let upper_root = upper.mounted_node.expect("upper modal is mounted");
    let lower_lifetime = lower.action_lifetime.clone();
    let lower_owner = tree.widget_id_for_node(lower_root).unwrap();
    let lower_mount = tree.concrete_mount(lower_owner).expect("live lower mount");
    assert_eq!(app.active_input_root_node(), upper_root);
    assert!(app.context.registry.definition(KEY.id()) == Some(&DEFINITIONS[0]));
    assert!(app.context.registry.definition(LOWER_KEY.id()).is_none());

    let command = ActionExposure::new(LOWER_KEY.request(()), ActionTarget::contextual());
    assert_eq!(app.invoke_action(&mut tree, command.clone()), ActionOutcome::Rejected(ActionRefusal::Absent));
    assert_eq!(executions.get(), 0, "the covered lower command cannot run");

    assert!(app.close_modal());
    assert_eq!(app.invoke_action(&mut tree, command), ActionOutcome::Handled, "the revealed modal handles its first command without rebuilding");
    assert_eq!(executions.get(), 1);

    let assert_lower_retained = |app: &AppRoot, tree: &WidgetTree| {
        let entry = app.modals.top_entry().expect("revealed lower modal");
        assert_eq!(app.active_input_root_node(), lower_root);
        assert_eq!(entry.mounted_node, Some(lower_root));
        assert_eq!(entry.action_lifetime, lower_lifetime);
        assert_eq!(tree.concrete_mount(lower_owner).as_ref(), Some(&lower_mount));
    };
    assert_lower_retained(&app, &tree);

    app.rebuild_active_view(&mut tree);
    assert_lower_retained(&app, &tree);
    assert!(tree.node(upper_root).is_none(), "the closed upper mount is retired by the ordinary traversal");
}
