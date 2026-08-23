use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::{Arc, Condvar, Mutex};

use thiserror::Error;
use wgpu::util::DeviceExt;

use crate::renderer::wgpu_renderer::GpuResources;

use super::appearance::{
    APPEARANCE_BLOCK_SIZE, AppearanceBlockBytes, FRAGMENT_ENTRY_POINT_NAME, OBJECT_BLOCK_SIZE,
    ObjectBlockBytes, VERTEX_ENTRY_POINT_NAME, VIEW_BLOCK_SIZE, ViewBlockBytes,
};
use super::context::{
    AppearanceGpuLease, AppearanceTextureGpuLease, DynamicStorageLease3D, GeometryGpuLease,
};
use super::{
    AbiLayout3D, AppearanceMode, CANONICAL_COLOR_OFFSET, CANONICAL_NORMAL_OFFSET,
    CANONICAL_POSITION_OFFSET, CANONICAL_UV_OFFSET, CANONICAL_VERTEX_STRIDE, CanonicalIndexFormat,
    Context3D, Context3DError, Math3DError, ModelState, ModelStateError, PolicyBudget3D,
    PolicyLimits3D, RasterMode, RenderSnapshot, ViewDescriptor3, WorldPoint3,
};

const ABI_VERSION: u32 = 1;
pub(super) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub(super) const FALLBACK_TEXTURE_BYTES: u64 = 4;
const DEFAULT_COLOR_FACTOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 4] = [
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x3,
        offset: CANONICAL_POSITION_OFFSET,
        shader_location: 0,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x3,
        offset: CANONICAL_NORMAL_OFFSET,
        shader_location: 1,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x2,
        offset: CANONICAL_UV_OFFSET,
        shader_location: 2,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Unorm8x4,
        offset: CANONICAL_COLOR_OFFSET,
        shader_location: 3,
    },
];

