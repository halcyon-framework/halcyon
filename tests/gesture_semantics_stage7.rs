// RFC-HAL-128 Stage 7: Pointer → Gesture Semantics Binding Tests
//
// These tests verify the pointer-type to gesture-kind binding invariants:
//   INV-S7-P1 - Pointer Type Is Explicit
//   INV-S7-P2 - Gesture Legality Matrix (Hard Law)
//   INV-S7-P3 - Primary Gesture Per Pointer Type
//   INV-S7-P4 - Deterministic Arbitration Order
//   INV-S7-P5 - Registration-Time Enforcement
//   INV-S7-P6 - Pointer Isolation Preserved
//   INV-S7-P7 - No Semantic Fallbacks
//
// Stage 7 scope: pointer-type-aware gesture registration and arbitration.

use halcyon::core::event::PointerId;
use halcyon::core::event::{
    GestureArbiter, GestureCandidate, GestureCandidateId, GestureKind, GestureRegistry,
    GestureSessionId, PointerType,
};
use halcyon::utils::id::TreeWidgetId;

// ============================================================================
// Test: INV-S7-P2 - Mouse cannot register Pinch
// ============================================================================

/// INV-S7-P2: Mouse pointer type does NOT allow Pinch gesture.
/// Pinch is Touch-only.
/// This test expects a panic due to debug_assert! on illegal gesture registration.
#[test]
#[should_panic(expected = "INV-S7-P2")]
fn mouse_cannot_register_pinch() {
    let mut registry = GestureRegistry::new();
    let widget_id = TreeWidgetId(1);

    // Begin Mouse session
    registry.begin_session(PointerId::MOUSE, PointerType::Mouse);

    // Try to register Pinch (should fail - Pinch is Touch-only)
    let registered =
        registry.register_candidate_request(PointerId::MOUSE, widget_id, GestureKind::Pinch, None);

    assert!(
        !registered,
        "INV-S7-P2: Mouse should NOT be able to register Pinch gesture"
    );

    // Verify no candidate was registered
    let candidates = registry.candidates(PointerId::MOUSE);
    assert!(
        candidates.is_empty(),
        "No candidates should exist after illegal registration attempt"
    );
}

// ============================================================================
// Test: INV-S7-P2 - Touch cannot register Resize
// ============================================================================

/// INV-S7-P2: Touch pointer type does NOT allow Resize gesture.
/// Resize is Mouse-only.
/// This test expects a panic due to debug_assert! on illegal gesture registration.
#[test]
#[should_panic(expected = "INV-S7-P2")]
fn touch_cannot_register_resize() {
    let mut registry = GestureRegistry::new();
    let widget_id = TreeWidgetId(1);
    let touch_pointer = PointerId(1);

    // Begin Touch session
    registry.begin_session(touch_pointer, PointerType::Touch);

    // Try to register Resize (should fail - Resize is Mouse-only)
    let registered =
        registry.register_candidate_request(touch_pointer, widget_id, GestureKind::Resize, None);

    assert!(
        !registered,
        "INV-S7-P2: Touch should NOT be able to register Resize gesture"
    );

    // Verify no candidate was registered
    let candidates = registry.candidates(touch_pointer);
    assert!(
        candidates.is_empty(),
        "No candidates should exist after illegal registration attempt"
    );
}

// ============================================================================
// Test: INV-S7-P2 - Pen cannot register Scroll
// ============================================================================

/// INV-S7-P2: Pen pointer type does NOT allow Scroll gesture.
/// Scroll is Mouse/Touch-only.
/// This test expects a panic due to debug_assert! on illegal gesture registration.
#[test]
#[should_panic(expected = "INV-S7-P2")]
fn pen_cannot_register_scroll() {
    let mut registry = GestureRegistry::new();
    let widget_id = TreeWidgetId(1);
    let pen_pointer = PointerId(2);

    // Begin Pen session
    registry.begin_session(pen_pointer, PointerType::Pen);

    // Try to register Scroll (should fail - Scroll is Mouse/Touch, not Pen)
    let registered =
        registry.register_candidate_request(pen_pointer, widget_id, GestureKind::Scroll, None);

    assert!(
        !registered,
        "INV-S7-P2: Pen should NOT be able to register Scroll gesture"
    );

    // Verify no candidate was registered
    let candidates = registry.candidates(pen_pointer);
    assert!(
        candidates.is_empty(),
        "No candidates should exist after illegal registration attempt"
    );
}

