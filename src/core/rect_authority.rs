// Geometry and phase authority under SPEC-HAL-141, SPEC-HAL-145 and SPEC-HAL-146.
//
// Layout is the sole writer of canonical rectangles (INV-RECT-LAYOUT-ONLY).
// Transition interpolates layout-authored endpoints for visual projection
// (INV-TRANSITION-INTERPOLATE-ONLY, INV-TRANSITION-NO-RECT-ASSIGN). Both use
// one current-thread slot, initially None (INV-AUTH-MUTUAL-EXCLUSIVE).
// Geometry assertions check that slot in every build (INV-RECT-AUTH-ENFORCED)
// using a constant-time read (INV-RECT-O(1)).
//
// Callers run Update before Layout and Paint after Layout and any transition
// interpolation. Paint consumes prepared geometry (INV-PAINT-NO-RECT-MUTATE).
// Animation supplies visual projections and Scroll supplies viewport transforms.
// Update and Paint mutation assertions run with debug assertions. Actual Paint
// traversal depth is tracked in every build for HAL-359 phase exclusion.
//
// WidgetNode is the sole owner of rect, absolute_xy, absolute_paint_rect and
// viewport (INV-WIDGET-NO-SHADOW-RECT, INV-WIDGET-NO-GEOMETRY-DUPLICATION).
// Widgets must query those values through their context.
// A widget's layout_bounds (Size) is for hit testing, with writes confined to
// Layout (INV-WIDGET-LAYOUT-BOUNDS-WRITE-PHASE).
// Widget Cell<f32> and Cell<bool> visual state written during Paint uses a
// visual_, anim_ or blink_ prefix and an AllowPaintMutationGuard scope
// (INV-WIDGET-VISUAL-PREFIX). New geometry fields require SPEC approval in review.

use std::cell::Cell;

/// The current thread's geometry authority under SPEC-HAL-141 and SPEC-HAL-145.
///
/// The thread starts at `None`, which is also the default enum value. Layout
/// and Transition share one slot and are mutually exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RectAuthority {
    /// Layout may assign canonical widget rectangles during layout.
    Layout,

    /// Transition may interpolate between layout-authored rectangles for visual output.
    Transition,

    /// The current thread has no active geometry authority.
    None,
}

impl Default for RectAuthority {
    fn default() -> Self {
        RectAuthority::None
    }
}

// Geometry authority is tracked in every build.

thread_local! {
    /// Current active rect mutation authority.
    /// None means no authority is active and rect mutations are forbidden.
    ///
    /// SPEC-HAL-141/145: This state exists in ALL builds for release-grade enforcement.
    static CURRENT_AUTHORITY: Cell<RectAuthority> = const { Cell::new(RectAuthority::None) };
}

/// Enter Layout authority on the current thread.
///
/// Pair with [`exit_layout_authority`] when the layout scope ends. Layout
/// owns canonical rectangle assignment under SPEC-HAL-141.
///
/// # Panics
///
/// Panics in every build if Layout or Transition is already active.
#[inline]
pub fn enter_layout_authority() {
    CURRENT_AUTHORITY.with(|a| {
        let current = a.get();
        // SPEC-HAL-141 INV-RECT-LAYOUT-EXCLUSIVE refuses entry while another authority holds the slot.
        assert!(current == RectAuthority::None, "SPEC-HAL-141 VIOLATION: Cannot enter layout authority while another authority is active: {:?}", current);
        a.set(RectAuthority::Layout);
    });
}

/// Exit Layout authority on the current thread and set its geometry slot to `None`.
///
/// Pair with a successful [`enter_layout_authority`] call.
///
/// # Panics
///
/// Panics in every build unless the current geometry authority is Layout.
#[inline]
pub fn exit_layout_authority() {
    CURRENT_AUTHORITY.with(|a| {
        let current = a.get();
        assert!(current == RectAuthority::Layout, "SPEC-HAL-141 VIOLATION: Cannot exit layout authority when not in layout: {:?}", current);
        a.set(RectAuthority::None);
    });
}

