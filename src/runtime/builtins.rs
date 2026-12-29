//! Existing built-in action metadata and tagged default key bindings.
//! [`register_builtin_actions`] is called by the existing application root constructor.
//! It populates a supplied registry; input context admission and command execution
//! remain with their established owners.

use crate::{
    core::event::KeyCode,
    runtime::{
        actions::{Action, ActionHandler, ActionId, ActionRegistry, ActionScope, Shortcut},
        binding_registry::*,
    },
};

/// Attempts the built-in legacy descriptors and appends tagged navigation defaults.
/// The two Global descriptors are Toggle Theme (ID `1`) and Open Action Palette
/// (ID `2`), with shortcuts offered on fresh legacy registration. Engine navigation,
/// mode and activation IDs receive metadata with no-op handlers; the event router
/// owns their actual admission and dispatch.
///
/// Fourteen System/Normal defaults are appended with the `navigation` tag. Storing
/// these defaults does not decide the current input mode. Repeated calls append those
/// tagged entries again, so this bootstrap is not idempotent. Existing metadata
/// conflicts follow the compatibility registration paths and are not returned here.
///
/// [`AppRoot::new`](crate::core::app::AppRoot::new) calls this for its context's registry.
/// Call it once for a standalone registry if you want the same defaults.
/// Registration invokes none of the handlers.
pub fn register_builtin_actions(registry: &mut ActionRegistry) {
    // Application legacy actions.
    registry.add(Action {
        id:          ActionId(1),
        name:        "Toggle Theme",
        description: "Switch between light and dark theme",
        category:    "System",
        shortcut:    Some(Shortcut::ctrl_shift(KeyCode::Character('l'))),
        scope:       ActionScope::Global,
        handler:     |cx| {
            let mut theme = cx.theme.clone();
            theme.toggle();
            cx.set_theme(theme);
            tracing::info!("Theme toggled to {}", if cx.theme.is_dark() { "dark" } else { "light" });
        },
    });

    // Action 2: Open Action Palette (Cmd+Shift+P on macOS, Ctrl+Shift+P elsewhere)
    registry.add(Action {
        id:          ActionId(2),
        name:        "Open Action Palette",
        description: "Search and execute actions",
        category:    "System",
        shortcut:    Some(Shortcut::platform_command(KeyCode::Character('p'), true)),
        scope:       ActionScope::Global,
        handler:     |cx| {
            let modal = Box::new(crate::core::action_palette_modal::ActionPaletteModal::new());
            cx.queue_nav(crate::core::app::NavCommand::OpenModal(modal));
        },
    });

    // Reserved engine metadata; input owners dispatch these identities.

    let noop: ActionHandler = |_cx| {};

    // Spatial navigation
    registry.add_engine_metadata(Action {
        id:          ActionId::FOCUS_LEFT,
        name:        "Focus Left",
        description: "Move focus to nearest widget to the left",
        category:    "Navigation",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     noop,
    });

    registry.add_engine_metadata(Action {
        id:          ActionId::FOCUS_RIGHT,
        name:        "Focus Right",
        description: "Move focus to nearest widget to the right",
        category:    "Navigation",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     noop,
    });

    registry.add_engine_metadata(Action {
        id:          ActionId::FOCUS_UP,
        name:        "Focus Up",
        description: "Move focus to nearest widget above",
        category:    "Navigation",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     noop,
    });

    registry.add_engine_metadata(Action {
        id:          ActionId::FOCUS_DOWN,
        name:        "Focus Down",
        description: "Move focus to nearest widget below",
        category:    "Navigation",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     noop,
    });

    // Structural navigation
    registry.add_engine_metadata(Action {
        id:          ActionId::FOCUS_NEXT,
        name:        "Focus Next",
        description: "Move focus to next widget in tab order",
        category:    "Navigation",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     noop,
    });

    registry.add_engine_metadata(Action {
        id:          ActionId::FOCUS_PREV,
        name:        "Focus Previous",
        description: "Move focus to previous widget in tab order",
        category:    "Navigation",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     noop,
    });

    // Mode transitions
    registry.add_engine_metadata(Action {
        id:          ActionId::ENTER_WIDGET,
        name:        "Enter Widget",
        description: "Enter capture mode or push focus scope",
        category:    "Navigation",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     noop,
    });

    registry.add_engine_metadata(Action {
        id:          ActionId::RELEASE_CAPTURE,
        name:        "Release Capture",
        description: "Release keyboard capture, return to navigation mode",
        category:    "Navigation",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     noop,
    });

    registry.add_engine_metadata(Action {
        id:          ActionId::EXIT_SCOPE,
        name:        "Exit Scope",
        description: "Pop current focus scope level",
        category:    "Navigation",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     noop,
    });

    // Activation
    registry.add_engine_metadata(Action {
        id:          ActionId::ACTIVATE,
        name:        "Activate",
        description: "Activate focused widget without mode change",
        category:    "Navigation",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     noop,
    });

    // Tagged defaults; current input-context admission remains input-owned.

    // Directional defaults: h, l, k, j.
    registry.binding_registry.add(Binding {
        pattern:   InputPattern::key_only(KeyCode::Character('h')),
        action_id: ActionId::FOCUS_LEFT,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });

    registry.binding_registry.add(Binding {
        pattern:   InputPattern::key_only(KeyCode::Character('l')),
        action_id: ActionId::FOCUS_RIGHT,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });

    registry.binding_registry.add(Binding {
        pattern:   InputPattern::key_only(KeyCode::Character('k')),
        action_id: ActionId::FOCUS_UP,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });

    registry.binding_registry.add(Binding {
        pattern:   InputPattern::key_only(KeyCode::Character('j')),
        action_id: ActionId::FOCUS_DOWN,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });

    // Directional defaults: arrow keys.
    registry.binding_registry.add(Binding {
        pattern:   InputPattern::key_only(KeyCode::Left),
        action_id: ActionId::FOCUS_LEFT,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });

    registry.binding_registry.add(Binding {
        pattern:   InputPattern::key_only(KeyCode::Right),
        action_id: ActionId::FOCUS_RIGHT,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });

    registry.binding_registry.add(Binding {
        pattern:   InputPattern::key_only(KeyCode::Up),
        action_id: ActionId::FOCUS_UP,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });

    registry.binding_registry.add(Binding {
        pattern:   InputPattern::key_only(KeyCode::Down),
        action_id: ActionId::FOCUS_DOWN,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });

    // Structural defaults: Tab and Shift+Tab.
    registry.binding_registry.add(Binding {
        pattern:   InputPattern::key_only(KeyCode::Tab),
        action_id: ActionId::FOCUS_NEXT,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });

    registry.binding_registry.add(Binding {
        pattern:   InputPattern {
            key:   (KeyCode::Tab).into(),
            ctrl:  false,
            alt:   false,
            shift: true,
            meta:  false,
        },
        action_id: ActionId::FOCUS_PREV,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });

    // Enter-widget defaults: i and Enter.
    registry.binding_registry.add(Binding {
        pattern:   InputPattern::key_only(KeyCode::Character('i')),
        action_id: ActionId::ENTER_WIDGET,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });

    registry.binding_registry.add(Binding {
        pattern:   InputPattern::key_only(KeyCode::Enter),
        action_id: ActionId::ENTER_WIDGET,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });

    // Activation default: Space.
    registry.binding_registry.add(Binding {
        pattern:   InputPattern::key_only(KeyCode::Space),
        action_id: ActionId::ACTIVATE,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });

    // Scope-exit default: Escape.
    registry.binding_registry.add(Binding {
        pattern:   InputPattern::key_only(KeyCode::Escape),
        action_id: ActionId::EXIT_SCOPE,
        layer:     BindingLayer::System,
        priority:  BindingPriority::Normal,
        tag:       Some("navigation"),
    });
}
