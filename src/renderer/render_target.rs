//! RFC-HAL-081B: Render Target Types for Multi-Surface Rendering
//!
//! This module provides the types needed to support rendering to multiple
//! compositor surfaces. Each surface gets its own WGPU surface and configuration.
//!
//! # Invariants
//!
//! - INV-RT-001: Each RenderTarget is keyed by SurfaceId from compositor
//! - INV-RT-002: Device/Queue are shared across all targets (single GPU context)
//! - INV-RT-003: Each target owns its own Surface + SurfaceConfiguration
//! - INV-RT-004: Overlays never reach render targets (compositor filters them)

use crate::compositor::SurfaceId;
use std::collections::HashMap;

/// RFC-HAL-081B: Render target keyed by compositor surface identity.
///
/// This is the primary handle for identifying which surface to render to.
/// It wraps the compositor's SurfaceId to establish the connection between
/// compositor surfaces and renderer targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderTarget(pub SurfaceId);

impl RenderTarget {
    /// Create a render target from a compositor SurfaceId.
    #[inline]
    pub fn from_surface(id: SurfaceId) -> Self {
        Self(id)
    }

    /// Get the underlying SurfaceId.
    #[inline]
    pub fn surface_id(&self) -> SurfaceId {
        self.0
    }
}

/// RFC-HAL-081B: Per-surface GPU state bundle.
///
/// Contains all the WGPU state needed to render to a single surface.
/// Multiple SurfaceBundles can coexist, sharing the same Device and Queue.
///
/// # RFC-HAL-030 Compliance
///
/// Each bundle tracks its own present policy and surface configuration,
/// following the per-surface swapchain semantics from RFC-HAL-030.
pub struct SurfaceBundle {
    /// The WGPU surface for this target.
    pub surface: wgpu::Surface<'static>,
    /// Current surface configuration.
    pub config: wgpu::SurfaceConfiguration,
    /// Logical size (width, height) in logical pixels.
    pub logical_size: (u32, u32),
    /// Physical size (width, height) in physical pixels.
    pub physical_size: (u32, u32),
    /// Scale factor for this surface.
    pub scale_factor: f32,
}

impl SurfaceBundle {
    /// Create a new surface bundle.
    ///
    /// # Arguments
    ///
    /// * `surface` - The WGPU surface
    /// * `config` - Initial surface configuration
    /// * `physical_size` - (width, height) in physical pixels
    /// * `scale_factor` - HiDPI scale factor
    pub fn new(
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
        physical_size: (u32, u32),
        scale_factor: f32,
    ) -> Self {
        let logical_size = (
            (physical_size.0 as f32 / scale_factor).round() as u32,
            (physical_size.1 as f32 / scale_factor).round() as u32,
        );
        Self {
            surface,
            config,
            logical_size,
            physical_size,
            scale_factor,
        }
    }

    /// Reconfigure the surface with new size.
    ///
    /// # Arguments
    ///
    /// * `device` - GPU device (shared)
    /// * `physical_size` - New (width, height) in physical pixels
    /// * `scale_factor` - New scale factor
    pub fn reconfigure(
        &mut self,
        device: &wgpu::Device,
        physical_size: (u32, u32),
        scale_factor: f32,
    ) {
        self.physical_size = physical_size;
        self.scale_factor = scale_factor;
        self.logical_size = (
            (physical_size.0 as f32 / scale_factor).round() as u32,
            (physical_size.1 as f32 / scale_factor).round() as u32,
        );
        self.config.width = physical_size.0;
        self.config.height = physical_size.1;
        self.surface.configure(device, &self.config);
    }

    /// Get the current texture for this frame.
    ///
    /// Returns the acquired surface texture or a surface error.
    pub fn get_current_texture(&self) -> Result<wgpu::SurfaceTexture, wgpu::SurfaceError> {
        self.surface.get_current_texture()
    }
}

/// RFC-HAL-081B: Registry of render targets.
///
/// Maps compositor SurfaceIds to their corresponding GPU surface bundles.
/// This is the central registry for all active render targets.
///
/// # Invariants
///
/// - Only base surfaces (from compositor snapshot) should be registered
/// - Overlays are filtered by compositor and never reach this registry
pub struct RenderTargetRegistry {
    /// Map from SurfaceId to SurfaceBundle.
    targets: HashMap<SurfaceId, SurfaceBundle>,
    /// The primary (default) surface ID, used for single-surface compatibility.
    primary_id: Option<SurfaceId>,
}

