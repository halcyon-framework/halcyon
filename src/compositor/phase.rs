//! RFC-HAL-081A: Phase Marker Types for Compile-Time Contract Enforcement
//!
//! RFC-HAL-081A Phase-1 frozen. Bug fixes only.
//!
//! These marker types encode the compositor's implementation phase at the type level.
//! They provide compile-time guarantees that Phase-2 cannot be accidentally half-implemented.
//!
//! # Design Rationale
//!
//! Phase-1 constraints:
//! - Single surface (scene_key=1)
//! - O(S×B) batch filtering acceptable
//! - No multi-surface routing
//!
//! Phase-2 will require:
//! - Multiple surfaces
//! - Pre-bucketed batches per surface
//! - Different routing logic
//!
//! By encoding the phase in the type system, we ensure:
//! - No silent architectural drift
//! - No "temporary" hacks surviving into Phase-2
//! - Phase-2 work requires explicit introduction of `Phase2`
//!
//! # Usage
//!
//! ```ignore
//! // Phase-1 code (current):
//! let snapshot: SurfaceStackSnapshot<Phase1> = compositor.snapshot();
//!
//! // Phase-2 code (future):
//! // let snapshot: SurfaceStackSnapshot<Phase2> = compositor.snapshot_multi();
//! // ^ This won't compile until Phase2 is implemented
//! ```

use std::marker::PhantomData;

// ============================================================================
// Phase Marker Traits
// ============================================================================

/// Sealed trait for compositor phase markers.
///
/// This trait is sealed to prevent external implementation.
/// Only `Phase1` and `Phase2` may implement it.
pub trait Phase: private::Sealed {
    /// Human-readable name for debug output.
    const NAME: &'static str;

    /// Maximum number of surfaces allowed in this phase.
    /// Phase-1: 1, Phase-2: unlimited (represented as usize::MAX)
    const MAX_SURFACES: usize;
}

mod private {
    pub trait Sealed {}
    impl Sealed for super::Phase1 {}
    // Phase2 will be added here when implemented
}

// ============================================================================
// Phase-1 Marker
// ============================================================================

/// Phase-1 compositor marker type.
///
/// # RFC-HAL-081A Phase-1 Constraints
///
/// - Exactly one surface (scene_key=1, base surface)
/// - O(S×B) batch filtering (acceptable for single surface)
/// - All content routes through the base surface
/// - No overlay, modal, or multi-surface composition
///
/// # Compile-Time Guarantees
///
/// Types parameterized with `Phase1` cannot:
/// - Create multiple surfaces (enforced at type boundary)
/// - Use Phase-2 routing APIs (they don't exist yet)
/// - Accidentally drift into Phase-2 behavior
///
/// # Example
///
/// ```ignore
/// // This compiles - Phase-1 single surface
/// let snapshot: SurfaceStackSnapshot<Phase1> = compositor.snapshot_phase1();
///
/// // This won't compile - Phase-1 doesn't support multiple surfaces
/// // let snapshot = compositor.add_overlay_surface(); // No such API in Phase-1
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Phase1;

impl Phase for Phase1 {
    const NAME: &'static str = "Phase1";
    const MAX_SURFACES: usize = 1;
}

// ============================================================================
// Phase-1 Invariant Enforcement
// ============================================================================

/// Compile-time assertion that a phase is Phase-1.
///
/// Use this in function bounds to restrict APIs to Phase-1 only:
///
/// ```ignore
/// fn phase1_only<P: AssertPhase1>() { ... }
/// ```
pub trait AssertPhase1: Phase {}
impl AssertPhase1 for Phase1 {}

/// Runtime assertion for Phase-1 single-surface invariant.
///
/// # Panics
///
/// Panics in debug builds if surface_count > Phase1::MAX_SURFACES (1).
#[inline]
pub fn assert_phase1_surface_count(surface_count: usize) {
    #[cfg(debug_assertions)]
    {
        debug_assert!(
            surface_count <= Phase1::MAX_SURFACES,
            "RFC-HAL-081A Phase-1 violation: {} surfaces created, but Phase-1 allows at most {}. \
             Multi-surface composition requires Phase-2.",
            surface_count,
            Phase1::MAX_SURFACES
        );
    }
    let _ = surface_count; // Suppress unused warning in release builds
}

// ============================================================================
// Phase-Parameterized Wrapper (for downstream use)
// ============================================================================

/// A wrapper that carries phase information at the type level.
///
/// This is a zero-cost abstraction - PhantomData adds no runtime overhead.
/// The phase marker is purely compile-time information.
///
/// # Usage
///
/// Downstream types can use this to inherit phase semantics:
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
    /// Create a new phase marker.
    #[inline]
    pub const fn new() -> Self {
        Self {
            _marker: PhantomData,
        }
    }

    /// Get the phase name.
    #[inline]
    pub const fn phase_name(&self) -> &'static str {
        P::NAME
    }

    /// Get the maximum allowed surfaces for this phase.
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

// ============================================================================
// Future Phase-2 (Compile-Time Kill Switch)
// ============================================================================
//
// Phase2 requires the `phase2` cargo feature. To enable:
// 1. Add `phase2 = []` to [features] in Cargo.toml
// 2. Uncomment the code below
// 3. Build with `cargo build --features phase2`
//
// Without the feature, Phase2 does not exist and cannot be referenced.
// This is the compile-time tripwire preventing accidental Phase-2 work.

// #[cfg(feature = "phase2")]
// mod phase2_impl {
//     use super::*;
//
//     /// Phase-2 compositor marker type.
//     #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
//     pub struct Phase2;
//
//     impl Phase for Phase2 {
//         const NAME: &'static str = "Phase2";
//         const MAX_SURFACES: usize = usize::MAX;
//     }
//
//     impl private::Sealed for Phase2 {}
// }
//
// #[cfg(feature = "phase2")]
// pub use phase2_impl::Phase2;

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
    fn assert_phase1_single_surface() {
        // Should not panic
        assert_phase1_surface_count(0);
        assert_phase1_surface_count(1);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "Phase-1 violation")]
    fn assert_phase1_rejects_multiple_surfaces() {
        assert_phase1_surface_count(2);
    }
}
