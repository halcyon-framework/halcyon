//! RFC-HAL-081B: Surface role and provenance scaffolding.
//!
//! # Design-Only Contract (Not Implemented)
//!
//! This file contains ONLY overlay design concepts. These types are
//! compile-time scaffolding for future overlay integration. They are
//! NOT embedded in current contract structs (SurfaceDescriptor, SurfaceState).
//!
//! Overlay concepts (design-only):
//! - SurfaceRole (Base vs Overlay classification)
//! - Surface provenance (parent-child relationships)
//! - Compile-time marker tags for static separation
//!
//! # Architectural Boundary
//!
//! Current contract (`surface.rs`) is frozen. Overlay types live here and
//! will be composed with current types when overlay implementation begins,
//! NOT by embedding fields into current contract structs.

use super::SurfaceId;

// ============================================================================
// Compile-Time Enforcement Marker Types
// ============================================================================

/// Marker type for base surfaces.
///
/// RFC-HAL-081B: Compile-time enforcement scaffolding.
/// This type carries no runtime data or behavior. It exists solely to
/// enable future static separation of overlay vs base surfaces at compile time.
///
/// # Usage
///
/// ```ignore
/// fn process_base_surface<T: BaseSurfaceMarker>(surface: T) { ... }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BaseSurfaceTag;

/// Marker type for overlay surfaces.
///
/// RFC-HAL-081B: Compile-time enforcement scaffolding.
/// This type carries no runtime data or behavior. It exists solely to
/// enable future static separation of overlay vs base surfaces at compile time.
///
/// # Usage
///
/// ```ignore
/// fn process_overlay_surface<T: OverlaySurfaceMarker>(surface: T) { ... }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlaySurfaceTag;

// ============================================================================
// Surface Role Classification
// ============================================================================

/// Surface role classification.
///
/// RFC-HAL-081B: Every surface has exactly one role, immutable for its lifetime.
///
/// # Invariants (INV-SURF-ROLE-*)
///
/// - INV-SURF-ROLE-01: Role is immutable
/// - INV-SURF-ROLE-02: Base surfaces may exist without parent
/// - INV-SURF-ROLE-03: Overlay surfaces MUST have parent
/// - INV-SURF-ROLE-04: Overlays cannot parent other overlays
///
/// # Future Overlay Usage (Not Implemented)
///
/// This enum is NOT embedded in SurfaceDescriptor. It will be used in
/// a separate overlay-aware wrapper or extension when overlay support is implemented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SurfaceRole {
    /// Primary content surface. May have overlay children. Default role.
    #[default]
    Base,
    /// Auxiliary surface rendered above a parent. MUST have parent surface.
    Overlay,
}

// ============================================================================
// Surface Provenance
// ============================================================================

/// Surface provenance metadata for overlay surfaces.
///
/// RFC-HAL-081B: Tracks parent-child relationships for overlays.
/// This is NOT embedded in SurfaceDescriptor. It will be stored separately
/// or in an overlay-specific extension type when overlay support is implemented.
///
/// # Invariants (INV-PROV-*)
///
/// - INV-PROV-01: Overlay parent_surface MUST reference valid surface
/// - INV-PROV-02: Parent surface MUST be a Base surface
/// - INV-PROV-03: Parent-child relationships are immutable
/// - INV-PROV-07: Compositor exposes provenance but does NOT interpret it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceProvenance {
    /// The role of this surface.
    pub role: SurfaceRole,
    /// Parent surface for overlay surfaces. None for base surfaces.
    pub parent_surface: Option<SurfaceId>,
}

impl SurfaceProvenance {
    /// Create provenance for a base surface (no parent).
    pub fn base() -> Self {
        Self {
            role: SurfaceRole::Base,
            parent_surface: None,
        }
    }

    /// Create provenance for an overlay surface with required parent.
    pub fn overlay(parent: SurfaceId) -> Self {
        Self {
            role: SurfaceRole::Overlay,
            parent_surface: Some(parent),
        }
    }

    /// Check if this is a base surface.
    pub fn is_base(&self) -> bool {
        self.role == SurfaceRole::Base
    }

    /// Check if this is an overlay surface.
    pub fn is_overlay(&self) -> bool {
        self.role == SurfaceRole::Overlay
    }
}

impl Default for SurfaceProvenance {
    fn default() -> Self {
        Self::base()
    }
}
