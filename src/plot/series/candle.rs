// RFC-HAL-296: CandleSeries — GPU-Instanced Candlestick Rendering
//
// Ported from babylon-renderer. Candle bodies are instanced quads with
// shader-based borders. Wicks are vertex-based line quads rendered
// behind bodies via the overlay pipeline.

use super::{PhysicalRect, Series};
use crate::plot::transform::Transform;

// ========================================================================
// Data Types
// ========================================================================

/// Geometry-ready candle data. Consumer creates these from domain data.
/// All prices f64, all times f64 (generalized from i64 microseconds).
#[derive(Debug, Clone, PartialEq)]
pub struct RenderCandle {
    /// X-axis start (time, index, or arbitrary f64).
    pub x_open: f64,
    /// X-axis end.
    pub x_close: f64,
    /// Highest Y value (wick top).
    pub high: f64,
    /// Lowest Y value (wick bottom).
    pub low: f64,
    /// Body top = max(open_price, close_price). Consumer computes this.
    pub body_top: f64,
    /// Body bottom = min(open_price, close_price). Consumer computes this.
    pub body_bottom: f64,
    /// True if bullish (close >= open). Drives color selection.
    pub is_up: bool,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CandleInstance {
    pub body_rect: [f32; 4],       // x1, y1, x2, y2 in screen pixels
    pub wick_x: f32,               // wick center x in pixels
    pub wick_top: f32,             // wick top y in pixels
    pub wick_bottom: f32,          // wick bottom y in pixels
    pub body_color: [f32; 4],      // candle body RGBA
    pub is_selected: u32,          // 1 if selected, 0 otherwise
    pub is_hovered: u32,           // 1 if hovered, 0 otherwise
    pub border_color: [f32; 4],    // border RGBA
    pub border_px: f32,            // border width in pixels
    pub selection_color: [f32; 4], // selection outline RGBA
    pub selection_px: f32,         // selection outline width in pixels
    pub _padding: [f32; 3],        // align to 16-byte boundaries
}

impl CandleInstance {
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        static ATTRS: &[wgpu::VertexAttribute] = &[
            // location 2: body_rect (vec4<f32>)
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32x4,
            },
            // location 3: wick_data (vec3<f32>) — wick_x, wick_top, wick_bottom
            wgpu::VertexAttribute {
                offset: 16,
                shader_location: 3,
                format: wgpu::VertexFormat::Float32x3,
            },
            // location 4: body_color (vec4<f32>)
            wgpu::VertexAttribute {
                offset: 28,
                shader_location: 4,
                format: wgpu::VertexFormat::Float32x4,
            },
            // location 5: is_selected (u32)
            wgpu::VertexAttribute {
                offset: 44,
                shader_location: 5,
                format: wgpu::VertexFormat::Uint32,
            },
            // location 6: is_hovered (u32)
            wgpu::VertexAttribute {
                offset: 48,
                shader_location: 6,
                format: wgpu::VertexFormat::Uint32,
            },
            // location 7: border_color (vec4<f32>)
            wgpu::VertexAttribute {
                offset: 52,
                shader_location: 7,
                format: wgpu::VertexFormat::Float32x4,
            },
            // location 8: border_px (f32)
            wgpu::VertexAttribute {
                offset: 68,
                shader_location: 8,
                format: wgpu::VertexFormat::Float32,
            },
            // location 9: selection_color (vec4<f32>)
            wgpu::VertexAttribute {
                offset: 72,
                shader_location: 9,
                format: wgpu::VertexFormat::Float32x4,
            },
            // location 10: selection_px (f32)
            wgpu::VertexAttribute {
                offset: 88,
                shader_location: 10,
                format: wgpu::VertexFormat::Float32,
            },
        ];

        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<CandleInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: ATTRS,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 2], // screen-space pixels
    pub color: [f32; 4],    // RGBA
}

impl Vertex {
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        static ATTRS: &[wgpu::VertexAttribute] = &[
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
        ];

        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: ATTRS,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uniforms {
    pub viewport_size: [f32; 2],
}

// ========================================================================
// Shaders
// ========================================================================

const CANDLE_BODY_SHADER: &str = r#"
struct Uniforms {
    viewport_size: vec2<f32>,
}

@group(0) @binding(0)
var<uniform> uniforms: Uniforms;

struct VertexInput {
    @builtin(vertex_index) vertex_index: u32,
}

struct InstanceInput {
    @location(2) body_rect: vec4<f32>,
    @location(3) wick_data: vec3<f32>,
    @location(4) body_color: vec4<f32>,
    @location(5) is_selected: u32,
    @location(6) is_hovered: u32,
    @location(7) border_color: vec4<f32>,
    @location(8) border_px: f32,
    @location(9) selection_color: vec4<f32>,
    @location(10) selection_px: f32,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) body_color: vec4<f32>,
    @location(2) border_color: vec4<f32>,
    @location(3) selection_color: vec4<f32>,
    @location(4) border_px_norm: f32,
    @location(5) selection_px_norm: f32,
    @location(6) is_selected: u32,
    @location(7) is_hovered: u32,
    @location(8) body_size_px: vec2<f32>,
    @location(9) wick_data: vec3<f32>,
    @location(10) body_rect: vec4<f32>,
}

