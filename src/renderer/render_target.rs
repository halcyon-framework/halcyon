//! SPEC-HAL-081B: Render Target Types for Multi-Surface Rendering
//!
//! Maps compositor identities to surface-backed targets or headless compile
//! metadata. The registry stores supplied execution facts and bookkeeping
//! reservations; configuration policy, native texture acquisition, and
//! presentation retain their existing renderer/App owners.
//!
//! # Invariants (Hardened)
//!
//! - INV-RT-001: Registry owns all SurfaceBundles; no external handles
//! - INV-RT-002: SurfaceId uniqueness - no duplicate registration (returns error)
//! - INV-RT-003: Unregister removes target atomically
//! - INV-RT-004: Resize only valid for registered, non-acquired targets
//! - INV-RT-005: Acquire returns RAII guard; target locked until guard dropped
//! - INV-RT-006: Double-acquire same target is error
//! - INV-RT-007: Release via guard Drop only (no manual release)
//! - INV-RT-008: Render only through acquired targets
//! - INV-RT-009: Unregister while acquired is error
//! - INV-RT-010: Registry iteration excludes acquired targets

use crate::compositor::SurfaceId;
use std::{cell::Cell, collections::HashMap};

/// Acquisition and target failures reported by the renderer.
///
/// [`SurfaceBundle::get_current_texture`] maps the native Timeout, Occluded,
/// Outdated, Lost, and Validation outcomes. The exported OutOfMemory and Other
/// categories remain available but are not produced by that adapter.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RendererSurfaceError {
    /// Native acquisition did not obtain the next frame before its timeout.
    #[error("A timeout was encountered while trying to acquire the next frame")]
    Timeout,

    /// The native surface changed and its swapchain configuration needs updating.
    #[error("The underlying surface has changed, and therefore the swap chain must be updated")]
    Outdated,

    /// The native swapchain was lost; recovery remains with the surface owner.
    #[error("The swap chain has been lost and needs to be recreated")]
    Lost,

    /// Insufficient memory for frame allocation; not emitted by the current bundle adapter.
    #[error("There is no more memory left to allocate a new frame")]
    OutOfMemory,

    /// Generic acquisition failure; not emitted by the current bundle adapter.
    #[error("Acquiring a texture failed with a generic error. Check error callbacks for more information")]
    Other,

    /// The native surface is occluded and no texture was returned.
    #[error("The surface is occluded")]
    Occluded,

    /// Native texture acquisition failed validation.
    #[error("Surface texture acquisition failed validation")]
    Validation,
}

// ============================================================================
// Error Types (INV-RT-002, INV-RT-004, INV-RT-006, INV-RT-009)
// ============================================================================

/// Typed errors for RenderTargetRegistry operations.
///
/// Each `surface_id` payload is the requested compositor/registry identity,
/// whether registered or missing, not a texture, window handle, or newly assigned ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderTargetError {
    /// INV-RT-002: Attempted to register a SurfaceId that already exists.
    DuplicateRegistration { surface_id: SurfaceId },

    /// Target not found in registry.
    NotRegistered { surface_id: SurfaceId },

    /// INV-RT-006: Target is already acquired (double-acquire).
    AlreadyAcquired { surface_id: SurfaceId },

    /// INV-RT-009: Cannot unregister while target is acquired.
    UnregisterWhileAcquired { surface_id: SurfaceId },

    /// INV-RT-004: Cannot resize while target is acquired.
    ResizeWhileAcquired { surface_id: SurfaceId },

    /// SPEC-HAL-024 E.5: observed extent is zero or differs from configured dimensions.
    InactiveTarget { surface_id: SurfaceId },

    /// Headless targets have no surface and cannot be acquired for presentation.
    HeadlessCannotAcquire { surface_id: SurfaceId },
}

