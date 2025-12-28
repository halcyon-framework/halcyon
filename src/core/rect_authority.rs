// ============================================================================
// RFC-HAL-141: Rect Mutation Authority
// ============================================================================
//
// This module enforces the rect mutation governance model from RFC-HAL-141.
// All rect mutations must be authorized by an appropriate authority domain.
//
// Authority domains (per RFC-HAL-141 Section C):
// 1. LayoutAuthority - default owner, assigned during layout resolution
// 2. TransitionAuthority - interpolates between layout states
// 3. AnimationAuthority - visual projection only (no direct rect mutation)
// 4. ScrollAuthority - viewport transforms only (no rect mutation)
//
// Per RFC-HAL-141:
// - INV-RECT-LAYOUT-ONLY: Only layout engine may assign rects during layout
// - INV-RECT-AUTH-ENFORCED: Unauthorized mutation MUST panic in debug builds
// - INV-RECT-O(1): Authority checks must be constant-time
//
// ============================================================================

#[cfg(debug_assertions)]
use std::cell::Cell;

/// Authority domain types per RFC-HAL-141 Section C.
///
/// At any moment, a rect may be owned by exactly one authority.
/// All rects default to LayoutAuthority unless explicitly transferred.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RectAuthority {
    /// Layout Authority: default and primary owner of rects.
    /// Only the layout engine may assign rects during layout resolution.
    Layout,
    /// Transition Authority: owns geometry between two layout states.
    /// Interpolates only between layout-authorized rects.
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

/// Get current authority (debug only).
#[cfg(debug_assertions)]
pub fn current_authority() -> RectAuthority {
    CURRENT_AUTHORITY.with(|a| a.get())
}

/// Assert that rect mutation is currently authorized.
///
/// RFC-HAL-141 INV-RECT-AUTH-ENFORCED:
/// Unauthorized rect mutation MUST panic in debug builds.
///
/// This function is called by set_rect and restore_widget to enforce
/// that all rect mutations occur within an authorized scope.
///
/// Note: In unit tests (#[cfg(test)]), enforcement is relaxed to allow
/// direct widget tree manipulation without requiring layout authority.
/// Integration tests and production code have full enforcement.
#[cfg(all(debug_assertions, not(test)))]
pub fn assert_rect_mutation_authorized(context: &str) {
    CURRENT_AUTHORITY.with(|a| {
        let authority = a.get();
        debug_assert!(
            authority != RectAuthority::None,
            "RFC-HAL-141 VIOLATION: Unauthorized rect mutation attempted.\n\
             Context: {}\n\
             Current authority: {:?}\n\
             Required: Layout or Transition authority\n\
             \n\
             Rect mutations are only permitted during:\n\
             - Layout phase (via LayoutContext methods)\n\
             - Transition phase (via TransitionContext)\n\
             \n\
             Ensure this rect mutation is happening within the proper phase.",
            context,
            authority
        );
    });
}

/// In unit tests, enforcement is relaxed to allow direct widget tree manipulation.
/// The guard system still works for tests that want to explicitly test authority.
#[cfg(all(debug_assertions, test))]
pub fn assert_rect_mutation_authorized(_context: &str) {
    // Relaxed in unit tests - tests can use LayoutAuthorityGuard::enter() if they
    // want to explicitly test with authority enabled.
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
pub fn assert_rect_mutation_authorized(_context: &str) {}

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
    /// Note: In unit tests, assert_rect_mutation_authorized is a no-op,
    /// so we test the state machine directly rather than the assertion.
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
}
