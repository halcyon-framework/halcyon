//! Surface types for the compositor.
//!
//! RFC-HAL-081A Phase 1: Core surface descriptors.
//! RFC-HAL-081B Phase 2 Preparation: Surface role and provenance scaffolding.

use crate::core::math::RectF;

// ============================================================================
// RFC-HAL-081B: Compile-Time Enforcement Marker Types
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
// RFC-HAL-081B: Surface Role Classification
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SurfaceRole {
    /// Primary content surface. May have overlay children. Default role.
    #[default]
    Base,
    /// Auxiliary surface rendered above a parent. MUST have parent surface.
    Overlay,
}

/// Unique identifier for a compositor surface.
///
/// Surfaces are identified by opaque handles, not references to widgets
/// or scene nodes. This enforces INV-COMP-N04 and INV-COMP-N05.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SurfaceId(u64);

impl SurfaceId {
    /// Create a new SurfaceId from a raw value.
    ///
    /// This is internal to the compositor module.
    pub(super) fn new(id: u64) -> Self {
        Self(id)
    }

    /// Get the raw ID value.
    ///
    /// Useful for debugging and logging.
    pub fn raw(&self) -> u64 {
        self.0
    }
}

/// Surface visibility state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SurfaceVisibility {
    /// Surface is visible and participates in composition.
    #[default]
    Visible,
    /// Surface is hidden and skipped during composition.
    Hidden,
}

/// Immutable descriptor for a compositor surface.
///
/// This is the data exposed to downstream consumers (RenderGraph, EventFlow).
/// It contains only the information needed for composition and routing,
/// without any widget or scene ownership.
///
/// # INV-COMP-P03 Compliance
///
/// SurfaceDescriptor is the "ordered, inspectable SurfaceStack descriptor"
/// that upstream routing consumes. It exposes:
/// - bounds/clips/transforms for routing correctness (INV-COMP-P07)
/// - z-order for surface ordering (INV-COMP-P01)
/// - scene_key for renderer to identify content
///
/// # INV-COMP-N05 Compliance
///
/// The scene_key is an opaque u64, not a SceneGraph reference.
/// The compositor tracks association but does not own scene content.
///
/// # RFC-HAL-081B Phase 2 Fields
///
/// - `surface_role`: Base or Overlay classification
/// - `parent_surface`: Provenance for overlay surfaces
#[derive(Debug, Clone)]
pub struct SurfaceDescriptor {
    /// Unique surface identifier.
    pub id: SurfaceId,
    /// Z-order index (higher = on top).
    pub z_index: i32,
    /// Surface bounds in logical coordinates.
    pub bounds: RectF,
    /// Optional clip rectangle (in logical coordinates).
    /// If None, the surface is not clipped.
    pub clip: Option<RectF>,
    /// Surface visibility.
    pub visibility: SurfaceVisibility,
    /// Surface opacity (0.0 = transparent, 1.0 = opaque).
    pub opacity: f32,
    /// Opaque key identifying the scene content for this surface.
    /// The compositor does NOT own the scene; this is just an identifier.
    pub scene_key: u64,

    // ========================================================================
    // RFC-HAL-081B Phase 2 Preparation: Role and Provenance
    // ========================================================================
    /// Surface role classification (Base or Overlay).
    ///
    /// RFC-HAL-081B: Immutable for surface lifetime.
    /// Default: `SurfaceRole::Base` (preserves Phase 1 behavior).
    pub surface_role: SurfaceRole,

    /// Parent surface for overlay surfaces.
    ///
    /// RFC-HAL-081B: Overlay surfaces MUST have a parent (INV-SURF-ROLE-03).
    /// Base surfaces have `None`. Used by upstream routing for dismissal scope.
    /// Compositor exposes this but does NOT interpret it (INV-PROV-07).
    pub parent_surface: Option<SurfaceId>,
}

impl SurfaceDescriptor {
    /// Check if this surface is visible and should participate in composition.
    pub fn is_visible(&self) -> bool {
        self.visibility == SurfaceVisibility::Visible && self.opacity > 0.0
    }

    /// Check if this surface fully occludes surfaces below it.
    ///
    /// A surface is fully occluding if:
    /// - It is visible
    /// - It is fully opaque (opacity == 1.0)
    /// - It has no clip (or clip covers the entire bounds)
    ///
    /// This is used for surface-level occlusion culling (INV-COMP-P06).
    pub fn is_fully_occluding(&self) -> bool {
        if !self.is_visible() {
            return false;
        }
        if self.opacity < 1.0 {
            return false;
        }
        // If there's a clip, it must cover the entire bounds
        if let Some(clip) = self.clip {
            // Check if clip fully contains bounds
            clip.left() <= self.bounds.left()
                && clip.right() >= self.bounds.right()
                && clip.top() <= self.bounds.top()
                && clip.bottom() >= self.bounds.bottom()
        } else {
            true
        }
    }
}

/// Internal mutable surface state used by SurfaceStack.
///
/// This is separate from SurfaceDescriptor to allow mutation
/// while keeping the public API immutable.
///
/// RFC-HAL-081B: Includes role and parent_surface for overlay support.
#[derive(Debug, Clone)]
pub(super) struct SurfaceState {
    pub id: SurfaceId,
    pub z_index: i32,
    pub bounds: RectF,
    pub clip: Option<RectF>,
    pub visibility: SurfaceVisibility,
    pub opacity: f32,
    pub scene_key: u64,
    /// RFC-HAL-081B: Surface role (Base or Overlay).
    pub surface_role: SurfaceRole,
    /// RFC-HAL-081B: Parent surface for overlays.
    pub parent_surface: Option<SurfaceId>,
}

impl SurfaceState {
    /// Create a new base surface state.
    ///
    /// Default role is `Base` with no parent (preserves Phase 1 behavior).
    pub fn new(id: SurfaceId, z_index: i32, bounds: RectF) -> Self {
        Self {
            id,
            z_index,
            bounds,
            clip: None,
            visibility: SurfaceVisibility::Visible,
            opacity: 1.0,
            scene_key: 0,
            surface_role: SurfaceRole::Base,
            parent_surface: None,
        }
    }

    pub fn to_descriptor(&self) -> SurfaceDescriptor {
        SurfaceDescriptor {
            id: self.id,
            z_index: self.z_index,
            bounds: self.bounds,
            clip: self.clip,
            visibility: self.visibility,
            opacity: self.opacity,
            scene_key: self.scene_key,
            surface_role: self.surface_role,
            parent_surface: self.parent_surface,
        }
    }
}
