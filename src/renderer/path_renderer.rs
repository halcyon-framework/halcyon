//! Batch storage and GPU encoding for tessellated paths (SPEC-R-004).
//!
//! [`PathRenderer`] reuses a CPU batch across frames. The batch supplies
//! geometry for upload and commands for indexed draws.

use crate::renderer::{
    RendererSurfaceError,
    path::PathDraw,
    pipelines::path_pipeline::{PathBatch, PathBatchOwned, PathGradientUniform, PathPipeline},
};

/// A path pipeline with reusable CPU batch storage and per-path draw encoding.
///
/// Use [`Self::batch_mut`] to populate the geometry and commands.
/// [`Self::prepare_frame`] prepares geometry buffers, and [`Self::encode_draws`]
/// records the batch's draws into a caller-provided render pass.
pub struct PathRenderer {
    pipeline:         PathPipeline,
    batch:            PathBatchOwned,
    gradient_buffer:  Option<wgpu::Buffer>,
    gradient_offsets: Vec<(usize, u32)>,
}

pub(crate) struct PathGradientUpload {
    pub buffer:          wgpu::Buffer,
    pub bytes:           Vec<u8>,
    pub binding_changed: bool,
}

impl PathRenderer {
    /// Creates the path pipeline for `surface_format` and starts with an empty
    /// CPU batch.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, surface_format: wgpu::TextureFormat) -> Self {
        Self {
            pipeline:         PathPipeline::create_with_format(device, queue, surface_format),
            batch:            PathBatchOwned::default(),
            gradient_buffer:  None,
            gradient_offsets: Vec::new(),
        }
    }

    /// Borrows the current CPU geometry arrays and draw commands.
    pub fn batch(&self) -> &PathBatchOwned {
        &self.batch
    }

    /// Borrows the CPU batch mutably to populate geometry and draw commands.
    /// Call [`Self::prepare_frame`] to queue geometry writes after editing.
    pub fn batch_mut(&mut self) -> &mut PathBatchOwned {
        &mut self.batch
    }

    /// Clears the CPU batch and stored material offsets for reuse.
    ///
    /// Retains vector capacity and existing GPU allocations.
    pub fn clear_batch(&mut self) {
        self.batch.clear();
        self.gradient_offsets.clear();
    }

    pub(crate) fn clips_bind_group(&self, device: &wgpu::Device, clips: &wgpu::Buffer, clip_slot_stride: u64) -> wgpu::BindGroup {
        // A dynamic clip offset addresses only the target's slot, not the slab.
        self.pipeline.bind_clips_and_materials(
            device,
            wgpu::BufferBinding {
                buffer: clips,
                offset: 0,
                size:   wgpu::BufferSize::new(clip_slot_stride),
            },
            self.gradient_buffer.as_ref(),
        )
    }

    /// Select material by the same frame-global drawable index as the path batch.
    /// The zero slot is shared by all solid paths.
    pub(crate) fn prepare_gradients(&mut self, device: &wgpu::Device, paths: &[PathDraw]) -> Result<Option<PathGradientUpload>, RendererSurfaceError> {
        self.gradient_offsets.clear();

        // Count only the current drawable paths that carry gradient paint.
        let gradients = paths
            .iter()
            .filter(|path| path.is_drawable())
            .enumerate()
            .filter_map(|(index, path)| Some((index, path, path.gradient.as_ref()?)));
        let count = gradients.clone().count() as u64;

        if count == 0 {
            return Ok(None);
        }

        // Bound aligned records by the device capacity and dynamic-offset range.
        let limits = device.limits();
        let alignment = u64::from(limits.min_uniform_buffer_offset_alignment);
        let stride = PathGradientUniform::SIZE.div_ceil(alignment) * alignment;
        let maximum = limits.max_buffer_size.min(u64::from(u32::MAX));
        let size = count
            .checked_add(1)
            .and_then(|records| records.checked_mul(stride))
            .filter(|&size| size <= maximum)
            .and_then(|size| usize::try_from(size).ok())
            .ok_or(RendererSurfaceError::OutOfMemory)?;

        // Reserve both CPU collections before filling the material records.
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(size).map_err(|_| RendererSurfaceError::OutOfMemory)?;
        self.gradient_offsets
            .try_reserve_exact(count as usize)
            .map_err(|_| RendererSurfaceError::OutOfMemory)?;
        bytes.resize(size, 0);

        // Slot zero stays zeroed for solid paths; gradients start at slot one.
        for (slot, (draw_index, path, gradient)) in gradients.enumerate() {
            // Gradient paint is admitted only for ordinary stroked paths.
            if path.stroke_flag != crate::renderer::pipelines::path_pipeline::STROKE_FILL_FLAG_STROKE {
                return Err(RendererSurfaceError::Validation);
            }

            let offset = (slot + 1) * stride as usize;
            let uniform = PathGradientUniform::new(gradient);
            let source = bytemuck::bytes_of(&uniform);
            bytes[offset..offset + source.len()].copy_from_slice(source);
            self.gradient_offsets.push((draw_index, offset as u32));
        }

        // Keep the existing GPU allocation while all aligned records still fit.
        let previous = self.gradient_buffer.as_ref().map_or(0, wgpu::Buffer::size);
        let binding_changed = previous < size as u64;

        if binding_changed {
            self.gradient_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label:              Some("Path Gradient Parameters"),
                size:               (size as u64).max((previous * 2).min(maximum)),
                usage:              wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }

        let buffer = self.gradient_buffer.as_ref().expect("gradient upload has its sized buffer").clone();

        Ok(Some(PathGradientUpload {
            buffer,
            bytes,
            binding_changed,
        }))
    }

    /// Prepares the batch's vertex, index, and instance arrays for GPU drawing.
    ///
    /// [`PathPipeline::prepare_frame`] records the slice lengths and queues writes
    /// when all three slices contain data. Encoding reads the draw commands
    /// directly from the CPU batch.
    pub fn prepare_frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let batch_view: PathBatch<'_> = self.batch.as_batch();
        self.pipeline.prepare_frame(device, queue, &batch_view);
    }

    /// Prepare path buffers while delegating transfer ownership to the renderer.
    pub(crate) fn prepare_frame_with_upload<F>(&mut self, device: &wgpu::Device, upload: F)
    where
        F: FnMut(&wgpu::Buffer, &[u8]),
    {
        let batch_view: PathBatch<'_> = self.batch.as_batch();
        self.pipeline.prepare_frame_with_upload(device, &batch_view, upload);
    }

    /// Encodes every draw command in list order with zero dynamic byte offsets.
    ///
    /// Uses [`Self::encode_draws_filtered`] with every command selected, zero
    /// offsets for globals and clips, and the paint slot at byte offset zero.
    pub fn encode_draws<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, globals_bg: &'a wgpu::BindGroup, clips_bg: &'a wgpu::BindGroup) {
        self.encode_draws_filtered(pass, globals_bg, clips_bg, 0, 0, |_| true);
    }

    /// Encodes one indexed draw for each command selected by `include`.
    ///
    /// The filter receives each command's original zero-based list index, in list
    /// order. Each selected command supplies a `Uint32` index range with base
    /// vertex zero and selects a single instance.
    ///
    /// `globals_offset` and `clips_offset` are dynamic byte offsets for the globals
    /// uniform in group 0 and clip storage in group 1. Paint in group 1 always
    /// uses byte offset zero. Use [`PathPipeline::create_clips_bind_group`] to
    /// supply the clip and solid-paint bindings.
    ///
    /// An empty command list or a missing geometry buffer returns before changing
    /// the pass. With commands and all three buffers present, the pass is set up
    /// before the filter is called.
    pub fn encode_draws_filtered<'a, F>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        globals_bg: &'a wgpu::BindGroup,
        clips_bg: &'a wgpu::BindGroup,
        globals_offset: u32,
        clips_offset: u32,
        mut include: F,
    ) where
        F: FnMut(usize) -> bool,
    {
        if self.batch.draw_commands.is_empty() {
            return;
        }

        // Check all three geometry buffers before setting pass state. The
        // buffers supply positions, indices, and per-instance inputs.
        let vertex_buffer = match self.pipeline.vertex_buffer() {
            Some(b) => b,
            None => return,
        };

        let index_buffer = match self.pipeline.index_buffer() {
            Some(b) => b,
            None => return,
        };

        let instance_buffer = match self.pipeline.instance_buffer() {
            Some(b) => b,
            None => return,
        };

        pass.set_pipeline(self.pipeline.render_pipeline());
        pass.set_bind_group(0, globals_bg, &[globals_offset]);
        pass.set_bind_group(1, clips_bg, &[clips_offset, 0]);
        pass.set_vertex_buffer(0, vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, instance_buffer.slice(..));
        pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);

        for (path_idx, cmd) in self.batch.draw_commands.iter().enumerate() {
            if !include(path_idx) {
                continue;
            }

            pass.draw_indexed(cmd.start_index..(cmd.start_index + cmd.index_count), 0, cmd.instance_id..(cmd.instance_id + 1));
        }
    }

    /// SPEC-HAL-359: Encode one contiguous range from the frame-global path
    /// command list. Compile owns the exact range; Execute performs no search.
    pub(crate) fn encode_draw_range<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        globals_bg: &'a wgpu::BindGroup,
        clips_bg: &'a wgpu::BindGroup,
        globals_offset: u32,
        clips_offset: u32,
        range: std::ops::Range<usize>,
    ) {
        // An empty scheduled interval leaves the pass untouched.
        if range.is_empty() {
            return;
        }

        // Use the exact command interval selected by Compile.
        let start = range.start;
        let Some(commands) = self.batch.draw_commands.get(range) else {
            debug_assert!(false, "SPEC-HAL-359: scheduled path range is out of bounds");
            return;
        };

        // Qualify all geometry buffers before setting any pass state.
        let (Some(vertex_buffer), Some(index_buffer), Some(instance_buffer)) =
            (self.pipeline.vertex_buffer(), self.pipeline.index_buffer(), self.pipeline.instance_buffer())
        else {
            return;
        };

        pass.set_pipeline(self.pipeline.render_pipeline());
        pass.set_bind_group(0, globals_bg, &[globals_offset]);
        pass.set_vertex_buffer(0, vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, instance_buffer.slice(..));
        pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);

        let offset_start = self.gradient_offsets.partition_point(|&(index, _)| index < start);
        let mut offsets = self.gradient_offsets[offset_start..].iter().peekable();
        let mut bound_offset = None;

        for (index, command) in (start..).zip(commands) {
            let offset = if offsets.peek().is_some_and(|&&(gradient_index, _)| gradient_index == index) {
                offsets.next().expect("matching draw slot").1
            } else {
                0
            };

            if bound_offset != Some(offset) {
                pass.set_bind_group(1, clips_bg, &[clips_offset, offset]);
                bound_offset = Some(offset);
            }

            pass.draw_indexed(command.start_index..(command.start_index + command.index_count), 0, command.instance_id..(command.instance_id + 1));
        }
    }

    /// Borrows the current path pipeline for access to its resources and layouts.
    pub fn pipeline(&self) -> &crate::renderer::pipelines::path_pipeline::PathPipeline {
        &self.pipeline
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::pipelines::path_pipeline::{PathInstance, PathVertex};

    fn create_test_device() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference:       wgpu::PowerPreference::LowPower,
            compatible_surface:     None,
            apply_limit_buckets:    false,
            force_fallback_adapter: false,
        }))
        .ok()?;

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label:                 Some("Test Device"),
            required_features:     wgpu::Features::empty(),
            required_limits:       wgpu::Limits::downlevel_defaults(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints:          Default::default(),
            trace:                 Default::default(),
            default_queue:         Default::default(),
        }))
        .ok()?;

        Some((device, queue))
    }

    fn create_test_config() -> wgpu::SurfaceConfiguration {
        wgpu::SurfaceConfiguration {
            usage:                         wgpu::TextureUsages::RENDER_ATTACHMENT,
            format:                        wgpu::TextureFormat::Bgra8UnormSrgb,
            color_space:                   wgpu::SurfaceColorSpace::Auto,
            width:                         64,
            height:                        64,
            present_mode:                  wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode:                    wgpu::CompositeAlphaMode::Auto,
            view_formats:                  vec![wgpu::TextureFormat::Bgra8UnormSrgb],
        }
    }

    #[test]
    fn test_path_renderer_batch_clear() {
        let Some((device, queue)) = create_test_device() else {
            return;
        };
        let config = create_test_config();

        let mut renderer = PathRenderer::new(&device, &queue, config.format);

        // Fill the batch
        {
            let batch = renderer.batch_mut();
            batch.vertices.push(PathVertex { position: [0.0, 0.0] });
            batch.vertices.push(PathVertex { position: [1.0, 0.0] });
            batch.indices.push(0);
            batch.indices.push(1);
            batch.instances.push(PathInstance {
                color:       [1.0, 0.0, 0.0, 1.0],
                transform:   [1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
                clip_id:     0,
                stroke_flag: 0,
            });
        }

        // Before clear
        assert!(!renderer.batch().is_empty());
        assert_eq!(renderer.batch().len(), (2, 2, 1));

        // Clear
        renderer.clear_batch();

        // After clear
        assert!(renderer.batch().is_empty());
        assert_eq!(renderer.batch().len(), (0, 0, 0));
    }

    /// Helper to create dummy bind groups for testing.
    fn create_test_bind_groups(device: &wgpu::Device, renderer: &PathRenderer) -> (wgpu::BindGroup, wgpu::BindGroup) {
        let layouts = renderer.pipeline().bind_group_layouts();

        // Globals buffer: 16 bytes (viewport_size: vec2<f32> + scale_factor: f32 + _padding: f32)
        let globals_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label:              Some("Test Globals Buffer"),
            size:               16,
            usage:              wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let globals_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label:   Some("Test Globals Bind Group"),
            layout:  &layouts.globals,
            entries: &[wgpu::BindGroupEntry {
                binding:  0,
                resource: globals_buffer.as_entire_binding(),
            }],
        });

        // Clips buffer: minimum 16 bytes for one ClipRect (min: vec2<f32> + max: vec2<f32>)
        let clips_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label:              Some("Test Clips Buffer"),
            size:               16,
            usage:              wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let clips_bg = renderer.pipeline().create_clips_bind_group(device, clips_buffer.as_entire_buffer_binding());

        (globals_bg, clips_bg)
    }

    #[test]
    fn test_path_renderer_prepare_and_encode_no_panic() {
        let Some((device, queue)) = create_test_device() else {
            return;
        };
        let config = create_test_config();

        let mut renderer = PathRenderer::new(&device, &queue, config.format);

        // Fill batch with a triangle for a real draw
        {
            let batch = renderer.batch_mut();
            batch.vertices.push(PathVertex { position: [0.0, 0.0] });
            batch.vertices.push(PathVertex { position: [1.0, 0.0] });
            batch.vertices.push(PathVertex { position: [0.5, 1.0] });
            batch.indices.push(0);
            batch.indices.push(1);
            batch.indices.push(2);
            batch.instances.push(PathInstance {
                color:       [1.0, 0.0, 0.0, 1.0],
                transform:   [1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
                clip_id:     0,
                stroke_flag: 0,
            });
        }

        let (globals_bg, clips_bg) = create_test_bind_groups(&device, &renderer);

        renderer.prepare_frame(&device, &queue);

        // Create render target
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label:                          Some("Test Texture"),
            size:                           wgpu::Extent3d {
                width:                 64,
                height:                64,
                depth_or_array_layers: 1,
            },
            mip_level_count:                1,
            sample_count:                   1,
            dimension:                      wgpu::TextureDimension::D2,
            format:                         wgpu::TextureFormat::Bgra8UnormSrgb,
            usage:                          wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats:                   &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Encode draws
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label:                    Some("Test Pass"),
                color_attachments:        &[Some(wgpu::RenderPassColorAttachment {
                    depth_slice:    None,
                    view:           &view,
                    resolve_target: None,
                    ops:            wgpu::Operations {
                        load:  wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes:         None,
                multiview_mask:           None,
                occlusion_query_set:      None,
            });

            renderer.encode_draws(&mut pass, &globals_bg, &clips_bg);
        }

        queue.submit(Some(encoder.finish()));
    }
}
