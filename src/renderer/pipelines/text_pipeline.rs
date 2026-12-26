//! GPU text pipeline construction for the renderer.
//!
//! The pipeline uses the renderer's shared globals at bind group 0 and text
//! resources at bind group 1 (SPEC-HAL-085A). It selects `text_macos.wgsl` on
//! macOS and `text.wgsl` on other targets. Both shaders sample grayscale atlas
//! coverage.

pub use crate::renderer::text_vertex::TextVertex;

// The macOS shader applies the grayscale contrast adjustment to both RGB and alpha.
#[cfg(target_os = "macos")]
const TEXT_SHADER: &str = include_str!("../shaders/text_macos.wgsl");

#[cfg(not(target_os = "macos"))]
const TEXT_SHADER: &str = include_str!("../shaders/text.wgsl");

/// A GPU text draw pipeline paired with the layout used to create its text-resource bind group.
pub struct TextPipeline {
    /// Text draw pipeline configured for the supplied color format and [`TextVertex`] input.
    pub pipeline: wgpu::RenderPipeline,

    /// Fragment-stage resource layout at bind group 1.
    ///
    /// Binding 0 is a filterable, single-sample 2D atlas texture. Binding 1 is a
    /// filtering sampler. Binding 2 is a text-parameters uniform buffer without
    /// a dynamic offset.
    pub resources_bind_group_layout: wgpu::BindGroupLayout,
}

/// Creates the text draw pipeline and its text-resource layout on `device`.
///
/// Supply the color attachment `format` and the renderer-owned shared globals
/// layout for that device. Create the text-resource bind group separately with
/// the returned layout.
///
/// The pipeline uses `vs_main` for [`TextVertex`] input and `fs_main` for
/// fragment shading, with premultiplied-alpha blending into the color target.
/// It draws triangle lists without culling or depth testing.
pub fn create_text_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat, globals_bind_group_layout: &wgpu::BindGroupLayout) -> TextPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label:  Some("Text Shader"),
        source: wgpu::ShaderSource::Wgsl(TEXT_SHADER.into()),
    });

    let resources_bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label:   Some("Text Resources Bind Group Layout"),
        entries: &[
            // @group(1) @binding(0) atlas_tex
            wgpu::BindGroupLayoutEntry {
                binding:    0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty:         wgpu::BindingType::Texture {
                    sample_type:    wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled:   false,
                },
                count:      None,
            },
            // @group(1) @binding(1) atlas_sampler
            wgpu::BindGroupLayoutEntry {
                binding:    1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty:         wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count:      None,
            },
            // @group(1) @binding(2) text_params (gamma_g grayscale contrast)
            wgpu::BindGroupLayoutEntry {
                binding:    2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty:         wgpu::BindingType::Buffer {
                    ty:                 wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size:   None,
                },
                count:      None,
            },
        ],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label:              Some("Text Pipeline Layout"),
        bind_group_layouts: &[Some(globals_bind_group_layout), Some(&resources_bind_group_layout)],
        immediate_size:     0,
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label:          Some("Text Pipeline"),
        layout:         Some(&pipeline_layout),
        vertex:         wgpu::VertexState {
            module:              &shader,
            entry_point:         Some("vs_main"),
            buffers:             &[Some(TextVertex::desc())],
            compilation_options: Default::default(),
        },
        fragment:       Some(wgpu::FragmentState {
            module:              &shader,
            entry_point:         Some("fs_main"),
            targets:             &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive:      wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil:  None,
        multisample:    wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache:          None,
    });

    TextPipeline {
        pipeline,
        resources_bind_group_layout,
    }
}