impl std::fmt::Display for RenderTargetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RenderTargetError::DuplicateRegistration { surface_id } => {
                write!(f, "Duplicate registration for SurfaceId {:?}", surface_id)
            }
            RenderTargetError::NotRegistered { surface_id } => {
                write!(f, "SurfaceId {:?} not registered", surface_id)
            }
            RenderTargetError::AlreadyAcquired { surface_id } => {
                write!(f, "SurfaceId {:?} already acquired", surface_id)
            }
            RenderTargetError::UnregisterWhileAcquired { surface_id } => {
                write!(f, "Cannot unregister SurfaceId {:?} while acquired", surface_id)
            }
            RenderTargetError::ResizeWhileAcquired { surface_id } => {
                write!(f, "Cannot resize SurfaceId {:?} while acquired", surface_id)
            }
            RenderTargetError::HeadlessCannotAcquire { surface_id } => {
                write!(f, "Cannot acquire headless SurfaceId {:?}: no surface for presentation", surface_id)
            }
            RenderTargetError::InactiveTarget { surface_id } => {
                write!(f, "SurfaceId {:?} has no active configured extent", surface_id)
            }
        }
    }
}

impl std::error::Error for RenderTargetError {}

/// SPEC-HAL-081B: Render target keyed by compositor surface identity.
///
/// The public tuple field is the compositor's [`SurfaceId`]. Copying or
/// constructing this wrapper does not register or reserve a target, acquire a
/// texture, or transfer GPU resource ownership.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderTarget(pub SurfaceId);

impl RenderTarget {
    /// Wraps an existing compositor identity without registering or acquiring it.
    #[inline]
    pub fn from_surface(id: SurfaceId) -> Self {
        Self(id)
    }

    /// Returns the wrapped compositor identity.
    #[inline]
    pub fn surface_id(&self) -> SurfaceId {
        self.0
    }
}

/// SPEC-HAL-081B: Per-surface GPU state bundle.
///
/// Owns the supplied WGPU surface for a single target.
/// Multiple SurfaceBundles can coexist, sharing the same Device and Queue.
///
/// # Configuration Authority
///
/// The bundle stores no SurfaceConfiguration or configuration policy. The
/// renderer supplies that policy; [`Self::configure`] passes its input verbatim.
///
/// # Size Authority
///
/// The bundle stores no size or scale factor. The registry separately retains
/// provided configured/observed physical extents and per-target ratio facts for
/// execution. App/renderer owners supply those facts; storing them does not
/// discover native metrics or select size/scale policy.
pub struct SurfaceBundle {
    /// Owned WGPU surface; access remains subject to the existing acquisition owner.
    pub surface: wgpu::Surface<'static>,
}

impl SurfaceBundle {
    /// Stores the supplied surface without configuring it or acquiring a texture.
    ///
    /// # Arguments
    ///
    /// * `surface` - The WGPU surface
    pub fn new(surface: wgpu::Surface<'static>) -> Self {
        Self { surface }
    }

    /// Configure the surface with the provided configuration.
    ///
    /// The registry applies configurations verbatim. The renderer is the
    /// single authority for swapchain policy; this method just executes.
    ///
    /// # Arguments
    ///
    /// * `device` - GPU device (shared)
    /// * `config` - Surface configuration (renderer-provided)
    pub fn configure(&self, device: &wgpu::Device, config: &wgpu::SurfaceConfiguration) {
        self.surface.configure(device, config);
    }

    /// Delegates native texture acquisition to the supplied WGPU surface.
    ///
    /// Both Success and Suboptimal return their texture. Timeout, Occluded,
    /// Outdated, Lost, and Validation map to [`RendererSurfaceError`]; this
    /// adapter does not produce its OutOfMemory or Other variants. No registry
    /// reservation, configure, retry, or presentation occurs in this method.
    pub fn get_current_texture(&self) -> Result<wgpu::SurfaceTexture, RendererSurfaceError> {
        use wgpu::CurrentSurfaceTexture;
        match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(texture) | CurrentSurfaceTexture::Suboptimal(texture) => Ok(texture),
            CurrentSurfaceTexture::Timeout => Err(RendererSurfaceError::Timeout),
            CurrentSurfaceTexture::Occluded => Err(RendererSurfaceError::Occluded),
            CurrentSurfaceTexture::Outdated => Err(RendererSurfaceError::Outdated),
            CurrentSurfaceTexture::Lost => Err(RendererSurfaceError::Lost),
            CurrentSurfaceTexture::Validation => Err(RendererSurfaceError::Validation),
        }
    }
}

// ============================================================================
// Registry Entry (per-target state)
// ============================================================================

/// Per-target entry in the registry.
///
/// Stores surface/headless backing, a per-entry reservation, supplied size
/// facts, and a per-target ratio. These facts do not establish native visibility,
/// texture readiness, or configuration policy.
pub(crate) struct RenderTargetEntry {
    /// Surface or headless backing.
    kind: RenderTargetKind,

