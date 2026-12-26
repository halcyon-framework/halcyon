use super::{
    FrostedGlassCompileRefusal as Refusal, FrostedGlassParams, FrostedSurfacePlan, RendererCompileError,
    graph::{Filter, PhysicalRole, ScratchExtent},
};
use crate::{
    compositor::SurfaceId,
    renderer::render_graph::{AttachmentHandle, BufferHandle},
};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
};
mod retained;

const FREE: u8 = 0;
const PREPARED: u8 = 1;
const ENCODED: u8 = 2;
const SUBMITTED: u8 = 3;
const COMPLETE: u8 = 4;
const CANCELLED: u8 = 5;
const UNCONFIRMED: u8 = 6;
const SUBMISSION_UNCERTAIN: u8 = 7;

// The queue callback certifies submitted completion. Raw export leaves the use unconfirmed.
pub(crate) struct FrostUse {
    state:      Arc<AtomicU8>,
    additional: Vec<Arc<AtomicU8>>,
}

impl FrostUse {
    fn states(&self) -> impl Iterator<Item = &Arc<AtomicU8>> {
        std::iter::once(&self.state).chain(&self.additional)
    }

    fn cancel_encoded(self) {
        for state in self.states() {
            let _ = state.compare_exchange(ENCODED, CANCELLED, Ordering::AcqRel, Ordering::Acquire);
        }
    }

    fn begin_submission(&self) {
        for state in self.states() {
            assert_eq!(state.swap(SUBMISSION_UNCERTAIN, Ordering::AcqRel), ENCODED, "INV-385-CUSTODY: exact encoded command must be submitted once");
        }
    }

    fn submitted(self, queue: &wgpu::Queue) {
        for state in self.states() {
            assert_eq!(state.swap(SUBMITTED, Ordering::AcqRel), SUBMISSION_UNCERTAIN, "INV-385-CUSTODY: completion belongs to the actual queue handoff");
        }

        let states: Vec<_> = self.states().cloned().collect();
        crate::renderer::on_submitted_work_done(queue, move || {
            for state in states {
                state.store(COMPLETE, Ordering::Release);
            }
        });
    }

    fn export(self) {
        for state in self.states() {
            state.store(UNCONFIRMED, Ordering::Release);
        }
    }
}

// Keep the original command, its exact use, and its origin queue together for HAL385 custody.
pub(crate) struct EncodedTargetCommands {
    command:   Option<wgpu::CommandBuffer>,
    frost_use: Option<FrostUse>,
    origin:    Option<Arc<wgpu::Queue>>,
}

struct QueueHandoff {
    command: wgpu::CommandBuffer,
    usage:   Option<FrostUse>,
}

impl EncodedTargetCommands {
    // Consume the target encoder to seal its command and use together.
    pub(crate) fn finish(encoder: wgpu::CommandEncoder, frost_use: Option<FrostUse>, origin: Arc<wgpu::Queue>) -> Self {
        Self {
            command: Some(encoder.finish()),
            frost_use,
            origin: Some(origin),
        }
    }

    // Ordinary and custom raw commands carry only a command buffer here.
    pub(crate) fn unmanaged(command: wgpu::CommandBuffer) -> Self {
        Self {
            command:   Some(command),
            frost_use: None,
            origin:    None,
        }
    }

    pub(crate) fn cancel_encoding(encoder: wgpu::CommandEncoder, usage: Option<FrostUse>) {
        drop(encoder);
        if let Some(usage) = usage {
            usage.cancel_encoded();
        }
    }

    pub(in crate::renderer) fn validate_submission(
        &self,
        queue: &Arc<wgpu::Queue>,
    ) -> Result<(), crate::renderer::sdf_image_generation_custody::SdfImageCustodyError> {
        if self.origin.as_ref().is_some_and(|origin| !Arc::ptr_eq(origin, queue)) {
            return Err(crate::renderer::sdf_image_generation_custody::SdfImageCustodyError::QueueMismatch);
        }

        Ok(())
    }

    pub(in crate::renderer) fn submit(self, queue: &Arc<wgpu::Queue>) -> Result<(), crate::renderer::sdf_image_generation_custody::SdfImageCustodyError> {
        self.validate_submission(queue)?;
        let QueueHandoff { command, usage } = self.begin_handoff();

        // Unwinding or lost callback registration can never cancel/reclaim this
        // use: it became non-reclaimable before the command left our ownership.
        let submission = queue.submit(std::iter::once(command));

        // WebGPU never returns an index. Its existing queue Promise owns
        // completion. A rejected native submit must leave custody uncertain.
        if !cfg!(target_arch = "wasm32") && submission.is_none() {
            return Err(crate::renderer::sdf_image_generation_custody::SdfImageCustodyError::SubmissionRejected);
        }

        if let Some(usage) = usage {
            usage.submitted(queue);
        }

        Ok(())
    }

    fn begin_handoff(mut self) -> QueueHandoff {
        let command = self.command.take().expect("INV-385-CUSTODY: owned original command");
        let usage = self.frost_use.take();
        if let Some(usage) = &usage {
            usage.begin_submission();
        }

        QueueHandoff { command, usage }
    }

    pub(crate) fn into_raw(mut self) -> wgpu::CommandBuffer {
        if let Some(usage) = self.frost_use.take() {
            usage.export();
        }

        self.command.take().expect("INV-385-CUSTODY: owned raw export")
    }
}

