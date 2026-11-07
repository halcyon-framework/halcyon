use crate::compositor::SurfaceId;
use crate::core::math::{RectF, Size};
use crate::renderer::custom_render_pass::{
    CustomRenderPresentationBinding, CustomRenderPresentationId,
};
use crate::renderer::pixel_coverage::{
    PhysicalExtent, PhysicalRect, PhysicalTargetMetrics, PixelCoverageError,
    physical_composition_coverage, physical_render_extent,
};
use std::collections::HashMap;
use thiserror::Error;

/// Target-dependent custom-render activity for one participant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomRenderActivity {
    Active {
        physical_render_extent: PhysicalExtent,
        physical_composition_coverage: PhysicalRect,
    },
    Inactive,
}

/// Immutable post-layout metrics supplied to an admitted custom-render participant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CustomRenderTargetMetrics {
    pub surface_id: SurfaceId,
    /// Canonical App attempt association; None for noncanonical preparation.
    pub app_frame_attempt: Option<crate::core::frame_realization::AppFrameAttemptId>,
    pub final_logical_rect: RectF,
    pub final_logical_viewport: RectF,
    pub target_logical_extent: Size,
    pub scale_factor: f32,
    pub target_physical_extent: PhysicalExtent,
    pub activity: CustomRenderActivity,
}

/// Participant-local result consumed by the retained-scene presentation gate.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CustomRenderPreparationOutcome {
    pub front_publication_changed: bool,
    presentation_binding: Option<CustomRenderPresentationBinding>,
}

impl CustomRenderPreparationOutcome {
    pub const fn new(front_publication_changed: bool) -> Self {
        Self {
            front_publication_changed,
            presentation_binding: None,
        }
    }

    pub const fn front_publication_changed() -> Self {
        Self::new(true)
    }

    pub const fn with_presentation_binding(
        front_publication_changed: bool,
        presentation_binding: CustomRenderPresentationBinding,
    ) -> Self {
        Self {
            front_publication_changed,
            presentation_binding: Some(presentation_binding),
        }
    }

    pub const fn presentation_binding(self) -> Option<CustomRenderPresentationBinding> {
        self.presentation_binding
    }

    pub(crate) fn merge(&mut self, other: Self) {
        self.front_publication_changed |= other.front_publication_changed;
    }
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CustomRenderPreparationError {
    #[error(transparent)]
    PixelCoverage(#[from] PixelCoverageError),
    #[error(
        "custom-render participant returned presentation identity {actual:?}, expected {expected:?}"
    )]
    PresentationIdentityMismatch {
        expected: CustomRenderPresentationId,
        actual: CustomRenderPresentationId,
    },
    #[error(
        "custom-render presentation {presentation_id:?} published more than once for target {surface_id:?}"
    )]
    DuplicatePresentationBinding {
        presentation_id: CustomRenderPresentationId,
        surface_id: SurfaceId,
    },
}

/// Renderer-owned target bindings for one application frame. Ordinary Image
/// metadata is CPU-only. HAL375's separate lease is private to Compile/Encode.
///
/// The table is cleared once before preparation, populated only from validated
/// participant outcomes, and read immutably during per-surface DrawPlan
/// materialization.
#[derive(Debug, Default)]
pub(crate) struct CustomRenderPresentationBindings {
    entries: HashMap<(CustomRenderPresentationId, SurfaceId), CustomRenderPresentationBinding>,
    spatial_hud: HashMap<
        (CustomRenderPresentationId, SurfaceId),
        std::sync::Arc<crate::three_d::spatial_hud::PreparedHud3D>,
    >,
}

impl CustomRenderPresentationBindings {
    pub(crate) fn begin_frame(&mut self) {
        self.entries.clear();
        self.spatial_hud.clear();
    }

    pub(crate) fn publish_spatial_hud(
        &mut self,
        id: CustomRenderPresentationId,
        surface: SurfaceId,
        hud: std::sync::Arc<crate::three_d::spatial_hud::PreparedHud3D>,
    ) {
        if self.entries.get(&(id, surface)).is_some_and(|binding| {
            binding.texture_id() == hud.texture_id && !binding.canonical_over_neutral()
        }) && hud.metrics.surface_id == surface
        {
            self.spatial_hud.insert((id, surface), hud);
        }
    }

    pub(crate) fn spatial_hud(
        &self,
        id: CustomRenderPresentationId,
        surface: SurfaceId,
    ) -> Option<&std::sync::Arc<crate::three_d::spatial_hud::PreparedHud3D>> {
        self.spatial_hud.get(&(id, surface))
    }