// ============================================================================
// Test: INV-S7-P3 - Primary gesture deterministically wins (Mouse: Drag)
// ============================================================================

/// INV-S7-P3/P4: For Mouse, Drag is primary and wins over Scroll when competing.
#[test]
fn mouse_primary_gesture_drag_wins() {
    let arbiter = GestureArbiter::new();
    let widget_a = TreeWidgetId(1);
    let widget_b = TreeWidgetId(2);

    // Create candidates: Scroll and Drag
    let scroll = GestureCandidate::new_with_id(
        GestureCandidateId {
            session: GestureSessionId(1),
            local: 0,
        },
        widget_a,
        GestureKind::Scroll,
    );

    let drag = GestureCandidate::new_with_id(
        GestureCandidateId {
            session: GestureSessionId(1),
            local: 1,
        },
        widget_b,
        GestureKind::Drag,
    );

    // Resolve with Mouse pointer type - Drag should win (it's Mouse's primary)
    let candidates = vec![&scroll, &drag];
    let winner = arbiter.resolve_priority(&candidates, PointerType::Mouse);

    assert!(winner.is_some());
    assert_eq!(
        winner.unwrap().kind,
        GestureKind::Drag,
        "INV-S7-P3: Mouse primary gesture (Drag) should win over Scroll"
    );
}

// ============================================================================
// Test: INV-S7-P3 - Primary gesture deterministically wins (Touch: Scroll)
// ============================================================================

/// INV-S7-P3/P4: For Touch, Scroll is primary and wins over Drag when competing.
#[test]
fn touch_primary_gesture_scroll_wins() {
    let arbiter = GestureArbiter::new();
    let widget_a = TreeWidgetId(1);
    let widget_b = TreeWidgetId(2);

    // Create candidates: Drag and Scroll (both legal for Touch)
    let drag = GestureCandidate::new_with_id(
        GestureCandidateId {
            session: GestureSessionId(1),
            local: 0,
        },
        widget_a,
        GestureKind::Drag,
    );

    let scroll = GestureCandidate::new_with_id(
        GestureCandidateId {
            session: GestureSessionId(1),
            local: 1,
        },
        widget_b,
        GestureKind::Scroll,
    );

    // Resolve with Touch pointer type - Scroll should win (it's Touch's primary)
    let candidates = vec![&drag, &scroll];
    let winner = arbiter.resolve_priority(&candidates, PointerType::Touch);

    assert!(winner.is_some());
    assert_eq!(
        winner.unwrap().kind,
        GestureKind::Scroll,
        "INV-S7-P3: Touch primary gesture (Scroll) should win over Drag"
    );
}

// ============================================================================
// Test: INV-S7-P4 - Same input produces identical commit across runs
// ============================================================================

