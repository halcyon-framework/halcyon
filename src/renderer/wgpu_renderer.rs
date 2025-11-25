use crate::core::scene::{Color, SceneGraph, SceneNode};
use crate::platform::text_engine_glyphon::GlyphonTextEngine;
use crate::renderer::batcher::{Batcher, FrameBatches, PipelineId, PrimitiveData};
use crate::utils::math::RectF;
use bytemuck::{Pod, Zeroable};
use glyphon::{
    Attrs, Buffer, Cache, Color as GlyphonColor, Family, FontSystem, Metrics, Shaping, SwashCache,
    TextArea, TextAtlas, TextBounds, TextRenderer, Viewport,
};
use std::sync::Arc;

/// Vertex for rectangle rendering
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct RectVertex {
    position: [f32; 2],
    color: [f32; 4],
}

impl RectVertex {
    fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<RectVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset: 8,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

/// RFC-HAL-039: GPU buffer update strategy for a frame.
enum GpuUpdate {
    /// Allocate (or reallocate) buffers and upload entire contents.
    FullRebuild {
        vertices: Vec<RectVertex>,
        indices: Vec<u16>,
    },
    /// Reuse existing buffers and overwrite a contiguous range.
    ///
    /// v1 uses offset = 0 and covers the whole range, but the shape allows
    /// per-batch deltas later.
    OverwriteRange {
        vertex_offset: u32,
        vertices: Vec<RectVertex>,
        index_offset: u32,
        indices: Vec<u16>,
    },
}

/// WGPU-based renderer
pub struct WgpuRenderer {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    surface: wgpu::Surface<'static>,
    surface_config: wgpu::SurfaceConfiguration,
    rect_pipeline: wgpu::RenderPipeline,
    font_system: FontSystem,
    swash_cache: SwashCache,
    cache: Cache,
    text_atlas: TextAtlas,
    text_renderer: TextRenderer,
    text_engine: GlyphonTextEngine,
    width: u32,
    height: u32,
    physical_width: u32,
    physical_height: u32,
    scale_factor: f32,
    batcher: Batcher,

    // RFC-HAL-039: Persistent batched geometry buffers (rect pipeline)
    vertex_buffer: Option<wgpu::Buffer>,
    index_buffer: Option<wgpu::Buffer>,

    // Capacities in elements (not bytes)
    vertex_capacity: u32,
    index_capacity: u32,

    // Last frame's batch layout, for RFC-039 diffing
    last_batches: Option<FrameBatches>,

    // Window focus state - skip rendering when unfocused to avoid macOS 1s throttle
    window_focused: bool,
}

impl WgpuRenderer {
    pub async fn new(
        window: Arc<winit::window::Window>,
        physical_width: u32,
        physical_height: u32,
    ) -> Self {
        let scale_factor = window.scale_factor() as f32;

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });

        let surface = instance.create_surface(window.clone()).unwrap();

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .unwrap();

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: Default::default(),
                label: None,
                trace: Default::default(),
            })
            .await
            .unwrap();

        let device = Arc::new(device);
        let queue = Arc::new(queue);

        // RFC-HAL-024: width/height are PHYSICAL pixels from OS
        // Derive logical size for NDC conversion
        let logical_width = (physical_width as f32 / scale_factor).round() as u32;
        let logical_height = (physical_height as f32 / scale_factor).round() as u32;

        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: physical_width,
            height: physical_height,
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };

        surface.configure(&device, &surface_config);

        let rect_pipeline = Self::create_rect_pipeline(&device, surface_format);

        let font_system = FontSystem::new();
        let swash_cache = SwashCache::new();
        let cache = glyphon::Cache::new(&device);
        let mut text_atlas = TextAtlas::new(&device, &queue, &cache, surface_format);
        let text_renderer = TextRenderer::new(
            &mut text_atlas,
            &device,
            wgpu::MultisampleState::default(),
            None,
        );

        let text_engine = GlyphonTextEngine::new();

        Self {
            device,
            queue,
            surface,
            surface_config,
            rect_pipeline,
            font_system,
            swash_cache,
            cache,
            text_atlas,
            text_renderer,
            text_engine,
            width: logical_width,
            height: logical_height,
            physical_width,
            physical_height,
            scale_factor,
            batcher: Batcher::new(),
            vertex_buffer: None,
            index_buffer: None,
            vertex_capacity: 0,
            index_capacity: 0,
            last_batches: None,
            window_focused: true,
        }
    }

    fn create_rect_pipeline(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Rect Shader"),
            source: wgpu::ShaderSource::Wgsl(
                r#"
struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    output.position = vec4<f32>(input.position, 0.0, 1.0);
    output.color = input.color;
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return input.color;
}
"#
                .into(),
            ),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Rect Pipeline Layout"),
            bind_group_layouts: &[],
            push_constant_ranges: &[],
        });

        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Rect Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[RectVertex::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent::OVER,
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        })
    }

    pub fn resize(&mut self, physical_width: u32, physical_height: u32) {
        // RFC-HAL-024: Store both physical and logical dimensions
        self.physical_width = physical_width;
        self.physical_height = physical_height;
        self.width = (physical_width as f32 / self.scale_factor).round() as u32;
        self.height = (physical_height as f32 / self.scale_factor).round() as u32;

        if physical_width > 0 && physical_height > 0 {
            self.surface_config.width = physical_width;
            self.surface_config.height = physical_height;
            self.surface.configure(&self.device, &self.surface_config);
        }
    }

    /// Set window focus state. When unfocused, render() returns early to avoid
    /// macOS/Metal blocking for 1 second on get_current_texture().
    pub fn set_focused(&mut self, focused: bool) {
        self.window_focused = focused;
    }

    /// Returns whether the window is currently focused.
    pub fn is_focused(&self) -> bool {
        self.window_focused
    }

    pub fn render(&mut self, scene: &SceneGraph) -> Result<(), wgpu::SurfaceError> {
        // Skip rendering when unfocused to avoid macOS 1-second throttle
        if !self.window_focused {
            return Ok(());
        }

        let output = self.surface.get_current_texture()?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render Encoder"),
            });

        // RFC-HAL-027: Flatten scene and build batches
        self.batcher.begin_frame();
        self.batcher.flatten_scene(&scene.root);
        let frame_batches = self.batcher.build_batches();

        // Build vertex/index buffers from flattened primitives
        let (vertices, indices) = self.build_buffers_from_primitives(&frame_batches);

        // RFC-HAL-039: update GPU buffers using last frame layout.
        let update = self.build_gpu_update(
            self.last_batches.as_ref(),
            &frame_batches,
            vertices,
            indices,
        );
        self.apply_gpu_update(update);

        // Prepare viewport for text rendering with PHYSICAL dimensions for crisp rasterization
        let physical_width = (self.width as f32 * self.scale_factor).round() as u32;
        let physical_height = (self.height as f32 * self.scale_factor).round() as u32;

        let mut viewport = Viewport::new(&self.device, &self.cache);
        viewport.update(
            &self.queue,
            glyphon::Resolution {
                width: physical_width,
                height: physical_height,
            },
        );

        // Collect and prepare text for rendering with clip bounds tracking
        let mut text_buffers = Vec::new();
        let initial_clip = RectF::new(0.0, 0.0, self.width as f32, self.height as f32);
        for node in &scene.root {
            self.collect_text_nodes(node, &mut text_buffers, initial_clip);
        }

        // Prepare text areas for glyphon (positions and bounds in physical pixels)
        let text_areas: Vec<TextArea> = text_buffers
            .iter()
            .map(|(buffer, left, top, color, clip_bounds)| {
                let bounds = TextBounds {
                    left: (clip_bounds.x * self.scale_factor).round() as i32,
                    top: (clip_bounds.y * self.scale_factor).round() as i32,
                    right: ((clip_bounds.x + clip_bounds.width) * self.scale_factor).round() as i32,
                    bottom: ((clip_bounds.y + clip_bounds.height) * self.scale_factor).round()
                        as i32,
                };
                TextArea {
                    buffer,
                    left: *left * self.scale_factor,
                    top: *top * self.scale_factor,
                    scale: 1.0,
                    bounds,
                    default_color: GlyphonColor::rgba(
                        (color.r * 255.0) as u8,
                        (color.g * 255.0) as u8,
                        (color.b * 255.0) as u8,
                        (color.a * 255.0) as u8,
                    ),
                    custom_glyphs: &[],
                }
            })
            .collect();

        // Prepare text rendering
        if !text_areas.is_empty() {
            self.text_renderer
                .prepare(
                    &self.device,
                    &self.queue,
                    &mut self.font_system,
                    &mut self.text_atlas,
                    &viewport,
                    text_areas,
                    &mut self.swash_cache,
                )
                .expect("Failed to prepare text");
        }

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.1,
                            g: 0.1,
                            b: 0.1,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // RFC-HAL-027 + RFC-HAL-039: Render batches using persistent buffers
            if let (Some(vb), Some(ib)) = (&self.vertex_buffer, &self.index_buffer) {
                render_pass.set_pipeline(&self.rect_pipeline);
                render_pass.set_vertex_buffer(0, vb.slice(..));
                render_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);

                for batch in &frame_batches.batches {
                    // Only render rect pipeline batches (text handled separately)
                    if batch.key.pipeline != PipelineId::Rect {
                        continue;
                    }

                    let (sx, sy, sw, sh) = self.clip_rect_to_scissor(batch.clip_rect.as_ref());
                    render_pass.set_scissor_rect(sx, sy, sw, sh);

                    let start = batch.index_range.start;
                    let end = batch.index_range.end();
                    render_pass.draw_indexed(start..end, 0, 0..1);
                }
            }

            // Render text after rectangles
            render_pass.set_scissor_rect(0, 0, self.physical_width, self.physical_height);
            self.text_renderer
                .render(&self.text_atlas, &viewport, &mut render_pass)
                .expect("Failed to render text");
        }

        // Trim atlas to clean up unused glyphs
        self.text_atlas.trim();

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();

        // RFC-HAL-039: remember this frame's batch layout for next diff.
        self.last_batches = Some(frame_batches);

        Ok(())
    }

    /// RFC-HAL-027: Build vertex and index buffers from flattened primitives.
    ///
    /// Uses FrameBatches totals to pre-allocate buffers so geometry layout matches
    /// the batch index ranges exactly. Geometry order strictly follows the
    /// flattened primitive order produced by the batcher.
    fn build_buffers_from_primitives(
        &self,
        frame_batches: &FrameBatches,
    ) -> (Vec<RectVertex>, Vec<u16>) {
        let mut vertices = Vec::with_capacity(frame_batches.total_vertices as usize);
        let mut indices = Vec::with_capacity(frame_batches.total_indices as usize);

        for prim in self.batcher.primitives() {
            match &prim.data {
                PrimitiveData::Rect { rect, color } => {
                    self.add_rect(rect, color, &mut vertices, &mut indices);
                }
                PrimitiveData::BorderRect {
                    rect, fill_color, ..
                } => {
                    // Render fill only for now; border path will be added by
                    // dedicated border pipeline in a later RFC.
                    self.add_rect(rect, fill_color, &mut vertices, &mut indices);
                }
                PrimitiveData::RoundedRect { rect, color, .. } => {
                    // For now rounded rects are rendered as plain rects;
                    // SDF corner handling will come with the path/clip RFCs.
                    self.add_rect(rect, color, &mut vertices, &mut indices);
                }
                PrimitiveData::Text { .. } => {
                    // Text is handled entirely by glyphon.
                }
                PrimitiveData::Image { .. } => {
                    // Image rendering will be wired once image pipelines land.
                }
            }
        }

        (vertices, indices)
    }

    /// Convert an optional logical clip rect into a physical scissor rect.
    ///
    /// The clip is first clamped in logical coordinates against the current
    /// logical viewport (width/height), then converted to physical pixels
    /// using the current scale_factor.
    fn clip_rect_to_scissor(&self, clip: Option<&RectF>) -> (u32, u32, u32, u32) {
        match clip {
            Some(rect) => {
                // Clamp in logical space first
                let logical_x = rect.x.max(0.0);
                let logical_y = rect.y.max(0.0);
                let max_logical_w = (self.width as f32 - logical_x).max(0.0);
                let max_logical_h = (self.height as f32 - logical_y).max(0.0);
                let logical_w = rect.width.max(0.0).min(max_logical_w);
                let logical_h = rect.height.max(0.0).min(max_logical_h);

                // Convert to physical pixels for GPU
                let sx = (logical_x * self.scale_factor).round().max(0.0) as u32;
                let sy = (logical_y * self.scale_factor).round().max(0.0) as u32;
                let sw = (logical_w * self.scale_factor).round().max(1.0) as u32;
                let sh = (logical_h * self.scale_factor).round().max(1.0) as u32;

                (sx, sy, sw, sh)
            }
            None => (0, 0, self.physical_width, self.physical_height),
        }
    }

    /// RFC-HAL-039: Decide whether we can reuse GPU buffers or must rebuild.
    ///
    /// Strategy v1 ("full_overwrite_same_layout"):
    /// - If there is no previous frame: FullRebuild.
    /// - If batch count or any batch key differs: FullRebuild.
    /// - If vertex/index counts per batch differ: FullRebuild.
    /// - Otherwise: OverwriteRange starting at 0.
    fn build_gpu_update(
        &self,
        prev: Option<&FrameBatches>,
        curr: &FrameBatches,
        vertices: Vec<RectVertex>,
        indices: Vec<u16>,
    ) -> GpuUpdate {
        // No previous layout: full rebuild.
        let Some(prev_batches) = prev else {
            return GpuUpdate::FullRebuild { vertices, indices };
        };

        // Quick structural checks.
        if prev_batches.batches.len() != curr.batches.len() {
            return GpuUpdate::FullRebuild { vertices, indices };
        }

        if prev_batches.total_vertices != curr.total_vertices
            || prev_batches.total_indices != curr.total_indices
        {
            return GpuUpdate::FullRebuild { vertices, indices };
        }

        // Per-batch compatibility.
        for (prev_batch, curr_batch) in prev_batches.batches.iter().zip(curr.batches.iter()) {
            // Batch key must be identical.
            if prev_batch.key != curr_batch.key {
                return GpuUpdate::FullRebuild { vertices, indices };
            }

            // Geometry span must match.
            if prev_batch.vertex_range.count != curr_batch.vertex_range.count
                || prev_batch.index_range.count != curr_batch.index_range.count
            {
                return GpuUpdate::FullRebuild { vertices, indices };
            }
        }

        // Layout is identical: we can reuse buffers and overwrite in-place.
        GpuUpdate::OverwriteRange {
            vertex_offset: 0,
            vertices,
            index_offset: 0,
            indices,
        }
    }

    /// RFC-HAL-039: Apply a GPU update to persistent buffers.
    ///
    /// - FullRebuild: (re)allocate buffers sized exactly to the data.
    /// - OverwriteRange: write into existing buffers via queue.write_buffer.
    fn apply_gpu_update(&mut self, update: GpuUpdate) {
        match update {
            GpuUpdate::FullRebuild { vertices, indices } => {
                let vertex_count = vertices.len() as u32;
                let index_count = indices.len() as u32;

                // If there is nothing to draw, drop buffers and return.
                if vertex_count == 0 || index_count == 0 {
                    self.vertex_buffer = None;
                    self.index_buffer = None;
                    self.vertex_capacity = 0;
                    self.index_capacity = 0;
                    return;
                }

                let vertex_size = std::mem::size_of::<RectVertex>() as u64;
                let index_size = std::mem::size_of::<u16>() as u64;

                let vertex_buffer_size = vertex_size * vertex_count as u64;
                let index_buffer_size = index_size * index_count as u64;

                self.vertex_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Batched Rect Vertex Buffer"),
                    size: vertex_buffer_size,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));

                self.index_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Batched Rect Index Buffer"),
                    size: index_buffer_size,
                    usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));

                if let Some(ref vb) = self.vertex_buffer {
                    self.queue
                        .write_buffer(vb, 0, bytemuck::cast_slice(&vertices));
                }
                if let Some(ref ib) = self.index_buffer {
                    self.queue
                        .write_buffer(ib, 0, bytemuck::cast_slice(&indices));
                }

                self.vertex_capacity = vertex_count;
                self.index_capacity = index_count;
            }

            GpuUpdate::OverwriteRange {
                vertex_offset,
                vertices,
                index_offset,
                indices,
            } => {
                // If there are no buffers yet or capacity is insufficient, fall back.
                let vertex_count = vertices.len() as u32;
                let index_count = indices.len() as u32;

                let need_vertex = vertex_offset + vertex_count;
                let need_index = index_offset + index_count;

                let can_reuse = matches!(
                    (&self.vertex_buffer, &self.index_buffer),
                    (Some(_), Some(_))
                ) && need_vertex <= self.vertex_capacity
                    && need_index <= self.index_capacity;

                if !can_reuse {
                    // Fallback: treat as full rebuild.
                    return self.apply_gpu_update(GpuUpdate::FullRebuild { vertices, indices });
                }

                if let Some(ref vb) = self.vertex_buffer {
                    let byte_offset =
                        vertex_offset as u64 * std::mem::size_of::<RectVertex>() as u64;
                    self.queue
                        .write_buffer(vb, byte_offset, bytemuck::cast_slice(&vertices));
                }

                if let Some(ref ib) = self.index_buffer {
                    let byte_offset = index_offset as u64 * std::mem::size_of::<u16>() as u64;
                    self.queue
                        .write_buffer(ib, byte_offset, bytemuck::cast_slice(&indices));
                }
            }
        }
    }

    fn collect_text_nodes(
        &mut self,
        node: &SceneNode,
        text_buffers: &mut Vec<(Buffer, f32, f32, Color, RectF)>,
        current_clip: RectF,
    ) {
        match node {
            SceneNode::Text(text_node) => {
                // Scale font size to physical pixels for crisp rasterization
                let physical_font_size = text_node.font_size * self.scale_factor;
                let mut buffer = Buffer::new(
                    &mut self.font_system,
                    Metrics::new(physical_font_size, physical_font_size),
                );

                // Use physical dimensions for buffer size to match viewport
                let phys_w = self.width as f32 * self.scale_factor;
                let phys_h = self.height as f32 * self.scale_factor;
                buffer.set_size(&mut self.font_system, Some(phys_w), Some(phys_h));

                let attrs = Attrs::new().family(Family::SansSerif);
                buffer.set_text(
                    &mut self.font_system,
                    &text_node.text,
                    &attrs,
                    Shaping::Advanced,
                );
                buffer.shape_until_scroll(&mut self.font_system, false);

                text_buffers.push((
                    buffer,
                    text_node.position.x,
                    text_node.position.y,
                    text_node.color,
                    current_clip,
                ));
            }
            SceneNode::Clip(clip_node) => {
                let new_clip = current_clip
                    .intersection(&clip_node.rect)
                    .unwrap_or(RectF::zero());
                for child in &clip_node.children {
                    self.collect_text_nodes(child, text_buffers, new_clip);
                }
            }
            SceneNode::Layer(layer_node) => {
                for child in &layer_node.children {
                    self.collect_text_nodes(child, text_buffers, current_clip);
                }
            }
            _ => {}
        }
    }

    fn add_rect(
        &self,
        rect: &RectF,
        color: &Color,
        vertices: &mut Vec<RectVertex>,
        indices: &mut Vec<u16>,
    ) {
        let (x0, y0, x1, y1) = self.rect_to_ndc(rect);

        let base = vertices.len() as u16;
        let color_array = [color.r, color.g, color.b, color.a];

        vertices.push(RectVertex {
            position: [x0, y0],
            color: color_array,
        });
        vertices.push(RectVertex {
            position: [x1, y0],
            color: color_array,
        });
        vertices.push(RectVertex {
            position: [x1, y1],
            color: color_array,
        });
        vertices.push(RectVertex {
            position: [x0, y1],
            color: color_array,
        });

        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    // TODO: Implement text rendering with proper buffer management

    fn rect_to_ndc(&self, rect: &RectF) -> (f32, f32, f32, f32) {
        // Convert logical pixel coordinates to NDC
        // rect is in logical pixels, self.width/height are logical
        // This is correct: logical / logical = normalized [0,1], then scaled to NDC [-1,1]
        let x0 = (rect.x / self.width as f32) * 2.0 - 1.0;
        let y0 = 1.0 - (rect.y / self.height as f32) * 2.0;
        let x1 = ((rect.x + rect.width) / self.width as f32) * 2.0 - 1.0;
        let y1 = 1.0 - ((rect.y + rect.height) / self.height as f32) * 2.0;
        (x0, y0, x1, y1)
    }

    pub fn text_engine_mut(&mut self) -> &mut GlyphonTextEngine {
        &mut self.text_engine
    }

    pub fn scale_factor(&self) -> f32 {
        self.scale_factor
    }
}
