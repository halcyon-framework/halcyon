//! RFC-HAL-084: CompiledDrawPlan — Compile Phase Output
//!
//! CompiledDrawPlan is the GPU-ready output of the Compile phase. It contains
//! all resources needed for command encoding in the Execute phase.
//!
//! # Data Flow
//!
//! ```text
//! DrawPlan (CPU-only, from Build phase)
//!     ↓
//! WgpuRenderer::compile()  ← Compile phase
//!     ↓
//! CompiledDrawPlan (GPU-ready, this struct)
//!     ↓
//! WgpuRenderer::render()  ← Execute phase (command encoding only)
//! ```
//!
//! # Invariants (RFC-HAL-084)
//!
//! - INV-COMPILE-001: CompiledDrawPlan contains all GPU-prepared data for a frame
//! - INV-COMPILE-002: Compile phase performs all buffer uploads and resource binding
//! - INV-COMPILE-003: Execute phase only encodes commands, no buffer writes
//! - INV-COMPILE-004: CompiledDrawPlan is valid only for the frame it was compiled for
//!
//! # RFC-HAL-081A Current Contract Invariants
//!
//! - INV-COMP-P04: Surface stack is authoritative for draw order
//! - Surface stack is MANDATORY (not optional)

use crate::compositor::{BaseContract, Contract, Contracted, SurfaceStackSnapshot};
use crate::core::scene::TextQuad;
use crate::renderer::batcher::FrameBatches;
use std::collections::HashMap;

/// RFC-HAL-084: Compile phase output containing GPU-ready data.
///
/// This is produced by `WgpuRenderer::compile()` and consumed by `WgpuRenderer::render()`.
/// Contains all the GPU-side state needed to encode draw commands.
///
/// # Contract Parameterization (RFC-HAL-081A)
///
/// The `P` type parameter encodes the compositor contract at the type level:
/// - `CompiledDrawPlan<BaseContract>`: Single-surface constraint enforced
///
/// Multi-surface composition would require a different contract marker type.
/// This prevents incompatible code from accidentally using the wrong compiled plans.
///
/// # Lifetime
///
/// CompiledDrawPlan is valid only for the frame it was compiled for.
/// It holds references to GPU resources that may be reused or invalidated
/// in subsequent frames.
///
/// # Type-Level Enforcement (RFC-HAL-084)
///
/// This type is designed to prevent misuse at compile time:
///
/// 1. **No Clone**: Contains `wgpu::SurfaceTexture` which is not Clone.
///    Prevents using the same compiled plan twice.
///
/// 2. **Move semantics**: `render()` takes this by value, not reference.
///    After render(), the CompiledDrawPlan is consumed and cannot be reused.
///    Using `&CompiledDrawPlan` would allow illegal reuse across frames.
///
/// 3. **No public constructor**: All fields are `pub(crate)`.
///    Only `WgpuRenderer::compile()` can create instances.
///
/// 4. **Frame-scoped**: The `surface_output` field ties this to a specific
///    surface texture acquisition, preventing cross-frame storage.
///
/// 5. **Contract-scoped**: The contract parameter ensures plans can't be
///    accidentally used with incompatible rendering logic.
pub struct CompiledDrawPlan<P: Contract = BaseContract> {
    // ========================================================================
    // Surface State (from compile phase)
    // ========================================================================
    /// The surface texture output acquired during compile.
    /// Passed to execute phase for final presentation.
    pub(crate) surface_output: wgpu::SurfaceTexture,

    // ========================================================================
    // Batch Metadata (from DrawPlan, enriched during compile)
    // ========================================================================
    /// Frame batches with draw ranges and pipeline metadata.
    /// Includes rect batches, text batches, path draws.
    pub(crate) frame_batches: FrameBatches,

    // ========================================================================
    // Text Pipeline Data (built during compile)
    // ========================================================================
    /// Text quads built from primitives using glyph atlas.
    /// Each quad maps to 6 indices in the text index buffer.
    pub(crate) text_quads: Vec<TextQuad>,

    // ========================================================================
    // Clip State (computed during compile)
    // ========================================================================
    /// Map from clip_state.hash to dynamic uniform buffer offset.
    /// Used for per-batch rounded clip binding during execute.
    pub(crate) rounded_clip_offsets: HashMap<u64, u32>,

    // ========================================================================
    // Frame Metadata
    // ========================================================================
    /// Clear color converted to wgpu format.
    pub(crate) clear_color: wgpu::Color,

    // ========================================================================
    // RFC-HAL-081A: Compositor Surface Stack (Ordering Authority)
    // ========================================================================
    /// Compositor surface stack for surface-ordered rendering.
    ///
    /// INV-COMP-P04: The surface stack is authoritative for draw order.
    /// All rendering MUST iterate surfaces in stack order.
    ///
    /// This is NOT optional - it's mandatory per RFC-HAL-081A.
    /// The contract parameter `P` is propagated from the snapshot.
    pub(crate) surface_stack: SurfaceStackSnapshot<P>,

    /// Phase marker for compile-time enforcement.
    /// Zero-cost abstraction - PhantomData adds no runtime overhead.
    pub(crate) _phase: Contracted<P>,
}

impl<P: Contract> CompiledDrawPlan<P> {
    /// Check if there are any rect batches to render.
    pub fn has_rect_batches(&self) -> bool {
        use crate::renderer::batcher::PipelineId;
        self.frame_batches
            .batches
            .iter()
            .any(|b| b.key.pipeline == PipelineId::Rect)
    }

    /// Check if there are any text quads to render.
    pub fn has_text(&self) -> bool {
        !self.text_quads.is_empty()
    }

    /// Check if there are any path draws.
    pub fn has_paths(&self) -> bool {
        !self.frame_batches.paths.is_empty()
    }
}
