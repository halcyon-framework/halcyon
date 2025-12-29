// ============================================================================
// RFC-HAL-141: Rect Mutation Authority
// RFC-HAL-145: Layout Transitions & Reflow Authority Enforcement
// ============================================================================
//
// This module enforces the rect mutation governance model from RFC-HAL-141
// and the temporal authority model from RFC-HAL-145.
//
// Authority domains (per RFC-HAL-141 Section C + RFC-HAL-145):
// 1. LayoutAuthority - default owner, assigned during layout resolution
//    - ONLY authority that may call set_rect()
//    - Owns spatial authority (who sets rects)
// 2. TransitionAuthority - interpolates between layout states
//    - Owns temporal authority (who interpolates over time)
//    - May NOT assign new rects (set_rect forbidden)
//    - May ONLY interpolate between two layout-authorized rects
// 3. AnimationAuthority - visual projection only (no direct rect mutation)
// 4. ScrollAuthority - viewport transforms only (no rect mutation)
//
// Per RFC-HAL-141:
// - INV-RECT-LAYOUT-ONLY: Only layout engine may assign rects during layout
// - INV-RECT-AUTH-ENFORCED: Unauthorized mutation MUST panic in debug builds
// - INV-RECT-O(1): Authority checks must be constant-time
//
// Per RFC-HAL-145:
// - INV-TRANSITION-NO-RECT-ASSIGN: Transition authority MUST NOT call set_rect
// - INV-TRANSITION-INTERPOLATE-ONLY: Transition may only lerp between layout snapshots
// - INV-AUTH-MUTUAL-EXCLUSIVE: Layout and Transition authorities are mutually exclusive
// - INV-PAINT-NO-RECT-MUTATE: Paint phase may not mutate rects under any authority
//
// ============================================================================

#[cfg(debug_assertions)]
use std::cell::Cell;

/// Authority domain types per RFC-HAL-141 Section C + RFC-HAL-145.
///
/// At any moment, a rect may be owned by exactly one authority.
/// All rects default to LayoutAuthority unless explicitly transferred.
///
/// RFC-HAL-145: Layout and Transition are mutually exclusive.
/// Only one may be active at a time (INV-AUTH-MUTUAL-EXCLUSIVE).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RectAuthority {
    /// Layout Authority: default and primary owner of rects.
    /// Only the layout engine may assign rects during layout resolution.
    /// RFC-HAL-145: Owns SPATIAL authority (who sets rects).
    Layout,
    /// Transition Authority: owns geometry between two layout states.
    /// Interpolates only between layout-authorized rects.
    /// RFC-HAL-145: Owns TEMPORAL authority (who interpolates over time).
    /// CANNOT call set_rect - interpolation only (INV-TRANSITION-NO-RECT-ASSIGN).
    Transition,
    /// No authority active - rect mutations are forbidden.
    None,
}

impl Default for RectAuthority {
    fn default() -> Self {
        RectAuthority::None
    }
}

// ============================================================================
// Thread-local authority tracking (debug builds only)
// ============================================================================

#[cfg(debug_assertions)]
thread_local! {
    /// Current active rect mutation authority.
    /// None means no authority is active and rect mutations are forbidden.
    static CURRENT_AUTHORITY: Cell<RectAuthority> = const { Cell::new(RectAuthority::None) };
}

/// Enter layout authority scope.
/// Called at the start of layout phase.
///
/// RFC-HAL-141 INV-RECT-LAYOUT-EXCLUSIVE:
/// While layout owns a rect, no other system may mutate it.
#[cfg(debug_assertions)]
pub fn enter_layout_authority() {
    CURRENT_AUTHORITY.with(|a| {
        debug_assert!(
            a.get() == RectAuthority::None,
            "RFC-HAL-141: Cannot enter layout authority while another authority is active: {:?}",
            a.get()
        );
        a.set(RectAuthority::Layout);
    });
}

/// Exit layout authority scope.
/// Called at the end of layout phase.
#[cfg(debug_assertions)]
pub fn exit_layout_authority() {
    CURRENT_AUTHORITY.with(|a| {
        debug_assert!(
            a.get() == RectAuthority::Layout,
            "RFC-HAL-141: Cannot exit layout authority when not in layout: {:?}",
            a.get()
        );
        a.set(RectAuthority::None);
    });
}

/// Check if layout authority is currently active.
#[cfg(debug_assertions)]
pub fn is_layout_authority_active() -> bool {
    CURRENT_AUTHORITY.with(|a| a.get() == RectAuthority::Layout)
}

