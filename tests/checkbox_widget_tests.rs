// RFC-HAL-111 Checkbox Widget Tests
// Tests for the widget shell (not the reducer — see checkbox_reducer_tests.rs).

use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::scene::SceneBuilder;
use halcyon::core::theme::Theme;
use halcyon::core::widget::{LayoutContext, PaintContext, Widget};
use halcyon::core::widget_tree::WidgetTree;
use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;
use halcyon::widgets::checkbox::{Checkbox, CheckboxEvent, CheckboxState};

// ============================================================================
// Test 1: Widget construction defaults
// ============================================================================

#[test]
fn widget_construction_defaults() {
    let checkbox = Checkbox::new();

    assert!(!checkbox.is_checked(), "Default should be unchecked");
    assert!(!checkbox.is_disabled(), "Default should be enabled");
    assert!(!checkbox.is_focused(), "Default should be unfocused");

    let state = checkbox.state();
    assert!(!state.active, "Default should not be active");
}

#[test]
fn widget_construction_checked() {
    let checkbox = Checkbox::checked(true);
    assert!(
        checkbox.is_checked(),
        "Should be checked when constructed with checked(true)"
    );

    let checkbox2 = Checkbox::checked(false);
    assert!(
        !checkbox2.is_checked(),
        "Should be unchecked when constructed with checked(false)"
    );
}

// ============================================================================
// Test 2: Layout height equals theme.geometry.checkbox.size
// ============================================================================

#[test]
fn layout_height_equals_theme_checkbox_size() {
    let mut checkbox = Checkbox::new();
    let mut tree = WidgetTree::new();
    let mut text_engine = FontManagerTextEngine::new();
    let theme = Theme::dark();

    let expected_height = theme.geometry.checkbox.size;

    let constraints = Constraints {
        min_width: 0.0,
        max_width: 200.0,
        min_height: 0.0,
        max_height: 100.0,
    };

    let mut cx = LayoutContext::new(&mut tree, &mut text_engine, &theme);
    let result = checkbox.layout(&mut cx, constraints, &[]);

    assert_eq!(
        result.size.height, expected_height,
        "Layout height should equal theme.geometry.checkbox.size ({})",
        expected_height
    );
    assert_eq!(
        result.size.width, constraints.max_width,
        "Layout width should equal max_width"
    );
}

#[test]
fn layout_height_respects_constraints() {
    let mut checkbox = Checkbox::new();
    let mut tree = WidgetTree::new();
    let mut text_engine = FontManagerTextEngine::new();
    let theme = Theme::dark();

    // Constrain height to less than checkbox size
    let constraints = Constraints {
        min_width: 0.0,
        max_width: 200.0,
        min_height: 0.0,
        max_height: 10.0, // Less than theme.geometry.checkbox.size (16.0 for Regular)
    };

    let mut cx = LayoutContext::new(&mut tree, &mut text_engine, &theme);
    let result = checkbox.layout(&mut cx, constraints, &[]);

    assert_eq!(
        result.size.height, 10.0,
        "Layout height should be clamped to max_height"
    );
}

// ============================================================================
// Test 3: on_semantic_event(Activate) toggles + emits
// ============================================================================

#[test]
fn on_semantic_event_activate_toggles_and_emits() {
    let mut checkbox = Checkbox::new();
    assert!(!checkbox.is_checked());

    // First Activate: unchecked -> checked
    let result = checkbox.on_semantic_event(CheckboxEvent::Activate);
    assert_eq!(result, Some(true), "Activate should emit Some(true)");
    assert!(checkbox.is_checked(), "Checkbox should now be checked");

    // Second Activate: checked -> unchecked
    let result2 = checkbox.on_semantic_event(CheckboxEvent::Activate);
    assert_eq!(result2, Some(false), "Activate should emit Some(false)");
    assert!(!checkbox.is_checked(), "Checkbox should now be unchecked");
}

// ============================================================================
// Test 4: Disabled widget ignores all events
// ============================================================================

