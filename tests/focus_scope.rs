// RFC-HAL-038 Stage 3: Focus Scope Tests

use halcyon::core::app::{compute_absolute_paint_rects, compute_absolute_positions};
use halcyon::core::event::{FusedInputEvent, KeyCode, Modifiers, PointerButton, PointerDevice};
use halcyon::core::event_router::EventRouter;
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget};
use halcyon::core::widget_tree::{NodeId, WidgetTree};
use halcyon::utils::id::{TreeWidgetId, WidgetInternalId};
use halcyon::utils::math::{Point, RectF, Size};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

// ============================================================================
// Focusable Test Widget
// ============================================================================

struct FocusableWidget {
    id: WidgetInternalId,
    events: Rc<RefCell<Vec<ScopeTestEvent>>>,
    label: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
enum ScopeTestEvent {
    OnFocus(&'static str),
    OnBlur(&'static str),
}

impl FocusableWidget {
    fn new(label: &'static str, events: Rc<RefCell<Vec<ScopeTestEvent>>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            events,
            label,
        }
    }
}

impl Widget for FocusableWidget {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(100.0, 50.0))
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn focusable(&self) -> bool {
        true
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.events
            .borrow_mut()
            .push(ScopeTestEvent::OnFocus(self.label));
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.events
            .borrow_mut()
            .push(ScopeTestEvent::OnBlur(self.label));
    }

    fn handle_event(
        &mut self,
        _cx: &mut EventContext,
        _event: &halcyon::core::event::Event,
        _phase: halcyon::core::event::EventPhase,
    ) -> bool {
        false
    }
}

// ============================================================================
// Non-Focusable Container Widget
// ============================================================================

struct ContainerWidget {
    id: WidgetInternalId,
}

impl ContainerWidget {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
        }
    }
}

impl Widget for ContainerWidget {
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

    fn focusable(&self) -> bool {
        false
    }

    fn handle_event(
        &mut self,
        _cx: &mut EventContext,
        _event: &halcyon::core::event::Event,
        _phase: halcyon::core::event::EventPhase,
    ) -> bool {
        false
    }
}

// ============================================================================
// Focus Scope Container (like a modal)
// ============================================================================

struct ScopeWidget {
    id: WidgetInternalId,
}

impl ScopeWidget {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
        }
    }
}

impl Widget for ScopeWidget {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(200.0, 100.0))
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn focusable(&self) -> bool {
        false
    }

    fn is_focus_scope(&self) -> bool {
        true
    }

    fn handle_event(
        &mut self,
        _cx: &mut EventContext,
        _event: &halcyon::core::event::Event,
        _phase: halcyon::core::event::EventPhase,
    ) -> bool {
        false
    }
}

// ============================================================================
// Helper: Create Tab key event
// ============================================================================

fn tab_key_event(shift: bool) -> FusedInputEvent {
    FusedInputEvent::KeyDown {
        time: Instant::now(),
        key_code: KeyCode::Tab,
        modifiers: Modifiers {
            shift,
            ctrl: false,
            alt: false,
            meta: false,
        },
        repeat: false,
    }
}

// ============================================================================
// Helper: Setup tree with global widgets and a scope
// Tree structure:
//   root (container)
//   ├── global_a (focusable)
//   ├── global_b (focusable)
//   └── scope (ScopeWidget)
//       ├── scope_a (focusable)
//       └── scope_b (focusable)
// ============================================================================

struct ScopeTestSetup {
    tree: WidgetTree,
    root: NodeId,
    global_a: NodeId,
    global_b: NodeId,
    scope_node: NodeId,
    scope_a: NodeId,
    scope_b: NodeId,
    id_global_a: TreeWidgetId,
    id_global_b: TreeWidgetId,
    id_scope_a: TreeWidgetId,
    id_scope_b: TreeWidgetId,
    events: Rc<RefCell<Vec<ScopeTestEvent>>>,
}