#[derive(Debug, Error)]
pub(crate) enum HeadlessRaster3DError {
    #[error(transparent)]
    Context(#[from] Context3DError),
    #[error(transparent)]
    Math(#[from] Math3DError),
    #[error(transparent)]
    Model(#[from] ModelStateError),
    #[error("headless 3D target extent must be nonzero, got {width}x{height}")]
    InactiveExtent { width: u32, height: u32 },
    #[error("unsupported baseline 3D sample count {requested}; expected 1 or 4")]
    UnsupportedSampleCount { requested: u32 },
    #[error("target format {format:?} does not support the required sample count/usages")]
    UnsupportedTargetFormat {
        format: wgpu::TextureFormat,
        sample_count: u32,
    },
    #[error("Depth32Float does not support the required sample count/usages")]
    UnsupportedDepthFormat { sample_count: u32 },
    #[error("unable to reserve bounded {block} uniform storage for {bytes} bytes")]
    UniformStorageUnavailable { block: &'static str, bytes: u64 },
    #[error("dynamic uniform offset {offset} is not representable as u32")]
    DynamicOffsetOutOfRange { offset: u64 },
    #[error("render snapshot packet and committed-lease arrays are inconsistent")]
    SnapshotInvariant,
    #[cfg(test)]
    #[error("headless 3D readback supports only four-byte RGBA/BGRA formats, got {format:?}")]
    UnsupportedReadbackFormat { format: wgpu::TextureFormat },
    #[cfg(test)]
    #[error("headless 3D readback mapping failed")]
    ReadbackFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GpuLayoutContract3D {
    view_min_size: u64,
    object_min_size: u64,
    appearance_min_size: u64,
    view_dynamic_stride: u64,
    object_dynamic_stride: u64,
    appearance_dynamic_stride: u64,
    view_has_dynamic_offset: bool,
    object_has_dynamic_offset: bool,
    appearance_has_dynamic_offset: bool,
    exact_bind_group_count: u32,
}

impl GpuLayoutContract3D {
    #[cfg(test)]
    pub(crate) const fn view_min_size(self) -> u64 {
        self.view_min_size
    }

    #[cfg(test)]
    pub(crate) const fn object_min_size(self) -> u64 {
        self.object_min_size
    }

    #[cfg(test)]
    pub(crate) const fn appearance_min_size(self) -> u64 {
        self.appearance_min_size
    }

    #[cfg(test)]
    pub(crate) const fn dynamic_strides(self) -> [u64; 3] {
        [
            self.view_dynamic_stride,
            self.object_dynamic_stride,
            self.appearance_dynamic_stride,
        ]
    }

    #[cfg(test)]
    pub(crate) const fn all_uniforms_use_dynamic_offsets(self) -> bool {
        self.view_has_dynamic_offset
            && self.object_has_dynamic_offset
            && self.appearance_has_dynamic_offset
    }

    #[cfg(test)]
    pub(crate) const fn exact_bind_group_count(self) -> u32 {
        self.exact_bind_group_count
    }
}

struct BindGroupLayouts3D {
    view: wgpu::BindGroupLayout,
    object: wgpu::BindGroupLayout,
    appearance: wgpu::BindGroupLayout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct DepthStateKey {
    format: wgpu::TextureFormat,
    write_enabled: bool,
    compare: wgpu::CompareFunction,
    bias_constant: i32,
    bias_slope_scale_bits: u32,
    bias_clamp_bits: u32,
}

impl DepthStateKey {
    const REVERSE_Z: Self = Self {
        format: DEPTH_FORMAT,
        write_enabled: true,
        compare: wgpu::CompareFunction::Greater,
        bias_constant: 0,
        bias_slope_scale_bits: 0.0_f32.to_bits(),
        bias_clamp_bits: 0.0_f32.to_bits(),
    };

    const fn as_wgpu(self) -> wgpu::DepthStencilState {
        wgpu::DepthStencilState {
            format: self.format,
            depth_write_enabled: self.write_enabled,
            depth_compare: self.compare,
            stencil: wgpu::StencilState {
                front: wgpu::StencilFaceState::IGNORE,
                back: wgpu::StencilFaceState::IGNORE,
                read_mask: 0,
                write_mask: 0,
            },
            bias: wgpu::DepthBiasState {
                constant: self.bias_constant,
                slope_scale: f32::from_bits(self.bias_slope_scale_bits),
                clamp: f32::from_bits(self.bias_clamp_bits),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PipelineKey {
    abi_version: u32,
    appearance_source_hash: [u8; 32],
    appearance_mode: AppearanceMode,
    raster_mode: RasterMode,
    color_format: wgpu::TextureFormat,
    depth: DepthStateKey,
    sample_count: u32,
}

impl PipelineKey {
    fn new(
        appearance: &AppearanceGpuLease,
        raster_mode: RasterMode,
        color_format: wgpu::TextureFormat,
        sample_count: u32,
    ) -> Self {
        Self {
            abi_version: ABI_VERSION,
            appearance_source_hash: appearance.source_hash(),
            appearance_mode: appearance.mode(),
            raster_mode,
            color_format,
            depth: DepthStateKey::REVERSE_Z,
            sample_count,
        }
    }
}

struct PipelineRequest<'a> {
    key: PipelineKey,
    appearance: &'a AppearanceGpuLease,
}

struct PipelineReservation {
    completed: Mutex<bool>,
    completion: Condvar,
}

impl PipelineReservation {
    fn new() -> Self {
        Self {
            completed: Mutex::new(false),
            completion: Condvar::new(),
        }
    }

    fn wait(&self) -> Result<(), Context3DError> {
        let mut completed = self
            .completed
            .lock()
            .map_err(|_| Context3DError::PipelineCacheUnavailable)?;
        while !*completed {
            completed = self
                .completion
                .wait(completed)
                .map_err(|_| Context3DError::PipelineCacheUnavailable)?;
        }
        Ok(())
    }

    fn complete(&self) {
        let mut completed = match self.completed.lock() {
            Ok(completed) => completed,
            Err(poisoned) => poisoned.into_inner(),
        };
        *completed = true;
        self.completion.notify_all();
    }
}

enum PipelineCacheEntry {
    Reserved(Arc<PipelineReservation>),
    Ready(Arc<wgpu::RenderPipeline>),
}

#[derive(Default)]
struct PipelineCache {
    entries: HashMap<PipelineKey, PipelineCacheEntry>,
}

impl PipelineCache {
    fn ready_count(&self) -> usize {
        self.entries
            .values()
            .filter(|entry| matches!(entry, PipelineCacheEntry::Ready(_)))
            .count()
    }
}

struct OwnedPipelineReservation<'appearance> {
    key: PipelineKey,
    appearance: &'appearance AppearanceGpuLease,
    reservation: Arc<PipelineReservation>,
}

struct PipelineReservationBatch<'cache, 'appearance> {
    cache: &'cache Mutex<PipelineCache>,
    owned: Vec<OwnedPipelineReservation<'appearance>>,
    active: bool,
}

impl<'appearance> PipelineReservationBatch<'_, 'appearance> {
    fn is_empty(&self) -> bool {
        self.owned.is_empty()
    }

    fn owned(&self) -> &[OwnedPipelineReservation<'appearance>] {
        &self.owned
    }

    fn publish(mut self, pipelines: Vec<Arc<wgpu::RenderPipeline>>) -> Result<(), Context3DError> {
        if pipelines.len() != self.owned.len() {
            return Err(Context3DError::PipelineCacheUnavailable);
        }

        let mut cache = self
            .cache
            .lock()
            .map_err(|_| Context3DError::PipelineCacheUnavailable)?;
        for owned in &self.owned {
            match cache.entries.get(&owned.key) {
                Some(PipelineCacheEntry::Reserved(reservation))
                    if Arc::ptr_eq(reservation, &owned.reservation) => {}
                _ => return Err(Context3DError::PipelineCacheUnavailable),
            }
        }
        for (owned, pipeline) in self.owned.iter().zip(pipelines) {
            cache
                .entries
                .insert(owned.key, PipelineCacheEntry::Ready(pipeline));
        }
        self.active = false;
        drop(cache);
        for owned in &self.owned {
            owned.reservation.complete();
        }
        Ok(())
    }
}

impl Drop for PipelineReservationBatch<'_, '_> {
    fn drop(&mut self) {
        if !self.active {
            return;
        }

        let mut cache = match self.cache.lock() {
            Ok(cache) => cache,
            Err(poisoned) => poisoned.into_inner(),
        };
        for owned in &self.owned {
            let owns_entry = matches!(
                cache.entries.get(&owned.key),
                Some(PipelineCacheEntry::Reserved(reservation))
                    if Arc::ptr_eq(reservation, &owned.reservation)
            );
            if owns_entry {
                cache.entries.remove(&owned.key);
            }
        }
        drop(cache);
        for owned in &self.owned {
            owned.reservation.complete();
        }
    }
}

enum ValidatedDraw {
    Unindexed,
    Indexed16(wgpu::Buffer),
    Indexed32(wgpu::Buffer),
}

pub(super) struct GpuState3D {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    layouts: BindGroupLayouts3D,
    pipeline_layout: wgpu::PipelineLayout,
    fallback_texture: wgpu::Texture,
    fallback_view: wgpu::TextureView,
    fallback_sampler: wgpu::Sampler,
    layout_contract: GpuLayoutContract3D,
    pipelines: Mutex<PipelineCache>,
}

impl GpuState3D {
    pub(super) fn new(
        gpu: &GpuResources,
        abi: AbiLayout3D,
        policy: PolicyLimits3D,
    ) -> Result<Self, Context3DError> {
        validate_budget(
            PolicyBudget3D::TextureBytes,
            FALLBACK_TEXTURE_BYTES,
            policy.max_texture_bytes,
        )?;
        validate_budget(
            PolicyBudget3D::ResidentTextureBytes,
            FALLBACK_TEXTURE_BYTES,
            policy.max_resident_texture_bytes,
        )?;

        let view = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Halcyon 3D View Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(VIEW_BLOCK_SIZE),
                    },
                    count: None,
                }],
            });
        let object = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Halcyon 3D Object Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(OBJECT_BLOCK_SIZE),
                    },
                    count: None,
                }],
            });
        let appearance = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Halcyon 3D Appearance Bind Group Layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: true,
                            min_binding_size: NonZeroU64::new(APPEARANCE_BLOCK_SIZE),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
        let pipeline_layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Halcyon 3D Canonical Pipeline Layout"),
                bind_group_layouts: &[&view, &object, &appearance],
                push_constant_ranges: &[],
            });

        let fallback_texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Halcyon 3D Opaque White Fallback Texture"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &fallback_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[255, 255, 255, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let fallback_view = fallback_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let fallback_sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Halcyon 3D Fixed Filtering Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        Ok(Self {
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            layouts: BindGroupLayouts3D {
                view,
                object,
                appearance,
            },
            pipeline_layout,
            fallback_texture,
            fallback_view,
            fallback_sampler,
            layout_contract: GpuLayoutContract3D {
                view_min_size: VIEW_BLOCK_SIZE,
                object_min_size: OBJECT_BLOCK_SIZE,
                appearance_min_size: APPEARANCE_BLOCK_SIZE,
                view_dynamic_stride: abi.view_dynamic_stride(),
                object_dynamic_stride: abi.object_dynamic_stride(),
                appearance_dynamic_stride: abi.appearance_dynamic_stride(),
                view_has_dynamic_offset: true,
                object_has_dynamic_offset: true,
                appearance_has_dynamic_offset: true,
                exact_bind_group_count: 3,
            },
            pipelines: Mutex::new(PipelineCache::default()),
        })
    }

    pub(super) fn resident_texture_bytes(&self) -> u64 {
        let _ = &self.fallback_texture;
        FALLBACK_TEXTURE_BYTES
    }

    pub(super) fn pipeline_count(&self) -> Result<u32, Context3DError> {
        let count = self
            .pipelines
            .lock()
            .map_err(|_| Context3DError::PipelineCacheUnavailable)?
            .ready_count();
        u32::try_from(count).map_err(|_| Context3DError::ArithmeticOverflow {
            operation: "representing resident 3D pipeline variants",
        })
    }

    fn prepare_pipelines(
        &self,
        requests: &[PipelineRequest<'_>],
        maximum: u32,
    ) -> Result<Vec<Arc<wgpu::RenderPipeline>>, Context3DError> {
        let mut result = Vec::new();
        result
            .try_reserve_exact(requests.len())
            .map_err(|_| Context3DError::PipelineCacheUnavailable)?;

        loop {
            let reservations = self.reserve_pipeline_misses(requests, maximum)?;
            if !reservations.is_empty() {
                let mut pipelines = Vec::new();
                pipelines
                    .try_reserve_exact(reservations.owned().len())
                    .map_err(|_| Context3DError::PipelineCacheUnavailable)?;
                for owned in reservations.owned() {
                    pipelines.push(self.create_pipeline(owned.key, owned.appearance)?);
                }
                reservations.publish(pipelines)?;
            }

            let waiting = {
                let cache = self
                    .pipelines
                    .lock()
                    .map_err(|_| Context3DError::PipelineCacheUnavailable)?;
                result.clear();
                let mut waiting = None;
                for request in requests {
                    match cache.entries.get(&request.key) {
                        Some(PipelineCacheEntry::Ready(pipeline)) => {
                            result.push(pipeline.clone());
                        }
                        Some(PipelineCacheEntry::Reserved(reservation)) => {
                            waiting = Some(reservation.clone());
                            break;
                        }
                        None => break,
                    }
                }
                if result.len() == requests.len() {
                    return Ok(result);
                }
                waiting
            };

            if let Some(reservation) = waiting {
                reservation.wait()?;
            }
        }
    }

    fn reserve_pipeline_misses<'appearance>(
        &self,
        requests: &[PipelineRequest<'appearance>],
        maximum: u32,
    ) -> Result<PipelineReservationBatch<'_, 'appearance>, Context3DError> {
        let mut missing = Vec::new();
        missing
            .try_reserve_exact(requests.len())
            .map_err(|_| Context3DError::PipelineCacheUnavailable)?;

        let mut cache = self
            .pipelines
            .lock()
            .map_err(|_| Context3DError::PipelineCacheUnavailable)?;
        for request in requests {
            if !cache.entries.contains_key(&request.key)
                && !missing
                    .iter()
                    .any(|(key, _): &(PipelineKey, &AppearanceGpuLease)| *key == request.key)
            {
                missing.push((request.key, request.appearance));
            }
        }

        let requested = cache.entries.len().checked_add(missing.len()).ok_or(
            Context3DError::PolicyBudgetExceeded {
                budget: PolicyBudget3D::PipelineVariants,
                requested: u64::MAX,
                maximum: u64::from(maximum),
            },
        )?;
        validate_budget(
            PolicyBudget3D::PipelineVariants,
            u64::try_from(requested).map_err(|_| Context3DError::ArithmeticOverflow {
                operation: "representing requested 3D pipeline variants",
            })?,
            u64::from(maximum),
        )?;
        cache
            .entries
            .try_reserve(missing.len())
            .map_err(|_| Context3DError::PipelineCacheUnavailable)?;
        let mut owned = Vec::new();
        owned
            .try_reserve_exact(missing.len())
            .map_err(|_| Context3DError::PipelineCacheUnavailable)?;
        for (key, appearance) in missing {
            let reservation = Arc::new(PipelineReservation::new());
            cache
                .entries
                .insert(key, PipelineCacheEntry::Reserved(reservation.clone()));
            owned.push(OwnedPipelineReservation {
                key,
                appearance,
                reservation,
            });
        }
        drop(cache);

        Ok(PipelineReservationBatch {
            cache: &self.pipelines,
            owned,
            active: true,
        })
    }

    fn create_pipeline(
        &self,
        key: PipelineKey,
        appearance: &AppearanceGpuLease,
    ) -> Result<Arc<wgpu::RenderPipeline>, Context3DError> {
        let (vertex_module, fragment_module) =
            appearance.materialize_shader_modules(&self.device)?;
        let pipeline = Arc::new(
            self.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Halcyon 3D Canonical Render Pipeline"),
                    layout: Some(&self.pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &vertex_module,
                        entry_point: Some(VERTEX_ENTRY_POINT_NAME),
                        buffers: &[wgpu::VertexBufferLayout {
                            array_stride: CANONICAL_VERTEX_STRIDE,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &VERTEX_ATTRIBUTES,
                        }],
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &fragment_module,
                        entry_point: Some(FRAGMENT_ENTRY_POINT_NAME),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: key.color_format,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: Default::default(),
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        strip_index_format: None,
                        front_face: wgpu::FrontFace::Ccw,
                        cull_mode: key
                            .raster_mode
                            .culls_back_faces()
                            .then_some(wgpu::Face::Back),
                        ..Default::default()
                    },
                    depth_stencil: Some(key.depth.as_wgpu()),
                    multisample: wgpu::MultisampleState {
                        count: key.sample_count,
                        mask: !0,
                        alpha_to_coverage_enabled: false,
                    },
                    multiview: None,
                    cache: None,
                }),
        );
        #[cfg(test)]
        super::audit::record_pipeline();
        Ok(pipeline)
    }
}