    /// Registry reservation flag, not proof of an outstanding native texture.
    /// Cell permits normal guard Drop to release this bookkeeping reservation.
    acquired: Cell<bool>,

    /// INV-SCISSOR-001: Supplied initial configuration extent or last configure dimensions.
    /// Stored as physical `(width, height)` pixels for either backing, including
    /// headless metadata. After registration, configure is its only writer.
    pub(crate) configured_size_px: Cell<(u32, u32)>,

    /// Current App-observed extent, including zero-area inactivity. This does not
    /// overwrite the stored configuration or change compositor visibility.
    observed_size_px: Cell<(u32, u32)>,

    /// INV-SCALE-001: Provided per-target scale ratio, stored without a native query.
    /// Cell permits the existing checked metadata update; targets may differ.
    scale_factor: Cell<f32>,
}

impl RenderTargetEntry {
    fn new(bundle: SurfaceBundle, initial_size: (u32, u32), scale_factor: f32) -> Self {
        Self {
            kind:               RenderTargetKind::Surface(bundle),
            acquired:           Cell::new(false),
            configured_size_px: Cell::new(initial_size),
            observed_size_px:   Cell::new(initial_size),
            scale_factor:       Cell::new(scale_factor),
        }
    }

    fn new_headless(initial_size: (u32, u32), scale_factor: f32) -> Self {
        Self {
            kind:               RenderTargetKind::Headless,
            acquired:           Cell::new(false),
            configured_size_px: Cell::new(initial_size),
            observed_size_px:   Cell::new(initial_size),
            scale_factor:       Cell::new(scale_factor),
        }
    }
}

/// Render target backing: either a real surface or headless (compile-phase only).
pub(crate) enum RenderTargetKind {
    /// Surface-backed target for windowed rendering.
    Surface(SurfaceBundle),

    /// Headless target (compile-phase queries only, no surface for presentation).
    Headless,
}

/// SPEC-HAL-081B: Registry of render targets (hardened).
///
/// Maps compositor SurfaceIds to surface-backed entries or headless metadata.
/// Registration and bookkeeping acquisition do not acquire a native texture.
///
/// # Invariants (Hardened)
///
/// - INV-RT-001: Registry owns all SurfaceBundles; no external handles
/// - INV-RT-002: SurfaceId uniqueness enforced (no duplicates)
/// - INV-RT-005: Acquire returns RAII guard
/// - INV-RT-010: Iteration excludes acquired targets
///
/// # State Model
///
/// Reservation state is per-target, not global. Configured/observed extents and
/// scale ratios are supplied execution facts, not native discovery or policy.
/// [`Self::iter`] and [`Self::iter_mut`] expose unreserved surface-backed entries;
/// [`Self::iter_all`] is a distinct read-only inventory including reservations.
/// None of these views grants permission to bypass the existing acquisition path.
/// [`Default`] creates the same empty registry as [`Self::new`].
pub struct RenderTargetRegistry {
    /// Map from SurfaceId to RenderTargetEntry (unified: surface-backed or headless).
    targets: HashMap<SurfaceId, RenderTargetEntry>,
}

impl RenderTargetRegistry {
    /// Creates an empty registry without surfaces or target reservations.
    pub fn new() -> Self {
        Self { targets: HashMap::new() }
    }

    /// INV-RT-002: Register a new render target.
    ///
    /// # Arguments
    ///
    /// * `id` - The compositor SurfaceId for this target
    /// * `bundle` - The GPU surface bundle
    /// * `configured_size` - Provided initial physical `(width, height)` configuration extent
    /// * `scale_factor` - INV-SCALE-001: Provided per-target scale ratio
    ///
    /// Both size facts start at `configured_size`. This stores the bundle and
    /// supplied metadata without configuring its surface or acquiring a texture.
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Target registered successfully
    /// * `Err(DuplicateRegistration)` - SurfaceId already registered
    pub fn register(&mut self, id: SurfaceId, bundle: SurfaceBundle, configured_size: (u32, u32), scale_factor: f32) -> Result<(), RenderTargetError> {
        if self.targets.contains_key(&id) {
            return Err(RenderTargetError::DuplicateRegistration { surface_id: id });
        }

        self.targets.insert(id, RenderTargetEntry::new(bundle, configured_size, scale_factor));

        Ok(())
    }

