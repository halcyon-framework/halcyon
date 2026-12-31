//! SPEC-HAL-081A/081B: Compositor Contract Marker Types
//!
//! These marker types encode the compositor's contract at the type level.
//! They provide compile-time guarantees for architectural boundaries.
//!
//! # Contract System
//!
//! This module defines the **sealed contract system** for the compositor.
//! The `Contract` trait is sealed via `private::Sealed` - external crates
//! cannot implement it.
//!
//! Available contracts:
//! - `BaseContract` (SPEC-HAL-081A): Single base surface, current default
//! - `MultiSurfaceContract` (SPEC-HAL-081B): Multiple base surfaces permitted
//!
//! # Design Rationale
//!
//! The type system enforces:
//! - No silent architectural drift
//! - Contract changes require explicit type changes
//! - External crates cannot invent new contracts (sealed trait)
//!
//! # Usage
//!
//! ```
//! use halcyon::compositor::{BaseContract, Compositor, SceneKey, SurfaceStackSnapshot};
//! use halcyon::prelude::RectF;
//!
//! let bounds = RectF::new(0.0, 0.0, 640.0, 480.0);
//! let mut compositor = Compositor::new(bounds);
//! let surface = compositor.create_surface(0, bounds, SceneKey::BASE);
//!
//! let snapshot: SurfaceStackSnapshot<BaseContract> = compositor.snapshot();
//! assert_eq!(snapshot.iter().next().map(|item| item.id), Some(surface));
//! ```

use std::{marker::PhantomData, num::NonZeroU64};

// ============================================================================
// SceneKey — Explicit, Non-Zero Surface Identifier
// ============================================================================

/// Scene key identifying which compositor surface content belongs to.
///
/// # Contract Law
///
/// - SceneKey is ALWAYS non-zero. Zero is not a valid scene key.
/// - SceneKey must be explicitly provided at construction - no implicit defaults.
/// - Renderer validates non-zero at execution boundary.
///
/// # Usage
///
/// ```
/// use halcyon::compositor::{Compositor, SceneKey};
/// use halcyon::prelude::RectF;
///
/// assert_eq!(SceneKey::try_new(0), None);
/// assert_eq!(SceneKey::try_new(1), Some(SceneKey::BASE));
///
/// let bounds = RectF::new(0.0, 0.0, 640.0, 480.0);
/// let mut compositor = Compositor::new(bounds);
/// let surface = compositor.create_surface(0, bounds, SceneKey::new(2));
/// compositor.set_surface_scene_key(surface, SceneKey::BASE);
///
/// let snapshot = compositor.snapshot();
/// assert_eq!(snapshot.iter().next().map(|item| item.scene_key), Some(SceneKey::BASE.get()));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SceneKey(NonZeroU64);

impl SceneKey {
    /// Conventional base scene key with raw nonzero value `1`.
    pub const BASE: SceneKey = SceneKey(
        // SAFETY: 1 is non-zero
        unsafe { NonZeroU64::new_unchecked(1) },
    );

    /// Create a new SceneKey from a raw value.
    ///
    /// # Panics
    ///
    /// Panics if `value` is zero.
    #[inline]
    pub fn new(value: u64) -> Self {
        Self(NonZeroU64::new(value).expect("SceneKey cannot be zero"))
    }

    /// Try to create a SceneKey, returning None if value is zero.
    #[inline]
    pub fn try_new(value: u64) -> Option<Self> {
        NonZeroU64::new(value).map(Self)
    }

    /// Get the raw u64 value.
    #[inline]
    pub const fn get(self) -> u64 {
        self.0.get()
    }

    /// Check if a raw u64 is a valid scene key (non-zero).
    #[inline]
    pub const fn is_valid(value: u64) -> bool {
        value != 0
    }
}

impl std::fmt::Display for SceneKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

// ============================================================================
// Phase Marker Traits
// ============================================================================

/// Sealed trait for compositor contract markers.
///
/// This trait is sealed to prevent external implementation.
pub trait Contract: private::Sealed {
    /// Human-readable name for debug output.
    const NAME: &'static str;

    /// Declared base-surface limit for code parameterized by this marker.
    const MAX_SURFACES: usize;
}