fn setup_scope_test() -> ScopeTestSetup {
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut tree = WidgetTree::new();

    // Root container
    let root = tree.create_root(Box::new(ContainerWidget::new()), None, 0);
    tree.set_rect(root, RectF::new(0.0, 0.0, 400.0, 300.0));

    // Global widget A
    let global_a = tree.add_child(
        root,
        Box::new(FocusableWidget::new("global_a", events.clone())),
        None,
        0,
    );
    tree.set_rect(global_a, RectF::new(0.0, 0.0, 100.0, 50.0));
    let id_global_a = tree.node(global_a).unwrap().id;

    // Global widget B
    let global_b = tree.add_child(
        root,
        Box::new(FocusableWidget::new("global_b", events.clone())),
        None,
        0,
    );
    tree.set_rect(global_b, RectF::new(110.0, 0.0, 100.0, 50.0));
    let id_global_b = tree.node(global_b).unwrap().id;

    // Scope container (like a modal)
    let scope_node = tree.add_child(root, Box::new(ScopeWidget::new()), None, 0);
    tree.set_rect(scope_node, RectF::new(0.0, 100.0, 200.0, 100.0));

    // Scope widget A
    let scope_a = tree.add_child(
        scope_node,
        Box::new(FocusableWidget::new("scope_a", events.clone())),
        None,
        0,
    );
    tree.set_rect(scope_a, RectF::new(0.0, 0.0, 80.0, 40.0));
    let id_scope_a = tree.node(scope_a).unwrap().id;

    // Scope widget B
    let scope_b = tree.add_child(
        scope_node,
        Box::new(FocusableWidget::new("scope_b", events.clone())),
        None,
        0,
    );
    tree.set_rect(scope_b, RectF::new(90.0, 0.0, 80.0, 40.0));
    let id_scope_b = tree.node(scope_b).unwrap().id;

    compute_absolute_positions(&mut tree, root, Point::zero());
    compute_absolute_paint_rects(&mut tree, root, Point::zero());
    tree.compute_viewports(root);

    ScopeTestSetup {
        tree,
        root,
        global_a,
        global_b,
        scope_node,
        scope_a,
        scope_b,
        id_global_a,
        id_global_b,
        id_scope_a,
        id_scope_b,
        events,
    }
}

// ============================================================================
// Test 1: Scope Traps Tab Forward
// ============================================================================

#[test]
fn test_scope_traps_tab_forward() {
    let setup = setup_scope_test();
    let mut tree = setup.tree;
    let mut router = EventRouter::new();

    // Push the scope (simulating modal open)
    router.push_focus_scope(setup.scope_node);

    // Click on scope_a to focus it
    let click_scope_a = FusedInputEvent::PointerDown {
        time: Instant::now(),
        pos: Point::new(10.0, 110.0), // Inside scope_a (0,100) + (0,0) to (80,40)
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        click_count: 1,
    };
    router.route_input_event(&mut tree, click_scope_a, Some(setup.root));
    assert_eq!(router.focus_manager.focused(), Some(setup.id_scope_a));

    // Tab: scope_a → scope_b (within scope)
    router.route_input_event(&mut tree, tab_key_event(false), Some(setup.root));
    assert_eq!(
        router.focus_manager.focused(),
        Some(setup.id_scope_b),
        "Tab should move to scope_b"
    );

    // Tab: scope_b → scope_a (wrap within scope, not to global)
    router.route_input_event(&mut tree, tab_key_event(false), Some(setup.root));
    assert_eq!(
        router.focus_manager.focused(),
        Some(setup.id_scope_a),
        "Tab should wrap to scope_a, not escape to global"
    );
}

// ============================================================================
// Test 2: Scope Traps Tab Backward
// ============================================================================

#[test]
fn test_scope_traps_tab_backward() {
    let setup = setup_scope_test();
    let mut tree = setup.tree;
    let mut router = EventRouter::new();

    // Push the scope
    router.push_focus_scope(setup.scope_node);

    // Focus scope_a first
    let click_scope_a = FusedInputEvent::PointerDown {
        time: Instant::now(),
        pos: Point::new(10.0, 110.0),
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        click_count: 1,
    };
    router.route_input_event(&mut tree, click_scope_a, Some(setup.root));
    assert_eq!(router.focus_manager.focused(), Some(setup.id_scope_a));

    // Shift+Tab: scope_a → scope_b (wrap backward within scope)
    router.route_input_event(&mut tree, tab_key_event(true), Some(setup.root));
    assert_eq!(
        router.focus_manager.focused(),
        Some(setup.id_scope_b),
        "Shift+Tab should wrap to scope_b"
    );

    // Shift+Tab: scope_b → scope_a (backward within scope)
    router.route_input_event(&mut tree, tab_key_event(true), Some(setup.root));
    assert_eq!(
        router.focus_manager.focused(),
        Some(setup.id_scope_a),
        "Shift+Tab should move to scope_a"
    );
}

// ============================================================================
// Test 3: Scope Release Restores Global Tab Order
// ============================================================================

