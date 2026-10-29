use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use thiserror::Error;

use crate::compositor::SurfaceId;
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT};
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::renderer::wgpu_renderer::GpuDeviceFailure;
use crate::renderer::{
    CustomRenderActivity, CustomRenderAdmission, CustomRenderParticipant, CustomRenderPass,
    CustomRenderPassError, CustomRenderPreparationOutcome, CustomRenderTargetMetrics,
    PhysicalExtent, PhysicalRect,
};
use crate::utils::id::WidgetInternalId;

#[cfg(test)]
use super::audit;
#[cfg(feature = "render-audit")]
use super::cadence_audit;
use super::context::{TargetBudgetLease3D, ViewLease3D};
use super::raster::{
    DEPTH_FORMAT, HeadlessRaster3DError, PreparedRaster3D, Viewport3DRasterTarget,
    prepare_viewport_snapshot_raster, validate_viewport_raster_target,
};
use super::transfer::FlatViewport3DWriterAuthority;
use super::{
    CommittedDomain3, Context3D, Context3DError, DomainAssociation3Error, DomainFrame3,
    DomainFrame3Error, DomainRay3, LocalDomainId3, Math3DError, ModelRevision, ModelState,
    ModelStateError, PolicyBudget3D, Ray3, RenderSnapshot, RenderSnapshot3DError,
    StructuralRevision, ViewDescriptor3, WorldPoint3,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Viewport3DViewRevision(u64);

impl Viewport3DViewRevision {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u64 {
        self.0
    }

    pub fn checked_next(self) -> Result<Self, Viewport3DError> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or(Viewport3DError::ViewRevisionExhausted { revision: self })
    }
}

