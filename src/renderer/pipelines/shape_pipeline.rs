//! GPU pipeline for the constrained analytic SDF shapes of SPEC-R-003.
//!
//! The shader projects logical quad positions with the renderer's globals and
//! evaluates coverage from the per-vertex shape inputs. The profiles include
//! HAL-358 luminous contours and HAL-388 two-lobe local ambient glow.

use bytemuck::{Pod, Zeroable};
use std::sync::Arc;

const SHAPE_SHADER_SRC: &str = include_str!("../shaders/shape.wgsl");

/// Numeric selectors for the analytic profiles in `shape.wgsl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ShapeType {
    /// Circle defined by a center and radius.
    Circle = 0,

    /// Ellipse defined by a center and two radii.
    Ellipse = 1,

    /// A single straight segment.
    Line = 2,

    /// One straight segment of a polyline.
    Polyline = 3,

    /// Luminous contour segment with endpoint ownership and front gains.
    LuminousContour = 4,

    /// Local ambient glow with up to two elliptical lobes.
    LocalAmbientGlow = 5,
}

/// A 112-byte vertex record for an analytic shape quad.
///
/// The shape selector determines how the shader interprets the parameter vectors
/// and gains. Callers supply the raw geometry and material inputs for that profile.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct ShapeVertex {
    /// Logical quad position projected by the vertex shader.
    pub position: [f32; 2],

    /// Logical sample position forwarded as `world_pos` for distance evaluation.
    pub local_pos: [f32; 2],

    /// Straight linear RGBA for the shape, or for lobe 0 of local ambient glow.
    pub color: [f32; 4],

    /// Primary geometry in logical coordinates.
    ///
    /// Circles use center in `xy` and radius in `z`. Ellipses and glow lobe 0
    /// use center in `xy` and radii in `zw`. Line, polyline and luminous contour
    /// segments use start in `xy` and end in `zw`.
    pub params0: [f32; 4],

    /// Segment width and halo inputs, or the geometry of glow lobe 1.
    ///
    /// Line, polyline and luminous contour segments use
    /// `[half_width, halo_radius, halo_intensity, halo_falloff]`, with logical
    /// lengths for width and radius. Ordinary segments use zero for the halo
    /// lanes. Glow lobe 1 uses its logical center in `xy` and radii in `zw`.
    pub params1: [f32; 4],

    /// Start and end ownership-plane normals for luminous contours, in `xy`
    /// and `zw` respectively. For local ambient glow, this holds the straight
    /// linear RGBA of lobe 1.
    pub params2: [f32; 4],

    /// Luminous contour material or local ambient glow orientations.
    ///
    /// Contours use `[core_lift, inner_radius, inner_intensity, front_opacity_boost]`.
    /// Glow uses the cosine and sine of lobe 0 followed by those of lobe 1.
    pub params3: [f32; 4],

    /// Front gains at the start and end of a luminous contour's analytic region.
    /// Local ambient glow uses these lanes for lobe 0 and lobe 1 intensities.
    pub contour_gains: [f32; 2],

    /// Numeric [`ShapeType`] selector for the shader.
    pub shape_type: u32,

    _pad: u32,
}