@vertex
fn vs_main(vertex: VertexInput, instance: InstanceInput) -> VertexOutput {
    var out: VertexOutput;
    var uv: vec2<f32>;
    var pos: vec2<f32>;

    let x1 = instance.body_rect.x;
    let y1 = instance.body_rect.y;
    let x2 = instance.body_rect.z;
    let y2 = instance.body_rect.w;

    switch vertex.vertex_index {
        case 0u: { pos = vec2<f32>(x1, y1); uv = vec2<f32>(0.0, 0.0); }
        case 1u: { pos = vec2<f32>(x2, y1); uv = vec2<f32>(1.0, 0.0); }
        case 2u: { pos = vec2<f32>(x1, y2); uv = vec2<f32>(0.0, 1.0); }
        case 3u: { pos = vec2<f32>(x1, y2); uv = vec2<f32>(0.0, 1.0); }
        case 4u: { pos = vec2<f32>(x2, y1); uv = vec2<f32>(1.0, 0.0); }
        default: { pos = vec2<f32>(x2, y2); uv = vec2<f32>(1.0, 1.0); }
    }

    let ndc_x = (pos.x / uniforms.viewport_size.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (pos.y / uniforms.viewport_size.y) * 2.0;

    out.clip_position = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.uv = uv;
    out.body_color = instance.body_color;
    out.border_color = instance.border_color;
    out.selection_color = instance.selection_color;
    out.is_selected = instance.is_selected;
    out.is_hovered = instance.is_hovered;
    out.wick_data = instance.wick_data;
    out.body_rect = instance.body_rect;

    let body_width_px = x2 - x1;
    let body_height_px = y2 - y1;
    out.body_size_px = vec2<f32>(body_width_px, body_height_px);
    out.border_px_norm = instance.border_px;
    out.selection_px_norm = instance.selection_px;

    return out;
}

struct FragmentInput {
    @location(0) uv: vec2<f32>,
    @location(1) body_color: vec4<f32>,
    @location(2) border_color: vec4<f32>,
    @location(3) selection_color: vec4<f32>,
    @location(4) border_px_norm: f32,
    @location(5) selection_px_norm: f32,
    @location(6) is_selected: u32,
    @location(7) is_hovered: u32,
    @location(8) body_size_px: vec2<f32>,
    @location(9) wick_data: vec3<f32>,
    @location(10) body_rect: vec4<f32>,
}

@fragment
fn fs_main(in: FragmentInput) -> @location(0) vec4<f32> {
    let dist_left = in.uv.x;
    let dist_right = 1.0 - in.uv.x;
    let body_width_px = in.body_size_px.x;
    let border_threshold = in.border_px_norm / body_width_px;
    let selection_threshold = in.selection_px_norm / body_width_px;

    if (in.is_selected == 1u && (dist_left < selection_threshold || dist_right < selection_threshold)) {
        return in.selection_color;
    }
    if (dist_left < border_threshold || dist_right < border_threshold) {
        return in.border_color;
    }
    return in.body_color;
}
"#;

const OVERLAY_SHADER: &str = r#"
struct Uniforms {
    viewport_size: vec2<f32>,
}

@group(0) @binding(0)
var<uniform> uniforms: Uniforms;

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let ndc_x = (in.position.x / uniforms.viewport_size.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (in.position.y / uniforms.viewport_size.y) * 2.0;
    out.clip_position = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.color = in.color;
    return out;
}

struct FragmentInput {
    @location(0) color: vec4<f32>,
}

@fragment
fn fs_main(in: FragmentInput) -> @location(0) vec4<f32> {
    return in.color;
}
"#;

// ========================================================================
// CandleSeries
// ========================================================================

pub struct CandleSeries {
    // Data
    candles: Vec<RenderCandle>,

    // GPU resources (created in init)
    candle_pipeline: Option<wgpu::RenderPipeline>,
    overlay_pipeline: Option<wgpu::RenderPipeline>,
    uniform_buffer: Option<wgpu::Buffer>,
    uniform_bind_group: Option<wgpu::BindGroup>,

    // Per-frame buffers (recreated/resized in prepare)
    instance_buffer: Option<wgpu::Buffer>,
    instance_count: u32,
    wick_buffer: Option<wgpu::Buffer>,
    wick_vertex_count: u32,

    // Colors
    up_color: [f32; 4],
    down_color: [f32; 4],
}

impl CandleSeries {
    pub fn new() -> Self {
        Self {
            candles: Vec::new(),
            candle_pipeline: None,
            overlay_pipeline: None,
            uniform_buffer: None,
            uniform_bind_group: None,
            instance_buffer: None,
            instance_count: 0,
            wick_buffer: None,
            wick_vertex_count: 0,
            up_color: [0.0, 0.8, 0.4, 1.0],   // green
            down_color: [0.9, 0.2, 0.2, 1.0], // red
        }
    }

    pub fn set_candles(&mut self, candles: Vec<RenderCandle>) {
        self.candles = candles;
    }

    fn build_instances(&self, transform: &Transform) -> Vec<CandleInstance> {
        let mut instances = Vec::new();

        for c in &self.candles {
            // Viewport culling
            if c.x_close < transform.x_min || c.x_open > transform.x_max {
                continue;
            }

            let x1 = transform.x_to_px(c.x_open);
            let x2 = transform.x_to_px(c.x_close);
            let body_top_px = transform.y_to_px(c.body_top);
            let body_bottom_px = transform.y_to_px(c.body_bottom);
            let wick_top_px = transform.y_to_px(c.high);
            let wick_bottom_px = transform.y_to_px(c.low);

            // Inset body from candle period edges (leave gap between candles)
            let candle_width = (x2 - x1).abs();
            let inset = (candle_width * 0.1).max(0.5);
            let bx1 = x1 + inset;
            let bx2 = x2 - inset;

            // Ensure minimum 1px body height (doji)
            let body_h = (body_bottom_px - body_top_px).abs();
            let (by1, by2) = if body_h < 1.0 {
                let mid = (body_top_px + body_bottom_px) / 2.0;
                (mid - 0.5, mid + 0.5)
            } else {
                (body_top_px, body_bottom_px)
            };

            let color = if c.is_up {
                self.up_color
            } else {
                self.down_color
            };

            let wick_x = (bx1 + bx2) / 2.0;

            instances.push(CandleInstance {
                body_rect: [bx1, by1, bx2, by2],
                wick_x,
                wick_top: wick_top_px,
                wick_bottom: wick_bottom_px,
                body_color: color,
                is_selected: 0,
                is_hovered: 0,
                border_color: [0.0, 0.0, 0.0, 0.6],
                border_px: 1.0,
                selection_color: [1.0, 1.0, 0.0, 1.0],
                selection_px: 2.0,
                _padding: [0.0; 3],
            });
        }

        instances
    }

    fn build_wicks(&self, instances: &[CandleInstance]) -> Vec<Vertex> {
        let mut vertices = Vec::new();

        for inst in instances {
            let wick_x = inst.wick_x;
            let body_top = inst.body_rect[1];
            let body_bottom = inst.body_rect[3];
            let wick_top = inst.wick_top;
            let wick_bottom = inst.wick_bottom;

            let color = inst.body_color;
            let half_w = 0.5; // 1px wide wick

            // Upper wick: from wick_top to body_top
            let upper_h = (body_top - wick_top).abs();
            if upper_h >= 1.0 {
                let top = wick_top.min(body_top);
                let bot = wick_top.max(body_top);
                vertices.push(Vertex {
                    position: [wick_x - half_w, top],
                    color,
                });
                vertices.push(Vertex {
                    position: [wick_x + half_w, top],
                    color,
                });
                vertices.push(Vertex {
                    position: [wick_x - half_w, bot],
                    color,
                });
                vertices.push(Vertex {
                    position: [wick_x - half_w, bot],
                    color,
                });
                vertices.push(Vertex {
                    position: [wick_x + half_w, top],
                    color,
                });
                vertices.push(Vertex {
                    position: [wick_x + half_w, bot],
                    color,
                });
            }

            // Lower wick: from body_bottom to wick_bottom
            let lower_h = (wick_bottom - body_bottom).abs();
            if lower_h >= 1.0 {
                let top = body_bottom.min(wick_bottom);
                let bot = body_bottom.max(wick_bottom);
                vertices.push(Vertex {
                    position: [wick_x - half_w, top],
                    color,
                });
                vertices.push(Vertex {
                    position: [wick_x + half_w, top],
                    color,
                });
                vertices.push(Vertex {
                    position: [wick_x - half_w, bot],
                    color,
                });
                vertices.push(Vertex {
                    position: [wick_x - half_w, bot],
                    color,
                });
                vertices.push(Vertex {
                    position: [wick_x + half_w, top],
                    color,
                });
                vertices.push(Vertex {
                    position: [wick_x + half_w, bot],
                    color,
                });
            }
        }

        vertices
    }
}

impl Series for CandleSeries {
    fn init(&mut self, device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) {
        use wgpu::util::DeviceExt;

        // Uniform buffer
        let uniform_data = Uniforms {
            viewport_size: [1.0, 1.0],
        };
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("CandleSeries Uniforms"),
            contents: bytemuck::bytes_of(&uniform_data),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // Bind group layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("CandleSeries BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("CandleSeries BG"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("CandleSeries Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        // Alpha blend state (shared)
        let blend_state = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        };

        let color_target = [Some(wgpu::ColorTargetState {
            format,
            blend: Some(blend_state),
            write_mask: wgpu::ColorWrites::ALL,
        })];

        // Candle body pipeline (instanced, no vertex buffer)
        let candle_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Candle Body Shader"),
            source: wgpu::ShaderSource::Wgsl(CANDLE_BODY_SHADER.into()),
        });

        let candle_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Candle Body Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &candle_shader,
                entry_point: Some("vs_main"),
                buffers: &[CandleInstance::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &candle_shader,
                entry_point: Some("fs_main"),
                targets: &color_target,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Overlay pipeline (vertex-based, for wicks)
        let overlay_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Overlay Shader"),
            source: wgpu::ShaderSource::Wgsl(OVERLAY_SHADER.into()),
        });

        let overlay_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Overlay Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &overlay_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &overlay_shader,
                entry_point: Some("fs_main"),
                targets: &color_target,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        self.candle_pipeline = Some(candle_pipeline);
        self.overlay_pipeline = Some(overlay_pipeline);
        self.uniform_buffer = Some(uniform_buffer);
        self.uniform_bind_group = Some(bind_group);
    }

    fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        transform: &Transform,
        viewport: PhysicalRect,
    ) {
        use wgpu::util::DeviceExt;

        // Update uniforms
        if let Some(ref buf) = self.uniform_buffer {
            let uniforms = Uniforms {
                viewport_size: [viewport.width as f32, viewport.height as f32],
            };
            queue.write_buffer(buf, 0, bytemuck::bytes_of(&uniforms));
        }

        // Build instances
        let instances = self.build_instances(transform);
        self.instance_count = instances.len() as u32;

        if !instances.is_empty() {
            let data = bytemuck::cast_slice(&instances);
            let needed = data.len() as u64;

            match &self.instance_buffer {
                Some(buf) if buf.size() >= needed => {
                    queue.write_buffer(buf, 0, data);
                }
                _ => {
                    self.instance_buffer = Some(device.create_buffer_init(
                        &wgpu::util::BufferInitDescriptor {
                            label: Some("Candle Instance Buffer"),
                            contents: data,
                            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        },
                    ));
                }
            }
        } else {
            self.instance_buffer = None;
        }

        // Build wicks
        let wicks = self.build_wicks(&instances);
        self.wick_vertex_count = wicks.len() as u32;

        if !wicks.is_empty() {
            let data = bytemuck::cast_slice(&wicks);
            let needed = data.len() as u64;

            match &self.wick_buffer {
                Some(buf) if buf.size() >= needed => {
                    queue.write_buffer(buf, 0, data);
                }
                _ => {
                    self.wick_buffer = Some(device.create_buffer_init(
                        &wgpu::util::BufferInitDescriptor {
                            label: Some("Wick Vertex Buffer"),
                            contents: data,
                            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        },
                    ));
                }
            }
        } else {
            self.wick_buffer = None;
        }
    }

    fn render<'a>(&'a self, render_pass: &mut wgpu::RenderPass<'a>, _viewport: PhysicalRect) {
        let bind_group = match &self.uniform_bind_group {
            Some(bg) => bg,
            None => return,
        };

        // Draw wicks first (behind bodies)
        if let (Some(pipeline), Some(buffer)) = (&self.overlay_pipeline, &self.wick_buffer) {
            if self.wick_vertex_count > 0 {
                render_pass.set_pipeline(pipeline);
                render_pass.set_bind_group(0, bind_group, &[]);
                render_pass.set_vertex_buffer(0, buffer.slice(..));
                render_pass.draw(0..self.wick_vertex_count, 0..1);
            }
        }

        // Draw candle bodies
        if let (Some(pipeline), Some(buffer)) = (&self.candle_pipeline, &self.instance_buffer) {
            if self.instance_count > 0 {
                render_pass.set_pipeline(pipeline);
                render_pass.set_bind_group(0, bind_group, &[]);
                render_pass.set_vertex_buffer(0, buffer.slice(..));
                render_pass.draw(0..6, 0..self.instance_count);
            }
        }
    }

    fn z_order(&self) -> u32 {
        0
    }

    fn hit_test(&self, _x: f32, _y: f32, _transform: &Transform) -> Option<Box<dyn std::any::Any>> {
        None
    }
}