/// INV-S7-P4: Deterministic arbitration - same input always yields same result.
#[test]
fn same_input_produces_identical_result() {
    let widget_a = TreeWidgetId(1);
    let widget_b = TreeWidgetId(2);
    let widget_c = TreeWidgetId(3);

    // Create candidates with fixed IDs
    let resize = GestureCandidate::new_with_id(
        GestureCandidateId {
            session: GestureSessionId(1),
            local: 0,
        },
        widget_a,
        GestureKind::Resize,
    );

    let drag = GestureCandidate::new_with_id(
        GestureCandidateId {
            session: GestureSessionId(1),
            local: 1,
        },
        widget_b,
        GestureKind::Drag,
    );

    let scroll = GestureCandidate::new_with_id(
        GestureCandidateId {
            session: GestureSessionId(1),
            local: 2,
        },
        widget_c,
        GestureKind::Scroll,
    );

    // Run arbitration 10 times with same input
    for _ in 0..10 {
        let arbiter = GestureArbiter::new();
        let candidates = vec![&scroll, &resize, &drag];
        let winner = arbiter.resolve_priority(&candidates, PointerType::Mouse);

        assert!(winner.is_some());
        // For Mouse: Drag is primary (wins), followed by secondary priority
        // But Drag is primary, so Drag wins over Resize and Scroll
        assert_eq!(
            winner.unwrap().kind,
            GestureKind::Drag,
            "INV-S7-P4: Same input must produce same result (Drag wins for Mouse)"
        );
    }
}

// ============================================================================
// Test: INV-S7-P7 - Illegal gesture produces no commit, clean teardown
// ============================================================================

/// INV-S7-P7: If no legal commit possible, session resolves to no commit.
/// No auto-downgrade, no guessing intent.
/// This test expects a panic due to debug_assert! on illegal gesture registration.
#[test]
#[should_panic(expected = "INV-S7-P2")]
fn illegal_gesture_produces_no_commit_clean_teardown() {
    let mut registry = GestureRegistry::new();
    let widget_id = TreeWidgetId(1);
    let touch_pointer = PointerId(1);

    // Begin Touch session
    registry.begin_session(touch_pointer, PointerType::Touch);

    // Try to register Resize (illegal for Touch)
    let registered =
        registry.register_candidate_request(touch_pointer, widget_id, GestureKind::Resize, None);
    assert!(!registered, "Resize should be rejected for Touch");

    // Session should still exist but have no candidates
    assert!(
        registry.has_session(touch_pointer),
        "Session should still exist"
    );
    assert!(
        registry.candidates(touch_pointer).is_empty(),
        "Should have no candidates after rejected registration"
    );

    // Clean teardown
    registry.clear_candidates(touch_pointer);
    assert!(
        !registry.has_session(touch_pointer),
        "Session should be cleared after teardown"
    );
}

// ============================================================================
// Test: INV-S7-P2 - Legal gestures ARE registered
// ============================================================================

/// INV-S7-P2: Legal gestures for the pointer type ARE registered successfully.
#[test]
fn legal_gestures_are_registered() {
    let mut registry = GestureRegistry::new();
    let widget_id = TreeWidgetId(1);

    // Mouse session - Drag, Scroll, Resize, Select are legal
    registry.begin_session(PointerId::MOUSE, PointerType::Mouse);

    assert!(registry.register_candidate_request(
        PointerId::MOUSE,
        widget_id,
        GestureKind::Drag,
        None
    ));
    assert!(registry.register_candidate_request(
        PointerId::MOUSE,
        widget_id,
        GestureKind::Scroll,
        None
    ));
    assert!(registry.register_candidate_request(
        PointerId::MOUSE,
        widget_id,
        GestureKind::Resize,
        None
    ));
    assert!(registry.register_candidate_request(
        PointerId::MOUSE,
        widget_id,
        GestureKind::Select,
        None
    ));

    let candidates = registry.candidates(PointerId::MOUSE);
    assert_eq!(
        candidates.len(),
        4,
        "All 4 legal Mouse gestures should be registered"
    );

    registry.clear_candidates(PointerId::MOUSE);

    // Touch session - Scroll, Drag, Pinch, Swipe are legal
    let touch_pointer = PointerId(1);
    registry.begin_session(touch_pointer, PointerType::Touch);

    assert!(registry.register_candidate_request(
        touch_pointer,
        widget_id,
        GestureKind::Scroll,
        None
    ));
    assert!(registry.register_candidate_request(touch_pointer, widget_id, GestureKind::Drag, None));
    assert!(registry.register_candidate_request(
        touch_pointer,
        widget_id,
        GestureKind::Pinch,
        None
    ));
    assert!(registry.register_candidate_request(
        touch_pointer,
        widget_id,
        GestureKind::Swipe,
        None
    ));

    let touch_candidates = registry.candidates(touch_pointer);
    assert_eq!(
        touch_candidates.len(),
        4,
        "All 4 legal Touch gestures should be registered"
    );

    registry.clear_candidates(touch_pointer);

    // Pen session - Draw, Drag, Select are legal
    let pen_pointer = PointerId(2);
    registry.begin_session(pen_pointer, PointerType::Pen);

    assert!(registry.register_candidate_request(pen_pointer, widget_id, GestureKind::Draw, None));
    assert!(registry.register_candidate_request(pen_pointer, widget_id, GestureKind::Drag, None));
    assert!(registry.register_candidate_request(pen_pointer, widget_id, GestureKind::Select, None));

    let pen_candidates = registry.candidates(pen_pointer);
    assert_eq!(
        pen_candidates.len(),
        3,
        "All 3 legal Pen gestures should be registered"
    );
}