impl Drop for EncodedTargetCommands {
    fn drop(&mut self) {
        // Disposal order is evidence. A still-sealed unsubmitted command dies
        // before its own use can become reclaimable, including wrong-queue Drop.
        drop(self.command.take());
        if let Some(usage) = self.frost_use.take() {
            usage.cancel_encoded();
        }
    }
}

impl Drop for FrostUse {
    fn drop(&mut self) {
        for state in self.states() {
            let _ = state.compare_exchange(ENCODED, UNCONFIRMED, Ordering::AcqRel, Ordering::Acquire);
        }
    }
}

pub(crate) struct FrostedPipelines {
    pub horizontal: wgpu::RenderPipeline,
    pub vertical:   wgpu::RenderPipeline,
    pub replace:    wgpu::RenderPipeline,
    pub terminal:   wgpu::RenderPipeline,
    layout:         wgpu::BindGroupLayout,
}

impl FrostedPipelines {
    fn group(&self, device: &wgpu::Device, uniform: &wgpu::Buffer, one: &wgpu::TextureView, two: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label:   Some("HAL385 declared reads"),
            layout:  &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding:  0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding:  1,
                    resource: wgpu::BindingResource::TextureView(one),
                },
                wgpu::BindGroupEntry {
                    binding:  2,
                    resource: wgpu::BindingResource::TextureView(two),
                },
            ],
        })
    }

    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, globals: &wgpu::BindGroupLayout) -> Self {
        // Group 1 binds one non-dynamic uniform and two unfilterable textures.
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label:   Some("HAL385 frozen inputs"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding:    0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty:         wgpu::BindingType::Buffer {
                        ty:                 wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size:   std::num::NonZeroU64::new(std::mem::size_of::<super::FrostedGlassParams>() as u64),
                    },
                    count:      None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding:    1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty:         wgpu::BindingType::Texture {
                        sample_type:    wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled:   false,
                    },
                    count:      None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding:    2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty:         wgpu::BindingType::Texture {
                        sample_type:    wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled:   false,
                    },
                    count:      None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label:              Some("HAL385 direct filter ABI"),
            bind_group_layouts: &[Some(globals), Some(&layout)],
            immediate_size:     0,
        });

        let make = |label, source: String, target| {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label:  Some(label),
                source: wgpu::ShaderSource::Wgsl(super::shader_source(&source).into()),
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label:          Some(label),
                layout:         Some(&pipeline_layout),
                vertex:         wgpu::VertexState {
                    module:              &shader,
                    entry_point:         Some("vs_main"),
                    buffers:             &[],
                    compilation_options: Default::default(),
                },
                fragment:       Some(wgpu::FragmentState {
                    module:              &shader,
                    entry_point:         Some("fs_main"),
                    targets:             &[Some(wgpu::ColorTargetState {
                        format:     target,
                        blend:      None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive:      Default::default(),
                depth_stencil:  None,
                multisample:    Default::default(),
                multiview_mask: None,
                cache:          None,
            })
        };

        // Blur outputs are FP16. Replacement and terminal passes use the target format.
        let horizontal = make("HAL385 horizontal", include_str!("../shaders/frosted_glass_horizontal.wgsl").into(), wgpu::TextureFormat::Rgba16Float);
        let vertical = make("HAL385 vertical", include_str!("../shaders/frosted_glass_vertical.wgsl").into(), wgpu::TextureFormat::Rgba16Float);
        let replace = make(
            "HAL385 replacement",
            format!("{}\n{}", include_str!("../shaders/micrograin.wgsl"), include_str!("../shaders/frosted_glass_replace.wgsl")),
            format,
        );
        let terminal = make("HAL385 terminal", include_str!("../shaders/frosted_glass_terminal.wgsl").into(), format);

        Self {
            horizontal,
            vertical,
            replace,
            terminal,
            layout,
        }
    }
}

// Frozen Compile bindings for constrained pass execution.
pub(crate) struct FrostedPassResources {
    pub pipelines: Arc<FrostedPipelines>,
    pub bloom:     Option<Arc<crate::renderer::bloom::pipelines::BloomPipelines>>,
    pub textures:  HashMap<AttachmentHandle, wgpu::Texture>,
    pub views:     HashMap<AttachmentHandle, wgpu::TextureView>,
    pub uniforms:  HashMap<BufferHandle, wgpu::Buffer>,
    pub groups:    HashMap<BufferHandle, wgpu::BindGroup>,
}

struct Backing {
    key:               Key,
    bytes:             u64,
    state:             Arc<AtomicU8>,
    accumulator:       wgpu::Texture,
    accumulator_view:  wgpu::TextureView,
    scratch_capacity:  Vec<ScratchExtent>,
    scratch:           Vec<[wgpu::Texture; 3]>,
    scratch_views:     Vec<[wgpu::TextureView; 3]>,
    occurrence_slots:  Vec<usize>,
    occurrence_groups: Vec<[wgpu::BindGroup; 3]>,
    terminal_group:    wgpu::BindGroup,
    uniforms:          Vec<wgpu::Buffer>,
    pipelines:         Arc<FrostedPipelines>,
    bloom_pipelines:   Option<Arc<crate::renderer::bloom::pipelines::BloomPipelines>>,
    bloom:             Option<crate::renderer::bloom::pipelines::BloomBacking>,
    frozen:            Option<FrostedPassResources>,

    // This allocation may be used only after its own error scope completes.
    qualification: Arc<AtomicU8>,
}

const SCOPE_PENDING: u8 = 0;
const SCOPE_READY: u8 = 1;
const SCOPE_OOM: u8 = 2;

#[derive(PartialEq, Eq)]
struct Key {
    size:   (u32, u32),
    format: wgpu::TextureFormat,
    bloom:  Option<([(u32, u32); 3], u64)>,
}

// Assign distinct scratch slots, moving existing owners along an augmenting path when needed.
fn match_scratch_slots(required: &[ScratchExtent], capacity: &[ScratchExtent]) -> Option<Vec<usize>> {
    fn place(group: usize, required: &[ScratchExtent], capacity: &[ScratchExtent], owners: &mut [Option<usize>], visited: &mut [bool]) -> bool {
        for (slot, extent) in capacity.iter().enumerate() {
            if visited[slot] || !extent.contains(required[group]) {
                continue;
            }
            visited[slot] = true;
            if owners[slot].is_none_or(|owner| place(owner, required, capacity, owners, visited)) {
                owners[slot] = Some(group);
                return true;
            }
        }
        false
    }

    if required.len() > capacity.len() {
        return None;
    }

    let mut owners = vec![None; capacity.len()];
    let mut visited = vec![false; capacity.len()];
    for group in 0..required.len() {
        visited.fill(false);
        if !place(group, required, capacity, &mut owners, &mut visited) {
            return None;
        }
    }

    // Return the slot assignment in the original group order.
    let mut slots = vec![0; required.len()];
    for (slot, owner) in owners.into_iter().enumerate() {
        if let Some(group) = owner {
            slots[group] = slot;
        }
    }

    Some(slots)
}

fn allocation_capacity(plan: &FrostedSurfacePlan, dimension_limit: u32, budget: u64) -> (Vec<ScratchExtent>, u64) {
    let rounded = plan.scratch.iter().map(|extent| extent.rounded(dimension_limit)).collect::<Vec<_>>();
    if let Some(bytes) = plan.allocation_bytes(&rounded).filter(|&bytes| bytes <= budget) {
        (rounded, bytes)
    } else {
        (plan.scratch.clone(), plan.minimum_bytes)
    }
}

fn resident_charge<'a>(entries: impl Iterator<Item = &'a Backing>) -> u64 {
    entries
        .map(|entry| entry.bytes)
        .try_fold(0u64, u64::checked_add)
        .expect("HAL385 resident entries were admitted within budget")
}

