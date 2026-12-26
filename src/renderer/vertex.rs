//! Vertex and instance payloads for renderer pipelines.
//!
//! Shader inputs are pipeline-specific under SPEC-HAL-085A. This module
//! provides quad and pre-expanded geometry payloads, plus the image and
//! signed-distance rounded rectangle layouts.

use bytemuck::{Pod, Zeroable};

/// Per-vertex corner data for a unit quad.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct QuadVertex {
    /// X and Y in the unit quad's local coordinate space.
    pub local_pos: [f32; 2],

    /// Local texture coordinates for this corner, interpreted by the pipeline.
    pub uv: [f32; 2],
}

impl QuadVertex {
    /// Local position and UV as `Float32x2` at shader locations 0 and 1,
    /// with byte offsets 0 and 8.
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 2] = [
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
    ];

    /// Returns the per-vertex layout with the size of `QuadVertex` as its
    /// byte stride.
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<QuadVertex>() as wgpu::BufferAddress,
            step_mode:    wgpu::VertexStepMode::Vertex,
            attributes:   &Self::ATTRIBUTES,
        }
    }

    /// Unit quad corners in `(0, 0)`, `(1, 0)`, `(1, 1)`, `(0, 1)` order.
    /// Each corner's UV matches its local position.
    pub const UNIT_QUAD: [QuadVertex; 4] = [
        QuadVertex {
            local_pos: [0.0, 0.0],
            uv:        [0.0, 0.0],
        },
        QuadVertex {
            local_pos: [1.0, 0.0],
            uv:        [1.0, 0.0],
        },
        QuadVertex {
            local_pos: [1.0, 1.0],
            uv:        [1.0, 1.0],
        },
        QuadVertex {
            local_pos: [0.0, 1.0],
            uv:        [0.0, 1.0],
        },
    ];

    /// Triangle indices `[0, 1, 2]` and `[2, 3, 0]` into [`Self::UNIT_QUAD`].
    pub const QUAD_INDICES: [u16; 6] = [0, 1, 2, 2, 3, 0];
}

/// Rectangle bounds and payload supplied once per quad instance.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct QuadInstance {
    /// Absolute Logical rectangle as `[x, y, width, height]`.
    pub rect: [f32; 4],

    /// Premultiplied RGBA color payload for this instance.
    pub color: [f32; 4],

    /// First pipeline-defined data group, at shader location 4.
    pub extra0: [f32; 4],

    /// Second pipeline-defined data group, at shader location 5.
    pub extra1: [f32; 4],
}

impl QuadInstance {
    /// Four `Float32x4` attributes in field order at shader locations 2
    /// through 5, with byte offsets 0, 16, 32 and 48.
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 4] = [
        wgpu::VertexAttribute {
            offset:          0,
            shader_location: 2,
            format:          wgpu::VertexFormat::Float32x4,
        },
        wgpu::VertexAttribute {
            offset:          16,
            shader_location: 3,
            format:          wgpu::VertexFormat::Float32x4,
        },
        wgpu::VertexAttribute {
            offset:          32,
            shader_location: 4,
            format:          wgpu::VertexFormat::Float32x4,
        },
        wgpu::VertexAttribute {
            offset:          48,
            shader_location: 5,
            format:          wgpu::VertexFormat::Float32x4,
        },
    ];

    /// Returns the per-instance layout with the size of `QuadInstance` as
    /// its byte stride.
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<QuadInstance>() as wgpu::BufferAddress,
            step_mode:    wgpu::VertexStepMode::Instance,
            attributes:   &Self::ATTRIBUTES,
        }
    }
}

/// Per-vertex payload for pre-expanded geometry.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct BakedVertex {
    /// Vertex position in Absolute Logical coordinates.
    pub pos: [f32; 2],

    /// UV payload in the coordinate space defined by the consuming pipeline.
    pub uv: [f32; 2],

    /// Premultiplied RGBA color payload for this vertex.
    pub color: [f32; 4],

    /// Four additional components interpreted by the consuming pipeline.
    pub extra: [f32; 4],
}

impl BakedVertex {
    /// Position and UV as `Float32x2`, followed by color and extra data as
    /// `Float32x4`. Locations 0 through 3 have byte offsets 0, 8, 16 and 32.
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 4] = [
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
    ];

    /// Returns the per-vertex layout with the size of `BakedVertex` as its
    /// byte stride.
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<BakedVertex>() as wgpu::BufferAddress,
            step_mode:    wgpu::VertexStepMode::Vertex,
            attributes:   &Self::ATTRIBUTES,
        }
    }

    /// Copies the supplied position and premultiplied RGBA color verbatim,
    /// with all UV and extra components set to zero.
    pub fn colored(pos: [f32; 2], color: [f32; 4]) -> Self {
        Self {
            pos,
            uv: [0.0, 0.0],
            color,
            extra: [0.0; 4],
        }
    }
}