    /// Registers metadata-only backing for compile-phase queries, without a native surface.
    ///
    /// Both configured/observed size facts start at the supplied physical extent;
    /// the provided scale ratio is stored unchanged. Registration acquires no
    /// texture. Headless targets cannot be acquired for presentation.
    ///
    /// Returns [`RenderTargetError::DuplicateRegistration`] if `id` is registered.
    pub fn register_headless(&mut self, id: SurfaceId, configured_size: (u32, u32), scale_factor: f32) -> Result<(), RenderTargetError> {
        if self.targets.contains_key(&id) {
            return Err(RenderTargetError::DuplicateRegistration { surface_id: id });
        }

        self.targets.insert(id, RenderTargetEntry::new_headless(configured_size, scale_factor));

        Ok(())
    }

    /// INV-RT-003/009: Unregister a render target.
    ///
    /// # Returns
    ///
    /// * `Ok(Some(bundle))` - Surface target removed, bundle returned
    /// * `Ok(None)` - Headless target removed (no bundle to return)
    /// * `Err(NotRegistered)` - SurfaceId not found
    /// * `Err(UnregisterWhileAcquired)` - Target is currently acquired
    pub fn unregister(&mut self, id: SurfaceId) -> Result<Option<SurfaceBundle>, RenderTargetError> {
        // Check registration and acquired state in one lookup
        let is_acquired = match self.targets.get(&id) {
            None => return Err(RenderTargetError::NotRegistered { surface_id: id }),
            Some(entry) => entry.acquired.get(),
        };

        // INV-RT-009: Error if acquired
        if is_acquired {
            return Err(RenderTargetError::UnregisterWhileAcquired { surface_id: id });
        }

        // Remove atomically (INV-RT-003) - entry exists, not acquired
        let entry = self.targets.remove(&id).expect("entry exists");

        match entry.kind {
            RenderTargetKind::Surface(bundle) => Ok(Some(bundle)),
            RenderTargetKind::Headless => Ok(None),
        }
    }

    /// INV-RT-004: Configure a registered render target.
    ///
    /// The registry applies configurations verbatim. The renderer is the
    /// single authority for swapchain policy.
    ///
    /// INV-SCISSOR-001: Stores config dimensions in both configured and observed
    /// size cells before the optional native call. This is the only configured-size
    /// writer after registration. Surface-backed entries then receive the supplied
    /// config verbatim; headless entries update metadata only.
    ///
    /// Metadata is not rolled back if native configuration fails. No scale update,
    /// extra validation, application wake, or atomic native-success guarantee is added.
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Metadata updated and any surface configure call returned
    /// * `Err(NotRegistered)` - SurfaceId not found
    /// * `Err(ResizeWhileAcquired)` - Target is currently acquired
    pub fn configure(&self, id: SurfaceId, device: &wgpu::Device, config: &wgpu::SurfaceConfiguration) -> Result<(), RenderTargetError> {
        let entry = self.targets.get(&id).ok_or(RenderTargetError::NotRegistered { surface_id: id })?;

        // INV-RT-004: Check if acquired
        if entry.acquired.get() {
            return Err(RenderTargetError::ResizeWhileAcquired { surface_id: id });
        }

        // INV-SCISSOR-001: Store execution extents before the optional native apply.
        // Headless entries receive the same metadata update without a surface call.
        entry.configured_size_px.set((config.width, config.height));
        entry.observed_size_px.set((config.width, config.height));

        if let RenderTargetKind::Surface(bundle) = &entry.kind {
            bundle.configure(device, config);
        }

        Ok(())
    }

    /// Stores the supplied current observed physical extent, including zero.
    ///
    /// Does not configure a surface, overwrite configured dimensions, change
    /// compositor visibility, or schedule work. Returns NotRegistered when
    /// missing, then ResizeWhileAcquired if the entry is reserved.
    pub(crate) fn observe_size_px(&self, id: SurfaceId, size: (u32, u32)) -> Result<(), RenderTargetError> {
        let entry = self.targets.get(&id).ok_or(RenderTargetError::NotRegistered { surface_id: id })?;

        if entry.acquired.get() {
            return Err(RenderTargetError::ResizeWhileAcquired { surface_id: id });
        }

        entry.observed_size_px.set(size);

        Ok(())
    }