mod private {
    pub trait Sealed {}
    impl Sealed for super::BaseContract {}
    impl Sealed for super::MultiSurfaceContract {}
}

// ============================================================================
// Current Compositor Contract Marker
// ============================================================================

/// Marker for single-base compositor contracts under SPEC-HAL-081A.
///
/// Declares `MAX_SURFACES = 1` and satisfies [`AssertBaseContract`] bounds.
/// [`Compositor::snapshot`](super::Compositor::snapshot) performs the runtime
/// base-count assertion when it constructs a snapshot with this marker.
///
/// The marker carries no live compositor and performs no surface operation.
/// Surface and overlay lifecycle remain owned by the compositor's explicit APIs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BaseContract;

impl Contract for BaseContract {
    const NAME: &'static str = "current-contract";
    const MAX_SURFACES: usize = 1;
}

// ============================================================================
// SPEC-HAL-081B Multi-Surface Contract
// ============================================================================

/// Marker for multiple-base compositor contracts under SPEC-HAL-081B.
///
/// Declares `MAX_SURFACES = usize::MAX` and satisfies
/// [`AssertMultiSurfaceContract`] bounds. The marker selects the generic
/// contract; surface creation and lifecycle remain explicit compositor operations.
///
/// Overlay ownership, parent checks and destruction retain their SPEC-HAL-081C
/// owners. Both snapshot contracts continue to exclude overlay descriptors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MultiSurfaceContract;

impl Contract for MultiSurfaceContract {
    const NAME: &'static str = "multi-surface-contract";
    const MAX_SURFACES: usize = usize::MAX;
}

// ============================================================================
// Contract Enforcement
// ============================================================================

/// Compile-time assertion for current compositor contract.
///
/// Use this in function bounds to restrict APIs to the current contract:
///
/// ```
/// use halcyon::compositor::{AssertBaseContract, BaseContract};
///
/// fn base_limit<P: AssertBaseContract>() -> usize {
///     P::MAX_SURFACES
/// }
///
/// assert_eq!(base_limit::<BaseContract>(), 1);
/// ```
pub trait AssertBaseContract: Contract {}
impl AssertBaseContract for BaseContract {}

/// Compile-time assertion for multi-surface compositor contract.
///
/// Use this in function bounds to restrict APIs to multi-surface contract:
///
/// ```
/// use halcyon::compositor::{AssertMultiSurfaceContract, Compositor, SceneKey, SurfaceStackSnapshot};
/// use halcyon::prelude::RectF;
///
/// fn base_count<P: AssertMultiSurfaceContract>(snapshot: &SurfaceStackSnapshot<P>) -> usize {
///     snapshot.len()
/// }
///
/// let bounds = RectF::new(0.0, 0.0, 640.0, 480.0);
/// let mut compositor = Compositor::new(bounds);
/// compositor.create_surface(0, bounds, SceneKey::BASE);
/// compositor.create_surface(1, bounds, SceneKey::new(2));
///
/// assert_eq!(base_count(&compositor.snapshot_multi()), 2);
/// ```
pub trait AssertMultiSurfaceContract: Contract {}
impl AssertMultiSurfaceContract for MultiSurfaceContract {}

/// Enforces [`BaseContract`]'s declared base-surface count limit.
///
/// The caller supplies the measured count; this helper reads no compositor.
///
/// # Panics
///
/// Panics in both debug and release builds when `surface_count` exceeds
/// `BaseContract::MAX_SURFACES`. This is the SPEC-HAL-081A runtime contract check.
#[inline]
pub fn assert_base_contract_surface_count(surface_count: usize) {
    assert!(
        surface_count <= BaseContract::MAX_SURFACES,
        "SPEC-HAL-081A violation: {} surfaces created, but current contract allows at most {}. \
         Multi-surface composition is not supported under current contract.",
        surface_count,
        BaseContract::MAX_SURFACES
    );
}

// ============================================================================
// Phase-Parameterized Wrapper (for downstream use)
// ============================================================================