fn validate_budget(
    budget: PolicyBudget3D,
    requested: u64,
    maximum: u64,
) -> Result<(), Context3DError> {
    if requested > maximum {
        return Err(Context3DError::PolicyBudgetExceeded {
            budget,
            requested,
            maximum,
        });
    }
    Ok(())
}

#[derive(Clone)]
#[allow(dead_code)]
struct UniformPackingProof {
    view: ViewBlockBytes,
    objects: Vec<ObjectBlockBytes>,
    appearances: Vec<AppearanceBlockBytes>,
    object_offsets: Vec<u32>,
    appearance_offsets: Vec<u32>,
}

struct PackedUniforms {
    view_bytes: Vec<u8>,
    object_bytes: Vec<u8>,
    appearance_bytes: Vec<u8>,
    object_offsets: Vec<u32>,
    appearance_offsets: Vec<u32>,
    object_scratch: Vec<ObjectBlockBytes>,
    object_changed: Vec<bool>,
    view_changed: bool,
    proof: UniformPackingProof,
}

impl PackedUniforms {
    fn new(
        context: &Context3D,
        snapshot: &RenderSnapshot,
        model: &ModelState,
        view: ViewDescriptor3,
        render_origin: WorldPoint3,
        width: u32,
        height: u32,
    ) -> Result<Self, HeadlessRaster3DError> {
        let abi = context.abi_layout();
        validate_model(snapshot, model)?;
        let packet_count = snapshot.draw_packets().len();
        let object_allocation_count = packet_count.max(1);
        let appearance_allocation_count = packet_count.max(1);
        let mut view_bytes = zeroed_uniform_bytes(
            abi.view_dynamic_stride(),
            "view",
            context.limits().hard.max_buffer_size,
        )?;
        let object_size = checked_uniform_arena_size(
            abi.object_dynamic_stride(),
            object_allocation_count,
            context.limits().hard.max_buffer_size,
        )?;
        let appearance_size = checked_uniform_arena_size(
            abi.appearance_dynamic_stride(),
            appearance_allocation_count,
            context.limits().hard.max_buffer_size,
        )?;
        let dynamic_storage_bytes = abi.view_dynamic_stride().checked_add(object_size).ok_or(
            Context3DError::ArithmeticOverflow {
                operation: "sizing retained 3D dynamic uniform storage",
            },
        )?;
        validate_budget(
            PolicyBudget3D::DynamicStorageBytesPerTarget,
            dynamic_storage_bytes,
            context.limits().policy.max_dynamic_storage_bytes_per_target,
        )?;
        validate_budget(
            PolicyBudget3D::DynamicUploadBytesPerFrame,
            dynamic_storage_bytes,
            context.limits().policy.max_dynamic_upload_bytes_per_frame,
        )?;
        let mut object_bytes =
            zeroed_uniform_bytes(object_size, "object", context.limits().hard.max_buffer_size)?;
        let mut appearance_bytes = zeroed_uniform_bytes(
            appearance_size,
            "appearance",
            context.limits().hard.max_buffer_size,
        )?;
        let mut object_offsets = Vec::new();
        let mut appearance_offsets = Vec::new();
        let mut object_blocks = Vec::new();
        let mut object_scratch = Vec::new();
        let mut object_changed = Vec::new();
        let mut appearance_blocks = Vec::new();
        object_offsets
            .try_reserve_exact(packet_count)
            .map_err(|_| HeadlessRaster3DError::UniformStorageUnavailable {
                block: "object offsets",
                bytes: object_size,
            })?;
        appearance_offsets
            .try_reserve_exact(packet_count)
            .map_err(|_| HeadlessRaster3DError::UniformStorageUnavailable {
                block: "appearance offsets",
                bytes: appearance_size,
            })?;
        object_blocks.try_reserve_exact(packet_count).map_err(|_| {
            HeadlessRaster3DError::UniformStorageUnavailable {
                block: "object proof",
                bytes: object_size,
            }
        })?;
        object_scratch
            .try_reserve_exact(packet_count)
            .map_err(|_| HeadlessRaster3DError::UniformStorageUnavailable {
                block: "object scratch",
                bytes: object_size,
            })?;
        object_changed
            .try_reserve_exact(packet_count)
            .map_err(|_| HeadlessRaster3DError::UniformStorageUnavailable {
                block: "object change flags",
                bytes: object_size,
            })?;
        appearance_blocks
            .try_reserve_exact(packet_count)
            .map_err(|_| HeadlessRaster3DError::UniformStorageUnavailable {
                block: "appearance proof",
                bytes: appearance_size,
            })?;

        let matrices = view.prepared_matrices(render_origin, width, height)?;
        let camera = view
            .pose()
            .translation()
            .render_relative_to(render_origin)?;
        let view_block = ViewBlockBytes::new(
            matrices.view_projection().columns(),
            [camera.x(), camera.y(), camera.z()],
        );
        view_bytes[..VIEW_BLOCK_SIZE as usize].copy_from_slice(bytemuck::bytes_of(&view_block));

        for (index, placement) in model.placements().iter().copied().enumerate() {
            let transform = placement.checked_transform(render_origin)?;
            let normal = transform.normal_to_world().columns();
            let object_block = ObjectBlockBytes::new(
                transform.model_to_render().columns(),
                [
                    [normal[0][0], normal[0][1], normal[0][2], 0.0],
                    [normal[1][0], normal[1][1], normal[1][2], 0.0],
                    [normal[2][0], normal[2][1], normal[2][2], 0.0],
                ],
            );
            let appearance_block = AppearanceBlockBytes::new(DEFAULT_COLOR_FACTOR);
            let object_offset = checked_dynamic_offset(abi.object_dynamic_stride(), index)?;
            let appearance_offset = checked_dynamic_offset(abi.appearance_dynamic_stride(), index)?;
            let object_start = object_offset as usize;
            let appearance_start = appearance_offset as usize;
            object_bytes[object_start..object_start + OBJECT_BLOCK_SIZE as usize]
                .copy_from_slice(bytemuck::bytes_of(&object_block));
            appearance_bytes[appearance_start..appearance_start + APPEARANCE_BLOCK_SIZE as usize]
                .copy_from_slice(bytemuck::bytes_of(&appearance_block));
            object_offsets.push(object_offset);
            appearance_offsets.push(appearance_offset);
            object_blocks.push(object_block);
            object_scratch.push(object_block);
            object_changed.push(false);
            appearance_blocks.push(appearance_block);
        }

        let proof = UniformPackingProof {
            view: view_block,
            objects: object_blocks,
            appearances: appearance_blocks,
            object_offsets: object_offsets.clone(),
            appearance_offsets: appearance_offsets.clone(),
        };
        Ok(Self {
            view_bytes,
            object_bytes,
            appearance_bytes,
            object_offsets,
            appearance_offsets,
            object_scratch,
            object_changed,
            view_changed: false,
            proof,
        })
    }

