//! RFC-HAL-081A: Compositor Contract Marker Types
//!
//! These marker types encode the compositor's contract at the type level.
//! They provide compile-time guarantees for architectural boundaries.
//!
//! # Design Rationale
//!
//! Current compositor contract constraints:
//! - Single surface (scene_key assigned by compositor)
//! - O(S×B) batch filtering acceptable for single surface
//! - No multi-surface routing
//!
//! Future RFC designs (RFC-HAL-081B, not implemented) describe:
//! - Multiple surfaces
//! - Pre-bucketed batches per surface
//! - Different routing logic
//!
//! The type system enforces:
//! - No silent architectural drift
//! - Contract changes require explicit type changes
//!
//! # Usage
//!
//! ```ignore
//! // Current compositor contract:
//! let snapshot: SurfaceStackSnapshot<Phase1> = compositor.snapshot();
//! ```

use std::marker::PhantomData;

// ============================================================================
// Phase Marker Traits
// ============================================================================

/// Sealed trait for compositor contract markers.
///
/// This trait is sealed to prevent external implementation.
pub trait Phase: private::Sealed {
    /// Human-readable name for debug output.
    const NAME: &'static str;

    /// Maximum number of surfaces allowed under this contract.
    const MAX_SURFACES: usize;
}

mod private {
    pub trait Sealed {}
    impl Sealed for super::Phase1 {}
}

// ============================================================================
// Current Compositor Contract Marker
// ============================================================================

/// Marker type for the current compositor contract (RFC-HAL-081A).
///
/// # Current Contract Constraints
///
/// - Single surface (base surface)
/// - O(S×B) batch filtering (acceptable for single surface)
/// - All content routes through the base surface
/// - No overlay, modal, or multi-surface composition
///
/// # Compile-Time Guarantees
///
/// Types parameterized with `Phase1` cannot:
/// - Create multiple surfaces (enforced at type boundary)
/// - Use multi-surface routing APIs (they don't exist)
/// - Accidentally drift into unsupported behavior
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Phase1;

impl Phase for Phase1 {
    const NAME: &'static str = "Phase1";
    const MAX_SURFACES: usize = 1;
}

// ============================================================================
// Contract Enforcement
// ============================================================================

/// Compile-time assertion for current compositor contract.
///
/// Use this in function bounds to restrict APIs to the current contract:
///
/// ```ignore
/// fn current_contract_only<P: AssertPhase1>() { ... }
/// ```
pub trait AssertPhase1: Phase {}
impl AssertPhase1 for Phase1 {}

/// Runtime assertion for single-surface invariant.
///
/// # Panics
///
/// Panics in debug builds if surface_count > 1.
#[inline]
pub fn assert_phase1_surface_count(surface_count: usize) {
    #[cfg(debug_assertions)]
    {
        debug_assert!(
            surface_count <= Phase1::MAX_SURFACES,
            "RFC-HAL-081A violation: {} surfaces created, but current contract allows at most {}. \
             Multi-surface composition requires future RFC implementation.",
            surface_count,
            Phase1::MAX_SURFACES
        );
    }
    let _ = surface_count; // Suppress unused warning in release builds
}

// ============================================================================
// Phase-Parameterized Wrapper (for downstream use)
// ============================================================================

/// A wrapper that carries contract information at the type level.
///
/// This is a zero-cost abstraction - PhantomData adds no runtime overhead.
/// The contract marker is purely compile-time information.
///
/// # Usage
///
/// Downstream types can use this to inherit contract semantics:
///
/// ```ignore
/// pub struct CompiledDrawPlan<P: Phase> {
///     _phase: Phased<P>,
///     // ... other fields
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Phased<P: Phase> {
    _marker: PhantomData<P>,
}

impl<P: Phase> Phased<P> {
    /// Create a new contract marker.
    #[inline]
    pub const fn new() -> Self {
        Self {
            _marker: PhantomData,
        }
    }

    /// Get the contract name.
    #[inline]
    pub const fn phase_name(&self) -> &'static str {
        P::NAME
    }

    /// Get the maximum allowed surfaces for this contract.
    #[inline]
    pub const fn max_surfaces(&self) -> usize {
        P::MAX_SURFACES
    }
}

impl<P: Phase> Default for Phased<P> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase1_constants() {
        assert_eq!(Phase1::NAME, "Phase1");
        assert_eq!(Phase1::MAX_SURFACES, 1);
    }

    #[test]
    fn phased_marker() {
        let marker: Phased<Phase1> = Phased::new();
        assert_eq!(marker.phase_name(), "Phase1");
        assert_eq!(marker.max_surfaces(), 1);
    }

    #[test]
    fn assert_single_surface() {
        // Should not panic
        assert_phase1_surface_count(0);
        assert_phase1_surface_count(1);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "RFC-HAL-081A violation")]
    fn assert_rejects_multiple_surfaces() {
        assert_phase1_surface_count(2);
    }
}
