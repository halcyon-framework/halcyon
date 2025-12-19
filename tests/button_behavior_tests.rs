// RFC-HAL-038: Button Behavior Tests - Pointer Button Filtering
//
// Tests that verify buttons only respond to Primary (left) mouse button,
// ignoring Secondary (right) and other buttons.

use halcyon::core::event::{
    Event, EventPhase, Modifiers, PointerButton, PointerEvent, PointerEventKind, PointerType,
};
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::{NodeId, WidgetTree};
use halcyon::utils::id::WidgetInternalId;
use halcyon::widgets::button::{Button, ButtonState};
use halcyon::widgets::label::Label;
use std::cell::RefCell;
use std::rc::Rc;

// ============================================================================
// Minimal container for tree structure
// ============================================================================

struct TestContainer {
    id: WidgetInternalId,
}

impl TestContainer {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
        }
    }
}

impl WidgetDowncast for TestContainer {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Widget for TestContainer {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(400.0, 200.0))
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }
}

// ============================================================================
// Helper: Create button and EventContext
// ============================================================================

fn setup_button_test(click_count: Rc<RefCell<u32>>) -> (Button, WidgetTree) {
    let mut tree = WidgetTree::new();

    // Create root container
    let root = tree.create_root(Box::new(TestContainer::new()), None, 0);

    // Create a label as the button's child
    let label = tree.add_child(root, Box::new(Label::new("Test")), None, 0);

    // Create button with the label as child
    let count = click_count.clone();
    let button = Button::new(label).with_padding(10.0).on_click(move || {
        *count.borrow_mut() += 1;
    });

    (button, tree)
}

fn get_event_context(tree: &mut WidgetTree, root: NodeId) -> EventContext<'_> {
    let tree_id = tree.node(root).unwrap().id;
    // Create EventContext with valid TreeWidgetId, null tree pointer, 0 frame time, null clipboard
    // (We don't actually use the tree pointer, frame time, or clipboard in these tests)
    EventContext::new(tree_id, std::ptr::null_mut(), 0, std::ptr::null_mut())
}

// ============================================================================
// Helper: Create pointer event
// ============================================================================

fn pointer_event(
    kind: PointerEventKind,
    button: Option<PointerButton>,
    local_pos: (f32, f32),
) -> Event {
    Event::Pointer(PointerEvent {
        global_pos: local_pos,
        local_pos,
        kind,
        button,
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
    })
}

// ============================================================================
// Test 1: Right-click does not press button
// ============================================================================

#[test]
fn test_right_click_does_not_press_button() {
    let click_count = Rc::new(RefCell::new(0u32));
    let (mut button, mut tree) = setup_button_test(click_count.clone());

    // Get root node for EventContext
    let root = tree.root.unwrap();

    // Manually set to Hovered state (simulating hover enter)
    button.state = ButtonState::Hovered;

    // Right-click down - should NOT change state to Pressed
    let right_down = pointer_event(
        PointerEventKind::Down,
        Some(PointerButton::Secondary),
        (50.0, 20.0),
    );
    let mut cx = get_event_context(&mut tree, root);
    let consumed = button.handle_event(&mut cx, &right_down, EventPhase::Target);

    // Event should NOT be consumed
    assert!(
        !consumed,
        "Right-click down should not be consumed by button"
    );

    // State should still be Hovered, NOT Pressed
    assert_eq!(
        button.state,
        ButtonState::Hovered,
        "Right-click should NOT change button to Pressed state"
    );

    // No callback should have fired
    assert_eq!(
        *click_count.borrow(),
        0,
        "Right-click should not trigger callback"
    );
}

// ============================================================================
// Test 2: Right-click does not activate
// ============================================================================