/// Return whether Layout is the current thread's geometry authority in any build.
#[inline]
pub fn is_layout_authority_active() -> bool {
    CURRENT_AUTHORITY.with(|a| a.get() == RectAuthority::Layout)
}

/// Enter Transition authority on the current thread.
///
/// Use this scope to interpolate layout-authored endpoints under SPEC-HAL-145.
/// Pair with [`exit_transition_authority`] when interpolation ends.
///
/// # Panics
///
/// Panics in every build if Layout or Transition is already active.
#[inline]
pub fn enter_transition_authority() {
    CURRENT_AUTHORITY.with(|a| {
        let current = a.get();
        assert!(
            current == RectAuthority::None,
            "SPEC-HAL-145 VIOLATION: Cannot enter transition authority while another authority is active: {:?}.\n\
             INV-AUTH-MUTUAL-EXCLUSIVE: Layout and Transition are mutually exclusive.",
            current
        );
        a.set(RectAuthority::Transition);
    });
}

/// Exit Transition authority on the current thread and set its geometry slot to `None`.
///
/// Pair with a successful [`enter_transition_authority`] call.
///
/// # Panics
///
/// Panics in every build unless the current geometry authority is Transition.
#[inline]
pub fn exit_transition_authority() {
    CURRENT_AUTHORITY.with(|a| {
        let current = a.get();
        assert!(current == RectAuthority::Transition, "SPEC-HAL-145 VIOLATION: Cannot exit transition authority when not in transition: {:?}", current);
        a.set(RectAuthority::None);
    });
}

/// Return whether Transition is the current thread's geometry authority in any build.
#[inline]
pub fn is_transition_authority_active() -> bool {
    CURRENT_AUTHORITY.with(|a| a.get() == RectAuthority::Transition)
}

/// Read the current thread's geometry authority in any build.
#[inline]
pub fn current_authority() -> RectAuthority {
    CURRENT_AUTHORITY.with(|a| a.get())
}

/// Require Layout authority for canonical rectangle assignment under SPEC-HAL-141.
///
/// Checks the current thread's geometry authority. `context` labels the
/// caller in the panic diagnostic.
///
/// # Panics
///
/// Panics in every build unless the current authority is Layout.
#[inline]
pub fn assert_rect_mutation_authorized(context: &str) {
    CURRENT_AUTHORITY.with(|a| {
        let authority = a.get();
        assert!(
            authority == RectAuthority::Layout,
            "SPEC-HAL-141/145 VIOLATION: Unauthorized rect mutation attempted.\n\
             Context: {}\n\
             Current authority: {:?}\n\
             Required: Layout authority ONLY\n\
             \n\
             Rect mutations (set_rect) are ONLY permitted during:\n\
             - Layout phase (via LayoutContext methods)\n\
             \n\
             SPEC-HAL-145 INV-TRANSITION-NO-RECT-ASSIGN:\n\
             Transition authority may NOT assign rects, only interpolate.\n\
             \n\
             Ensure this rect mutation is happening within the layout phase.",
            context,
            authority
        );
    });
}