    /// Tests registration and a nonzero observed extent equal to configured dimensions.
    ///
    /// Returns false when missing or mismatched/zero. This does not inspect
    /// native visibility, backing kind, reservation state, or queue readiness.
    pub(crate) fn has_active_extent(&self, id: SurfaceId) -> bool {
        self.targets.get(&id).is_some_and(|entry| {
            let size = entry.observed_size_px.get();
            size.0 > 0 && size.1 > 0 && size == entry.configured_size_px.get()
        })
    }

    /// INV-RT-005/006: Reserves a surface-backed entry for the existing render path.
    ///
    /// Returns a guard whose normal Drop releases the registry reservation.
    /// This does not acquire a native texture, configure/resize the surface, or
    /// present output; native acquisition is a later guard method. The observed
    /// extent must be nonzero and exactly equal the stored configured extent.
    ///
    /// # Returns
    ///
    /// * `Ok(guard)` - Entry reserved, guard provides access
    ///
    /// Failures are checked in this order:
    /// * `Err(NotRegistered)` - SurfaceId not found
    /// * `Err(HeadlessCannotAcquire)` - Entry has no presentation surface
    /// * `Err(AlreadyAcquired)` - Entry is already reserved (double-acquire)
    /// * `Err(InactiveTarget)` - Observed extent is zero or differs from configuration
    pub fn acquire(&self, id: SurfaceId) -> Result<AcquiredTargetGuard<'_>, RenderTargetError> {
        let entry = self.targets.get(&id).ok_or(RenderTargetError::NotRegistered { surface_id: id })?;

        // Headless targets have no surface — acquisition is structurally invalid.
        if matches!(entry.kind, RenderTargetKind::Headless) {
            return Err(RenderTargetError::HeadlessCannotAcquire { surface_id: id });
        }

        // INV-RT-006: Check for double-acquire
        if entry.acquired.get() {
            return Err(RenderTargetError::AlreadyAcquired { surface_id: id });
        }

        // SPEC-HAL-024 E.5: Require a nonzero current extent matching configuration.
        if !self.has_active_extent(id) {
            return Err(RenderTargetError::InactiveTarget { surface_id: id });
        }

        // Mark as acquired
        entry.acquired.set(true);

