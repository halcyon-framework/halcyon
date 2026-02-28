use crate::core::event::KeyCode;
use crate::runtime::actions::{ActionId, Shortcut};
use crate::runtime::binding_registry::*;

#[test]
fn test_basic_lookup() {
    let mut reg = BindingRegistry::new();
    let pattern = InputPattern::key_only(KeyCode::Character('a'));
    let action = ActionId(1);

    reg.add(Binding {
        pattern,
        action_id: action,
        layer: BindingLayer::System,
        priority: BindingPriority::Normal,
        tag: None,
    });

    assert_eq!(reg.lookup(&pattern), Some(action));
}

#[test]
fn test_layer_override() {
    let mut reg = BindingRegistry::new();
    let pattern = InputPattern::key_only(KeyCode::Character('x'));
    let system_action = ActionId(10);
    let app_action = ActionId(20);

    reg.add(Binding {
        pattern,
        action_id: system_action,
        layer: BindingLayer::System,
        priority: BindingPriority::Normal,
        tag: None,
    });
    reg.add(Binding {
        pattern,
        action_id: app_action,
        layer: BindingLayer::App,
        priority: BindingPriority::Normal,
        tag: None,
    });

    // App wins over System (same priority, higher layer)
    assert_eq!(reg.lookup(&pattern), Some(app_action));
}

#[test]
fn test_priority_override() {
    let mut reg = BindingRegistry::new();
    let pattern = InputPattern::key_only(KeyCode::Character('z'));
    let app_soft = ActionId(30);
    let system_hard = ActionId(40);

    reg.add(Binding {
        pattern,
        action_id: app_soft,
        layer: BindingLayer::App,
        priority: BindingPriority::Soft,
        tag: None,
    });
    reg.add(Binding {
        pattern,
        action_id: system_hard,
        layer: BindingLayer::System,
        priority: BindingPriority::Hard,
        tag: None,
    });

    // Hard wins regardless of layer
    assert_eq!(reg.lookup(&pattern), Some(system_hard));
}

#[test]
fn test_runtime_layer_swap() {
    let mut reg = BindingRegistry::new();
    let pattern = InputPattern::key_only(KeyCode::Character('n'));
    let nav_action = ActionId(50);
    let capture_action = ActionId(60);

    // Add tagged runtime bindings ("nav_mode")
    reg.add(Binding {
        pattern,
        action_id: nav_action,
        layer: BindingLayer::Runtime,
        priority: BindingPriority::Normal,
        tag: Some("nav_mode"),
    });
    assert_eq!(reg.lookup(&pattern), Some(nav_action));

    // Remove by tag
    reg.remove_by_tag("nav_mode");
    assert_eq!(reg.lookup(&pattern), None);

    // Add different tagged bindings ("capture_mode")
    reg.add(Binding {
        pattern,
        action_id: capture_action,
        layer: BindingLayer::Runtime,
        priority: BindingPriority::Normal,
        tag: Some("capture_mode"),
    });
    assert_eq!(reg.lookup(&pattern), Some(capture_action));
}

#[test]
fn test_remove_all_runtime() {
    let mut reg = BindingRegistry::new();
    let pattern_a = InputPattern::key_only(KeyCode::Character('a'));
    let pattern_b = InputPattern::key_only(KeyCode::Character('b'));
    let system_action = ActionId(70);
    let runtime_action_a = ActionId(80);
    let runtime_action_b = ActionId(90);

    // System binding
    reg.add(Binding {
        pattern: pattern_a,
        action_id: system_action,
        layer: BindingLayer::System,
        priority: BindingPriority::Normal,
        tag: None,
    });
    // Runtime bindings
    reg.add(Binding {
        pattern: pattern_a,
        action_id: runtime_action_a,
        layer: BindingLayer::Runtime,
        priority: BindingPriority::Normal,
        tag: Some("mode"),
    });
    reg.add(Binding {
        pattern: pattern_b,
        action_id: runtime_action_b,
        layer: BindingLayer::Runtime,
        priority: BindingPriority::Normal,
        tag: Some("mode"),
    });

    // Runtime overrides system for pattern_a
    assert_eq!(reg.lookup(&pattern_a), Some(runtime_action_a));
    assert_eq!(reg.lookup(&pattern_b), Some(runtime_action_b));

    // Clear runtime
    reg.remove_all_runtime();

    // System binding survives, runtime bindings gone
    assert_eq!(reg.lookup(&pattern_a), Some(system_action));
    assert_eq!(reg.lookup(&pattern_b), None);
}