    fn rewrite_dynamic(
        &mut self,
        context: &Context3D,
        snapshot: &RenderSnapshot,
        model: &ModelState,
        view: ViewDescriptor3,
        render_origin: WorldPoint3,
        width: u32,
        height: u32,
    ) -> Result<u64, HeadlessRaster3DError> {
        validate_model(snapshot, model)?;
        let matrices = view.prepared_matrices(render_origin, width, height)?;
        let camera = view
            .pose()
            .translation()
            .render_relative_to(render_origin)?;
        let view_block = ViewBlockBytes::new(
            matrices.view_projection().columns(),
            [camera.x(), camera.y(), camera.z()],
        );
        for (index, placement) in model.placements().iter().copied().enumerate() {
            let transform = placement.checked_transform(render_origin)?;
            let normal = transform.normal_to_world().columns();
            let object_block = ObjectBlockBytes::new(
                transform.model_to_render().columns(),
                [
                    [normal[0][0], normal[0][1], normal[0][2], 0.0],
                    [normal[1][0], normal[1][1], normal[1][2], 0.0],
                    [normal[2][0], normal[2][1], normal[2][2], 0.0],
                ],
            );
            self.object_scratch[index] = object_block;
            self.object_changed[index] =
                bytemuck::bytes_of(&object_block) != bytemuck::bytes_of(&self.proof.objects[index]);
        }

        let view_changed = bytemuck::bytes_of(&view_block) != bytemuck::bytes_of(&self.proof.view);
        let mut upload_bytes = if view_changed { VIEW_BLOCK_SIZE } else { 0 };
        for changed in &self.object_changed {
            if *changed {
                upload_bytes = upload_bytes.checked_add(OBJECT_BLOCK_SIZE).ok_or(
                    Context3DError::ArithmeticOverflow {
                        operation: "counting changed 3D dynamic uniform upload bytes",
                    },
                )?;
            }
        }
        validate_budget(
            PolicyBudget3D::DynamicUploadBytesPerFrame,
            upload_bytes,
            context.limits().policy.max_dynamic_upload_bytes_per_frame,
        )?;

        self.view_changed = view_changed;
        if view_changed {
            self.view_bytes[..VIEW_BLOCK_SIZE as usize]
                .copy_from_slice(bytemuck::bytes_of(&view_block));
            self.proof.view = view_block;
        }
        for (index, object_block) in self.object_scratch.iter().copied().enumerate() {
            if !self.object_changed[index] {
                continue;
            }
            let object_start = self.object_offsets[index] as usize;
            self.object_bytes[object_start..object_start + OBJECT_BLOCK_SIZE as usize]
                .copy_from_slice(bytemuck::bytes_of(&object_block));
            self.proof.objects[index] = object_block;
        }
        Ok(upload_bytes)
    }

    fn dynamic_storage_bytes(&self) -> Result<u64, Context3DError> {
        u64::try_from(self.view_bytes.len())
            .ok()
            .and_then(|view| {
                u64::try_from(self.object_bytes.len())
                    .ok()
                    .and_then(|object| view.checked_add(object))
            })
            .ok_or(Context3DError::ArithmeticOverflow {
                operation: "counting retained 3D dynamic uniform storage bytes",
            })
    }

    fn upload_bytes(&self) -> Result<u64, Context3DError> {
        self.dynamic_storage_bytes()?
            .checked_add(u64::try_from(self.appearance_bytes.len()).map_err(|_| {
                Context3DError::ArithmeticOverflow {
                    operation: "counting 3D appearance uniform upload bytes",
                }
            })?)
            .ok_or(Context3DError::ArithmeticOverflow {
                operation: "counting 3D uniform upload bytes",
            })
    }