#[test]
fn test_scope_release_restores_global_tab_order() {
    let setup = setup_scope_test();
    let mut tree = setup.tree;
    let mut router = EventRouter::new();

    // First, verify global Tab works without scope
    let click_global_a = FusedInputEvent::PointerDown {
        time: Instant::now(),
        pos: Point::new(50.0, 25.0),
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        click_count: 1,
    };
    router.route_input_event(&mut tree, click_global_a, Some(setup.root));
    assert_eq!(router.focus_manager.focused(), Some(setup.id_global_a));

    // Tab should go to global_b, then scope_a, then scope_b, then wrap to global_a
    router.route_input_event(&mut tree, tab_key_event(false), Some(setup.root));
    assert_eq!(router.focus_manager.focused(), Some(setup.id_global_b));

    // Now push scope, do some Tab navigation, then pop
    router.push_focus_scope(setup.scope_node);

    // Tab within scope (focus should move to first focusable in scope)
    router.route_input_event(&mut tree, tab_key_event(false), Some(setup.root));
    assert_eq!(router.focus_manager.focused(), Some(setup.id_scope_a));

    // Pop scope (focus was inside scope, so it should be cleared)
    router.pop_focus_scope(&mut tree);
    assert_eq!(
        router.focus_manager.focused(),
        None,
        "Focus should be cleared when scope is popped"
    );

    // Tab should now work globally again (first focusable)
    router.route_input_event(&mut tree, tab_key_event(false), Some(setup.root));
    assert_eq!(
        router.focus_manager.focused(),
        Some(setup.id_global_a),
        "After scope pop, Tab should work globally"
    );
}

// ============================================================================
// Test 4: Nested Scopes Select Innermost
// ============================================================================

#[test]
fn test_nested_scopes_select_innermost() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut tree = WidgetTree::new();

    // Root container
    let root = tree.create_root(Box::new(ContainerWidget::new()), None, 0);
    tree.set_rect(root, RectF::new(0.0, 0.0, 400.0, 400.0));

    // Outer scope
    let outer_scope = tree.add_child(root, Box::new(ScopeWidget::new()), None, 0);
    tree.set_rect(outer_scope, RectF::new(0.0, 0.0, 300.0, 300.0));

    // Outer scope widget A
    let outer_a = tree.add_child(
        outer_scope,
        Box::new(FocusableWidget::new("outer_a", events.clone())),
        None,
        0,
    );
    tree.set_rect(outer_a, RectF::new(0.0, 0.0, 80.0, 40.0));
    let id_outer_a = tree.node(outer_a).unwrap().id;

    // Inner scope
    let inner_scope = tree.add_child(outer_scope, Box::new(ScopeWidget::new()), None, 0);
    tree.set_rect(inner_scope, RectF::new(0.0, 50.0, 200.0, 150.0));

    // Inner scope widget A
    let inner_a = tree.add_child(
        inner_scope,
        Box::new(FocusableWidget::new("inner_a", events.clone())),
        None,
        0,
    );
    tree.set_rect(inner_a, RectF::new(0.0, 0.0, 80.0, 40.0));
    let id_inner_a = tree.node(inner_a).unwrap().id;

    // Inner scope widget B
    let inner_b = tree.add_child(
        inner_scope,
        Box::new(FocusableWidget::new("inner_b", events.clone())),
        None,
        0,
    );
    tree.set_rect(inner_b, RectF::new(90.0, 0.0, 80.0, 40.0));
    let id_inner_b = tree.node(inner_b).unwrap().id;

    compute_absolute_positions(&mut tree, root, Point::zero());
    compute_absolute_paint_rects(&mut tree, root, Point::zero());
    tree.compute_viewports(root);

    let mut router = EventRouter::new();

    // Push both scopes (outer first, then inner)
    router.push_focus_scope(outer_scope);
    router.push_focus_scope(inner_scope);

    // Focus inner_a
    let click_inner_a = FusedInputEvent::PointerDown {
        time: Instant::now(),
        pos: Point::new(10.0, 60.0), // Inside inner_a
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        click_count: 1,
    };
    router.route_input_event(&mut tree, click_inner_a, Some(root));
    assert_eq!(router.focus_manager.focused(), Some(id_inner_a));

    // Tab should only cycle within inner scope (inner_a → inner_b → inner_a)
    router.route_input_event(&mut tree, tab_key_event(false), Some(root));
    assert_eq!(router.focus_manager.focused(), Some(id_inner_b));

    router.route_input_event(&mut tree, tab_key_event(false), Some(root));
    assert_eq!(
        router.focus_manager.focused(),
        Some(id_inner_a),
        "Tab should wrap within inner scope, not go to outer_a"
    );

    // Pop inner scope - Tab should now cycle in outer scope
    router.pop_focus_scope(&mut tree);

    // Focus should be cleared (was in inner scope)
    assert_eq!(router.focus_manager.focused(), None);

    // Tab should now focus outer_a (first in outer scope)
    router.route_input_event(&mut tree, tab_key_event(false), Some(root));
    assert_eq!(
        router.focus_manager.focused(),
        Some(id_outer_a),
        "After inner scope pop, Tab should work in outer scope"
    );
}