impl fmt::Display for Viewport3DViewRevision {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Viewport3DRequestSerial(u64);

impl Viewport3DRequestSerial {
    pub const fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Display for Viewport3DRequestSerial {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SampleCount3D(u32);

impl SampleCount3D {
    pub const ONE: Self = Self(1);
    pub const FOUR: Self = Self(4);

    pub fn try_new(value: u32) -> Result<Self, Viewport3DError> {
        match value {
            1 => Ok(Self::ONE),
            4 => Ok(Self::FOUR),
            requested => Err(Viewport3DError::UnsupportedSampleCount { requested }),
        }
    }

    pub const fn value(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport3DTargetCompatibilityKey {
    participant_identity: u64,
    context_identity: usize,
    surface_id: SurfaceId,
    physical_render_extent: PhysicalExtent,
    color_format: wgpu::TextureFormat,
    sample_count: SampleCount3D,
}

impl Viewport3DTargetCompatibilityKey {
    pub const fn surface_id(self) -> SurfaceId {
        self.surface_id
    }

    pub const fn physical_render_extent(self) -> PhysicalExtent {
        self.physical_render_extent
    }

    pub const fn color_format(self) -> wgpu::TextureFormat {
        self.color_format
    }

    pub const fn sample_count(self) -> SampleCount3D {
        self.sample_count
    }
}

#[derive(Debug, Clone)]
pub struct Viewport3DTuple {
    request_serial: Viewport3DRequestSerial,
    target_key: Viewport3DTargetCompatibilityKey,
    view_revision: Viewport3DViewRevision,
    view: ViewDescriptor3,
    snapshot: RenderSnapshot,
    model: ModelState,
    request_kind: Viewport3DRequestKind,
}

impl Viewport3DTuple {
    pub const fn request_serial(&self) -> Viewport3DRequestSerial {
        self.request_serial
    }

    pub const fn target_key(&self) -> Viewport3DTargetCompatibilityKey {
        self.target_key
    }

    pub const fn view_revision(&self) -> Viewport3DViewRevision {
        self.view_revision
    }

    pub const fn view(&self) -> ViewDescriptor3 {
        self.view
    }

    pub fn snapshot(&self) -> &RenderSnapshot {
        &self.snapshot
    }

    pub fn model_revision(&self) -> ModelRevision {
        self.model.revision()
    }

    pub fn structural_revision(&self) -> StructuralRevision {
        self.snapshot.structural_revision()
    }

    pub fn model(&self) -> &ModelState {
        &self.model
    }

    pub const fn sample_count(&self) -> SampleCount3D {
        self.target_key.sample_count
    }

    pub fn domain_frame(&self) -> Option<&DomainFrame3> {
        self.request_kind.domain_frame()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewport3DLifecycleState {
    Uninitialized,
    Inactive,
    ReadyWithoutCommit,
    Committed,
    FailedWithLastGood,
    IncompatibleTarget,
    Retired,
    TerminalDeviceFailure,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Viewport3DFailure {
    request_serial: Viewport3DRequestSerial,
    error: Viewport3DError,
}

impl Viewport3DFailure {
    pub const fn request_serial(&self) -> Viewport3DRequestSerial {
        self.request_serial
    }

    pub const fn error(&self) -> &Viewport3DError {
        &self.error
    }
}

#[derive(Debug, Clone)]
pub struct Viewport3DStatus {
    state: Viewport3DLifecycleState,
    requested: Option<Viewport3DTuple>,
    committed: Option<Viewport3DTuple>,
    failure: Option<Viewport3DFailure>,
    device_failure: Option<GpuDeviceFailure>,
}

impl Viewport3DStatus {
    fn uninitialized() -> Self {
        Self {
            state: Viewport3DLifecycleState::Uninitialized,
            requested: None,
            committed: None,
            failure: None,
            device_failure: None,
        }
    }

    pub const fn state(&self) -> Viewport3DLifecycleState {
        self.state
    }

    pub const fn requested(&self) -> Option<&Viewport3DTuple> {
        self.requested.as_ref()
    }

    pub const fn committed(&self) -> Option<&Viewport3DTuple> {
        self.committed.as_ref()
    }

    pub const fn failure(&self) -> Option<&Viewport3DFailure> {
        self.failure.as_ref()
    }

    pub const fn device_failure(&self) -> Option<&GpuDeviceFailure> {
        self.device_failure.as_ref()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Viewport3DTargetStatus<'a> {
    surface_id: SurfaceId,
    metrics: Option<CustomRenderTargetMetrics>,
    status: &'a Viewport3DStatus,
}

impl<'a> Viewport3DTargetStatus<'a> {
    pub const fn surface_id(self) -> SurfaceId {
        self.surface_id
    }

    pub const fn metrics(self) -> Option<CustomRenderTargetMetrics> {
        self.metrics
    }

    pub const fn status(self) -> &'a Viewport3DStatus {
        self.status
    }

    /// Constructs a mechanical ray only from this target's active compatible
    /// committed view and physical render extent. It performs no scene traversal
    /// or semantic picking.
    pub fn committed_ray(self, u: f64, v: f64) -> Result<Option<Ray3>, Math3DError> {
        let Some((committed, physical_render_extent)) = self.active_committed_tuple() else {
            return Ok(None);
        };
        committed
            .view()
            .ray_for_committed_extent(
                physical_render_extent.width,
                physical_render_extent.height,
                u,
                v,
            )
            .map(Some)
    }

    pub fn committed_domain(self, domain_id: LocalDomainId3) -> Option<CommittedDomain3> {
        #[cfg(test)]
        audit::record_domain_association_lookup();
        let (committed, _) = self.active_committed_tuple()?;
        let frame = committed.domain_frame()?;
        let domain_index = frame
            .states()
            .iter()
            .position(|state| state.domain_id() == domain_id)?;
        Some(CommittedDomain3::new(
            committed.target_key(),
            committed.request_serial(),
            committed.view_revision(),
            frame.clone(),
            domain_index,
        ))
    }

    pub fn committed_domain_ray(
        self,
        domain_id: LocalDomainId3,
        u: f64,
        v: f64,
    ) -> Result<Option<(CommittedDomain3, DomainRay3)>, DomainAssociation3Error> {
        let Some(association) = self.committed_domain(domain_id) else {
            return Ok(None);
        };
        let Some(world_ray) = self.committed_ray(u, v)? else {
            return Ok(None);
        };
        let domain_ray = association.to_domain_ray(world_ray)?;
        Ok(Some((association, domain_ray)))
    }

    pub fn is_current_domain_association(self, association: &CommittedDomain3) -> bool {
        self.committed_domain(association.domain_id())
            .is_some_and(|current| current.same_association(association))
    }

    fn active_committed_tuple(self) -> Option<(&'a Viewport3DTuple, PhysicalExtent)> {
        let metrics = self.metrics?;
        let CustomRenderActivity::Active {
            physical_render_extent,
            ..
        } = metrics.activity
        else {
            return None;
        };
        if !matches!(
            self.status.state(),
            Viewport3DLifecycleState::Committed | Viewport3DLifecycleState::FailedWithLastGood
        ) {
            return None;
        }
        Some((self.status.committed()?, physical_render_extent))
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum Viewport3DError {
    #[error(transparent)]
    Context(#[from] Context3DError),
    #[error(transparent)]
    Snapshot(#[from] RenderSnapshot3DError),
    #[error(transparent)]
    Model(#[from] ModelStateError),
    #[error(transparent)]
    DomainFrame(#[from] DomainFrame3Error),
    #[error(transparent)]
    Math(#[from] Math3DError),
    #[error(transparent)]
    CustomRender(#[from] CustomRenderPassError),
    #[error("view revision {revision} exhausted its non-wrapping space")]
    ViewRevisionExhausted { revision: Viewport3DViewRevision },
    #[error("view revision {requested} is stale; current revision is {current}")]
    StaleViewRevision {
        current: Viewport3DViewRevision,
        requested: Viewport3DViewRevision,
    },
    #[error("view revision {revision} is already bound to another immutable descriptor")]
    ReusedViewRevision { revision: Viewport3DViewRevision },
    #[error("3D viewport request serial exhausted its non-wrapping space")]
    RequestSerialExhausted,
    #[error("unsupported baseline 3D sample count {requested}; expected 1 or 4")]
    UnsupportedSampleCount { requested: u32 },
    #[error("3D target is inactive at {width}x{height}")]
    InactiveTarget { width: u32, height: u32 },
    #[error("target format {format:?} does not support sample count {sample_count}")]
    UnsupportedTargetFormat {
        format: wgpu::TextureFormat,
        sample_count: u32,
    },
    #[error("Depth32Float does not support sample count {sample_count}")]
    UnsupportedDepthFormat { sample_count: u32 },
    #[error("unable to reserve bounded {block} uniform storage for {bytes} bytes")]
    UniformStorageUnavailable { block: &'static str, bytes: u64 },
    #[error("dynamic uniform offset {offset} is not representable as u32")]
    DynamicOffsetOutOfRange { offset: u64 },
    #[error("render snapshot packet and committed-lease arrays are inconsistent")]
    SnapshotInvariant,
    #[error("Viewport3D request kind is fixed by its constructor")]
    RequestKindMismatch,
    /// The linked mount accepts requests only from its engine-qualified Update cutoff.
    #[error("INV-355-G1-EXCLUSIVE-ADMISSION: the linked viewport request writer is exclusive")]
    LinkedWriterExclusive,
}

impl From<HeadlessRaster3DError> for Viewport3DError {
    fn from(error: HeadlessRaster3DError) -> Self {
        match error {
            HeadlessRaster3DError::Context(error) => Self::Context(error),
            HeadlessRaster3DError::Math(error) => Self::Math(error),
            HeadlessRaster3DError::Model(error) => Self::Model(error),
            HeadlessRaster3DError::InactiveExtent { width, height } => {
                Self::InactiveTarget { width, height }
            }
            HeadlessRaster3DError::UnsupportedSampleCount { requested } => {
                Self::UnsupportedSampleCount { requested }
            }
            HeadlessRaster3DError::UnsupportedTargetFormat {
                format,
                sample_count,
            } => Self::UnsupportedTargetFormat {
                format,
                sample_count,
            },
            HeadlessRaster3DError::UnsupportedDepthFormat { sample_count } => {
                Self::UnsupportedDepthFormat { sample_count }
            }
            HeadlessRaster3DError::UniformStorageUnavailable { block, bytes } => {
                Self::UniformStorageUnavailable { block, bytes }
            }
            HeadlessRaster3DError::DynamicOffsetOutOfRange { offset } => {
                Self::DynamicOffsetOutOfRange { offset }
            }
            HeadlessRaster3DError::SnapshotInvariant => Self::SnapshotInvariant,
            #[cfg(test)]
            HeadlessRaster3DError::UnsupportedReadbackFormat { .. }
            | HeadlessRaster3DError::ReadbackFailed => Self::SnapshotInvariant,
        }
    }
}

#[derive(Debug, Clone)]
enum Viewport3DRequestKind {
    Flat,
    DomainAware(DomainFrame3),
}

impl Viewport3DRequestKind {
    fn domain_frame(&self) -> Option<&DomainFrame3> {
        match self {
            Self::Flat => None,
            Self::DomainAware(frame) => Some(frame),
        }
    }

    fn same_identity(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Flat, Self::Flat) => true,
            (Self::DomainAware(current), Self::DomainAware(requested)) => {
                current.same_identity(requested)
            }
            _ => false,
        }
    }
}

#[derive(Clone)]
struct RequestedSemanticState {
    view_revision: Viewport3DViewRevision,
    view: ViewDescriptor3,
    snapshot: RenderSnapshot,
    model: ModelState,
    sample_count: SampleCount3D,
    request_kind: Viewport3DRequestKind,
}

struct Viewport3DTargetResources {
    pass: Option<CustomRenderPass>,
    _depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    _multisample_texture: Option<wgpu::Texture>,
    multisample_view: Option<wgpu::TextureView>,
    raster_target: Viewport3DRasterTarget,
    prepared: Option<PreparedRaster3D>,
    _budget: TargetBudgetLease3D,
}

impl Viewport3DTargetResources {
    fn new(context: &Context3D, target: Viewport3DRasterTarget) -> Result<Self, Viewport3DError> {
        let budget = context
            .reserve_target_budget(target.active_target_pixels(), target.attachment_bytes())?;
        let gpu = context.gpu_resources()?;
        let extent = target.extent();
        let pass = CustomRenderPass::new_unpublished_with_filter(
            WidgetInternalId::new().raw(),
            gpu.clone(),
            PhysicalRect::new(0, 0, extent.width, extent.height),
            false,
        )?;
        let depth_texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Halcyon 3D Viewport Private Reverse-Z Depth"),
            size: extent,
            mip_level_count: 1,
            sample_count: target.sample_count(),
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let multisample_texture = (target.sample_count() == 4).then(|| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Halcyon 3D Viewport Private MSAA Color"),
                size: extent,
                mip_level_count: 1,
                sample_count: 4,
                dimension: wgpu::TextureDimension::D2,
                format: target.format(),
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        });
        let multisample_view = multisample_texture
            .as_ref()
            .map(|texture| texture.create_view(&wgpu::TextureViewDescriptor::default()));
        #[cfg(test)]
        audit::record_target(target.sample_count());
        Ok(Self {
            pass: Some(pass),
            _depth_texture: depth_texture,
            depth_view,
            _multisample_texture: multisample_texture,
            multisample_view,
            raster_target: target,
            prepared: None,
            _budget: budget,
        })
    }

    fn texture_id(&self) -> Option<u64> {
        self.pass.as_ref().map(CustomRenderPass::texture_id)
    }

    fn prepare_or_update(
        &mut self,
        context: &Context3D,
        requested: &RequestedSemanticState,
        render_origin: WorldPoint3,
    ) -> Result<Option<PreparedRaster3D>, HeadlessRaster3DError> {
        if self
            .prepared
            .as_ref()
            .is_some_and(|prepared| prepared.matches_structure(&requested.snapshot))
        {
            let Some(prepared) = self.prepared.as_mut() else {
                return Err(HeadlessRaster3DError::SnapshotInvariant);
            };
            prepared.update_dynamic(context, &requested.model, requested.view, render_origin)?;
            Ok(None)
        } else {
            prepare_viewport_snapshot_raster(
                context,
                &requested.snapshot,
                &requested.model,
                requested.view,
                render_origin,
                self.raster_target,
            )
            .map(Some)
        }
    }

    fn retire(&mut self) {
        if let Some(prepared) = self.prepared.take() {
            prepared.retire_after_submitted_work();
        }
        if let Some(pass) = self.pass.take() {
            let _ = pass.destroy_deferred();
        }
    }
}

impl Drop for Viewport3DTargetResources {
    fn drop(&mut self) {
        self.retire();
    }
}

struct Viewport3DTargetState {
    key: Option<Viewport3DTargetCompatibilityKey>,
    resources: Option<Viewport3DTargetResources>,
    status: Viewport3DStatus,
    render_origin: WorldPoint3,
    last_metrics: Option<CustomRenderTargetMetrics>,
    composition_coverage: Option<PhysicalRect>,
    terminal_publication_withdrawal_pending: bool,
    last_dynamic_budget_attempt_revision: u64,
}

impl Viewport3DTargetState {
    fn new(render_origin: WorldPoint3) -> Self {
        Self {
            key: None,
            resources: None,
            status: Viewport3DStatus::uninitialized(),
            render_origin,
            last_metrics: None,
            composition_coverage: None,
            terminal_publication_withdrawal_pending: false,
            last_dynamic_budget_attempt_revision: 0,
        }
    }

    fn has_sampleable_front(&self) -> bool {
        self.sampleable_texture_id().is_some()
    }

    fn sampleable_texture_id(&self) -> Option<u64> {
        self.status.committed.as_ref()?;
        self.resources
            .as_ref()
            .and_then(Viewport3DTargetResources::texture_id)
    }

    fn requested_matches(
        &self,
        key: Viewport3DTargetCompatibilityKey,
        requested: &RequestedSemanticState,
    ) -> bool {
        self.status.requested.as_ref().is_some_and(|tuple| {
            tuple.target_key == key
                && tuple.view_revision == requested.view_revision
                && tuple.view == requested.view
                && tuple.snapshot.same_identity(&requested.snapshot)
                && tuple.model.same_identity(&requested.model)
                && tuple.request_kind.same_identity(&requested.request_kind)
        })
    }

    fn has_retryable_pending_budget_failure(&self) -> bool {
        self.status.failure.as_ref().is_some_and(|failure| {
            matches!(
                failure.error,
                Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
                    budget: PolicyBudget3D::PendingRequests | PolicyBudget3D::PendingPublications,
                    ..
                })
            )
        })
    }

    fn has_released_dynamic_budget_failure(&self, current_release_revision: u64) -> bool {
        self.last_dynamic_budget_attempt_revision != current_release_revision
            && self.status.failure.as_ref().is_some_and(|failure| {
                matches!(
                    failure.error,
                    Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
                        budget: PolicyBudget3D::TotalDynamicStorageBytes
                            | PolicyBudget3D::TotalDynamicObjectCapacity
                            | PolicyBudget3D::DynamicStorageSlots
                            | PolicyBudget3D::RetainedDynamicCpuBytes,
                        ..
                    })
                )
            })
    }

    fn retire_incompatible(&mut self) {
        if let Some(mut resources) = self.resources.take() {
            resources.retire();
        }
        self.key = None;
        self.status.state = Viewport3DLifecycleState::IncompatibleTarget;
        self.status.committed = None;
        self.status.failure = None;
        self.status.device_failure = None;
        self.composition_coverage = None;
        self.terminal_publication_withdrawal_pending = false;
    }

    fn record_failure(&mut self, request_serial: Viewport3DRequestSerial, error: Viewport3DError) {
        #[cfg(feature = "render-audit")]
        cadence_audit::record_failed_preparation();
        self.status.state = if self.has_sampleable_front() {
            Viewport3DLifecycleState::FailedWithLastGood
        } else {
            Viewport3DLifecycleState::ReadyWithoutCommit
        };
        self.status.failure = Some(Viewport3DFailure {
            request_serial,
            error,
        });
        self.status.device_failure = None;
    }

    fn mark_terminal(&mut self, failure: GpuDeviceFailure) {
        self.terminal_publication_withdrawal_pending |= self.has_sampleable_front();
        if let Some(mut resources) = self.resources.take() {
            resources.retire();
        }
        self.status.state = Viewport3DLifecycleState::TerminalDeviceFailure;
        self.status.failure = None;
        self.status.device_failure = Some(failure);
        self.composition_coverage = None;
    }

    fn take_terminal_publication_withdrawal(&mut self) -> bool {
        std::mem::take(&mut self.terminal_publication_withdrawal_pending)
    }

    fn retire(&mut self, state: Viewport3DLifecycleState) {
        if let Some(mut resources) = self.resources.take() {
            resources.retire();
        }
        self.key = None;
        self.status.state = state;
        self.status.requested = None;
        self.status.committed = None;
        self.status.failure = None;
        self.status.device_failure = None;
        self.composition_coverage = None;
        self.terminal_publication_withdrawal_pending = false;
    }
}

pub struct Viewport3D {
    id: WidgetInternalId,
    context: Arc<Context3D>,
    admission: CustomRenderAdmission,
    _view_lease: ViewLease3D,
    requested: RequestedSemanticState,
    next_request_serial: Option<u64>,
    targets: HashMap<SurfaceId, Viewport3DTargetState>,
    current_prepared_surface: Option<SurfaceId>,
    flat_viewport3d_writer: Option<FlatViewport3DWriterAuthority>,
}

impl Viewport3D {
    pub fn new(
        context: Arc<Context3D>,
        view_revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
        snapshot: RenderSnapshot,
        model: ModelState,
        sample_count: SampleCount3D,
    ) -> Result<Self, Viewport3DError> {
        Self::new_with_request_kind(
            context,
            view_revision,
            view,
            snapshot,
            model,
            sample_count,
            Viewport3DRequestKind::Flat,
        )
    }

    pub fn new_domain_composition(
        context: Arc<Context3D>,
        view_revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
        frame: DomainFrame3,
        sample_count: SampleCount3D,
    ) -> Result<Self, Viewport3DError> {
        let snapshot = frame.composition().render_snapshot().clone();
        let model = frame.model().clone();
        Self::new_with_request_kind(
            context,
            view_revision,
            view,
            snapshot,
            model,
            sample_count,
            Viewport3DRequestKind::DomainAware(frame),
        )
    }

    fn new_with_request_kind(
        context: Arc<Context3D>,
        view_revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
        snapshot: RenderSnapshot,
        model: ModelState,
        sample_count: SampleCount3D,
        request_kind: Viewport3DRequestKind,
    ) -> Result<Self, Viewport3DError> {
        if !context.same_resource_family(snapshot.context()) {
            return Err(Context3DError::ContextMismatch.into());
        }
        if !model.matches_snapshot(&snapshot) {
            return Err(ModelStateError::StructuralIdentityMismatch.into());
        }
        let gpu = context.gpu_resources()?;
        let view_lease = context.reserve_view()?;
        #[cfg(test)]
        audit::record_viewport();
        Ok(Self {
            id: WidgetInternalId::new(),
            context,
            admission: CustomRenderAdmission::from_gpu_resources(&gpu),
            _view_lease: view_lease,
            requested: RequestedSemanticState {
                view_revision,
                view,
                snapshot,
                model,
                sample_count,
                request_kind,
            },
            next_request_serial: Some(1),
            targets: HashMap::new(),
            current_prepared_surface: None,
            flat_viewport3d_writer: None,
        })
    }

    pub fn context(&self) -> &Arc<Context3D> {
        &self.context
    }

    #[cfg(test)]
    pub(crate) fn requested_model_for_test(&self) -> &ModelState {
        &self.requested.model
    }

    /// HAL-354/HAL-355: direct requests are refused while this mount has a linked writer.
    pub fn set_request(
        &mut self,
        view_revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
        snapshot: RenderSnapshot,
        model: ModelState,
        sample_count: SampleCount3D,
    ) -> Result<(), Viewport3DError> {
        // INV-355-G1-EXCLUSIVE-ADMISSION: refuse even equal requests before validation.
        if self.linked_writer_active() {
            return Err(Viewport3DError::LinkedWriterExclusive);
        }
        if !matches!(self.requested.request_kind, Viewport3DRequestKind::Flat) {
            return Err(Viewport3DError::RequestKindMismatch);
        }
        self.set_request_with_kind(
            view_revision,
            view,
            snapshot,
            model,
            sample_count,
            Viewport3DRequestKind::Flat,
        )
        .map(|_| ())
    }

    pub fn set_domain_composition_request(
        &mut self,
        view_revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
        frame: DomainFrame3,
        sample_count: SampleCount3D,
    ) -> Result<(), Viewport3DError> {
        if self.linked_writer_active() {
            return Err(Viewport3DError::LinkedWriterExclusive);
        }
        let Viewport3DRequestKind::DomainAware(current) = &self.requested.request_kind else {
            return Err(Viewport3DError::RequestKindMismatch);
        };
        current.validate_successor(&frame)?;
        let snapshot = frame.composition().render_snapshot().clone();
        let model = frame.model().clone();
        self.set_request_with_kind(
            view_revision,
            view,
            snapshot,
            model,
            sample_count,
            Viewport3DRequestKind::DomainAware(frame),
        )
        .map(|_| ())
    }

    fn linked_writer_active(&self) -> bool {
        self.flat_viewport3d_writer
            .as_ref()
            .is_some_and(FlatViewport3DWriterAuthority::is_active)
    }

    pub(crate) fn claim_flat_viewport3d_writer(
        &mut self,
        authority: FlatViewport3DWriterAuthority,
    ) -> Result<(), Viewport3DError> {
        if !matches!(self.requested.request_kind, Viewport3DRequestKind::Flat) {
            return Err(Viewport3DError::RequestKindMismatch);
        }
        if !authority.is_active() || self.linked_writer_active() {
            return Err(Viewport3DError::LinkedWriterExclusive);
        }
        self.flat_viewport3d_writer = Some(authority);
        Ok(())
    }

    pub(crate) fn release_flat_viewport3d_writer(
        &mut self,
        authority: &FlatViewport3DWriterAuthority,
    ) -> bool {
        if self.flat_viewport3d_writer.as_ref() != Some(authority) {
            return false;
        }
        authority.retire();
        self.flat_viewport3d_writer = None;
        true
    }

    pub(crate) fn transfer_flat_viewport3d_request(
        &mut self,
        authority: &FlatViewport3DWriterAuthority,
        view_revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
        snapshot: RenderSnapshot,
        model: ModelState,
        sample_count: SampleCount3D,
    ) -> Result<bool, Viewport3DError> {
        if !authority.is_active() || self.flat_viewport3d_writer.as_ref() != Some(authority) {
            return Err(Viewport3DError::LinkedWriterExclusive);
        }
        if !matches!(self.requested.request_kind, Viewport3DRequestKind::Flat) {
            return Err(Viewport3DError::RequestKindMismatch);
        }
        self.set_request_with_kind(
            view_revision,
            view,
            snapshot,
            model,
            sample_count,
            Viewport3DRequestKind::Flat,
        )
    }

    fn set_request_with_kind(
        &mut self,
        view_revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
        snapshot: RenderSnapshot,
        model: ModelState,
        sample_count: SampleCount3D,
        request_kind: Viewport3DRequestKind,
    ) -> Result<bool, Viewport3DError> {
        if !self.context.same_resource_family(snapshot.context()) {
            return Err(Context3DError::ContextMismatch.into());
        }
        if !model.matches_snapshot(&snapshot) {
            return Err(ModelStateError::StructuralIdentityMismatch.into());
        }
        if view_revision < self.requested.view_revision {
            return Err(Viewport3DError::StaleViewRevision {
                current: self.requested.view_revision,
                requested: view_revision,
            });
        }
        if view_revision == self.requested.view_revision && view != self.requested.view {
            return Err(Viewport3DError::ReusedViewRevision {
                revision: view_revision,
            });
        }
        self.requested.snapshot.validate_successor(&snapshot)?;
        self.requested.model.validate_successor(&model)?;
        if view_revision == self.requested.view_revision
            && self.requested.snapshot.same_identity(&snapshot)
            && self.requested.model.same_identity(&model)
            && sample_count == self.requested.sample_count
            && self.requested.request_kind.same_identity(&request_kind)
        {
            return Ok(false);
        }

        self.requested = RequestedSemanticState {
            view_revision,
            view,
            snapshot,
            model,
            sample_count,
            request_kind,
        };
        Ok(true)
    }

    pub fn status_for(&self, surface_id: SurfaceId) -> Option<&Viewport3DStatus> {
        self.targets.get(&surface_id).map(|target| &target.status)
    }

    pub fn target_statuses(
        &self,
    ) -> impl ExactSizeIterator<Item = Viewport3DTargetStatus<'_>> + '_ {
        self.targets
            .iter()
            .map(|(&surface_id, target)| Viewport3DTargetStatus {
                surface_id,
                metrics: target.last_metrics,
                status: &target.status,
            })
    }

    pub fn current_prepared_target(&self) -> Option<Viewport3DTargetStatus<'_>> {
        let surface_id = self.current_prepared_surface?;
        let target = self.targets.get(&surface_id)?;
        Some(Viewport3DTargetStatus {
            surface_id,
            metrics: target.last_metrics,
            status: &target.status,
        })
    }

    fn allocate_request_serial(&mut self) -> Result<Viewport3DRequestSerial, Viewport3DError> {
        let value = self
            .next_request_serial
            .ok_or(Viewport3DError::RequestSerialExhausted)?;
        self.next_request_serial = value.checked_add(1);
        Ok(Viewport3DRequestSerial(value))
    }

    fn key_for(
        &self,
        surface_id: SurfaceId,
        physical_render_extent: PhysicalExtent,
    ) -> Viewport3DTargetCompatibilityKey {
        Viewport3DTargetCompatibilityKey {
            participant_identity: self.id.raw(),
            context_identity: self.context.identity_token(),
            surface_id,
            physical_render_extent,
            color_format: self.context.surface_format(),
            sample_count: self.requested.sample_count,
        }
    }

    fn requested_tuple(
        &self,
        request_serial: Viewport3DRequestSerial,
        target_key: Viewport3DTargetCompatibilityKey,
    ) -> Viewport3DTuple {
        Viewport3DTuple {
            request_serial,
            target_key,
            view_revision: self.requested.view_revision,
            view: self.requested.view,
            snapshot: self.requested.snapshot.clone(),
            model: self.requested.model.clone(),
            request_kind: self.requested.request_kind.clone(),
        }
    }

    fn preparation_outcome_for(
        &self,
        surface_id: SurfaceId,
        front_publication_changed: bool,
    ) -> CustomRenderPreparationOutcome {
        let binding = self
            .targets
            .get(&surface_id)
            .and_then(Viewport3DTargetState::sampleable_texture_id)
            .map(|texture_id| self.admission.presentation_binding(texture_id));
        match binding {
            Some(binding) => CustomRenderPreparationOutcome::with_presentation_binding(
                front_publication_changed,
                binding,
            ),
            None => CustomRenderPreparationOutcome::new(front_publication_changed),
        }
    }

    fn prepare_terminal_device(
        &mut self,
        metrics: &CustomRenderTargetMetrics,
        failure: GpuDeviceFailure,
    ) -> CustomRenderPreparationOutcome {
        let initial_origin = self.requested.view.pose().translation();
        self.targets
            .entry(metrics.surface_id)
            .or_insert_with(|| Viewport3DTargetState::new(initial_origin))
            .last_metrics = Some(*metrics);
        for target in self.targets.values_mut() {
            target.mark_terminal(failure.clone());
        }
        let front_publication_changed = self
            .targets
            .get_mut(&metrics.surface_id)
            .is_some_and(Viewport3DTargetState::take_terminal_publication_withdrawal);
        CustomRenderPreparationOutcome::new(front_publication_changed)
    }

    fn prepare_inactive_target(
        &mut self,
        metrics: &CustomRenderTargetMetrics,
    ) -> CustomRenderPreparationOutcome {
        #[cfg(feature = "render-audit")]
        cadence_audit::record_inactive_preparation();
        let surface_id = metrics.surface_id;
        let key = self.key_for(surface_id, PhysicalExtent::new(0, 0));
        let initial_origin = self.requested.view.pose().translation();
        self.targets
            .entry(surface_id)
            .or_insert_with(|| Viewport3DTargetState::new(initial_origin));
        let stable = self.targets.get(&surface_id).is_some_and(|target| {
            target.status.state == Viewport3DLifecycleState::Inactive
                && target.requested_matches(key, &self.requested)
        });
        if stable {
            #[cfg(feature = "render-audit")]
            cadence_audit::record_unchanged_preparation();
            return CustomRenderPreparationOutcome::default();
        }

        let front_publication_changed = self
            .targets
            .get(&surface_id)
            .and_then(Viewport3DTargetState::sampleable_texture_id)
            .is_some();
        let request_serial = match self.allocate_request_serial() {
            Ok(serial) => serial,
            Err(_) => {
                #[cfg(feature = "render-audit")]
                cadence_audit::record_failed_preparation();
                if let Some(target) = self.targets.get_mut(&surface_id) {
                    target.last_metrics = Some(*metrics);
                    target.retire(Viewport3DLifecycleState::Inactive);
                    target.key = Some(key);
                }
                return CustomRenderPreparationOutcome::new(front_publication_changed);
            }
        };
        let requested_tuple = self.requested_tuple(request_serial, key);
        if let Some(target) = self.targets.get_mut(&surface_id) {
            target.last_metrics = Some(*metrics);
            target.retire(Viewport3DLifecycleState::Inactive);
            target.key = Some(key);
            target.status.requested = Some(requested_tuple);
        }
        CustomRenderPreparationOutcome::new(front_publication_changed)
    }

    fn prepare_active_target(
        &mut self,
        metrics: &CustomRenderTargetMetrics,
        physical_render_extent: PhysicalExtent,
        physical_composition_coverage: PhysicalRect,
    ) -> CustomRenderPreparationOutcome {
        let surface_id = metrics.surface_id;
        let key = self.key_for(surface_id, physical_render_extent);
        let initial_origin = self.requested.view.pose().translation();
        self.targets
            .entry(surface_id)
            .or_insert_with(|| Viewport3DTargetState::new(initial_origin));

        let mut publication_changed = false;
        {
            let Some(target) = self.targets.get_mut(&surface_id) else {
                return CustomRenderPreparationOutcome::default();
            };
            target.last_metrics = Some(*metrics);
            if target.key.is_some_and(|current| current != key) {
                publication_changed = target.sampleable_texture_id().is_some();
                target.retire_incompatible();
            }
            target.composition_coverage = Some(physical_composition_coverage);
        }

        let dynamic_release_revision = self.context.dynamic_storage_release_revision();
        let needs_attempt = self
            .targets
            .get(&surface_id)
            .map(|target| {
                !target.requested_matches(key, &self.requested)
                    || target.has_retryable_pending_budget_failure()
                    || target.has_released_dynamic_budget_failure(dynamic_release_revision)
                    || (target.status.committed.is_some()
                        && target.sampleable_texture_id().is_none())
            })
            .unwrap_or(true);
        if !needs_attempt {
            #[cfg(feature = "render-audit")]
            cadence_audit::record_unchanged_preparation();
            return self.preparation_outcome_for(surface_id, publication_changed);
        }
        if let Some(target) = self.targets.get_mut(&surface_id) {
            target.last_dynamic_budget_attempt_revision = dynamic_release_revision;
        }

        let request_serial = match self.allocate_request_serial() {
            Ok(serial) => serial,
            Err(_) => {
                #[cfg(feature = "render-audit")]
                cadence_audit::record_failed_preparation();
                return self.preparation_outcome_for(surface_id, publication_changed);
            }
        };

        let requested_tuple = self.requested_tuple(request_serial, key);
        let _pending_request = match self.context.reserve_pending_request() {
            Ok(lease) => lease,
            Err(error) => {
                if let Some(target) = self.targets.get_mut(&surface_id) {
                    target.key = Some(key);
                    target.status.requested = Some(requested_tuple);
                    target.record_failure(request_serial, error.into());
                }
                return self.preparation_outcome_for(surface_id, publication_changed);
            }
        };
        let committed_tuple = requested_tuple.clone();
        {
            let Some(target) = self.targets.get_mut(&surface_id) else {
                return CustomRenderPreparationOutcome::default();
            };
            target.key = Some(key);
            target.status.requested = Some(requested_tuple);
            target.status.failure = None;
            target.status.state = Viewport3DLifecycleState::ReadyWithoutCommit;
        }
        let _pending_publication = match self.context.reserve_pending_publication() {
            Ok(lease) => lease,
            Err(error) => {
                if let Some(target) = self.targets.get_mut(&surface_id) {
                    target.record_failure(request_serial, error.into());
                }
                return self.preparation_outcome_for(surface_id, publication_changed);
            }
        };
        {
            let Some(target) = self.targets.get_mut(&surface_id) else {
                return CustomRenderPreparationOutcome::default();
            };
            if target.resources.is_none() {
                let raster_target = match validate_viewport_raster_target(
                    &self.context,
                    physical_render_extent.width,
                    physical_render_extent.height,
                    self.requested.sample_count.value(),
                ) {
                    Ok(target) => target,
                    Err(error) => {
                        target.record_failure(request_serial, error.into());
                        return self.preparation_outcome_for(surface_id, publication_changed);
                    }
                };
                match Viewport3DTargetResources::new(&self.context, raster_target) {
                    Ok(resources) => target.resources = Some(resources),
                    Err(error) => {
                        target.record_failure(request_serial, error);
                        return self.preparation_outcome_for(surface_id, publication_changed);
                    }
                }
            }
        }

        let Some(render_origin) = self
            .targets
            .get(&surface_id)
            .and_then(|target| target.resources.as_ref().map(|_| target.render_origin))
        else {
            if let Some(target) = self.targets.get_mut(&surface_id) {
                target.record_failure(request_serial, Viewport3DError::SnapshotInvariant);
            }
            return self.preparation_outcome_for(surface_id, publication_changed);
        };
        let camera_origin = self.requested.view.pose().translation();
        let mut frame = match self
            .targets
            .get(&surface_id)
            .and_then(|target| target.resources.as_ref())
            .and_then(|resources| resources.pass.as_ref())
            .ok_or(CustomRenderPassError::Destroyed)
            .and_then(|pass| pass.begin_frame(Some("Halcyon 3D Viewport Raster Encoder")))
        {
            Ok(frame) => frame,
            Err(error) => {
                if let Some(target) = self.targets.get_mut(&surface_id) {
                    target.record_failure(request_serial, error.into());
                }
                return self.preparation_outcome_for(surface_id, publication_changed);
            }
        };
        let first_preparation = self
            .targets
            .get_mut(&surface_id)
            .and_then(|target| target.resources.as_mut())
            .ok_or(HeadlessRaster3DError::SnapshotInvariant)
            .and_then(|resources| {
                resources.prepare_or_update(&self.context, &self.requested, render_origin)
            });
        let (mut prepared, committed_origin) = match first_preparation {
            Ok(prepared) => (prepared, render_origin),
            Err(HeadlessRaster3DError::Math(
                Math3DError::NonRepresentableRenderRelativeTranslation
                | Math3DError::NonRepresentableViewTransform,
            )) if render_origin != camera_origin => {
                let retry = self
                    .targets
                    .get_mut(&surface_id)
                    .and_then(|target| target.resources.as_mut())
                    .ok_or(HeadlessRaster3DError::SnapshotInvariant)
                    .and_then(|resources| {
                        resources.prepare_or_update(&self.context, &self.requested, camera_origin)
                    });
                match retry {
                    Ok(prepared) => (prepared, camera_origin),
                    Err(error) => {
                        if let Some(target) = self.targets.get_mut(&surface_id) {
                            target.record_failure(request_serial, error.into());
                        }
                        return self.preparation_outcome_for(surface_id, publication_changed);
                    }
                }
            }
            Err(error) => {
                if let Some(target) = self.targets.get_mut(&surface_id) {
                    target.record_failure(request_serial, error.into());
                }
                return self.preparation_outcome_for(surface_id, publication_changed);
            }
        };

        {
            let Some(target) = self.targets.get_mut(&surface_id) else {
                return CustomRenderPreparationOutcome::default();
            };
            let Some(resources) = target.resources.as_mut() else {
                target.record_failure(request_serial, Viewport3DError::SnapshotInvariant);
                return self.preparation_outcome_for(surface_id, publication_changed);
            };
            let prepared_raster = match prepared.as_ref().or(resources.prepared.as_ref()) {
                Some(prepared) => prepared,
                None => {
                    target.record_failure(request_serial, Viewport3DError::SnapshotInvariant);
                    return self.preparation_outcome_for(surface_id, publication_changed);
                }
            };
            let Some(pass) = resources.pass.as_mut() else {
                target.record_failure(
                    request_serial,
                    Viewport3DError::CustomRender(CustomRenderPassError::Destroyed),
                );
                return self.preparation_outcome_for(surface_id, publication_changed);
            };
            {
                let (encoder, back_view) = frame.encoder_and_view();
                prepared_raster.encode(
                    encoder,
                    back_view,
                    &resources.depth_view,
                    resources.multisample_view.as_ref(),
                );
            }
            #[cfg(test)]
            audit::record_encode();
            #[cfg(feature = "render-audit")]
            cadence_audit::record_encode();
            pass.submit_and_swap(frame)
                .expect("a retained pass that began this frame must submit and swap");
            #[cfg(feature = "render-audit")]
            cadence_audit::record_submission_and_swap();
        }

        let target = self
            .targets
            .get_mut(&surface_id)
            .expect("submitted viewport target must remain retained through local commit");
        if let Some(prepared) = prepared.take() {
            let retired = target
                .resources
                .as_mut()
                .expect("submitted viewport resources must remain retained through local commit")
                .prepared
                .replace(prepared);
            if let Some(retired) = retired {
                retired.retire_after_submitted_work();
            }
        }
        target.render_origin = committed_origin;
        target.status.committed = Some(committed_tuple);
        target.status.failure = None;
        target.status.state = Viewport3DLifecycleState::Committed;
        #[cfg(test)]
        audit::record_publication();
        #[cfg(feature = "render-audit")]
        cadence_audit::record_publication();
        self.preparation_outcome_for(surface_id, true)
    }

    #[cfg(test)]
    pub(crate) fn target_texture_id_for_test(&self, surface_id: SurfaceId) -> Option<u64> {
        self.targets
            .get(&surface_id)
            .and_then(Viewport3DTargetState::sampleable_texture_id)
    }

    #[cfg(test)]
    pub(crate) fn target_metrics_for_test(
        &self,
        surface_id: SurfaceId,
    ) -> Option<CustomRenderTargetMetrics> {
        self.targets
            .get(&surface_id)
            .and_then(|target| target.last_metrics)
    }

    #[cfg(test)]
    pub(crate) fn composition_coverage_for_test(
        &self,
        surface_id: SurfaceId,
    ) -> Option<PhysicalRect> {
        self.targets
            .get(&surface_id)
            .and_then(|target| target.composition_coverage)
    }

    #[cfg(test)]
    pub(crate) fn target_dynamic_storage_bytes_for_test(
        &self,
        surface_id: SurfaceId,
    ) -> Option<u64> {
        self.targets
            .get(&surface_id)?
            .resources
            .as_ref()?
            .prepared
            .as_ref()
            .map(PreparedRaster3D::dynamic_storage_bytes_for_test)
    }

    #[cfg(test)]
    pub(crate) fn target_dynamic_bytes_for_test(
        &self,
        surface_id: SurfaceId,
    ) -> Option<(Vec<u8>, Vec<u8>)> {
        self.targets
            .get(&surface_id)?
            .resources
            .as_ref()?
            .prepared
            .as_ref()
            .map(PreparedRaster3D::dynamic_bytes_for_test)
    }
}

impl WidgetDowncast for Viewport3D {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl CustomRenderParticipant for Viewport3D {
    fn prepare_custom_render(
        &mut self,
        metrics: &CustomRenderTargetMetrics,
    ) -> CustomRenderPreparationOutcome {
        #[cfg(feature = "render-audit")]
        cadence_audit::record_custom_preparation();
        self.current_prepared_surface = Some(metrics.surface_id);
        if let Some(failure) = self.context.device_failure() {
            #[cfg(feature = "render-audit")]
            cadence_audit::record_failed_preparation();
            return self.prepare_terminal_device(metrics, failure);
        }
        let outcome = match metrics.activity {
            CustomRenderActivity::Active {
                physical_render_extent,
                physical_composition_coverage,
            } => self.prepare_active_target(
                metrics,
                physical_render_extent,
                physical_composition_coverage,
            ),
            CustomRenderActivity::Inactive => self.prepare_inactive_target(metrics),
        };
        match self.context.device_failure() {
            Some(failure) => {
                #[cfg(feature = "render-audit")]
                if !self
                    .targets
                    .get(&metrics.surface_id)
                    .is_some_and(|target| target.status.failure.is_some())
                {
                    cadence_audit::record_failed_preparation();
                }
                self.prepare_terminal_device(metrics, failure)
            }
            None => outcome,
        }
    }
}

impl Widget for Viewport3D {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let width = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            constraints.min_width
        };
        let height = if constraints.max_height.is_finite() {
            constraints.max_height
        } else {
            constraints.min_height
        };
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene.push_target_bound_image(
            rect,
            self.admission.presentation_id(),
            RectF::new(0.0, 0.0, 1.0, 1.0),
            Color::WHITE,
            LAYER_CONTENT,
            cx.scene_key,
        );
    }

    fn custom_render_admission(&self) -> Option<&CustomRenderAdmission> {
        Some(&self.admission)
    }

    fn custom_render_participant_mut(&mut self) -> Option<&mut dyn CustomRenderParticipant> {
        Some(self)
    }

    fn on_unmount(&mut self) {
        if let Some(authority) = self.flat_viewport3d_writer.take() {
            authority.retire();
        }
        self.current_prepared_surface = None;
        for target in self.targets.values_mut() {
            target.retire(Viewport3DLifecycleState::Retired);
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "Viewport3D"
    }
}