#[test]
fn test_right_click_does_not_activate() {
    let click_count = Rc::new(RefCell::new(0u32));
    let (mut button, mut tree) = setup_button_test(click_count.clone());
    let root = tree.root.unwrap();

    // Start in Normal state
    assert_eq!(button.state, ButtonState::Normal);

    // Right-click down
    let right_down = pointer_event(
        PointerEventKind::Down,
        Some(PointerButton::Secondary),
        (50.0, 20.0),
    );
    let mut cx = get_event_context(&mut tree, root);
    let consumed = button.handle_event(&mut cx, &right_down, EventPhase::Target);
    assert!(!consumed, "Right-click down should not be consumed");

    // Right-click up
    let right_up = pointer_event(
        PointerEventKind::Up,
        Some(PointerButton::Secondary),
        (50.0, 20.0),
    );
    let mut cx = get_event_context(&mut tree, root);
    let consumed = button.handle_event(&mut cx, &right_up, EventPhase::Target);
    assert!(!consumed, "Right-click up should not be consumed");

    // Callback should NOT have fired
    assert_eq!(
        *click_count.borrow(),
        0,
        "Right-click should not trigger activation callback"
    );

    // Button should remain in Normal state
    assert_eq!(
        button.state,
        ButtonState::Normal,
        "Button should remain Normal after right-click"
    );
}

// ============================================================================
// Test 3: Right-click does not capture pointer
// ============================================================================

#[test]
fn test_right_click_does_not_capture_pointer() {
    let click_count = Rc::new(RefCell::new(0u32));
    let (mut button, mut tree) = setup_button_test(click_count.clone());
    let root = tree.root.unwrap();

    // Manually set to Hovered state
    button.state = ButtonState::Hovered;

    // Right-click down - should NOT capture pointer
    let right_down = pointer_event(
        PointerEventKind::Down,
        Some(PointerButton::Secondary),
        (50.0, 20.0),
    );
    let mut cx = get_event_context(&mut tree, root);
    let consumed = button.handle_event(&mut cx, &right_down, EventPhase::Target);

    // Event should NOT be consumed (no capture happened)
    assert!(
        !consumed,
        "Right-click should not consume event (no capture)"
    );

    // Capture should NOT have been requested
    assert!(
        cx.is_capture_requested().is_none(),
        "Right-click should not request pointer capture"
    );

    // State should still be Hovered (no capture transition to Pressed)
    assert_eq!(
        button.state,
        ButtonState::Hovered,
        "Right-click should not trigger capture/press transition"
    );
}

// ============================================================================
// Test 4: Left click still works normally (regression test)
// ============================================================================

#[test]
fn test_left_click_still_works() {
    let click_count = Rc::new(RefCell::new(0u32));
    let (mut button, mut tree) = setup_button_test(click_count.clone());
    let root = tree.root.unwrap();

    // Start in Normal state
    assert_eq!(button.state, ButtonState::Normal);

    // Left-click down (Primary button)
    let left_down = pointer_event(
        PointerEventKind::Down,
        Some(PointerButton::Primary),
        (50.0, 20.0),
    );
    let mut cx = get_event_context(&mut tree, root);
    let consumed = button.handle_event(&mut cx, &left_down, EventPhase::Target);

    // Event should be consumed
    assert!(consumed, "Left-click down should be consumed by button");

    // Button should be Pressed
    assert_eq!(
        button.state,
        ButtonState::Pressed,
        "Left-click should change button to Pressed state"
    );

    // Capture should have been requested
    assert!(
        cx.is_capture_requested().is_some(),
        "Left-click should request pointer capture"
    );

    // Left-click up
    // Note: bounds check will use Size::zero() since we didn't run layout,
    // so we test with position (0, 0) to be "inside" the zero bounds
    let left_up = pointer_event(
        PointerEventKind::Up,
        Some(PointerButton::Primary),
        (0.0, 0.0),
    );
    let mut cx = get_event_context(&mut tree, root);
    let consumed = button.handle_event(&mut cx, &left_up, EventPhase::Target);

    // Event should be consumed
    assert!(consumed, "Left-click up should be consumed by button");

    // Button should be Normal after release
    assert_eq!(
        button.state,
        ButtonState::Normal,
        "Button should be Normal after left-click release"
    );

    // Note: Callback might not fire because bounds = Size::zero() and (0,0) is on the edge
    // The important verification is that the state machine works for Primary button
}

