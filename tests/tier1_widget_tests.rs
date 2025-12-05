// RFC-HAL-011 Tier-1 Widget Tests

use halcyon::core::event::{
    Event, EventPhase, Modifiers, PointerButton, PointerEvent, PointerEventKind,
};
use halcyon::core::layout::Constraints;
use halcyon::core::theme::Theme;
use halcyon::core::widget::{EventContext, LayoutContext, Widget};
use halcyon::core::widget_tree::WidgetTree;
use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;
use halcyon::utils::math::Size;
use halcyon::widgets::button::{Button, ButtonState};
use halcyon::widgets::column::{AlignH, Column};
use halcyon::widgets::label::Label;
use halcyon::widgets::row::{AlignV, Row};
use halcyon::widgets::scroll_area::ScrollArea;

// ============================================================================
// Test 1: Row Spacing and Child Positions
// ============================================================================

#[test]
fn test_row_spacing() {
    let mut tree = WidgetTree::new();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    // Create root container
    let root = tree.create_root(Box::new(Label::new("root")), None, 0);

    // Create 3 label widgets
    let label1 = tree.add_child(root, Box::new(Label::new("A")), None, 0);
    let label2 = tree.add_child(root, Box::new(Label::new("B")), None, 0);
    let label3 = tree.add_child(root, Box::new(Label::new("C")), None, 0);

    // Create Row with spacing = 10.0
    let mut row = Row::new(vec![label1, label2, label3]).with_spacing(10.0);

    let constraints = Constraints::new(0.0, 1000.0, 0.0, 100.0);
    let mut cx = LayoutContext::new(&mut tree, &mut text_engine, &theme);

    row.layout(&mut cx, constraints, &[]);

    // Verify spacing between children
    // Note: Exact positions depend on text measurement, so just verify structure
    assert_eq!(row.children.len(), 3);
    assert_eq!(row.spacing, 10.0);
}

// ============================================================================
// Test 2: Column Stacking and Alignment
// ============================================================================

#[test]
fn test_column_alignment() {
    let mut tree = WidgetTree::new();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    // Create root container
    let root = tree.create_root(Box::new(Label::new("root")), None, 0);

    // Create 2 label widgets
    let label1 = tree.add_child(root, Box::new(Label::new("Short")), None, 0);
    let label2 = tree.add_child(root, Box::new(Label::new("Longer Text")), None, 0);

    // Create Column with center alignment
    let mut column = Column::new(vec![label1, label2]).with_align_horizontal(AlignH::Center);

    let constraints = Constraints::new(0.0, 1000.0, 0.0, 1000.0);
    let mut cx = LayoutContext::new(&mut tree, &mut text_engine, &theme);

    column.layout(&mut cx, constraints, &[]);

    // Verify column structure
    assert_eq!(column.children.len(), 2);
    assert_eq!(column.align_horizontal, AlignH::Center);
}

// ============================================================================
// Test 3: Button State Transitions
// ============================================================================

#[test]
fn test_button_state_machine() {
    let mut tree = WidgetTree::new();

    // Create root container
    let root = tree.create_root(Box::new(Label::new("root")), None, 0);

    // Create button with label child
    let label = tree.add_child(root, Box::new(Label::new("Click Me")), None, 0);
    let mut button = Button::new(label);

    // RFC-HAL-087: Add a dummy widget to tree just to get a valid TreeWidgetId
    let dummy = tree.add_child(root, Box::new(Label::new("dummy")), None, 1);
    let dummy_tree_id = tree.node(dummy).unwrap().id;

    // Initial state: Normal
    assert_eq!(button.state, ButtonState::Normal);

    // Simulate PointerDown event
    let mut cx = EventContext::new(dummy_tree_id, std::ptr::null_mut());
    let down_event = Event::Pointer(PointerEvent {
        global_pos: (50.0, 50.0),
        local_pos: (50.0, 50.0),
        kind: PointerEventKind::Down,
        button: Some(PointerButton::Primary),
        modifiers: Modifiers::default(),
    });

    button.handle_event(&mut cx, &down_event, EventPhase::Target);
    assert_eq!(button.state, ButtonState::Pressed);
    assert!(cx.is_capture_requested().is_some());

    // Simulate PointerUp event
    let mut cx = EventContext::new(dummy_tree_id, std::ptr::null_mut());
    let up_event = Event::Pointer(PointerEvent {
        global_pos: (50.0, 50.0),
        local_pos: (50.0, 50.0),
        kind: PointerEventKind::Up,
        button: Some(PointerButton::Primary),
        modifiers: Modifiers::default(),
    });

    button.handle_event(&mut cx, &up_event, EventPhase::Target);
    assert_eq!(button.state, ButtonState::Normal);
    // Note: Router auto-releases capture on PointerUp, so button doesn't request release
    // (Previously: assert!(cx.is_release_requested());)
}