impl RenderTargetRegistry {
    /// Create a new empty registry.
    pub fn new() -> Self {
        Self {
            targets: HashMap::new(),
            primary_id: None,
        }
    }

    /// Register a new render target.
    ///
    /// # Arguments
    ///
    /// * `id` - The compositor SurfaceId for this target
    /// * `bundle` - The GPU surface bundle
    ///
    /// If this is the first target registered, it becomes the primary.
    pub fn register(&mut self, id: SurfaceId, bundle: SurfaceBundle) {
        if self.primary_id.is_none() {
            self.primary_id = Some(id);
        }
        self.targets.insert(id, bundle);
    }

    /// Unregister a render target.
    ///
    /// Returns the removed bundle if it existed.
    pub fn unregister(&mut self, id: SurfaceId) -> Option<SurfaceBundle> {
        let bundle = self.targets.remove(&id);
        if self.primary_id == Some(id) {
            // Pick a new primary if we removed the current one
            self.primary_id = self.targets.keys().next().copied();
        }
        bundle
    }

    /// Get a reference to a target's bundle.
    pub fn get(&self, id: SurfaceId) -> Option<&SurfaceBundle> {
        self.targets.get(&id)
    }

    /// Get a mutable reference to a target's bundle.
    pub fn get_mut(&mut self, id: SurfaceId) -> Option<&mut SurfaceBundle> {
        self.targets.get_mut(&id)
    }

    /// Get the primary (default) surface ID.
    pub fn primary_id(&self) -> Option<SurfaceId> {
        self.primary_id
    }

    /// Get the primary (default) surface bundle.
    pub fn primary(&self) -> Option<&SurfaceBundle> {
        self.primary_id.and_then(|id| self.targets.get(&id))
    }

    /// Get a mutable reference to the primary surface bundle.
    pub fn primary_mut(&mut self) -> Option<&mut SurfaceBundle> {
        self.primary_id.and_then(|id| self.targets.get_mut(&id))
    }

    /// Check if a target is registered.
    pub fn contains(&self, id: SurfaceId) -> bool {
        self.targets.contains_key(&id)
    }

    /// Get the number of registered targets.
    pub fn len(&self) -> usize {
        self.targets.len()
    }

    /// Check if the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }

    /// Iterate over all registered targets.
    pub fn iter(&self) -> impl Iterator<Item = (&SurfaceId, &SurfaceBundle)> {
        self.targets.iter()
    }

    /// Iterate mutably over all registered targets.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&SurfaceId, &mut SurfaceBundle)> {
        self.targets.iter_mut()
    }
}

impl Default for RenderTargetRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// RFC-HAL-081B: Acquired frame state for a single target.
///
/// Contains the surface texture acquired during compile phase.
/// One of these is produced per target during multi-surface compile.
#[derive(Debug)]
pub struct AcquiredTarget {
    /// The SurfaceId this frame is for.
    pub surface_id: SurfaceId,
    /// The acquired surface texture.
    pub surface_output: wgpu::SurfaceTexture,
    /// Physical size at acquisition time.
    pub physical_size: (u32, u32),
    /// Logical size at acquisition time.
    pub logical_size: (u32, u32),
    /// Scale factor at acquisition time.
    pub scale_factor: f32,
    /// RFC-HAL-081B: Offset into globals buffer for this target (bytes).
    /// Used for dynamic uniform binding during render.
    pub globals_offset: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_empty_initially() {
        let registry = RenderTargetRegistry::new();
        assert!(registry.is_empty());
        assert_eq!(registry.len(), 0);
        assert!(registry.primary_id().is_none());
    }

    #[test]
    fn test_registry_default() {
        let mut registry = RenderTargetRegistry::default();
        assert!(registry.is_empty());
        assert!(registry.primary().is_none());
        assert!(registry.primary_mut().is_none());
    }

    #[test]
    fn test_registry_no_primary_when_empty() {
        let registry = RenderTargetRegistry::new();
        assert!(registry.primary_id().is_none());
        assert!(registry.primary().is_none());
    }

    // Note: Full integration tests require GPU context and are in wgpu_renderer tests.
    // Tests requiring SurfaceId construction must be in compositor module due to
    // SurfaceId::new being pub(super). RenderTarget/SurfaceBundle creation requires
    // a real compositor and GPU context.
}