    pub(crate) fn publish_for_target(
        &mut self,
        surface_id: SurfaceId,
        expected: CustomRenderPresentationId,
        binding: CustomRenderPresentationBinding,
    ) -> Result<(), CustomRenderPreparationError> {
        let actual = binding.presentation_id();
        if actual != expected {
            return Err(CustomRenderPreparationError::PresentationIdentityMismatch {
                expected,
                actual,
            });
        }
        match self.entries.entry((expected, surface_id)) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(binding);
                Ok(())
            }
            std::collections::hash_map::Entry::Occupied(_) => {
                Err(CustomRenderPreparationError::DuplicatePresentationBinding {
                    presentation_id: expected,
                    surface_id,
                })
            }
        }
    }

    pub(crate) fn resolve(
        &self,
        presentation_id: CustomRenderPresentationId,
        surface_id: SurfaceId,
    ) -> Option<u64> {
        #[cfg(test)]
        audit::record_presentation_lookup();
        self.entries
            .get(&(presentation_id, surface_id))
            .map(|b| b.texture_id())
    }

    pub(crate) fn canonical_over_neutral(
        &self,
        id: CustomRenderPresentationId,
        surface: SurfaceId,
    ) -> bool {
        self.entries
            .get(&(id, surface))
            .is_some_and(|b| b.canonical_over_neutral())
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub(crate) fn capacity(&self) -> usize {
        self.entries.capacity()
    }
}

/// Opt-in GPU-cache/lifecycle callback invoked after final layout and before
/// paint. Implementing this trait does not admit a WidgetTree participant;
/// registration also requires an opaque SPEC-HAL-295A `CustomRenderAdmission`.
pub trait CustomRenderParticipant {
    fn prepare_custom_render(
        &mut self,
        metrics: &CustomRenderTargetMetrics,
    ) -> CustomRenderPreparationOutcome;
}

/// Renderer-owned immutable target authority captured once for an application frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CustomRenderTargetSnapshot {
    surface_id: SurfaceId,
    target: PhysicalTargetMetrics,
    app_frame_attempt: Option<crate::core::frame_realization::AppFrameAttemptId>,
}

impl CustomRenderTargetSnapshot {
    pub(crate) fn new(
        surface_id: SurfaceId,
        physical_extent: PhysicalExtent,
        scale_factor: f32,
    ) -> Result<Self, PixelCoverageError> {
        if !scale_factor.is_finite() || scale_factor <= 0.0 {
            return Err(PixelCoverageError::InvalidScaleFactor);
        }
        if physical_extent.is_empty() {
            return Err(PixelCoverageError::InvalidPhysicalTargetExtent);
        }
        let logical_extent = Size::new(
            physical_extent.width as f32 / scale_factor,
            physical_extent.height as f32 / scale_factor,
        );
        let target = PhysicalTargetMetrics::new(logical_extent, physical_extent, scale_factor)?;
        Ok(Self {
            surface_id,
            target,
            app_frame_attempt: None,
        })
    }

    pub(crate) fn with_app_frame_attempt(
        mut self,
        attempt: crate::core::frame_realization::AppFrameAttemptId,
    ) -> Self {
        self.app_frame_attempt = Some(attempt);
        self
    }

    pub(crate) const fn scale_factor(self) -> f32 {
        self.target.scale_factor()
    }

    pub(crate) fn metrics_for(
        self,
        final_logical_rect: RectF,
        final_logical_viewport: RectF,
    ) -> Result<CustomRenderTargetMetrics, PixelCoverageError> {
        #[cfg(test)]
        audit::record_metrics_snapshot();
        let render_extent = physical_render_extent(final_logical_rect.size(), self.target)?;
        let target_bounds = RectF::new(
            0.0,
            0.0,
            self.target.logical_extent().width,
            self.target.logical_extent().height,
        );
        let visible = final_logical_rect
            .intersection(&final_logical_viewport)
            .and_then(|rect| rect.intersection(&target_bounds));
        let coverage = match visible {
            Some(rect) => physical_composition_coverage(rect, self.target)?,
            None => None,
        };
        let activity = match (render_extent, coverage) {
            (Some(physical_render_extent), Some(physical_composition_coverage)) => {
                CustomRenderActivity::Active {
                    physical_render_extent,
                    physical_composition_coverage,
                }
            }
            _ => CustomRenderActivity::Inactive,
        };

        Ok(CustomRenderTargetMetrics {
            surface_id: self.surface_id,
            app_frame_attempt: self.app_frame_attempt,
            final_logical_rect,
            final_logical_viewport,
            target_logical_extent: self.target.logical_extent(),
            scale_factor: self.target.scale_factor(),
            target_physical_extent: self.target.physical_extent(),
            activity,
        })
    }
}

#[cfg(test)]
pub(crate) mod audit {
    use std::cell::Cell;

    thread_local! {
        static METRICS_SNAPSHOTS: Cell<usize> = const { Cell::new(0) };
        static PRESENTATION_LOOKUPS: Cell<usize> = const { Cell::new(0) };
    }

    pub(crate) fn reset() {
        METRICS_SNAPSHOTS.set(0);
        PRESENTATION_LOOKUPS.set(0);
    }

    pub(crate) fn record_metrics_snapshot() {
        METRICS_SNAPSHOTS.set(METRICS_SNAPSHOTS.get() + 1);
    }

    pub(crate) fn metrics_snapshots() -> usize {
        METRICS_SNAPSHOTS.get()
    }

    pub(crate) fn record_presentation_lookup() {
        PRESENTATION_LOOKUPS.set(PRESENTATION_LOOKUPS.get() + 1);
    }

    pub(crate) fn presentation_lookups() -> usize {
        PRESENTATION_LOOKUPS.get()
    }
}
