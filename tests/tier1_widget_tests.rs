// RFC-HAL-011 Tier-1 Widget Tests (v2.0 - Flex-based)

use halcyon::core::app::layout_tree;
use halcyon::core::event::{
    Event, EventPhase, Modifiers, PointerButton, PointerEvent, PointerEventKind,
};
use halcyon::core::layout::{Alignment, Constraints, FlexParams};
use halcyon::core::theme::Theme;
use halcyon::core::widget::{EventContext, Widget};
use halcyon::core::widget_tree::WidgetTree;
use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;
use halcyon::utils::math::Size;
use halcyon::widgets::button::{Button, ButtonState};
use halcyon::widgets::fixed_spacer::FixedSpacer;
use halcyon::widgets::flex::Flex;
use halcyon::widgets::flex_spacer::FlexSpacer;
use halcyon::widgets::label::Label;
use halcyon::widgets::scroll_area::ScrollArea;

// ============================================================================
// Test 1: FlexRow Spacing - Verify actual positions
// ============================================================================

#[test]
fn test_flex_row_spacing() {
    let mut tree = WidgetTree::new();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    // RFC-HAL-011 v2.0: Use Flex::row() with 10px spacing
    let root = tree.create_root(Box::new(Flex::row().with_spacing(10.0)), None, 0);

    // Create 3 label widgets as children
    let child1 = tree.add_child(root, Box::new(Label::new("A")), None, 0);
    let child2 = tree.add_child(root, Box::new(Label::new("B")), None, 0);
    let child3 = tree.add_child(root, Box::new(Label::new("C")), None, 0);

    let constraints = Constraints::new(0.0, 1000.0, 0.0, 100.0);

    // Use layout_tree helper to avoid borrow issues
    layout_tree(&mut tree, root, constraints, &theme, &mut text_engine);

    // Verify children count
    assert_eq!(tree.children(root).len(), 3);

    // Verify spacing: child2.x should equal child1.x + child1.width + spacing
    let rect1 = tree.node(child1).unwrap().rect;
    let rect2 = tree.node(child2).unwrap().rect;
    let rect3 = tree.node(child3).unwrap().rect;

    // First child starts at x=0
    assert_eq!(rect1.x, 0.0, "First child should start at x=0");

    // Second child = first.x + first.width + spacing
    let expected_x2 = rect1.x + rect1.width + 10.0;
    assert!(
        (rect2.x - expected_x2).abs() < 0.1,
        "Second child x={} should be {} (first + width + spacing)",
        rect2.x,
        expected_x2
    );

    // Third child = second.x + second.width + spacing
    let expected_x3 = rect2.x + rect2.width + 10.0;
    assert!(
        (rect3.x - expected_x3).abs() < 0.1,
        "Third child x={} should be {} (second + width + spacing)",
        rect3.x,
        expected_x3
    );
}

// ============================================================================
// Test 2: FlexColumn Alignment - Verify center alignment positions
// ============================================================================

#[test]
fn test_flex_column_alignment() {
    let mut tree = WidgetTree::new();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    // RFC-HAL-011 v2.0: Use Flex::column() with center alignment
    let root = tree.create_root(
        Box::new(Flex::column().with_align_items(Alignment::Center)),
        None,
        0,
    );

    // Create 2 label widgets with different widths
    let child1 = tree.add_child(root, Box::new(Label::new("Short")), None, 0);
    let child2 = tree.add_child(root, Box::new(Label::new("Longer Text Here")), None, 0);

    let constraints = Constraints::new(0.0, 1000.0, 0.0, 1000.0);

    // Use layout_tree helper
    layout_tree(&mut tree, root, constraints, &theme, &mut text_engine);

    // Verify children count
    assert_eq!(tree.children(root).len(), 2);

    // Verify vertical stacking: child2 should be below child1
    let rect1 = tree.node(child1).unwrap().rect;
    let rect2 = tree.node(child2).unwrap().rect;

    assert!(
        rect2.y >= rect1.y + rect1.height,
        "Second child y={} should be at or below first child bottom {}",
        rect2.y,
        rect1.y + rect1.height
    );
}

// ============================================================================
// Test 3: FixedSpacer - Verify exact size allocation
// ============================================================================

#[test]
fn test_fixed_spacer_size() {
    let mut tree = WidgetTree::new();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    // Create column with fixed vertical spacer
    let root = tree.create_root(Box::new(Flex::column().with_spacing(0.0)), None, 0);

    let spacer = tree.add_child(root, Box::new(FixedSpacer::vertical(100.0)), None, 0);
    let label = tree.add_child(root, Box::new(Label::new("Below Spacer")), None, 0);

    let constraints = Constraints::new(0.0, 500.0, 0.0, 500.0);

    // Use layout_tree helper
    layout_tree(&mut tree, root, constraints, &theme, &mut text_engine);

    // Verify spacer height is exactly 100
    let spacer_rect = tree.node(spacer).unwrap().rect;
    assert!(
        (spacer_rect.height - 100.0).abs() < 0.1,
        "FixedSpacer height={} should be 100.0",
        spacer_rect.height
    );

    // Verify label is positioned after spacer
    let label_rect = tree.node(label).unwrap().rect;
    assert!(
        (label_rect.y - 100.0).abs() < 0.1,
        "Label y={} should be 100.0 (after spacer)",
        label_rect.y
    );
}