        Ok(AcquiredTargetGuard {
            registry:   self,
            surface_id: id,
        })
    }

    /// INV-RT-007: Release a target (internal, called by guard Drop).
    fn release(&self, id: SurfaceId) {
        let entry = self.targets.get(&id).expect("INV-RT-007: release on missing target");
        entry.acquired.set(false);
    }

    /// INV-SCISSOR-001: Reads stored physical configuration dimensions for either backing.
    ///
    /// Returns the provided initial extent or last configure dimensions as an
    /// execution/scissor fact. Headless entries retain metadata without a native
    /// Surface::configure call. This does not query the current observed extent.
    ///
    /// # Returns
    ///
    /// * `Some((width, height))` - The configured physical size
    /// * `None` - Surface not registered
    pub fn configured_size_px(&self, id: SurfaceId) -> Option<(u32, u32)> {
        self.targets.get(&id).map(|e| e.configured_size_px.get())
    }

    /// INV-SCALE-001: Reads the stored per-target scale ratio for either backing.
    ///
    /// This is provided data, not a native DPI query or a validation result.
    ///
    /// # Returns
    ///
    /// * `Some(scale_factor)` - The per-target scale factor
    /// * `None` - Surface not registered
    pub fn scale_factor(&self, id: SurfaceId) -> Option<f32> {
        self.targets.get(&id).map(|e| e.scale_factor.get())
    }

    /// INV-SCALE-001: Set the per-target scale factor for a surface.
    ///
    /// Stores the supplied ratio for either backing without validation, native
    /// DPI lookup, surface configuration, or scheduling.
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Scale factor updated successfully
    /// * `Err(NotRegistered)` - SurfaceId not found
    /// * `Err(ResizeWhileAcquired)` - Target is currently acquired (INV-RT-004)
    pub fn set_scale_factor(&self, id: SurfaceId, scale: f32) -> Result<(), RenderTargetError> {
        let entry = self.targets.get(&id).ok_or(RenderTargetError::NotRegistered { surface_id: id })?;

        // INV-RT-004: Check if acquired (same guard as resize)
        if entry.acquired.get() {
            return Err(RenderTargetError::ResizeWhileAcquired { surface_id: id });
        }

        entry.scale_factor.set(scale);

        Ok(())
    }

    /// Check if a target is currently acquired (debug-only).
    ///
    /// This is a diagnostic helper for debug assertions only.
    /// Production code should not query acquisition state; the ownership
    /// model enforces correctness via RAII guards.
    /// Missing entries return false; headless registrations remain unacquired.
    #[cfg(debug_assertions)]
    pub fn is_acquired(&self, id: SurfaceId) -> bool {
        self.targets.get(&id).map(|e| e.acquired.get()).unwrap_or(false)
    }

    /// Get a reference to a target's bundle (debug-only).
    ///
    /// This is a diagnostic helper for debug assertions only.
    /// Production code should use `acquire()` which returns an RAII guard
    /// and properly enforces the ownership model.
    /// Returns None for missing or headless entries. This lookup reserves nothing.
    #[cfg(debug_assertions)]
    pub fn get(&self, id: SurfaceId) -> Option<&SurfaceBundle> {
        self.targets.get(&id).and_then(|e| match &e.kind {
            RenderTargetKind::Surface(bundle) => Some(bundle),
            RenderTargetKind::Headless => None,
        })
    }

    /// Get a mutable reference to a target's bundle (debug-only).
    ///
    /// This is a diagnostic helper for debug assertions only.
    /// Production code should use `acquire()` which returns an RAII guard
    /// and properly enforces the ownership model.
    /// Returns None for missing or headless entries; it does not reserve a target.
    #[cfg(debug_assertions)]
    pub fn get_mut(&mut self, id: SurfaceId) -> Option<&mut SurfaceBundle> {
        self.targets.get_mut(&id).and_then(|e| match &mut e.kind {
            RenderTargetKind::Surface(bundle) => Some(bundle),
            RenderTargetKind::Headless => None,
        })
    }

    /// Check if a target is registered (debug-only).
    ///
    /// This is a diagnostic helper for debug assertions only.
    /// Production code should not query registration state; use `acquire()`
    /// which returns an error if the target is not registered.
    /// Includes headless registrations and returns false for a missing ID.
    #[cfg(debug_assertions)]
    pub fn contains(&self, id: SurfaceId) -> bool {
        self.targets.contains_key(&id)
    }

    /// Get the number of registered targets (debug-only).
    ///
    /// This is a diagnostic helper for debug assertions only.
    /// Production code should not reason about registry cardinality.
    /// Counts both backings, including any reserved surface-backed entries.
    #[cfg(debug_assertions)]
    pub fn len(&self) -> usize {
        self.targets.len()
    }

    /// Check if the registry is empty (debug-only).
    ///
    /// This is a diagnostic helper for debug assertions only.
    /// Production code should not reason about registry cardinality.
    /// True means neither surface-backed nor headless entries are registered.
    #[cfg(debug_assertions)]
    pub fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }

    /// INV-RT-010: Iterates over unreserved surface-backed targets.
    ///
    /// Acquired and headless entries are skipped. HashMap iteration order is
    /// unspecified; this view does not acquire targets or authorize rendering.
    pub fn iter(&self) -> impl Iterator<Item = (&SurfaceId, &SurfaceBundle)> {
        self.targets.iter().filter(|(_, e)| !e.acquired.get()).filter_map(|(id, e)| match &e.kind {
            RenderTargetKind::Surface(bundle) => Some((id, bundle)),
            RenderTargetKind::Headless => None,
        })
    }

    /// Read-only inventory of surface-backed targets, including acquired entries.
    ///
    /// Headless entries are still skipped, and HashMap order is unspecified.
    /// This inventory neither reserves entries nor grants rendering/acquisition
    /// authority outside the existing guard path.
    pub fn iter_all(&self) -> impl Iterator<Item = (&SurfaceId, &SurfaceBundle)> {
        self.targets.iter().filter_map(|(id, e)| match &e.kind {
            RenderTargetKind::Surface(bundle) => Some((id, bundle)),
            RenderTargetKind::Headless => None,
        })
    }

    /// Iterates mutably over unreserved surface-backed bundles.
    ///
    /// Acquired and headless entries are skipped. HashMap order is unspecified;
    /// the view does not replace the existing render acquisition owner.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&SurfaceId, &mut SurfaceBundle)> {
        self.targets
            .iter_mut()
            .filter(|(_, e)| !e.acquired.get())
            .filter_map(|(id, e)| match &mut e.kind {
                RenderTargetKind::Surface(bundle) => Some((id, bundle)),
                RenderTargetKind::Headless => None,
            })
    }
}