/// Alias for the draw plan's [rectangle vertex](crate::renderer::draw_plan::RectVertex).
pub type RectVertex = crate::renderer::draw_plan::RectVertex;

/// A pre-expanded image quad vertex (SPEC-HAL-263).
///
/// The image shader projects the logical position with `view_proj` and
/// samples the image texture at the supplied UV.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct ImageVertex {
    /// Vertex position in Absolute Logical coordinates.
    pub position: [f32; 2],

    /// Normalized coordinates in the image texture.
    pub uv: [f32; 2],

    /// Straight-linear RGBA tint (SPEC-HAL-263A). The shader applies tint
    /// alpha once to the tinted premultiplied sample, then applies clip coverage.
    pub color: [f32; 4],
}

impl ImageVertex {
    /// Position and UV as `Float32x2` and tint as `Float32x4` at locations
    /// 0 through 2, with byte offsets 0, 8 and 16.
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 3] = [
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
    ];

    /// Returns the per-vertex image layout with the size of `ImageVertex`
    /// as its byte stride.
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ImageVertex>() as wgpu::BufferAddress,
            step_mode:    wgpu::VertexStepMode::Vertex,
            attributes:   &Self::ATTRIBUTES,
        }
    }
}

/// Vertex for a signed-distance field rounded rectangle (SPEC-R-022 §11).
///
/// The four vertices supply the quad corners and repeat the same shape and
/// color parameters. The shader interpolates position and reads those
/// parameters with flat interpolation.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct SdfRectVertex {
    /// Quad corner position in Absolute Logical coordinates.
    pub position: [f32; 2],

    /// Premultiplied RGBA fill color.
    pub fill_color: [f32; 4],

    /// Premultiplied RGBA border color.
    pub border_color: [f32; 4],

    /// Rectangle center in Absolute Logical coordinates.
    pub rect_center: [f32; 2],

    /// Rectangle half-width and half-height in logical pixels.
    pub rect_half_size: [f32; 2],

    /// Radii in logical pixels, ordered top-left, top-right, bottom-right,
    /// bottom-left.
    pub radii: [f32; 4],

    /// Border width in logical pixels. Zero disables the border.
    pub border_width: f32,
}

impl SdfRectVertex {
    /// Returns the 76-byte per-vertex layout with attributes in field order
    /// at locations 0 through 6. Their byte offsets are 0, 8, 24, 40, 48, 56
    /// and 72.
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode:    wgpu::VertexStepMode::Vertex,
            attributes:   &[
                wgpu::VertexAttribute {
                    offset:          0,
                    shader_location: 0,
                    format:          wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset:          8,
                    shader_location: 1,
                    format:          wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset:          24,
                    shader_location: 2,
                    format:          wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset:          40,
                    shader_location: 3,
                    format:          wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset:          48,
                    shader_location: 4,
                    format:          wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset:          56,
                    shader_location: 5,
                    format:          wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset:          72,
                    shader_location: 6,
                    format:          wgpu::VertexFormat::Float32,
                },
            ],
        }
    }
}

#[cfg(test)]
mod per_corner_tests {
    use super::*;

    #[test]
    fn per_corner_ordinary_sdf_vertex_abi_matches_the_upload() {
        assert_eq!(std::mem::size_of::<SdfRectVertex>(), 76);
        assert_eq!(std::mem::offset_of!(SdfRectVertex, radii), 56);
        assert_eq!(std::mem::offset_of!(SdfRectVertex, border_width), 72);
        let desc = SdfRectVertex::desc();
        assert_eq!(desc.array_stride, 76);
        assert_eq!(desc.attributes.iter().map(|attribute| attribute.offset).collect::<Vec<_>>(), [0, 8, 24, 40, 48, 56, 72]);
        assert_eq!(desc.attributes[5].format, wgpu::VertexFormat::Float32x4);
        assert_eq!(desc.attributes[6].format, wgpu::VertexFormat::Float32);
        let vertex = SdfRectVertex {
            radii: [1.0, 2.0, 3.0, 4.0],
            border_width: 1.5,
            ..SdfRectVertex::zeroed()
        };
        let bytes = bytemuck::bytes_of(&vertex);
        assert_eq!(bytemuck::cast_slice::<u8, f32>(&bytes[56..72]), [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(bytemuck::cast_slice::<u8, f32>(&bytes[72..]), [1.5]);
    }
}