    fn retained_cpu_staging_bytes(&self) -> Result<u64, Context3DError> {
        let mut bytes = 0_u64;
        for (count, element_size) in [
            (self.view_bytes.len(), std::mem::size_of::<u8>()),
            (self.object_bytes.len(), std::mem::size_of::<u8>()),
            (self.appearance_bytes.len(), std::mem::size_of::<u8>()),
            (self.object_offsets.len(), std::mem::size_of::<u32>()),
            (self.appearance_offsets.len(), std::mem::size_of::<u32>()),
            (
                self.object_scratch.len(),
                std::mem::size_of::<ObjectBlockBytes>(),
            ),
            (
                self.proof.objects.len(),
                std::mem::size_of::<ObjectBlockBytes>(),
            ),
            (
                self.proof.appearances.len(),
                std::mem::size_of::<AppearanceBlockBytes>(),
            ),
            (self.proof.object_offsets.len(), std::mem::size_of::<u32>()),
            (
                self.proof.appearance_offsets.len(),
                std::mem::size_of::<u32>(),
            ),
        ] {
            bytes = checked_accumulate_payload_bytes(bytes, count, element_size)?;
        }
        let changed_flag_bytes =
            self.object_changed
                .len()
                .checked_add(7)
                .ok_or(Context3DError::ArithmeticOverflow {
                    operation: "sizing retained 3D object change flags",
                })?
                / 8;
        bytes = checked_accumulate_payload_bytes(bytes, changed_flag_bytes, 1)?;
        bytes = bytes
            .checked_add(
                u64::try_from(std::mem::size_of::<ViewBlockBytes>()).map_err(|_| {
                    Context3DError::ArithmeticOverflow {
                        operation: "representing retained 3D view proof bytes",
                    }
                })?,
            )
            .ok_or(Context3DError::ArithmeticOverflow {
                operation: "counting retained 3D CPU staging bytes",
            })?;
        Ok(bytes)
    }
}

fn retained_prepared_cpu_bytes(
    packed: &PackedUniforms,
    packet_count: usize,
) -> Result<u64, Context3DError> {
    let mut bytes = packed.retained_cpu_staging_bytes()?;
    for element_size in [
        std::mem::size_of::<wgpu::BindGroup>(),
        std::mem::size_of::<Option<AppearanceTextureGpuLease>>(),
        std::mem::size_of::<Arc<wgpu::RenderPipeline>>(),
        std::mem::size_of::<GeometryGpuLease>(),
        std::mem::size_of::<ValidatedDraw>(),
    ] {
        bytes = checked_accumulate_payload_bytes(bytes, packet_count, element_size)?;
    }
    Ok(bytes)
}

fn checked_accumulate_payload_bytes(
    current: u64,
    count: usize,
    element_size: usize,
) -> Result<u64, Context3DError> {
    let count = u64::try_from(count).map_err(|_| Context3DError::ArithmeticOverflow {
        operation: "representing retained 3D CPU staging element count",
    })?;
    let element_size =
        u64::try_from(element_size).map_err(|_| Context3DError::ArithmeticOverflow {
            operation: "representing retained 3D CPU staging element size",
        })?;
    let added = count
        .checked_mul(element_size)
        .ok_or(Context3DError::ArithmeticOverflow {
            operation: "sizing retained 3D CPU staging payload",
        })?;
    current
        .checked_add(added)
        .ok_or(Context3DError::ArithmeticOverflow {
            operation: "counting retained 3D CPU staging bytes",
        })
}

fn validate_model(
    snapshot: &RenderSnapshot,
    model: &ModelState,
) -> Result<(), HeadlessRaster3DError> {
    if !model.matches_snapshot(snapshot) {
        return Err(ModelStateError::StructuralIdentityMismatch.into());
    }
    if snapshot.draw_packets().len() != model.placements().len() {
        return Err(HeadlessRaster3DError::SnapshotInvariant);
    }
    Ok(())
}

fn checked_uniform_arena_size(
    stride: u64,
    count: usize,
    maximum: u64,
) -> Result<u64, HeadlessRaster3DError> {
    let count = u64::try_from(count).map_err(|_| Context3DError::ArithmeticOverflow {
        operation: "representing 3D uniform allocation count",
    })?;
    let size = stride
        .checked_mul(count)
        .ok_or(Context3DError::ArithmeticOverflow {
            operation: "sizing 3D uniform arena",
        })?;
    if size > maximum {
        return Err(Context3DError::HardDeviceLimitExceeded {
            limit: super::HardLimit3D::BufferSize,
            requested: size,
            maximum,
        }
        .into());
    }
    Ok(size)
}

fn zeroed_uniform_bytes(
    size: u64,
    block: &'static str,
    maximum: u64,
) -> Result<Vec<u8>, HeadlessRaster3DError> {
    if size > maximum {
        return Err(Context3DError::HardDeviceLimitExceeded {
            limit: super::HardLimit3D::BufferSize,
            requested: size,
            maximum,
        }
        .into());
    }
    let size_usize = usize::try_from(size)
        .map_err(|_| HeadlessRaster3DError::UniformStorageUnavailable { block, bytes: size })?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(size_usize)
        .map_err(|_| HeadlessRaster3DError::UniformStorageUnavailable { block, bytes: size })?;
    bytes.resize(size_usize, 0);
    Ok(bytes)
}

fn checked_dynamic_offset(stride: u64, index: usize) -> Result<u32, HeadlessRaster3DError> {
    let index = u64::try_from(index).map_err(|_| Context3DError::ArithmeticOverflow {
        operation: "representing 3D uniform offset index",
    })?;
    let offset = stride
        .checked_mul(index)
        .ok_or(Context3DError::ArithmeticOverflow {
            operation: "computing 3D dynamic uniform offset",
        })?;
    u32::try_from(offset).map_err(|_| HeadlessRaster3DError::DynamicOffsetOutOfRange { offset })
}

#[derive(Clone, Copy)]
struct ValidatedTarget {
    extent: wgpu::Extent3d,
    format: wgpu::TextureFormat,
    sample_count: u32,
    active_target_pixels: u64,
    attachment_bytes: u64,
}

#[derive(Clone, Copy)]
pub(super) struct Viewport3DRasterTarget {
    validated: ValidatedTarget,
}

impl Viewport3DRasterTarget {
    pub(super) const fn extent(self) -> wgpu::Extent3d {
        self.validated.extent
    }

    pub(super) const fn format(self) -> wgpu::TextureFormat {
        self.validated.format
    }

    pub(super) const fn sample_count(self) -> u32 {
        self.validated.sample_count
    }

    pub(super) const fn active_target_pixels(self) -> u64 {
        self.validated.active_target_pixels
    }

    pub(super) const fn attachment_bytes(self) -> u64 {
        self.validated.attachment_bytes
    }
}

pub(super) fn validate_viewport_raster_target(
    context: &Context3D,
    width: u32,
    height: u32,
    sample_count: u32,
) -> Result<Viewport3DRasterTarget, HeadlessRaster3DError> {
    validate_target(context, width, height, sample_count, 2)
        .map(|validated| Viewport3DRasterTarget { validated })
}