// ============================================================================
// RAII Guard (INV-RT-005, INV-RT-007)
// ============================================================================

/// INV-RT-005/007: RAII guard for an acquired render target.
///
/// Provides access to the reserved surface-backed entry. Normal Drop releases
/// only the registry reservation; it does not present output or own/drop a
/// native texture returned by [`Self::get_current_texture`].
///
/// # Invariants
///
/// - INV-RT-007: Release happens ONLY via Drop (no manual release API)
/// - Its registry borrow prevents structural removal, not all interior metadata mutation
pub struct AcquiredTargetGuard<'a> {
    registry:   &'a RenderTargetRegistry,
    surface_id: SurfaceId,
}

impl<'a> AcquiredTargetGuard<'a> {
    /// Returns the compositor identity of the reserved target.
    pub fn surface_id(&self) -> SurfaceId {
        self.surface_id
    }

    /// Returns the registry-owned surface-backed bundle for this reservation.
    pub fn bundle(&self) -> &SurfaceBundle {
        // SAFETY: We verified the target exists in acquire(), and we hold a reference
        // to the registry preventing removal.
        let entry = self.registry.targets.get(&self.surface_id).expect("INV-RT-005: acquired target must exist");

        match &entry.kind {
            RenderTargetKind::Surface(bundle) => bundle,
            RenderTargetKind::Headless => unreachable!("headless targets cannot be acquired"),
        }
    }

    /// Delegates native texture acquisition to the reserved bundle's adapter.
    ///
    /// INV-RT-008: Native rendering retains the existing acquired-target path.
    /// Returns its texture/error without configuring or presenting the surface.
    /// The caller owns the returned texture independently of this guard's Drop.
    pub fn get_current_texture(&self) -> Result<wgpu::SurfaceTexture, RendererSurfaceError> {
        self.bundle().get_current_texture()
    }
}

impl Drop for AcquiredTargetGuard<'_> {
    fn drop(&mut self) {
        // INV-RT-007: Release via Drop only
        self.registry.release(self.surface_id);
    }
}

impl Default for RenderTargetRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// SPEC-HAL-081B: Neutral target descriptor for compiled plans.
///
/// Contains provided execution metadata, not a texture, acquisition state, GPU
/// resources, or ownership/scheduling policy. Registry reservation and native
/// texture acquisition remain separate execution operations.
///
/// Dimensions, ratio, and byte offsets are stored as supplied; this record
/// neither validates them nor selects native DPI or buffer-alignment policy.
#[derive(Debug, Clone)]
pub struct TargetDescriptor {
    /// Compositor identity referenced by this target's compiled metadata.
    pub surface_id: SurfaceId,

    /// Provided physical `(width, height)` in pixels.
    pub physical_size: (u32, u32),

    /// Provided logical `(width, height)`; no conversion is performed by this record.
    pub logical_size: (f32, f32),

    /// Provided per-target scale ratio, not a native query or validation result.
    pub scale_factor: f32,

    /// Byte offset of this target's globals for dynamic uniform binding during render.
    pub globals_offset: u32,

    /// SPEC-HAL-081B: Byte offset of this target's data in the path-clips buffer.
    pub path_clips_offset: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    // ========================================================================
    // Basic Registry Tests (debug-only, use len/is_empty)
    // ========================================================================

    #[test]
    #[cfg(debug_assertions)]
    fn test_registry_empty_initially() {
        let registry = RenderTargetRegistry::new();
        assert!(registry.is_empty());
        assert_eq!(registry.len(), 0);
    }

    #[test]
    #[cfg(debug_assertions)]
    fn test_registry_default() {
        let registry = RenderTargetRegistry::default();
        assert!(registry.is_empty());
    }

    // ========================================================================
    // Error Type Tests
    // ========================================================================