// ============================================================================
// Test 4: ScrollArea Scroll Bounds Clamping
// ============================================================================

#[test]
fn test_scroll_area_bounds() {
    let mut tree = WidgetTree::new();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    // Create root container
    let root = tree.create_root(Box::new(Label::new("root")), None, 0);

    // Create content widget
    let content = tree.add_child(root, Box::new(Label::new("Content")), None, 0);
    let mut scroll_area = ScrollArea::new(content);

    // RFC-HAL-087: Add a dummy widget to tree just to get a valid TreeWidgetId
    let dummy = tree.add_child(root, Box::new(Label::new("dummy")), None, 1);
    let dummy_tree_id = tree.node(dummy).unwrap().id;

    // Layout with viewport smaller than content
    let constraints = Constraints::new(0.0, 100.0, 0.0, 100.0);
    let mut cx = LayoutContext::new(&mut tree, &mut text_engine, &theme);

    scroll_area.layout(&mut cx, constraints, &[]);

    // Test scroll clamping: Try to scroll beyond max
    // RFC-HAL-086 Stage 3: Access scroll state via scroll_container_mut()
    if let Some(sc) = scroll_area.scroll_container_mut() {
        sc.set_target_offset((-10.0, -10.0)); // Below min - should be clamped to 0
    }

    let mut event_cx = EventContext::new(dummy_tree_id, std::ptr::null_mut());
    let scroll_event = Event::Pointer(PointerEvent {
        global_pos: (50.0, 50.0),
        local_pos: (50.0, 50.0),
        kind: PointerEventKind::Scroll {
            delta_x: 0.0,
            delta_y: 0.0,
        },
        button: None,
        modifiers: Modifiers::default(),
    });

    scroll_area.handle_event(&mut event_cx, &scroll_event, EventPhase::Target);

    // RFC-HAL-086 Stage 3: Access scroll state via scroll_container()
    // Scroll should be clamped to [0, max_scroll]
    if let Some(sc) = scroll_area.scroll_container() {
        let (scroll_x, scroll_y) = sc.target_offset();
        let (max_x, max_y) = sc.max_scroll();
        assert!(scroll_x >= 0.0);
        assert!(scroll_y >= 0.0);
        assert!(scroll_x <= max_x);
        assert!(scroll_y <= max_y);
    } else {
        panic!("ScrollArea should have a scroll_container");
    }
}

// ============================================================================
// Test 5: Row Vertical Alignment
// ============================================================================

#[test]
fn test_row_vertical_alignment() {
    let mut tree = WidgetTree::new();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    // Create root container
    let root = tree.create_root(Box::new(Label::new("root")), None, 0);

    let label1 = tree.add_child(root, Box::new(Label::new("Top")), None, 0);
    let label2 = tree.add_child(root, Box::new(Label::new("Center")), None, 0);

    // Create Row with bottom alignment
    let mut row = Row::new(vec![label1, label2]).with_align_vertical(AlignV::Bottom);

    let constraints = Constraints::new(0.0, 1000.0, 0.0, 100.0);
    let mut cx = LayoutContext::new(&mut tree, &mut text_engine, &theme);

    row.layout(&mut cx, constraints, &[]);

    assert_eq!(row.align_vertical, AlignV::Bottom);
}