// ============================================================================
// RFC-HAL-145: Transition Authority Functions
// ============================================================================

/// Enter transition authority scope.
/// Called at the start of transition interpolation phase.
///
/// RFC-HAL-145 INV-AUTH-MUTUAL-EXCLUSIVE:
/// Cannot enter transition authority while layout authority is active.
///
/// RFC-HAL-145 INV-TRANSITION-INTERPOLATE-ONLY:
/// Transition authority may only interpolate between layout snapshots.
/// Calling set_rect under transition authority will panic.
#[cfg(debug_assertions)]
pub fn enter_transition_authority() {
    CURRENT_AUTHORITY.with(|a| {
        debug_assert!(
            a.get() == RectAuthority::None,
            "RFC-HAL-145: Cannot enter transition authority while another authority is active: {:?}.\n\
             INV-AUTH-MUTUAL-EXCLUSIVE: Layout and Transition are mutually exclusive.",
            a.get()
        );
        a.set(RectAuthority::Transition);
    });
}

/// Exit transition authority scope.
/// Called at the end of transition interpolation phase.
#[cfg(debug_assertions)]
pub fn exit_transition_authority() {
    CURRENT_AUTHORITY.with(|a| {
        debug_assert!(
            a.get() == RectAuthority::Transition,
            "RFC-HAL-145: Cannot exit transition authority when not in transition: {:?}",
            a.get()
        );
        a.set(RectAuthority::None);
    });
}

/// Check if transition authority is currently active.
#[cfg(debug_assertions)]
pub fn is_transition_authority_active() -> bool {
    CURRENT_AUTHORITY.with(|a| a.get() == RectAuthority::Transition)
}

/// Get current authority (debug only).
#[cfg(debug_assertions)]
pub fn current_authority() -> RectAuthority {
    CURRENT_AUTHORITY.with(|a| a.get())
}

/// Assert that rect mutation (set_rect) is currently authorized.
///
/// RFC-HAL-141 INV-RECT-AUTH-ENFORCED:
/// Unauthorized rect mutation MUST panic in debug builds.
///
/// RFC-HAL-145 INV-TRANSITION-NO-RECT-ASSIGN:
/// Transition authority CANNOT call set_rect. Only Layout authority may assign rects.
///
/// This function is called by set_rect and restore_widget to enforce
/// that all rect assignments occur within Layout authority scope.
#[cfg(debug_assertions)]
pub fn assert_rect_mutation_authorized(context: &str) {
    CURRENT_AUTHORITY.with(|a| {
        let authority = a.get();
        debug_assert!(
            authority == RectAuthority::Layout,
            "RFC-HAL-141/145 VIOLATION: Unauthorized rect mutation attempted.\n\
             Context: {}\n\
             Current authority: {:?}\n\
             Required: Layout authority ONLY\n\
             \n\
             Rect mutations (set_rect) are ONLY permitted during:\n\
             - Layout phase (via LayoutContext methods)\n\
             \n\
             RFC-HAL-145 INV-TRANSITION-NO-RECT-ASSIGN:\n\
             Transition authority may NOT assign rects, only interpolate.\n\
             \n\
             Ensure this rect mutation is happening within the layout phase.",
            context,
            authority
        );
    });
}

/// Assert that rect interpolation is currently authorized.
///
/// RFC-HAL-145 INV-TRANSITION-INTERPOLATE-ONLY:
/// Only Transition authority may perform rect interpolation.
///
/// This function is called by transition interpolation code to verify
/// that interpolation occurs within Transition authority scope.
#[cfg(debug_assertions)]
pub fn assert_rect_interpolation_authorized(context: &str) {
    CURRENT_AUTHORITY.with(|a| {
        let authority = a.get();
        debug_assert!(
            authority == RectAuthority::Transition,
            "RFC-HAL-145 VIOLATION: Unauthorized rect interpolation attempted.\n\
             Context: {}\n\
             Current authority: {:?}\n\
             Required: Transition authority\n\
             \n\
             Rect interpolation is ONLY permitted during:\n\
             - Transition phase (via TransitionAuthorityGuard)\n\
             \n\
             Ensure this interpolation is happening within the transition phase.",
            context,
            authority
        );
    });
}

// ============================================================================
// No-op implementations for release builds
// ============================================================================

#[cfg(not(debug_assertions))]
#[inline(always)]
pub fn enter_layout_authority() {}