    #[test]
    fn test_error_display() {
        use crate::compositor::SurfaceId;

        // Create a test SurfaceId using the test-only helper
        let id = SurfaceId::test_id(42);

        let err = RenderTargetError::DuplicateRegistration { surface_id: id };
        assert!(err.to_string().contains("Duplicate registration"));
        assert!(err.to_string().contains("42"));

        let err = RenderTargetError::NotRegistered { surface_id: id };
        assert!(err.to_string().contains("not registered"));

        let err = RenderTargetError::AlreadyAcquired { surface_id: id };
        assert!(err.to_string().contains("already acquired"));

        let err = RenderTargetError::UnregisterWhileAcquired { surface_id: id };
        assert!(err.to_string().contains("Cannot unregister"));

        let err = RenderTargetError::ResizeWhileAcquired { surface_id: id };
        assert!(err.to_string().contains("Cannot resize"));

        let err = RenderTargetError::HeadlessCannotAcquire { surface_id: id };
        assert!(err.to_string().contains("Cannot acquire headless"));
    }

    #[test]
    fn test_error_is_error_trait() {
        fn assert_error<T: std::error::Error>() {}
        assert_error::<RenderTargetError>();
    }

    // ========================================================================
    // Lifecycle Tests (require GPU context - documented behavior only)
    // ========================================================================
    //
    // The following invariants are tested at compile-time via the type system:
    //
    // - INV-RT-001: Registry owns SurfaceBundles (no Clone on SurfaceBundle)
    // - INV-RT-007: Release via Drop only (no public release method)
    //
    // The following invariants require GPU context for full integration testing
    // and are verified in wgpu_renderer integration tests:
    //
    // - INV-RT-002: Duplicate registration returns error
    // - INV-RT-003: Unregister removes atomically
    // - INV-RT-004: Resize requires non-acquired state
    // - INV-RT-005: Acquire returns RAII guard
    // - INV-RT-006: Double-acquire returns error
    // - INV-RT-009: Unregister while acquired returns error
    // - INV-RT-010: Iteration excludes acquired targets

    #[test]
    fn test_acquire_not_registered() {
        use crate::compositor::SurfaceId;

        let registry = RenderTargetRegistry::new();
        let id = SurfaceId::test_id(1);

        let result = registry.acquire(id);
        assert!(matches!(result, Err(RenderTargetError::NotRegistered { .. })));
    }

    #[test]
    fn test_unregister_not_registered() {
        use crate::compositor::SurfaceId;

        let mut registry = RenderTargetRegistry::new();
        let id = SurfaceId::test_id(1);

        let result = registry.unregister(id);
        assert!(matches!(result, Err(RenderTargetError::NotRegistered { .. })));
    }

    #[test]
    #[cfg(debug_assertions)]
    fn test_is_acquired_false_when_not_registered() {
        use crate::compositor::SurfaceId;

        let registry = RenderTargetRegistry::new();
        let id = SurfaceId::test_id(1);

        assert!(!registry.is_acquired(id));
    }

    #[test]
    fn test_headless_cannot_acquire() {
        use crate::compositor::SurfaceId;

        let mut registry = RenderTargetRegistry::new();
        let id = SurfaceId::test_id(99);
        registry.register_headless(id, (100, 100), 1.0).unwrap();

        let result = registry.acquire(id);
        assert!(matches!(result, Err(RenderTargetError::HeadlessCannotAcquire { .. })));
    }

    #[test]
    fn test_headless_unregister_returns_none() {
        use crate::compositor::SurfaceId;

        let mut registry = RenderTargetRegistry::new();
        let id = SurfaceId::test_id(99);
        registry.register_headless(id, (100, 100), 1.0).unwrap();

        let result = registry.unregister(id);
        assert!(matches!(result, Ok(None)));
    }

    // Note: Full integration tests require GPU context and are in wgpu_renderer tests.
    // Tests requiring SurfaceBundle creation must use a real GPU context.
    //
    // Lifecycle invariants that require GPU context:
    // - register() + unregister() roundtrip
    // - register() duplicate detection (INV-RT-002)
    // - acquire() + guard drop release (INV-RT-005, INV-RT-007)
    // - acquire() double-acquire detection (INV-RT-006)
    // - unregister() while acquired (INV-RT-009)
    // - resize() while acquired (INV-RT-004)
    // - iter() excludes acquired (INV-RT-010)
}