/// Zero-sized witness carrying compositor contract `P` through a generic type.
///
/// [`PhantomData`] carries the marker; its name and limit remain available through
/// the metadata getters. Constructing this value performs no surface-count check
/// or compositor operation.
///
/// # Usage
///
/// Downstream types can use this to inherit contract semantics:
///
/// ```
/// use halcyon::compositor::{BaseContract, Contract, Contracted};
///
/// struct PlanInfo<P: Contract> {
///     contract: Contracted<P>,
/// }
///
/// let plan = PlanInfo { contract: Contracted::<BaseContract>::new() };
/// assert_eq!(plan.contract.phase_name(), BaseContract::NAME);
/// assert_eq!(plan.contract.max_surfaces(), 1);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Contracted<P: Contract> {
    _marker: PhantomData<P>,
}

impl<P: Contract> Contracted<P> {
    /// Create a new contract marker.
    #[inline]
    pub const fn new() -> Self {
        Self { _marker: PhantomData }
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

impl<P: Contract> Default for Contracted<P> {
    /// Returns the same empty contract witness as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_contract_constants() {
        assert_eq!(BaseContract::NAME, "current-contract");
        assert_eq!(BaseContract::MAX_SURFACES, 1);
    }

    #[test]
    fn phased_marker() {
        let marker: Contracted<BaseContract> = Contracted::new();
        assert_eq!(marker.phase_name(), "current-contract");
        assert_eq!(marker.max_surfaces(), 1);
    }

    #[test]
    fn assert_single_surface() {
        // Should not panic
        assert_base_contract_surface_count(0);
        assert_base_contract_surface_count(1);
    }

    #[test]
    #[should_panic(expected = "SPEC-HAL-081A violation")]
    fn assert_rejects_multiple_surfaces() {
        assert_base_contract_surface_count(2);
    }

    // ========================================================================
    // SPEC-HAL-081A Freeze Guards
    // ========================================================================

    /// Guard: BaseContract implements Contract.
    ///
    /// This test verifies that BaseContract can be used where Contract is required.
    /// If this test compiles, the sealed trait pattern is working correctly.
    #[test]
    fn guard_base_contract_implements_contract() {
        fn requires_contract<P: Contract>() -> &'static str {
            P::NAME
        }

        // BaseContract implements Contract
        assert_eq!(requires_contract::<BaseContract>(), "current-contract");
    }

    /// Guard: MultiSurfaceContract implements Contract (SPEC-HAL-081B).
    ///
    /// This test verifies that MultiSurfaceContract is sealed and implements Contract.
    #[test]
    fn guard_multi_surface_contract_implements_contract() {
        fn requires_contract<P: Contract>() -> &'static str {
            P::NAME
        }

        // MultiSurfaceContract implements Contract
        assert_eq!(requires_contract::<MultiSurfaceContract>(), "multi-surface-contract");
    }

    /// Guard: MultiSurfaceContract has correct MAX_SURFACES.
    #[test]
    fn guard_multi_surface_contract_allows_multiple() {
        assert_eq!(MultiSurfaceContract::MAX_SURFACES, usize::MAX);
        assert!(MultiSurfaceContract::MAX_SURFACES > 1);
    }

    /// Guard: Contract trait is sealed (external impl impossible).
    ///
    /// The private::Sealed supertrait prevents external Contract implementations.
    /// This test documents the sealing mechanism.
    #[test]
    fn guard_contract_trait_is_sealed() {
        // The Contract trait has a Sealed supertrait from private module.
        // External crates cannot implement Sealed, therefore cannot implement Contract.
        // This is enforced at compile-time by the trait definition.
        //
        // Evidence: Contract: private::Sealed bound in trait definition
        //
        // Both BaseContract and MultiSurfaceContract implement Sealed in the
        // private module, making them the only valid Contract implementors.
    }

    /// Guard: AssertMultiSurfaceContract trait works.
    #[test]
    fn guard_assert_multi_surface_contract_trait() {
        fn requires_multi_surface<P: AssertMultiSurfaceContract>() -> &'static str {
            P::NAME
        }

        assert_eq!(requires_multi_surface::<MultiSurfaceContract>(), "multi-surface-contract");

        // The following would fail to compile (BaseContract doesn't implement AssertMultiSurfaceContract):
        // requires_multi_surface::<BaseContract>();
    }
}