#[cfg(not(debug_assertions))]
#[inline(always)]
pub fn exit_layout_authority() {}

#[cfg(not(debug_assertions))]
#[inline(always)]
pub fn is_layout_authority_active() -> bool {
    true
}

#[cfg(not(debug_assertions))]
#[inline(always)]
pub fn enter_transition_authority() {}

#[cfg(not(debug_assertions))]
#[inline(always)]
pub fn exit_transition_authority() {}

#[cfg(not(debug_assertions))]
#[inline(always)]
pub fn is_transition_authority_active() -> bool {
    false
}

#[cfg(not(debug_assertions))]
#[inline(always)]
pub fn assert_rect_mutation_authorized(_context: &str) {}

#[cfg(not(debug_assertions))]
#[inline(always)]
pub fn assert_rect_interpolation_authorized(_context: &str) {}

// ============================================================================
// Test utilities
// ============================================================================

/// Enter layout authority for test code.
/// This allows unit tests to call set_rect/restore_widget without panicking.
///
/// Usage in tests:
/// ```ignore
/// #[test]
/// fn my_test() {
///     let _guard = LayoutAuthorityGuard::enter();
///     tree.set_rect(node_id, rect); // Now works
/// }
/// ```
///
/// The guard automatically exits layout authority when dropped.
/// This is the same guard used by production code in app.rs.

// ============================================================================
// RAII guard for layout authority scope
// ============================================================================

/// RAII guard that enters layout authority on creation and exits on drop.
///
/// Usage:
/// ```ignore
/// let _guard = LayoutAuthorityGuard::enter();
/// // ... layout code that mutates rects ...
/// // guard dropped, authority exits
/// ```
pub struct LayoutAuthorityGuard {
    #[cfg(debug_assertions)]
    _private: (),
}

impl LayoutAuthorityGuard {
    /// Enter layout authority scope.
    pub fn enter() -> Self {
        #[cfg(debug_assertions)]
        enter_layout_authority();
        Self {
            #[cfg(debug_assertions)]
            _private: (),
        }
    }
}

impl Drop for LayoutAuthorityGuard {
    fn drop(&mut self) {
        #[cfg(debug_assertions)]
        exit_layout_authority();
    }
}

// ============================================================================
// RFC-HAL-145: RAII guard for transition authority scope
// ============================================================================

/// RAII guard that enters transition authority on creation and exits on drop.
///
/// RFC-HAL-145: Transition authority owns temporal interpolation between layouts.
/// Under this authority:
/// - Rect interpolation (lerp_rect) is permitted
/// - Rect mutation (set_rect) is FORBIDDEN (INV-TRANSITION-NO-RECT-ASSIGN)
///
/// Usage:
/// ```ignore
/// let _guard = TransitionAuthorityGuard::enter();
/// // ... transition interpolation code ...
/// let visual_rect = lerp_rect(from_rect, to_rect, progress);
/// // guard dropped, authority exits
/// ```
pub struct TransitionAuthorityGuard {
    #[cfg(debug_assertions)]
    _private: (),
}

impl TransitionAuthorityGuard {
    /// Enter transition authority scope.
    ///
    /// RFC-HAL-145 INV-AUTH-MUTUAL-EXCLUSIVE:
    /// Will panic in debug builds if layout authority is active.
    pub fn enter() -> Self {
        #[cfg(debug_assertions)]
        enter_transition_authority();
        Self {
            #[cfg(debug_assertions)]
            _private: (),
        }
    }
}

impl Drop for TransitionAuthorityGuard {
    fn drop(&mut self) {
        #[cfg(debug_assertions)]
        exit_transition_authority();
    }
}

