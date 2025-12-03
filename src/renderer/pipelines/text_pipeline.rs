//! Text Rendering Pipeline
//!
//! Dedicated pipeline for rendering text using glyph atlas textures.

pub use crate::renderer::text_vertex::TextVertex;

const TEXT_SHADER: &str = r#"
struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
}

struct VSOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@group(0) @binding(0)
var atlas_tex: texture_2d<f32>;

@group(0) @binding(1)
var atlas_sampler: sampler;

// RFC-HAL-064 Phase 3: sRGB↔linear conversion helpers
// Standard sRGB transfer function with 0.04045 / 12.92 / 2.4 constants

fn srgb_to_linear_channel(s: f32) -> f32 {
    if s <= 0.04045 {
        return s / 12.92;
    } else {
        return pow((s + 0.055) / 1.055, 2.4);
    }
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_to_linear_channel(c.r),
        srgb_to_linear_channel(c.g),
        srgb_to_linear_channel(c.b)
    );
}

fn linear_to_srgb_channel(l: f32) -> f32 {
    if l <= 0.0031308 {
        return l * 12.92;
    } else {
        return 1.055 * pow(l, 1.0 / 2.4) - 0.055;
    }
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        linear_to_srgb_channel(c.r),
        linear_to_srgb_channel(c.g),
        linear_to_srgb_channel(c.b)
    );
}

@vertex
fn vs_main(input: VertexInput) -> VSOut {
    var output: VSOut;
    output.pos = vec4<f32>(input.position, 0.0, 1.0);
    output.uv = input.uv;
    output.color = input.color;
    return output;
}

// RFC-HAL-064 Phase 3: Per-channel LCD subpixel compositing
//
// Atlas semantics:
// - SubpixelRgb glyphs: cov.rgb = per-channel LCD coverage
// - Grayscale glyphs: cov.r == cov.g == cov.b == coverage (degenerates cleanly)
//
// Linear-light compositing:
// 1. Convert foreground color from sRGB to linear
// 2. Multiply by per-channel coverage
// 3. Convert back to sRGB
// 4. Output premultiplied RGBA for blend state
@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    let cov = textureSample(atlas_tex, atlas_sampler, in.uv);

    // RFC-HAL-064 Phase 3.5: LCD edge-shaping (coverage thinning)
    let cov_shaped = pow(cov.rgb, vec3<f32>(1.40, 1.40, 1.40));

    // Convert foreground color to linear space
    let fg_linear = srgb_to_linear(in.color.rgb);

    // Per-channel coverage multiplication in linear space (using shaped coverage)
    let out_linear = fg_linear * cov_shaped;

    // Convert back to sRGB
    let out_srgb = linear_to_srgb(out_linear);

    // Alpha = max shaped channel coverage (visible coverage for blending)
    let alpha = in.color.a * max(max(cov_shaped.r, cov_shaped.g), cov_shaped.b);

    // Output premultiplied RGBA
    return vec4(out_srgb, alpha);
}
"#;

/// Text rendering pipeline with bind group layout.
pub struct TextPipeline {
    pub pipeline: wgpu::RenderPipeline,
    pub bind_group_layout: wgpu::BindGroupLayout,
}

/// Create the text rendering pipeline.
pub fn create_text_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> TextPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Text Shader"),
        source: wgpu::ShaderSource::Wgsl(TEXT_SHADER.into()),
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Text Bind Group Layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Text Pipeline Layout"),
        bind_group_layouts: &[&bind_group_layout],
        push_constant_ranges: &[],
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Text Pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[TextVertex::desc()],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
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
    });

    TextPipeline {
        pipeline,
        bind_group_layout,
    }
}