#[derive(Default)]
pub(crate) struct FrostPool {
    entries:              Vec<Backing>,
    prepared:             HashMap<SurfaceId, usize>,
    pipelines:            Option<Arc<FrostedPipelines>>,
    bloom_pipelines:      Option<Arc<crate::renderer::bloom::pipelines::BloomPipelines>>,
    pipeline_fault:       Arc<std::sync::atomic::AtomicBool>,
    retained:             Vec<retained::RetainedPrefix>,
    prepared_prefix:      HashMap<SurfaceId, retained::PreparedPrefix>,
    observations:         HashMap<SurfaceId, (Arc<super::prefix::PrefixWitness>, u8)>,
    current_observations: HashMap<SurfaceId, (Arc<super::prefix::PrefixWitness>, bool)>,
    unavailable_prefix:   HashMap<SurfaceId, Arc<super::prefix::PrefixWitness>>,
    device_lifetime:      Option<crate::renderer::wgpu_renderer::DeviceLifetimeObservation>,
    pub allocations:      u64,
}

impl FrostPool {
    pub fn begin_preparation(&mut self) {
        self.cancel_prefix_preparation();

        // A superseded browser scope cannot qualify new bindings for another
        // generation. Ready entries retain the pipelines that built their groups.
        if self
            .prepared
            .values()
            .any(|&index| self.entries[index].qualification.load(Ordering::Acquire) == SCOPE_PENDING)
        {
            self.pipelines = None;
            self.bloom_pipelines = None;
        }

        for &index in self.prepared.values() {
            let _ = self.entries[index]
                .state
                .compare_exchange(PREPARED, CANCELLED, Ordering::AcqRel, Ordering::Acquire);
        }
        self.prepared.clear();
        self.maintain();
    }

    pub fn maintain(&mut self) {
        self.maintain_prefixes();

        if self.pipeline_fault.swap(false, Ordering::AcqRel) {
            self.pipelines = None;
            self.bloom_pipelines = None;
        }

        // Reclaim completed uses and cancellations whose allocation scope has settled.
        for b in &mut self.entries {
            let state = b.state.load(Ordering::Acquire);
            if state == COMPLETE || (state == CANCELLED && b.qualification.load(Ordering::Acquire) != SCOPE_PENDING) {
                b.frozen = None;
                b.state.store(FREE, Ordering::Release);
            }
        }
    }