impl ShapeVertex {
    /// The nine shader attributes in location order, from position to shape selector.
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 9] = [
        wgpu::VertexAttribute {
            offset:          0,
            shader_location: 0,
            format:          wgpu::VertexFormat::Float32x2,
        },
        wgpu::VertexAttribute {
            offset:          8,
            shader_location: 1,
            format:          wgpu::VertexFormat::Float32x2,
        },
        wgpu::VertexAttribute {
            offset:          16,
            shader_location: 2,
            format:          wgpu::VertexFormat::Float32x4,
        },
        wgpu::VertexAttribute {
            offset:          32,
            shader_location: 3,
            format:          wgpu::VertexFormat::Float32x4,
        },
        wgpu::VertexAttribute {
            offset:          48,
            shader_location: 4,
            format:          wgpu::VertexFormat::Float32x4,
        },
        wgpu::VertexAttribute {
            offset:          64,
            shader_location: 5,
            format:          wgpu::VertexFormat::Float32x4,
        },
        wgpu::VertexAttribute {
            offset:          80,
            shader_location: 6,
            format:          wgpu::VertexFormat::Float32x4,
        },
        wgpu::VertexAttribute {
            offset:          96,
            shader_location: 7,
            format:          wgpu::VertexFormat::Float32x2,
        },
        wgpu::VertexAttribute {
            offset:          104,
            shader_location: 8,
            format:          wgpu::VertexFormat::Uint32,
        },
    ];

    /// Returns the per-vertex buffer layout with the stride of `Self` and
    /// the static [`Self::ATTRIBUTES`] list.
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode:    wgpu::VertexStepMode::Vertex,
            attributes:   &Self::ATTRIBUTES,
        }
    }

    /// Packs the supplied positions, color, first two parameter vectors and
    /// numeric shape selector. The remaining parameter vectors, gains and
    /// padding start at zero.
    pub fn new(position: [f32; 2], local_pos: [f32; 2], color: [f32; 4], params0: [f32; 4], params1: [f32; 4], shape_type: ShapeType) -> Self {
        Self {
            position,
            local_pos,
            color,
            params0,
            params1,
            params2: [0.0; 4],
            params3: [0.0; 4],
            contour_gains: [0.0; 2],
            shape_type: shape_type as u32,
            _pad: 0,
        }
    }

    /// Packs a [`ShapeType::LuminousContour`] vertex with the supplied color,
    /// parameter vectors and front gains. Copies `position` into both position
    /// fields and zeroes the padding.
    pub fn new_luminous_contour(
        position: [f32; 2],
        color: [f32; 4],
        params0: [f32; 4],
        params1: [f32; 4],
        params2: [f32; 4],
        params3: [f32; 4],
        contour_gains: [f32; 2],
    ) -> Self {
        Self {
            position,
            local_pos: position,
            color,
            params0,
            params1,
            params2,
            params3,
            contour_gains,
            shape_type: ShapeType::LuminousContour as u32,
            _pad: 0,
        }
    }
}

/// GPU pipeline and layout for analytic shape draws.
///
/// The renderer supplies the bind group and geometry buffers and issues the draw.
pub struct ShapePipeline {
    layout:   Option<Arc<wgpu::PipelineLayout>>,
    pipeline: Option<wgpu::RenderPipeline>,
}

impl ShapePipeline {
    /// Creates the shader, pipeline layout and render pipeline on `device`
    /// for the color target `format`.
    ///
    /// Pass the renderer-owned globals layout as `globals_layout` for group 0.
    /// The pipeline consumes [`ShapeVertex`] input in triangle lists and
    /// blends the premultiplied output with source-over for color and alpha.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, globals_layout: &wgpu::BindGroupLayout) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label:  Some("Shape SDF Shader"),
            source: wgpu::ShaderSource::Wgsl(SHAPE_SHADER_SRC.into()),
        });

        let layout = Arc::new(device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label:              Some("Shape Pipeline Layout"),
            bind_group_layouts: &[Some(globals_layout)],
            immediate_size:     0,
        }));

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label:          Some("Shape SDF Pipeline"),
            layout:         Some(&layout),
            vertex:         wgpu::VertexState {
                module:              &shader,
                entry_point:         Some("vs_main"),
                buffers:             &[Some(ShapeVertex::desc())],
                compilation_options: Default::default(),
            },
            fragment:       Some(wgpu::FragmentState {
                module:              &shader,
                entry_point:         Some("fs_main"),
                targets:             &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent::OVER,
                        alpha: wgpu::BlendComponent::OVER,
                    }),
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

        Self {
            layout:   Some(layout),
            pipeline: Some(pipeline),
        }
    }

    /// Reports whether a render pipeline is present.
    pub fn is_ready(&self) -> bool {
        self.pipeline.is_some()
    }

    /// Leaves the pipeline state as-is. The renderer handles geometry upload.
    #[allow(dead_code)]
    pub fn prepare(&mut self, _device: &wgpu::Device, _queue: &wgpu::Queue) {}

    /// Binds the stored pipeline to the render pass when one is present.
    /// Binding resources and emitting draws remain the caller's responsibility.
    #[allow(dead_code)]
    pub fn render<'a>(&'a self, render_pass: &mut wgpu::RenderPass<'a>) {
        if let Some(pipeline) = &self.pipeline {
            render_pass.set_pipeline(pipeline);
        }
    }

    /// Borrows the render pipeline, if present.
    #[allow(dead_code)]
    pub fn pipeline(&self) -> Option<&wgpu::RenderPipeline> {
        self.pipeline.as_ref()
    }

    /// Borrows the pipeline layout, if present.
    #[allow(dead_code)]
    pub fn layout(&self) -> Option<&wgpu::PipelineLayout> {
        self.layout.as_deref()
    }
}