#[test]
fn test_no_binding_returns_none() {
    let mut reg = BindingRegistry::new();
    let pattern = InputPattern::key_only(KeyCode::Character('q'));
    assert_eq!(reg.lookup(&pattern), None);
}

#[test]
fn test_single_action_per_input() {
    // FORBID-ACT-BIND-MULTI: same pattern never produces multiple ActionIds
    let mut reg = BindingRegistry::new();
    let pattern = InputPattern::key_only(KeyCode::Character('m'));

    reg.add(Binding {
        pattern,
        action_id: ActionId(100),
        layer: BindingLayer::System,
        priority: BindingPriority::Normal,
        tag: None,
    });
    reg.add(Binding {
        pattern,
        action_id: ActionId(200),
        layer: BindingLayer::App,
        priority: BindingPriority::Normal,
        tag: None,
    });
    reg.add(Binding {
        pattern,
        action_id: ActionId(300),
        layer: BindingLayer::Runtime,
        priority: BindingPriority::Soft,
        tag: None,
    });

    // Exactly one result — App/Normal beats Runtime/Soft (priority wins),
    // and App/Normal beats System/Normal (higher layer wins)
    let result = reg.lookup(&pattern);
    assert!(result.is_some());
    assert_eq!(result, Some(ActionId(200)));
}

#[test]
fn test_from_conversions() {
    use crate::core::event::Modifiers;

    let key = KeyCode::Character('p');
    let mods = Modifiers {
        ctrl: true,
        alt: false,
        shift: true,
        meta: false,
    };

    let from_method = InputPattern::from_key_modifiers(key, mods);

    let shortcut = Shortcut::new(key, true, false, true, false);
    let from_shortcut = InputPattern::from(&shortcut);

    assert_eq!(from_method, from_shortcut);
    assert_eq!(from_method.key, key);
    assert!(from_method.ctrl);
    assert!(!from_method.alt);
    assert!(from_method.shift);
    assert!(!from_method.meta);
}

#[test]
fn test_engine_action_ids_are_engine() {
    assert!(ActionId::FOCUS_LEFT.is_engine_action());
    assert!(ActionId::FOCUS_RIGHT.is_engine_action());
    assert!(ActionId::FOCUS_UP.is_engine_action());
    assert!(ActionId::FOCUS_DOWN.is_engine_action());
    assert!(ActionId::FOCUS_NEXT.is_engine_action());
    assert!(ActionId::FOCUS_PREV.is_engine_action());
    assert!(ActionId::ENTER_WIDGET.is_engine_action());
    assert!(ActionId::RELEASE_CAPTURE.is_engine_action());
    assert!(ActionId::EXIT_SCOPE.is_engine_action());
    assert!(ActionId::ACTIVATE.is_engine_action());
}

#[test]
fn test_app_actions_not_engine() {
    assert!(!ActionId(1).is_engine_action()); // theme toggle
    assert!(!ActionId(2).is_engine_action()); // action palette
    assert!(!ActionId(1000).is_engine_action());
}

#[test]
fn test_keyboard_mode_default() {
    use crate::core::event::KeyboardAuthorityMode;
    assert_eq!(
        KeyboardAuthorityMode::default(),
        KeyboardAuthorityMode::Navigation
    );
}

#[test]
fn test_domain_state_default_mode() {
    use crate::core::event::{InteractionDomainState, KeyboardAuthorityMode};
    let state = InteractionDomainState::new();
    assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
}
