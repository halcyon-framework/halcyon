// SPEC-HAL-128 Stage 4: Gesture Cancellation & Teardown Tests
//
// These tests verify the cancellation and teardown invariants:
//   INV-PC4 - Escape Cancels Everything
//   INV-PC5 - Lossless Cancellation
//   INV-PC7 - Overlay Supremacy
//   INV-GA-CANCEL - Cancellation Beats Priority
//
// Stage 4 scope: cancellation, teardown, overlay supremacy.

use halcyon::core::event::{
    CancellationReason, Event, EventPhase, FusedInputEvent, GestureKind, GestureRegistry,
    InteractionDomainState, KeyCode, Modifiers, PointerButton, PointerButtonsState, PointerDevice,
    PointerEventKind, PointerId, PointerType, WindowId,
};
use halcyon::core::event_router::EventRouter;
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{Point, RectF, Size};
use halcyon::core::rect_authority::LayoutAuthorityGuard;
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::{NodeId, WidgetTree};
use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;
use halcyon::utils::id::{TreeWidgetId, WidgetInternalId};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

// ============================================================================
// Test Widget: Tracks events and can register/commit gestures
// ============================================================================

#[derive(Clone, Default)]
struct CancellationTestState {
    events: Vec<(&'static str, f32, f32)>,
    commit_requested: bool,
}

struct CancellationTestWidget {
    internal_id: WidgetInternalId,
    state: Rc<RefCell<CancellationTestState>>,
    register_kind: Option<GestureKind>,
    request_commit_on_move: bool,
    commit_threshold: f32,
    start_pos: RefCell<Option<(f32, f32)>>,
}

impl CancellationTestWidget {
    fn new(
        state: Rc<RefCell<CancellationTestState>>,
        register_kind: Option<GestureKind>,
        request_commit_on_move: bool,
        commit_threshold: f32,
    ) -> Self {
        Self {
            internal_id: WidgetInternalId::new(),
            state,
            register_kind,
            request_commit_on_move,
            commit_threshold,
            start_pos: RefCell::new(None),
        }
    }
}

impl WidgetDowncast for CancellationTestWidget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for CancellationTestWidget {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(100.0, 100.0))
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn id(&self) -> WidgetInternalId {
        self.internal_id
    }

    /// SPEC-HAL-128 Stage 8: Static gesture surface declaration.
    /// Returns the gesture kind this widget supports (based on register_kind).
    fn gesture_surface(&self) -> &'static [GestureKind] {
        match self.register_kind {
            Some(GestureKind::Drag) => &[GestureKind::Drag],
            Some(GestureKind::Scroll) => &[GestureKind::Scroll],
            Some(GestureKind::Resize) => &[GestureKind::Resize],
            Some(GestureKind::Select) => &[GestureKind::Select],
            Some(GestureKind::Pinch) => &[GestureKind::Pinch],
            Some(GestureKind::Swipe) => &[GestureKind::Swipe],
            Some(GestureKind::Draw) => &[GestureKind::Draw],
            Some(GestureKind::Custom) => &[GestureKind::Custom],
            None => &[],
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        if let Event::Pointer(pe) = event {
            let kind_str = match pe.kind {
                PointerEventKind::Down => "down",
                PointerEventKind::Up => "up",
                PointerEventKind::Move => "move",
                PointerEventKind::Scroll { .. } => "scroll",
                PointerEventKind::DoubleClick => "double",
                PointerEventKind::TripleClick => "triple",
                PointerEventKind::DragStart => "dragstart",
            };
            self.state
                .borrow_mut()
                .events
                .push((kind_str, pe.local_pos.0, pe.local_pos.1));

            // On PointerDown: capture pointer (candidates registered by system via gesture_surface)
            if matches!(pe.kind, PointerEventKind::Down) {
                cx.capture_pointer(PointerButton::Primary);
                *self.start_pos.borrow_mut() = Some(pe.local_pos);
            }

            // On PointerMove: check threshold and request commit if exceeded
            if matches!(pe.kind, PointerEventKind::Move) && self.request_commit_on_move {
                if let Some((start_x, start_y)) = *self.start_pos.borrow() {
                    let dx = pe.local_pos.0 - start_x;
                    let dy = pe.local_pos.1 - start_y;
                    let distance = (dx * dx + dy * dy).sqrt();

                    if distance >= self.commit_threshold {
                        cx.request_gesture_commit();
                        self.state.borrow_mut().commit_requested = true;
                    }
                }
            }

            true
        } else {
            false
        }
    }
}