impl Default for ShapePipeline {
    /// Starts with neither GPU handle, in the unready state.
    fn default() -> Self {
        Self {
            layout:   None,
            pipeline: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shape_type_values() {
        assert_eq!(ShapeType::Circle as u8, 0);
        assert_eq!(ShapeType::Ellipse as u8, 1);
        assert_eq!(ShapeType::Line as u8, 2);
        assert_eq!(ShapeType::Polyline as u8, 3);
        assert_eq!(ShapeType::LuminousContour as u8, 4);
    }

    #[test]
    fn test_shape_pipeline_default() {
        let pipeline = ShapePipeline::default();
        assert!(!pipeline.is_ready());
    }

    #[test]
    fn test_shape_vertex_layout() {
        let desc = ShapeVertex::desc();
        assert_eq!(desc.array_stride, 112);
        assert_eq!(desc.step_mode, wgpu::VertexStepMode::Vertex);
        assert_eq!(desc.attributes.len(), 9);
        assert_eq!(
            desc.attributes[8],
            wgpu::VertexAttribute {
                offset:          104,
                shader_location: 8,
                format:          wgpu::VertexFormat::Uint32,
            }
        );
    }

    #[test]
    fn test_shape_vertex_constructor_sets_type_and_padding() {
        let vertex = ShapeVertex::new([1.0, 2.0], [3.0, 4.0], [0.25, 0.5, 0.75, 1.0], [5.0, 6.0, 7.0, 8.0], [9.0, 10.0, 11.0, 12.0], ShapeType::Polyline);

        assert_eq!(vertex.position, [1.0, 2.0]);
        assert_eq!(vertex.local_pos, [3.0, 4.0]);
        assert_eq!(vertex.shape_type, 3);
        assert_eq!(vertex.params2, [0.0; 4]);
        assert_eq!(vertex.params3, [0.0; 4]);
        assert_eq!(vertex.contour_gains, [0.0; 2]);
        assert_eq!(vertex._pad, 0);
    }

    #[test]
    fn luminous_shape_vertex_has_explicit_ownership_and_gain_lanes() {
        let vertex = ShapeVertex::new_luminous_contour(
            [1.0, 2.0],
            [0.1, 0.2, 0.3, 0.4],
            [1.0, 2.0, 5.0, 6.0],
            [0.5, 3.0, 0.08, 4.0],
            [1.0, 0.0, 0.0, 1.0],
            [0.4, 1.5, 0.6, 0.75],
            [0.25, 0.75],
        );

        assert_eq!(vertex.params2, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(vertex.params3, [0.4, 1.5, 0.6, 0.75]);
        assert_eq!(vertex.contour_gains, [0.25, 0.75]);
        assert_eq!(vertex.shape_type, ShapeType::LuminousContour as u32);
    }

    #[test]
    fn test_shape_shader_is_not_placeholder() {
        assert!(SHAPE_SHADER_SRC.contains("sd_circle"));
        assert!(SHAPE_SHADER_SRC.contains("sd_segment"));
        assert!(!SHAPE_SHADER_SRC.contains("Placeholder fragment shader"));
    }
}