fn validate_target(
    context: &Context3D,
    width: u32,
    height: u32,
    sample_count: u32,
    color_attachment_copies: u32,
) -> Result<ValidatedTarget, HeadlessRaster3DError> {
    if width == 0 || height == 0 {
        return Err(HeadlessRaster3DError::InactiveExtent { width, height });
    }
    if !matches!(sample_count, 1 | 4) {
        return Err(HeadlessRaster3DError::UnsupportedSampleCount {
            requested: sample_count,
        });
    }
    let requested_dimension = width.max(height);
    if requested_dimension > context.limits().hard.max_texture_dimension_2d {
        return Err(Context3DError::HardDeviceLimitExceeded {
            limit: super::HardLimit3D::TextureDimension2D,
            requested: u64::from(requested_dimension),
            maximum: u64::from(context.limits().hard.max_texture_dimension_2d),
        }
        .into());
    }
    validate_budget(
        PolicyBudget3D::TargetDimension2D,
        u64::from(requested_dimension),
        u64::from(context.limits().policy.max_target_dimension_2d),
    )?;

    let format = context.surface_format();
    let required_usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    let color_features = format.guaranteed_format_features(wgpu::Features::empty());
    if !color_features.allowed_usages.contains(required_usage)
        || !color_features.flags.sample_count_supported(sample_count)
        || (sample_count == 4
            && !color_features
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE))
    {
        return Err(HeadlessRaster3DError::UnsupportedTargetFormat {
            format,
            sample_count,
        });
    }
    let depth_features = DEPTH_FORMAT.guaranteed_format_features(wgpu::Features::empty());
    if !depth_features
        .allowed_usages
        .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
        || !depth_features.flags.sample_count_supported(sample_count)
    {
        return Err(HeadlessRaster3DError::UnsupportedDepthFormat { sample_count });
    }
    if format.block_dimensions() != (1, 1) {
        return Err(HeadlessRaster3DError::UnsupportedTargetFormat {
            format,
            sample_count,
        });
    }
    let color_bytes = u64::from(format.block_copy_size(None).ok_or(
        HeadlessRaster3DError::UnsupportedTargetFormat {
            format,
            sample_count,
        },
    )?);
    let pixels = u64::from(width).checked_mul(u64::from(height)).ok_or(
        Context3DError::ArithmeticOverflow {
            operation: "counting 3D target pixels",
        },
    )?;
    validate_budget(
        PolicyBudget3D::ActiveTargetPixels,
        pixels,
        context.limits().policy.max_active_target_pixels,
    )?;
    let single_color =
        pixels
            .checked_mul(color_bytes)
            .ok_or(Context3DError::ArithmeticOverflow {
                operation: "sizing 3D color attachment",
            })?;
    let depth = pixels
        .checked_mul(4)
        .and_then(|bytes| bytes.checked_mul(u64::from(sample_count)))
        .ok_or(Context3DError::ArithmeticOverflow {
            operation: "sizing 3D depth attachment",
        })?;
    let multisample_color = if sample_count == 4 {
        single_color
            .checked_mul(4)
            .ok_or(Context3DError::ArithmeticOverflow {
                operation: "sizing 3D multisample color attachment",
            })?
    } else {
        0
    };
    for attachment in [single_color, depth, multisample_color] {
        validate_budget(
            PolicyBudget3D::SingleTargetAttachmentBytes,
            attachment,
            context.limits().policy.max_single_target_attachment_bytes,
        )?;
    }
    let retained_color = single_color
        .checked_mul(u64::from(color_attachment_copies))
        .ok_or(Context3DError::ArithmeticOverflow {
            operation: "sizing retained 3D color attachments",
        })?;
    let total = retained_color
        .checked_add(depth)
        .and_then(|bytes| bytes.checked_add(multisample_color))
        .ok_or(Context3DError::ArithmeticOverflow {
            operation: "sizing total 3D target attachments",
        })?;
    validate_budget(
        PolicyBudget3D::TotalAttachmentBytes,
        total,
        context.limits().policy.max_total_attachment_bytes,
    )?;

    Ok(ValidatedTarget {
        extent: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        format,
        sample_count,
        active_target_pixels: pixels,
        attachment_bytes: total,
    })
}

struct UniformBindings {
    view: wgpu::BindGroup,
    object: wgpu::BindGroup,
    appearances: Vec<wgpu::BindGroup>,
    view_buffer: wgpu::Buffer,
    object_buffer: wgpu::Buffer,
    _appearance_buffer: wgpu::Buffer,
}

impl UniformBindings {
    fn new(
        gpu: &GpuState3D,
        packed: &PackedUniforms,
        appearance_resources: &[Option<AppearanceTextureGpuLease>],
    ) -> Result<Self, Context3DError> {
        let view_buffer = gpu
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Halcyon 3D View Uniform Arena"),
                contents: &packed.view_bytes,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let object_buffer = gpu
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Halcyon 3D Object Uniform Arena"),
                contents: &packed.object_bytes,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let appearance_buffer = gpu
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Halcyon 3D Appearance Uniform Arena"),
                contents: &packed.appearance_bytes,
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let view = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Halcyon 3D View Bind Group"),
            layout: &gpu.layouts.view,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &view_buffer,
                    offset: 0,
                    size: NonZeroU64::new(VIEW_BLOCK_SIZE),
                }),
            }],
        });
        let object = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Halcyon 3D Object Bind Group"),
            layout: &gpu.layouts.object,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &object_buffer,
                    offset: 0,
                    size: NonZeroU64::new(OBJECT_BLOCK_SIZE),
                }),
            }],
        });
        let mut appearances = Vec::new();
        appearances
            .try_reserve_exact(appearance_resources.len())
            .map_err(|_| Context3DError::AppearanceCacheUnavailable)?;
        for resource in appearance_resources {
            let (texture_view, sampler) = match resource {
                Some(resource) => (resource.texture_view(), resource.sampler()),
                None => (&gpu.fallback_view, &gpu.fallback_sampler),
            };
            appearances.push(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Halcyon 3D Appearance Bind Group"),
                layout: &gpu.layouts.appearance,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &appearance_buffer,
                            offset: 0,
                            size: NonZeroU64::new(APPEARANCE_BLOCK_SIZE),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(texture_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            }));
        }
        #[cfg(test)]
        {
            super::audit::record_gpu_buffers(3);
            super::audit::record_dynamic_resources(2, 2);
        }
        Ok(Self {
            view,
            object,
            appearances,
            view_buffer,
            object_buffer,
            _appearance_buffer: appearance_buffer,
        })
    }

    fn write_dynamic(&self, gpu: &GpuState3D, packed: &PackedUniforms) {
        // wgpu copies each write into staging and prepends its transfer to the next submission.
        // One Queue executes submissions in order, so prior draws finish before this transfer and
        // the following draw observes it. One retained dynamic slot per target is therefore safe.
        if packed.view_changed {
            gpu.queue.write_buffer(
                &self.view_buffer,
                0,
                &packed.view_bytes[..VIEW_BLOCK_SIZE as usize],
            );
        }
        for (index, changed) in packed.object_changed.iter().copied().enumerate() {
            if !changed {
                continue;
            }
            let object_start = packed.object_offsets[index] as usize;
            gpu.queue.write_buffer(
                &self.object_buffer,
                u64::from(packed.object_offsets[index]),
                &packed.object_bytes[object_start..object_start + OBJECT_BLOCK_SIZE as usize],
            );
        }
    }
}

pub(super) struct PreparedRaster3D {
    _raster_gpu: Arc<GpuState3D>,
    dynamic_storage: Option<DynamicStorageLease3D>,
    snapshot: RenderSnapshot,
    target: ValidatedTarget,
    packed: PackedUniforms,
    uniform_bindings: UniformBindings,
    _appearance_resources: Vec<Option<AppearanceTextureGpuLease>>,
    pipelines: Vec<Arc<wgpu::RenderPipeline>>,
    geometries: Vec<GeometryGpuLease>,
    draws: Vec<ValidatedDraw>,
}

impl PreparedRaster3D {
    pub(super) fn matches_structure(&self, snapshot: &RenderSnapshot) -> bool {
        self.snapshot.same_identity(snapshot)
    }

    pub(super) fn retire_after_submitted_work(mut self) {
        let Some(dynamic_storage) = self.dynamic_storage.take() else {
            return;
        };
        // The buffers may outlive their Rust handles while submitted work is in flight.
        // Keep their aggregate budget charged until the queue confirms completion.
        let queue = self._raster_gpu.queue.clone();
        queue.on_submitted_work_done(move || drop(dynamic_storage));
    }