// ============================================================================
// Test Helpers
// ============================================================================

fn setup_widget_for_cancellation(
    state: Rc<RefCell<CancellationTestState>>,
    register_kind: Option<GestureKind>,
    request_commit_on_move: bool,
    commit_threshold: f32,
) -> (
    WidgetTree,
    NodeId,
    TreeWidgetId,
    InteractionDomainState,
    FontManagerTextEngine,
) {
    let mut tree = WidgetTree::new();

    let root = tree.create_root(
        Box::new(CancellationTestWidget::new(
            state,
            register_kind,
            request_commit_on_move,
            commit_threshold,
        )),
        None,
        0,
    );
    tree.set_rect(root, RectF::new(0.0, 0.0, 100.0, 100.0));

    halcyon::core::app::compute_absolute_positions(&mut tree, root, Point::zero());
    halcyon::core::app::compute_absolute_paint_rects(&mut tree, root, Point::zero());
    tree.compute_viewports(root);

    let id = tree.node(root).unwrap().id;
    let domain_state = InteractionDomainState::new();
    let text_engine = FontManagerTextEngine::new();

    (tree, root, id, domain_state, text_engine)
}

fn send_pointer_down(
    router: &mut EventRouter,
    tree: &mut WidgetTree,
    root: NodeId,
    text_engine: &mut FontManagerTextEngine,
    domain_state: &mut InteractionDomainState,
    x: f32,
    y: f32,
) {
    router.route_input_event(
        tree,
        FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: Point::new(x, y),
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 1,
        },
        Some(root),
        text_engine,
        None,
        domain_state,
        &mut halcyon::runtime::binding_registry::BindingRegistry::new(),
    );
}

fn send_pointer_move(
    router: &mut EventRouter,
    tree: &mut WidgetTree,
    root: NodeId,
    text_engine: &mut FontManagerTextEngine,
    domain_state: &mut InteractionDomainState,
    x: f32,
    y: f32,
) {
    router.route_input_event(
        tree,
        FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: Point::new(x, y),
            delta: (0.0, 0.0),
            device: PointerDevice::Mouse,
            buttons: PointerButtonsState {
                primary: true,
                secondary: false,
                auxiliary: false,
            },
        },
        Some(root),
        text_engine,
        None,
        domain_state,
        &mut halcyon::runtime::binding_registry::BindingRegistry::new(),
    );
}

fn send_escape(
    router: &mut EventRouter,
    tree: &mut WidgetTree,
    root: NodeId,
    text_engine: &mut FontManagerTextEngine,
    domain_state: &mut InteractionDomainState,
) {
    router.route_input_event(
        tree,
        FusedInputEvent::KeyDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            key_code: KeyCode::Escape,
            modifiers: Modifiers::default(),
            repeat: false,
        },
        Some(root),
        text_engine,
        None,
        domain_state,
        &mut halcyon::runtime::binding_registry::BindingRegistry::new(),
    );
}

// ============================================================================
// Test: escape_cancels_active_gesture (INV-PC4)
// ============================================================================

/// INV-PC4: Pressing Escape while a gesture session is active or pointer captured
/// MUST cancel all session state.
#[test]
fn escape_cancels_active_gesture() {
    let _guard = LayoutAuthorityGuard::enter();
    let state = Rc::new(RefCell::new(CancellationTestState::default()));
    let (mut tree, root, _widget_id, mut domain_state, mut text_engine) =
        setup_widget_for_cancellation(state.clone(), Some(GestureKind::Drag), true, 5.0);

    let mut router = EventRouter::new();

    // PointerDown at (50, 50) - begins session, registers candidate, captures pointer
    send_pointer_down(
        &mut router,
        &mut tree,
        root,
        &mut text_engine,
        &mut domain_state,
        50.0,
        50.0,
    );

    // Verify session and capture are active
    assert!(
        domain_state.gesture_registry.has_session(PointerId::MOUSE),
        "Session should be active after PointerDown"
    );
    assert!(
        domain_state
            .pointer_capture_manager
            .is_captured(PointerId::MOUSE),
        "Capture should be active after PointerDown"
    );

    // Move to trigger commit (beyond threshold)
    send_pointer_move(
        &mut router,
        &mut tree,
        root,
        &mut text_engine,
        &mut domain_state,
        60.0,
        60.0,
    );

    // Verify committed
    assert!(
        domain_state.gesture_registry.is_committed(PointerId::MOUSE),
        "Gesture should be committed after move"
    );

    // NOW press Escape - this should cancel everything
    send_escape(
        &mut router,
        &mut tree,
        root,
        &mut text_engine,
        &mut domain_state,
    );

    // INV-PC4 post-conditions: everything cancelled
    assert!(
        !domain_state.gesture_registry.is_committed(PointerId::MOUSE),
        "is_committed must be false after Escape"
    );
    assert!(
        !domain_state
            .pointer_capture_manager
            .is_captured(PointerId::MOUSE),
        "is_captured must be false after Escape"
    );
    assert!(
        !domain_state.gesture_registry.has_session(PointerId::MOUSE),
        "has_session must be false after Escape"
    );
}