// ============================================================================
// Test 5: Double-click activates button (regression test)
// ============================================================================

#[test]
fn test_double_click_activates_button() {
    let click_count = Rc::new(RefCell::new(0u32));
    let (mut button, mut tree) = setup_button_test(click_count.clone());
    let root = tree.root.unwrap();

    // Start in Normal state
    assert_eq!(button.state, ButtonState::Normal);

    // DoubleClick event (InputFusion emits this when second click is within threshold)
    let double_click = pointer_event(
        PointerEventKind::DoubleClick,
        Some(PointerButton::Primary),
        (50.0, 20.0),
    );
    let mut cx = get_event_context(&mut tree, root);
    let consumed = button.handle_event(&mut cx, &double_click, EventPhase::Target);

    // Event should be consumed
    assert!(
        consumed,
        "DoubleClick should be consumed by button (treated as Down)"
    );

    // Button should be Pressed
    assert_eq!(
        button.state,
        ButtonState::Pressed,
        "DoubleClick should change button to Pressed state"
    );

    // Capture should have been requested
    assert!(
        cx.is_capture_requested().is_some(),
        "DoubleClick should request pointer capture"
    );
}

// ============================================================================
// Test 6: Triple-click activates button (regression test)
// ============================================================================

#[test]
fn test_triple_click_activates_button() {
    let click_count = Rc::new(RefCell::new(0u32));
    let (mut button, mut tree) = setup_button_test(click_count.clone());
    let root = tree.root.unwrap();

    // Start in Normal state
    assert_eq!(button.state, ButtonState::Normal);

    // TripleClick event
    let triple_click = pointer_event(
        PointerEventKind::TripleClick,
        Some(PointerButton::Primary),
        (50.0, 20.0),
    );
    let mut cx = get_event_context(&mut tree, root);
    let consumed = button.handle_event(&mut cx, &triple_click, EventPhase::Target);

    // Event should be consumed
    assert!(
        consumed,
        "TripleClick should be consumed by button (treated as Down)"
    );

    // Button should be Pressed
    assert_eq!(
        button.state,
        ButtonState::Pressed,
        "TripleClick should change button to Pressed state"
    );

    // Capture should have been requested
    assert!(
        cx.is_capture_requested().is_some(),
        "TripleClick should request pointer capture"
    );
}

// ============================================================================
// Test 7: Auxiliary (middle) click does not activate
// ============================================================================

#[test]
fn test_auxiliary_click_does_not_activate() {
    let click_count = Rc::new(RefCell::new(0u32));
    let (mut button, mut tree) = setup_button_test(click_count.clone());
    let root = tree.root.unwrap();

    // Auxiliary (middle mouse) click down
    let aux_down = pointer_event(
        PointerEventKind::Down,
        Some(PointerButton::Auxiliary),
        (50.0, 20.0),
    );
    let mut cx = get_event_context(&mut tree, root);
    let consumed = button.handle_event(&mut cx, &aux_down, EventPhase::Target);
    assert!(!consumed, "Auxiliary click down should not be consumed");

    // Auxiliary click up
    let aux_up = pointer_event(
        PointerEventKind::Up,
        Some(PointerButton::Auxiliary),
        (50.0, 20.0),
    );
    let mut cx = get_event_context(&mut tree, root);
    let consumed = button.handle_event(&mut cx, &aux_up, EventPhase::Target);
    assert!(!consumed, "Auxiliary click up should not be consumed");

    // Callback should NOT have fired
    assert_eq!(
        *click_count.borrow(),
        0,
        "Auxiliary click should not trigger callback"
    );
}