    pub(super) fn update_dynamic(
        &mut self,
        context: &Context3D,
        model: &ModelState,
        view: ViewDescriptor3,
        render_origin: WorldPoint3,
    ) -> Result<(), HeadlessRaster3DError> {
        let bytes_written = self.packed.rewrite_dynamic(
            context,
            &self.snapshot,
            model,
            view,
            render_origin,
            self.target.extent.width,
            self.target.extent.height,
        )?;
        self.uniform_bindings
            .write_dynamic(&self._raster_gpu, &self.packed);
        #[cfg(test)]
        if bytes_written != 0 {
            super::audit::record_dynamic_write(bytes_written);
        }
        #[cfg(not(test))]
        let _ = bytes_written;
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn dynamic_storage_bytes_for_test(&self) -> u64 {
        self.packed.dynamic_storage_bytes().unwrap_or(u64::MAX)
    }

    #[cfg(test)]
    pub(super) fn dynamic_bytes_for_test(&self) -> (Vec<u8>, Vec<u8>) {
        (
            self.packed.view_bytes.clone(),
            self.packed.object_bytes.clone(),
        )
    }

    pub(super) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        back_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
        multisample_view: Option<&wgpu::TextureView>,
    ) {
        debug_assert_eq!(self.target.sample_count == 4, multisample_view.is_some());
        let color_view = multisample_view.unwrap_or(back_view);
        let resolve_target = multisample_view.map(|_| back_view);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Halcyon 3D Offscreen Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color_view,
                resolve_target,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            occlusion_query_set: None,
            timestamp_writes: None,
        });
        pass.set_bind_group(0, &self.uniform_bindings.view, &[0]);
        for (index, ((pipeline, geometry), draw)) in self
            .pipelines
            .iter()
            .zip(&self.geometries)
            .zip(&self.draws)
            .enumerate()
        {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(
                1,
                &self.uniform_bindings.object,
                &[self.packed.object_offsets[index]],
            );
            pass.set_bind_group(
                2,
                &self.uniform_bindings.appearances[index],
                &[self.packed.appearance_offsets[index]],
            );
            pass.set_vertex_buffer(0, geometry.vertex_buffer().slice(..));
            match draw {
                ValidatedDraw::Unindexed => pass.draw(0..geometry.vertex_count(), 0..1),
                ValidatedDraw::Indexed16(index_buffer) => {
                    pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                    pass.draw_indexed(0..geometry.index_count(), 0, 0..1);
                }
                ValidatedDraw::Indexed32(index_buffer) => {
                    pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..geometry.index_count(), 0, 0..1);
                }
            }
        }
    }
}

pub(super) fn prepare_viewport_snapshot_raster(
    context: &Context3D,
    snapshot: &RenderSnapshot,
    model: &ModelState,
    view: ViewDescriptor3,
    render_origin: WorldPoint3,
    target: Viewport3DRasterTarget,
) -> Result<PreparedRaster3D, HeadlessRaster3DError> {
    prepare_snapshot_raster(
        context,
        snapshot,
        model,
        view,
        render_origin,
        target.validated,
    )
}

fn prepare_snapshot_raster(
    context: &Context3D,
    snapshot: &RenderSnapshot,
    model: &ModelState,
    view: ViewDescriptor3,
    render_origin: WorldPoint3,
    target: ValidatedTarget,
) -> Result<PreparedRaster3D, HeadlessRaster3DError> {
    if !context.same_resource_family(snapshot.context()) {
        return Err(Context3DError::ContextMismatch.into());
    }
    if snapshot.draw_packets().len() != snapshot.committed_packets().len() {
        return Err(HeadlessRaster3DError::SnapshotInvariant);
    }
    validate_model(snapshot, model)?;
    let packed = PackedUniforms::new(
        context,
        snapshot,
        model,
        view,
        render_origin,
        target.extent.width,
        target.extent.height,
    )?;
    let dynamic_storage_bytes = packed.dynamic_storage_bytes()?;
    let dynamic_object_capacity =
        u64::try_from(snapshot.draw_packets().len().max(1)).map_err(|_| {
            Context3DError::ArithmeticOverflow {
                operation: "representing retained 3D dynamic object capacity",
            }
        })?;
    let retained_cpu_bytes = retained_prepared_cpu_bytes(&packed, snapshot.draw_packets().len())?;
    let dynamic_storage = context.reserve_dynamic_storage(
        dynamic_storage_bytes,
        dynamic_object_capacity,
        1,
        retained_cpu_bytes,
    )?;
    let mut upload_budget = context.begin_preparation_upload_budget();
    upload_budget.consume(packed.upload_bytes()?)?;

    let mut appearances = Vec::new();
    appearances
        .try_reserve_exact(snapshot.committed_packets().len())
        .map_err(|_| Context3DError::AppearanceCacheUnavailable)?;
    for packet in snapshot.committed_packets() {
        appearances.push(context.admit_appearance_lease(
            packet.appearance(),
            packet.geometry().descriptor().semantics(),
        )?);
    }

    let mut pipeline_requests = Vec::new();
    pipeline_requests
        .try_reserve_exact(appearances.len())
        .map_err(|_| Context3DError::PipelineCacheUnavailable)?;
    for (descriptor, appearance) in snapshot.draw_packets().iter().zip(&appearances) {
        pipeline_requests.push(PipelineRequest {
            key: PipelineKey::new(
                appearance,
                descriptor.raster_mode(),
                target.format,
                target.sample_count,
            ),
            appearance,
        });
    }

    let raster_gpu = context.raster_gpu()?;
    let mut appearance_resources = Vec::new();
    appearance_resources
        .try_reserve_exact(appearances.len())
        .map_err(|_| Context3DError::AppearanceCacheUnavailable)?;
    for appearance in &appearances {
        appearance_resources
            .push(context.materialize_appearance_binding(appearance, &mut upload_budget)?);
    }
    let pipelines = raster_gpu.prepare_pipelines(
        &pipeline_requests,
        context.limits().policy.max_pipeline_variants,
    )?;

    let mut geometries = Vec::new();
    geometries
        .try_reserve_exact(snapshot.committed_packets().len())
        .map_err(|_| Context3DError::GeometryCacheUnavailable)?;
    for packet in snapshot.committed_packets() {
        geometries.push(context.materialize_geometry_lease(packet.geometry(), &mut upload_budget)?);
    }

    let mut draws = Vec::new();
    draws
        .try_reserve_exact(geometries.len())
        .map_err(|_| Context3DError::GeometryCacheUnavailable)?;
    for geometry in &geometries {
        let draw = match (geometry.index_format(), geometry.index_buffer()) {
            (CanonicalIndexFormat::Unindexed, None) => ValidatedDraw::Unindexed,
            (CanonicalIndexFormat::Uint16, Some(index_buffer)) => {
                ValidatedDraw::Indexed16(index_buffer.clone())
            }
            (CanonicalIndexFormat::Uint32, Some(index_buffer)) => {
                ValidatedDraw::Indexed32(index_buffer.clone())
            }
            _ => return Err(HeadlessRaster3DError::SnapshotInvariant),
        };
        draws.push(draw);
    }

    let uniform_bindings = UniformBindings::new(&raster_gpu, &packed, &appearance_resources)?;
    #[cfg(test)]
    {
        super::audit::record_structural_preparation();
        super::audit::record_dynamic_write(packed.dynamic_storage_bytes()?);
    }
    Ok(PreparedRaster3D {
        _raster_gpu: raster_gpu,
        dynamic_storage: Some(dynamic_storage),
        snapshot: snapshot.clone(),
        target,
        packed,
        uniform_bindings,
        _appearance_resources: appearance_resources,
        pipelines,
        geometries,
        draws,
    })
}

