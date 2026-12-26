//! Vertex format shared by the renderer's text pipelines (SPEC-HAL-085A).
//!
//! Both pipelines use [`TextVertex`] for grayscale glyphs and solid text geometry.

use bytemuck::{Pod, Zeroable};

/// Five per-vertex attributes for glyph quads and solid text geometry.
///
/// The renderer resolves glyph texture coordinates during Compile and manages
/// atlas residency for the compiled plan.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct TextVertex {
    /// CPU-provided normalized device coordinates. The vertex shaders use
    /// these directly with clip Z of zero and W of one.
    pub position: [f32; 2],

    /// Normalized glyph atlas coordinates for grayscale coverage sampling.
    pub uv: [f32; 2],

    /// Straight foreground RGBA components as floating-point values.
    /// The fragment shaders multiply RGB by the resulting alpha to produce
    /// premultiplied output.
    pub color: [f32; 4],

    /// Screen-space UVs retained for vertex layout compatibility. The
    /// non-macOS vertex stage forwards them. Both fragment shaders leave
    /// them unused.
    pub screen_uv: [f32; 2],

    /// Signed coverage selector for the current text shaders.
    ///
    /// Negative values select solid backgrounds and carets. Nonnegative
    /// values sample grayscale coverage at `uv`, regardless of magnitude.
    pub downsample_u: f32,
}

impl TextVertex {
    /// Returns the per-vertex buffer layout with a stride of
    /// `size_of::<TextVertex>()` bytes. Shader locations 0 through 4 follow
    /// field order, at byte offsets 0, 8, 16, 32 and 40.
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<TextVertex>() as wgpu::BufferAddress,
            step_mode:    wgpu::VertexStepMode::Vertex,
            attributes:   &[
                wgpu::VertexAttribute {
                    offset:          0,
                    shader_location: 0,
                    format:          wgpu::VertexFormat::Float32x2, // position
                },
                wgpu::VertexAttribute {
                    offset:          8,
                    shader_location: 1,
                    format:          wgpu::VertexFormat::Float32x2, // uv
                },
                wgpu::VertexAttribute {
                    offset:          16,
                    shader_location: 2,
                    format:          wgpu::VertexFormat::Float32x4, // color
                },
                wgpu::VertexAttribute {
                    offset:          32,
                    shader_location: 3,
                    format:          wgpu::VertexFormat::Float32x2, // screen_uv
                },
                wgpu::VertexAttribute {
                    offset:          40,
                    shader_location: 4,
                    format:          wgpu::VertexFormat::Float32, // downsample_u
                },
            ],
        }
    }
}
