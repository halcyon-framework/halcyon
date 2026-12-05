// Halcyon — Showcase: application main menu (SPEC-HAL-333).
// MenuModel owns structure. ShowcaseScreen owns the managed toast commands.
//
// Every item is a real command — no placeholder entries.

use halcyon::{
    core::{
        app::{AppContext, ScreenContext},
        event::KeyCode,
    },
    model::{
        menu_item::{MenuItem, MenuItemId},
        menu_model::MenuModel,
    },
    runtime::{
        actions::{Action, ActionDefinition, ActionExposure, ActionId, ActionKey, ActionRegistry, ActionScope, ActionTarget, Shortcut},
        binding_registry::{Binding, BindingLayer, BindingPriority, InputPattern},
    },
};

// Item ids — Showcase menu block.
const ITEM_FILE_EXIT: MenuItemId = 101;
pub(super) const ITEM_DEMO_PUSH_TOAST: MenuItemId = 201;
pub(super) const ITEM_DEMO_TOGGLE_TOAST_ENABLED: MenuItemId = 202;
const ITEM_HELP_ABOUT: MenuItemId = 301;

// Action ids — Showcase menu block (3001–3004). Builtins occupy 1–2 and
// the engine range 100–199; plot demos reserve 2000–2099.
const ACTION_EXIT: ActionId = ActionId(3001);
pub(super) const PUSH_TOAST: ActionKey<()> = ActionKey::unit(ActionId(3002));
pub(super) const TOGGLE_TOAST_ENABLED: ActionKey<()> = ActionKey::unit(ActionId(3003));
const ACTION_ABOUT: ActionId = ActionId(3004);

pub(super) const TOAST_ACTIONS: &[ActionDefinition] = &[
    PUSH_TOAST.definition("showcase.push-toast", "Push Toast", "Push a toast on the Showcase", "Showcase Menu"),
    TOGGLE_TOAST_ENABLED.definition(
        "showcase.toggle-push-toast-enabled",
        "Toggle \"Push Toast\" Enabled",
        "Enable or disable the Push Toast command on all surfaces",
        "Showcase Menu",
    ),
];

pub(super) fn toast_action(key: ActionKey<()>) -> ActionExposure {
    ActionExposure::new(key.request(()), ActionTarget::contextual())
}

/// Install the Showcase main menu once. Idempotent: no-op when a model is
/// already supplied. The application owns the model (INV-G1); AppRoot
/// installs it on the active host on the next frame.
pub fn ensure_main_menu(cx: &mut ScreenContext<'_>) {
    if cx.app.menu_model_mut().is_some() {
        return;
    }
    register_menu_actions(cx.app);
    let mut model = build_model();
    bind_model(&mut model, &cx.app.registry);
    cx.app.set_menu_model(model);
}

fn register_menu_actions(app: &mut AppContext) {
    app.registry.add(Action {
        id:          ACTION_EXIT,
        name:        "Exit",
        description: "Exit the Showcase",
        category:    "Showcase Menu",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     handle_exit,
    });
    app.registry.binding_registry.add(Binding {
        pattern:   InputPattern::from(&Shortcut::new(KeyCode::F8, false, false, true, false)),
        action_id: PUSH_TOAST.id(),
        layer:     BindingLayer::App,
        priority:  BindingPriority::Normal,
        tag:       None,
    });
    app.registry.add(Action {
        id:          ACTION_ABOUT,
        name:        "About Halcyon",
        description: "About the Halcyon Showcase",
        category:    "Showcase Menu",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     handle_about,
    });
}

fn build_model() -> MenuModel {
    let mut model = MenuModel::new();
    model.add_title("File", vec![action_row(ITEM_FILE_EXIT, "Exit")]);
    model.add_title(
        "Demo",
        vec![
            action_row(ITEM_DEMO_PUSH_TOAST, "Push Toast"),
            MenuItem::Separator,
            action_row(ITEM_DEMO_TOGGLE_TOAST_ENABLED, "Disable \"Push Toast\""),
        ],
    );
    model.add_title("Help", vec![action_row(ITEM_HELP_ABOUT, "About Halcyon")]);
    model
}

fn bind_model(model: &mut MenuModel, registry: &ActionRegistry) {
    model.bind(ITEM_FILE_EXIT, ACTION_EXIT, registry);
    model
        .bind_action(ITEM_DEMO_PUSH_TOAST, toast_action(PUSH_TOAST))
        .expect("Push Toast is an authored command leaf");
    model
        .bind_action(ITEM_DEMO_TOGGLE_TOAST_ENABLED, toast_action(TOGGLE_TOAST_ENABLED))
        .expect("Toggle Push Toast Enabled is an authored command leaf");
    model.bind(ITEM_HELP_ABOUT, ACTION_ABOUT, registry);
}

fn action_row(id: MenuItemId, label: &str) -> MenuItem {
    MenuItem::ActionRow {
        id,
        label: label.to_string(),
        icon: None,
        shortcut: None,
        disabled: false,
        submenu: None,
    }
}

// ---------------------------------------------------------------------------
// Handlers — dispatched by AppRoot::sync_menu_host (SPEC-HAL-333 Class E/G).
// ---------------------------------------------------------------------------

fn handle_exit(cx: &mut AppContext) {
    cx.request_exit();
}

fn handle_about(cx: &mut AppContext) {
    let _ = cx.push_toast("Halcyon Showcase \u{2014} GPU-first professional UI framework", 4000, None);
}