// ============================================================================
// Test: INV-S7-P6 - Pointer isolation (Mouse vs Touch have different primaries)
// ============================================================================

/// INV-S7-P6: Gesture semantics are applied per pointer, never globally.
/// Different pointer types have different primary gestures.
#[test]
fn pointer_isolation_different_primaries() {
    // Verify each pointer type has its own primary
    assert_eq!(
        PointerType::Mouse.primary_gesture(),
        GestureKind::Drag,
        "Mouse primary should be Drag"
    );
    assert_eq!(
        PointerType::Touch.primary_gesture(),
        GestureKind::Scroll,
        "Touch primary should be Scroll"
    );
    assert_eq!(
        PointerType::Pen.primary_gesture(),
        GestureKind::Draw,
        "Pen primary should be Draw"
    );

    // Verify is_gesture_legal differs between pointer types
    assert!(PointerType::Mouse.is_gesture_legal(GestureKind::Resize));
    assert!(!PointerType::Touch.is_gesture_legal(GestureKind::Resize));
    assert!(!PointerType::Pen.is_gesture_legal(GestureKind::Resize));

    assert!(!PointerType::Mouse.is_gesture_legal(GestureKind::Pinch));
    assert!(PointerType::Touch.is_gesture_legal(GestureKind::Pinch));
    assert!(!PointerType::Pen.is_gesture_legal(GestureKind::Pinch));

    assert!(!PointerType::Mouse.is_gesture_legal(GestureKind::Draw));
    assert!(!PointerType::Touch.is_gesture_legal(GestureKind::Draw));
    assert!(PointerType::Pen.is_gesture_legal(GestureKind::Draw));
}

// ============================================================================
// Test: INV-S7-P3 - Pen primary gesture (Draw) wins
// ============================================================================

/// INV-S7-P3/P4: For Pen, Draw is primary and wins when competing.
#[test]
fn pen_primary_gesture_draw_wins() {
    let arbiter = GestureArbiter::new();
    let widget_a = TreeWidgetId(1);
    let widget_b = TreeWidgetId(2);

    // Create candidates: Drag and Draw (both legal for Pen)
    let drag = GestureCandidate::new_with_id(
        GestureCandidateId {
            session: GestureSessionId(1),
            local: 0,
        },
        widget_a,
        GestureKind::Drag,
    );

    let draw = GestureCandidate::new_with_id(
        GestureCandidateId {
            session: GestureSessionId(1),
            local: 1,
        },
        widget_b,
        GestureKind::Draw,
    );

    // Resolve with Pen pointer type - Draw should win (it's Pen's primary)
    let candidates = vec![&drag, &draw];
    let winner = arbiter.resolve_priority(&candidates, PointerType::Pen);

    assert!(winner.is_some());
    assert_eq!(
        winner.unwrap().kind,
        GestureKind::Draw,
        "INV-S7-P3: Pen primary gesture (Draw) should win over Drag"
    );
}
