use crate::core::app::{layout_tree, test_begin_frame_layout_tracking};
use crate::core::event::{
    Event, EventPhase, KeyboardAuthorityMode, Modifiers, PointerButton, PointerEvent,
    PointerEventKind, PointerId, PointerType,
};
use crate::core::layout::Constraints;
use crate::core::math::Size;
use crate::core::rect_authority::LayoutAuthorityGuard;
use crate::core::theme::Theme;
use crate::core::widget::{EventContext, WidgetDowncast};
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::widgets::fixed_spacer::FixedSpacer;
use crate::widgets::split_pane::SplitPane;

const HANDLE_GUTTER: f32 = 9.0;
const WORKBENCH_REPRO_WIDTH: f32 = 591.0;
const LEADING_MIN: f32 = 420.0;
const TRAILING_MIN: f32 = 220.0;

fn assert_approx_eq(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() <= 0.1,
        "expected {actual} to approximately equal {expected}"
    );
}

fn pointer_event(kind: PointerEventKind, local_pos: (f32, f32)) -> Event {
    Event::Pointer(PointerEvent {
        id: PointerId::MOUSE,
        global_pos: local_pos,
        local_pos,
        kind,
        button: Some(PointerButton::Primary),
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
    })
}

fn build_workbench_repro_split() -> (WidgetTree, NodeId, NodeId, NodeId) {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(
        Box::new(
            SplitPane::horizontal(NodeId(0), NodeId(0))
                .initial_ratio(0.74)
                .leading_min(LEADING_MIN)
                .trailing_min(TRAILING_MIN),
        ),
        None,
        0,
    );
    let leading = tree.add_child(root, Box::new(FixedSpacer::new(0.0, 0.0)), None, 0);
    let trailing = tree.add_child(root, Box::new(FixedSpacer::new(0.0, 0.0)), None, 1);

    let split = tree
        .node_mut(root)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<SplitPane>()
        .unwrap();
    split.leading = leading;
    split.trailing = trailing;

    (tree, root, leading, trailing)
}

fn layout_split(tree: &mut WidgetTree, root: NodeId) {
    test_begin_frame_layout_tracking();
    let _guard = LayoutAuthorityGuard::enter();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    layout_tree(
        tree,
        root,
        Constraints::tight(Size::new(WORKBENCH_REPRO_WIDTH, 240.0)),
        &theme,
        &mut text_engine,
        None,
    );
}

#[test]
fn split_pane_proportionally_clamps_when_minimums_exceed_available() {
    let (mut tree, root, leading, trailing) = build_workbench_repro_split();

    layout_split(&mut tree, root);

    let leading_rect = tree.get_rect(leading).unwrap();
    let trailing_rect = tree.get_rect(trailing).unwrap();
    let available = WORKBENCH_REPRO_WIDTH - HANDLE_GUTTER;
    let expected_leading = (available * LEADING_MIN / (LEADING_MIN + TRAILING_MIN)).round();

    assert!(leading_rect.width.is_finite());
    assert!(trailing_rect.width.is_finite());
    assert!(leading_rect.width >= 0.0);
    assert!(trailing_rect.width >= 0.0);
    assert_approx_eq(leading_rect.width, expected_leading);
    assert_approx_eq(trailing_rect.width, available - expected_leading);
    assert_approx_eq(trailing_rect.x, leading_rect.width + HANDLE_GUTTER);
}

#[test]
fn split_pane_drag_does_not_panic_when_minimums_exceed_available() {
    let (mut tree, root, leading, trailing) = build_workbench_repro_split();

    layout_split(&mut tree, root);

    let leading_rect = tree.get_rect(leading).unwrap();
    let root_widget_id = tree.node(root).unwrap().id;
    let tree_ptr = &mut tree as *mut WidgetTree;
    let (mut widget, _children, rect) = tree.take_widget(root).unwrap();

    let down = pointer_event(
        PointerEventKind::Down,
        (leading_rect.width + 1.0, leading_rect.y + 12.0),
    );
    let mut cx = EventContext::new(
        root_widget_id,
        tree_ptr,
        0,
        std::ptr::null_mut(),
        None,
        None,
        false,
        false,
        KeyboardAuthorityMode::Navigation,
    );
    assert!(widget.handle_event(&mut cx, &down, EventPhase::Target));

    let drag = pointer_event(
        PointerEventKind::Move,
        (leading_rect.width + 64.0, leading_rect.y + 12.0),
    );
    let mut cx = EventContext::new(
        root_widget_id,
        tree_ptr,
        0,
        std::ptr::null_mut(),
        None,
        None,
        true,
        false,
        KeyboardAuthorityMode::Navigation,
    );
    assert!(widget.handle_event(&mut cx, &drag, EventPhase::Target));

    {
        let _guard = LayoutAuthorityGuard::enter();
        tree.restore_widget(root, widget, rect);
    }

    layout_split(&mut tree, root);

    let leading_rect = tree.get_rect(leading).unwrap();
    let trailing_rect = tree.get_rect(trailing).unwrap();
    assert!(leading_rect.width.is_finite());
    assert!(trailing_rect.width.is_finite());
    assert!(leading_rect.width >= 0.0);
    assert!(trailing_rect.width >= 0.0);
}