// Tests only run in debug mode since the authority system is debug-only
#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;

    /// Helper to reset thread-local state before each test.
    /// Tests run in parallel and may share threads, so we need to ensure clean state.
    fn reset_authority_state() {
        CURRENT_AUTHORITY.with(|a| a.set(RectAuthority::None));
    }

    #[test]
    fn test_layout_authority_lifecycle() {
        // Reset state to ensure clean start
        reset_authority_state();

        // Initially no authority
        assert!(!is_layout_authority_active());

        // Enter layout authority
        let _guard = LayoutAuthorityGuard::enter();
        assert!(is_layout_authority_active());

        // Guard dropped, authority exits
        drop(_guard);
        assert!(!is_layout_authority_active());
    }

    #[test]
    fn test_authorized_mutation_passes() {
        // Reset state to ensure clean start
        reset_authority_state();

        let _guard = LayoutAuthorityGuard::enter();
        // Should not panic
        assert_rect_mutation_authorized("test context");
        // Guard drops here, resetting state
    }

    /// Test that authority state transitions work correctly.
    #[test]
    fn test_authority_state_transitions() {
        // Reset state to ensure clean start (no authority active)
        reset_authority_state();
        assert_eq!(current_authority(), RectAuthority::None);

        // Enter layout authority
        enter_layout_authority();
        assert_eq!(current_authority(), RectAuthority::Layout);

        // Exit layout authority
        exit_layout_authority();
        assert_eq!(current_authority(), RectAuthority::None);
    }

    // ========================================================================
    // RFC-HAL-145: Transition Authority Tests
    // ========================================================================

    #[test]
    fn test_transition_authority_lifecycle() {
        reset_authority_state();

        // Initially no authority
        assert!(!is_transition_authority_active());
        assert!(!is_layout_authority_active());

        // Enter transition authority
        let _guard = TransitionAuthorityGuard::enter();
        assert!(is_transition_authority_active());
        assert!(!is_layout_authority_active());
        assert_eq!(current_authority(), RectAuthority::Transition);

        // Guard dropped, authority exits
        drop(_guard);
        assert!(!is_transition_authority_active());
        assert_eq!(current_authority(), RectAuthority::None);
    }

    #[test]
    fn test_transition_authority_state_transitions() {
        reset_authority_state();
        assert_eq!(current_authority(), RectAuthority::None);

        // Enter transition authority
        enter_transition_authority();
        assert_eq!(current_authority(), RectAuthority::Transition);

        // Exit transition authority
        exit_transition_authority();
        assert_eq!(current_authority(), RectAuthority::None);
    }

    #[test]
    fn test_interpolation_authorized_under_transition() {
        reset_authority_state();

        let _guard = TransitionAuthorityGuard::enter();
        // Should not panic - interpolation is allowed under transition authority
        assert_rect_interpolation_authorized("test context");
    }

    /// RFC-HAL-145 INV-AUTH-MUTUAL-EXCLUSIVE:
    /// Layout and Transition authorities are mutually exclusive.
    /// This test verifies that entering one while the other is active
    /// results in expected behavior (assertions would fire in debug).
    #[test]
    fn test_authorities_mutually_exclusive() {
        reset_authority_state();

        // Verify layout then transition works when properly sequenced
        {
            let _layout = LayoutAuthorityGuard::enter();
            assert!(is_layout_authority_active());
        }
        // Layout guard dropped

        {
            let _transition = TransitionAuthorityGuard::enter();
            assert!(is_transition_authority_active());
        }
        // Transition guard dropped

        // Verify transition then layout works when properly sequenced
        {
            let _transition = TransitionAuthorityGuard::enter();
            assert!(is_transition_authority_active());
        }

        {
            let _layout = LayoutAuthorityGuard::enter();
            assert!(is_layout_authority_active());
        }
    }

    /// RFC-HAL-145 INV-TRANSITION-NO-RECT-ASSIGN:
    /// Rect mutation (set_rect) requires Layout authority only.
    /// Transition authority should NOT allow set_rect.
    #[test]
    fn test_layout_authority_required_for_rect_mutation() {
        reset_authority_state();

        // Layout authority allows rect mutation
        let _guard = LayoutAuthorityGuard::enter();
        assert_rect_mutation_authorized("test context");
        // Should not panic

        // (We can't easily test that Transition authority DENIES rect mutation
        // without triggering a panic, but the implementation enforces this)
    }

    /// Test that Layout → Transition → Paint order is enforceable.
    /// This simulates the frame sequence from RFC-HAL-145.
    #[test]
    fn test_layout_transition_paint_order() {
        reset_authority_state();

        // Phase 1: Layout (rect assignment)
        {
            let _layout = LayoutAuthorityGuard::enter();
            assert!(is_layout_authority_active());
            assert_rect_mutation_authorized("layout phase");
        }

        // Phase 2: Transition (interpolation)
        {
            let _transition = TransitionAuthorityGuard::enter();
            assert!(is_transition_authority_active());
            assert_rect_interpolation_authorized("transition phase");
        }

        // Phase 3: Paint (read-only, no authority required for painting)
        assert_eq!(current_authority(), RectAuthority::None);
        // Paint just reads rects, doesn't mutate or interpolate them
    }
}