    pub fn resident_bytes(&self) -> u64 {
        resident_charge(self.entries.iter())
            .checked_add(self.prefix_resident_bytes())
            .expect("HAL385 retained storage is admitted within resident budget")
    }
    #[cfg(test)]
    pub(crate) fn state_counts(&self) -> [usize; 8] {
        let mut result = [0; 8];
        for entry in &self.entries {
            result[entry.state.load(Ordering::Acquire) as usize] += 1;
        }
        result
    }
    #[cfg(test)]
    pub(crate) fn bloom_textures(&self, surface: SurfaceId) -> Option<[wgpu::Texture; 3]> {
        self.entries[*self.prepared.get(&surface)?].bloom.as_ref().map(|b| b.textures.clone())
    }
    #[cfg(test)]
    pub(crate) fn bound_scratch_textures(&self, surface: SurfaceId, plan: &FrostedSurfacePlan) -> Option<Vec<[wgpu::Texture; 3]>> {
        let frozen = self.entries[*self.prepared.get(&surface)?].frozen.as_ref()?;
        Some(
            (0..plan.occurrences.len())
                .map(|i| {
                    [PhysicalRole::Snapshot(i), PhysicalRole::Horizontal(i), PhysicalRole::Filtered(i)].map(|role| {
                        let handle = plan.roles.iter().find_map(|(handle, &kind)| (kind == role).then_some(handle)).unwrap();
                        frozen.textures[handle].clone()
                    })
                })
                .collect(),
        )
    }
    pub fn retire_surface(&mut self, surface: SurfaceId) {
        self.retire_prefix(surface);
        if let Some(index) = self.prepared.remove(&surface) {
            let _ = self.entries[index]
                .state
                .compare_exchange(PREPARED, CANCELLED, Ordering::AcqRel, Ordering::Acquire);
        }
        self.maintain();
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        globals: &wgpu::BindGroupLayout,
        surface: SurfaceId,
        plan: &FrostedSurfacePlan,
        max_charge: u64,
        remaining_minimum: u64,
        preparation: Option<&super::RendererPreparationIdentity>,
    ) -> Result<u64, RendererCompileError> {
        if plan.direct.is_some() {
            // The qualified read lease already owns all direct-pass backing.
            // There is no writable accumulator or upload for this command.
            return Ok(0);
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let allocation_scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            let result = self.prepare_inner(device, queue, globals, surface, plan, max_charge, remaining_minimum, preparation);

            if pollster::block_on(allocation_scope.pop()).is_some() {
                self.pipelines = None;
                self.bloom_pipelines = None;
                if let Some(&index) = self.prepared.get(&surface) {
                    self.entries[index].qualification.store(SCOPE_OOM, Ordering::Release);
                }
                return Err(crate::renderer::RendererSurfaceError::OutOfMemory.into());
            }

            result
        }
        #[cfg(target_arch = "wasm32")]
        self.prepare_inner(device, queue, globals, surface, plan, max_charge, remaining_minimum, preparation)
    }