// ============================================================================
// Test: escape_prevents_commit_same_frame (INV-GA-CANCEL)
// ============================================================================

/// INV-GA-CANCEL: If a commit request and cancellation occur in the same frame,
/// cancellation wins. No commit after cancel.
#[test]
fn escape_prevents_commit_same_frame() {
    let _guard = LayoutAuthorityGuard::enter();
    let state = Rc::new(RefCell::new(CancellationTestState::default()));
    let (mut tree, root, _widget_id, mut domain_state, mut text_engine) =
        setup_widget_for_cancellation(state.clone(), Some(GestureKind::Drag), true, 5.0);

    let mut router = EventRouter::new();

    // PointerDown
    send_pointer_down(
        &mut router,
        &mut tree,
        root,
        &mut text_engine,
        &mut domain_state,
        50.0,
        50.0,
    );

    // Verify session active
    assert!(domain_state.gesture_registry.has_session(PointerId::MOUSE));

    // Queue a commit request by moving past threshold
    // Widget will call request_gesture_commit which pushes to pending_commits
    // But before resolution, we cancel
    {
        // Simulate the widget pushing a commit request
        let candidates = domain_state.gesture_registry.candidates(PointerId::MOUSE);
        assert!(!candidates.is_empty(), "Should have candidates");
        let candidate_id = candidates[0].candidate_id;
        domain_state
            .gesture_registry
            .push_commit_request(PointerId::MOUSE, candidate_id);
    }

    // NOW cancel - this should drain pending commits and prevent any commit
    router.cancel_pointer_session(
        PointerId::MOUSE,
        CancellationReason::Escape,
        &mut domain_state,
    );

    // Verify no commit occurred
    assert!(
        !domain_state.gesture_registry.is_committed(PointerId::MOUSE),
        "No commit should occur after cancellation"
    );
    assert!(
        !domain_state.gesture_registry.has_session(PointerId::MOUSE),
        "Session should be cleared"
    );
}

// ============================================================================
// Test: overlay_cancels_existing_capture (INV-PC7)
// ============================================================================

/// INV-PC7: When an overlay becomes active, all existing gesture sessions and
/// pointer captures MUST be cancelled.
#[test]
fn overlay_cancels_existing_capture() {
    let _guard = LayoutAuthorityGuard::enter();
    let state = Rc::new(RefCell::new(CancellationTestState::default()));
    let (mut tree, root, _widget_id, mut domain_state, mut text_engine) =
        setup_widget_for_cancellation(state.clone(), Some(GestureKind::Drag), true, 5.0);

    let mut router = EventRouter::new();

    // PointerDown - establishes session and capture
    send_pointer_down(
        &mut router,
        &mut tree,
        root,
        &mut text_engine,
        &mut domain_state,
        50.0,
        50.0,
    );

    // Move to commit
    send_pointer_move(
        &mut router,
        &mut tree,
        root,
        &mut text_engine,
        &mut domain_state,
        60.0,
        60.0,
    );

    // Verify active state
    assert!(domain_state.gesture_registry.has_session(PointerId::MOUSE));
    assert!(
        domain_state
            .pointer_capture_manager
            .is_captured(PointerId::MOUSE)
    );
    assert!(domain_state.gesture_registry.is_committed(PointerId::MOUSE));

    // Simulate overlay takeover using cancel_all_pointer_sessions
    router.cancel_all_pointer_sessions(CancellationReason::OverlayTakeover, &mut domain_state);

    // INV-PC7: All session state must be cleared
    assert!(
        !domain_state.gesture_registry.has_session(PointerId::MOUSE),
        "Session must be cleared after overlay takeover"
    );
    assert!(
        !domain_state
            .pointer_capture_manager
            .is_captured(PointerId::MOUSE),
        "Capture must be released after overlay takeover"
    );
    assert!(
        !domain_state.gesture_registry.is_committed(PointerId::MOUSE),
        "Committed state must be cleared after overlay takeover"
    );
}