#[allow(dead_code)]
pub(crate) struct HeadlessRasterOutput {
    texture: wgpu::Texture,
    extent: [u32; 2],
    format: wgpu::TextureFormat,
    sample_count: u32,
    layout_contract: GpuLayoutContract3D,
    uniform_proof: UniformPackingProof,
}

impl HeadlessRasterOutput {
    #[cfg(test)]
    pub(crate) const fn extent(&self) -> [u32; 2] {
        self.extent
    }

    #[cfg(test)]
    pub(crate) const fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    #[cfg(test)]
    pub(crate) const fn sample_count(&self) -> u32 {
        self.sample_count
    }

    #[cfg(test)]
    pub(crate) const fn layout_contract(&self) -> GpuLayoutContract3D {
        self.layout_contract
    }

    #[cfg(test)]
    pub(crate) fn object_offsets(&self) -> &[u32] {
        &self.uniform_proof.object_offsets
    }

    #[cfg(test)]
    pub(crate) fn appearance_offsets(&self) -> &[u32] {
        &self.uniform_proof.appearance_offsets
    }

    #[cfg(test)]
    pub(crate) const fn view_block(&self) -> ViewBlockBytes {
        self.uniform_proof.view
    }

    #[cfg(test)]
    pub(crate) fn object_blocks(&self) -> &[ObjectBlockBytes] {
        &self.uniform_proof.objects
    }

    #[cfg(test)]
    pub(crate) fn appearance_blocks(&self) -> &[AppearanceBlockBytes] {
        &self.uniform_proof.appearances
    }

    #[cfg(test)]
    pub(crate) fn readback_rgba8(
        &self,
        gpu: &GpuResources,
    ) -> Result<Vec<[u8; 4]>, HeadlessRaster3DError> {
        if !matches!(
            self.format,
            wgpu::TextureFormat::Rgba8Unorm
                | wgpu::TextureFormat::Rgba8UnormSrgb
                | wgpu::TextureFormat::Bgra8Unorm
                | wgpu::TextureFormat::Bgra8UnormSrgb
        ) {
            return Err(HeadlessRaster3DError::UnsupportedReadbackFormat {
                format: self.format,
            });
        }
        let unpadded = self.extent[0]
            .checked_mul(4)
            .ok_or(Context3DError::ArithmeticOverflow {
                operation: "sizing 3D readback row",
            })?;
        let padded = unpadded
            .div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            .checked_mul(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            .ok_or(Context3DError::ArithmeticOverflow {
                operation: "aligning 3D readback row",
            })?;
        let buffer_size = u64::from(padded)
            .checked_mul(u64::from(self.extent[1]))
            .ok_or(Context3DError::ArithmeticOverflow {
                operation: "sizing 3D readback buffer",
            })?;
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Halcyon 3D Headless Readback"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Halcyon 3D Headless Readback Encoder"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(self.extent[1]),
                },
            },
            wgpu::Extent3d {
                width: self.extent[0],
                height: self.extent[1],
                depth_or_array_layers: 1,
            },
        );
        gpu.queue.submit(std::iter::once(encoder.finish()));

        use std::sync::atomic::{AtomicBool, Ordering};
        let done = Arc::new(AtomicBool::new(false));
        let succeeded = Arc::new(AtomicBool::new(false));
        let done_callback = done.clone();
        let succeeded_callback = succeeded.clone();
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, move |result| {
            succeeded_callback.store(result.is_ok(), Ordering::Release);
            done_callback.store(true, Ordering::Release);
        });
        while !done.load(Ordering::Acquire) {
            let _ = gpu.device.poll(wgpu::PollType::Wait);
        }
        if !succeeded.load(Ordering::Acquire) {
            return Err(HeadlessRaster3DError::ReadbackFailed);
        }
        let mapped = slice.get_mapped_range();
        let pixel_count = usize::try_from(
            u64::from(self.extent[0])
                .checked_mul(u64::from(self.extent[1]))
                .ok_or(Context3DError::ArithmeticOverflow {
                    operation: "counting 3D readback pixels",
                })?,
        )
        .map_err(|_| Context3DError::ArithmeticOverflow {
            operation: "representing 3D readback pixels",
        })?;
        let mut pixels = Vec::new();
        pixels
            .try_reserve_exact(pixel_count)
            .map_err(|_| HeadlessRaster3DError::ReadbackFailed)?;
        for row in 0..self.extent[1] as usize {
            let row_start = row * padded as usize;
            for column in 0..self.extent[0] as usize {
                let offset = row_start + column * 4;
                let stored = [
                    mapped[offset],
                    mapped[offset + 1],
                    mapped[offset + 2],
                    mapped[offset + 3],
                ];
                let rgba = match self.format {
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                        [stored[2], stored[1], stored[0], stored[3]]
                    }
                    _ => stored,
                };
                pixels.push(rgba);
            }
        }
        drop(mapped);
        buffer.unmap();
        Ok(pixels)
    }
}

#[allow(dead_code)]
pub(crate) fn render_headless_snapshot(
    context: &Context3D,
    snapshot: &RenderSnapshot,
    model: &ModelState,
    view: ViewDescriptor3,
    render_origin: WorldPoint3,
    extent: [u32; 2],
    sample_count: u32,
) -> Result<HeadlessRasterOutput, HeadlessRaster3DError> {
    let target = validate_target(context, extent[0], extent[1], sample_count, 1)?;
    let prepared = prepare_snapshot_raster(context, snapshot, model, view, render_origin, target)?;
    let raster_gpu = &prepared._raster_gpu;
    let back_texture = raster_gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Halcyon 3D Headless Single-Sample Color"),
        size: target.extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: target.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let back_view = back_texture.create_view(&wgpu::TextureViewDescriptor::default());
    let multisample_texture = (target.sample_count == 4).then(|| {
        raster_gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Halcyon 3D Headless Private MSAA Color"),
            size: target.extent,
            mip_level_count: 1,
            sample_count: target.sample_count,
            dimension: wgpu::TextureDimension::D2,
            format: target.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
    });
    let multisample_view = multisample_texture
        .as_ref()
        .map(|texture| texture.create_view(&wgpu::TextureViewDescriptor::default()));
    let depth_texture = raster_gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Halcyon 3D Headless Private Reverse-Z Depth"),
        size: target.extent,
        mip_level_count: 1,
        sample_count: target.sample_count,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let depth_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = raster_gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Halcyon 3D Headless Raster Encoder"),
        });
    prepared.encode(
        &mut encoder,
        &back_view,
        &depth_view,
        multisample_view.as_ref(),
    );
    raster_gpu.queue.submit(std::iter::once(encoder.finish()));

    let uniform_proof = prepared.packed.proof.clone();
    let layout_contract = raster_gpu.layout_contract;
    prepared.retire_after_submitted_work();
    Ok(HeadlessRasterOutput {
        texture: back_texture,
        extent,
        format: target.format,
        sample_count: target.sample_count,
        layout_contract,
        uniform_proof,
    })
}

impl Context3D {
    #[cfg(test)]
    pub(crate) fn render_headless_snapshot_for_test(
        &self,
        snapshot: &RenderSnapshot,
        model: &ModelState,
        view: ViewDescriptor3,
        render_origin: WorldPoint3,
        extent: [u32; 2],
        sample_count: u32,
    ) -> Result<HeadlessRasterOutput, HeadlessRaster3DError> {
        render_headless_snapshot(
            self,
            snapshot,
            model,
            view,
            render_origin,
            extent,
            sample_count,
        )
    }

    #[cfg(test)]
    pub(crate) fn resident_pipeline_count_for_test(&self) -> Result<u32, Context3DError> {
        self.raster_gpu()?.pipeline_count()
    }
}