/// Require Transition authority for rectangle interpolation under SPEC-HAL-145.
///
/// Checks the current thread's geometry authority. The caller supplies
/// layout-authored endpoints and uses `context` to label the diagnostic.
///
/// # Panics
///
/// Panics in every build unless the current authority is Transition.
#[inline]
pub fn assert_rect_interpolation_authorized(context: &str) {
    CURRENT_AUTHORITY.with(|a| {
        let authority = a.get();
        assert!(
            authority == RectAuthority::Transition,
            "SPEC-HAL-145 VIOLATION: Unauthorized rect interpolation attempted.\n\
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

/// A thread-bound Layout authority scope.
///
/// Entry sets Layout authority for canonical rectangle assignment. Drop
/// sets the current thread's geometry authority to `None`.
///
/// # Example
///
/// This isolated engine check uses [`current_authority`] to observe entry and
/// drop. [`assert_rect_mutation_authorized`] checks for Layout authority.
///
/// ```
/// use halcyon::core::rect_authority::{
///     LayoutAuthorityGuard, RectAuthority, assert_rect_mutation_authorized, current_authority,
/// };
///
/// assert_eq!(current_authority(), RectAuthority::None);
/// {
///     let _layout = LayoutAuthorityGuard::enter();
///     assert_eq!(current_authority(), RectAuthority::Layout);
///     assert_rect_mutation_authorized("layout scope");
/// }
/// assert_eq!(current_authority(), RectAuthority::None);
/// ```
///
/// # Panics
///
/// In every build, entry panics if Layout or Transition is already active.
/// Drop panics if the current geometry authority is anything other than Layout.
pub struct LayoutAuthorityGuard {
    /// Marker to prevent Send/Sync (authority is thread-local)
    _not_send_sync: std::marker::PhantomData<*const ()>,
}

impl LayoutAuthorityGuard {
    /// Enter Layout authority and pair it with the guard's exit on drop.
    ///
    /// # Panics
    ///
    /// Panics in every build if Layout or Transition is already active.
    #[inline]
    pub fn enter() -> Self {
        enter_layout_authority();
        Self {
            _not_send_sync: std::marker::PhantomData,
        }
    }
}

impl Drop for LayoutAuthorityGuard {
    #[inline]
    fn drop(&mut self) {
        exit_layout_authority();
    }
}

/// A thread-bound Transition scope for visual interpolation.
///
/// SPEC-HAL-145 limits Transition to layout-authored endpoints. Drop sets
/// the thread's geometry authority to `None`.
///
/// # Example
///
/// This isolated engine check uses [`current_authority`] and
/// [`assert_rect_interpolation_authorized`] to verify the scope.
/// Interpolation still requires layout-authored endpoints and a declared interval.
///
/// ```
/// use halcyon::core::rect_authority::{
///     RectAuthority, TransitionAuthorityGuard, assert_rect_interpolation_authorized, current_authority,
/// };
///
/// assert_eq!(current_authority(), RectAuthority::None);
/// {
///     let _transition = TransitionAuthorityGuard::enter();
///     assert_eq!(current_authority(), RectAuthority::Transition);
///     assert_rect_interpolation_authorized("transition scope");
/// }
/// assert_eq!(current_authority(), RectAuthority::None);
/// ```
///
/// # Panics
///
/// In every build, entry panics if Layout or Transition is already active.
/// Drop panics if the current geometry authority is anything other than Transition.
pub struct TransitionAuthorityGuard {
    /// Marker to prevent Send/Sync (authority is thread-local)
    _not_send_sync: std::marker::PhantomData<*const ()>,
}

impl TransitionAuthorityGuard {
    /// Enter Transition authority and pair it with the guard's exit on drop.
    ///
    /// # Panics
    ///
    /// Panics in every build if Layout or Transition is already active.
    #[inline]
    pub fn enter() -> Self {
        enter_transition_authority();
        Self {
            _not_send_sync: std::marker::PhantomData,
        }
    }
}

impl Drop for TransitionAuthorityGuard {
    #[inline]
    fn drop(&mut self) {
        exit_transition_authority();
    }
}

// SPEC-HAL-146 checks Update activity with debug assertions.

thread_local! {
    /// SPEC-HAL-146: Track whether Update phase is active.
    /// Debug-only enforcement for visual state mutations.
    static UPDATE_PHASE_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

/// Enter the current thread's Update tracking scope.
///
/// Pair with [`exit_update_authority`]. Callers run Update before Layout under
/// SPEC-HAL-146. This tracking operation runs only with debug assertions.
///
/// # Panics
///
/// With debug assertions, panics if Update is already active.
#[inline]
pub fn enter_update_authority() {
    #[cfg(debug_assertions)]
    UPDATE_PHASE_ACTIVE.with(|a| {
        assert!(!a.get(), "SPEC-HAL-146 VIOLATION: Cannot enter Update phase while already in Update phase");
        a.set(true);
    });
}

/// End the current thread's tracked Update scope with debug assertions.
///
/// Pair with a successful [`enter_update_authority`] call.
///
/// # Panics
///
/// With debug assertions, panics if Update is inactive.
#[inline]
pub fn exit_update_authority() {
    #[cfg(debug_assertions)]
    UPDATE_PHASE_ACTIVE.with(|a| {
        assert!(a.get(), "SPEC-HAL-146 VIOLATION: Cannot exit Update phase when not in Update phase");
        a.set(false);
    });
}

/// Query the current thread's Update activity through the legacy authority check.
///
/// With debug assertions this reads the Update flag. Other builds return a
/// constant `true`. Callers follow SPEC-HAL-146's Update boundary in every build.
#[inline]
pub fn is_update_authority_active() -> bool {
    #[cfg(debug_assertions)]
    {
        UPDATE_PHASE_ACTIVE.with(|a| a.get())
    }
    #[cfg(not(debug_assertions))]
    {
        true
    }
}

/// Check Update authority for widget-local visual mutation under SPEC-HAL-146.
///
/// The check runs only with debug assertions. `context` labels the caller in
/// the diagnostic. The caller keeps Update-owned mutations in the Update phase.
///
/// # Panics
///
/// With debug assertions, panics if Update is inactive.
#[inline]
pub fn assert_update_mutation_authorized(context: &str) {
    #[cfg(debug_assertions)]
    UPDATE_PHASE_ACTIVE.with(|a| {
        assert!(
            a.get(),
            "SPEC-HAL-146 VIOLATION: Unauthorized Update-phase mutation attempted.\n\
             Context: {}\n\
             Current phase: NOT Update\n\
             \n\
             Widget-internal visual state mutations are ONLY permitted during:\n\
             - Update phase (via UpdateAuthorityGuard)\n\
             \n\
             Ensure this mutation is happening within the widget update traversal.",
            context
        );
    });
    #[cfg(not(debug_assertions))]
    {
        let _ = context; // Suppress unused warning in release
    }
}

/// A thread-bound scope for widget Update traversal.
///
/// Entry and drop set and clear the tracked Update activity with debug
/// assertions. Callers keep Update before Layout under SPEC-HAL-146.
///
/// # Example
///
/// In this isolated engine check, [`is_update_authority_active`] observes the
/// scope and [`assert_update_mutation_authorized`] checks it. Without debug
/// assertions, the compatibility query returns `true` independently of traversal.
///
/// ```
/// use halcyon::core::rect_authority::{
///     UpdateAuthorityGuard, assert_update_mutation_authorized, is_update_authority_active,
/// };
///
/// {
///     let _update = UpdateAuthorityGuard::enter();
///     assert!(is_update_authority_active());
///     assert_update_mutation_authorized("widget visual update");
/// }
/// assert_eq!(is_update_authority_active(), !cfg!(debug_assertions));
/// ```
///
/// # Panics
///
/// With debug assertions, entry panics if Update is already active and drop
/// panics if Update is inactive.
pub struct UpdateAuthorityGuard {
    /// Marker to prevent Send/Sync (authority is thread-local)
    _not_send_sync: std::marker::PhantomData<*const ()>,
}

impl UpdateAuthorityGuard {
    /// Enter an Update scope and pair it with the guard's exit on drop.
    ///
    /// Update tracking runs with debug assertions.
    ///
    /// # Panics
    ///
    /// With debug assertions, panics if Update is already active.
    #[inline]
    pub fn enter() -> Self {
        enter_update_authority();
        Self {
            _not_send_sync: std::marker::PhantomData,
        }
    }
}

impl Drop for UpdateAuthorityGuard {
    #[inline]
    fn drop(&mut self) {
        exit_update_authority();
    }
}

// Paint traversal depth supports HAL-359 exclusion in every build. The
// SPEC-HAL-146 check for local visual mutation runs with debug assertions.

thread_local! {
    /// Actual traversal activity for HAL359 exclusion, independent of mutation permission.
    /// Depth preserves release nesting; debug retains its existing re-entry rejection.
    static PAINT_PHASE_DEPTH: Cell<usize> = const { Cell::new(0) };

    /// SPEC-HAL-146: Paint mutation gate - DENY BY DEFAULT.
    /// Only AllowPaintMutationGuard can temporarily open mutation.
    static PAINT_MUTATION_ALLOWED: Cell<bool> = const { Cell::new(false) };
}

/// Begin one Paint traversal on the current thread.
///
/// Increments the traversal depth in every build. With debug assertions it
/// also resets the local visual-mutation allowance to denied. Pair with
/// [`exit_paint_authority`] when traversal ends.
///
/// # Panics
///
/// Panics in every build on depth overflow. With debug assertions, also panics
/// when Paint is already active.
#[inline]
pub fn enter_paint_authority() {
    PAINT_PHASE_DEPTH.with(|a| {
        #[cfg(debug_assertions)]
        assert!(a.get() == 0, "SPEC-HAL-146 VIOLATION: Cannot enter Paint phase while already in Paint phase");
        a.set(a.get().checked_add(1).expect("Paint phase depth overflow"));
    });

    // Begin this traversal with the debug mutation allowance closed.
    #[cfg(debug_assertions)]
    PAINT_MUTATION_ALLOWED.with(|a| a.set(false));
}

/// End one Paint traversal on the current thread.
///
/// Decrements traversal depth in every build and clears the local mutation
/// allowance with debug assertions. Pair with a successful [`enter_paint_authority`].
///
/// # Panics
///
/// Panics in every build if the traversal depth is zero.
#[inline]
pub fn exit_paint_authority() {
    PAINT_PHASE_DEPTH.with(|a| {
        a.set(
            a.get()
                .checked_sub(1)
                .expect("SPEC-HAL-146 VIOLATION: Cannot exit Paint phase when not in Paint phase"),
        );
    });

    // Close the debug visual-mutation allowance as the scope exits.
    #[cfg(debug_assertions)]
    PAINT_MUTATION_ALLOWED.with(|a| a.set(false));
}

/// Actual Paint traversal activity in every build, for mutation exclusion.
#[inline]
pub(crate) fn is_paint_phase_active() -> bool {
    PAINT_PHASE_DEPTH.with(|a| a.get() != 0)
}

/// Query the current thread's Paint state through the legacy authority check.
///
/// With debug assertions this reports actual traversal activity. Other builds
/// return a constant `true`. The engine uses actual traversal depth for phase
/// exclusion in every build.
#[inline]
pub fn is_paint_authority_active() -> bool {
    #[cfg(debug_assertions)]
    {
        is_paint_phase_active()
    }
    #[cfg(not(debug_assertions))]
    {
        true
    }
}

/// Check permission for explicitly scoped local visual mutation in Paint.
///
/// With debug assertions, this checks both active Paint and an open
/// [`AllowPaintMutationGuard`] scope. `context` labels the caller in the
/// panic diagnostic. SPEC-HAL-146's visual-mutation rules apply in every build.
/// Layout owns canonical rectangle assignment.
///
/// # Panics
///
/// With debug assertions, panics when Paint is inactive or its mutation allowance is closed.
#[inline]
pub fn assert_paint_mutation_authorized(context: &str) {
    #[cfg(debug_assertions)]
    {
        let phase_active = is_paint_phase_active();
        let mutation_allowed = PAINT_MUTATION_ALLOWED.with(|a| a.get());

        assert!(
            phase_active && mutation_allowed,
            "SPEC-HAL-146 VIOLATION: Unauthorized Paint-phase mutation attempted.\n\
             Context: {}\n\
             Paint phase active: {}\n\
             Mutation allowed: {}\n\
             \n\
             Paint-time mutations are DENY BY DEFAULT.\n\
             You must wrap mutations in AllowPaintMutationGuard::enter() scope.\n\
             \n\
             Example:\n\
             let _allow = AllowPaintMutationGuard::enter();\n\
             self.some_cell.set(value);",
            context,
            phase_active,
            mutation_allowed
        );
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = context; // Suppress unused warning in release
    }
}

/// A thread-bound Paint traversal scope.
///
/// Entry increments Paint depth and drop decrements it in every build. Both
/// close the debug allowance for local visual mutations. SPEC-HAL-146 requires
/// an explicit allowance scope at permitted visual-mutation sites.
///
/// # Example
///
/// This isolated engine check uses [`is_paint_authority_active`] to observe
/// Paint activity. Without debug assertions the compatibility query returns
/// `true` independently of traversal.
///
/// ```
/// use halcyon::core::rect_authority::{PaintAuthorityGuard, is_paint_authority_active};
///
/// {
///     let _paint = PaintAuthorityGuard::enter();
///     assert!(is_paint_authority_active());
/// }
/// assert_eq!(is_paint_authority_active(), !cfg!(debug_assertions));
/// ```
///
/// # Panics
///
/// Entry panics in every build on depth overflow and with debug assertions
/// on re-entry. Drop panics in every build if the traversal depth is zero.
pub struct PaintAuthorityGuard {
    /// Marker to prevent Send/Sync (authority is thread-local)
    _not_send_sync: std::marker::PhantomData<*const ()>,
}

impl PaintAuthorityGuard {
    /// Enter a Paint traversal scope and pair it with the guard's exit on drop.
    ///
    /// # Panics
    ///
    /// Panics in every build on depth overflow. With debug assertions, also panics
    /// when Paint is already active.
    #[inline]
    pub fn enter() -> Self {
        enter_paint_authority();
        Self {
            _not_send_sync: std::marker::PhantomData,
        }
    }
}

impl Drop for PaintAuthorityGuard {
    #[inline]
    fn drop(&mut self) {
        exit_paint_authority();
    }
}

/// A thread-bound allowance for explicitly permitted local visual mutation in Paint.
///
/// With debug assertions, entry opens the allowance and drop closes it.
/// The caller supplies the active Paint scope under SPEC-HAL-146. Layout
/// owns canonical rectangle assignment.
///
/// # Example
///
/// This isolated engine check uses [`assert_paint_mutation_authorized`] for a
/// permitted widget-local visual update. End the allowance inside Paint to
/// restore the restriction on later Paint work.
///
/// ```
/// use halcyon::core::rect_authority::{
///     AllowPaintMutationGuard, PaintAuthorityGuard, assert_paint_mutation_authorized,
/// };
/// use std::cell::Cell;
///
/// let blink_visible: Cell<bool> = Cell::new(false);
/// {
///     let _paint = PaintAuthorityGuard::enter();
///     {
///         let _allow = AllowPaintMutationGuard::enter();
///         assert_paint_mutation_authorized("update local blink visibility");
///         blink_visible.set(true);
///     }
///     assert!(blink_visible.get());
/// }
/// ```
///
/// # Panics
///
/// With debug assertions, entry panics if Paint is inactive or the mutation
/// allowance is already open.
pub struct AllowPaintMutationGuard {
    /// Marker to prevent Send/Sync (authority is thread-local)
    _not_send_sync: std::marker::PhantomData<*const ()>,
}

impl AllowPaintMutationGuard {
    /// Open the debug allowance inside the current thread's Paint traversal.
    ///
    /// # Panics
    ///
    /// With debug assertions, panics if Paint is inactive or the allowance is already open.
    #[inline]
    pub fn enter() -> Self {
        #[cfg(debug_assertions)]
        {
            assert!(is_paint_phase_active(), "SPEC-HAL-146 VIOLATION: AllowPaintMutationGuard requires Paint phase to be active");

            PAINT_MUTATION_ALLOWED.with(|a| {
                assert!(!a.get(), "SPEC-HAL-146 VIOLATION: AllowPaintMutationGuard cannot nest (already allowed)");
                a.set(true);
            });
        }
        Self {
            _not_send_sync: std::marker::PhantomData,
        }
    }
}

impl Drop for AllowPaintMutationGuard {
    #[inline]
    fn drop(&mut self) {
        #[cfg(debug_assertions)]
        PAINT_MUTATION_ALLOWED.with(|a| a.set(false));
    }
}

// ============================================================================
// Test utilities
// ============================================================================

/// Reset authority state to None. For test cleanup only.
///
/// # Safety
/// This bypasses normal authority flow and should only be used in tests
/// to ensure clean state between test runs.
#[cfg(test)]
pub fn reset_authority_state_for_test() {
    CURRENT_AUTHORITY.with(|a| a.set(RectAuthority::None));
}

// ============================================================================
// Tests - run in ALL builds (not just debug)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper to reset thread-local state before each test.
    /// Tests run in parallel and may share threads, so we need to ensure clean state.
    fn reset_authority_state() {
        reset_authority_state_for_test();
    }

    #[test]
    fn test_layout_authority_lifecycle() {
        reset_authority_state();

        // Initially no authority
        assert!(!is_layout_authority_active());
        assert_eq!(current_authority(), RectAuthority::None);

        // Enter layout authority
        let _guard = LayoutAuthorityGuard::enter();
        assert!(is_layout_authority_active());
        assert_eq!(current_authority(), RectAuthority::Layout);

        // Guard dropped, authority exits
        drop(_guard);
        assert!(!is_layout_authority_active());
        assert_eq!(current_authority(), RectAuthority::None);
    }

    #[test]
    fn test_authorized_mutation_passes() {
        reset_authority_state();

        let _guard = LayoutAuthorityGuard::enter();
        // Should not panic
        assert_rect_mutation_authorized("test context");
    }

    #[test]
    fn test_authority_state_transitions() {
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
    // SPEC-HAL-145: Transition Authority Tests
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

    /// SPEC-HAL-145 INV-AUTH-MUTUAL-EXCLUSIVE:
    /// Layout and Transition authorities are mutually exclusive.
    /// This test verifies that entering one while the other is active
    /// results in expected behavior (assertions would fire in debug).
    #[test]
    fn test_authorities_mutually_exclusive_sequential() {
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

    #[test]
    fn test_layout_authority_required_for_rect_mutation() {
        reset_authority_state();

        // Layout authority allows rect mutation
        let _guard = LayoutAuthorityGuard::enter();
        assert_rect_mutation_authorized("test context");
        // Should not panic
    }

    /// Test that Layout -> Transition -> Paint order is enforceable.
    /// This simulates the frame sequence from SPEC-HAL-145.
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

    // ========================================================================
    // Release-grade enforcement tests (these verify panic behavior)
    // ========================================================================

    #[test]
    #[should_panic(expected = "SPEC-HAL-141/145 VIOLATION")]
    fn test_unauthorized_rect_mutation_panics() {
        reset_authority_state();
        // No authority active - this should panic
        assert_rect_mutation_authorized("unauthorized mutation test");
    }

    #[test]
    #[should_panic(expected = "SPEC-HAL-145 VIOLATION")]
    fn test_unauthorized_interpolation_panics() {
        reset_authority_state();
        // No authority active - this should panic
        assert_rect_interpolation_authorized("unauthorized interpolation test");
    }

    #[test]
    #[should_panic(expected = "SPEC-HAL-141/145 VIOLATION")]
    fn test_rect_mutation_under_transition_panics() {
        reset_authority_state();
        let _guard = TransitionAuthorityGuard::enter();
        // Transition authority does NOT allow rect mutation
        assert_rect_mutation_authorized("mutation under transition test");
    }

    #[test]
    #[should_panic(expected = "SPEC-HAL-145 VIOLATION")]
    fn test_interpolation_under_layout_panics() {
        reset_authority_state();
        let _guard = LayoutAuthorityGuard::enter();
        // Layout authority does NOT allow interpolation
        assert_rect_interpolation_authorized("interpolation under layout test");
    }

    #[test]
    #[should_panic(expected = "SPEC-HAL-141 VIOLATION")]
    fn test_double_layout_entry_panics() {
        reset_authority_state();
        enter_layout_authority();
        // Already in layout - this should panic
        enter_layout_authority();
    }

    #[test]
    #[should_panic(expected = "SPEC-HAL-145 VIOLATION")]
    fn test_double_transition_entry_panics() {
        reset_authority_state();
        enter_transition_authority();
        // Already in transition - this should panic
        enter_transition_authority();
    }

    #[test]
    #[should_panic(expected = "SPEC-HAL-145 VIOLATION")]
    fn test_transition_during_layout_panics() {
        reset_authority_state();
        enter_layout_authority();
        // Layout is active - entering transition should panic
        enter_transition_authority();
    }

    #[test]
    #[should_panic(expected = "SPEC-HAL-141 VIOLATION")]
    fn test_layout_during_transition_panics() {
        reset_authority_state();
        enter_transition_authority();
        // Transition is active - entering layout should panic
        enter_layout_authority();
    }
}
