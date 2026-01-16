//! RFC-HAL-084: DrawPlan — Build Phase Output
//!
//! RFC-HAL-081A: DrawPlan (frozen contract).
//!
//! DrawPlan is the CPU-only output of the Build phase. It contains all the
//! data needed for rendering without any GPU handles.
//!
//! # Data Flow
//!
//! ```text
//! SceneGraph/SceneCache (upstream)
//!     ↓
//! Batcher.flatten_scene() + build_batches()
//!     ↓
//! DrawPlan (this struct)
//!     ↓
//! Compile phase (GPU buffer uploads)
//!     ↓
//! Execute phase (GPU command encoding)
//! ```
//!
//! # Invariants (RFC-HAL-084)
//!
//! - INV-RG-001: DrawPlan contains only orchestration data, no geometry generation
//! - INV-RG-002: RenderGraph receives DrawPlan, never SceneGraph/SceneCache
//! - INV-RG-007: No GPU handles — all data is CPU-only

use crate::compositor::{BaseContract, Contract, SurfaceStackSnapshot};
use crate::core::math::RectF;
use crate::core::scene::Color;
use crate::renderer::batcher::{DrawBatch, FlatPrimitive, PipelineId};
use crate::renderer::path::PathDraw;
use bytemuck::{Pod, Zeroable};

// ============================================================================
// RectVertex — CPU vertex data for rect pipeline
// ============================================================================

/// Vertex for rect quad rendering.
///
/// This is CPU-only data that gets uploaded to GPU buffers during Compile phase.
/// Position is in NDC (normalized device coordinates), color is linear RGBA.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct RectVertex {
    /// Position in NDC (-1..1)
    pub position: [f32; 2],
    /// Color as packed RGBA (linear, not sRGB)
    pub color: [f32; 4],
}

impl RectVertex {
    /// Create a new RectVertex.
    pub fn new(position: [f32; 2], color: [f32; 4]) -> Self {
        Self { position, color }
    }

    /// Get the wgpu vertex buffer layout for RectVertex.
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<RectVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // position: vec2<f32> @ location(0)
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // color: vec4<f32> @ location(1)
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

// ============================================================================
// DrawPlan — Build Phase Output
// ============================================================================

/// RFC-HAL-084: Build phase output containing all CPU-only data for rendering.
///
/// This is the sole input to the Compile phase. It contains:
/// - Flattened primitives from scene traversal (includes text info)
/// - Batch metadata with vertex/index ranges
/// - Path draws
/// - Clear color
///
/// # Invariants
///
/// - No GPU handles (wgpu::Buffer, wgpu::Texture, etc.)
/// - All data is CPU-only and can be freely cloned/moved
/// - Can be constructed without initializing GPU
/// - SceneGraph/SceneCache consumption happens upstream to produce this
///
/// # Text Rendering
///
/// Text quads are NOT stored here. Text info is in `primitives` as
/// `PrimitiveData::Text`. The renderer builds TextQuads during Compile
/// phase using the glyph atlas (which requires GPU).
///
/// # Contract Parameterization (RFC-HAL-081A)
///
/// The `P` type parameter encodes the compositor contract at the type level:
/// - `DrawPlan<BaseContract>`: Single-surface constraint enforced
///
/// Multi-surface composition would require a different contract marker type.
#[derive(Debug, Clone)]
pub struct DrawPlan<P: Contract = BaseContract> {
    // ========================================================================
    // Primitive Data (from Batcher)
    // ========================================================================
    /// Flattened primitives from scene traversal.
    /// Includes PrimitiveData::Text for text rendering.
    /// Used by renderer to build rect vertices and text quads.
    pub(crate) primitives: Vec<FlatPrimitive>,

    // ========================================================================
    // Path Pipeline Data
    // ========================================================================
    /// Path draws for the path pipeline.
    pub(crate) path_draws: Vec<PathDraw>,
    /// Unique clip rectangles for path rendering.
    /// Index 0 is always the fullscreen clip (no clipping).
    /// PathDraw.clip_id indexes into this array.
    pub(crate) path_clips: Vec<RectF>,

    // ========================================================================
    // Batch Metadata
    // ========================================================================
    /// Draw batches with vertex/index ranges and clip state.
    pub(crate) batches: Vec<DrawBatch>,
    /// Total vertex count (for buffer allocation).
    pub(crate) total_vertices: u32,
    /// Total index count (for buffer allocation).
    pub(crate) total_indices: u32,

    // ========================================================================
    // Frame Metadata
    // ========================================================================
    /// Clear color for the background.
    pub(crate) clear_color: Color,

    // ========================================================================
    // RFC-HAL-081A: Compositor Surface Stack (MANDATORY)
    // ========================================================================
    /// Compositor surface stack for surface-level composition.
    ///
    /// RFC-HAL-081A: This field is MANDATORY, not optional.
    /// All rendering must go through the compositor path.
    ///
    /// The contract parameter `P` is propagated from the DrawPlanBuilder,
    /// ensuring type-level enforcement of contract constraints.
    ///
    /// # Structural Freeze (RFC-HAL-081A)
    ///
    /// This field is `SurfaceStackSnapshot<P>`, NOT `Option<SurfaceStackSnapshot<P>>`.
    /// The type system enforces that surface_stack is always present.
    /// There is no escape path that allows `None`.
    pub(crate) surface_stack: SurfaceStackSnapshot<P>,
}

impl<P: Contract> DrawPlan<P> {
    /// Get batches for a specific pipeline (read-only access).
    pub fn batches_for_pipeline(&self, pipeline: PipelineId) -> impl Iterator<Item = &DrawBatch> {
        self.batches
            .iter()
            .filter(move |b| b.key.pipeline == pipeline)
    }

    /// Check if there are any rect batches.
    pub fn has_rect_batches(&self) -> bool {
        self.batches
            .iter()
            .any(|b| b.key.pipeline == PipelineId::Rect)
    }

    /// Check if there are any path draws.
    pub fn has_paths(&self) -> bool {
        !self.path_draws.is_empty()
    }
}
