//! RFC-R-004: GPU Path Rendering Pipeline (Stage 3 Scaffold)
//!
//! This module provides the GPU-side contract for path rendering:
//! - PathVertex: GPU vertex format for path positions
//! - PathInstance: Per-instance data (color, transform, clip, fill/stroke)
//! - PathBindGroupLayouts: Bind group layouts for globals and clips
//! - PathPipeline: Pipeline layout and vertex buffer layouts
//!
//! Stage 3 defines interfaces only - no shader code, no rendering.
//! Stage 4 will fill in the implementation.

use bytemuck::{Pod, Zeroable};

// ============================================================================
// Constants
// ============================================================================

/// Instance data flag: fill mode
pub const STROKE_FILL_FLAG_FILL: u32 = 0;

/// Instance data flag: stroke mode
pub const STROKE_FILL_FLAG_STROKE: u32 = 1;

// ============================================================================
// GPU Vertex Format
// ============================================================================

/// GPU vertex format for path rendering.
///
/// Each vertex contains only a 2D position. All other attributes
/// (color, transform, clip) are per-instance.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct PathVertex {
    pub position: [f32; 2],
}

impl PathVertex {
    /// Vertex buffer layout for PathVertex (buffer slot 0).
    ///
    /// - array_stride: sizeof(PathVertex) = 8 bytes
    /// - step_mode: Vertex
    /// - attribute 0: float32x2 (position)
    pub fn vertex_buffer_layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PathVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x2,
            }],
        }
    }
}

// ============================================================================
// GPU Instance Format
// ============================================================================

/// GPU instance format for path rendering.
///
/// Each instance carries:
/// - color: RGBA color
/// - transform: 3x2 affine matrix (m00 m01 m02 m10 m11 m12)
/// - clip_id: Index into clip buffer (0 = no clip)
/// - stroke_flag: 0 = fill, 1 = stroke
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct PathInstance {
    /// RGBA color
    pub color: [f32; 4],
    /// 3x2 affine matrix stored as [m00, m01, m02, m10, m11, m12]
    pub transform: [f32; 6],
    /// Clip buffer index (0 = no clip)
    pub clip_id: u32,
    /// Fill/stroke flag: 0 = fill, 1 = stroke
    pub stroke_flag: u32,
}

impl PathInstance {
    /// Instance buffer layout for PathInstance (buffer slot 1).
    ///
    /// - array_stride: sizeof(PathInstance) = 48 bytes
    /// - step_mode: Instance
    /// - attributes:
    ///   - location 1: float32x4 (color)
    ///   - location 2: float32x4 (transform m00 m01 m02 m10)
    ///   - location 3: float32x2 (transform m11 m12)
    ///   - location 4: uint32 (clip_id)
    ///   - location 5: uint32 (stroke_flag)
    pub fn instance_buffer_layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PathInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                // color: float32x4 at offset 0
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // transform[0..4]: float32x4 at offset 16
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // transform[4..6]: float32x2 at offset 32
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // clip_id: uint32 at offset 40
                wgpu::VertexAttribute {
                    offset: 40,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Uint32,
                },
                // stroke_flag: uint32 at offset 44
                wgpu::VertexAttribute {
                    offset: 44,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Uint32,
                },
            ],
        }
    }
}

// ============================================================================
// Bind Group Layouts
// ============================================================================

/// Bind group layouts for path pipeline.
///
/// Stage 3: Only layout definitions - no actual bind groups created.
pub struct PathBindGroupLayouts {
    /// Layout for global uniforms (viewport, time, etc.)
    pub globals: wgpu::BindGroupLayout,
    /// Layout for clip buffer
    pub clips: wgpu::BindGroupLayout,
}

// ============================================================================
// Path Pipeline
// ============================================================================

/// GPU path rendering pipeline.
///
/// Stage 3: Scaffold only - contains layouts and placeholder handles.
/// Stage 4 will add shader code and rendering logic.
pub struct PathPipeline {
    /// Pipeline layout
    pub layout: wgpu::PipelineLayout,
    /// Vertex buffer layouts (position + instance)
    pub vertex_layouts: Vec<wgpu::VertexBufferLayout<'static>>,
    /// Bind group layouts
    pub bind_group_layouts: PathBindGroupLayouts,
}

impl PathPipeline {
    /// Create a new path pipeline scaffold.
    ///
    /// Stage 3: Creates layouts only - no shader compilation, no render pipeline.
    ///
    /// # Arguments
    /// * `device` - The wgpu device for resource creation
    /// * `_queue` - The wgpu queue (unused in Stage 3)
    /// * `_config` - Surface configuration (unused in Stage 3)
    pub fn create(
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _config: &wgpu::SurfaceConfiguration,
    ) -> Self {
        // Create bind group layout for globals (viewport uniforms)
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Path Pipeline Globals Layout"),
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

        // Create bind group layout for clips (clip rectangles buffer)
        let clips_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Path Pipeline Clips Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let bind_group_layouts = PathBindGroupLayouts {
            globals: globals_layout,
            clips: clips_layout,
        };

        // Create pipeline layout
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Path Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layouts.globals, &bind_group_layouts.clips],
            push_constant_ranges: &[],
        });

        // Build vertex buffer layouts
        let vertex_layouts = vec![
            PathVertex::vertex_buffer_layout(),
            PathInstance::instance_buffer_layout(),
        ];

        // Stage 3: Placeholder shader (unused)
        let _shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("path_placeholder_shader"),
            source: wgpu::ShaderSource::Wgsl("/* stage4 */".into()),
        });

        Self {
            layout,
            vertex_layouts,
            bind_group_layouts,
        }
    }

    /// Prepare frame data for rendering.
    ///
    /// Stage 3: No-op placeholder.
    /// Stage 4 will upload vertex/instance/index buffers.
    pub fn prepare_frame(&mut self) {
        // TODO Stage 4
    }

    /// Encode draw commands into a render pass.
    ///
    /// Stage 3: No-op placeholder.
    /// Stage 4 will emit actual draw calls.
    pub fn encode_draws(&self, _pass: &mut wgpu::RenderPass<'_>) {
        // TODO Stage 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_path_vertex_size() {
        assert_eq!(std::mem::size_of::<PathVertex>(), 8);
    }

    #[test]
    fn test_path_instance_size() {
        // color: 16 bytes + transform: 24 bytes + clip_id: 4 bytes + stroke_flag: 4 bytes = 48 bytes
        assert_eq!(std::mem::size_of::<PathInstance>(), 48);
    }

    #[test]
    fn test_stroke_fill_flags() {
        assert_eq!(STROKE_FILL_FLAG_FILL, 0);
        assert_eq!(STROKE_FILL_FLAG_STROKE, 1);
    }
}