// ============================================================================
// Test: cancel_clears_pending_commits (INV-PC5)
// ============================================================================

/// INV-PC5: On cancellation, no partial state persists.
/// Specifically: pending commits are drained.
#[test]
fn cancel_clears_pending_commits() {
    let mut registry = GestureRegistry::new();

    // Begin session
    registry.begin_session(PointerId::MOUSE, PointerType::Mouse);

    // Register a candidate
    let widget_id = TreeWidgetId(1);
    registry.register_candidate_request(PointerId::MOUSE, widget_id, GestureKind::Drag, None);

    let candidates = registry.candidates(PointerId::MOUSE);
    let candidate_id = candidates[0].candidate_id;

    // Push a commit request
    registry.push_commit_request(PointerId::MOUSE, candidate_id);

    // Verify pending exists
    let pending = registry.take_commit_requests(PointerId::MOUSE);
    assert_eq!(pending.len(), 1, "Should have 1 pending commit");

    // Re-push for the clear test
    registry.push_commit_request(PointerId::MOUSE, candidate_id);

    // Now clear session (simulating cancellation)
    // First drain pending, then clear candidates
    let drained = registry.take_commit_requests(PointerId::MOUSE);
    assert_eq!(drained.len(), 1, "Should drain pending commit");

    registry.clear_candidates(PointerId::MOUSE);

    // Verify no session, no pending
    assert!(
        !registry.has_session(PointerId::MOUSE),
        "Session should be cleared"
    );

    // Any attempt to get pending commits should return empty
    let after_clear = registry.take_commit_requests(PointerId::MOUSE);
    assert!(
        after_clear.is_empty(),
        "No pending commits should exist after clear"
    );
}

// ============================================================================
// Test: no_events_after_cancellation (INV-PC5)
// ============================================================================

/// INV-PC5: After cancellation, no further pointer events are delivered to
/// the cancelled widget (because capture is released).
#[test]
fn no_events_after_cancellation() {
    let _guard = LayoutAuthorityGuard::enter();
    let state = Rc::new(RefCell::new(CancellationTestState::default()));
    let (mut tree, root, _widget_id, mut domain_state, mut text_engine) =
        setup_widget_for_cancellation(state.clone(), Some(GestureKind::Drag), true, 5.0);

    let mut router = EventRouter::new();

    // PointerDown at (50, 50) - captures pointer
    send_pointer_down(
        &mut router,
        &mut tree,
        root,
        &mut text_engine,
        &mut domain_state,
        50.0,
        50.0,
    );

    // Clear state to track only post-cancel events
    state.borrow_mut().events.clear();

    // Move event while captured - widget should receive it
    send_pointer_move(
        &mut router,
        &mut tree,
        root,
        &mut text_engine,
        &mut domain_state,
        55.0,
        55.0,
    );
    assert_eq!(
        state.borrow().events.len(),
        1,
        "Should receive move while captured"
    );

    state.borrow_mut().events.clear();

    // Cancel via Escape
    send_escape(
        &mut router,
        &mut tree,
        root,
        &mut text_engine,
        &mut domain_state,
    );

    // Verify capture released
    assert!(
        !domain_state
            .pointer_capture_manager
            .is_captured(PointerId::MOUSE)
    );

    state.borrow_mut().events.clear();

    // Move event OUTSIDE the widget bounds (e.g., at 200, 200)
    // With capture released, this should NOT be delivered to our widget
    send_pointer_move(
        &mut router,
        &mut tree,
        root,
        &mut text_engine,
        &mut domain_state,
        200.0,
        200.0,
    );

    // No events should be delivered since capture is released and pointer is outside widget
    assert!(
        state.borrow().events.is_empty(),
        "No events should be delivered to widget after cancellation when pointer is outside"
    );
}