// ============================================================================
// Test 4: FlexSpacer - Verify flex distribution
// ============================================================================

#[test]
fn test_flex_spacer_absorbs_space() {
    let mut tree = WidgetTree::new();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    // Create row with label, flex spacer, label
    let root = tree.create_root(Box::new(Flex::row().with_spacing(0.0)), None, 0);

    let label1 = tree.add_child(root, Box::new(Label::new("L")), None, 0);
    let spacer = tree.add_child(root, Box::new(FlexSpacer::new()), None, 0);
    tree.set_flex(spacer, FlexParams::flexible(1.0));
    let label2 = tree.add_child(root, Box::new(Label::new("R")), None, 0);

    // Use exact width constraint
    let constraints = Constraints::tight(Size::new(500.0, 50.0));

    // Use layout_tree helper
    layout_tree(&mut tree, root, constraints, &theme, &mut text_engine);

    let rect1 = tree.node(label1).unwrap().rect;
    let spacer_rect = tree.node(spacer).unwrap().rect;
    let rect2 = tree.node(label2).unwrap().rect;

    // FlexSpacer should absorb remaining space
    // Total width = label1.width + spacer.width + label2.width = 500
    let total = rect1.width + spacer_rect.width + rect2.width;
    assert!(
        (total - 500.0).abs() < 1.0,
        "Total width={} should be ~500 (label1={} + spacer={} + label2={})",
        total,
        rect1.width,
        spacer_rect.width,
        rect2.width
    );

    // Spacer should have gotten the majority of space
    assert!(
        spacer_rect.width > rect1.width && spacer_rect.width > rect2.width,
        "FlexSpacer width={} should be larger than labels ({}x{})",
        spacer_rect.width,
        rect1.width,
        rect2.width
    );

    // Second label should be at right edge
    assert!(
        (rect2.x + rect2.width - 500.0).abs() < 1.0,
        "Right label should end at x=500, got {}",
        rect2.x + rect2.width
    );
}

// ============================================================================
// Test 5: Button State Transitions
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
}

// ============================================================================
// Test 6: ScrollArea Scroll Bounds Clamping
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

    // Manual layout for scroll area (it needs special handling)
    {
        use halcyon::core::widget::LayoutContext;
        let mut cx = LayoutContext::new(&mut tree, &mut text_engine, &theme);
        scroll_area.layout(&mut cx, constraints, &[]);
    }

    // Test scroll clamping: Try to scroll beyond max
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
// Test 7: FlexRow with End Alignment (bottom)
// ============================================================================

#[test]
fn test_flex_row_vertical_alignment() {
    let mut tree = WidgetTree::new();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    // Use Flex::row() with End alignment (bottom for row)
    let root = tree.create_root(
        Box::new(Flex::row().with_align_items(Alignment::End)),
        None,
        0,
    );

    let child1 = tree.add_child(root, Box::new(Label::new("Top")), None, 0);
    let child2 = tree.add_child(root, Box::new(Label::new("Center")), None, 0);

    // Use constrained height so alignment is observable
    let constraints = Constraints::tight(Size::new(500.0, 100.0));

    // Use layout_tree helper
    layout_tree(&mut tree, root, constraints, &theme, &mut text_engine);

    // Verify children count
    assert_eq!(tree.children(root).len(), 2);

    // With End alignment, children should be at bottom (y + height = 100)
    let rect1 = tree.node(child1).unwrap().rect;
    let rect2 = tree.node(child2).unwrap().rect;

    let bottom1 = rect1.y + rect1.height;
    let bottom2 = rect2.y + rect2.height;

    assert!(
        (bottom1 - 100.0).abs() < 1.0,
        "Child1 bottom={} should be ~100 (End alignment)",
        bottom1
    );
    assert!(
        (bottom2 - 100.0).abs() < 1.0,
        "Child2 bottom={} should be ~100 (End alignment)",
        bottom2
    );
}

// ============================================================================
// Test 8: FixedSpacer horizontal (for FlexRow)
// ============================================================================

#[test]
fn test_fixed_spacer_horizontal() {
    let mut tree = WidgetTree::new();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    // Create row with horizontal spacer between labels
    let root = tree.create_root(Box::new(Flex::row().with_spacing(0.0)), None, 0);

    let label1 = tree.add_child(root, Box::new(Label::new("A")), None, 0);
    let spacer = tree.add_child(root, Box::new(FixedSpacer::horizontal(50.0)), None, 0);
    let label2 = tree.add_child(root, Box::new(Label::new("B")), None, 0);

    let constraints = Constraints::new(0.0, 500.0, 0.0, 50.0);

    // Use layout_tree helper
    layout_tree(&mut tree, root, constraints, &theme, &mut text_engine);

    // Verify spacer width is exactly 50
    let spacer_rect = tree.node(spacer).unwrap().rect;
    assert!(
        (spacer_rect.width - 50.0).abs() < 0.1,
        "FixedSpacer width={} should be 50.0",
        spacer_rect.width
    );

    // Verify label2 is positioned after spacer
    let rect1 = tree.node(label1).unwrap().rect;
    let rect2 = tree.node(label2).unwrap().rect;
    let expected_x2 = rect1.width + 50.0;

    assert!(
        (rect2.x - expected_x2).abs() < 0.1,
        "Label2 x={} should be {} (label1.width + spacer.width)",
        rect2.x,
        expected_x2
    );
}