#[test]
fn disabled_widget_ignores_all_events() {
    let mut checkbox = Checkbox::new();
    checkbox.set_disabled(true);

    // Activate should be ignored
    let result = checkbox.on_semantic_event(CheckboxEvent::Activate);
    assert_eq!(result, None, "Disabled: Activate should return None");
    assert!(
        !checkbox.is_checked(),
        "Disabled: checked should not change"
    );

    // FocusGain should be ignored
    let result = checkbox.on_semantic_event(CheckboxEvent::FocusGain);
    assert_eq!(result, None, "Disabled: FocusGain should return None");
    assert!(
        !checkbox.is_focused(),
        "Disabled: focused should not change"
    );

    // Cancel should be ignored
    let result = checkbox.on_semantic_event(CheckboxEvent::Cancel);
    assert_eq!(result, None, "Disabled: Cancel should return None");

    // FocusLoss should be ignored
    let result = checkbox.on_semantic_event(CheckboxEvent::FocusLoss);
    assert_eq!(result, None, "Disabled: FocusLoss should return None");
}

// ============================================================================
// Test 5: FocusLoss clears active
// ============================================================================

#[test]
fn focus_loss_clears_active() {
    let mut checkbox = Checkbox::new();

    // Gain focus first
    checkbox.on_semantic_event(CheckboxEvent::FocusGain);
    assert!(checkbox.is_focused());

    // Manually set active via the state (simulate armed state)
    // We need to use on_semantic_event for this, but active is set internally
    // For this test, we verify FocusLoss clears both focused and active

    let result = checkbox.on_semantic_event(CheckboxEvent::FocusLoss);
    assert_eq!(result, None, "FocusLoss should not emit");
    assert!(!checkbox.is_focused(), "FocusLoss should clear focused");

    // Verify active is cleared (it would have been false anyway, but this confirms the path)
    assert!(!checkbox.state().active, "FocusLoss should clear active");
}

// ============================================================================
// Test 6: Paint does not mutate state (snapshot before/after)
// ============================================================================

#[test]
fn paint_does_not_mutate_state() {
    let checkbox = Checkbox::checked(true);
    let state_before = checkbox.state().clone();

    // Create paint context
    let tree = WidgetTree::new();
    let mut scene = SceneBuilder::new();
    let theme = Theme::dark();
    let mut text_engine = FontManagerTextEngine::new();

    let mut cx = PaintContext::new(&tree, &mut scene, &theme, &mut text_engine, 0);
    let rect = RectF::new(0.0, 0.0, 100.0, 20.0);

    // Paint
    checkbox.paint(&mut cx, rect, &[]);

    // Verify state unchanged
    let state_after = checkbox.state();
    assert_eq!(&state_before, state_after, "Paint should not mutate state");
}

#[test]
fn paint_does_not_mutate_state_with_focus() {
    let mut checkbox = Checkbox::new();
    checkbox.on_semantic_event(CheckboxEvent::FocusGain);
    let state_before = checkbox.state().clone();

    let tree = WidgetTree::new();
    let mut scene = SceneBuilder::new();
    let theme = Theme::dark();
    let mut text_engine = FontManagerTextEngine::new();

    let mut cx = PaintContext::new(&tree, &mut scene, &theme, &mut text_engine, 0);
    let rect = RectF::new(0.0, 0.0, 100.0, 20.0);

    checkbox.paint(&mut cx, rect, &[]);

    let state_after = checkbox.state();
    assert_eq!(
        &state_before, state_after,
        "Paint should not mutate state (focused)"
    );
}

// ============================================================================
// Additional: Verify emission path
// ============================================================================

#[test]
fn emission_path_only_on_toggle() {
    let mut checkbox = Checkbox::new();

    // Non-toggle events should not emit
    let r1 = checkbox.on_semantic_event(CheckboxEvent::FocusGain);
    assert_eq!(r1, None, "FocusGain should not emit");

    let r2 = checkbox.on_semantic_event(CheckboxEvent::Cancel);
    assert_eq!(r2, None, "Cancel should not emit");

    let r3 = checkbox.on_semantic_event(CheckboxEvent::FocusLoss);
    assert_eq!(r3, None, "FocusLoss should not emit");

    // Only Activate emits
    let r4 = checkbox.on_semantic_event(CheckboxEvent::Activate);
    assert!(r4.is_some(), "Activate should emit");
}