// ============================================================================
// Test 5: Focus Clears When Scope Popped
// ============================================================================

#[test]
fn test_focus_clears_when_scope_popped() {
    let setup = setup_scope_test();
    let mut tree = setup.tree;
    let mut router = EventRouter::new();

    // Push scope and focus a widget inside it
    router.push_focus_scope(setup.scope_node);

    let click_scope_a = FusedInputEvent::PointerDown {
        time: Instant::now(),
        pos: Point::new(10.0, 110.0),
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        click_count: 1,
    };
    router.route_input_event(&mut tree, click_scope_a, Some(setup.root));
    assert_eq!(router.focus_manager.focused(), Some(setup.id_scope_a));

    // Pop scope - focus was inside, should be cleared
    router.pop_focus_scope(&mut tree);
    assert_eq!(
        router.focus_manager.focused(),
        None,
        "Focus should be cleared when scope containing focused widget is popped"
    );
}

// ============================================================================
// Test 6: Click Moves Focus Into Scope
// ============================================================================

#[test]
fn test_click_moves_focus_into_scope() {
    let setup = setup_scope_test();
    let mut tree = setup.tree;
    let mut router = EventRouter::new();

    // Focus global_a first
    let click_global = FusedInputEvent::PointerDown {
        time: Instant::now(),
        pos: Point::new(50.0, 25.0),
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        click_count: 1,
    };
    router.route_input_event(&mut tree, click_global, Some(setup.root));
    assert_eq!(router.focus_manager.focused(), Some(setup.id_global_a));

    // Push scope (simulating modal open)
    router.push_focus_scope(setup.scope_node);

    // Click on scope_b
    let click_scope_b = FusedInputEvent::PointerDown {
        time: Instant::now(),
        pos: Point::new(140.0, 110.0), // Inside scope_b at (90,100)
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        click_count: 1,
    };
    router.route_input_event(&mut tree, click_scope_b, Some(setup.root));

    // Focus should have moved to scope_b
    assert_eq!(
        router.focus_manager.focused(),
        Some(setup.id_scope_b),
        "Click should move focus into scope widget"
    );

    setup.events.borrow_mut().clear();

    // Tab should cycle within scope
    router.route_input_event(&mut tree, tab_key_event(false), Some(setup.root));
    assert_eq!(router.focus_manager.focused(), Some(setup.id_scope_a));
}

// ============================================================================
// Test 7: Click Outside Scope Does Not Break Scope Navigation
// ============================================================================

#[test]
fn test_click_outside_scope_does_not_break_scope_navigation() {
    let setup = setup_scope_test();
    let mut tree = setup.tree;
    let mut router = EventRouter::new();

    // Push scope and focus scope_a
    router.push_focus_scope(setup.scope_node);

    let click_scope_a = FusedInputEvent::PointerDown {
        time: Instant::now(),
        pos: Point::new(10.0, 110.0),
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        click_count: 1,
    };
    router.route_input_event(&mut tree, click_scope_a, Some(setup.root));
    assert_eq!(router.focus_manager.focused(), Some(setup.id_scope_a));

    // Click on global_a (outside scope)
    // Note: In a real modal scenario, this would be blocked by modal shielding.
    // But for focus scope testing, we verify Tab still works within scope.
    let click_global = FusedInputEvent::PointerDown {
        time: Instant::now(),
        pos: Point::new(50.0, 25.0),
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        click_count: 1,
    };
    router.route_input_event(&mut tree, click_global, Some(setup.root));

    // Focus moved to global_a
    assert_eq!(router.focus_manager.focused(), Some(setup.id_global_a));

    // Tab should still cycle within scope (because scope is still active)
    // This tests that clicking outside doesn't break the scope stack
    router.route_input_event(&mut tree, tab_key_event(false), Some(setup.root));

    // Tab should find the first focusable in scope chain (scope_a)
    // because the scope is still pushed on the stack
    assert_eq!(
        router.focus_manager.focused(),
        Some(setup.id_scope_a),
        "Tab should navigate within active scope even after click outside"
    );
}
