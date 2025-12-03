//! Text Rendering Pipeline
//!
//! Dedicated pipeline for rendering text using glyph atlas textures.
//!
//! Platform-specific shader selection:
//! - macOS: Simple grayscale mask shader (CoreText provides native AA)
//! - Other: LCD-AA with background sampling (RFC-HAL-064 Phase 5)

pub use crate::renderer::text_vertex::TextVertex;

/// macOS: Simple grayscale mask shader.
/// CoreText already provides high-quality anti-aliased glyphs.
/// We just need to apply coverage as alpha mask.
#[cfg(target_os = "macos")]
const TEXT_SHADER: &str = r#"
struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) screen_uv: vec2<f32>,  // Unused on macOS but kept for vertex layout compatibility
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

// Bindings 2-3 declared but unused on macOS (kept for bind group compatibility)
@group(0) @binding(2)
var bg_tex: texture_2d<f32>;

@group(0) @binding(3)
var bg_sampler: sampler;

@vertex
fn vs_main(input: VertexInput) -> VSOut {
    var output: VSOut;
    output.pos = vec4<f32>(input.position, 0.0, 1.0);
    output.uv = input.uv;
    output.color = input.color;
    return output;
}

// Simple grayscale mask shader for macOS
// CoreText rasterizes high-quality AA glyphs - we just apply as mask
@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    // Sample coverage from atlas (RGB channels contain coverage)
    let cov = textureSample(atlas_tex, atlas_sampler, in.uv);

    // Average RGB to get grayscale coverage
    // (CoreText LCD glyphs have per-channel values, averaging gives smooth AA)
    let alpha = (cov.r + cov.g + cov.b) / 3.0;

    // Foreground color from vertex
    let fg = in.color.rgb;

    // Simple mask: fg * alpha, with premultiplied output
    return vec4(fg * alpha, alpha);
}
"#;

/// Non-macOS: LCD-AA shader with background sampling (RFC-HAL-064 Phase 5)
#[cfg(not(target_os = "macos"))]
const TEXT_SHADER: &str = r#"
struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) screen_uv: vec2<f32>,
}

struct VSOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) screen_uv: vec2<f32>,
}

@group(0) @binding(0)
var atlas_tex: texture_2d<f32>;

@group(0) @binding(1)
var atlas_sampler: sampler;

@group(0) @binding(2)
var bg_tex: texture_2d<f32>;

@group(0) @binding(3)
var bg_sampler: sampler;

@vertex
fn vs_main(input: VertexInput) -> VSOut {
    var output: VSOut;
    output.pos = vec4<f32>(input.position, 0.0, 1.0);
    output.uv = input.uv;
    output.color = input.color;
    output.screen_uv = input.screen_uv;
    return output;
}

// LCD-AA compositing with background sampling
@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    // Sample glyph coverage from atlas
    let cov = textureSample(atlas_tex, atlas_sampler, in.uv);

    // LCD edge-shaping (coverage thinning)
    let cov_shaped = pow(cov.rgb, vec3<f32>(1.40, 1.40, 1.40));

    // Sample background from prepass texture
    let bg = textureSample(bg_tex, bg_sampler, in.screen_uv).rgb;

    // Foreground color from vertex
    let fg = in.color.rgb;

    // Per-channel LCD compositing
    let out_rgb = mix(bg, fg, cov_shaped);

    // Alpha = max coverage channel
    let alpha = max(max(cov_shaped.r, cov_shaped.g), cov_shaped.b);

    // Output premultiplied RGBA
    return vec4(out_rgb * alpha, alpha);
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

    // Bind group layout with 4 bindings (all platforms, for compatibility)
    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Text Bind Group Layout"),
        entries: &[
            // @binding(0) atlas_tex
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
            // @binding(1) atlas_sampler
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            // @binding(2) bg_tex
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            // @binding(3) bg_sampler
            wgpu::BindGroupLayoutEntry {
                binding: 3,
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