    fn prepare_inner(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        globals: &wgpu::BindGroupLayout,
        surface: SurfaceId,
        plan: &FrostedSurfacePlan,
        max_charge: u64,
        remaining_minimum: u64,
        _preparation: Option<&super::RendererPreparationIdentity>,
    ) -> Result<u64, RendererCompileError> {
        use crate::renderer::{
            BloomCompileRefusal,
            bloom::pipelines::{BloomBacking, BloomPipelines},
        };

        let key = Key {
            size:   plan.size,
            format: plan.format,
            bloom:  plan.bloom.as_ref().map(|b| (b.regions().map(|[_, _, w, h]| (w, h)), b.source_stride)),
        };

        let limit = device.limits();
        let dimension_limit = limit.max_texture_dimension_2d;
        let max_extent = ScratchExtent {
            snapshot: (dimension_limit, dimension_limit),
            filtered: (dimension_limit, dimension_limit),
        };
        if plan.size.0 > dimension_limit
            || plan.size.1 > dimension_limit
            || plan.scratch.iter().any(|extent| !max_extent.contains(*extent))
            || (limit.max_uniform_buffer_binding_size as usize) < std::mem::size_of::<super::FrostedGlassParams>()
        {
            return Err(if let Some(bloom) = &plan.bloom {
                RendererCompileError::Bloom {
                    surface_id: surface,
                    node_key:   bloom.node_key,
                    reason:     BloomCompileRefusal::InvalidTarget,
                }
            } else {
                super::error(surface, None, Refusal::InvalidTarget)
            });
        }

        self.maintain();
        let occupied = self.prefix_resident_floor(&[]);
        // Earlier surfaces may spend optional capacity only after leaving the
        // later surfaces' minimum charge available. Exact admission/refusal
        // still follows the existing per-target order.
        let capacity_limit = (super::RESIDENT_BUDGET - occupied)
            .saturating_sub(remaining_minimum)
            .max(plan.minimum_bytes)
            .min(max_charge);

        // Prefer the smallest free, qualified backing that fits the requirements and charge.
        let matching = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                b.state.load(Ordering::Acquire) == FREE
                    && b.qualification.load(Ordering::Acquire) == SCOPE_READY
                    && b.key == key
                    && b.uniforms.len() > plan.occurrences.len()
                    && b.bytes <= capacity_limit
            })
            .filter_map(|(i, b)| match_scratch_slots(&plan.scratch, &b.scratch_capacity).map(|slots| (i, slots)))
            .min_by_key(|(i, _)| (self.entries[*i].bytes, *i));

        let (index, group_slots, allocation) = if let Some((index, slots)) = matching {
            (index, slots, None)
        } else {
            let (capacity, bytes) = allocation_capacity(plan, dimension_limit, capacity_limit);

            if self.resident_bytes().checked_add(bytes).is_none_or(|total| total > super::RESIDENT_BUDGET) {
                self.evict_idle_prefixes();
                // Only free backing is evictable. Never wait or reclaim encoded,
                // submitted or unconfirmed work to make a budget appear smaller.
                for i in (0..self.entries.len()).rev() {
                    if self.entries[i].state.load(Ordering::Acquire) == FREE {
                        self.entries.remove(i);
                        for index in self.prepared.values_mut() {
                            if *index > i {
                                *index -= 1;
                            }
                        }
                    }
                }
            }

            let required_bytes = self.resident_bytes().checked_add(bytes).unwrap_or(u64::MAX);
            if required_bytes > super::RESIDENT_BUDGET {
                let limit_bytes = super::RESIDENT_BUDGET;
                return Err(if let Some(bloom) = &plan.bloom {
                    RendererCompileError::Bloom {
                        surface_id: surface,
                        node_key:   bloom.node_key,
                        reason:     BloomCompileRefusal::ResourceBudget { required_bytes, limit_bytes },
                    }
                } else {
                    super::error(surface, None, Refusal::ResourceBudget { required_bytes, limit_bytes })
                });
            }

            let slots = match_scratch_slots(&plan.scratch, &capacity).expect("new scratch capacity covers each required group");
            (self.entries.len(), slots, Some((capacity, bytes)))
        };

        // Prove the scratch assignment against the completed graph before using the backing.
        let capacity = allocation
            .as_ref()
            .map_or_else(|| self.entries[index].scratch_capacity.as_slice(), |(capacity, _)| capacity.as_slice());
        let occurrence_slots = plan
            .validate_scratch_slots(capacity, &group_slots)
            .map_err(|reason| match (&plan.bloom, reason) {
                (Some(bloom), Refusal::Graph(error)) => RendererCompileError::Bloom {
                    surface_id: surface,
                    node_key:   bloom.node_key,
                    reason:     BloomCompileRefusal::Graph(error),
                },
                (_, reason) => super::error(surface, None, reason),
            })?;

        #[cfg(target_arch = "wasm32")]
        let allocation_scope = (allocation.is_some() || (!occurrence_slots.is_empty() && self.entries[index].occurrence_slots != occurrence_slots))
            .then(|| device.push_error_scope(wgpu::ErrorFilter::OutOfMemory));

        if let Some((scratch_capacity, bytes)) = allocation {
            if self.pipelines.is_none() {
                self.pipelines = Some(Arc::new(FrostedPipelines::new(device, plan.format, globals)));
            }

            let texture = |size: (u32, u32), format, usage| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("HAL385 bounded backing"),
                    size: wgpu::Extent3d {
                        width:                 size.0,
                        height:                size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
            };

            // Allocate one accumulator and three intermediate textures per scratch slot.
            let accumulator = texture(
                plan.size,
                plan.format,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
            );
            let scratch = scratch_capacity
                .iter()
                .map(|extent| {
                    [
                        texture(extent.snapshot, plan.format, wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING),
                        texture(
                            extent.snapshot,
                            wgpu::TextureFormat::Rgba16Float,
                            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                        ),
                        texture(
                            extent.filtered,
                            wgpu::TextureFormat::Rgba16Float,
                            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                        ),
                    ]
                })
                .collect::<Vec<_>>();

            let uniforms: Vec<wgpu::Buffer> = (0..=plan.occurrences.len())
                .map(|_| {
                    device.create_buffer(&wgpu::BufferDescriptor {
                        label:              Some("HAL385 immutable uniform"),
                        size:               std::mem::size_of::<super::FrostedGlassParams>() as u64,
                        usage:              wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    })
                })
                .collect();

            let accumulator_view = accumulator.create_view(&Default::default());
            let scratch_views = scratch
                .iter()
                .map(|textures| textures.each_ref().map(|texture| texture.create_view(&Default::default())))
                .collect();
            let pipelines = self.pipelines.as_ref().unwrap().clone();
            let terminal_group = pipelines.group(device, uniforms.last().unwrap(), &accumulator_view, &accumulator_view);

            let bloom_pipelines = plan.bloom.as_ref().map(|_| {
                self.bloom_pipelines
                    .get_or_insert_with(|| Arc::new(BloomPipelines::new(device, globals, plan.format)))
                    .clone()
            });
            let bloom = plan
                .bloom
                .as_ref()
                .zip(bloom_pipelines.as_deref())
                .map(|(plan, pipelines)| BloomBacking::new(device, pipelines, plan, &texture));

            self.entries.push(Backing {
                key,
                bytes,
                state: Arc::new(AtomicU8::new(FREE)),
                accumulator,
                accumulator_view,
                scratch_capacity,
                scratch,
                scratch_views,
                occurrence_slots: Vec::new(),
                occurrence_groups: Vec::new(),
                terminal_group,
                uniforms,
                pipelines,
                bloom_pipelines,
                bloom,
                frozen: None,
                qualification: Arc::new(AtomicU8::new(SCOPE_READY)),
            });
            self.allocations += 1;
        }

        // Rebuild occurrence groups only when their scratch slot assignment changes.
        let b = &mut self.entries[index];
        if b.occurrence_slots != occurrence_slots {
            b.occurrence_groups = occurrence_slots
                .iter()
                .enumerate()
                .map(|(i, &slot)| {
                    let uniform = &b.uniforms[i];
                    let [snapshot, horizontal, filtered] = &b.scratch_views[slot];
                    [
                        b.pipelines.group(device, uniform, snapshot, snapshot),
                        b.pipelines.group(device, uniform, horizontal, horizontal),
                        b.pipelines.group(device, uniform, snapshot, filtered),
                    ]
                })
                .collect();
            b.occurrence_slots = occurrence_slots;
        }

        // Start a fresh use and upload the uniforms for this preparation.
        b.state = Arc::new(AtomicU8::new(PREPARED));
        if let Some(bloom) = &plan.bloom {
            b.bloom.as_ref().expect("matched Bloom backing").write(queue, bloom);
        }
        for (i, o) in plan.occurrences.iter().enumerate() {
            queue.write_buffer(&b.uniforms[i], 0, bytemuck::bytes_of(&o.params));
        }
        queue.write_buffer(b.uniforms.last().unwrap(), 0, bytemuck::bytes_of(&FrostedGlassParams::terminal(plan.size)));

        // Resolve logical roles and uniform handles into the frozen pass bindings.
        let mut textures = HashMap::new();
        let mut views = HashMap::new();
        for (&handle, role) in &plan.roles {
            let (texture, view) = match role.in_scratch_slot(&b.occurrence_slots) {
                PhysicalRole::Accumulator => (&b.accumulator, &b.accumulator_view),
                PhysicalRole::Snapshot(i) => (&b.scratch[i][0], &b.scratch_views[i][0]),
                PhysicalRole::Horizontal(i) => (&b.scratch[i][1], &b.scratch_views[i][1]),
                PhysicalRole::Filtered(i) => (&b.scratch[i][2], &b.scratch_views[i][2]),
                PhysicalRole::Bloom(i) => {
                    let bloom = b.bloom.as_ref().expect("matched Bloom backing");
                    (&bloom.textures[i], &bloom.views[i])
                }
                PhysicalRole::CheckpointSource | PhysicalRole::CheckpointDestination => {
                    let selected = self.prepared_prefix.get(&surface).expect("qualified checkpoint binding");
                    (&selected.texture, &selected.view)
                }
                PhysicalRole::Terminal => continue,
            };
            textures.insert(handle, texture.clone());
            views.insert(handle, view.clone());
        }

        let mut groups = HashMap::new();
        let mut uniforms = HashMap::new();
        for &(handle, filter, i) in &plan.groups {
            let (uniform, group) = match filter {
                Filter::Horizontal => (&b.uniforms[i], &b.occurrence_groups[i][0]),
                Filter::Vertical => (&b.uniforms[i], &b.occurrence_groups[i][1]),
                Filter::Replace => (&b.uniforms[i], &b.occurrence_groups[i][2]),
                Filter::Terminal => (b.uniforms.last().unwrap(), &b.terminal_group),
                Filter::Bloom(stage) => {
                    let bloom = b.bloom.as_ref().expect("matched Bloom backing");
                    (&bloom.uniforms[stage as usize], &bloom.groups[stage as usize])
                }
            };
            uniforms.insert(handle, uniform.clone());
            groups.insert(handle, group.clone());
        }

        b.frozen = Some(FrostedPassResources {
            pipelines: b.pipelines.clone(),
            bloom: b.bloom_pipelines.clone(),
            textures,
            views,
            uniforms,
            groups,
        });

        #[cfg(target_arch = "wasm32")]
        if let Some(scope) = allocation_scope {
            b.qualification.store(SCOPE_PENDING, Ordering::Release);
            let preparation = _preparation.expect("browser frosted allocation has a current preparation");
            preparation.add_scope();
            // Qualify all new resources, including bindings changed on reuse,
            // through the existing suspended Compile on the browser agent.
            let scope = scope.pop();
            let qualification = b.qualification.clone();
            let preparation = preparation.clone();
            let pipeline_fault = self.pipeline_fault.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let out_of_memory = scope.await.is_some();
                if out_of_memory {
                    pipeline_fault.store(true, Ordering::Release);
                }

                qualification.store(if out_of_memory { SCOPE_OOM } else { SCOPE_READY }, Ordering::Release);
                preparation.finish_scope(out_of_memory);
            });
        }

        self.prepared.insert(surface, index);

        Ok(b.bytes)
    }

    pub fn bind(&self, surface: SurfaceId, plan: &FrostedSurfacePlan, resources: &mut crate::renderer::render_graph::BoundResources) -> Option<FrostUse> {
        if let Some(direct) = &plan.direct {
            let selected = self.prepared_prefix.get(&surface)?;
            let binding = selected.terminal.as_ref().filter(|_| self.healthy())?;
            selected.state.compare_exchange(PREPARED, ENCODED, Ordering::AcqRel, Ordering::Acquire).ok()?;

            // Install the checkpoint read bindings after claiming the direct use.
            resources.attachments.insert(direct.source, selected.view.clone());
            resources.buffers.insert(direct.uniform, binding.uniform.clone());
            resources.frosted = Some(FrostedPassResources {
                pipelines: binding.pipelines.clone(),
                bloom:     None,
                textures:  HashMap::new(),
                views:     HashMap::from([(direct.source, selected.view.clone())]),
                uniforms:  HashMap::from([(direct.uniform, binding.uniform.clone())]),
                groups:    HashMap::from([(direct.uniform, binding.group.clone())]),
            });
            return Some(FrostUse {
                state:      selected.state.clone(),
                additional: Vec::new(),
            });
        }

        let b = &self.entries[*self.prepared.get(&surface)?];
        if b.qualification.load(Ordering::Acquire) != SCOPE_READY {
            return None;
        }

        let frozen = b.frozen.as_ref()?;
        if self.prepared_prefix.contains_key(&surface) && !self.healthy() {
            return None;
        }

        if b.state.load(Ordering::Acquire) != PREPARED {
            return None;
        }

        // Claim the selected prefix before transitioning the backing to ENCODED.
        let mut additional = Vec::new();
        if let Some(prefix) = self.prepared_prefix.get(&surface) {
            prefix.state.compare_exchange(PREPARED, ENCODED, Ordering::AcqRel, Ordering::Acquire).ok()?;
            additional.push(prefix.state.clone());
        }
        b.state.compare_exchange(PREPARED, ENCODED, Ordering::AcqRel, Ordering::Acquire).ok()?;

        resources.attachments.extend(frozen.views.clone());
        resources.buffers.extend(frozen.uniforms.clone());
        resources.frosted = Some(FrostedPassResources {
            pipelines: frozen.pipelines.clone(),
            bloom:     frozen.bloom.clone(),
            textures:  frozen.textures.clone(),
            views:     frozen.views.clone(),
            uniforms:  frozen.uniforms.clone(),
            groups:    frozen.groups.clone(),
        });

        Some(FrostUse {
            state: b.state.clone(),
            additional,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frosted_glass_scratch_matching_uses_distinct_slots_and_bounded_rounding() {
        let extent = |size| ScratchExtent {
            snapshot: size,
            filtered: size,
        };
        let wide = extent((60, 20));
        let tall = extent((20, 60));
        let both = extent((64, 64));
        assert_eq!(match_scratch_slots(&[wide, tall], &[both, wide]), Some(vec![1, 0]));
        assert_eq!(match_scratch_slots(&[wide, tall], &[both]), None);
        assert_eq!(match_scratch_slots(&[wide, tall], &[tall, tall]), None);
        let required = ScratchExtent {
            snapshot: (97, 65),
            filtered: (64, 33),
        };
        assert_eq!(
            required.rounded(100),
            ScratchExtent {
                snapshot: (100, 96),
                filtered: (64, 64),
            }
        );
    }
    #[test]
    fn frosted_glass_custody_drop_is_not_completion_or_raw_command_disposal() {
        let state = Arc::new(AtomicU8::new(ENCODED));
        drop(FrostUse {
            state:      state.clone(),
            additional: Vec::new(),
        });
        assert_eq!(state.load(Ordering::Acquire), UNCONFIRMED);
        let state = Arc::new(AtomicU8::new(ENCODED));
        FrostUse {
            state:      state.clone(),
            additional: Vec::new(),
        }
        .cancel_encoded();
        assert_eq!(state.load(Ordering::Acquire), CANCELLED);
        let state = Arc::new(AtomicU8::new(SUBMITTED));
        drop(FrostUse {
            state:      state.clone(),
            additional: Vec::new(),
        });
        assert_eq!(state.load(Ordering::Acquire), SUBMITTED, "Drop cannot manufacture queue completion");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn frosted_glass_sealed_wrong_queue_uncertain_cancel_and_completion_metal() {
        use crate::{
            compositor::{Compositor, SceneKey},
            core::{
                math::RectF,
                paint::{Color as PaintColor, FrostedGlassAppearance, RoundedCorners},
                scene::{Color, SceneBuilder},
            },
            renderer::{DrawPlanBuilder, mesh_cache::MeshCache, sdf_image_generation_custody::SdfImageCustodyError, wgpu_renderer::WgpuRenderer},
        };
        let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).expect("real Metal");
        let other = pollster::block_on(WgpuRenderer::new_headless()).expect("second real queue owner");
        let gpu = renderer.gpu_resources();
        assert_eq!(gpu.adapter.get_info().backend, wgpu::Backend::Metal);
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 40.0, 32.0));
        let surface = compositor.create_surface(0, RectF::new(0.0, 0.0, 40.0, 32.0), SceneKey::BASE);
        renderer.register_headless_render_target(surface, (40, 32), 1.0).unwrap();
        let mut scene = SceneBuilder::new();
        scene.push_rect(RectF::new(0.0, 0.0, 40.0, 32.0), Color::WHITE, 0, None);
        scene
            .push_frosted_glass(
                RectF::new(1.0, 1.0, 30.0, 24.0),
                RoundedCorners::uniform(2.0),
                &FrostedGlassAppearance::try_new(1.0, PaintColor::WHITE, 0.8).unwrap(),
                10,
                None,
            )
            .unwrap();
        let plan = DrawPlanBuilder::new()
            .build_multi(
                &HashMap::from([(surface, scene.build())]),
                compositor.snapshot_multi(),
                &mut crate::renderer::mesh_cache::MeshCache::new(),
                |_| 1.0,
                0,
            )
            .unwrap();
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label:                          Some("HAL385 real sealed owner"),
            size:                           wgpu::Extent3d {
                width:                 40,
                height:                32,
                depth_or_array_layers: 1,
            },
            mip_level_count:                1,
            sample_count:                   1,
            dimension:                      wgpu::TextureDimension::D2,
            format:                         gpu.format,
            usage:                          wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats:                   &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("native Compile must be ready");
        let surface_plan = &compiled.frosted_surfaces[&surface];
        let dimension_limit = gpu.device.limits().max_texture_dimension_2d;
        let (rounded, rounded_bytes) = allocation_capacity(surface_plan, dimension_limit, super::super::PLAN_BUDGET);
        assert!(rounded_bytes > surface_plan.minimum_bytes);
        assert_eq!(renderer.frosted_pool_for_test(), (1, rounded_bytes));
        assert_ne!(rounded, surface_plan.scratch);
        assert_eq!(
            allocation_capacity(surface_plan, dimension_limit, surface_plan.minimum_bytes),
            (surface_plan.scratch.clone(), surface_plan.minimum_bytes),
            "optional rounded bytes cannot displace otherwise admissible exact scratch"
        );
        let original = renderer.encode_compiled_target_for_test(&compiled, surface, &view).unwrap();
        let state = original.frost_use.as_ref().unwrap().state.clone();
        assert!(matches!(original.submit(&other.gpu_resources().queue), Err(SdfImageCustodyError::QueueMismatch)));
        assert_eq!(state.load(Ordering::Acquire), CANCELLED, "wrong queue disposes only the held original without submission");
        let mut warm = renderer.frosted_pool_for_test();
        assert_eq!(warm.0, 1);
        for frame in 0..8 {
            let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("native Compile must be ready");
            let command = renderer.encode_compiled_target_for_test(&compiled, surface, &view).unwrap();
            let state = command.frost_use.as_ref().unwrap().state.clone();
            let retained_uses = command.frost_use.as_ref().unwrap().additional.clone();
            if frame == 2 {
                assert_eq!(retained_uses.len(), 1, "actual checkpoint producer");
                drop(command);
                assert_eq!(state.load(Ordering::Acquire), CANCELLED);
                for usage in retained_uses {
                    assert_eq!(usage.load(Ordering::Acquire), CANCELLED);
                }
                continue;
            }
            renderer.submit_compiled_target_for_test(command);
            gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            assert_eq!(state.load(Ordering::Acquire), COMPLETE, "only actual original queue completion");
            for usage in retained_uses {
                assert_eq!(usage.load(Ordering::Acquire), COMPLETE);
            }
            let current = renderer.frosted_pool_for_test();
            if frame < 5 {
                warm = current;
            } else {
                assert_eq!(current, warm, "completed scratch and retained content stabilize");
            }
        }
        let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("native Compile must be ready");
        let command = renderer.encode_compiled_target_for_test(&compiled, surface, &view).unwrap();
        let state = command.frost_use.as_ref().unwrap().state.clone();
        let retained_uses = command.frost_use.as_ref().unwrap().additional.clone();
        drop(command);
        assert_eq!(state.load(Ordering::Acquire), CANCELLED, "sealed abandonment disposes the original before cancellation");
        for usage in retained_uses {
            assert_eq!(usage.load(Ordering::Acquire), CANCELLED);
        }
        renderer.frosted_pool_for_test();
        let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("native Compile must be ready");
        let command = renderer.encode_compiled_target_for_test(&compiled, surface, &view).unwrap();
        let state = command.frost_use.as_ref().unwrap().state.clone();
        let retained_uses = command.frost_use.as_ref().unwrap().additional.clone();
        // Exercise the exact production handoff transition without inventing a
        // fake completion. Uncertain cleanup remains charged even if this test
        // can deliberately discard a still-local command afterward.
        let uncertain = command.begin_handoff();
        assert_eq!(state.load(Ordering::Acquire), SUBMISSION_UNCERTAIN);
        drop(uncertain);
        assert_eq!(state.load(Ordering::Acquire), SUBMISSION_UNCERTAIN);
        for usage in retained_uses {
            assert_eq!(usage.load(Ordering::Acquire), SUBMISSION_UNCERTAIN);
        }
        let next = renderer.compile_multi(&plan).unwrap().expect_ready("native Compile must be ready");
        assert!(renderer.frosted_pool_for_test().0 > warm.0, "real uncertain backing cannot become reusable");

        let rejected = renderer.encode_compiled_target_for_test(&next, surface, &view).unwrap();
        let usage = rejected.frost_use.as_ref().unwrap();
        let states: Vec<_> = usage.states().cloned().collect();
        // Invalidate the real render destination after encoding. Native wgpu
        // rejects the original command and provides no accepted submission.
        target.destroy();
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        assert!(matches!(rejected.submit(&gpu.queue), Err(SdfImageCustodyError::SubmissionRejected)));
        assert!(pollster::block_on(scope.pop()).is_some());
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        assert!(states.iter().all(|state| state.load(Ordering::Acquire) == SUBMISSION_UNCERTAIN));
    }
}
